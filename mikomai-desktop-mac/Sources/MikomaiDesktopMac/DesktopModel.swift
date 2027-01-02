import SwiftUI
import Combine
import Foundation
import MikomaiBindings
import MikomaiDesktopCore

// MARK: - StreamingMessageState

/// Holds in-flight assistant output outside `SessionStore.sessions` so
/// incoming token chunks only re-render the single active streaming row
/// instead of invalidating the entire chat workspace and all past messages.
@MainActor
final class StreamingMessageState: ObservableObject {
    @Published private(set) var messageID: UUID?
    @Published private(set) var text: String = ""
    @Published private(set) var renderedBlocks: [ChatMarkdownBlock] = []
    @Published private(set) var version: Int = 0

    private var lastParseTime: ContinuousClock.Instant = .now
    private var pendingParseTask: Task<Void, Never>?
    private static let parseInterval: Duration = .milliseconds(120)

    func start(messageID: UUID) {
        pendingParseTask?.cancel()
        pendingParseTask = nil
        self.messageID = messageID
        self.text = ""
        self.renderedBlocks = []
        self.lastParseTime = .now
        self.version &+= 1
    }

    func append(_ chunk: String, for messageID: UUID) {
        guard self.messageID == messageID, !chunk.isEmpty else { return }
        text += chunk
        version &+= 1
        let now = ContinuousClock.now
        if renderedBlocks.isEmpty || now - lastParseTime >= Self.parseInterval {
            parseNow(now: now)
        } else if pendingParseTask == nil {
            let delay = Self.parseInterval - (now - lastParseTime)
            pendingParseTask = Task { [weak self] in
                try? await Task.sleep(for: delay)
                guard !Task.isCancelled, let self else { return }
                self.pendingParseTask = nil
                self.parseNow(now: .now)
            }
        }
    }

    func finish(for messageID: UUID) -> String? {
        guard self.messageID == messageID else { return nil }
        pendingParseTask?.cancel()
        pendingParseTask = nil
        let streamed = text
        self.messageID = nil
        self.text = ""
        self.renderedBlocks = []
        self.version &+= 1
        return streamed
    }

    func reset() {
        pendingParseTask?.cancel()
        pendingParseTask = nil
        messageID = nil
        text = ""
        renderedBlocks = []
        version &+= 1
    }

    private func parseNow(now: ContinuousClock.Instant) {
        lastParseTime = now
        renderedBlocks = ChatMarkdownParser.parse(text)
    }
}

// MARK: - DesktopModel (Coordinator over Domain Stores)

@MainActor
final class DesktopModel: ObservableObject {
    let service: any MikomaiServiceProtocol
    let sessionStore: SessionStore
    let connectionStore: ConnectionStore
    let settingsStore: SettingsStore
    let agentTaskStore: AgentTaskStore
    let watchStore: WatchStore
    let factIntentGraphStore: FactIntentGraphStore
    /// Intentionally NOT forwarded to `DesktopModel.objectWillChange` so
    /// streaming token updates only invalidate the active streaming view.
    let streamingMessageState = StreamingMessageState()

    private var storeCancellables: Set<AnyCancellable> = []

    @Published var debugRecords: [CoreDebugRecord] = []
    @Published var messageFeedbackRatings: [UUID: MessageFeedbackRating] = [:]
    @Published var messageTaskIDs: [UUID: String] = [:]
    @Published var workspace: Workspace = .chat
    @Published var draft = ""
    @Published var pendingAttachments: [PendingAttachment] = []
    @Published var attachmentError = ""
    @Published var chatResponse = ChatResponseLifecycle()
    @Published var chatQueue = ChatSubmissionQueue()
    @Published var selectedExecutionMessageID: UUID?
    @Published var selectedFactID: String?
    @Published var recentToolResults: [AgentToolResult] = []
    @Published var chatWaitingDeviceDecision = false

    @Published var operationProposal = ""
    @Published var operationPlan: NativeOperationPlan?
    @Published var operationLogs: [String] = []
    @Published var operationBeforeConfig = ""
    @Published var operationAfterConfig = ""
    @Published var operationDiffLines: [String] = []
    @Published var operationTaskID: String?
    @Published var operationWaitingDecision = false
    @Published var operationPhase = "idle"
    lazy var operationCoordinator: OperationCoordinator = OperationCoordinator(model: self, service: service)

