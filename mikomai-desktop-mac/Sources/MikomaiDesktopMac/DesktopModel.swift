import SwiftUI
import AppKit
import Foundation
import Darwin
import MikomaiBindings
import MikomaiDesktopCore
import UniformTypeIdentifiers

// MARK: - DesktopModel

@MainActor
final class DesktopModel: ObservableObject {
    @Published var debugRecords: [CoreDebugRecord] = []
    @Published var workspace: Workspace = .chat
    @Published var sessions: [ChatSession] = [] { didSet { if !suppressAutoPersistSessions { persistSessions() } } }
    @Published var activeSessionID: UUID? { didSet { if !suppressAutoPersistSessions { persistActiveSession() } } }
    @Published var draft = ""
    @Published var pendingAttachments: [PendingAttachment] = []
    @Published var attachmentError = ""
    @Published var chatResponse = ChatResponseLifecycle()
    var isWorking: Bool { chatResponse.isWorking }
    var isWorkingInActiveSession: Bool { chatResponse.showsProgress(in: activeSessionID) }
    @Published var updatingConnections: Set<UUID> = []
    @Published var connections: [SavedConnection] = [] { didSet { persistConnections() } }
    @Published var editingConnection: SavedConnection?
    @Published var operationProposal = ""
    @Published var operationPlan: NativeOperationPlan?
    @Published var operationLogs: [String] = []
    @Published var operationBeforeConfig = ""
    @Published var operationAfterConfig = ""
    @Published var operationDiffLines: [String] = []
    @Published var operationTaskID: String?
    @Published var operationWaitingDecision = false
    @Published var chatWaitingDeviceDecision = false
    @Published var operationPhase = "idle"
    lazy var operationCoordinator: OperationCoordinator = OperationCoordinator(model: self)
    @Published var watches: [NativeWatch] = []
    @Published var updatingWatches = false
    @Published var watchStatus = "スケジューラ未起動"
    @Published var watchAlert: WatchAlert?
    @Published var selectedWatchID: String?
    @Published var pendingTaskProposal: TaskProposal?
    @Published var agentTasks: [NativeAgentTask] = []
    @Published var agentTaskError = ""
    @Published var agentTaskStatusMessage = ""
    @Published var selectedAgentHistoryCanRegisterTask = false
    @Published var selectedAgentHistoryDeterministicSteps: [TaskStep] = []
    @Published var isProcessingTaskRegistrationQueue = false
    var taskRegistrationQueue: [(taskID: String, goal: String, scheduleText: String)] = []
    var agentTaskRevision: UInt64 = 0
    var agentHistoryRequestID: UInt64 = 0
    var watchRefreshRevision: UInt64 = 0
    var suppressAutoPersistSessions = false
    private var sessionsSaveTask: Task<Void, Never>?
    private var pendingSessionsRecord: SessionStateRecord?
    @Published var selectedTaskHistory: [AgentTaskHistoryItem] = []
    @Published var chatQueue = ChatSubmissionQueue()
    @Published var selectedExecutionMessageID: UUID?
    var queuedSubmissionsInActiveSession: [QueuedChatSubmission] {
        chatQueue.submissions.filter { $0.sessionID == activeSessionID }
    }
    var executionResultsInActiveSession: [AgentToolResult] {
        Array((activeSession?.messages.flatMap { $0.probeResults ?? [] } ?? []).suffix(40))
    }
    var displayedExecutionResults: [AgentToolResult] {
        let results = executionResultsInActiveSession
        let selected = results.filter { $0.messageID == selectedExecutionMessageID }
        return selected.isEmpty ? results : selected
    }
    @Published var recentToolResults: [AgentToolResult] = []
    @Published var operationAuditText = ""
    @Published var selectedAgentTaskID: String?
    var watchListener: WatchEventListener?
    var watchRunning = false
    var pendingAgentTaskIDs: [UUID: String] = [:]
    var pendingSavedAgentTaskIDs: [UUID: String] = [:]

    // Knowledge dirs
    @Published var documentsDirectory: String { didSet { persistSettingsPaths() } }
    @Published var knowledgeDirectory: String { didSet { persistSettingsPaths() } }

    // Model path & status
    @Published var modelPath: String = "" { didSet { persistSettingsPaths() } }
    @Published var modelStatus = "モデル未ロード"
    @Published var isLoadingModel = false
    var isAppleModelSelected: Bool { settings.llmBackend == .apple }
    var supportsAppleModelOS: Bool {
        AppleModelPolicy.supportsOS(majorVersion: ProcessInfo.processInfo.operatingSystemVersion.majorVersion)
    }
    var activeRustTaskID: String?
    var isCancelling: Bool { chatResponse.isCancelling }

