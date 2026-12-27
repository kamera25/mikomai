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
        VStack(alignment: .leading, spacing: 0) {
            headerBar
            Divider()
            HSplitView {
                taskListPane
                    .frame(minWidth: 230, idealWidth: 270, maxWidth: 360)
                taskDetailPane
                    .frame(minWidth: 380, maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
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

    private var headerBar: some View {
        HStack(spacing: 12) {
            Text("タスク").font(.system(size: 22, weight: .semibold))
            Text("起票・編集はチャット画面から行ってください")
                .font(.system(size: 13))
                .foregroundStyle(.secondary)
            Spacer()
            if !model.watchStatus.isEmpty {
                Text(model.watchStatus)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            AccessibleButton("更新") { model.refreshWatches() }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 14)
    }

    private var taskListPane: some View {
        ScrollView {
            if model.watches.isEmpty {
                VStack(spacing: 8) {
                    Image(systemName: "checklist")
                        .font(.system(size: 28))
                        .foregroundStyle(.secondary)
                    Text("登録されたタスクはありません")
                        .font(.system(size: 14, weight: .semibold))
                    Text("チャット画面で定期実行や予約タスクを依頼すると、承認後にここへ表示されます。")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                }
                .padding(24)
                .frame(maxWidth: .infinity)
            } else {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(model.watches, id: \.id) { task in
                        let isSelected = selectedWatch?.id == task.id
                        HistorySelectionRow(
                            "\(task.name)、\(ScheduledTaskPresentation.statusLabel(task.status))",
                            isSelected: isSelected,
                            action: {
                                model.selectedWatchID = task.id
                                model.clearWatchUnread(task)
                            }
                        ) {
                            VStack(alignment: .leading, spacing: 4) {
                                HStack(spacing: 6) {
                                    statusDot(for: task.status)
                                    Text(task.name)
                                        .font(.system(size: 14, weight: .medium))
                                        .lineLimit(1)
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
                                Text("\(ScheduledTaskPresentation.statusLabel(task.status)) · \(ScheduledTaskPresentation.scheduleSummary(task.ir.schedule))")
                                    .font(.system(size: 12))
                                    .foregroundStyle(.secondary)
                                    .lineLimit(1)
                                if let lastRun = task.lastRunAt {
                                    Text("直近: \(ScheduledTaskPresentation.formatTimestamp(lastRun))")
                                        .font(.system(size: 11))
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                            }
                        }
                    }
                }
                .padding(8)
            }
        }
        .background(Color(nsColor: .underPageBackgroundColor).opacity(0.4))
    }

    @ViewBuilder
    private var taskDetailPane: some View {
        if let task = selectedWatch {
            VStack(alignment: .leading, spacing: 14) {
                taskSummaryHeader(task)
                Divider()
                Text("実行結果タイムライン (\(task.history.count) 件)")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.secondary)
                ScrollView {
                    if task.history.isEmpty {
                        VStack(spacing: 8) {
                            Image(systemName: "clock")
                                .font(.system(size: 28))
                                .foregroundStyle(.secondary)
                            Text("まだ実行結果はありません")
                                .font(.system(size: 14))
                                .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(36)
                    } else {
                        LazyVStack(alignment: .leading, spacing: 10) {
                            ForEach(Array(task.history.reversed()), id: \.runId) { record in
                                runCard(task: task, record: record)
                            }
                        }
                        .padding(.bottom, 12)
                    }
                }
            }
            .padding(20)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            VStack(spacing: 10) {
                Image(systemName: "checklist")
                    .font(.system(size: 36))
                    .foregroundStyle(.secondary)
                Text("左の一覧からタスクを選択してください")
                    .font(.system(size: 15))
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func taskSummaryHeader(_ task: NativeWatch) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top, spacing: 12) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(task.name)
                        .font(.system(size: 19, weight: .semibold))
                        .textSelection(.enabled)
                    HStack(spacing: 10) {
                        statusBadge(task.status)
                        Text(ScheduledTaskPresentation.scheduleSummary(task.ir.schedule))
                            .font(.system(size: 13))
                            .foregroundStyle(.secondary)
                        Text(ScheduledTaskPresentation.notificationSummary(task.ir.notification))
                            .font(.system(size: 13))
                            .foregroundStyle(.secondary)
                    }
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
                        Label("削除", systemImage: "trash")
                    }
                    .disabled(model.updatingWatches)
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
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
    }

    private func runCard(task: NativeWatch, record: WatchRunRecord) -> some View {
        let isExpanded = expandedRunIDs.contains(record.runId)
        return GroupBox {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    Image(systemName: ScheduledTaskPresentation.outcomeIcon(record.outcome))
                        .foregroundStyle(outcomeColor(record.outcome))
                    Text(ScheduledTaskPresentation.outcomeLabel(record.outcome))
                        .font(.system(size: 13, weight: .semibold))
                    Text(ScheduledTaskPresentation.formatTimestamp(record.completedAt))
                        .font(.system(size: 12, design: .monospaced))
                        .foregroundStyle(.secondary)
                    Text(ScheduledTaskPresentation.judgmentBadge(record))
                        .font(.system(size: 11, weight: .medium))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.secondary.opacity(0.14), in: Capsule())
                    Spacer()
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
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func statusDot(for status: WatchStatus) -> some View {
        Circle()
            .fill(status == .enabled ? Color.green : (status == .completed ? Color.blue : Color.orange))
            .frame(width: 8, height: 8)
    }

    private func statusBadge(_ status: WatchStatus) -> some View {
        Text(ScheduledTaskPresentation.statusLabel(status))
            .font(.system(size: 12, weight: .medium))
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .background(
                (status == .enabled ? Color.green : (status == .completed ? Color.blue : Color.orange)).opacity(0.18),
                in: Capsule()
            )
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
