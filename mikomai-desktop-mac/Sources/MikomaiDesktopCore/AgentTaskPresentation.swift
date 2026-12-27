import Foundation
import MikomaiBindings

/// Agent task list row sent by the native FFI layer.
public struct NativeAgentTask: Identifiable, Equatable, Sendable {
    public var taskId: String
    public var goal: String
    public var status: AgentTaskStatus
    public var startedAt: String
    public var lastEventAt: String
    public var eventCount: UInt64
    public var id: String { taskId }

    public init(taskId: String, goal: String, status: AgentTaskStatus, startedAt: String, lastEventAt: String, eventCount: UInt64) {
        self.taskId = taskId
        self.goal = goal
        self.status = status
        self.startedAt = startedAt
        self.lastEventAt = lastEventAt
        self.eventCount = eventCount
    }
    public init(record: AgentTaskSummary) {
        self.init(taskId: record.taskId, goal: record.goal, status: record.status,
            startedAt: record.startedAt, lastEventAt: record.lastEventAt, eventCount: record.eventCount)
    }

}

/// A bounded result shown in the conversation sidebar after a native tool call.
public struct AgentToolResult: Identifiable, Codable, Equatable, Sendable {
    public var id: UUID
    public var tool: String
    public var output: String
    public var succeeded: Bool
    public var command: String
    public var sessionID: UUID?
    public var messageID: UUID?
    public var isHistorical: Bool?
    public var isLocalProbe: Bool { Self.isLocalProbe(tool: tool) }
    public var probeDisplayName: String? {
        switch tool {
        case "self_network_ping", "self_ping": return "Ping"
        case "self_network_traceroute", "self_trace": return "Trace"
        default: return nil
        }
    }
    public static func isLocalProbe(tool: String) -> Bool {
        ["self_network_ping", "self_network_traceroute", "self_ping", "self_trace"].contains(tool)
    }
    public static func terminalOutput(stdout: String, stderr: String) -> String {
        [stdout, stderr].filter { !$0.isEmpty }.joined(separator: stdout.hasSuffix("\n") ? "" : "\n")
    }

    public init(id: UUID = UUID(), tool: String, output: String, succeeded: Bool, command: String? = nil, sessionID: UUID? = nil, messageID: UUID? = nil) {
        self.id = id
        self.tool = tool
        self.output = output
        self.succeeded = succeeded
        self.command = command ?? tool
        self.sessionID = sessionID
        self.messageID = messageID
    }
}

public enum ProbeResultPresentation {
    /// Recover measured statistics for older messages whose planner failed after Ping.
    public static func pingStatisticsSummary(_ result: AgentToolResult) -> String? {
        guard result.succeeded, result.probeDisplayName == "Ping",
              let regex = try? NSRegularExpression(pattern: #"(\d+) packets transmitted,\s*(\d+) (?:packets )?received,\s*([0-9]+(?:\.[0-9]+)?)% packet loss"#),
              let match = regex.firstMatch(in: result.output, range: NSRange(result.output.startIndex..., in: result.output)) else { return nil }
        let values = (1...3).compactMap { index -> String? in
            guard let range = Range(match.range(at: index), in: result.output) else { return nil }
            return String(result.output[range])
        }
        guard values.count == 3, let sent = UInt64(values[0]), let received = UInt64(values[1]),
              let loss = Double(values[2]), sent > 0, received <= sent, (0...100).contains(loss) else { return nil }
        return "パケット損失率は\(values[2])%です（\(sent)回送信、\(received)回応答）。"
    }

    /// Older sessions stored terminal output as assistant prose. Recover that
    /// output without classifying ordinary explanations or greetings as probes.
    public static func legacyResult(from text: String, messageID: UUID) -> AgentToolResult? {
        let output = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let tool: String
        if output.hasPrefix("PING ") && output.contains("packets transmitted") {
            tool = "self_network_ping"
        } else if output.contains("traceroute to ") && output.contains("hops max") {
            tool = "self_network_traceroute"
        } else {
            return nil
        }
        var result = AgentToolResult(tool: tool, output: output, succeeded: false,
                                     command: "保存済みの実行結果", messageID: messageID)
        result.isHistorical = true // The old transcript has no reliable exit status.
        return result
    }

}

/// Converts persisted Rust Agent events into short, readable progress entries.
public enum AgentTaskHistoryPresentation {
    public static func taskDateGroups(
        _ tasks: [NativeAgentTask],
        calendar: Calendar = .current
    ) -> [AgentTaskDateGroup] {
        var groups: [AgentTaskDateGroup] = []
        for task in tasks {
            if let date = parseTimestamp(task.lastEventAt) {
                let day = calendar.startOfDay(for: date)
                if let lastIndex = groups.indices.last,
                   let lastDate = groups[lastIndex].date,
                   calendar.isDate(lastDate, inSameDayAs: date) {
                    groups[lastIndex].tasks.append(task)
                } else {
                    let components = calendar.dateComponents([.year, .month, .day], from: day)
                    let dateID = "\(components.year ?? 0)-\(components.month ?? 0)-\(components.day ?? 0)"
                    groups.append(AgentTaskDateGroup(id: "\(dateID)-\(groups.count)", date: day, tasks: [task]))
                }
            } else if let lastIndex = groups.indices.last, groups[lastIndex].date == nil {
                groups[lastIndex].tasks.append(task)
            } else {
                groups.append(AgentTaskDateGroup(id: "unknown-date-\(groups.count)", date: nil, tasks: [task]))
            }
        }
        return groups
    }

