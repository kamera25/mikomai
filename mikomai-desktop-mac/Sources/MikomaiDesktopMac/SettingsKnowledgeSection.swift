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
                    Text("MultilingualE5Large (多言語対応ベクトル埋め込み)")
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

                    Spacer()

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
                    Text("• 6種のワーカー別 KV プリロード (`preloadKnowledge`, `preloadAnalysis` など)")
                    Text("• Vision 有効化 (`visionEnabled`) およびプロジェクターパス (`mmprojPath`)")
                }
                .font(.system(size: 13, design: .monospaced))
                .foregroundStyle(.secondary)
                .padding(12)
                .background(Color(nsColor: .controlBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
            }
        }
    }
}
