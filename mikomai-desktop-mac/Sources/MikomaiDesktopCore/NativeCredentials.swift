import Foundation
import MikomaiBindings

public enum NativeCredentials {
    @discardableResult
    public static func update(id: String, password: String?, enablePassword: String?, service: any MikomaiServiceProtocol = desktopService) async throws -> String {
        let taskID = try service.submit(command: .updateCredentials(update: CredentialUpdate(connectionId: id, password: password, enablePassword: enablePassword)))
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed: return taskID
            case .failed: throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "認証情報の更新が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "認証情報の更新結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }

    @discardableResult
    public static func updateSnmp(
        id: String,
        community: String?,
        authPassphrase: String?,
        privPassphrase: String?,
        service: any MikomaiServiceProtocol = desktopService
    ) async throws -> String {
        let taskID = try service.submit(
            command: .updateSnmpCredentials(
                update: SnmpCredentialUpdate(
                    connectionId: id,
                    community: community,
                    authPassphrase: authPassphrase,
                    privPassphrase: privPassphrase
                )
            )
        )
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed: return taskID
            case .failed: throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "SNMP 認証情報の更新が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "SNMP 認証情報の更新結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
}
