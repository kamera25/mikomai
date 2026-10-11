import Foundation
import MikomaiBindings

public enum DeviceTypeCatalog {
    private static let catalog: DeviceCatalogRecord = {
        guard case let .deviceCatalog(catalog) = NativeQueries.request(.deviceCatalog) else { NativeQueries.unexpected() }
        return catalog
    }()
    public static var deviceTypes: [String] { catalog.deviceTypes }
    public static var aliases: [String: String] { catalog.aliases }
    public static func canonicalID(for value: String) -> String {
        guard case let .canonicalDeviceId(id) = NativeQueries.request(.canonicalDeviceId(value: value)) else { NativeQueries.unexpected() }
        return id
    }
    public static func displayName(for value: String) -> String { aliases[canonicalID(for: value)] ?? value }
    public static func optionLabel(for value: String) -> String {
        let name = displayName(for: value)
        return name == value ? value : "\(name) (\(value))"
    }
    public static func matching(_ query: String) -> [String] {
        let query = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return deviceTypes.filter { query.isEmpty || $0.localizedCaseInsensitiveContains(query)
            || displayName(for: $0).localizedCaseInsensitiveContains(query) }
    }
}
