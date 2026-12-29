import Foundation
import Testing
@testable import MikomaiDesktopCore

struct ChatMessageFeedbackTests {
    @Test func precedingUserMessageFindsNearestPriorUserPrompt() {
        let u1 = ChatMessage(role: .user, text: "最初の質問")
        let a1 = ChatMessage(role: .assistant, text: "最初の回答")
        let u2 = ChatMessage(role: .user, text: "VLANの設定方法は？", attachments: ["config.txt"])
        let a2 = ChatMessage(role: .assistant, text: "F220では次のように設定します。")
        let messages = [u1, a1, u2, a2]

        #expect(ChatMessageFeedbackLogger.precedingUserMessage(for: a2.id, in: messages)?.id == u2.id)
        #expect(ChatMessageFeedbackLogger.precedingUserMessage(for: u1.id, in: messages) == nil)
        #expect(ChatMessageFeedbackLogger.precedingUserMessage(for: UUID(), in: messages) == nil)
    }

    @Test func makeEntryAndAppendWritesValidJSONLAndLoadsLatestRatings() throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("mikomai-feedback-tests-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let logURL = ChatMessageFeedbackLogger.defaultLogURL(appDataDirectory: tempDir)

        let sessionID = UUID()
        let userMessage = ChatMessage(role: .user, text: "192.168.1.1にpingして", attachments: ["memo.txt"])
        var assistantMessage = ChatMessage(role: .assistant, text: "pingに失敗しました。")
        assistantMessage.agentGoal = "192.168.1.1への疎通確認"
        assistantMessage.agentProgress = [
            AgentProgressEntry(phase: "観察", nextAction: "pingを実行", detail: "対象: 192.168.1.1")
        ]
        assistantMessage.probeResults = [
            AgentToolResult(tool: "ping", output: "100% packet loss", succeeded: false, command: "ping -c 4 192.168.1.1")
        ]

        let goodEntry = ChatMessageFeedbackLogger.makeEntry(
            rating: .good,
            message: assistantMessage,
            precedingUserMessage: userMessage,
            sessionID: sessionID,
            sessionTitle: "疎通確認"
        )
        let badEntry = ChatMessageFeedbackLogger.makeEntry(
            rating: .bad,
            message: assistantMessage,
            precedingUserMessage: userMessage,
            sessionID: sessionID,
            sessionTitle: "疎通確認"
        )

        try ChatMessageFeedbackLogger.append(goodEntry, to: logURL)
        try "not-json\n".data(using: .utf8)!.write(to: tempDir.appendingPathComponent("tmp.txt"))
        try ChatMessageFeedbackLogger.append(badEntry, to: logURL)

        let rawLines = try String(contentsOf: logURL, encoding: .utf8)
            .split(whereSeparator: \.isNewline)
            .map(String.init)
        #expect(rawLines.count == 2)
        #expect(rawLines[1].contains("\"rating\":\"bad\""))
        #expect(rawLines[1].contains("\"user_prompt\":\"192.168.1.1にpingして\""))
        #expect(rawLines[1].contains("\"assistant_response\":\"pingに失敗しました。\""))
        #expect(rawLines[1].contains("\"probe_results\""))
        #expect(rawLines[1].contains("\"agent_progress\""))

        let ratings = ChatMessageFeedbackLogger.loadLatestRatings(from: logURL)
        #expect(ratings[assistantMessage.id] == .bad)
    }

    @Test func loadLatestRatingsReturnsEmptyForMissingFile() {
        let missing = FileManager.default.temporaryDirectory
            .appendingPathComponent("nonexistent-\(UUID().uuidString)/feedback-logs.jsonl")
        #expect(ChatMessageFeedbackLogger.loadLatestRatings(from: missing).isEmpty)
    }

    @Test func messageTaskIDStoreSavesAndLoadsTaskIDsAndFeedbackIncludesTaskID() throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("mikomai-task-id-tests-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let messageID = UUID()
        let taskID = "task-abc-123"
        let storeURL = MessageTaskIDStore.defaultURL(appDataDirectory: tempDir)
        try MessageTaskIDStore.save([messageID: taskID], to: storeURL)
        #expect(MessageTaskIDStore.load(from: storeURL)[messageID] == taskID)

        let message = ChatMessage(id: messageID, role: .assistant, text: "テスト回答")
        let entry = ChatMessageFeedbackLogger.makeEntry(
            rating: .bad,
            message: message,
            precedingUserMessage: nil,
            sessionID: nil,
            sessionTitle: nil,
            taskID: taskID,
            comment: "  VLAN IDの範囲が誤っている  "
        )
        let line = try ChatMessageFeedbackLogger.encodeJSONLine(entry)
        #expect(line.contains("\"task_id\":\"task-abc-123\""))
        #expect(line.contains("\"comment\":\"VLAN IDの範囲が誤っている\""))

        let blankCommentEntry = ChatMessageFeedbackLogger.makeEntry(
            rating: .bad,
            message: message,
            precedingUserMessage: nil,
            sessionID: nil,
            sessionTitle: nil,
            taskID: taskID,
            comment: "   \n  "
        )
        #expect(blankCommentEntry.comment == nil)
        let blankLine = try ChatMessageFeedbackLogger.encodeJSONLine(blankCommentEntry)
        #expect(!blankLine.contains("\"comment\""))
    }

    @Test func progressOnlyAgentMessageSupportsCopyAndFeedback() {
        var message = ChatMessage(role: .assistant, text: "")
        message.agentGoal = "NakaokuGW でDownになっているインターフェースをポート収容図で書いて"
        message.agentProgress = [
            AgentProgressEntry(phase: "準備", nextAction: "", detail: "Agentを起動しています"),
            AgentProgressEntry(phase: "確認待ち", nextAction: "確認事項に回答", detail: "追加の情報が必要です"),
        ]

        let copyText = ChatMessageFeedbackLogger.copyableText(for: message)
        #expect(copyText.contains("目的: NakaokuGW でDownになっているインターフェースをポート収容図で書いて"))
        #expect(copyText.contains("1. 準備"))
        #expect(copyText.contains("2. 確認待ち - 確認事項に回答"))
        #expect(copyText.contains("追加の情報が必要です"))
        #expect(ChatMessageFeedbackLogger.canSubmitFeedback(for: message))

        let emptyMessage = ChatMessage(role: .assistant, text: "")
        #expect(!ChatMessageFeedbackLogger.canSubmitFeedback(for: emptyMessage))
    }
}
