import Foundation
import MikomaiBindings

public enum NativeFactIntentGraph {
    public static func load(
        includeInvalid: Bool = true,
        limit: UInt32 = 200,
        service: any MikomaiServiceProtocol = desktopService
    ) throws -> FactIntentGraphSnapshot {
        guard case let .factIntentGraph(graph) = try service.query(
            query: .factIntentGraph(includeInvalid: includeInvalid, limit: limit)
        ) else {
            throw AppError.Failure(
                code: .internal,
                retryable: false,
                userMessage: "Unexpected fact/intent graph response"
            )
        }
        return graph
    }
}
