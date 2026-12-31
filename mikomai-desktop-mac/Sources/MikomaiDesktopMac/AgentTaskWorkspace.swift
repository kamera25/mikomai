import SwiftUI
import MikomaiDesktopCore
import MikomaiBindings

struct HistorySelectionRow<Content: View>: View {
    let title: String
    let isSelected: Bool
    let action: () -> Void
    let modifierAction: ((NSEvent.ModifierFlags) -> Void)?
    private let content: Content
    let accessibilityActions: [AccessibleControlAction]
    let onRename: (() -> Void)?

    init(_ title: String, isSelected: Bool, action: @escaping () -> Void, modifierAction: ((NSEvent.ModifierFlags) -> Void)? = nil, accessibilityActions: [AccessibleControlAction] = [], onRename: (() -> Void)? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.isSelected = isSelected
        self.action = action
        self.modifierAction = modifierAction
        self.content = content()
        self.accessibilityActions = accessibilityActions
        self.onRename = onRename
    }

    var body: some View {
        AccessibleButton(title, value: isSelected ? "選択中" : "未選択", accessibilityActions: accessibilityActions, onRename: onRename, modifierAction: modifierAction, fillsWidth: true, action: action) {
            content
                .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                .padding(.horizontal, 8)
                .padding(.vertical, 4)
                .background(isSelected ? Color(nsColor: .selectedContentBackgroundColor).opacity(0.16) : .clear, in: RoundedRectangle(cornerRadius: 5))
                .contentShape(Rectangle())
        }
        .accessibleButtonStyle(.plain)
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
    }
}

struct AgentTaskHistoryList: View {
    let tasks: [NativeAgentTask]
    @Binding var selectedTaskID: String?
    var registeredTaskIDs: Set<String> = []
    let onSelect: (NativeAgentTask) -> Void
    var onDelete: ((NativeAgentTask) -> Void)? = nil
    var onDeleteTasks: (([NativeAgentTask]) -> Void)? = nil

    @State private var selectedIDs: Set<String> = []
    @State private var anchorID: String?

