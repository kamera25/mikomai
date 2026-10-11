import MikomaiBindings

public enum LegacyDataNotice {
    public static var existingDirectories: [String] {
        guard case let .legacyLocations(paths) = NativeQueries.request(.legacyLocations) else { NativeQueries.unexpected() }
        return paths
    }
}

