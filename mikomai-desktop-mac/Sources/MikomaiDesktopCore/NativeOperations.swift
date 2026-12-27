import Foundation
import MikomaiBindings

public enum NativeOperations {
    public static func create(connectionID: String, proposal: String, rationale: String, service: any MikomaiServiceProtocol = desktopService) async throws -> OperationPlanRecord {
        let taskID = try service.submit(command: .createOperationPlan(connectionId: connectionID, proposal: proposal, rationale: rationale))
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed:
                for event in snapshot.events.reversed() {
                    if case let .approval(request) = event.payload { return try plan(request.id, service: service) }
                }
                throw AppError.Failure(code: .internal, retryable: false, userMessage: "Created operation plan missing")
            case .failed: throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "操作計画の作成が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "操作計画の作成結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
    public static func plan(_ id: String, service: any MikomaiServiceProtocol = desktopService) throws -> OperationPlanRecord {
        guard case let .operationPlan(record) = try service.query(query: .operationPlan(planId: id)) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Unexpected operation plan response")
        }
        return record
    }
    public static func configCommand(deviceType: String, service: any MikomaiServiceProtocol = desktopService) throws -> String {
        guard case let .configCommand(command) = try service.query(query: .configCommand(deviceType: deviceType)) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Config取得コマンドを解決できませんでした。")
        }
        return command
    }
    public static func readBeforeConfig(connectionID: String, deviceType: String, service: any MikomaiServiceProtocol = desktopService) async throws -> String {
        let command = try configCommand(deviceType: deviceType, service: service)
        let taskID = try service.submit(command: .readDevice(target: connectionID, commands: [command], timeoutSeconds: 60))
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed:
                if let data = snapshot.result.data(using: .utf8),
                   let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                   let output = object["output"] as? String {
                    return output
                }
                return snapshot.result
            case .failed:
                throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result.isEmpty ? "現状のConfig取得に失敗しました。" : snapshot.result)
            case .cancelled:
                throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "現状のConfig取得が中止されました。")
            case .unknown:
                throw AppError.Failure(code: .unknown, retryable: false, userMessage: "現状のConfig取得結果を確認できませんでした。")
            default:
                try await Task.sleep(nanoseconds: 20_000_000)
            }
        }
    }
    public static func reject(_ id: String, hash: String, service: any MikomaiServiceProtocol = desktopService) async throws -> OperationPlanRecord {
        let taskID = try service.submit(command: .rejectOperation(planId: id, planHash: hash))
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed: return try plan(id, service: service)
            case .failed: throw AppError.Failure(code: .invalidState, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "操作計画の却下が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "操作計画の却下結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
    public static func approve(_ id: String, hash: String, service: any MikomaiServiceProtocol = desktopService) async throws -> OperationPlanRecord {
        let taskID = try service.submit(command: .approveOperation(planId: id, planHash: hash))
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed: return try plan(id, service: service)
            case .failed: throw AppError.Failure(code: .invalidState, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "操作計画の承認が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "操作計画の承認結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
}
