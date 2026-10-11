import Foundation
import MikomaiBindings

public enum NativeAgentTasks {
    public static func list(service: MikomaiService = desktopService) throws -> [NativeAgentTask] {
        guard case let .agentTasks(tasks) = try service.query(query: .agentTasks) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Unexpected agent tasks response")
        }
        return tasks.map(NativeAgentTask.init(record:))
    }
    public static func history(_ id: String, service: MikomaiService = desktopService) throws -> AgentHistory {
        guard case let .agentHistory(history) = try service.query(query: .agentHistory(taskId: id)) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Unexpected agent history response")
        }
        return history
    }
    public static func operations(service: MikomaiService = desktopService) throws -> [OperationAuditRecord] {
        guard case let .operationAudit(records) = try service.query(query: .operationAudit) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Unexpected operation audit response")
        }
        return records
    }
    public static func displayOperations(_ records: [OperationAuditRecord]) -> String {
        records.map { record in
            let operation = record.operationClass == .change ? "変更" : "読み取り"
            return "\(record.timestamp) · \(record.toolId) · \(operation) · \(record.outcome)\n" +
                (record.target.map { "対象: \($0)\n" } ?? "") + StructuredValueDisplay.text(record.details)
        }.joined(separator: "\n\n")
    }
    @discardableResult
    public static func delete(_ id: String?, service: MikomaiService = desktopService) async throws -> String {
        let taskID = try service.submit(command: id.map { .deleteAgentTask(taskId: $0) } ?? .deleteAllAgentTasks)
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed: return taskID
            case .failed: throw AppError.Failure(code: .storage, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "履歴の削除が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "履歴の削除結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
}