    var body: some View {
        Group {
            if tasks.isEmpty {
                Text("エージェント履歴はありません")
                    .font(.system(size: 14)).foregroundStyle(.secondary).padding(8)
            } else {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(AgentTaskHistoryPresentation.taskDateGroups(tasks)) { group in
                        VStack(alignment: .leading, spacing: 2) {
                            historyDayDivider(group.date.map { AgentTaskHistoryPresentation.dateLabel($0) } ?? "日時不明")
                            ForEach(group.tasks) { task in
                                let isRegistered = task.isTaskRegistered || registeredTaskIDs.contains(task.id)
                                HStack(spacing: 0) {
                                    HistorySelectionRow("\(task.goal)、\(AgentTaskHistoryIcon(status: task.status).accessibilityLabel)、\(task.eventCount)件\(isRegistered ? "、タスク登録済み" : "")", isSelected: selectedIDs.contains(task.id), action: {
                                        handleSelect(task, modifiers: [])
                                    }, modifierAction: { modifiers in
                                        handleSelect(task, modifiers: modifiers)
                                    }) {
                                        VStack(alignment: .leading, spacing: 4) {
                                            Text(task.goal).font(.system(size: 14, weight: .medium)).lineLimit(2)
                                            HStack(spacing: 8) {
                                                AgentTaskStatusLabel(status: task.status, updatedAt: task.lastEventAt, showsUnknownTime: true)
                                                Text("\(task.eventCount)件")
                                                    .font(.system(size: 12)).foregroundStyle(.secondary)
                                                if isRegistered {
                                                    Image(systemName: "checklist")
                                                        .font(.system(size: 12))
                                                        .foregroundStyle(Color.accentColor)
                                                        .accessibilityLabel("タスク登録済み")
                                                        .help("タスク登録済み")
                                                }
                                            }
                                        }
                                    }
                                    .contextMenu {
                                        Button("全選択") { selectAll() }
                                        if let onDelete {
                                            Button("削除", role: .destructive) {
                                                delete(for: task)
                                            }
                                        }
                                    }
                                }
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

    private func handleSelect(_ task: NativeAgentTask, modifiers: NSEvent.ModifierFlags) {
        let indexPath = tasks.firstIndex(where: { $0.id == task.id })
        if modifiers.contains(.shift),
           let anchor = anchorID ?? selectedTaskID,
           let anchorIndex = tasks.firstIndex(where: { $0.id == anchor }),
           let targetIndex = indexPath {
            let range = min(anchorIndex, targetIndex)...max(anchorIndex, targetIndex)
            selectedIDs = Set(tasks[range].map(\.id))
        } else if modifiers.contains(.command) {
            if selectedIDs.contains(task.id) {
                selectedIDs.remove(task.id)
                if selectedTaskID == task.id {
                    if let next = tasks.first(where: { selectedIDs.contains($0.id) }) {
                        selectedTaskID = next.id
                        onSelect(next)
                    } else {
                        selectedTaskID = nil
                    }
                }
                return
            }
            selectedIDs.insert(task.id)
            anchorID = task.id
        } else {
            selectedIDs = [task.id]
            anchorID = task.id
        }
        selectedTaskID = task.id
        onSelect(task)
    }

    private func selectAll() {
        selectedIDs = Set(tasks.map(\.id))
        anchorID = tasks.first?.id
        if selectedTaskID == nil, let first = tasks.first {
            selectedTaskID = first.id
            onSelect(first)
        }
    }

    private func delete(for task: NativeAgentTask) {
        let targets: [NativeAgentTask]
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

    private func delete(_ targets: [NativeAgentTask]) {
        guard !targets.isEmpty else { return }
        if let onDeleteTasks {
            onDeleteTasks(targets)
        } else {
            for target in targets { onDelete?(target) }
        }
    }

    private func historyDayDivider(_ title: String) -> some View {
        HStack(spacing: 7) {
            Rectangle().fill(Color.secondary.opacity(0.35)).frame(height: 1)
            Text(title)
                .font(.system(size: 11, weight: .medium)).foregroundStyle(.secondary)
                .fixedSize()
            Rectangle().fill(Color.secondary.opacity(0.35)).frame(height: 1)
        }
        .padding(.horizontal, 6)
        .padding(.top, 10)
        .padding(.bottom, 4)
        .accessibilityElement(children: .combine)
    }
}
struct AgentTaskWorkspace: View {
    let tasks: [NativeAgentTask]
    var errorMessage: String = ""
    var statusMessage: String = ""
    @Binding var selectedTaskID: String?
    let selectedHistory: [AgentTaskHistoryItem]
    let onRefresh: () -> Void
    let onRerunTask: (NativeAgentTask) -> Void
    let canRerunTask: Bool
    var canRegisterTask: Bool = false
    var onRegisterTask: ((NativeAgentTask, String) -> Void)? = nil
    var registrationState: AgentTaskRegistrationState? = nil
    var onOpenRegisteredTask: ((String?) -> Void)? = nil
    let onResumeTask: (NativeAgentTask) -> Void
    let onDeleteTask: (NativeAgentTask) -> Void
    let onDeleteAllTasks: () -> Void

    @State private var showingDeleteAllConfirm = false
    @State private var showingRegisterSheet = false
    @State private var registerScheduleText = ""
    @State private var registerErrorMessage = ""
    @FocusState private var isRegisterScheduleFocused: Bool
    private var selectedTask: NativeAgentTask? { tasks.first(where: { $0.id == selectedTaskID }) }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !errorMessage.isEmpty { Text(errorMessage).foregroundStyle(.red).textSelection(.enabled) }
            HStack {
                Text("エージェント実行履歴").font(.system(size: 16, weight: .semibold))
                Spacer()
                AccessibleButton("エージェント履歴を再読込") {
                    onRefresh()
                } label: {
                    Label("更新", systemImage: "arrow.clockwise")
                }
                .help("エージェント履歴を再読込")

                if !tasks.isEmpty {
                    AccessibleButton("全履歴を削除", role: .destructive) {
                        showingDeleteAllConfirm = true
                    } label: {
                        Label("全履歴を削除", systemImage: "trash")
                    }
                    .confirmationDialog("エージェント実行履歴をすべて削除しますか？", isPresented: $showingDeleteAllConfirm) {
                        Button("すべての履歴を削除", role: .destructive) {
                            onDeleteAllTasks()
                        }
                    } message: {
                        Text("保存されているすべてのエージェント実行履歴ファイルを削除します。この操作は取り消せません。")
                    }
                }
            }

            if let selectedTask {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .top) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("ゴール").font(.system(size: 12, weight: .medium)).foregroundStyle(.secondary)
                            Text(selectedTask.goal).font(.system(size: 15, weight: .semibold)).textSelection(.enabled)
                        }
                        Spacer()
                        HStack(spacing: 8) {
                            AccessibleButton("再実行") { onRerunTask(selectedTask) }
                                .disabled(!canRerunTask && !canRegisterTask)
                                .help(canRegisterTask ? "記録された読み取り専用ステップをLLMなしで決定的に再実行し、新規チャットに結果を表示" : "決定的なステップを抽出できないため、最初のプロンプトを新規チャットで実行")
                            AccessibleButton("タスクとして登録") {
                                registerScheduleText = ""
                                registerErrorMessage = ""
                                showingRegisterSheet = true
                            }
                            .disabled(!canRegisterTask || onRegisterTask == nil)
                            .help(canRegisterTask ? "この履歴の読み取り専用ステップを定期タスクとして登録" : "読み取り専用の実行ステップがないためタスク登録できません")
                            AccessibleButton("調査を再開") { onResumeTask(selectedTask) }
                                .accessibleButtonStyle(.prominent)
                            AccessibleButton("エージェント履歴を削除: \(selectedTask.goal)", role: .destructive) {
                                onDeleteTask(selectedTask)
                            } label: {
                                Image(systemName: "trash")
                            }
                            .help("この履歴を削除")
                            .accessibilityLabel("エージェント履歴を削除: \(selectedTask.goal)")
                        }
                    }

                    HStack(spacing: 16) {
                        AgentTaskStatusLabel(status: selectedTask.status, updatedAt: selectedTask.lastEventAt, showsStatusName: true)
                        if let start = AgentTaskHistoryPresentation.parseTimestamp(selectedTask.startedAt) {
                            Text("開始: \(AgentTaskHistoryPresentation.dateLabel(start)) \(AgentTaskHistoryPresentation.timeLabel(start))")
                                .font(.system(size: 12)).foregroundStyle(.secondary)
                        }
                        Text("\(selectedTask.eventCount)件のイベント")
                            .font(.system(size: 12)).foregroundStyle(.secondary)
                    }
                }
                .padding(12).frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 8))

                if let registrationState {
                    taskRegistrationStatusRow(registrationState)
                }

                Text("実行タイムライン (\(selectedHistory.count) 件)")
                    .font(.system(size: 13, weight: .semibold)).foregroundStyle(.secondary)
                    .padding(.top, 4)

                ScrollView {
                    if selectedHistory.isEmpty {
                        Text("選択したタスクの記録はありません")
                            .font(.system(size: 13)).foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(8)
                    } else {
                        LazyVStack(alignment: .leading, spacing: 0) {
                            ForEach(Array(selectedHistory.enumerated()), id: \.element.id) { index, item in
                                if let date = item.timestamp,
                                   AgentTaskHistoryPresentation.startsNewDay(at: index, in: selectedHistory) {
                                    dayDivider(for: date)
                                }
                                historyRow(item)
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
                    Image(systemName: "clock.arrow.circlepath")
                        .font(.system(size: 40)).foregroundStyle(.secondary)
                    Text("左側の一覧から実行履歴を選択してください。")
                        .font(.system(size: 15)).foregroundStyle(.secondary)
                    Spacer()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(nsColor: .textBackgroundColor).opacity(0.5), in: RoundedRectangle(cornerRadius: 8))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .sheet(isPresented: $showingRegisterSheet) {
            if let selectedTask {
                VStack(alignment: .leading, spacing: 14) {
                    Text("タスクとして登録")
                        .font(.system(size: 16, weight: .semibold))
                    Text("どの頻度で実行しますか？")
                        .font(.system(size: 13))
                    TextField("例: 5分ごと / 毎日 09:00 / 毎週月曜 10:00", text: $registerScheduleText)
                        .textFieldStyle(.roundedBorder)
                        .focused($isRegisterScheduleFocused)
                        .onSubmit {
                            submitRegisterTask(selectedTask)
                        }
                    if !registerErrorMessage.isEmpty {
                        Text(registerErrorMessage)
                            .font(.system(size: 12))
                            .foregroundStyle(.red)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    HStack {
                        Spacer()
                        Button("キャンセル") {
                            showingRegisterSheet = false
                        }
                        .keyboardShortcut(.cancelAction)
                        Button("登録") {
                            submitRegisterTask(selectedTask)
                        }
                        .keyboardShortcut(.defaultAction)
                        .disabled(registerScheduleText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
                .padding(20)
                .frame(width: 420)
                .onAppear {
                    isRegisterScheduleFocused = true
                }
            }
        }
    }

    @ViewBuilder
    private func taskRegistrationStatusRow(_ state: AgentTaskRegistrationState) -> some View {
        HStack(spacing: 8) {
            switch state {
            case let .registering(message):
                ProgressView()
                    .controlSize(.small)
                    .accessibilityLabel("タスク登録中")
                Text(message)
                    .font(.system(size: 13))
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
                Spacer(minLength: 0)
            case let .registered(watchID, name):
                Image(systemName: "checkmark.circle.fill")
                    .font(.system(size: 15))
                    .symbolRenderingMode(.hierarchical)
                    .foregroundStyle(.green)
                    .accessibilityLabel("登録済み")
                Text("登録済み")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.green)
                Text("「\(name)」")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Spacer(minLength: 8)
                if let onOpenRegisteredTask {
                    AccessibleButton("タスクへ移動") {
                        onOpenRegisteredTask(watchID)
                    } label: {
                        Label("タスクを開く", systemImage: "arrow.right.circle")
                    }
                    .controlSize(.small)
                    .help("登録されたタスクを開く")
                }
            case let .failed(message):
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 15))
                    .symbolRenderingMode(.hierarchical)
                    .foregroundStyle(.red)
                    .accessibilityLabel("登録失敗")
                Text(message)
                    .font(.system(size: 13))
                    .foregroundStyle(.red)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(nsColor: .controlBackgroundColor).opacity(0.8), in: RoundedRectangle(cornerRadius: 8))
    }

    private func submitRegisterTask(_ task: NativeAgentTask) {
        guard let onRegisterTask else { return }
        let input = registerScheduleText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !input.isEmpty else {
            registerErrorMessage = "頻度を解釈できませんでした。例: 5分ごと / 毎日 09:00 / 毎週月曜 10:00"
            isRegisterScheduleFocused = true
            return
        }
        registerErrorMessage = ""
        showingRegisterSheet = false
        onRegisterTask(task, input)
    }

    private func dayDivider(for date: Date) -> some View {
        HStack(spacing: 10) {
            Rectangle().fill(Color.secondary.opacity(0.35)).frame(height: 1)
            Text(AgentTaskHistoryPresentation.dateLabel(date))
                .font(.system(size: 12, weight: .medium)).foregroundStyle(.secondary)
                .fixedSize()
            Rectangle().fill(Color.secondary.opacity(0.35)).frame(height: 1)
        }
        .padding(.vertical, 14)
    }

    private func historyRow(_ item: AgentTaskHistoryItem) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: item.icon.systemImage)
                .font(.system(size: 16, weight: .medium))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(iconColor(for: item.icon))
                .frame(width: 22, height: 22)
                .accessibilityLabel(item.icon.accessibilityLabel)
                .help(item.icon.accessibilityLabel)
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline) {
                    Text(item.title).font(.system(size: 14, weight: .semibold))
                    Spacer(minLength: 8)
                    Text(item.timestamp.map { AgentTaskHistoryPresentation.timeLabel($0) } ?? "時刻不明")
                        .font(.system(size: 12, design: .monospaced)).foregroundStyle(.secondary)
                }
                if !item.detail.isEmpty {
                    Text(item.detail)
                        .font(.system(size: 12, design: .monospaced))
                        .textSelection(.enabled)
                        .padding(6)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color(nsColor: .controlBackgroundColor).opacity(0.5), in: RoundedRectangle(cornerRadius: 4))
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 6)
    }

    private func iconColor(for icon: AgentTaskHistoryIcon) -> Color {
        switch icon {
        case .pending, .awaitingApproval, .awaitingInput: .orange
        case .running: .blue
        case .completed: .green
        case .failed: .red
        case .started, .observation, .unknown: .secondary
        }
    }
}

struct AgentTaskStatusLabel: View {
    let status: AgentTaskStatus
    let updatedAt: String?
    var showsStatusName = false
    var showsUnknownTime = false

    private var icon: AgentTaskHistoryIcon { AgentTaskHistoryIcon(status: status) }
    private var timestamp: String? {
        if showsUnknownTime {
            return AgentTaskHistoryPresentation.taskUpdateTimeLabel(updatedAt)
        }
        guard let updatedAt, let date = AgentTaskHistoryPresentation.parseTimestamp(updatedAt) else { return nil }
        return AgentTaskHistoryPresentation.timeLabel(date)
    }

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: icon.systemImage)
                .symbolRenderingMode(.hierarchical)
            if showsStatusName {
                Text(icon.accessibilityLabel)
            }
            if let timestamp {
                Text("· \(timestamp)").foregroundStyle(.secondary)
            }
        }
        .font(.system(size: 13))
        .foregroundStyle(color)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text([icon.accessibilityLabel, timestamp].compactMap { $0 }.joined(separator: " · ")))
        .help(icon.accessibilityLabel)
    }

    private var color: Color {
        switch icon {
        case .pending, .awaitingApproval, .awaitingInput: .orange
        case .running: .blue
        case .completed: .green
        case .failed: .red
        case .started, .observation, .unknown: .secondary
        }
    }
}