    // Native settings
    @Published var settings: AppSettings = AppSettings()
    @Published var settingsFileURL: URL = SettingsManager.settingsURL
    @Published var isSettingsLoaded: Bool = false
    @Published var settingsStatusMessage: String = ""

    // Model Presets & HuggingFace
    @Published var selectedPresetId: String = "gemma-4-e4b-qat"
    @Published var repoPath: String = "unsloth/gemma-4-E4B-it-qat-GGUF"
    @Published var modelFilename: String = "gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf"
    @Published var isDownloadingModel: Bool = false
    @Published var downloadProgressText: String = ""

    var isRestoringPersistence = true
    var persistenceAvailable = true
    var settingsPersistenceAvailable = true
    @Published var persistenceError = ""

    init() {
        let bundledDocuments = Bundle.main.resourceURL?.appendingPathComponent("nw-docs", isDirectory: true).path
        let repoRootDocuments = URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent("nw-docs").path
        let defaultDocuments: String = {
            if let bundled = bundledDocuments, FileManager.default.fileExists(atPath: bundled) {
                return bundled
            }
            if FileManager.default.fileExists(atPath: repoRootDocuments) {
                return repoRootDocuments
            }
            return bundledDocuments ?? repoRootDocuments
        }()
        let defaultKnowledge = AppDataPaths.appDataDirectory()
            .appendingPathComponent("knowledge", isDirectory: true).path
        let rawDocs = ProcessInfo.processInfo.environment["MIKOMAI_DOCS_DIR"] ?? defaultDocuments
        let rawKnowledge = ProcessInfo.processInfo.environment["MIKOMAI_KNOWLEDGE_DIR"] ?? defaultKnowledge
        documentsDirectory = (rawDocs as NSString).expandingTildeInPath
        knowledgeDirectory = (rawKnowledge as NSString).expandingTildeInPath

        do {
            if let state: ChatSessionState = try NativeSessions.load() {
                sessions = state.sessions
                activeSessionID = state.activeSessionID
            }
            connections = try NativeConnections.load()
        } catch {
            persistenceAvailable = false
            persistenceError = "保存データを読み込めませんでした: \(error.localizedDescription)"
        }
        isRestoringPersistence = false
        if sessions.isEmpty { createSession() }

        loadSettings()

        refreshModelStatus()
    }

    var activeSession: ChatSession? { sessions.first(where: { $0.id == activeSessionID }) }

    func createSession() {
        let newSession = ChatSession(title: "新しい会話")
        withBatchSessionUpdate {
            sessions.insert(newSession, at: 0)
            activeSessionID = newSession.id
        }
        persistSessions()
        workspace = .chat
    }

    func refreshAgentTasks() {
        let revision = agentTaskRevision
        let selectedID = selectedAgentTaskID
        Task.detached(priority: .userInitiated) { [weak self] in
            let tasks: [NativeAgentTask]
            do { tasks = try NativeAgentTasks.list() }
            catch {
                let message = NativeModel.errorMessage(error)
                await MainActor.run {
                    guard let self, self.agentTaskRevision == revision else { return }
                    self.agentTaskError = message
                }
                return
            }
            let targetID: String? = selectedID.flatMap { id in tasks.contains(where: { $0.id == id }) ? id : nil }
            var historyItems: [AgentTaskHistoryItem] = []
            var canRegisterTask = false
            var deterministicSteps: [TaskStep] = []
            var historyError: String? = nil
            if let targetID {
                do {
                    let history = try NativeAgentTasks.history(targetID)
                    historyItems = AgentTaskHistoryPresentation.items(from: history)
                    canRegisterTask = history.canRegisterTask
                    deterministicSteps = history.deterministicSteps
                }
                catch { historyError = NativeModel.errorMessage(error) }
            }
            await MainActor.run {
                guard let self, self.agentTaskRevision == revision else { return }
                self.agentTasks = tasks
                self.agentTaskError = ""
                guard let currentSelectedID = self.selectedAgentTaskID else {
                    self.selectedAgentHistoryCanRegisterTask = false
                    self.selectedAgentHistoryDeterministicSteps = []
                    return
                }
                if !tasks.contains(where: { $0.id == currentSelectedID }) {
                    self.selectedAgentTaskID = nil
                    self.selectedTaskHistory = []
                    self.selectedAgentHistoryCanRegisterTask = false
                    self.selectedAgentHistoryDeterministicSteps = []
                } else if currentSelectedID == targetID {
                    self.selectedTaskHistory = historyError == nil ? historyItems : []
                    self.selectedAgentHistoryCanRegisterTask = historyError == nil ? canRegisterTask : false
                    self.selectedAgentHistoryDeterministicSteps = historyError == nil ? deterministicSteps : []
                    if let historyError { self.agentTaskError = historyError }
                } else if let selected = tasks.first(where: { $0.id == currentSelectedID }) {
                    self.loadAgentTaskHistory(selected)
                }
            }
        }
    }