    @Published var persistenceError = ""

    var activeRustTaskID: String?
    var pendingAgentTaskIDs: [UUID: String] = [:]
    var pendingSavedAgentTaskIDs: [UUID: String] = [:]

    var isWorking: Bool { chatResponse.isWorking }
    var isWorkingInActiveSession: Bool { chatResponse.showsProgress(in: activeSessionID) }
    var isCancelling: Bool { chatResponse.isCancelling }

    func isReplying(in sessionID: UUID) -> Bool {
        chatResponse.showsProgress(in: sessionID)
    }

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

    init(service: any MikomaiServiceProtocol = desktopService, defaults: UserDefaults? = nil) {
        self.service = service
        self.sessionStore = SessionStore(service: service)
        self.connectionStore = ConnectionStore(service: service)
        self.settingsStore = SettingsStore(service: service, defaults: defaults)
        self.agentTaskStore = AgentTaskStore(service: service)
        self.watchStore = WatchStore(service: service)
        self.factIntentGraphStore = FactIntentGraphStore(service: service)

        forwardChanges(from: sessionStore)
        forwardChanges(from: connectionStore)
        forwardChanges(from: settingsStore)
        forwardChanges(from: agentTaskStore)
        forwardChanges(from: watchStore)
        forwardChanges(from: factIntentGraphStore)

        let reportPersistenceError: @MainActor (String) -> Void = { [weak self] message in
            self?.persistenceError = message
        }
        sessionStore.onPersistenceError = reportPersistenceError
        connectionStore.onPersistenceError = reportPersistenceError
        settingsStore.onPersistenceError = reportPersistenceError

        sessionStore.load()
        connectionStore.load()
        settingsStore.loadSettings()
        settingsStore.refreshModelStatus()
        let feedbackURL = ChatMessageFeedbackLogger.defaultLogURL(appDataDirectory: AppDataPaths.appDataDirectory())
        messageFeedbackRatings = ChatMessageFeedbackLogger.loadLatestRatings(from: feedbackURL)
        let taskIDsURL = MessageTaskIDStore.defaultURL(appDataDirectory: AppDataPaths.appDataDirectory())
        messageTaskIDs = MessageTaskIDStore.load(from: taskIDsURL)
        factIntentGraphStore.refresh()
    }

    func recentFacts(limit: Int = 8) -> [FactGraphFactRecord] {
        guard limit > 0, let facts = factIntentGraphStore.snapshot?.facts, !facts.isEmpty else {
            return []
        }
        return Array(
            facts
                .sorted {
                    if $0.lastSeenAt != $1.lastSeenAt {
                        return $0.lastSeenAt > $1.lastSeenAt
                    }
                    return $0.factId > $1.factId
                }
                .prefix(limit)
        )
    }

    func citedFacts(for taskID: String?) -> [FactGraphFactRecord] {
        guard let taskID = taskID?.trimmingCharacters(in: .whitespacesAndNewlines),
              !taskID.isEmpty,
              let snapshot = factIntentGraphStore.snapshot else {
            return []
        }
        var seen = Set<String>()
        var orderedIDs: [String] = []
        for intent in snapshot.intents where intent.runId == taskID {
            for factID in intent.resultFactIds where seen.insert(factID).inserted {
                orderedIDs.append(factID)
            }
        }
        if orderedIDs.isEmpty {
            return []
        }
        let byID = Dictionary(snapshot.facts.map { ($0.factId, $0) }, uniquingKeysWith: { first, _ in first })
        return orderedIDs.compactMap { byID[$0] }
    }

    func selectedFactInspection() -> (fact: FactGraphFactRecord, snapshots: [FactGraphSnapshotRecord])? {
        guard let factID = selectedFactID,
              let snapshot = factIntentGraphStore.snapshot,
              let fact = snapshot.facts.first(where: { $0.factId == factID }) else {
            return nil
        }
        let snapshotByID = Dictionary(snapshot.snapshots.map { ($0.snapshotId, $0) }, uniquingKeysWith: { first, _ in first })
        var seen = Set<String>()
        let linked = snapshot.factRefs.compactMap { ref -> FactGraphSnapshotRecord? in
            guard ref.parentFactId == factID,
                  ref.refKind == "canonical",
                  seen.insert(ref.refId).inserted else {
                return nil
            }
            return snapshotByID[ref.refId]
        }
        return (fact, linked)
    }

