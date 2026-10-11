import Foundation
import MikomaiBindings

public enum NativeWatches {
    public static func load(service: MikomaiService = desktopService) throws -> [WatchDefinition] {
        guard case let .watches(definitions) = try service.query(query: .loadWatches) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "監視設定を取得できませんでした。")
        }
        return definitions
    }

    public static func cpuProgram(device: String, interval: Int, threshold: Double, message: String) -> WatchProgram {
        WatchProgram(version: 1, schedule: WatchSchedule(every: "\(interval)s"), steps: [
            .probe(record: WatchCallStep(id: "cpu", call: .getState, args: WatchStateArgs(device: device, resource: .cpu))),
            .condition(record: WatchWhenStep(when: WatchComparison(left: WatchReference(path: "cpu.usage"), operator: .gt, right: threshold), thenActions: [WatchNotificationAction(call: "notify", args: WatchNotificationArgs(message: message))]))
        ])
    }

    @discardableResult
    public static func mutate(_ mutation: WatchMutation, service: MikomaiService = desktopService) async throws -> WatchChangeRecord {
        let id = try service.submit(command: .mutateWatch(mutation: mutation))
        while true {
            let snapshot = try service.taskSnapshot(taskId: id)
            switch snapshot.state {
            case .completed:
                guard let change = snapshot.events.compactMap({ event -> WatchChangeRecord? in
                    if case let .watchChange(change) = event.payload { return change }
                    return nil
                }).last else {
                    throw AppError.Failure(code: .internal, retryable: false, userMessage: "監視設定の更新結果がありません。")
                }
                return change
            case .failed: throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "監視設定の更新が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "監視設定の更新結果を確認できませんでした。")
            default: try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
}
