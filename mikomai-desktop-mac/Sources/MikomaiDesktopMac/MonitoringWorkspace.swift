import SwiftUI
import MikomaiBindings
import MikomaiDesktopCore

struct MonitoringWorkspace: View {
    @ObservedObject var model: DesktopModel
    @State private var taskPendingDelete: NativeWatch?
    @State private var expandedRunIDs: Set<String> = []

    private var selectedWatch: NativeWatch? {
        model.watches.first(where: { $0.id == model.selectedWatchID }) ?? model.watches.first
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !model.watchStatus.isEmpty {
                Text(model.watchStatus)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            HStack {
                Text("タスク実行履歴")
                    .font(.system(size: 16, weight: .semibold))
                Spacer()
                AccessibleButton("タスクを再読込") {
                    model.refreshWatches()
                } label: {
                    Label("更新", systemImage: "arrow.clockwise")
                }
                .help("タスクを再読込")
            }

            if let task = selectedWatch {
                taskSummaryHeader(task)
                Text("実行タイムライン (\(task.history.count) 件)")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .padding(.top, 4)
                ScrollView {
                    if task.history.isEmpty {
                        VStack(spacing: 8) {
                            Image(systemName: "clock")
                                .font(.system(size: 28))
                                .foregroundStyle(.secondary)
                            Text("まだ実行結果はありません")
                                .font(.system(size: 13))
                                .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(36)
                    } else {
                        let records = Array(task.history.reversed())
                        LazyVStack(alignment: .leading, spacing: 0) {
                            ForEach(Array(records.enumerated()), id: \.element.runId) { index, record in
                                if let date = dayDividerDate(for: records, at: index) {
                                    dayDivider(for: date)
                                }
                                runCard(task: task, record: record)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .padding(10)
                .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
            } else {
                VStack(spacing: 12) {
                    Spacer()
                    Image(systemName: "checklist")
                        .font(.system(size: 40))
                        .foregroundStyle(.secondary)
                    Text("左側の一覧からタスクを選択してください。")
                        .font(.system(size: 15))
                        .foregroundStyle(.secondary)
                    Spacer()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(nsColor: .textBackgroundColor).opacity(0.5), in: RoundedRectangle(cornerRadius: 8))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(20)
        .onAppear { model.refreshWatches() }
        .confirmationDialog(
            "タスクを削除しますか？",
            isPresented: Binding(
                get: { taskPendingDelete != nil },
                set: { if !$0 { taskPendingDelete = nil } }
            ),
            presenting: taskPendingDelete
        ) { target in
            Button("タスクと履歴を削除", role: .destructive) {
                model.deleteWatch(target)
                taskPendingDelete = nil
            }
        } message: { target in
            Text("「\(target.name)」のスケジュールを停止し、保存されているすべての実行ログを削除します。")
        }
    }

    private func taskSummaryHeader(_ task: NativeWatch) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("タスク")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                    Text(task.name)
                        .font(.system(size: 15, weight: .semibold))
                        .textSelection(.enabled)
                }
                Spacer()
                HStack(spacing: 8) {
                    if task.status != .completed {
                        AccessibleButton(task.status == .enabled ? "一時停止" : "再開") {
                            model.setWatch(task, enabled: task.status != .enabled)
                        }
                        .disabled(model.updatingWatches)
                    }
                    AccessibleButton("タスクを削除: \(task.name)", role: .destructive) {
                        taskPendingDelete = task
                    } label: {
                        Image(systemName: "trash")
                    }
                    .disabled(model.updatingWatches)
                    .help("このタスクを削除")
                    .accessibilityLabel("タスクを削除: \(task.name)")
                }
            }

            HStack(spacing: 16) {
                ScheduledTaskStatusLabel(status: task.status, showsStatusName: true)
                Text(ScheduledTaskPresentation.scheduleSummary(task.ir.schedule))
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                Text(ScheduledTaskPresentation.notificationSummary(task.ir.notification))
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                if let lastRun = task.lastRunAt {
                    Text("直近: \(ScheduledTaskPresentation.formatTimestamp(lastRun))")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                }
            }

            VStack(alignment: .leading, spacing: 4) {
                Text("実行ステップ (\(task.ir.steps.count))")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(.secondary)
                ForEach(task.ir.steps, id: \.id) { step in
                    Text("• \(ScheduledTaskPresentation.stepSummary(step))")
                        .font(.system(size: 12, design: .monospaced))
                        .textSelection(.enabled)
                }
            }

            if !task.ir.successRules.isEmpty || (task.ir.semanticCriterion?.isEmpty == false) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("成否判定条件")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.secondary)
                    ForEach(Array(task.ir.successRules.enumerated()), id: \.offset) { _, rule in
                        Text("• \(ScheduledTaskPresentation.ruleSummary(rule))")
                            .font(.system(size: 12))
                    }
                    if let criterion = task.ir.semanticCriterion, !criterion.isEmpty {
                        Text("• [Nev補助] \(criterion)")
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                    }
                }
            }

            if !task.ir.extractors.isEmpty || (task.ir.answerTemplate?.isEmpty == false) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("回答パース IR")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.secondary)
                    ForEach(Array(task.ir.extractors.enumerated()), id: \.offset) { _, extractor in
                        Text("• \(ScheduledTaskPresentation.extractorSummary(extractor))")
                            .font(.system(size: 12, design: .monospaced))
                            .textSelection(.enabled)
                    }
                    if let template = task.ir.answerTemplate, !template.isEmpty {
                        Text("テンプレート: \(template)")
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                            .textSelection(.enabled)
                    }
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
    }