    func recordMessageTaskID(_ taskID: String, for messageID: UUID) {
        let trimmed = taskID.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, messageTaskIDs[messageID] != trimmed else { return }
        messageTaskIDs[messageID] = trimmed
        let snapshot = messageTaskIDs
        let storeURL = MessageTaskIDStore.defaultURL(appDataDirectory: AppDataPaths.appDataDirectory())
        Task.detached(priority: .utility) {
            try? MessageTaskIDStore.save(snapshot, to: storeURL)
        }
    }

    func recordMessageFeedback(rating: MessageFeedbackRating, message: ChatMessage, in session: ChatSession, comment: String? = nil) {
        messageFeedbackRatings[message.id] = rating
        let precedingUser = ChatMessageFeedbackLogger.precedingUserMessage(for: message.id, in: session.messages)
        let entry = ChatMessageFeedbackLogger.makeEntry(
            rating: rating,
            message: message,
            precedingUserMessage: precedingUser,
            sessionID: session.id,
            sessionTitle: session.title,
            taskID: messageTaskIDs[message.id],
            comment: comment
        )
        let logURL = ChatMessageFeedbackLogger.defaultLogURL(appDataDirectory: AppDataPaths.appDataDirectory())
        Task.detached(priority: .utility) { [weak self] in
            do {
                try ChatMessageFeedbackLogger.append(entry, to: logURL)
            } catch {
                let errorMessage = error.localizedDescription
                await MainActor.run {
                    self?.persistenceError = "フィードバックログを保存できませんでした: \(errorMessage)"
                }
            }
        }
    }

    private func forwardChanges<S: ObservableObject>(from store: S)
    where S.ObjectWillChangePublisher == ObservableObjectPublisher {
        store.objectWillChange.sink { [weak self] _ in
            MainActor.assumeIsolated {
                self?.objectWillChange.send()
            }
        }.store(in: &storeCancellables)
    }

    // MARK: - Store Forwarding Properties

    var sessions: [ChatSession] {
        get { sessionStore.sessions }
        set { sessionStore.sessions = newValue }
    }
    var activeSessionID: UUID? {
        get { sessionStore.activeSessionID }
        set { sessionStore.activeSessionID = newValue }
    }
    var activeSession: ChatSession? { sessionStore.activeSession }

    var connections: [SavedConnection] {
        get { connectionStore.connections }
        set { connectionStore.connections = newValue }
    }
    var editingConnection: SavedConnection? {
        get { connectionStore.editingConnection }
        set { connectionStore.editingConnection = newValue }
    }
    var updatingConnections: Set<UUID> {
        get { connectionStore.updatingConnections }
        set { connectionStore.updatingConnections = newValue }
    }
    var availableCompletionHosts: [HostSuggestion] { connectionStore.availableCompletionHosts }

    var documentsDirectory: String {
        get { settingsStore.documentsDirectory }
        set { settingsStore.documentsDirectory = newValue }
    }
    var knowledgeDirectory: String {
        get { settingsStore.knowledgeDirectory }
        set { settingsStore.knowledgeDirectory = newValue }
    }
    var modelPath: String {
        get { settingsStore.modelPath }
        set { settingsStore.modelPath = newValue }
    }
    var modelStatus: String { settingsStore.modelStatus }
    var isLoadingModel: Bool { settingsStore.isLoadingModel }
    var isAppleModelSelected: Bool { settingsStore.isAppleModelSelected }
    var supportsAppleModelOS: Bool { settingsStore.supportsAppleModelOS }
    var settings: AppSettings {
        get { settingsStore.settings }
        set { settingsStore.settings = newValue }
    }
    var settingsFileURL: URL { settingsStore.settingsFileURL }
    var isSettingsLoaded: Bool { settingsStore.isSettingsLoaded }
    var settingsStatusMessage: String { settingsStore.settingsStatusMessage }
    var selectedPresetId: String { settingsStore.selectedPresetId }
    var repoPath: String {
        get { settingsStore.repoPath }
        set { settingsStore.repoPath = newValue }
    }
    var modelFilename: String {
        get { settingsStore.modelFilename }
        set { settingsStore.modelFilename = newValue }
    }
    var isDownloadingModel: Bool { settingsStore.isDownloadingModel }
    var downloadProgressText: String { settingsStore.downloadProgressText }