    public static func items(from history: AgentHistory) -> [AgentTaskHistoryItem] {
        history.events.enumerated().map { index, event in
            let timestamp = event.timestamp.flatMap(parseTimestamp)
            var type: String, title: String, detail: String
            var icon: AgentTaskHistoryIcon
            var rawStatus: String? = nil
            switch event.payload {
            case let .started(goal):
                type = "task_started"; title = "開始"; detail = goal ?? history.summary.goal; icon = .started
            case let .goalSet(goal):
                type = "goal_set"; title = "目標設定"; detail = goal ?? history.summary.goal; icon = .started
            case let .decision(action, objective, reasons, parameters):
                type = "decision"; title = action.map { "判断: \($0)" } ?? "判断"; icon = .running
                var parts = ([objective].compactMap { $0 } + reasons).filter { !$0.isEmpty }
                if let parameters { parts.append(StructuredValueDisplay.text(parameters)) }
                detail = parts.isEmpty ? "判断を実行" : parts.joined(separator: "\n")
            case let .action(tool, target, parameters):
                type = "action"; title = tool.flatMap { $0.isEmpty ? nil : "実行: \($0)" } ?? "実行"; icon = .running
                var parts = [target, tool].compactMap { $0 }.filter { !$0.isEmpty }
                if let parameters { parts.append(StructuredValueDisplay.text(parameters)) }
                detail = parts.isEmpty ? "ツールを実行" : parts.joined(separator: " / ")
            case let .result(tool, success, error, output, data):
                type = "result"; let tool = tool ?? "ツール"
                if let error, !error.isEmpty { title = "失敗 (\(error)): \(tool)" }
                else { title = success == false ? "失敗: \(tool)" : "成功: \(tool)" }
                icon = error != nil || success == false ? .failed : .completed
                detail = output ?? StructuredValueDisplay.text(data)
            case let .observation(output, data):
                type = "observation"; title = "観測結果"; icon = .observation
                detail = output ?? StructuredValueDisplay.text(data)
            case let .state(status, label, progress, data):
                type = "state_updated"; title = "状態"; icon = AgentTaskHistoryIcon(status: status)
                rawStatus = label; detail = label ?? StructuredValueDisplay.text(data)
                if let progress {
                    if !progress.phase.isEmpty { title = "状態 (\(progress.phase))" }
                    var parts: [String] = []
                    if !progress.detail.isEmpty { parts.append(progress.detail) }
                    if !progress.nextAction.isEmpty { parts.append("次: \(progress.nextAction)") }
                    if !parts.isEmpty { detail = parts.joined(separator: "\n") }
                }
            case let .approval(message):
                type = "approval_required"; title = "承認待ち"; icon = .awaitingApproval; detail = message ?? "提案を確認してください"
            case let .finished(answer, error):
                type = "finished"
                if let error, !error.isEmpty { title = "失敗"; icon = .failed; detail = error }
                else { title = "完了"; icon = .completed; detail = answer ?? "回答を記録しました" }
            case let .other(name, text, data):
                type = name; title = name; icon = .unknown; detail = text ?? StructuredValueDisplay.text(data)
            }
            return AgentTaskHistoryItem(id: index, eventType: type, timestamp: timestamp,
                icon: icon, title: title, detail: readableDetail(detail), rawStatus: rawStatus)
        }
    }

