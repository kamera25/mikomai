import MikomaiBindings

/// Infallible policy lookups use packaged data; failures indicate a broken query contract.
enum NativeQueries {
    static func request(_ query: Query) -> QueryResponse {
        do { return try desktopService.query(query: query) }
        catch { preconditionFailure("Native query failed: \(error)") }
    }
    static func unexpected() -> Never { preconditionFailure("Native query returned a different result") }
}