    var watches: [NativeWatch] { watchStore.watches }
    var updatingWatches: Bool { watchStore.updatingWatches }
    var watchRunning: Bool { watchStore.watchRunning }
    var watchStatus: String {
        get { watchStore.watchStatus }
        set { watchStore.watchStatus = newValue }
    }
    var watchAlert: WatchAlert? {
        get { watchStore.watchAlert }
        set { watchStore.watchAlert = newValue }
    }
    var selectedWatchID: String? {
        get { watchStore.selectedWatchID }
        set { watchStore.selectedWatchID = newValue }
    }
    var pendingTaskProposal: TaskProposal? { watchStore.pendingTaskProposal }
    var totalUnreadTaskNotifications: Int { watchStore.totalUnreadTaskNotifications }

    var agentTasks: [NativeAgentTask] { agentTaskStore.agentTasks }
    var agentTaskError: String { agentTaskStore.agentTaskError }
    var agentTaskStatusMessage: String { agentTaskStore.agentTaskStatusMessage }
    var taskRegistrationStates: [String: AgentTaskRegistrationState] { agentTaskStore.taskRegistrationStates }
    var selectedAgentHistoryCanRegisterTask: Bool { agentTaskStore.selectedAgentHistoryCanRegisterTask }
    var selectedAgentHistoryDeterministicSteps: [TaskStep] { agentTaskStore.selectedAgentHistoryDeterministicSteps }
    var selectedTaskHistory: [AgentTaskHistoryItem] { agentTaskStore.selectedTaskHistory }
    var operationAuditText: String { agentTaskStore.operationAuditText }
    var selectedAgentTaskID: String? {
        get { agentTaskStore.selectedAgentTaskID }
        set { agentTaskStore.selectedAgentTaskID = newValue }
    }

    // MARK: - Sessions

    func createSession() {
        _ = sessionStore.createSession()
        workspace = .chat
    }

    func select(_ id: UUID) {
        if sessionStore.select(id) {
            workspace = .chat
        }
    }

    func deleteSession(_ id: UUID) {
        chatQueue.remove(sessionID: id)
        pendingAgentTaskIDs.removeValue(forKey: id)
        pendingSavedAgentTaskIDs.removeValue(forKey: id)
        sessionStore.deleteSession(id)
    }

    func renameSession(_ id: UUID, title: String) {
        sessionStore.renameSession(id, title: title)
    }

    func flushSessionsSynchronously() { sessionStore.flushSynchronously() }

    // MARK: - Connections

    struct SnmpPromptRequest: Identifiable, Equatable {
        let id = UUID()
        let connectionID: UUID
        let deviceName: String
        let detectedVersion: String?
        let detectedCommunity: String?
        let detectedV3Username: String?
    }

    @Published var pendingSnmpPrompt: SnmpPromptRequest?
    var pendingInitialSnmpCommunity: String?

    func saveConnection(
        _ connection: SavedConnection,
        password: String? = nil,
        enablePassword: String? = nil,
        snmpCommunity: String? = nil,
        snmpAuthPassphrase: String? = nil,
        snmpPrivPassphrase: String? = nil,
        autoFetchDeviceInfo: Bool = false
    ) async {
        pendingInitialSnmpCommunity = nil
        await connectionStore.save(
            connection,
            password: password,
            enablePassword: enablePassword,
            snmpCommunity: snmpCommunity,
            snmpAuthPassphrase: snmpAuthPassphrase,
            snmpPrivPassphrase: snmpPrivPassphrase,
            autoFetchDeviceInfo: autoFetchDeviceInfo
        )
    }

