import SwiftUI
import AppKit
import Foundation

// MARK: - Window Status Bar

struct DesktopStatusBar: View {
    @ObservedObject var model: DesktopModel
    let isTiled: Bool

    private var modelStatusColor: Color {
        if model.isLoadingModel || model.modelStatus.hasPrefix("読み込み中") || model.modelStatus.hasPrefix("モデルを読み込み中") {
            return .blue
        }
        if model.modelStatus.hasPrefix("読み込み済み") || model.modelStatus.hasPrefix("利用可能") {
            return .green
        }
        return .orange
    }

    private var schedulerStatusColor: Color {
        if model.watchRunning || model.watchStatus.hasPrefix("スケジューラ稼働中") {
            return .green
        }
        if model.watchStatus.hasPrefix("スケジューラ停止中") {
            return .secondary
        }
        return .orange
    }

    private var schedulerStatusText: String {
        let trimmed = model.watchStatus.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmed.isEmpty {
            return trimmed
        }
        return model.watchRunning ? "スケジューラ稼働中" : "スケジューラ未起動"
    }

    var body: some View {
        HStack(spacing: 14) {
            HStack(spacing: 5) {
                Circle()
                    .fill(modelStatusColor)
                    .frame(width: 7, height: 7)
                Text(model.modelStatus)
                    .font(.system(size: 13))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Divider().frame(height: 12)

            if model.workspace == .monitoring {
                HStack(spacing: 5) {
                    Circle()
                        .fill(schedulerStatusColor)
                        .frame(width: 7, height: 7)
                    Text(schedulerStatusText)
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            } else {
                HStack(spacing: 4) {
                    Image(systemName: "books.vertical").font(.system(size: 10)).foregroundStyle(.secondary)
                    Text(URL(fileURLWithPath: model.documentsDirectory).lastPathComponent)
                        .font(.system(size: 12, design: .monospaced))
                        .foregroundStyle(.secondary)
                }
            }

            Spacer()

            if !isTiled {
                if model.workspace == .factGraph {
                    if !model.factIntentGraphStore.lastPruneSummary.isEmpty {
                        Text(model.factIntentGraphStore.lastPruneSummary)
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                        Divider().frame(height: 12)
                    }
                    Text("ノード \(model.factIntentGraphStore.displayedNodeCount) · 参照線 \(model.factIntentGraphStore.displayedEdgeCount)")
                        .font(.system(size: 12, design: .monospaced))
                        .foregroundStyle(.secondary)
                    if let lastUpdated = model.factIntentGraphStore.lastUpdated {
                        Divider().frame(height: 12)
                        Text("更新 \(Self.timeFormatter.string(from: lastUpdated))")
                            .font(.system(size: 12, design: .monospaced))
                            .foregroundStyle(.secondary)
                    }
                } else if model.workspace == .monitoring {
                    HStack(spacing: 4) {
                        Image(systemName: "checklist").font(.system(size: 10)).foregroundStyle(.secondary)
                        Text("タスク: \(model.watches.count)件")
                            .font(.system(size: 13))
                            .foregroundStyle(.secondary)
                    }
                } else {
                    HStack(spacing: 4) {
                        Image(systemName: "point.3.connected.trianglepath.dotted").font(.system(size: 10)).foregroundStyle(.secondary)
                        Text("登録機器: \(model.connections.count)台")
                            .font(.system(size: 13))
                            .foregroundStyle(.secondary)
                    }
                }

                if model.workspace == .chat, let count = model.activeSession?.messages.count {
                    Divider().frame(height: 12)
                    Text("メッセージ: \(count)件")
                        .font(.system(size: 13))
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .background(Color(nsColor: .controlBackgroundColor))
        .overlay(alignment: .top) { Divider() }
    }

    private static let timeFormatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm:ss"
        return f
    }()
}
