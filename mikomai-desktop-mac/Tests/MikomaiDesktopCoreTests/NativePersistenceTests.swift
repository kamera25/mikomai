import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

// Run against an explicitly isolated database, never the user's application DB.
@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_GRAPH_DB_PATH"]?.contains("mikomai-test-") == true))
struct NativePersistenceTests {
    @Test func savesSessionsConnectionsAndSettingsThroughRust() throws {
        var session = ChatSession(title: "日本語の会話\n引用符\"", messages: [ChatMessage(role: .user, text: "VLAN 設定\n\"確認\"")], updatedAt: Date(timeIntervalSinceReferenceDate: 1234))
        var assistant = ChatMessage(role: .assistant, text: "観測完了", attachments: ["note.md"])
        assistant.agentGoal = "日本語の目標"
        assistant.agentProgress = [AgentProgressEntry(phase: "確認", nextAction: "保存", detail: "詳細")]
        var result = AgentToolResult(tool: "self_ping", output: "measured output", succeeded: true, command: "ping 192.0.2.1", sessionID: session.id, messageID: assistant.id)
        result.isHistorical = false
        assistant.probeResults = [result]
        session.messages.append(assistant)
        let snapshot = ChatSessionState(sessions: [session], activeSessionID: session.id)
        try NativeSessions.save(snapshot)
        let restored: ChatSessionState? = try NativeSessions.load()
        #expect(restored == snapshot)

        let connections = [SavedConnection(name: "router", host: "192.0.2.1")]
        try NativeConnections.save(connections)
        let restoredConnections = try NativeConnections.load()
        #expect(restoredConnections == connections)

        let settings = DesktopSettings(temperature: 0.3, modelPath: "/models/test.gguf", documentsDirectory: "/資料", knowledgeDirectory: "/knowledge")
        try NativeSettings.save(settings)
        let restoredSettings: DesktopSettings? = try NativeSettings.load()
        #expect(restoredSettings == settings)

        var invalid = settings
        invalid.temperature = .infinity
        #expect(throws: AppError.self) { try NativeSettings.save(invalid) }
        let unchanged = try NativeSettings.load()
        #expect(unchanged == settings)
    }

    @Test(.enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_TEST_STORAGE_REOPEN"] == "1"))
    func reopensDataSavedByAPreviousProcess() throws {
        let snapshot: ChatSessionState? = try NativeSessions.load()
        #expect(snapshot?.sessions.first?.title == "日本語の会話\n引用符\"")
        #expect(snapshot?.sessions.first?.messages.first?.text == "VLAN 設定\n\"確認\"")
        #expect(snapshot?.activeSessionID == snapshot?.sessions.first?.id)
        let connections = try NativeConnections.load()
        #expect(connections.first?.host == "192.0.2.1")
        let settings: DesktopSettings? = try NativeSettings.load()
        #expect(settings?.documentsDirectory == "/資料")
        #expect(settings?.temperature == 0.3)
    }
}
