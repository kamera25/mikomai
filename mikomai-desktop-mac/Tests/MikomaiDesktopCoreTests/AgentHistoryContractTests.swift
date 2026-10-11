import Foundation
import Testing
import MikomaiBindings
import MikomaiDesktopCore

@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_TEST_HISTORY_CONTRACT"] == "1"))
struct AgentHistoryContractTests {
    @Test func typedSummaryAndDurableDeletionKeepScheduledTasks() async throws {
        let service = MikomaiService()
        let tasks = try NativeAgentTasks.list(service: service)
        #expect(tasks.count == 7)
        #expect(tasks.map(\.status) == [.unknown, .failed, .completed, .awaitingInput, .awaitingApproval, .running, .pending])
        #expect(tasks.allSatisfy { $0.goal.hasPrefix("契約の履歴") && $0.eventCount == 11 })
        #expect(tasks.first?.lastEventAt == "2026-10-01T00:00:06+00:00")
        do {
            _ = try service.submit(command: .deleteAgentTask(taskId: "bad-id"))
            Issue.record("Invalid task ID was registered")
        } catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput); #expect(!retryable) }
        let id = try #require(tasks.first?.id)
        let history = try NativeAgentTasks.history(id, service: service)
        #expect(history.initialPrompt == "最初の依頼\nVLAN 100を確認してください")
        #expect(history.events.count == 11)
        let items = AgentTaskHistoryPresentation.items(from: history)
        #expect(items[0].timestamp == nil && items[0].detail == history.summary.goal)
        #expect(items[2].detail.contains("18446744073709551615"))
        #expect(items[4].detail == "vlan database" && items[5].icon == .failed)
        #expect(items[7].title == "状態 (計画)" && items[7].icon == .running)
        #expect(items[10].title == "custom_extension_event")
        let audits = try NativeAgentTasks.operations(service: service)
        #expect(audits.count == 1 && audits[0].operationClass == .change)
        let displayed = NativeAgentTasks.displayOperations(audits)
        #expect(displayed.contains("[REDACTED]") && !displayed.contains("fixture-secret"))
        #expect(displayed.contains("18446744073709551615"))
        for (query, expected) in [(Query.agentHistory(taskId: "bad-id"), ErrorCode.invalidInput), (.agentHistory(taskId: UUID().uuidString), .notFound)] {
            do { _ = try service.query(query: query); Issue.record("history error accepted") }
            catch let AppError.Failure(code, retryable, _) { #expect(code == expected); #expect(!retryable) }
        }
        let deletion = try await NativeAgentTasks.delete(id, service: service)
        #expect(try service.taskSnapshot(taskId: deletion).state == .completed)
        #expect(try NativeAgentTasks.list(service: service).map(\.id) == tasks.dropFirst().map(\.id))
        let all = try await NativeAgentTasks.delete(nil, service: service)
        let reader = MikomaiService()
        #expect(try NativeAgentTasks.list(service: reader).isEmpty)
        #expect(try reader.taskSnapshot(taskId: deletion).state == .completed)
        #expect(try reader.taskSnapshot(taskId: all).state == .completed)
        #expect(service.legacyInvoke(op: "mikomai_agent_task_list", args: [], listener: nil).status != 0)
    }
}
