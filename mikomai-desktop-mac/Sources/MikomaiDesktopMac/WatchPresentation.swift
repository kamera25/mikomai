import Foundation
import MikomaiBindings

typealias NativeWatch = WatchDefinition

struct WatchAlert: Identifiable {
    let id = UUID()
    let message: String
}

final class WatchEventListener: EventListener, @unchecked Sendable {
    let onRun: @Sendable (WatchRunResult) -> Void
    init(onRun: @escaping @Sendable (WatchRunResult) -> Void) { self.onRun = onRun }
    func onEvent(event: TaskEvent) {
        if case let .watchRun(result) = event.payload { onRun(result) }
    }
}

enum ScheduledTaskPresentation {
    private static let weekdays = ["日", "月", "火", "水", "木", "金", "土"]

    static func statusLabel(_ status: WatchStatus) -> String {
        switch status {
        case .enabled: "有効"
        case .paused: "一時停止"
        case .completed: "完了"
        }
    }

    static func outcomeLabel(_ outcome: RunOutcome) -> String {
        switch outcome {
        case .succeeded: "成功"
        case .failed: "失敗"
        case .indeterminate: "要確認"
        case .cancelled: "中止"
        }
    }

    static func outcomeIcon(_ outcome: RunOutcome) -> String {
        switch outcome {
        case .succeeded: "checkmark.circle.fill"
        case .failed: "xmark.octagon.fill"
        case .indeterminate: "questionmark.circle.fill"
        case .cancelled: "stop.circle.fill"
        }
    }

    static func scheduleSummary(_ schedule: TaskSchedule) -> String {
        switch schedule {
        case let .interval(everySeconds):
            if everySeconds % 86_400 == 0 {
                return "\(everySeconds / 86_400)日ごと"
            } else if everySeconds % 3_600 == 0 {
                return "\(everySeconds / 3_600)時間ごと"
            } else if everySeconds % 60 == 0 {
                return "\(everySeconds / 60)分ごと"
            } else {
                return "\(everySeconds)秒ごと"
            }
        case let .daily(hour, minute):
            return String(format: "毎日 %02d:%02d", hour, minute)
        case let .weekly(days, hour, minute):
            let labels = days.compactMap { (0..<weekdays.count).contains(Int($0)) ? weekdays[Int($0)] : nil }
            return String(format: "毎週%@ %02d:%02d", labels.joined(separator: "・"), hour, minute)
        case let .once(runAt):
            return "1回限り (\(formatTimestamp(runAt)))"
        }
    }

    static func stepSummary(_ step: TaskStep) -> String {
        let target = step.device ?? step.host ?? "localhost"
        let cmd: String
        switch step.tool {
        case .networkShow: cmd = step.command ?? "show"
        case .getState: cmd = "get_state (\(step.resource ?? ""))"
        case .fetchConfig: cmd = "fetch_config"
        case .fetchRouting: cmd = "fetch_routing"
        case .fetchArp: cmd = "fetch_arp"
        case .selfNetworkPing: cmd = "ping \(step.host ?? "")"
        case .selfNetworkTraceroute: cmd = "traceroute \(step.host ?? "")"
        case .selfNetworkRoute: cmd = "route (\(step.scope ?? "default"))"
        case .selfNetworkNdp: cmd = "ndp"
        case .networkGetIpInfo: cmd = "network_get_ip_info"
        case .networkListSerialPorts: cmd = "network_list_serial_ports"
        case .queryState: cmd = "query_state (\(step.resource ?? ""))"
        case .diffState: cmd = "diff_state (\(step.resource ?? ""))"
        case .selfNetworkTestConnection: cmd = "tcp_check \(step.host ?? ""):\(step.port ?? 0)"
        }
        return "[\(target)] \(cmd)"
    }

    static func ruleSummary(_ rule: SuccessRule) -> String {
        switch rule {
        case .noError:
            return "エラーなし"
        case let .contains(stepId, pattern, _):
            let scope = stepId.map { "[\($0)] " } ?? ""
            return "\(scope)出力に「\(pattern)」を含む"
        case let .notContains(stepId, pattern, _):
            let scope = stepId.map { "[\($0)] " } ?? ""
            return "\(scope)出力に「\(pattern)」を含まない"
        case let .numericCompare(stepId, field, op, right):
            let symbol = switch op {
            case .eq: "="
            case .ne: "≠"
            case .gt: ">"
            case .gte: "≥"
            case .lt: "<"
            case .lte: "≤"
            }
            return "\(stepId).\(field) \(symbol) \(String(format: "%.2f", right))"
        }
    }

    static func parseOpSummary(_ op: ParseOp) -> String {
        switch op {
        case let .grep(pattern, _, regex, invert):
            let cmd = invert ? "grep -v" : "grep"
            return regex ? "\(cmd) /\(pattern)/" : "\(cmd) \"\(pattern)\""
        case let .field(delimiter, index):
            if let delimiter, !delimiter.isEmpty {
                return "field[\(index)] (\"\(delimiter)\")"
            }
            return "field[\(index)]"
        case let .regexCapture(pattern, group, _):
            return "regex /\(pattern)/ group \(group)"
        case let .jsonField(path):
            return "json.\(path)"
        case let .line(index):
            return "line[\(index)]"
        case let .exists(trueValue, falseValue):
            if let trueValue, let falseValue {
                return "exists (\(trueValue) / \(falseValue))"
            }
            return "exists"
        case .count:
            return "count"
        }
    }

    static func extractorSummary(_ extractor: OutputExtractor) -> String {
        let pipeline = extractor.ops.map(parseOpSummary).joined(separator: " → ")
        return "\(extractor.name) [\(extractor.stepId)]: \(pipeline)"
    }

    static func notificationSummary(_ policy: NotificationPolicy) -> String {
        guard policy.enabled else { return "通知オフ" }
        var triggers: [String] = []
        if policy.onFailure { triggers.append("失敗・要確認時") }
        if policy.onConditionMatch { triggers.append("条件一致時") }
        let suffix = triggers.isEmpty ? "" : "（\(triggers.joined(separator: "・"))）"
        return "通知オン\(suffix)"
    }

    static func judgmentBadge(_ record: WatchRunRecord) -> String {
        switch record.judgmentSource {
        case .deterministic:
            return "決定論判定"
        case .nev:
            if let confidence = record.confidence {
                return String(format: "Nev判定 (%.0f%%)", confidence * 100)
            }
            return "Nev判定"
        }
    }

    static func proposalActionLabel(_ action: TaskProposalAction) -> String {
        switch action {
        case .create: "新規タスク起票"
        case .update: "タスク更新"
        case .pause: "タスク一時停止"
        case .resume: "タスク再開"
        case .delete: "タスク削除"
        }
    }

    static func formatTimestamp(_ iso: String) -> String {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let date = formatter.date(from: iso) ?? ISO8601DateFormatter().date(from: iso)
        guard let date else { return iso }
        let out = DateFormatter()
        out.locale = Locale(identifier: "ja_JP")
        out.dateFormat = "yyyy/MM/dd HH:mm:ss"
        return out.string(from: date)
    }
}
