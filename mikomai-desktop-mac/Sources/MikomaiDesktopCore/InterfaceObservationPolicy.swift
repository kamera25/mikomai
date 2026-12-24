import Foundation
import MikomaiBindings

/// Read-only Yamaha LAN MVP: never guess a port or interpolate arbitrary CLI text.
public enum InterfaceObservationPolicy {
    public static func command(deviceType: String, interface: String?, service: any MikomaiServiceProtocol = desktopService) throws -> String {
        do {
            guard case let .interfaceCommand(command) = try service.query(query: .interfaceCommand(deviceType: deviceType, interface: interface)) else { NativeQueries.unexpected() }
            return command
        } catch let AppError.Failure(code, _, _) where code == .invalidInput {
            throw InterfaceObservationError.lanRequired
        }

    }
}

public enum InterfaceObservationError: LocalizedError {
    case lanRequired
    public var errorDescription: String? {
        "ヤマハルータの確認対象LAN名（例: LAN1）を1つ指定してください。"
    }
}