    private static let markdownDataURIArtifactRegex = try! NSRegularExpression(
        pattern: #"(?:__PORTABLE_ARTIFACT__\s*)?!\[([^\]\r\n]*)\]\(data:([a-zA-Z0-9.+/-]+)(?:;[a-zA-Z0-9.=+-]+)*;base64,[A-Za-z0-9+/=_-]+\)"#,
        options: [.caseInsensitive]
    )
    private static let rawDataURIArtifactRegex = try! NSRegularExpression(
        pattern: #"(?:__PORTABLE_ARTIFACT__\s*)?data:([a-zA-Z0-9.+/-]+)(?:;[a-zA-Z0-9.=+-]+)*;base64,[A-Za-z0-9+/=_-]+"#,
        options: [.caseInsensitive]
    )

    public static func readableDetail(_ text: String) -> String {
        guard text.range(of: "base64,", options: .caseInsensitive) != nil else { return text }
        var result = replaceMatches(in: text, using: markdownDataURIArtifactRegex) { match, source in
            let title = capture(match, at: 1, in: source)
                .trimmingCharacters(in: .whitespacesAndNewlines)
            let mime = capture(match, at: 2, in: source)
            let format = dataFormatLabel(for: mime)
            if title.isEmpty {
                return "[\(format)データを省略]"
            }
            let displayTitle = title.caseInsensitiveCompare("Network Diagram") == .orderedSame ? "NW図" : title
            return "[\(displayTitle)（\(format)データを省略）]"
        }
        if result.range(of: "base64,", options: .caseInsensitive) != nil {
            result = replaceMatches(in: result, using: rawDataURIArtifactRegex) { match, source in
                let mime = capture(match, at: 1, in: source)
                return "[\(dataFormatLabel(for: mime))データを省略]"
            }
        }
        return result
    }

    private static func dataFormatLabel(for mime: String) -> String {
        switch mime.lowercased() {
        case "image/svg+xml": "SVG画像"
        case "image/png": "PNG画像"
        case "image/jpeg", "image/jpg": "JPEG画像"
        case "image/webp": "WebP画像"
        case "image/gif": "GIF画像"
        case let value where value.hasPrefix("image/"): "画像"
        case "application/pdf": "PDF"
        default: "埋め込み"
        }
    }

    private static func capture(_ match: NSTextCheckingResult, at index: Int, in source: String) -> String {
        guard let range = Range(match.range(at: index), in: source) else { return "" }
        return String(source[range])
    }

    private static func replaceMatches(
        in source: String,
        using regex: NSRegularExpression,
        replacement: (NSTextCheckingResult, String) -> String
    ) -> String {
        let matches = regex.matches(in: source, range: NSRange(source.startIndex..., in: source))
        guard !matches.isEmpty else { return source }
        var output = source
        for match in matches.reversed() {
            guard let range = Range(match.range, in: output) else { continue }
            output.replaceSubrange(range, with: replacement(match, output))
        }
        return output
    }

    public static func startsNewDay(
        at index: Int,
        in items: [AgentTaskHistoryItem],
        calendar: Calendar = .current
    ) -> Bool {
        guard items.indices.contains(index), let date = items[index].timestamp else { return false }
        guard let previous = items.prefix(index).reversed().compactMap(\.timestamp).first else { return true }
        return !calendar.isDate(previous, inSameDayAs: date)
    }

