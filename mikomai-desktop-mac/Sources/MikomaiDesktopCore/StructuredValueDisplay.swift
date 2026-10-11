import Foundation
import MikomaiBindings

// JSON is an output format for diagnostic values, never an input protocol here.
public enum StructuredValueDisplay {
    public static func text(_ value: StructuredValue) -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
        guard let data = try? encoder.encode(Value(value)) else { return "観測結果を記録しました" }
        return String(decoding: data, as: UTF8.self)
    }
    private struct Key: CodingKey {
        let stringValue: String
        var intValue: Int? { nil }
        init(_ value: String) { stringValue = value }
        init?(stringValue: String) { self.init(stringValue) }
        init?(intValue: Int) { return nil }
    }
    private struct Value: Encodable {
        let value: StructuredValue
        init(_ value: StructuredValue) { self.value = value }
        func encode(to encoder: Encoder) throws {
            switch value {
            case .null: var c = encoder.singleValueContainer(); try c.encodeNil()
            case let .boolean(value): var c = encoder.singleValueContainer(); try c.encode(value)
            case let .text(value): var c = encoder.singleValueContainer(); try c.encode(value)
            case let .integer(value): var c = encoder.singleValueContainer(); try c.encode(value)
            case let .unsigned(value): var c = encoder.singleValueContainer(); try c.encode(value)
            case let .float(value): var c = encoder.singleValueContainer(); try c.encode(value)
            case let .array(items): var c = encoder.unkeyedContainer(); for item in items { try c.encode(Value(item)) }
            case let .object(fields): var c = encoder.container(keyedBy: Key.self); for (key, item) in fields { try c.encode(Value(item), forKey: Key(key)) }
            }
        }
    }
}
