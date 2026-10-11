import Foundation
import MikomaiBindings

public enum NativeStoreError: LocalizedError {
    case failure(String)
    public var errorDescription: String? {
        switch self { case .failure(let message): return message }
    }
}

/// Temporary transport for execution requests awaiting typed command migration.
enum RustPolicy {
    static func data(_ request: [String: Any]) throws -> Data {
        let data = try JSONSerialization.data(withJSONObject: request, options: [.fragmentsAllowed])
        let result = String(decoding: data, as: UTF8.self).withCString { mikomai_native_query($0) }
        defer { mikomai_result_free(result) }
        guard let message = result.message else { throw NativeStoreError.failure("Native policy returned no result") }
        let text = String(cString: message)
        guard result.status == 0 else { throw NativeStoreError.failure(text) }
        return Data(text.utf8)
    }


}

public enum LegacyDataNotice {
    public static var existingDirectories: [String] {
        guard case let .legacyLocations(paths) = NativeQueries.request(.legacyLocations) else { NativeQueries.unexpected() }
        return paths
    }
}

public enum NativeCommands {
    public static func updateCredentials(id: String, password: String?, enablePassword: String?) throws {
        var request: [String:Any] = ["op":"credential_update", "id":id]
        if let password { request["password"] = password }
        if let enablePassword { request["enablePassword"] = enablePassword }
        _ = try RustPolicy.data(request)
    }
    public static func prepareOperation<T:Decodable>(id: String, proposal: String, rationale: String) throws -> T {
        try JSONDecoder().decode(T.self,from:RustPolicy.data(["op":"operation_prepare","id":id,"proposal":proposal,"rationale":rationale]))
    }
}
