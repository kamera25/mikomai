import SwiftUI
import AppKit
import Foundation
import MikomaiBindings
import MikomaiDesktopCore

// MARK: - Right Side Pane (Diff / Execution / Logs / Debug)

struct DesktopRightSidePane: View {
    @ObservedObject var model: DesktopModel
    @Binding var rightPaneTab: String
    let developerMode: Bool
    @Binding var selectedConnectionID: UUID?
    @Binding var isOperationRunning: Bool
    @Binding var operationAlert: String
    @Binding var operationRationale: String

    var body: some View {
        VStack(spacing: 0) {
            if rightPaneTab == "diff" || (rightPaneTab == "debug" && !developerMode) {
                operationDiffPane
            } else if rightPaneTab == "debug" {
                CoreDebugView(model: model)
            } else if rightPaneTab == "execution" {
                ExecutionTerminalView(results: model.displayedExecutionResults)
            } else {
                operationLogsPane
            }
        }
        .background(Color(nsColor: .controlBackgroundColor).opacity(0.72))
        .accessibleButtonHoverHighlight(cornerRadius: 6)
    }

    private var operationLogsPane: some View {
        VStack(alignment: .leading, spacing: 10) {
            Label("投入ログ", systemImage: "text.alignleft").font(.system(size: 14, weight: .semibold))
            if model.operationLogs.isEmpty {
                Text("変更案の確認と投入を行うと、各手順の結果がここに表示されます。")
                    .font(.system(size: 13)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 5) {
                        ForEach(Array(model.operationLogs.enumerated()), id: \.offset) { _, line in
                            Text(line).font(.system(size: 12, design: .monospaced)).textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
            }
            Spacer()
        }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
    }

    private var operationDiffPane: some View {
        VStack(alignment: .leading, spacing: 10) {
            Label("変更計画", systemImage: "doc.text.magnifyingglass")
                .font(.system(size: 14, weight: .semibold))
            if model.operationProposal.isEmpty {
                Text("回答の設定コマンドを右クリックし、「変更計画として確認」を選ぶと、ここで現状との差分を確認できます。")
                    .font(.system(size: 13)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                Spacer()
            } else {
                AccessiblePicker("対象機器", selection: $selectedConnectionID, options: [(Optional<UUID>.none, "機器を選択")] + model.connections.filter { ["ssh", "telnet"].contains(($0.connectionType ?? "SSH").lowercased()) }.map { (Optional($0.id), "\($0.name) (\($0.host))") })
                .disabled(model.operationPlan != nil || isOperationRunning)
                ChatComposer(text: $model.operationProposal, isFocused: .constant(false),
                             isEnabled: model.operationPlan == nil && !isOperationRunning, onSubmit: {}, onEscape: {},
                             submitsOnReturn: false, accessibilityLabel: "変更案の設定コマンド",
                             editorFont: .monospacedSystemFont(ofSize: 12, weight: .regular),
                             placeholder: "設定コマンドを入力…")
                    .frame(minHeight: 95, maxHeight: 170)
                    .disabled(model.operationPlan != nil || isOperationRunning)
                AccessibleDisclosureGroup("取得した現状のConfig") {
                    ScrollView {
                        Text(model.operationBeforeConfig.isEmpty ? "まだ取得していません。" : model.operationBeforeConfig)
                            .font(.system(size: 11, design: .monospaced)).textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }.frame(maxHeight: 110)
                }
                TextField("変更の理由", text: $operationRationale)
                    .textFieldStyle(.roundedBorder).font(.system(size: 13))
                    .disabled(model.operationPlan != nil || isOperationRunning)
                if !model.operationBeforeConfig.isEmpty {
                    Text(model.operationAfterConfig.isEmpty ? "提案コマンド" : "投入後の実機差分").font(.system(size: 13, weight: .semibold))
                    ScrollView {
                        VStack(alignment: .leading, spacing: 2) {
                            ForEach(Array(operationPreviewLines.enumerated()), id: \.offset) { _, item in
                                Text(item).font(.system(size: 12, design: .monospaced))
                                    .foregroundStyle(item.hasPrefix("+") ? Color.green : Color.secondary)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }.frame(maxHeight: 180)
                }
                if let plan = model.operationPlan {
                    Text("状態: \(operationStatusLabel(plan.status))")
                        .font(.system(size: 13, weight: .medium)).foregroundStyle(.secondary)
                    AccessibleDisclosureGroup("計画の照合情報") {
                        Text("ID: \(plan.id)\nSHA-256: \(plan.planHash)")
                            .font(.system(size: 11, design: .monospaced)).textSelection(.enabled)
                            .foregroundStyle(.secondary).lineLimit(4)
                    }
                }
                if !operationAlert.isEmpty {
                    Text(operationAlert).font(.system(size: 12)).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                if isOperationRunning {
                    HStack(spacing: 7) { ProgressView().controlSize(.small); Text(model.operationPhase).font(.system(size: 13)) }
                    if model.operationWaitingDecision, model.operationTaskID != nil {
                        HStack {
                            AccessibleButton("待機を続ける") { model.resumeOperationTask() }
                            AccessibleButton("中止") { model.cancelOperationTask() }
                        }
                    }
                } else if model.operationPlan == nil {
                    HStack(spacing: 8) {
                        AccessibleButton("現状を取得して差分を確認") { Task { await prepareOperationPlan() } }
                            .accessibleButtonStyle(.prominent).disabled(selectedConnectionID == nil || model.connections.isEmpty)
                        AccessibleButton("閉じる") {
                            operationAlert = ""
                            model.operationCoordinator.clearPlan()
                        }
                    }
                } else if model.operationPlan?.status == .pending {
                    HStack(spacing: 8) {
                        AccessibleButton("確認して承認・投入") { Task { await approveAndExecutePlan() } }
                            .accessibleButtonStyle(.prominent)
                        AccessibleButton("却下") { Task { await rejectOperationPlan() } }
                    }
                } else {
                    AccessibleButton("変更計画を閉じる") {
                        operationAlert = ""
                        model.operationCoordinator.clearPlan()
                    }
                }
            }
        }
        .padding(14).frame(maxWidth: .infinity, alignment: .leading)
    }

    private var operationPreviewLines: [String] {
        if !model.operationAfterConfig.isEmpty {
            return model.operationDiffLines
        }
        return model.operationProposal.split(whereSeparator: \.isNewline).map { "+ \($0)" }
    }

    private func prepareOperationPlan() async {
        guard !isOperationRunning, let id = selectedConnectionID else { return }
        isOperationRunning = true
        operationAlert = ""
        if let error = await model.operationCoordinator.preparePlan(connectionID: id, rationale: operationRationale) {
            operationAlert = error
        }
        isOperationRunning = false
    }

    private func rejectOperationPlan() async {
        guard !isOperationRunning else { return }
        isOperationRunning = true
        operationAlert = ""
        if let error = await model.operationCoordinator.rejectPlan() {
            operationAlert = error
        }
        isOperationRunning = false
    }

    private func approveAndExecutePlan() async {
        guard !isOperationRunning else { return }
        isOperationRunning = true
        operationAlert = ""
        rightPaneTab = "logs"
        if let error = await model.operationCoordinator.approveAndExecutePlan() {
            operationAlert = error
        } else if model.operationPlan?.status == .executed || model.operationPhase.contains("差分を確認") {
            rightPaneTab = "diff"
        }
        isOperationRunning = false
    }

    private func operationStatusLabel(_ status: OperationStatus) -> String {
        switch status {
        case .pending: "承認待ち"
        case .approved: "承認済み"
        case .executing: "実行中"
        case .executed: "完了"
        case .failed: "失敗"
        case .rejected: "却下"
        case .unknown: "結果不明"
        }
    }
}
