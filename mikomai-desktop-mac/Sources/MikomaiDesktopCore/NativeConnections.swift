import Foundation
import MikomaiBindings

public enum NativeConnections {
    public static func load() throws -> [SavedConnection] {
        guard case let .connections(records) = try desktopService.query(query: .loadConnections) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Connection query returned a different result")
        }
        return try records.map { try SavedConnection(record: $0) }
    }
    public static func save(_ connections: [SavedConnection]) throws {
        let taskId = try desktopService.submit(command: .saveConnections(connections: connections.map(\.nativeRecord)))
        try NativeTaskCompletion.waitForStore(taskId: taskId)
    }
}

enum NativeTaskCompletion {
    static func waitForStore(taskId: String) throws {
        while true {
            let snapshot = try desktopService.taskSnapshot(taskId: taskId)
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