    /// Ask once per device whether to configure SNMP when a device config is read.
    func maybePromptForSnmp(connectionID: UUID, configText: String) {
        guard let conn = connections.first(where: { $0.id == connectionID }),
              !conn.snmpPrompted,
              !(conn.snmp?.enabled ?? false) else { return }
        let lower = configText.lowercased()
        var version: String?
        var community: String?
        var v3User: String?
        if let regex = try? NSRegularExpression(pattern: #"(?im)^\s*snmp-server\s+community\s+(\S+)"#),
           let match = regex.firstMatch(in: configText, range: NSRange(configText.startIndex..., in: configText)),
           let range = Range(match.range(at: 1), in: configText) {
            version = "v2c"
            community = String(configText[range]).trimmingCharacters(in: CharacterSet(charactersIn: "\""))
        } else if let regex = try? NSRegularExpression(pattern: #"(?im)^\s*snmp\s+community\s+(?:read-only|read-write)\s+(\S+)"#),
                  let match = regex.firstMatch(in: configText, range: NSRange(configText.startIndex..., in: configText)),
                  let range = Range(match.range(at: 1), in: configText) {
            version = "v2c"
            community = String(configText[range]).trimmingCharacters(in: CharacterSet(charactersIn: "\""))
        }
        if lower.contains("snmp-server user"),
           let regex = try? NSRegularExpression(pattern: #"(?im)^\s*snmp-server\s+user\s+(\S+)\s+\S+\s+v3"#),
           let match = regex.firstMatch(in: configText, range: NSRange(configText.startIndex..., in: configText)),
           let range = Range(match.range(at: 1), in: configText) {
            version = "v3"
            v3User = String(configText[range])
        }
        pendingSnmpPrompt = SnmpPromptRequest(
            connectionID: conn.id,
            deviceName: conn.name,
            detectedVersion: version,
            detectedCommunity: community,
            detectedV3Username: v3User
        )
    }

    func respondToSnmpPrompt(accepted: Bool) async {
        guard let prompt = pendingSnmpPrompt else { return }
        pendingSnmpPrompt = nil
        guard var conn = connections.first(where: { $0.id == prompt.connectionID }) else { return }
        conn.snmpPrompted = true
        await connectionStore.save(conn)
        guard accepted else { return }
        var snmp = conn.snmp ?? SavedSnmpConfig()
        snmp.enabled = true
        if let v = prompt.detectedVersion { snmp.version = v }
        if let u = prompt.detectedV3Username { snmp.username = u }
        conn.snmp = snmp
        pendingInitialSnmpCommunity = prompt.detectedCommunity
        editingConnection = conn
    }

    func deleteConnection(_ id: UUID) async {
        await connectionStore.delete(id)
    }

    func testConnection(
        _ connection: SavedConnection,
        password: String? = nil,
        enablePassword: String? = nil,
        onTaskID: (@Sendable (String) -> Void)? = nil
    ) async -> ConnectionTestResult {
        await connectionStore.test(connection, password: password, enablePassword: enablePassword, onTaskID: onTaskID)
    }

    func cancelConnectionTest(taskID: String) {
        connectionStore.cancelTest(taskID: taskID)
    }

    // MARK: - Settings & Model

    func loadSettings() { settingsStore.loadSettings() }
    func saveSettings() { settingsStore.saveSettings() }
    func resetSettingsToDefault() { settingsStore.resetSettingsToDefault() }
    func applyInferenceParams() { settingsStore.applyInferenceParams() }
    func selectPreset(_ presetId: String) { settingsStore.selectPreset(presetId, isWorking: isWorking) }
    func applyCachedModel() { settingsStore.applyCachedModel(isWorking: isWorking) }
    func selectModel() { settingsStore.selectModel(isWorking: isWorking) }
    func selectMtpModel() { settingsStore.selectMtpModel() }
    func selectMmprojModel() { settingsStore.selectMmprojModel() }
    func updateDocumentsDirectory(_ path: String) { settingsStore.updateDocumentsDirectory(path) }
    func updateKnowledgeDirectory(_ path: String) { settingsStore.updateKnowledgeDirectory(path) }
    func updateModelPath(_ path: String) { settingsStore.updateModelPath(path) }
    func loadModel() { settingsStore.loadModel(isWorking: isWorking) }
    func refreshModelStatus() { settingsStore.refreshModelStatus() }
    func downloadModel() { settingsStore.downloadModel(isWorking: isWorking) }
    func openModelDirectory() { settingsStore.openModelDirectory() }
    func openSettingsDirectory() { settingsStore.openSettingsDirectory() }

    // MARK: - Agent Tasks

    func refreshAgentTasks() { agentTaskStore.refreshAgentTasks() }
    func deleteAgentTask(_ task: NativeAgentTask) { agentTaskStore.deleteAgentTask(task) }
    func deleteAgentTasks(_ tasks: [NativeAgentTask]) { agentTaskStore.deleteAgentTasks(tasks) }
    func deleteAllAgentTasks() { agentTaskStore.deleteAllAgentTasks() }
    func refreshOperationAudit() { agentTaskStore.refreshOperationAudit() }
    func loadAgentTaskHistory(_ task: NativeAgentTask) { agentTaskStore.loadAgentTaskHistory(task) }

    func rerunAgentTask(_ task: NativeAgentTask) {
        let history: AgentHistory
        do { history = try agentTaskStore.history(for: task.id); agentTaskStore.agentTaskError = "" }
        catch { agentTaskStore.agentTaskError = NativeModel.errorMessage(error); return }
        let prompt = ChatSubmissionPolicy.normalizedPrompt(history.initialPrompt)
        if !history.deterministicSteps.isEmpty {
            let userText = prompt.isEmpty ? task.goal : prompt
            createSession()
            guard let id = activeSessionID,
                  let index = sessions.firstIndex(where: { $0.id == id }) else { return }
            let assistantMsg = ChatMessage(role: .assistant, text: "決定的な再実行を実行中...")
            let assistantID = assistantMsg.id
            sessionStore.sessions[index].messages.append(ChatMessage(role: .user, text: userText))
            sessionStore.sessions[index].title = String(userText.prefix(36))
            sessionStore.sessions[index].messages.append(assistantMsg)
            sessionStore.sessions[index].updatedAt = Date()
            sessionStore.persist()
            draft = ""
            let requestID = chatResponse.begin(sessionID: id)
            let taskID = task.id
            let service = self.service
            Task.detached(priority: .userInitiated) { [weak self] in
                let resultText: String
                do {
                    resultText = try await NativeAgentTasks.rerunDeterministic(taskID, service: service)
                } catch {
                    resultText = "決定的な再実行エラー: \(NativeModel.errorMessage(error))"
                }
                await MainActor.run {
                    guard let self else { return }
                    if let sIdx = self.sessionStore.sessions.firstIndex(where: { $0.id == id }),
                       let mIdx = self.sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                        self.sessionStore.sessions[sIdx].messages[mIdx].text = resultText
                        self.sessionStore.sessions[sIdx].updatedAt = Date()
                        self.sessionStore.persist()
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
        guard !isLoadingModel, !prompt.isEmpty else { return }
        createSession()
        guard let id = activeSessionID else { return }
        chatQueue.enqueue(QueuedChatSubmission(sessionID: id, prompt: prompt, attachments: []))
        draft = ""
        startNextQueuedSubmission()
    }

    func enqueueTaskRegistration(from task: NativeAgentTask, scheduleText: String) {
        agentTaskStore.enqueueTaskRegistration(
            from: task,
            scheduleText: scheduleText,
            onStatusUpdate: { [weak self] message in
                self?.watchStore.watchStatus = message
            },
            onRegistered: { [weak self] in
                self?.watchStore.refreshWatches()
            }
        )
    }

    func openRegisteredWatch(watchID: String?) {
        if let watchID {
            watchStore.selectedWatchID = watchID
        }
        workspace = .monitoring
        watchStore.refreshWatches()
    }

    func resumeAgentTask(_ task: NativeAgentTask) {
        createSession()
        if let activeSessionID { pendingSavedAgentTaskIDs[activeSessionID] = task.id }
        draft = "以前の調査結果を踏まえて、続きから対応してください。"
        send()
    }

    // MARK: - Watches

    func startWatchService() {
        watchStore.startWatchService { [weak self] in
            self?.agentTaskStore.refreshAgentTasks()
        }
    }

    func stopWatchService() { watchStore.stopWatchService() }
    func refreshWatches() { watchStore.refreshWatches() }
    func setWatch(_ watch: NativeWatch, enabled: Bool) { watchStore.setWatch(watch, enabled: enabled) }
    func deleteWatch(_ watch: NativeWatch) { watchStore.deleteWatch(watch) }
    func deleteWatches(_ watches: [NativeWatch]) { watchStore.deleteWatches(watches) }
    func deleteWatchRun(_ watch: NativeWatch, runID: String) { watchStore.deleteWatchRun(watch, runID: runID) }
    func clearWatchUnread(_ watch: NativeWatch) { watchStore.clearWatchUnread(watch) }

    func approvePendingTaskProposal() {
        watchStore.approvePendingTaskProposal { [weak self] message in
            guard let self,
                  let sIdx = self.sessionStore.sessions.firstIndex(where: { $0.id == self.sessionStore.activeSessionID }) else { return }
            self.sessionStore.sessions[sIdx].messages.append(ChatMessage(role: .assistant, text: message))
            self.sessionStore.persist()
        }
    }

    func dismissPendingTaskProposal() { watchStore.dismissPendingTaskProposal() }

    // MARK: - Task Control

    func resumeActiveChatTask() {
        if let id = activeRustTaskID {
            try? service.resume(taskId: id)
        }
    }

    func resumeOperationTask() {
        if let id = operationTaskID {
            try? service.resume(taskId: id)
        }
    }

    func cancelOperationTask() {
        if let id = operationTaskID {
            try? service.cancel(taskId: id)
        }
    }

    // MARK: - Rust FFI Calls

    nonisolated static func dispatchMode(
        _ prompt: String,
        connections: [SavedConnection],
        service: any MikomaiServiceProtocol = desktopService
    ) throws -> DispatchMode {
        try NativeDispatch.mode(prompt, deviceNames: connections.flatMap { [$0.name, $0.host] }, service: service)
    }

    private final class TaskEventStreamWaiter: @unchecked Sendable {
        private let condition = NSCondition()
        private var queued: [TaskEvent] = []

        func push(_ event: TaskEvent) {
            condition.lock()
            queued.append(event)
            condition.signal()
            condition.unlock()
        }

        func drainOrWait(timeout: TimeInterval) -> (events: [TaskEvent], timedOut: Bool) {
            condition.lock()
            defer { condition.unlock() }
            if queued.isEmpty {
                let signalled = condition.wait(until: Date().addingTimeInterval(timeout))
                if queued.isEmpty {
                    return ([], !signalled)
                }
            }
            let drained = queued
            queued.removeAll(keepingCapacity: true)
            return (drained, false)
        }
    }

    private final class StreamEventHub: NSObject, EventListener, @unchecked Sendable {
        private static let registryLock = NSLock()
        private nonisolated(unsafe) static let hubs = NSMapTable<AnyObject, StreamEventHub>.weakToStrongObjects()

        static func shared(for service: any MikomaiServiceProtocol) -> StreamEventHub {
            let key: AnyObject = service
            registryLock.lock()
            if let existing = hubs.object(forKey: key) {
                registryLock.unlock()
                return existing
            }
            let hub = StreamEventHub()
            hubs.setObject(hub, forKey: key)
            registryLock.unlock()
            service.subscribe(listener: hub)
            return hub
        }

        private let lock = NSLock()
        private var waiters: [String: TaskEventStreamWaiter] = [:]

        func register(_ waiter: TaskEventStreamWaiter, for taskId: String) {
            lock.lock()
            waiters[taskId] = waiter
            lock.unlock()
        }

        func unregister(taskId: String) {
            lock.lock()
            waiters.removeValue(forKey: taskId)
            lock.unlock()
        }

        func onEvent(event: TaskEvent) {
            lock.lock()
            let waiter = waiters[event.taskId]
            lock.unlock()
            waiter?.push(event)
        }
    }

    nonisolated static func askRustStreaming(
        _ prompt: String,
        history: [HistoryEntry],
        documents: String,
        knowledge: String,
        attachments: [ChatAttachment],
        connections: [SavedConnection],
        resume: (taskID: String, saved: Bool)? = nil,
        service: any MikomaiServiceProtocol = desktopService,
        onTaskState: @escaping (String) -> Void = { _ in },
        onTaskID: @escaping (String) -> Void = { _ in },
        onOperationPlan: @escaping (ApprovalRequest) -> Void,
        onChoice: @escaping (ChoicePrompt) -> Void = { _ in },
        onTaskProposal: @escaping (TaskProposal) -> Void = { _ in },
        onProgress: @escaping (AgentProgress) -> Void = { _ in },
        onDebug: @escaping (String) -> Void,
        onToolResult: @escaping (AgentToolResult) -> Void,
        onChunk: @escaping (String, Bool) -> Void
    ) -> String {
        do {
            let hub = StreamEventHub.shared(for: service)
            let devices = connections.map { RegisteredDevice(id: $0.id.uuidString, hostname: $0.name, ip: $0.host, deviceType: $0.deviceType) }
            let request = ChatRequest(version: 1, message: prompt, history: history, documentsDir: documents, knowledgeDir: knowledge, attachments: attachments, devices: devices, agent: true)
            let waiter = TaskEventStreamWaiter()
            let taskID: String
            if let resume {
                taskID = try service.submit(command: .resumeTask(request: request, taskId: resume.taskID, saved: resume.saved))
            } else {
                taskID = try service.submit(command: .chat(request: request))
            }
            hub.register(waiter, for: taskID)
            defer { hub.unregister(taskId: taskID) }
            onTaskID(taskID)
            var seq: UInt64 = 0
            var previousState: TaskState? = nil
            var needsSnapshot = true
            var bufferedChunk = ""
            var lastChunkFlushTime = ContinuousClock.now
            let chunkFlushInterval = Duration.milliseconds(33)

            func flushBufferedChunk(done: Bool = false) {
                if bufferedChunk.isEmpty {
                    if done { onChunk("", true) }
                    return
                }
                let text = bufferedChunk
                bufferedChunk = ""
                lastChunkFlushTime = .now
                onChunk(text, done)
            }

            func isTransientKind(_ kind: TaskEventKind) -> Bool {
                switch kind {
                case .stream, .debug, .agentEvent:
                    return true
                default:
                    return false
                }
            }

            func processEvent(_ event: TaskEvent) {
                guard event.seq > seq else { return }
                seq = event.seq
                if !isTransientKind(event.kind) {
                    needsSnapshot = true
                }
                switch event.payload {
                case let .stream(text, done):
                    bufferedChunk += text
                    if done || ContinuousClock.now - lastChunkFlushTime >= chunkFlushInterval {
                        flushBufferedChunk(done: done)
                    }
                case let .progress(progress):
                    flushBufferedChunk()
                    onProgress(progress)
                case let .diagnostic(record):
                    onDebug(record.displayJSON)
                    if let result = record.toolResult {
                        flushBufferedChunk()
                        onToolResult(AgentToolResult(tool: result.tool, output: result.output, succeeded: result.succeeded))
                    }
                case let .approval(request):
                    flushBufferedChunk()
                    onOperationPlan(request)
                case let .choice(prompt):
                    flushBufferedChunk()
                    onChoice(prompt)
                case let .taskProposal(proposal):
                    flushBufferedChunk()
                    onTaskProposal(proposal)
                default:
                    break
                }
            }

            while true {
                if needsSnapshot {
                    needsSnapshot = false
                    let snapshot = try service.taskSnapshot(taskId: taskID)
                    if previousState != snapshot.state {
                        previousState = snapshot.state
                        onTaskState(snapshot.state.wireValue)
                    }
                    for event in snapshot.events where event.seq > seq {
                        processEvent(event)
                    }
                    let lockDecision = snapshot.state == .awaitingUser && snapshot.events.last(where: { $0.kind == .awaitingUser }).map {
                        if case .lockWait = $0.payload { return true }; return false
                    } == true
                    if !lockDecision && [.completed, .awaitingUser, .awaitingApproval, .failed, .cancelled, .unknown].contains(snapshot.state) {
                        flushBufferedChunk()
                        return [.failed, .unknown].contains(snapshot.state) ? "エラー: \(snapshot.result)" : snapshot.result
                    }
                }
                let waitDuration: TimeInterval = bufferedChunk.isEmpty ? 0.1 : 0.033
                let (pushedEvents, _) = waiter.drainOrWait(timeout: waitDuration)
                for event in pushedEvents {
                    processEvent(event)
                }
                if !bufferedChunk.isEmpty && ContinuousClock.now - lastChunkFlushTime >= chunkFlushInterval {
                    flushBufferedChunk()
                }
                if pushedEvents.isEmpty {
                    needsSnapshot = true
                }
            }
        } catch { return "エラー: \(error.localizedDescription)" }
    }
}
