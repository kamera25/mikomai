import Foundation
import Testing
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
        try NativePersistence.save(settings, collection: "settings")
        let restoredSettings: DesktopSettings? = try NativePersistence.load("settings")
        #expect(restoredSettings == settings)

        #expect(throws: NativeStoreError.self) {
            try NativePersistence.save(["password": "must-not-persist"], collection: "settings")
        }
        let unchanged: DesktopSettings? = try NativePersistence.load("settings")
        #expect(unchanged == settings)
        #expect(throws: NativeStoreError.self) {
            let _: DesktopSettings? = try NativePersistence.load("settings; DELETE sessions")
        }
    }

    @Test(.enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_TEST_STORAGE_REOPEN"] == "1"))
    func reopensDataSavedByAPreviousProcess() throws {
        let snapshot: ChatSessionState? = try NativeSessions.load()
        #expect(snapshot?.sessions.first?.title == "日本語の会話\n引用符\"")
        #expect(snapshot?.sessions.first?.messages.first?.text == "VLAN 設定\n\"確認\"")
        #expect(snapshot?.activeSessionID == snapshot?.sessions.first?.id)
        let connections = try NativeConnections.load()
        #expect(connections.first?.host == "192.0.2.1")
        let settings: DesktopSettings? = try NativePersistence.load("settings")
        #expect(settings?.documentsDirectory == "/資料")
        #expect(settings?.temperature == 0.3)
    }
}
