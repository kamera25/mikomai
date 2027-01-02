import Foundation
import MikomaiBindings

public struct FactIntentPruneResult: Decodable, Sendable, Equatable {
    public let deletedFacts: UInt64
    public let deletedSnapshots: UInt64

    enum CodingKeys: String, CodingKey {
        case deletedFacts = "deleted_facts"
        case deletedSnapshots = "deleted_snapshots"
    }

    public init(deletedFacts: UInt64, deletedSnapshots: UInt64) {
        self.deletedFacts = deletedFacts
        self.deletedSnapshots = deletedSnapshots
    }
}

public enum NativeFactIntentGraph {
    public static func load(
        includeInvalid: Bool = true,
        limit: UInt32 = 200,
        runFilterID: String? = nil,
        service: any MikomaiServiceProtocol = desktopService
    ) throws -> FactIntentGraphSnapshot {
        guard case let .factIntentGraph(graph) = try service.query(
            query: .factIntentGraph(
                includeInvalid: includeInvalid,
                limit: limit,
                runFilterId: runFilterID
            )
        ) else {
            throw AppError.Failure(
                code: .internal,
                retryable: false,
                userMessage: "Unexpected fact/intent graph response"
            )
        }
        return graph
    }

    public static func loadFactHistory(
        factType: String,
        subjectID: String,
        dedupKey: String,
        limit: UInt32 = 20,
        service: any MikomaiServiceProtocol = desktopService
    ) throws -> [FactHistoryEntryRecord] {
        guard case let .factHistory(entries) = try service.query(
            query: .factHistory(
                factType: factType,
                subjectId: subjectID,
                dedupKey: dedupKey,
                limit: limit
            )
        ) else {
            throw AppError.Failure(
                code: .internal,
                retryable: false,
                userMessage: "Unexpected fact history response"
            )
        }
        return entries
    }

    public static func loadSnapshotHistory(
        deviceID: String?,
        sourceKind: String,
        rawCommand: String?,
        limit: UInt32 = 20,
        service: any MikomaiServiceProtocol = desktopService
    ) throws -> [SnapshotHistoryEntryRecord] {
        guard case let .snapshotHistory(entries) = try service.query(
            query: .snapshotHistory(
                deviceId: deviceID,
                sourceKind: sourceKind,
                rawCommand: rawCommand,
                limit: limit
            )
        ) else {
            throw AppError.Failure(
                code: .internal,
                retryable: false,
                userMessage: "Unexpected snapshot history response"
            )
        }
        return entries
    }

    public static func prune(
        retentionSeconds: Int64 = 0,
        keepSnapshotsPerKey: UInt32 = 2,
        service: any MikomaiServiceProtocol = desktopService
    ) async throws -> FactIntentPruneResult {
        let taskID = try service.submit(
            command: .pruneFactIntent(
                retentionSec: retentionSeconds,
                keepSnapshotsPerKey: keepSnapshotsPerKey
            )
        )
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskID)
            switch snapshot.state {
            case .completed:
                guard let data = snapshot.result.data(using: .utf8),
                      let result = try? JSONDecoder().decode(FactIntentPruneResult.self, from: data) else {
                    throw AppError.Failure(
                        code: .internal,
                        retryable: false,
                        userMessage: "失効整理の結果を取得できませんでした。"
                    )
                }
                return result
            case .failed:
                throw AppError.Failure(code: .storage, retryable: false, userMessage: snapshot.result)
            case .cancelled:
                throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "失効整理が中止されました。")
            case .unknown:
                throw AppError.Failure(code: .unknown, retryable: false, userMessage: "失効整理の結果を確認できませんでした。")
            default:
                try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
    }
}
