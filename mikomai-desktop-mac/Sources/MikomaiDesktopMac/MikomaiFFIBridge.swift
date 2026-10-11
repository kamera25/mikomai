import Foundation
import MikomaiBindings

struct FFIResult: Sendable {
    let status: Int32
    let message: String

    var isSuccess: Bool { status == 0 }

    var formattedOutput: String {
        isSuccess ? message : "エラー: \(message)"
    }
}

enum MikomaiFFIBridge {
    static func call(_ operation: () -> MikomaiResult) -> FFIResult {
        let raw = operation()
        defer { mikomai_result_free(raw) }
        let message = raw.message.map { String(cString: $0) } ?? (raw.status == 0 ? "" : "応答がありませんでした。")
        return FFIResult(status: raw.status, message: message)
    }

}
