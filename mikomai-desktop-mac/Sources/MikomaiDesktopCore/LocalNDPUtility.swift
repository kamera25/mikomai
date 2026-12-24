import Foundation
import MikomaiBindings

public struct LocalNDPOutput: Sendable {
    public let success: Bool
    public let stdout: String
    public let stderr: String
    public let exitCode: Int32?
    public let command: String
}

public enum LocalNDPUtility {
    public static func read(service: any MikomaiServiceProtocol = desktopService) -> LocalNDPOutput {
        do {
            guard case let .hostNetwork(observation) = try service.query(query: .hostNetwork(request: .neighbors)) else {
                throw AppError.Failure(code: .internal, retryable: false, userMessage: "Host network query returned a different result")
            }
            return LocalNDPOutput(success: observation.succeeded, stdout: observation.stdout, stderr: observation.stderr,
                exitCode: observation.exitCode, command: observation.command)
        } catch { return LocalNDPOutput(success: false, stdout: "", stderr: error.localizedDescription, exitCode: nil, command: "") }
    }
}
