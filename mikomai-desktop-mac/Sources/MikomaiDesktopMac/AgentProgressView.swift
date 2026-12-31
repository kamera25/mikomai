import SwiftUI
import MikomaiDesktopCore

struct AgentProgressView: View {
    let goal: String
    let entries: [AgentProgressEntry]
    let isRunning: Bool

    var body: some View {
        if let current = entries.last {
            VStack(alignment: .leading, spacing: 12) {
                HStack(spacing: 8) {
                    if isRunning { ProgressView().controlSize(.small) }
                    Label(current.phase, systemImage: icon(for: current.phase))
                        .font(.system(size: 17, weight: .semibold))
                        .keyboardReadable("エージェントの状態", text: current.phase + (isRunning ? "、実行中" : ""))
                    Spacer()
                    Text("Agent").font(.system(size: 13)).foregroundStyle(.secondary)
                }
                field("目的", text: goal)
                field("次のアクション", text: current.nextAction)
                if current.phase == "結果整理" {
                    AccessibleDisclosureGroup(
                        "結果を表示",
                        collapsedSymbol: "arrowtriangle.right.fill",
                        expandedSymbol: "arrowtriangle.down.fill"
                    ) {
                        Text(current.detail)
                            .font(.system(size: 15))
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .keyboardReadable("エージェントの詳細", text: current.detail)
                    }
                    .font(.system(size: 15))
                } else {
                    Text(current.detail).font(.system(size: 15)).foregroundStyle(.secondary).lineLimit(3)
                        .keyboardReadable("エージェントの詳細", text: current.detail)
                }
                AccessibleDisclosureGroup("実行内容 · \(entries.count)件") {
                    VStack(alignment: .leading, spacing: 12) {
                        ForEach(Array(entries.enumerated()), id: \.element.id) { index, entry in
                            VStack(alignment: .leading, spacing: 4) {
                                Label("\(index + 1). \(entry.phase)", systemImage: icon(for: entry.phase))
                                    .font(.system(size: 13, weight: .semibold))
                                if entry.phase == "結果整理" {
                                    AccessibleDisclosureGroup(
                                        "結果を表示",
                                        collapsedSymbol: "arrowtriangle.right.fill",
                                        expandedSymbol: "arrowtriangle.down.fill"
                                    ) {
                                        Text(entry.detail)
                                            .font(.system(size: 15))
                                            .textSelection(.enabled)
                                            .frame(maxWidth: .infinity, alignment: .leading)
                                    }
                                    .font(.system(size: 15))
                                } else {
                                    Text(entry.detail).font(.system(size: 15)).textSelection(.enabled)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .keyboardReadable("エージェントの実行内容 \(index + 1)", text: "状態: \(entry.phase)\n次のアクション: \(entry.nextAction)\n\(entry.detail)")
                        }
                    }.padding(.top, 8)
                }
                .font(.system(size: 15))
            }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color.secondary.opacity(0.15)))
        }
    }

    private func field(_ title: String, text: String) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(title).font(.system(size: 13)).foregroundStyle(.secondary)
            Text(text).font(.system(size: 15)).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
                .keyboardReadable("エージェントの\(title)", text: text)
        }
    }

    private func icon(for phase: String) -> String {
        switch phase {
        case "計画": return "list.bullet.clipboard"
        case "実行": return "terminal"
        case "結果整理": return "doc.text.magnifyingglass"
        case "承認待ち", "確認待ち": return "person.crop.circle.badge.questionmark"
        case "完了": return "checkmark.circle"
        case "失敗": return "exclamationmark.triangle"
        case "停止": return "stop.circle"
        default: return "play.circle"
        }
    }
}
