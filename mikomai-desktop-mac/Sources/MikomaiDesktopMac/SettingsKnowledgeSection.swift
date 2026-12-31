import SwiftUI
import AppKit
import Foundation

// MARK: Category 3: Knowledge Base RAG

struct SettingsKnowledgeSection: View {
    @ObservedObject var model: DesktopModel

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("ナレッジベース (RAG) 設定").font(.system(size: 17, weight: .semibold))

            VStack(alignment: .leading, spacing: 6) {
                Text("埋め込みモデル").font(.system(size: 14, weight: .medium))
                HStack {
                    Text("EmbeddingGemma 2 (GGUF / llama.cpp 多言語対応ベクトル埋め込み)")
                        .font(.system(size: 14, design: .monospaced))
                    Spacer()
                    Text("固定").font(.system(size: 13)).foregroundStyle(.secondary)
                }
                .padding(10)
                .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
            }

            Divider()

            FolderPickerRow(
                title: "技術資料フォルダ (Markdown コーパス)",
                path: Binding(
                    get: { model.documentsDirectory },
                    set: { model.updateDocumentsDirectory($0) }
                )
            )
            Text("Cisco、Yamaha、Fitelnet などの Markdown ドキュメントが配置されたディレクトリです。").font(.system(size: 13)).foregroundStyle(.secondary)

            Divider()

            FolderPickerRow(
                title: "検索インデックス保存先",
                path: Binding(
                    get: { model.knowledgeDirectory },
                    set: { model.updateKnowledgeDirectory($0) }
                )
            )
            Text("ベクトルインデックスやメタデータキャッシュが保存されるローカルディレクトリです。").font(.system(size: 13)).foregroundStyle(.secondary)

            Divider()

            MibManagementSection()
        }
    }
}

private struct MibModuleSummary: Identifiable, Decodable {
    let name: String
    let vendor: String
    let source: String
    let license: String
    let objectCount: Int
    var id: String { name }
}

private struct MibManagementSection: View {
    @State private var modules: [MibModuleSummary] = []
    @State private var statusMessage: String = ""
    @State private var isDropTargeted = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("SNMP MIB-DB（SQLite）").font(.system(size: 15, weight: .semibold))
                Spacer()
                AccessibleButton("MIB 一覧を更新") {
                    refreshMibs()
                }
                .accessibleButtonStyle(.standard)
            }
            Text("標準 MIB（IETF/IANA）はライセンス準拠で Built-in されています。拡張 MIB（.mib / .my / .smi）をここにドロップすると SQLite の MIB-DB にインストールされます。")
                .font(.system(size: 13))
                .foregroundStyle(.secondary)

            RoundedRectangle(cornerRadius: 8)
                .strokeBorder(isDropTargeted ? Color.accentColor : Color(nsColor: .separatorColor), style: StrokeStyle(lineWidth: isDropTargeted ? 2 : 1, dash: [6, 4]))
                .background(
                    (isDropTargeted ? Color.accentColor.opacity(0.08) : Color(nsColor: .controlBackgroundColor).opacity(0.5)),
                    in: RoundedRectangle(cornerRadius: 8)
                )
                .frame(height: 68)
                .overlay {
                    HStack(spacing: 8) {
                        Image(systemName: "tray.and.arrow.down")
                            .foregroundStyle(isDropTargeted ? Color.accentColor : Color.secondary)
                        Text("拡張 MIB ファイル (.mib / .my / .smi) をドロップしてインストール")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(.secondary)
                    }
                }
                .dropDestination(for: URL.self) { urls, _ in
                    guard !urls.isEmpty else { return false }
                    installMibs(urls)
                    return true
                } isTargeted: { isDropTargeted = $0 }

            if !statusMessage.isEmpty {
                Text(statusMessage)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }

            if !modules.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(modules) { mod in
                        HStack {
                            Text(mod.name).font(.system(size: 12, design: .monospaced))
                            Text(mod.source == "built-in" ? "Built-in" : "拡張")
                                .font(.system(size: 11))
                                .padding(.horizontal, 6).padding(.vertical, 1)
                                .background(
                                    (mod.source == "built-in" ? Color.blue : Color.green).opacity(0.14),
                                    in: Capsule()
                                )
                            Text("\(mod.objectCount) OIDs")
                                .font(.system(size: 11))
                                .foregroundStyle(.secondary)
                            Spacer()
                            if mod.source != "built-in" {
                                AccessibleButton("削除", role: .destructive) {
                                    deleteMib(mod.name)
                                }
                                .accessibleButtonStyle(.plain)
                                .foregroundStyle(.red)
                            }
                        }
                        .padding(.vertical, 2)
                    }
                }
                .padding(8)
                .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
            }
        }
        .onAppear { refreshMibs() }
    }

    private nonisolated func runCli(_ args: [String]) -> (Int32, String) {
        let proc = Process()
        let out = Pipe()
        let err = Pipe()
        proc.standardOutput = out
        proc.standardError = err
        if let bundled = Bundle.main.url(forAuxiliaryExecutable: "mikomai-cli") {
            proc.executableURL = bundled
            proc.arguments = args
        } else {
            proc.executableURL = URL(fileURLWithPath: "/usr/bin/env")
            proc.arguments = ["mikomai-cli"] + args
        }
        do {
            try proc.run()
            proc.waitUntilExit()
            let data = out.fileHandleForReading.readDataToEndOfFile()
            let errData = err.fileHandleForReading.readDataToEndOfFile()
            let text = String(data: data.isEmpty ? errData : data, encoding: .utf8) ?? ""
            return (proc.terminationStatus, text.trimmingCharacters(in: .whitespacesAndNewlines))
        } catch {
            return (1, error.localizedDescription)
        }
    }

    private func refreshMibs() {
        Task.detached {
            let (code, output) = runCli(["mib-list", "--json"])
            struct Resp: Decodable { let modules: [MibModuleSummary] }
            await MainActor.run {
                if code == 0, let data = output.data(using: .utf8),
                   let resp = try? JSONDecoder().decode(Resp.self, from: data) {
                    modules = resp.modules
                } else {
                    statusMessage = output.isEmpty ? "MIB 一覧を取得できませんでした。" : output
                }
            }
        }
    }

    private func installMibs(_ urls: [URL]) {
        Task.detached {
            var msgs: [String] = []
            for url in urls {
                let (code, output) = runCli(["mib-install", url.path, "custom"])
                msgs.append(code == 0 ? output : "エラー (\(url.lastPathComponent)): \(output)")
            }
            await MainActor.run {
                statusMessage = msgs.joined(separator: "\n")
                refreshMibs()
            }
        }
    }

    private func deleteMib(_ name: String) {
        Task.detached {
            let (code, output) = runCli(["mib-delete", name])
            await MainActor.run {
                statusMessage = code == 0 ? "\(name) を削除しました。" : output
                refreshMibs()
            }
        }
    }
}