    func deleteAgentTask(_ task: NativeAgentTask) {
        Task {
            do {
                try await NativeAgentTasks.delete(task.id)
                agentTaskRevision &+= 1
                agentTaskError = ""
                refreshAgentTasks()
            } catch { agentTaskError = NativeModel.errorMessage(error) }
        }
    }

    func deleteAllAgentTasks() {
        Task {
            do {
                try await NativeAgentTasks.delete(nil)
                agentTaskRevision &+= 1
                agentTaskError = ""
                refreshAgentTasks()
            } catch { agentTaskError = NativeModel.errorMessage(error) }
        }
    }

    func refreshOperationAudit() {
        do { operationAuditText = NativeAgentTasks.displayOperations(try NativeAgentTasks.operations()) }
        catch { operationAuditText = NativeModel.errorMessage(error) }
    }

    func loadAgentTaskHistory(_ task: NativeAgentTask) {
        selectedAgentTaskID = task.id
        agentHistoryRequestID &+= 1
        let requestID = agentHistoryRequestID
        let revision = agentTaskRevision
        let taskID = task.id
        Task.detached(priority: .userInitiated) { [weak self] in
            do {
                let history = try NativeAgentTasks.history(taskID)
                let items = AgentTaskHistoryPresentation.items(from: history)
                await MainActor.run {
                    guard let self,
                          self.agentTaskRevision == revision,
                          self.agentHistoryRequestID == requestID,
                          self.selectedAgentTaskID == taskID else { return }
                    self.selectedTaskHistory = items
                    self.selectedAgentHistoryCanRegisterTask = history.canRegisterTask
                    self.selectedAgentHistoryDeterministicSteps = history.deterministicSteps
                    self.agentTaskError = ""
                }
            } catch {
                let message = NativeModel.errorMessage(error)
                await MainActor.run {
                    guard let self,
                          self.agentTaskRevision == revision,
                          self.agentHistoryRequestID == requestID,
                          self.selectedAgentTaskID == taskID else { return }
                    self.selectedTaskHistory = []
                    self.selectedAgentHistoryCanRegisterTask = false
                    self.selectedAgentHistoryDeterministicSteps = []
                    self.agentTaskError = message
                }
            }
        }
    }

