import Foundation

public enum MessageFeedbackRating: String, Codable, Sendable, Equatable {
    case good
    case bad
}

public struct MessageFeedbackLogEntry: Codable, Sendable, Equatable {
    public struct AgentProgressSnapshot: Codable, Sendable, Equatable {
        public let phase: String
        public let nextAction: String
        public let detail: String

        public init(phase: String, nextAction: String, detail: String) {
            self.phase = phase
            self.nextAction = nextAction
            self.detail = detail
        }

        private enum CodingKeys: String, CodingKey {
            case phase
            case nextAction = "next_action"
            case detail
        }
    }

    public struct ProbeResultSnapshot: Codable, Sendable, Equatable {
        public let tool: String
        public let command: String?
        public let output: String
        public let succeeded: Bool

        public init(tool: String, command: String?, output: String, succeeded: Bool) {
            self.tool = tool
            self.command = command
            self.output = output
            self.succeeded = succeeded
        }
    }

    public let id: UUID
    public let timestamp: String
    public let rating: MessageFeedbackRating
    public let sessionID: UUID?
    public let sessionTitle: String?
    public let messageID: UUID
    public let taskID: String?
    public let comment: String?
    public let userPrompt: String?
    public let userAttachments: [String]
    public let assistantResponse: String
    public let agentGoal: String?
    public let agentProgress: [AgentProgressSnapshot]
    public let probeResults: [ProbeResultSnapshot]
    public let status: String

    public init(
        id: UUID = UUID(),
        timestamp: String,
        rating: MessageFeedbackRating,
        sessionID: UUID?,
        sessionTitle: String?,
        messageID: UUID,
        taskID: String? = nil,
        comment: String? = nil,
        userPrompt: String?,
        userAttachments: [String],
        assistantResponse: String,
        agentGoal: String?,
        agentProgress: [AgentProgressSnapshot],
        probeResults: [ProbeResultSnapshot],
        status: String = "pending"
    ) {
        self.id = id
        self.timestamp = timestamp
        self.rating = rating
        self.sessionID = sessionID
        self.sessionTitle = sessionTitle
        self.messageID = messageID
        self.taskID = taskID
        self.comment = comment
        self.userPrompt = userPrompt
        self.userAttachments = userAttachments
        self.assistantResponse = assistantResponse
        self.agentGoal = agentGoal
        self.agentProgress = agentProgress
        self.probeResults = probeResults
        self.status = status
    }

    private enum CodingKeys: String, CodingKey {
        case id
        case timestamp
        case rating
        case sessionID = "session_id"
        case sessionTitle = "session_title"
        case messageID = "message_id"
        case taskID = "task_id"
        case comment
        case userPrompt = "user_prompt"
        case userAttachments = "user_attachments"
        case assistantResponse = "assistant_response"
        case agentGoal = "agent_goal"
        case agentProgress = "agent_progress"
        case probeResults = "probe_results"
        case status
    }
}

public enum ChatMessageFeedbackLogger {
    public static let logFileName = "feedback-logs.jsonl"

    public static func defaultLogURL(appDataDirectory: URL) -> URL {
        appDataDirectory.appendingPathComponent(logFileName)
    }

    public static func precedingUserMessage(for messageID: UUID, in messages: [ChatMessage]) -> ChatMessage? {
        guard let index = messages.firstIndex(where: { $0.id == messageID }), index > 0 else {
            return nil
        }
        return messages[..<index].last(where: { $0.role == .user })
    }

    public static func copyableText(for message: ChatMessage) -> String {
        let conversation = message.conversationText.trimmingCharacters(in: .whitespacesAndNewlines)
        if !conversation.isEmpty {
            return message.conversationText
        }
        var lines: [String] = []
        if let goal = message.agentGoal?.trimmingCharacters(in: .whitespacesAndNewlines), !goal.isEmpty {
            lines.append("目的: \(goal)")
        }
        if let progress = message.agentProgress, !progress.isEmpty {
            for (idx, entry) in progress.enumerated() {
                var header = "\(idx + 1). \(entry.phase)"
                let next = entry.nextAction.trimmingCharacters(in: .whitespacesAndNewlines)
                if !next.isEmpty {
                    header += " - \(next)"
                }
                lines.append(header)
                let detail = entry.detail.trimmingCharacters(in: .whitespacesAndNewlines)
                if !detail.isEmpty {
                    lines.append(detail)
                }
            }
        }
        if !lines.isEmpty {
            return lines.joined(separator: "\n")
        }
        if let probes = message.probeResults, !probes.isEmpty {
            let probeLines = probes.map { result -> String in
                var parts = [result.tool]
                if !result.command.isEmpty {
                    parts.append(result.command)
                }
                let output = result.output.trimmingCharacters(in: .whitespacesAndNewlines)
                if !output.isEmpty {
                    parts.append(output)
                }
                return parts.joined(separator: "\n")
            }
            let joined = probeLines.joined(separator: "\n\n").trimmingCharacters(in: .whitespacesAndNewlines)
            if !joined.isEmpty {
                return joined
            }
        }
        return message.text
    }

