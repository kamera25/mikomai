import Foundation
import MikomaiBindings

public struct ConnectionTestResult: Equatable, Sendable {
    public let succeeded: Bool
    public let cancelled: Bool
    public let message: String

    public init(succeeded: Bool, cancelled: Bool = false, message: String) {
        self.succeeded = succeeded
        self.cancelled = cancelled
        self.message = message
    }
}

public enum NativeConnections {
    public static func load(service: any MikomaiServiceProtocol = desktopService) throws -> [SavedConnection] {
        guard case let .connections(records) = try service.query(query: .loadConnections) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Connection query returned a different result")
        }
        return try records.map { try SavedConnection(record: $0) }
    }
    public static func save(_ connections: [SavedConnection], service: any MikomaiServiceProtocol = desktopService) throws {
        let taskId = try service.submit(command: .saveConnections(connections: connections.map(\.nativeRecord)))
        try NativeTaskCompletion.waitForStore(taskId: taskId, service: service)
    }
    public static func test(
        _ connection: SavedConnection,
        password: String? = nil,
        enablePassword: String? = nil,
        timeoutSeconds: UInt32 = 15,
        onTaskID: (@Sendable (String) -> Void)? = nil,
        service: any MikomaiServiceProtocol = desktopService
    ) async -> ConnectionTestResult {
        let request = ConnectionTestRequest(
            connection: connection.nativeRecord,
            password: password,
            enablePassword: enablePassword,
            timeoutSeconds: timeoutSeconds
        )
        let taskID: String
        do {
            taskID = try service.submit(command: .testConnection(request: request))
        } catch {
            return ConnectionTestResult(succeeded: false, message: error.localizedDescription)
        }
        onTaskID?(taskID)
        while true {
            if Task.isCancelled {
                try? service.cancel(taskId: taskID)
                return ConnectionTestResult(succeeded: false, cancelled: true, message: "接続テストを中止しました。")
            }
            let snapshot: Snapshot
            do {
                snapshot = try service.taskSnapshot(taskId: taskID)
            } catch {
                return ConnectionTestResult(succeeded: false, message: error.localizedDescription)
            }
            switch snapshot.state {
            case .completed:
                return ConnectionTestResult(
                    succeeded: true,
                    message: snapshot.result.isEmpty ? "ログインに成功しました。" : snapshot.result
                )
            case .failed:
                return ConnectionTestResult(
                    succeeded: false,
                    message: snapshot.result.isEmpty ? "接続テストに失敗しました。" : snapshot.result
                )
            case .cancelled:
                return ConnectionTestResult(succeeded: false, cancelled: true, message: "接続テストを中止しました。")
            case .unknown:
                return ConnectionTestResult(
                    succeeded: false,
                    message: snapshot.result.isEmpty ? "接続テストの結果を確認できませんでした。" : snapshot.result
                )
            default:
                do {
                    try await Task.sleep(nanoseconds: 10_000_000)
                } catch {
                    try? service.cancel(taskId: taskID)
                    return ConnectionTestResult(succeeded: false, cancelled: true, message: "接続テストを中止しました。")
                }
            }
        }
    }
    public static func cancelTest(taskID: String, service: any MikomaiServiceProtocol = desktopService) {
        try? service.cancel(taskId: taskID)
    }
    /// Execute `show version` (or `show environment` on Yamaha) for a saved device
    /// so Rust ingests its system info into the graph DB.
    @discardableResult
    public static func fetchVersion(
        for connection: SavedConnection,
        timeoutSeconds: UInt32 = 20,
        service: any MikomaiServiceProtocol = desktopService
    ) async -> Result<String, Error> {
        let command: String
        if case let .versionCommand(cmd) = NativeQueries.request(.versionCommand(deviceType: connection.deviceType)) {
            command = cmd
        } else {
            command = "show version"
        }
        let taskID: String
        do {
            taskID = try service.submit(command: .readDevice(
                target: connection.id.uuidString,
                commands: [command],
                timeoutSeconds: timeoutSeconds
            ))
        } catch {
            return .failure(error)
        }
        while true {
            if Task.isCancelled {
                try? service.cancel(taskId: taskID)
                return .failure(CancellationError())
            }
            let snapshot: Snapshot
            do {
                snapshot = try service.taskSnapshot(taskId: taskID)
            } catch {
                return .failure(error)
            }
            switch snapshot.state {
            case .completed:
                return .success(snapshot.result)
            case .failed, .cancelled, .unknown:
                let message = snapshot.result.isEmpty ? "機器情報の取得に失敗しました。" : snapshot.result
                return .failure(AppError.Failure(code: .internal, retryable: false, userMessage: message))
            default:
                do {
                    try await Task.sleep(nanoseconds: 20_000_000)
                } catch {
                    try? service.cancel(taskId: taskID)
                    return .failure(error)
                }
            }
        }
    }
}

enum NativeTaskCompletion {
    static func waitForStore(taskId: String, service: any MikomaiServiceProtocol = desktopService) throws {
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskId)
            switch snapshot.state {
            case .completed: return
            case .failed:
                throw AppError.Failure(code: .storage, retryable: false, userMessage: snapshot.result)
            case .cancelled:
                throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "データの保存が中止されました。")
            case .unknown:
                throw AppError.Failure(code: .unknown, retryable: false, userMessage: "データの保存結果を確認できませんでした。")
            default: Thread.sleep(forTimeInterval: 0.005)
            }
        }
    }
}
