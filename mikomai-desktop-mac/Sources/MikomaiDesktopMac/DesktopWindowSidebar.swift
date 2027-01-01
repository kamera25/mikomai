import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore

// MARK: - Activity Bar & History Sidebar

struct DesktopActivityBar: View {
    @ObservedObject var model: DesktopModel
    let isTiled: Bool
    let onOpenHistory: () -> Void

    var body: some View {
        VStack(spacing: 8) {
            ForEach(Workspace.allCases.filter { $0 != .settings }) { item in
                activityButton(item)
            }
            Spacer()
            activityButton(.settings)
        }
        .padding(.vertical, 12).frame(width: 50)
        .background(Color(nsColor: .controlBackgroundColor))
        .overlay(alignment: .trailing) { Divider() }
    }

    private func activityButton(_ item: Workspace) -> some View {
        AccessibleButton(item.rawValue, value: model.workspace == item ? "選択中" : "未選択") {
            model.workspace = item
            if (item == .chat || item == .agentHistory || item == .monitoring) && !isTiled { onOpenHistory() }
            if item == .factGraph {
                model.factIntentGraphStore.refresh()
            }
        } label: {
            Image(systemName: item.icon).font(.system(size: 16, weight: .medium))
                .foregroundStyle(model.workspace == item ? .primary : .secondary)
                .frame(width: 34, height: 34)
                .background(model.workspace == item ? Color(nsColor: .selectedContentBackgroundColor).opacity(0.16) : .clear, in: RoundedRectangle(cornerRadius: 6))
                .overlay(alignment: .topTrailing) {
                    if item == .monitoring && model.totalUnreadTaskNotifications > 0 {
                        Circle().fill(Color.red).frame(width: 8, height: 8).offset(x: -4, y: 4)
                    }
                }
                .contentShape(Rectangle())
        }
        .accessibleButtonStyle(.plain)
        .accessibleButtonHoverHighlight(cornerRadius: 6)
        .help(item == .factGraph ? "Factグラフ（開発支援・高度技術者用）" : item.rawValue)
    }
}