    public static func canSubmitFeedback(for message: ChatMessage) -> Bool {
        if !copyableText(for: message).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return true
        }
        if message.hasProbeResults {
            return true
        }
        if let progress = message.agentProgress, !progress.isEmpty {
            return true
        }
        if let goal = message.agentGoal?.trimmingCharacters(in: .whitespacesAndNewlines), !goal.isEmpty {
            return true
        }
        return false
    }

    public static func makeEntry(
        rating: MessageFeedbackRating,
        message: ChatMessage,
        precedingUserMessage: ChatMessage?,
        sessionID: UUID?,
        sessionTitle: String?,
        taskID: String? = nil,
        comment: String? = nil,
        date: Date = Date(),
        id: UUID = UUID()
    ) -> MessageFeedbackLogEntry {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let progress = (message.agentProgress ?? []).map {
            MessageFeedbackLogEntry.AgentProgressSnapshot(
                phase: $0.phase,
                nextAction: $0.nextAction,
                detail: $0.detail
            )
        }
        let probes = (message.probeResults ?? []).map {
            MessageFeedbackLogEntry.ProbeResultSnapshot(
                tool: $0.tool,
                command: $0.command,
                output: $0.output,
                succeeded: $0.succeeded
            )
        }
        let normalizedComment = comment?.trimmingCharacters(in: .whitespacesAndNewlines)
        return MessageFeedbackLogEntry(
            id: id,
            timestamp: formatter.string(from: date),
            rating: rating,
            sessionID: sessionID,
            sessionTitle: sessionTitle,
            messageID: message.id,
            taskID: taskID,
            comment: normalizedComment?.isEmpty == true ? nil : normalizedComment,
            userPrompt: precedingUserMessage?.text,
            userAttachments: precedingUserMessage?.attachments ?? [],
            assistantResponse: message.conversationText.isEmpty ? message.text : message.conversationText,
            agentGoal: message.agentGoal,
            agentProgress: progress,
            probeResults: probes,
            status: "pending"
        )
    }

    public static func encodeJSONLine(_ entry: MessageFeedbackLogEntry) throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        let data = try encoder.encode(entry)
        return String(decoding: data, as: UTF8.self) + "\n"
    }

    public static func append(_ entry: MessageFeedbackLogEntry, to fileURL: URL, fileManager: FileManager = .default) throws {
        let directory = fileURL.deletingLastPathComponent()
        if !fileManager.fileExists(atPath: directory.path) {
            try fileManager.createDirectory(at: directory, withIntermediateDirectories: true)
        }
        let line = try encodeJSONLine(entry)
        guard let data = line.data(using: .utf8) else { return }
        if fileManager.fileExists(atPath: fileURL.path) {
            let handle = try FileHandle(forWritingTo: fileURL)
            defer { try? handle.close() }
            try handle.seekToEnd()
            try handle.write(contentsOf: data)
        } else {
            try data.write(to: fileURL, options: .atomic)
        }
    }

    public static func loadLatestRatings(from fileURL: URL) -> [UUID: MessageFeedbackRating] {
        guard let content = try? String(contentsOf: fileURL, encoding: .utf8) else { return [:] }
        let decoder = JSONDecoder()
        var ratings: [UUID: MessageFeedbackRating] = [:]
        for line in content.split(whereSeparator: \.isNewline) {
            guard let data = line.data(using: .utf8),
                  let entry = try? decoder.decode(MessageFeedbackLogEntry.self, from: data) else {
                continue
            }
            ratings[entry.messageID] = entry.rating
        }
        return ratings
    }
}

public enum MessageTaskIDStore {
    public static let fileName = "message-task-ids.json"

    public static func defaultURL(appDataDirectory: URL) -> URL {
        appDataDirectory.appendingPathComponent(fileName)
    }

    public static func load(from fileURL: URL) -> [UUID: String] {
        guard let data = try? Data(contentsOf: fileURL),
              let raw = try? JSONDecoder().decode([String: String].self, from: data) else {
            return [:]
        }
        var result: [UUID: String] = [:]
        for (key, value) in raw {
            if let id = UUID(uuidString: key), !value.isEmpty {
                result[id] = value
            }
        }
        return result
    }

    public static func save(_ taskIDs: [UUID: String], to fileURL: URL, fileManager: FileManager = .default) throws {
        let directory = fileURL.deletingLastPathComponent()
        if !fileManager.fileExists(atPath: directory.path) {
            try fileManager.createDirectory(at: directory, withIntermediateDirectories: true)
        }
        var raw: [String: String] = [:]
        for (key, value) in taskIDs where !value.isEmpty {
            raw[key.uuidString] = value
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let data = try encoder.encode(raw)
        try data.write(to: fileURL, options: .atomic)
    }
}
