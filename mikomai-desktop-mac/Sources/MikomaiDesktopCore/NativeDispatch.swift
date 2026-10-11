import MikomaiBindings

public enum NativeDispatch {
    public static func mode(_ message: String, deviceNames: [String], service: MikomaiService = desktopService) throws -> DispatchMode {
        guard case let .dispatch(mode) = try service.query(query: .dispatch(message: message, deviceNames: deviceNames)) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Unexpected dispatch query response")
        }
        return mode
    }
}
