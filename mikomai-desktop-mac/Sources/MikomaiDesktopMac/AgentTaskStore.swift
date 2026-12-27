import Combine
import Foundation
import AppKit
import MikomaiBindings
import MikomaiDesktopCore

@MainActor
final class AgentTaskStore: ObservableObject {
    private let service: any MikomaiServiceProtocol

    @Published var agentTasks: [NativeAgentTask] = []
    @Published var agentTaskError = ""
    @Published var agentTaskStatusMessage = ""
    @Published var selectedAgentTaskID: String?
    @Published var selectedTaskHistory: [AgentTaskHistoryItem] = []
    @Published var selectedAgentHistoryCanRegisterTask = false
    @Published var selectedAgentHistoryDeterministicSteps: [TaskStep] = []
    @Published var isProcessingTaskRegistrationQueue = false
    @Published var operationAuditText = ""

    var taskRegistrationQueue: [(taskID: String, goal: String, scheduleText: String)] = []
    var agentTaskRevision: UInt64 = 0
    var agentHistoryRequestID: UInt64 = 0

    init(service: any MikomaiServiceProtocol = desktopService) {
        self.service = service
    }

    func history(for taskID: String) throws -> AgentHistory {
        try NativeAgentTasks.history(taskID, service: service)
    }

    func refreshAgentTasks() {
        let revision = agentTaskRevision
        let selectedID = selectedAgentTaskID
        let service = self.service
        Task.detached(priority: .userInitiated) { [weak self] in
            let tasks: [NativeAgentTask]
            do { tasks = try NativeAgentTasks.list(service: service) }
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
                    let history = try NativeAgentTasks.history(targetID, service: service)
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

    func refreshAfterChat() async {
        let historyRevision = agentTaskRevision
        let service = self.service
        do {
            let tasks = try NativeAgentTasks.list(service: service)
            guard agentTaskRevision == historyRevision else { return }
            agentTaskError = ""
            agentTasks = tasks
            if let selectedID = selectedAgentTaskID,
               let selected = tasks.first(where: { $0.id == selectedID }) {
                loadAgentTaskHistory(selected)
            } else if selectedAgentTaskID != nil {
                selectedAgentTaskID = nil
                selectedTaskHistory = []
            }
        } catch {
            guard agentTaskRevision == historyRevision else { return }
            agentTaskError = NativeModel.errorMessage(error)
        }
    }

    func deleteAgentTask(_ task: NativeAgentTask) {
        let service = self.service
        Task {
            do {
                try await NativeAgentTasks.delete(task.id, service: service)
                agentTaskRevision &+= 1
                agentTaskError = ""
                refreshAgentTasks()
            } catch { agentTaskError = NativeModel.errorMessage(error) }
        }
    }

    func deleteAgentTasks(_ tasks: [NativeAgentTask]) {
        guard !tasks.isEmpty else { return }
        if tasks.count == 1 {
            deleteAgentTask(tasks[0])
            return
        }
        let service = self.service
        Task {
            do {
                for task in tasks {
                    try await NativeAgentTasks.delete(task.id, service: service)
                }
                agentTaskRevision &+= 1
                agentTaskError = ""
                refreshAgentTasks()
            } catch { agentTaskError = NativeModel.errorMessage(error) }
        }
    }

    func deleteAllAgentTasks() {
        let service = self.service
        Task {
            do {
                try await NativeAgentTasks.delete(nil, service: service)
                agentTaskRevision &+= 1
                agentTaskError = ""
                refreshAgentTasks()
            } catch { agentTaskError = NativeModel.errorMessage(error) }
        }
    }

    func refreshOperationAudit() {
        do { operationAuditText = NativeAgentTasks.displayOperations(try NativeAgentTasks.operations(service: service)) }
        catch { operationAuditText = NativeModel.errorMessage(error) }
    }

    func loadAgentTaskHistory(_ task: NativeAgentTask) {
        selectedAgentTaskID = task.id
        agentHistoryRequestID &+= 1
        let requestID = agentHistoryRequestID
        let revision = agentTaskRevision
        let taskID = task.id
        let service = self.service
        Task.detached(priority: .userInitiated) { [weak self] in
            do {
                let history = try NativeAgentTasks.history(taskID, service: service)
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

    func enqueueTaskRegistration(
        from task: NativeAgentTask,
        scheduleText: String,
        onStatusUpdate: @escaping @MainActor (String, Bool) -> Void,
        onRegistered: @escaping @MainActor () -> Void
    ) {
        let trimmed = scheduleText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        taskRegistrationQueue.append((taskID: task.id, goal: task.goal, scheduleText: trimmed))
        let pendingCount = taskRegistrationQueue.count + (isProcessingTaskRegistrationQueue ? 1 : 0)
        agentTaskError = ""
        agentTaskStatusMessage = "タスク「\(task.goal)」の登録を受け付けました（キュー処理中: \(pendingCount)件）。"
        onStatusUpdate(agentTaskStatusMessage, false)
        processNextTaskRegistration(onStatusUpdate: onStatusUpdate, onRegistered: onRegistered)
    }

    private func processNextTaskRegistration(
        onStatusUpdate: @escaping @MainActor (String, Bool) -> Void,
        onRegistered: @escaping @MainActor () -> Void
    ) {
        guard !isProcessingTaskRegistrationQueue, !taskRegistrationQueue.isEmpty else { return }
        isProcessingTaskRegistrationQueue = true
        let item = taskRegistrationQueue.removeFirst()
        let service = self.service
        Task.detached(priority: .userInitiated) { [weak self] in
            let outcome: Result<String, Error>
            do {
                let change = try await NativeAgentTasks.registerTask(item.taskID, scheduleText: item.scheduleText, service: service)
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
                    onStatusUpdate(message, true)
                    NSSound.beep()
                    onRegistered()
                case let .failure(error):
                    let message = "タスク「\(item.goal)」の登録に失敗しました: \(NativeModel.errorMessage(error))"
                    self.agentTaskError = message
                    self.agentTaskStatusMessage = ""
                    onStatusUpdate(message, true)
                    NSSound.beep()
                }
                self.processNextTaskRegistration(onStatusUpdate: onStatusUpdate, onRegistered: onRegistered)
            }
        }
    }
}