    private func dayDividerDate(for records: [WatchRunRecord], at index: Int) -> Date? {
        guard records.indices.contains(index),
              let date = AgentTaskHistoryPresentation.parseTimestamp(records[index].completedAt) else { return nil }
        guard let previous = records[..<index].reversed()
            .compactMap({ AgentTaskHistoryPresentation.parseTimestamp($0.completedAt) })
            .first else { return date }
        return Calendar.current.isDate(previous, inSameDayAs: date) ? nil : date
    }

    private func dayDivider(for date: Date) -> some View {
        HStack(spacing: 10) {
            Rectangle().fill(Color.secondary.opacity(0.35)).frame(height: 1)
            Text(AgentTaskHistoryPresentation.dateLabel(date))
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(.secondary)
                .fixedSize()
            Rectangle().fill(Color.secondary.opacity(0.35)).frame(height: 1)
        }
        .padding(.vertical, 14)
        .accessibilityElement(children: .combine)
    }

    private func runCard(task: NativeWatch, record: WatchRunRecord) -> some View {
        let isExpanded = expandedRunIDs.contains(record.runId)
        return HStack(alignment: .top, spacing: 10) {
            Image(systemName: ScheduledTaskPresentation.outcomeIcon(record.outcome))
                .font(.system(size: 16, weight: .medium))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(outcomeColor(record.outcome))
                .frame(width: 22, height: 22)
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(ScheduledTaskPresentation.outcomeLabel(record.outcome))
                        .font(.system(size: 14, weight: .semibold))
                    Text(ScheduledTaskPresentation.judgmentBadge(record))
                        .font(.system(size: 11, weight: .medium))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.secondary.opacity(0.14), in: Capsule())
                    Spacer(minLength: 8)
                    Text(ScheduledTaskPresentation.formatTimestamp(record.completedAt))
                        .font(.system(size: 12, design: .monospaced))
                        .foregroundStyle(.secondary)
                    AccessibleButton(isExpanded ? "閉じる" : "詳細") {
                        if isExpanded {
                            expandedRunIDs.remove(record.runId)
                        } else {
                            expandedRunIDs.insert(record.runId)
                        }
                    }
                    AccessibleButton("ログを削除", role: .destructive) {
                        model.deleteWatchRun(task, runID: record.runId)
                    } label: {
                        Image(systemName: "trash")
                    }
                    .disabled(model.updatingWatches)
                    .help("この実行ログを削除")
                }

                if let answer = record.answer, !answer.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Text(answer)
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(Color.primary)
                        .textSelection(.enabled)
                    Text(record.judgmentReason)
                        .font(.system(size: 12))
                        .foregroundStyle(record.outcome == .failed ? Color.red : Color.secondary)
                        .textSelection(.enabled)
                } else {
                    Text(record.judgmentReason)
                        .font(.system(size: 13))
                        .foregroundStyle(record.outcome == .failed ? Color.red : Color.primary)
                        .textSelection(.enabled)
                }

                if !record.notifications.isEmpty {
                    ForEach(Array(record.notifications.enumerated()), id: \.offset) { _, n in
                        Label(n.message, systemImage: "bell.badge")
                            .font(.system(size: 12))
                            .foregroundStyle(.orange)
                    }
                }

                if isExpanded {
                    Divider()
                    if !record.extractedValues.isEmpty {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("抽出結果")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(.secondary)
                            ForEach(Array(record.extractedValues.enumerated()), id: \.offset) { _, item in
                                HStack(alignment: .top, spacing: 8) {
                                    Text(item.label ?? item.name)
                                        .font(.system(size: 12, weight: .medium))
                                        .foregroundStyle(.secondary)
                                    Text(item.value)
                                        .font(.system(size: 12, design: .monospaced))
                                        .textSelection(.enabled)
                                    Spacer(minLength: 0)
                                }
                            }
                        }
                        .padding(8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 4))
                    }
                    ForEach(record.steps, id: \.stepId) { step in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text("[\(step.stepId)] \(step.target) · \(step.command)")
                                    .font(.system(size: 12, weight: .semibold, design: .monospaced))
                                Spacer()
                                Text("\(step.durationMs)ms")
                                    .font(.system(size: 11, design: .monospaced))
                                    .foregroundStyle(.secondary)
                            }
                            if let error = step.error {
                                Text(error)
                                    .font(.system(size: 12, design: .monospaced))
                                    .foregroundStyle(.red)
                                    .textSelection(.enabled)
                            }
                            if !step.output.isEmpty {
                                Text(step.output)
                                    .font(.system(size: 12, design: .monospaced))
                                    .textSelection(.enabled)
                                    .padding(8)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 4))
                            }
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 6)
    }

    private func outcomeColor(_ outcome: RunOutcome) -> Color {
        switch outcome {
        case .succeeded: .green
        case .failed: .red
        case .indeterminate: .orange
        case .cancelled: .secondary
        }
    }
}

