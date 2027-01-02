import Foundation
import MikomaiBindings

public enum ChatHistoryPolicy {
    /// Select complete turns before appending the current request.
    public static func entries(messages: [ChatMessage], turnLimit: Int) -> [ChatMessage] {
        guard turnLimit > 0, !messages.isEmpty else { return [] }
        let inputs = messages.map { HistoryTurnInput(isUser: $0.role == .user, nonEmpty: !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty) }
        guard case let .historyIndices(indices) = NativeQueries.request(.selectHistoryIndices(entries: inputs, turnLimit: UInt32(clamping: turnLimit))) else { NativeQueries.unexpected() }
        return indices.compactMap { messages.indices.contains(Int($0)) ? messages[Int($0)] : nil }
    }

    public static func context(messages: [ChatMessage], turnLimit: Int) -> String {
        entries(messages: messages, turnLimit: turnLimit).map { "\($0.role == .user ? "ユーザー" : "MIKOMAI"): \($0.text)" }.joined(separator: "\n")
    }
}
