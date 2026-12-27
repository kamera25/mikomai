import Foundation
import MikomaiBindings

/// Enforces the safety boundary between validation and device configuration.
public enum OperationWorkflow {
    public static func acceptsDryRun(processSucceeded: Bool, json: String) -> Bool {
        guard case let .dryRun(accepted) = NativeQueries.request(.dryRun(processSucceeded: processSucceeded, output: json)) else { NativeQueries.unexpected() }
        return accepted
    }
}