struct ScheduledTaskList: View {
    let tasks: [NativeWatch]
    let selectedTaskID: String?
    let onSelect: (NativeWatch) -> Void
    let onDelete: (NativeWatch) -> Void
    var onDeleteTasks: (([NativeWatch]) -> Void)? = nil
    var onSetEnabled: ((NativeWatch, Bool) -> Void)? = nil

    @State private var selectedIDs: Set<String> = []
    @State private var anchorID: String?

    var body: some View {
        Group {
            if tasks.isEmpty {
                Text("登録されたタスクはありません")
                    .font(.system(size: 14)).foregroundStyle(.secondary).padding(8)
            } else {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(tasks, id: \.id) { task in
                        HistorySelectionRow("\(task.name)、\(ScheduledTaskPresentation.statusLabel(task.status))、\(ScheduledTaskPresentation.scheduleSummary(task.ir.schedule))", isSelected: selectedIDs.contains(task.id), action: {
                            handleSelect(task, modifiers: [])
                        }, modifierAction: { modifiers in
                            handleSelect(task, modifiers: modifiers)
                        }) {
                            VStack(alignment: .leading, spacing: 4) {
                                HStack(spacing: 6) {
                                    Text(task.name)
                                        .font(.system(size: 14, weight: .medium))
                                        .lineLimit(2)
                                    Spacer(minLength: 4)
                                    if task.unreadNotifications > 0 {
                                        Text("\(task.unreadNotifications)")
                                            .font(.system(size: 11, weight: .semibold))
                                            .foregroundStyle(.white)
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 1)
                                            .background(Color.red, in: Capsule())
                                    }
                                }
                                HStack(spacing: 8) {
                                    ScheduledTaskStatusLabel(status: task.status, showsStatusName: true)
                                    Text(ScheduledTaskPresentation.scheduleSummary(task.ir.schedule))
                                        .font(.system(size: 12))
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                                if let lastRun = task.lastRunAt {
                                    Text("直近: \(ScheduledTaskPresentation.formatTimestamp(lastRun))")
                                        .font(.system(size: 11))
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                            }
                        }
                        .contextMenu {
                            Button("全選択") { selectAll() }
                            if let onSetEnabled {
                                if task.status == .enabled {
                                    Button("一時停止") {
                                        onSetEnabled(task, false)
                                    }
                                } else if task.status == .paused {
                                    Button("再開") {
                                        onSetEnabled(task, true)
                                    }
                                }
                            }
                            Button("削除", role: .destructive) {
                                delete(for: task)
                            }
                        }
                    }
                }
            }
        }
        .background(HistoryListKeyboardBridge(
            onSelectAll: { selectAll() },
            onDelete: { deleteSelected() }
        ))
        .onAppear { syncSelection() }
        .onChange(of: selectedTaskID) { _ in syncSelection() }
        .onChange(of: tasks.map(\.id)) { _ in pruneSelection() }
    }

    private func syncSelection() {
        if let selectedTaskID, tasks.contains(where: { $0.id == selectedTaskID }) {
            if selectedIDs.isEmpty || !selectedIDs.contains(selectedTaskID) {
                selectedIDs = [selectedTaskID]
                anchorID = selectedTaskID
            }
        } else if selectedTaskID == nil, let selected = selectedIDs.first, tasks.contains(where: { $0.id == selected }) {
            return
        } else {
            selectedIDs.removeAll()
            anchorID = nil
        }
    }