    public static func timeLabel(
        _ date: Date,
        calendar: Calendar = .current,
        locale: Locale = .current
    ) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.calendar = calendar
        formatter.timeZone = calendar.timeZone
        formatter.dateFormat = "HH:mm"
        return formatter.string(from: date)
    }

    public static func taskUpdateTimeLabel(
        _ timestamp: String?,
        calendar: Calendar = .current,
        locale: Locale = .current
    ) -> String {
        guard let timestamp, let date = parseTimestamp(timestamp) else { return "時刻不明" }
        return timeLabel(date, calendar: calendar, locale: locale)
    }

    public static func dateLabel(
        _ date: Date,
        now: Date = Date(),
        calendar: Calendar = .current,
        locale: Locale = .current
    ) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.calendar = calendar
        formatter.timeZone = calendar.timeZone
        let dateYear = calendar.component(.year, from: date)
        let currentYear = calendar.component(.year, from: now)
        formatter.dateFormat = dateYear < currentYear ? "yyyy年M月d日" : "M月d日"
        return formatter.string(from: date)
    }

    public static func parseTimestamp(_ text: String) -> Date? {
        for options: ISO8601DateFormatter.Options in [
            [.withInternetDateTime, .withFractionalSeconds],
            [.withInternetDateTime]
        ] {
            let formatter = ISO8601DateFormatter()
            formatter.formatOptions = options
            formatter.timeZone = TimeZone(secondsFromGMT: 0)
            if let date = formatter.date(from: text) { return date }
        }
        return nil
    }


}

public struct AgentTaskDateGroup: Identifiable, Equatable, Sendable {
    public let id: String
    public let date: Date?
    public var tasks: [NativeAgentTask]

    public init(id: String, date: Date?, tasks: [NativeAgentTask]) {
        self.id = id
        self.date = date
        self.tasks = tasks
    }
}

public struct AgentTaskHistoryItem: Identifiable, Equatable, Sendable {
    public let id: Int
    public let eventType: String
    public let timestamp: Date?
    public let icon: AgentTaskHistoryIcon
    public let title: String
    public let detail: String
    public let rawStatus: String?

    public init(id: Int, eventType: String, timestamp: Date?, icon: AgentTaskHistoryIcon, title: String, detail: String, rawStatus: String? = nil) {
        self.id = id
        self.eventType = eventType
        self.timestamp = timestamp
        self.icon = icon
        self.title = title
        self.detail = detail
        self.rawStatus = rawStatus
    }
}

public enum AgentTaskHistoryIcon: Equatable, Sendable {
    case started
    case observation
    case awaitingApproval
    case pending
    case running
    case awaitingInput
    case completed
    case failed
    case unknown

    public init(status: AgentTaskStatus) {
        switch status {
        case .pending: self = .pending
        case .running: self = .running
        case .awaitingApproval: self = .awaitingApproval
        case .awaitingInput: self = .awaitingInput
        case .completed: self = .completed
        case .failed: self = .failed
        case .unknown: self = .unknown
        }
    }

    public var systemImage: String {
        switch self {
        case .started: "play.circle.fill"
        case .observation: "eye.fill"
        case .awaitingApproval: "hand.raised.fill"
        case .pending: "clock.fill"
        case .running: "arrow.triangle.2.circlepath"
        case .awaitingInput: "text.cursor"
        case .completed: "checkmark.circle.fill"
        case .failed: "xmark.circle.fill"
        case .unknown: "questionmark.circle"
        }
    }

    public var accessibilityLabel: String {
        switch self {
        case .started: "開始"
        case .observation: "観測結果"
        case .awaitingApproval: "承認待ち"
        case .pending: "待機中"
        case .running: "実行中"
        case .awaitingInput: "入力待ち"
        case .completed: "完了"
        case .failed: "失敗"
        case .unknown: "状態不明"
        }
    }
}

/// Structured progress is kept apart from the final answer and persisted per message.
public struct AgentProgressEntry: Codable, Equatable, Identifiable {
    public var id = UUID()
    public var phase: String
    public var nextAction: String
    public var detail: String

    public init(phase: String, nextAction: String, detail: String) {
        self.phase = phase
        self.nextAction = nextAction
        self.detail = detail
    }

}
