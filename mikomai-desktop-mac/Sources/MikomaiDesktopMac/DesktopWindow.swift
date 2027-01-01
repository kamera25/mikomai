import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore

// MARK: - Main Desktop Window

struct DesktopWindow: View {
    @ObservedObject var model: DesktopModel

    @State private var window: NSWindow?
    @State private var isTiled = false
    @State private var wasHistoryOpenBeforeTiling = true
    @State private var wasRightPaneOpenBeforeTiling = false
    @State private var currentContainerWidth: CGFloat = 1120

    @State private var historyWidth: CGFloat = 248
    @State private var isHistoryOpen = true
    @AppStorage("mikomai.desktop.mac.rightPaneWidth") private var rightPaneWidth = 330.0
    @AppStorage("mikomai.desktop.mac.developerMode") private var developerMode = false
    @State private var isRightPaneOpen = false
    @State private var rightPaneTab = "diff"
    @State private var renderedRightPaneWidth: CGFloat = 330

    @State private var selectedConnectionID: UUID?
    @State private var operationAlert = ""
    @State private var isOperationRunning = false
    @State private var operationRationale = "選択した変更案を適用する"

    var body: some View {
        windowObservers
            .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResizeNotification)) { notif in
                updateWindowIfNeeded(notif)
            }
            .onReceive(NotificationCenter.default.publisher(for: NSWindow.didMoveNotification)) { notif in
                updateWindowIfNeeded(notif)
            }
            .alert("保存エラー", isPresented: Binding(
                get: { !model.persistenceError.isEmpty },
                set: { if !$0 { model.persistenceError = "" } }
            )) { Button("OK", role: .cancel) {} } message: { Text(model.persistenceError) }
            .alert(item: $model.watchAlert) { alert in
                Alert(title: Text("タスク通知"), message: Text(alert.message), dismissButton: .default(Text("閉じる")))
            }
    }

    private var windowStage: some View {
        GeometryReader { geometry in
            windowContent(geometry: geometry)
        }
        .toolbar { windowToolbar }
        .toolbarBackground(Color(nsColor: .controlBackgroundColor), for: .windowToolbar)
        .toolbarBackground(.visible, for: .windowToolbar)
        .sheet(item: $model.editingConnection) { connection in
            ConnectionEditor(
                connection: connection,
                globalConsolePort: model.settings.consolePort,
                initialSnmpCommunity: model.pendingInitialSnmpCommunity,
                onTestConnection: { tested, pwd, enPwd, onTaskID in
                    await model.testConnection(tested, password: pwd, enablePassword: enPwd, onTaskID: onTaskID)
                },
                onCancelTest: { taskID in
                    model.cancelConnectionTest(taskID: taskID)
                }
            ) { saved, pwd, enPwd, snmpComm, snmpAuth, snmpPriv, autoFetch in
                Task {
                    await model.saveConnection(
                        saved,
                        password: pwd,
                        enablePassword: enPwd,
                        snmpCommunity: snmpComm,
                        snmpAuthPassphrase: snmpAuth,
                        snmpPrivPassphrase: snmpPriv,
                        autoFetchDeviceInfo: autoFetch
                    )
                }
            }
        }
    }

    private var windowObservers: some View {
        windowStage
            .alert(
                "SNMP 情報を追加しますか？",
                isPresented: Binding(
                    get: { model.pendingSnmpPrompt != nil },
                    set: { if !$0 { Task { await model.respondToSnmpPrompt(accepted: false) } } }
                ),
                presenting: model.pendingSnmpPrompt
            ) { _ in
                Button("追加する") {
                    Task { await model.respondToSnmpPrompt(accepted: true) }
                }
                Button("今はしない", role: .cancel) {
                    Task { await model.respondToSnmpPrompt(accepted: false) }
                }
            } message: { prompt in
                if let v = prompt.detectedVersion {
                    Text("\(prompt.deviceName) の Config から SNMP 設定候補（\(v)）が見つかりました。機器情報に登録しますか？（この確認は最初の1回のみ表示されます）")
                } else {
                    Text("\(prompt.deviceName) に SNMP 情報を登録しますか？（この確認は最初の1回のみ表示されます）")
                }
            }
            .onChange(of: model.operationPlan?.id) { _ in
                guard let plan = model.operationPlan,
                      let id = UUID(uuidString: plan.args.deviceSnapshot.id) else { return }
                selectedConnectionID = id
                model.workspace = .chat
                if rightPaneTab != "debug" {
                    rightPaneTab = "diff"
                    isRightPaneOpen = true
                }
            }
            .onChange(of: model.executionResultsInActiveSession.last?.id) { id in
                guard id != nil, !(isRightPaneOpen && rightPaneTab == "debug") else { return }
                rightPaneTab = "execution"
                isRightPaneOpen = true
            }
            .onChange(of: model.workspace) { workspace in
                if keepsHistorySidebarVisible(for: workspace) && !isTiled {
                    isHistoryOpen = true
                }
            }
            .onChange(of: developerMode) { enabled in
                if !enabled && rightPaneTab == "debug" {
                    rightPaneTab = "diff"
                }
            }
            .onAppear {
                if !developerMode && rightPaneTab == "debug" {
                    rightPaneTab = "diff"
                }
                model.startWatchService()
            }
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)) { _ in
                model.flushSessionsSynchronously()
                model.stopWatchService()
            }
    }

    private func updateWindowIfNeeded(_ notification: Notification) {
        if let w = notification.object as? NSWindow, window == nil || w == window {
            if window == nil { window = w }
            evaluateTiling(containerWidth: currentContainerWidth)
        }
    }

    private func windowContent(geometry: GeometryProxy) -> some View {
        HStack(spacing: 0) {
            DesktopActivityBar(model: model, isTiled: isTiled) {
                isHistoryOpen = true
            }
            HSplitView {
                if showsHistorySidebar && isHistoryOpen {
                    DesktopHistorySidebar(model: model) { factID in
                        model.selectedFactID = factID
                        model.workspace = .chat
                        rightPaneTab = "fact"
                        isRightPaneOpen = true
                    }
                        .frame(minWidth: 180, idealWidth: historyWidth, maxWidth: 420)
                        .background(PaneInitialSizing(width: historyWidth, isHistoryPane: true))
                        .overlay(alignment: .trailing) {
                            PaneDragCollapse(isHistoryPane: true, onClose: { width in
                                historyWidth = width
                                withAnimation(.easeInOut(duration: 0.22)) { isHistoryOpen = false }
                            }, onReopen: { width in
                                historyWidth = width
                                withAnimation(.easeInOut(duration: 0.22)) { isHistoryOpen = true }
                            }, onResize: { historyWidth = $0 })
                                .frame(width: 8).offset(x: 4)
                                .help("ドラッグで幅を調整・最小幅まで左へ縮めると自動で閉じる")
                        }
                }
                VStack(spacing: 0) {
                    Group {
                        switch model.workspace {
                        case .chat:
                            DesktopChatWorkspace(
                                model: model,
                                onSelectConfig: handleSelectedConfig,
                                onShowTraceResults: { messageID in
                                    model.selectedExecutionMessageID = messageID
                                    model.workspace = .chat
                                    rightPaneTab = "execution"
                                    isRightPaneOpen = true
                                },
                                onSelectFact: { factID in
                                    model.selectedFactID = factID
                                    model.workspace = .chat
                                    rightPaneTab = "fact"
                                    isRightPaneOpen = true
                                }
                            )
                        case .connections: ConnectionsWorkspace(model: model)
                        case .agentHistory: agentHistoryWorkspace
                        case .monitoring: MonitoringWorkspace(model: model)
                        case .factGraph: FactIntentGraphWorkspace(model: model)
                        case .settings: SettingsWorkspace(model: model)
                        }
                    }
                    DesktopStatusBar(model: model, isTiled: isTiled)
                }
                .frame(minWidth: isTiled ? 0 : 440, maxWidth: .infinity)
                .frame(width: isTiled && !isHistoryOpen && !isRightPaneOpen
                       ? max(0, geometry.size.width - 50) : nil)
                .background(Color(nsColor: .windowBackgroundColor))
                if model.workspace == .chat && isRightPaneOpen {
                    DesktopRightSidePane(
                        model: model,
                        rightPaneTab: $rightPaneTab,
                        developerMode: developerMode,
                        selectedConnectionID: $selectedConnectionID,
                        isOperationRunning: $isOperationRunning,
                        operationAlert: $operationAlert,
                        operationRationale: $operationRationale
                    )
                    .frame(minWidth: 180, idealWidth: rightPaneWidth, maxWidth: 600)
                    .background(PaneInitialSizing(width: rightPaneWidth, isHistoryPane: false))
                    .overlay(alignment: .leading) {
                        PaneDragCollapse(isHistoryPane: false, onClose: { width in
                            rightPaneWidth = Double(width)
                            withAnimation(.easeInOut(duration: 0.22)) { isRightPaneOpen = false }
                        }, onReopen: { width in
                            rightPaneWidth = Double(width)
                            withAnimation(.easeInOut(duration: 0.22)) { isRightPaneOpen = true }
                        }, onResize: { rightPaneWidth = Double($0) })
                            .frame(width: 8).offset(x: -4)
                            .help("ドラッグで幅を調整・最小幅まで右へ縮めると自動で閉じる")
                    }
                }
            }
            .frame(width: max(0, geometry.size.width - 50))
        }
        .background(Color(nsColor: .underPageBackgroundColor))
        .background(WindowAccessor(window: $window))
        .background(KeyboardNavigationScope())
        .onAppear {
            currentContainerWidth = geometry.size.width
            evaluateTiling(containerWidth: geometry.size.width)
        }
        .onChange(of: geometry.size.width) { newWidth in
            currentContainerWidth = newWidth
            evaluateTiling(containerWidth: newWidth)
        }
    }

    private func evaluateTiling(containerWidth: CGFloat) {
        let targetWindow = window ?? NSApp.keyWindow ?? NSApp.mainWindow ?? NSApp.windows.first(where: { $0.isVisible && $0.canBecomeKey })
        let windowFrame = targetWindow?.frame
        let screenFrame = targetWindow?.screen?.visibleFrame
        let newIsTiled = PaneResizePolicy.shouldCollapsePanesForTiling(
            containerWidth: Double(containerWidth),
            windowFrame: windowFrame,
            screenVisibleFrame: screenFrame
        )
        guard newIsTiled != isTiled else { return }
        isTiled = newIsTiled
        if newIsTiled {
            wasHistoryOpenBeforeTiling = isHistoryOpen
            wasRightPaneOpenBeforeTiling = isRightPaneOpen
            withAnimation(.easeInOut(duration: 0.18)) {
                isHistoryOpen = false
                isRightPaneOpen = false
            }
        } else {
            withAnimation(.easeInOut(duration: 0.18)) {
                isHistoryOpen = wasHistoryOpenBeforeTiling
                isRightPaneOpen = wasRightPaneOpenBeforeTiling
            }
        }
    }

    private var showsHistorySidebar: Bool {
        keepsHistorySidebarVisible(for: model.workspace)
    }

    private func keepsHistorySidebarVisible(for workspace: Workspace) -> Bool {
        workspace == .chat || workspace == .agentHistory || workspace == .monitoring
    }

    private var agentHistoryWorkspace: some View {
        AgentTaskWorkspace(
            tasks: model.agentTasks,
            errorMessage: model.agentTaskError,
            statusMessage: model.agentTaskStatusMessage,
            selectedTaskID: $model.selectedAgentTaskID,
            selectedHistory: model.selectedTaskHistory,
            onRefresh: { model.refreshAgentTasks() },
            onRerunTask: { task in
                model.rerunAgentTask(task)
            },
            canRerunTask: !model.isLoadingModel,
            canRegisterTask: model.selectedAgentHistoryCanRegisterTask,
            onRegisterTask: { task, scheduleText in
                model.enqueueTaskRegistration(from: task, scheduleText: scheduleText)
            },
            registrationState: model.selectedAgentTaskID.flatMap { id in
                if let state = model.taskRegistrationStates[id] {
                    return state
                }
                guard let task = model.agentTasks.first(where: { $0.id == id }),
                      let watchID = task.registeredWatchId else {
                    return nil
                }
                return .registered(watchID: watchID, name: task.registeredWatchName ?? task.goal)
            },
            onOpenRegisteredTask: { watchID in
                model.openRegisteredWatch(watchID: watchID)
            },
            onResumeTask: { task in
                model.workspace = .chat
                model.resumeAgentTask(task)
            },
            onDeleteTask: { task in model.deleteAgentTask(task) },
            onDeleteAllTasks: { model.deleteAllAgentTasks() }
        )
        .padding(20)
        .onAppear { model.refreshAgentTasks() }
    }

    @ToolbarContentBuilder
    private var windowToolbar: some ToolbarContent {
        if #available(macOS 26.0, *) {
            ToolbarItem(id: "windowHeader", placement: .principal) { header }
                .sharedBackgroundVisibility(.hidden)
        } else {
            ToolbarItem(id: "windowHeader", placement: .principal) { header }
        }
    }

    private var header: some View {
        HStack(spacing: 10) {
            if showsHistorySidebar {
                paneToggleButton(symbol: "sidebar.left",
                                 title: isHistoryOpen ? "履歴一覧を非表示" : "履歴一覧を表示") {
                    withAnimation(.easeInOut(duration: 0.18)) { isHistoryOpen.toggle() }
                }
            }
            toolbarTitle.overlay(WindowTitleDragRegion())
            if model.workspace == .chat {
                paneToggleButton(symbol: "sidebar.right",
                                 title: isRightPaneOpen ? "作業タブを非表示" : "作業タブを表示") {
                    withAnimation(.easeInOut(duration: 0.18)) { isRightPaneOpen.toggle() }
                }
                if isRightPaneOpen {
                    RightPaneTabHeader(selectedTab: rightPaneTab, showsDebugTab: developerMode, onSelect: { rightPaneTab = $0 })
                        .frame(width: max(154, renderedRightPaneWidth))
                        .overlay(alignment: .leading) { Divider() }
                }
            }
        }
        // The native toolbar reserves the area occupied by the window controls.
        .frame(minWidth: 0, idealWidth: max(0, currentContainerWidth - 120),
               maxWidth: max(0, currentContainerWidth - 120))
        .frame(height: 36)
        .background(ToolbarHeaderSizing(rightPaneWidth: $renderedRightPaneWidth,
                                        showsRightPane: model.workspace == .chat && isRightPaneOpen))
    }

    private func paneToggleButton(symbol: String, title: String,
                                  action: @escaping () -> Void) -> some View {
        AccessibleButton(title, action: action) {
            Image(systemName: symbol)
                .frame(width: 28, height: 28)
                .contentShape(Rectangle())
        }
        .accessibleButtonStyle(.plain)
        .accessibleButtonHoverHighlight(cornerRadius: 6)
        .help(title)
        .accessibilityLabel(title)
    }

    private var toolbarTitle: some View {
        Text(headerTitle)
            .font(.system(size: 16, weight: .semibold))
            .lineLimit(1)
            .truncationMode(.tail)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var headerTitle: String {
        guard model.workspace == .chat else { return model.workspace.rawValue }
        return model.activeSession?.title ?? "mikomai"
    }

    private func handleSelectedConfig(_ config: String) {
        guard !isOperationRunning else { return }
        model.operationProposal = config
        model.operationPlan = nil
        model.operationBeforeConfig = ""
        model.operationAfterConfig = ""
        model.operationDiffLines = []
        model.operationLogs = []
        model.operationPhase = "変更案を確認中"
        operationRationale = "選択した変更案を適用する"
        isRightPaneOpen = true
        rightPaneTab = "diff"
    }
}
