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

    public static func start(service: MikomaiService = desktopService) async throws {
        try requireSuccess(await wait(service.submit(command: .startWatch), service: service))
    }
    public static func stop(service: MikomaiService = desktopService) async throws {
        try requireSuccess(await wait(service.submit(command: .stopWatch), service: service))
    }
    public static func run(id: String, service: MikomaiService = desktopService) async throws -> WatchRunResult {
        let snapshot = try await wait(service.submit(command: .runWatch(watchId: id)), service: service)
        if let result = snapshot.events.compactMap({ event -> WatchRunResult? in
            if case let .watchRun(result) = event.payload { return result }; return nil
        }).last { return result }
        try requireSuccess(snapshot)
        throw AppError.Failure(code: .internal, retryable: false, userMessage: "監視の実行結果がありません。")
    }
    @discardableResult
    public static func mutate(_ mutation: WatchMutation, service: MikomaiService = desktopService) async throws -> WatchChangeRecord {
        let snapshot = try await wait(service.submit(command: .mutateWatch(mutation: mutation)), service: service)
        try requireSuccess(snapshot)
        guard let change = snapshot.events.compactMap({ event -> WatchChangeRecord? in
            if case let .watchChange(change) = event.payload { return change }; return nil
        }).last else { throw AppError.Failure(code: .internal, retryable: false, userMessage: "監視設定の更新結果がありません。") }
        return change
    }
    private static func wait(_ id: String, service: MikomaiService) async throws -> Snapshot {
        while true {
            let snapshot = try service.taskSnapshot(taskId: id)
            if [.completed, .failed, .cancelled, .unknown].contains(snapshot.state) { return snapshot }
            try await Task.sleep(nanoseconds: 5_000_000)
        }
    }
    private static func requireSuccess(_ snapshot: Snapshot) throws {
        switch snapshot.state {
        case .completed: return
        case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "監視処理が中止されました。")
        case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "監視処理の結果を確認できませんでした。")
        default: throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result)
        }
    }
}