// MARK: Category 4: Native Settings

struct SettingsNativeSection: View {
    @ObservedObject var model: DesktopModel
    @AppStorage("mikomai.desktop.mac.developerMode") private var developerMode = false

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("Swift版設定").font(.system(size: 17, weight: .semibold))

            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 8) {
                    Circle().fill(model.isSettingsLoaded ? Color.green : Color.orange).frame(width: 10, height: 10)
                    Text(model.isSettingsLoaded ? "設定を読み込み済み" : "デフォルト設定を使用中")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(model.isSettingsLoaded ? Color.green : Color.orange)
                    Spacer()
                }

                Text(model.settingsStatusMessage)
                    .font(.system(size: 14, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 6))

                HStack(spacing: 10) {
                    AccessibleButton("設定を再読込") {
                        model.loadSettings()
                    }
                    .accessibleButtonStyle(.standard)

                    AccessibleButton("設定を保存") {
                        model.saveSettings()
                    }
                    .accessibleButtonStyle(.prominent)

                    AccessibleButton("設定フォルダを Finder で開く") {
                        model.openSettingsDirectory()
                    }
                    .accessibleButtonStyle(.standard)

                    Spacer(minLength: 8)

                    AccessibleButton("設定を初期値に戻す", role: .destructive, action: model.resetSettingsToDefault) {
                        Text("デフォルトにリセット")
                    }
                    .accessibleButtonStyle(.plain)
                    .foregroundStyle(.red)
                }
            }

            Divider()

            AccessibleToggle("開発者モードを有効にする", isOn: $developerMode) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("開発者モードを有効にする").font(.system(size: 15, weight: .medium))
                    Text("右ペインにデバッグタブを表示します。").font(.system(size: 13)).foregroundStyle(.secondary)
                }
            }

            Divider()

            let keyringDisabledByEnv: Bool = {
                guard let raw = ProcessInfo.processInfo.environment["MIKOMAI_DISABLE_KEYRING"] else { return false }
                return ["1", "true", "yes", "on"].contains(raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased())
            }()

            AccessibleToggle("キーリング（Keychain）を無効にする", isOn: Binding(
                get: { model.settings.disableKeyring || keyringDisabledByEnv },
                set: { model.settings.disableKeyring = $0; model.saveSettings() }
            )) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("キーリング（Keychain）を無効にする").font(.system(size: 15, weight: .medium))
                    Text(keyringDisabledByEnv
                         ? "環境変数 MIKOMAI_DISABLE_KEYRING により無効化されています。起動時や監視時の Keychain アクセスをスキップし、資格情報の保存は無効になります。"
                         : "開発・動作確認向けに Keychain の読み書きをスキップします（有効中は資格情報の保存が拒否されます）。")
                        .font(.system(size: 13))
                        .foregroundStyle(.secondary)
                }
            }
            .disabled(keyringDisabledByEnv)

            Divider()

            VStack(alignment: .leading, spacing: 8) {
                Text("同期される項目一覧").font(.system(size: 15, weight: .medium))
                Text("設定は Swift版のApplication Support配下へ保存され、起動時に読み込まれます。")
                    .font(.system(size: 13)).foregroundStyle(.secondary)

                VStack(alignment: .leading, spacing: 4) {
                    Text("• 会話履歴数 (`historyLimit`), サンプリング温度 (`temperature`), 繰り返しペナルティ (`repetitionPenalty`)")
                    Text("• モデルパス (`modelPath`), リポジトリ名, GGUFファイル名")
                    Text("• コンテキスト長 (`nCtx`), 最大生成数 (`maxGen`), プロンプト保持数 (`promptKeepTokens`)")
                    Text("• MCP タイムアウト (`mcpTimeout`), キャッシュ保持時間 (`cacheExpiryMinutes`), IP設定 (`ipVersion`)")
                    Text("• 自動 Dry-Run (`autoDryRun`), シリアルポート (`consolePort`), ボーレート (`consoleBaudRate`)")
                    Text("• KV キャッシュ再利用 (`kvCacheEnabled` / 環境変数 `MIKOMAI_DISABLE_KV_CACHE`)")
                    Text("• Vision 有効化 (`visionEnabled`) およびプロジェクターパス (`mmprojPath`)")
                    Text("• キーリング無効化 (`disableKeyring`) / 環境変数 `MIKOMAI_DISABLE_KEYRING`")
                }
                .font(.system(size: 13, design: .monospaced))
                .foregroundStyle(.secondary)
                .padding(12)
                .background(Color(nsColor: .controlBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
            }
        }
    }
}
