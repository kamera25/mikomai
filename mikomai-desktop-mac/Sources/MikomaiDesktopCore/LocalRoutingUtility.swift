import Foundation
import MikomaiBindings

public typealias HostRouteScope = RouteScope
public struct LocalRoutingOutput: Sendable {
    public let success: Bool
    public let stdout: String
    public let stderr: String
}

public enum LocalRoutingUtility {
    public static func read(scope: HostRouteScope = .default, destination: String? = nil, service: any MikomaiServiceProtocol = desktopService) -> LocalRoutingOutput {
        do {
            guard case let .hostNetwork(observation) = try service.query(query: .hostNetwork(request: .routes(scope: scope, destination: destination))) else {
                throw AppError.Failure(code: .internal, retryable: false, userMessage: "Host network query returned a different result")
            }
            return LocalRoutingOutput(success: observation.succeeded, stdout: observation.stdout, stderr: observation.stderr)
        } catch { return LocalRoutingOutput(success: false, stdout: "", stderr: error.localizedDescription) }
    }
}
