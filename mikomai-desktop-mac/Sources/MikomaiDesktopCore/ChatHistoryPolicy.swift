import Foundation

public enum ChatHistoryPolicy {
    /// Select complete turns before appending the current request.
    public static func entries(messages: [ChatMessage], turnLimit: Int) -> [ChatMessage] {
        guard turnLimit > 0 else { return [] }
        let starts = messages.indices.filter { messages[$0].role == .user }
        guard let start = starts.suffix(turnLimit).first else { return [] }
        return messages[start...].filter { !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    }

    public static func context(messages: [ChatMessage], turnLimit: Int) -> String {
        entries(messages: messages, turnLimit: turnLimit).map {
            "\($0.role == .user ? "ユーザー" : "MIKOMAI"): \($0.text)"
        }.joined(separator: "\n")
    }
}