struct DesktopHistorySidebar: View {
    @ObservedObject var model: DesktopModel
    var onSelectFact: (String) -> Void = { _ in }
    @Environment(\.colorScheme) private var colorScheme
    @State private var pendingDeleteWatches: [NativeWatch] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                if model.workspace == .agentHistory {
                    Text("エージェント履歴").font(.system(size: 14, weight: .semibold))
                    Spacer()
                    AccessibleButton("エージェント履歴を更新") { model.refreshAgentTasks() } label: {
                        Image(systemName: "arrow.clockwise")
                            .frame(width: 28, height: 28)
                            .contentShape(Rectangle())
                    }
                    .accessibleButtonStyle(.plain)
                    .accessibleButtonHoverHighlight(cornerRadius: 6)
                    .help("エージェント履歴を更新")
                    .accessibilityLabel("エージェント履歴を更新")
                } else if model.workspace == .monitoring {
                    Text("タスク").font(.system(size: 14, weight: .semibold))
                    Spacer()
                    AccessibleButton("タスクを更新") { model.refreshWatches() } label: {
                        Image(systemName: "arrow.clockwise")
                            .frame(width: 28, height: 28)
                            .contentShape(Rectangle())
                    }
                    .accessibleButtonStyle(.plain)
                    .accessibleButtonHoverHighlight(cornerRadius: 6)
                    .help("タスクを更新")
                    .accessibilityLabel("タスクを更新")
                } else {
                    AccessibleButton("新しいチャット", fillsWidth: true) { model.createSession() } label: {
                        HStack(spacing: 7) {
                            Image(systemName: "plus.bubble")
                                .font(.system(size: 14, weight: .medium))
                            Text("新しいチャット")
                                .font(.system(size: 14, weight: .medium))
                        }
                        .frame(maxWidth: .infinity, minHeight: 38)
                        .background(
                            colorScheme == .dark
                                ? Color.white.opacity(0.08)
                                : Color(nsColor: .textBackgroundColor),
                            in: Capsule()
                        )
                        .overlay(
                            Capsule()
                                .stroke(Color(nsColor: .separatorColor).opacity(colorScheme == .dark ? 0.65 : 0.9), lineWidth: 1)
                        )
                        .contentShape(Capsule())
                    }
                    .accessibleButtonStyle(.plain)
                    .accessibleButtonHoverHighlight(cornerRadius: 19)
                    .help("新しいチャット")
                    .accessibilityLabel("新しいチャット")
                }
            }
            .padding(.horizontal, 14).padding(.vertical, 12)
            Divider()
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    if model.workspace == .agentHistory {
                        AgentTaskHistoryList(
                            tasks: model.agentTasks,
                            selectedTaskID: $model.selectedAgentTaskID,
                            registeredTaskIDs: Set(model.taskRegistrationStates.compactMap { taskID, state in
                                if case .registered = state { return taskID }
                                return nil
                            }),
                            onSelect: { task in model.loadAgentTaskHistory(task) },
                            onDelete: { task in model.deleteAgentTask(task) },
                            onDeleteTasks: { tasks in model.deleteAgentTasks(tasks) }
                        )
                    } else if model.workspace == .monitoring {
                        ScheduledTaskList(
                            tasks: model.watches,
                            selectedTaskID: model.selectedWatchID ?? model.watches.first?.id,
                            onSelect: { task in
                                model.selectedWatchID = task.id
                                model.clearWatchUnread(task)
                            },
                            onDelete: { task in pendingDeleteWatches = [task] },
                            onDeleteTasks: { tasks in pendingDeleteWatches = tasks },
                            onSetEnabled: { task, enabled in model.setWatch(task, enabled: enabled) }
                        )
                    } else {
                        ForEach(model.sessions) { session in
                            SessionRow(
                                session: session,
                                isSelected: session.id == model.activeSessionID,
                                isReplying: model.isReplying(in: session.id),
                                onSelect: { model.select(session.id) },
                                onRename: { model.renameSession(session.id, title: $0) },
                                onDelete: { model.deleteSession(session.id) }
                            )
                        }
                    }
                }.padding(8)
            }
            let latestFacts = model.recentFacts()
            if model.workspace == .chat && !latestFacts.isEmpty {
                Divider()
                VStack(alignment: .leading, spacing: 6) {
                    Text("最新のFact")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 4)
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 2) {
                            ForEach(latestFacts, id: \.factId) { fact in
                                let isRag = fact.factType == "rag_reference"
                                let isWarning = !isRag && (fact.stale || !fact.valid || !fact.anomalyFlags.isEmpty)
                                let iconName = isRag ? "book.closed" : (isWarning ? "exclamationmark.triangle" : "checkmark.shield")
                                let iconColor: Color = isRag ? .purple : (isWarning ? .orange : .secondary)
                                let displayTitle = FactIntentGraphBuilder.displayTitleWithoutIDPrefix(fact.title, factID: fact.factId)
                                HistorySelectionRow(
                                    "\(isRag ? "RAG参照" : "Fact") \(displayTitle)",
                                    isSelected: model.selectedFactID == fact.factId,
                                    action: { onSelectFact(fact.factId) }
                                ) {
                                    HStack(alignment: .top, spacing: 7) {
                                        Image(systemName: iconName)
                                            .font(.system(size: 12, weight: .medium))
                                            .foregroundStyle(iconColor)
                                            .padding(.top, 2)
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(displayTitle)
                                                .font(.system(size: 12, weight: .medium))
                                                .lineLimit(2)
                                                .multilineTextAlignment(.leading)
                                            HStack(spacing: 5) {
                                                Text(fact.subjectId)
                                                    .lineLimit(1)
                                                Text("·")
                                                Text(fact.lastSeenAt)
                                                    .lineLimit(1)
                                            }
                                            .font(.system(size: 10, design: .monospaced))
                                            .foregroundStyle(.secondary)
                                        }
                                    }
                                }
                                .help(displayTitle)
                            }
                        }
                    }
                    .frame(maxHeight: 240)
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 10)
            }
            Spacer(minLength: 0)
            Divider()
            HStack(spacing: 8) {
                Image(systemName: "books.vertical").foregroundStyle(.secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text("ローカルナレッジ").font(.system(size: 13, weight: .medium))
                    Text(URL(fileURLWithPath: model.documentsDirectory).lastPathComponent).font(.system(size: 12, design: .monospaced)).foregroundStyle(.secondary)
                }
            }.padding(12)
        }
        .background(Color(nsColor: .controlBackgroundColor).opacity(0.7))
        .accessibleButtonHoverHighlight(cornerRadius: 6)
        .confirmationDialog(
            "タスクを削除しますか？",
            isPresented: Binding(
                get: { !pendingDeleteWatches.isEmpty },
                set: { if !$0 { pendingDeleteWatches = [] } }
            )
        ) {
            if pendingDeleteWatches.count == 1 {
                Button("タスクと履歴を削除", role: .destructive) {
                    let targets = pendingDeleteWatches
                    pendingDeleteWatches = []
                    model.deleteWatches(targets)
                }
            } else {
                Button("選択した\(pendingDeleteWatches.count)件を削除", role: .destructive) {
                    let targets = pendingDeleteWatches
                    pendingDeleteWatches = []
                    model.deleteWatches(targets)
                }
            }
        } message: {
            if pendingDeleteWatches.count == 1, let target = pendingDeleteWatches.first {
                Text("「\(target.name)」のスケジュールを停止し、保存されているすべての実行ログを削除します。")
            } else {
                Text("選択した\(pendingDeleteWatches.count)件のタスクのスケジュールを停止し、保存されているすべての実行ログを削除します。")
            }
        }
    }
}
