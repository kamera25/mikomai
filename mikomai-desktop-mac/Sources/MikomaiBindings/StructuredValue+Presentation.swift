import Foundation

public extension StructuredValue {
    var objectFields: [String: StructuredValue] {
        if case let .object(fields) = self { return fields }
        return [:]
    }
    var stringValue: String? {
        if case let .text(value) = self { return value }
        return nil
    }
    var stringItems: [String]? {
        guard case let .array(items) = self else { return nil }
        let strings = items.compactMap(\.stringValue)
        return strings.count == items.count ? strings : nil
    }
    var foundationValue: Any {
        switch self {
        case .null: NSNull()
        case let .boolean(value): value
        case let .text(value): value
        case let .integer(value): value
        case let .unsigned(value): value
        case let .float(value): value
        case let .array(items): items.map(\.foundationValue)
        case let .object(fields): fields.mapValues(\.foundationValue)
        }
    }
}
public extension DiagnosticRecord {
    var displayJSON: String {
        var record: [String: Any] = ["kind": kind.wireValue, "payload": data.foundationValue]
        if let timestamp { record["timestamp"] = timestamp }
        return (try? JSONSerialization.data(withJSONObject: record, options: [.sortedKeys])).map { String(decoding: $0, as: UTF8.self) } ?? ""
    }
}
