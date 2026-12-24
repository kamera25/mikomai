import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

private final class MockMikomaiService: MikomaiServiceProtocol, @unchecked Sendable {
    private let lock = NSLock()
    private var settingsRecord: SettingsRecord?
    private var sessionState: SessionStateRecord?
    private var connectionRecords: [ConnectionRecord] = []
    private var snapshots: [String: Snapshot] = [:]
    private var nextTaskNumber = 1
    var dispatchResult: DispatchMode = .agent
    private(set) var submittedCommands: [Command] = []
    private(set) var cancelledTaskIDs: [String] = []

    func submit(command: Command) throws -> String {
        lock.lock()
        defer { lock.unlock() }
        submittedCommands.append(command)
        let id = "mock-task-\(nextTaskNumber)"
        nextTaskNumber += 1
        switch command {
        case let .saveSettings(settings):
            settingsRecord = settings
        case let .saveSessions(state):
            sessionState = state
        case let .saveConnections(connections):
            connectionRecords = connections
        default:
            break
        }
        snapshots[id] = Snapshot(taskId: id, state: .completed, seq: 1, result: "ok", events: [])
        return id
    }

    func query(query: Query) throws -> QueryResponse {
        lock.lock()
        defer { lock.unlock() }
        switch query {
        case .loadSettings:
            return .settings(settings: settingsRecord)
        case .loadSessions:
            return .sessions(state: sessionState)
        case .loadConnections:
            return .connections(connections: connectionRecords)
        case .dispatch:
            return .dispatch(mode: dispatchResult)
        case let .task(taskId):
            guard let snapshot = snapshots[taskId] else {
                throw AppError.Failure(code: .notFound, retryable: false, userMessage: "task not found")
            }
            return .task(snapshot: snapshot)
        default:
            throw AppError.Failure(code: .invalidInput, retryable: false, userMessage: "unexpected mock query")
        }
    }

    func resume(taskId: String) throws {}

    func cancel(taskId: String) throws {
        lock.lock()
        defer { lock.unlock() }
        cancelledTaskIDs.append(taskId)
    }

    func subscribe(listener: EventListener) {}
}

@Suite struct ServiceInjectionTests {
    @Test func settingsSessionsAndConnectionsUseInjectedService() throws {
        let mock = MockMikomaiService()

        let settings = DesktopSettings(
            historyLimit: 8,
            temperature: 0.25,
            modelPath: "/tmp/mock.gguf",
            documentsDirectory: "/tmp/docs",
            knowledgeDirectory: "/tmp/knowledge"
        )
        try NativeSettings.save(settings, service: mock)
        #expect(try NativeSettings.load(service: mock) == settings)

        let session = ChatSession(
            title: "DIテスト",
            messages: [ChatMessage(role: .user, text: "状態確認")]
        )
        let state = ChatSessionState(sessions: [session], activeSessionID: session.id)
        try NativeSessions.save(state, service: mock)
        #expect(try NativeSessions.load(service: mock) == state)

        let connection = SavedConnection(name: "core-r1", host: "192.0.2.10")
        try NativeConnections.save([connection], service: mock)
        #expect(try NativeConnections.load(service: mock) == [connection])

        mock.dispatchResult = .worker
        #expect(try NativeDispatch.mode("VLANとは", deviceNames: ["core-r1"], service: mock) == .worker)

        let snapshot = try mock.taskSnapshot(taskId: "mock-task-1")
        #expect(snapshot.state == .completed)
    }
}
