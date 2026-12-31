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
            } else if rightPaneTab == "fact" {
                factDetailPane
            } else {
                operationLogsPane
            }
        }
        .background(Color(nsColor: .controlBackgroundColor).opacity(0.72))
        .accessibleButtonHoverHighlight(cornerRadius: 6)
    }

    private var factDetailPane: some View {
        let inspection = model.selectedFactInspection()
        let isRag = inspection?.fact.factType == "rag_reference"
        return VStack(alignment: .leading, spacing: 10) {
            HStack {
                Label(isRag ? "RAG 参照" : "Fact 論拠", systemImage: isRag ? "book.closed" : "checkmark.shield")
                    .font(.system(size: 14, weight: .semibold))
                Spacer()
                AccessibleButton("Fact を再読み込み") {
                    model.factIntentGraphStore.refresh()
                } label: {
                    Image(systemName: "arrow.clockwise")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                        .frame(width: 24, height: 24)
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
                .help("Fact グラフを再読み込み")
            }

            if let inspection {
                let fact = inspection.fact
                let ragBody = isRag ? parseRagBody(fact.bodyJson) : nil
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(fact.title)
                                .font(.system(size: 13, weight: .semibold))
                                .textSelection(.enabled)
                                .fixedSize(horizontal: false, vertical: true)

                            HStack(spacing: 6) {
                                factBadge(fact.factId, color: .secondary)
                                factBadge(fact.subjectId, color: isRag ? .purple : .blue)
                                factBadge("L\(fact.tier)", color: .secondary)
                                if isRag {
                                    factBadge("知識ベース", color: .purple)
                                } else {
                                    factBadge(
                                        !fact.valid ? "無効" : (fact.stale ? "失効" : "有効"),
                                        color: (!fact.valid || fact.stale) ? .orange : .green
                                    )
                                }
                            }

                            if !isRag {
                                Text("種別: \(fact.factType) · 観測回数: \(fact.seenCount)")
                                    .font(.system(size: 11))
                                    .foregroundStyle(.secondary)
                            }
                            Text(isRag ? "参照日時: \(fact.lastSeenAt)" : "最終観測: \(fact.lastSeenAt)")
                                .font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)

                            if !fact.anomalyFlags.isEmpty {
                                HStack(spacing: 4) {
                                    ForEach(fact.anomalyFlags, id: \.self) { flag in
                                        factBadge("!\(flag)", color: .orange)
                                    }
                                }
                            }
                        }
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color(nsColor: .textBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 8))

                        if let ragBody {
                            if !ragBody.query.isEmpty {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text("検索クエリ")
                                        .font(.system(size: 12, weight: .semibold))
                                    Text(ragBody.query)
                                        .font(.system(size: 12))
                                        .textSelection(.enabled)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .padding(8)
                                        .background(Color(nsColor: .textBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
                                }
                            }
                            if !ragBody.citations.isEmpty {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text("出典 (\(ragBody.citations.count))")
                                        .font(.system(size: 12, weight: .semibold))
                                    ForEach(ragBody.citations, id: \.self) { path in
                                        Label(path, systemImage: "doc.text")
                                            .font(.system(size: 11, design: .monospaced))
                                            .textSelection(.enabled)
                                            .frame(maxWidth: .infinity, alignment: .leading)
                                            .padding(6)
                                            .background(Color(nsColor: .textBackgroundColor).opacity(0.5), in: RoundedRectangle(cornerRadius: 6))
                                    }
                                }
                            }
                            if !ragBody.excerpt.isEmpty {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text("抜粋")
                                        .font(.system(size: 12, weight: .semibold))
                                    Text(ragBody.excerpt)
                                        .font(.system(size: 11))
                                        .textSelection(.enabled)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .padding(8)
                                        .background(Color(nsColor: .textBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
                                }
                            }
                        } else {
                            VStack(alignment: .leading, spacing: 6) {
                                HStack {
                                    Text("詳細 (body)")
                                        .font(.system(size: 12, weight: .semibold))
                                    Spacer()
                                    AccessibleButton("Fact本文をコピー") {
                                        _ = ChatMessageClipboard.copy(text: prettyJSON(fact.bodyJson))
                                    } label: {
                                        Image(systemName: "doc.on.doc")
                                            .font(.system(size: 11))
                                            .foregroundStyle(.secondary)
                                            .frame(width: 22, height: 22)
                                            .contentShape(Rectangle())
                                    }
                                    .accessibleButtonStyle(.plain)
                                    .help("JSON をコピー")
                                }
                                Text(prettyJSON(fact.bodyJson))
                                    .font(.system(size: 11, design: .monospaced))
                                    .textSelection(.enabled)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(8)
                                    .background(Color(nsColor: .textBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
                            }
                        }

                        if !inspection.snapshots.isEmpty {
                            VStack(alignment: .leading, spacing: 6) {
                                Text("参照スナップショット (\(inspection.snapshots.count))")
                                    .font(.system(size: 12, weight: .semibold))
                                ForEach(inspection.snapshots, id: \.snapshotId) { snap in
                                    VStack(alignment: .leading, spacing: 4) {
                                        HStack(spacing: 6) {
                                            Text(snap.sourceKind)
                                                .font(.system(size: 11, weight: .semibold))
                                            factBadge(snap.status, color: snap.status == "error" ? .red : .secondary)
                                            Spacer()
                                            if !isRag {
                                                Text("TTL \(snap.ttlSec)s")
                                                    .font(.system(size: 10))
                                                    .foregroundStyle(.secondary)
                                            }
                                        }
                                        Text(snap.observedAt)
                                            .font(.system(size: 10, design: .monospaced))
                                            .foregroundStyle(.secondary)
                                        AccessibleDisclosureGroup("生データ (\(snap.snapshotId))") {
                                            Text(prettyJSON(snap.payloadJson))
                                                .font(.system(size: 11, design: .monospaced))
                                                .textSelection(.enabled)
                                                .frame(maxWidth: .infinity, alignment: .leading)
                                                .padding(.top, 4)
                                        }
                                    }
                                    .padding(8)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(Color(nsColor: .textBackgroundColor).opacity(0.5), in: RoundedRectangle(cornerRadius: 6))
                                }
                            }
                        }
                    }
                }
            } else {
                Text("回答下の Fact / RAG 引用ボタンをクリックすると、根拠となった情報とスナップショットがここに表示されます。")
                    .font(.system(size: 13))
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer()
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func parseRagBody(_ raw: String) -> (query: String, citations: [String], excerpt: String)? {
        guard let data = raw.data(using: .utf8),
              let dict = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return nil
        }
        let query = dict["query"] as? String ?? ""
        let citations = dict["citations"] as? [String] ?? []
        let excerpt = dict["excerpt"] as? String ?? ""
        return (query, citations, excerpt)
    }

    private func factBadge(_ text: String, color: Color) -> some View {
        Text(text)
            .font(.system(size: 10, weight: .medium))
            .foregroundStyle(color)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .background(color.opacity(0.14), in: RoundedRectangle(cornerRadius: 4))
    }

    private func prettyJSON(_ raw: String) -> String {
        guard let data = raw.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data),
              let formatted = try? JSONSerialization.data(withJSONObject: obj, options: [.prettyPrinted, .sortedKeys]),
              let text = String(data: formatted, encoding: .utf8) else {
            return raw
        }
        return text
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
