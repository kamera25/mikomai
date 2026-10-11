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
        #expect(tasks.allSatisfy { $0.goal.hasPrefix("契約の履歴") && $0.eventCount == 1 })
        #expect(tasks.first?.lastEventAt == "2026-10-01T00:00:06+00:00")
        do {
            _ = try service.submit(command: .deleteAgentTask(taskId: "bad-id"))
            Issue.record("Invalid task ID was registered")
        } catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput); #expect(!retryable) }
        let id = try #require(tasks.first?.id)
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