    private func pruneSelection() {
        let valid = Set(tasks.map(\.id))
        selectedIDs.formIntersection(valid)
        if let anchorID, !valid.contains(anchorID) { self.anchorID = nil }
        if selectedIDs.isEmpty, let selectedTaskID, valid.contains(selectedTaskID) {
            selectedIDs = [selectedTaskID]
            anchorID = selectedTaskID
        }
    }

    private func handleSelect(_ task: NativeWatch, modifiers: NSEvent.ModifierFlags) {
        let targetIndex = tasks.firstIndex(where: { $0.id == task.id })
        if modifiers.contains(.shift),
           let anchor = anchorID ?? selectedTaskID,
           let anchorIndex = tasks.firstIndex(where: { $0.id == anchor }),
           let targetIndex {
            let range = min(anchorIndex, targetIndex)...max(anchorIndex, targetIndex)
            selectedIDs = Set(tasks[range].map(\.id))
        } else if modifiers.contains(.command) {
            if selectedIDs.contains(task.id) {
                selectedIDs.remove(task.id)
                if selectedTaskID == task.id, let next = tasks.first(where: { selectedIDs.contains($0.id) }) {
                    onSelect(next)
                }
                return
            }
            selectedIDs.insert(task.id)
            anchorID = task.id
        } else {
            selectedIDs = [task.id]
            anchorID = task.id
        }
        onSelect(task)
    }

    private func selectAll() {
        selectedIDs = Set(tasks.map(\.id))
        anchorID = tasks.first?.id
        if selectedTaskID == nil, let first = tasks.first {
            onSelect(first)
        }
    }

    private func delete(for task: NativeWatch) {
        let targets: [NativeWatch]
        if selectedIDs.contains(task.id), selectedIDs.count > 1 {
            targets = tasks.filter { selectedIDs.contains($0.id) }
        } else {
            targets = [task]
        }
        delete(targets)
    }

    private func deleteSelected() {
        guard !selectedIDs.isEmpty else { return }
        delete(tasks.filter { selectedIDs.contains($0.id) })
    }

    private func delete(_ targets: [NativeWatch]) {
        guard !targets.isEmpty else { return }
        if let onDeleteTasks {
            onDeleteTasks(targets)
        } else {
            for target in targets { onDelete(target) }
        }
    }
}
struct ScheduledTaskStatusLabel: View {
    let status: WatchStatus
    var showsStatusName = false

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: statusSystemImage)
                .symbolRenderingMode(.hierarchical)
            if showsStatusName {
                Text(ScheduledTaskPresentation.statusLabel(status))
            }
        }
        .font(.system(size: 13))
        .foregroundStyle(statusColor)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(ScheduledTaskPresentation.statusLabel(status)))
    }

    private var statusSystemImage: String {
        switch status {
        case .enabled: "play.circle.fill"
        case .paused: "pause.circle.fill"
        case .completed: "checkmark.circle.fill"
        }
    }

    private var statusColor: Color {
        switch status {
        case .enabled: .green
        case .paused: .orange
        case .completed: .blue
        }
    }
}

struct TaskProposalCard: View {
    let proposal: TaskProposal
    let onApprove: () -> Void
    let onDismiss: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Label(ScheduledTaskPresentation.proposalActionLabel(proposal.action), systemImage: "checklist")
                    .font(.system(size: 13, weight: .semibold))
                Spacer()
                Text(proposal.name)
                    .font(.system(size: 13, weight: .medium))
                    .lineLimit(1)
            }
            Text(proposal.summary)
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
            if let ir = proposal.ir {
                Text("スケジュール: \(ScheduledTaskPresentation.scheduleSummary(ir.schedule)) · \(ScheduledTaskPresentation.notificationSummary(ir.notification))")
                    .font(.system(size: 12))
                ForEach(ir.steps, id: \.id) { step in
                    Text("• \(ScheduledTaskPresentation.stepSummary(step))")
                        .font(.system(size: 12, design: .monospaced))
                }
                if !ir.extractors.isEmpty {
                    Text("回答パース IR:")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(.secondary)
                    ForEach(Array(ir.extractors.enumerated()), id: \.offset) { _, extractor in
                        Text("• \(ScheduledTaskPresentation.extractorSummary(extractor))")
                            .font(.system(size: 11, design: .monospaced))
                    }
                }
            }
            HStack {
                Spacer()
                AccessibleButton("却下", action: onDismiss)
                AccessibleButton("承認して反映", action: onApprove)
                    .accessibleButtonStyle(.prominent)
            }
        }
        .padding(12)
        .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color.accentColor.opacity(0.45), lineWidth: 1))
    }
}