    func rerunAgentTask(_ task: NativeAgentTask) {
        let history: AgentHistory
        do { history = try NativeAgentTasks.history(task.id); agentTaskError = "" }
        catch { agentTaskError = NativeModel.errorMessage(error); return }
        let prompt = ChatSubmissionPolicy.normalizedPrompt(history.initialPrompt)
        if !history.deterministicSteps.isEmpty {
            let userText = prompt.isEmpty ? task.goal : prompt
            createSession()
            guard let id = activeSessionID,
                  let index = sessions.firstIndex(where: { $0.id == id }) else { return }
            let assistantMsg = ChatMessage(role: .assistant, text: "決定的な再実行を実行中...")
            let assistantID = assistantMsg.id
            withBatchSessionUpdate {
                sessions[index].messages.append(ChatMessage(role: .user, text: userText))
                sessions[index].title = String(userText.prefix(36))
                sessions[index].messages.append(assistantMsg)
                sessions[index].updatedAt = Date()
            }
            persistSessions()
            draft = ""
            let requestID = chatResponse.begin(sessionID: id)
            let taskID = task.id
            Task.detached(priority: .userInitiated) { [weak self] in
                let resultText: String
                do {
                    resultText = try await NativeAgentTasks.rerunDeterministic(taskID)
                } catch {
                    resultText = "決定的な再実行エラー: \(NativeModel.errorMessage(error))"
                }
                await MainActor.run {
                    guard let self else { return }
                    if let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                       let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                        self.withBatchSessionUpdate {
                            self.sessions[sIdx].messages[mIdx].text = resultText
                            self.sessions[sIdx].updatedAt = Date()
                        }
                        self.persistSessions()
                    }
                    if let requestID {
                        self.chatResponse.finish(requestID)
                        self.startNextQueuedSubmission()
                    }
                    self.refreshAgentTasks()
                }
            }
            return
        }
        guard !isLoadingModel else { return }
        guard !prompt.isEmpty else { return }
        createSession()
        guard let id = activeSessionID else { return }
        chatQueue.enqueue(QueuedChatSubmission(sessionID: id, prompt: prompt, attachments: []))
        draft = ""
        startNextQueuedSubmission()
    }

    func enqueueTaskRegistration(from task: NativeAgentTask, scheduleText: String) {
        let trimmed = scheduleText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        taskRegistrationQueue.append((taskID: task.id, goal: task.goal, scheduleText: trimmed))
        let pendingCount = taskRegistrationQueue.count + (isProcessingTaskRegistrationQueue ? 1 : 0)
        agentTaskError = ""
        agentTaskStatusMessage = "タスク「\(task.goal)」の登録を受け付けました（キュー処理中: \(pendingCount)件）。"
        watchStatus = agentTaskStatusMessage
        processNextTaskRegistration()
    }

    private func processNextTaskRegistration() {
        guard !isProcessingTaskRegistrationQueue, !taskRegistrationQueue.isEmpty else { return }
        isProcessingTaskRegistrationQueue = true
        let item = taskRegistrationQueue.removeFirst()
        Task.detached(priority: .userInitiated) { [weak self] in
            let outcome: Result<String, Error>
            do {
                let change = try await NativeAgentTasks.registerTask(item.taskID, scheduleText: item.scheduleText)
                outcome = .success(change.definition?.name ?? item.goal)
            } catch {
                outcome = .failure(error)
            }
            await MainActor.run {
                guard let self else { return }
                self.isProcessingTaskRegistrationQueue = false
                switch outcome {
                case let .success(registeredName):
                    let message = "タスク「\(registeredName)」を登録しました。"
                    self.agentTaskError = ""
                    self.agentTaskStatusMessage = message
                    self.watchStatus = message
                    self.watchAlert = WatchAlert(message: message)
                    NSSound.beep()
                    self.refreshWatches()
                case let .failure(error):
                    let message = "タスク「\(item.goal)」の登録に失敗しました: \(NativeModel.errorMessage(error))"
                    self.agentTaskError = message
                    self.agentTaskStatusMessage = ""
                    self.watchStatus = message
                    self.watchAlert = WatchAlert(message: message)
                    NSSound.beep()
                }
                self.processNextTaskRegistration()
            }
        }
    }

    func resumeAgentTask(_ task: NativeAgentTask) {
        createSession()
        if let activeSessionID { pendingSavedAgentTaskIDs[activeSessionID] = task.id }
        draft = "以前の調査結果を踏まえて、続きから対応してください。"
        send()
    }

    func select(_ id: UUID) {
        guard sessions.contains(where: { $0.id == id }) else { return }
        if activeSessionID != id {
            activeSessionID = id
        }
        workspace = .chat
    }

    func deleteSession(_ id: UUID) {
        chatQueue.remove(sessionID: id)
        pendingAgentTaskIDs.removeValue(forKey: id)
        pendingSavedAgentTaskIDs.removeValue(forKey: id)
        withBatchSessionUpdate {
            sessions.removeAll { $0.id == id }
            if activeSessionID == nil || !sessions.contains(where: { $0.id == activeSessionID }) {
                activeSessionID = sessions.first?.id
            }
            if sessions.isEmpty {
                let fallback = ChatSession(title: "新しい会話")
                sessions = [fallback]
                activeSessionID = fallback.id
            }
        }
        persistSessions()
    }

    func renameSession(_ id: UUID, title: String) {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              let index = sessions.firstIndex(where: { $0.id == id }),
              sessions[index].title != trimmed else { return }
        sessions[index].title = trimmed
    }

    var availableCompletionHosts: [HostSuggestion] {
        connections.map { HostSuggestion(hostname: $0.name, ip: $0.host) }
    }

    // MARK: - Operation Plans

    // MARK: - Persistence


    func withBatchSessionUpdate(_ body: () -> Void) {
        let previous = suppressAutoPersistSessions
        suppressAutoPersistSessions = true
        defer { suppressAutoPersistSessions = previous }
        body()
    }

    func persistSessions() {
        guard !isRestoringPersistence && persistenceAvailable else { return }
        pendingSessionsRecord = NativeSessions.makeRecord(sessions: sessions, activeSessionID: activeSessionID)
        guard sessionsSaveTask == nil else { return }
        sessionsSaveTask = Task.detached(priority: .utility) { [weak self] in
            while let self {
                let record = await MainActor.run { () -> SessionStateRecord? in
                    guard let next = self.pendingSessionsRecord else {
                        self.sessionsSaveTask = nil
                        return nil
                    }
                    self.pendingSessionsRecord = nil
                    return next
                }
                guard let record else { return }
                do {
                    try NativeSessions.save(record: record)
                } catch {
                    let message = error.localizedDescription
                    await MainActor.run {
                        self.persistenceError = "会話を保存できませんでした: \(message)"
                    }
                }
            }
        }
    }

    func flushSessionsSynchronously() {
        guard !isRestoringPersistence && persistenceAvailable else { return }
        let record = pendingSessionsRecord ?? NativeSessions.makeRecord(sessions: sessions, activeSessionID: activeSessionID)
        pendingSessionsRecord = nil
        do {
            try NativeSessions.save(record: record)
        } catch {
            persistenceError = "会話を保存できませんでした: \(error.localizedDescription)"
        }
    }
    func persistActiveSession() { persistSessions() }
    func persistConnections() {
        guard !isRestoringPersistence && persistenceAvailable else { return }
        do { try NativeConnections.save(connections) }
        catch { persistenceError = "接続情報を保存できませんでした: \(error.localizedDescription)" }
    }

    // MARK: - Rust FFI Calls

    nonisolated static func dispatchMode(_ prompt: String, connections: [SavedConnection]) throws -> DispatchMode {
        try NativeDispatch.mode(prompt, deviceNames: connections.flatMap { [$0.name, $0.host] })
    }

    nonisolated static func askRustStreaming(
        _ prompt: String,
        history: [HistoryEntry],
        documents: String,
        knowledge: String,
        attachments: [ChatAttachment],
        connections: [SavedConnection],
        onTaskState: @escaping (String) -> Void = { _ in },
        onTaskID: @escaping (String) -> Void = { _ in },
        onOperationPlan: @escaping (ApprovalRequest) -> Void,
        onTaskProposal: @escaping (TaskProposal) -> Void = { _ in },
        onProgress: @escaping (AgentProgress) -> Void = { _ in },
        onDebug: @escaping (String) -> Void,
        onToolResult: @escaping (AgentToolResult) -> Void,
        onChunk: @escaping (String, Bool) -> Void
    ) -> String {
        let service = desktopService
        do {
            let devices = connections.map { RegisteredDevice(id: $0.id.uuidString, hostname: $0.name, ip: $0.host, deviceType: $0.deviceType) }
            let request = ChatRequest(version: 1, message: prompt, history: history, documentsDir: documents, knowledgeDir: knowledge, attachments: attachments, devices: devices, agent: true)
            let taskID = try service.submit(command: .chat(request: request))
            onTaskID(taskID)
            var seq: UInt64 = 0
            var previousState: TaskState? = nil
            while true {
                let snapshot = try service.taskSnapshot(taskId: taskID)
                if previousState != snapshot.state { previousState = snapshot.state; onTaskState(snapshot.state.wireValue) }
                for event in snapshot.events where event.seq > seq {
                    seq = event.seq
                    switch event.payload {
                    case let .stream(text, done): onChunk(text, done)
                    case let .progress(progress): onProgress(progress)
                    case let .diagnostic(record):
                        onDebug(record.displayJSON)
                        if let result = record.toolResult {
                            onToolResult(AgentToolResult(tool: result.tool, output: result.output, succeeded: result.succeeded))
                        }
                    case let .approval(request): onOperationPlan(request)
                    case let .taskProposal(proposal): onTaskProposal(proposal)
                    default: break
                    }
                }
                let lockDecision = snapshot.state == .awaitingUser && snapshot.events.last(where: { $0.kind == .awaitingUser }).map {
                    if case .lockWait = $0.payload { return true }; return false
                } == true
                if !lockDecision && [.completed, .awaitingUser, .awaitingApproval, .failed, .cancelled, .unknown].contains(snapshot.state) {
                    return [.failed, .unknown].contains(snapshot.state) ? "エラー: \(snapshot.result)" : snapshot.result
                }
                Thread.sleep(forTimeInterval:0.01)
            }
        } catch { return "エラー: \(error.localizedDescription)" }
    }

}
