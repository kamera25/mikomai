import SwiftUI
import Foundation

// MARK: Category 0: Chat & Network Settings

struct SettingsChatNetworkSection: View {
    @ObservedObject var model: DesktopModel
    let availablePorts: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("チャット・通信設定").font(.system(size: 17, weight: .semibold))

            // History Limit
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("会話履歴の上限 (ターン数)")
                    Spacer()
                    Text("\(model.settings.historyLimit)").font(.system(size: 14, design: .monospaced)).bold()
                }
                AccessibleSlider("会話履歴の最大往復数", value: Binding(
                    get: { Double(model.settings.historyLimit) },
                    set: { model.settings.historyLimit = Int($0); model.saveSettings() }
                ), in: 0...20, step: 1)
                Text("モデルに送信する直近の会話履歴の最大往復数です (0〜20)。").font(.system(size: 13)).foregroundStyle(.secondary)
            }

            Divider()

            // Temperature
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("サンプリング温度 (Temperature)")
                    Spacer()
                    Text(String(format: "%.1f", model.settings.temperature)).font(.system(size: 14, design: .monospaced)).bold()
                }
                AccessibleSlider("サンプリング温度", value: Binding(
                    get: { model.settings.temperature },
                    set: { model.settings.temperature = $0; model.saveSettings() }
                ), in: 0.0...2.0, step: 0.1)
                Text("生成される回答のランダム性を調整します。ネットワーク設定には 0.0〜0.2 の決定的な値が推奨されます。").font(.system(size: 13)).foregroundStyle(.secondary)
            }

            Divider()

            // Repetition Penalty
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("繰り返しペナルティ (Repetition Penalty)")
                    Spacer()
                    Text(String(format: "%.2f", model.settings.repetitionPenalty)).font(.system(size: 14, design: .monospaced)).bold()
                }
                AccessibleSlider("繰り返しペナルティ", value: Binding(
                    get: { model.settings.repetitionPenalty },
                    set: { model.settings.repetitionPenalty = $0; model.saveSettings() }
                ), in: 1.0...2.0, step: 0.05)
                Text("同じ単語や句の重複を抑えるペナルティ係数です (1.0〜2.0、デフォルト: 1.10)。").font(.system(size: 13)).foregroundStyle(.secondary)
            }

            Divider()

            // MCP Timeout
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("ツール実行タイムアウト (秒)")
                    Spacer()
                    Text("\(model.settings.mcpTimeout ?? 30) 秒").font(.system(size: 14, design: .monospaced)).bold()
                }
                AccessibleSlider("ツール実行タイムアウト（秒）", value: Binding(
                    get: { Double(model.settings.mcpTimeout ?? 30) },
                    set: { model.settings.mcpTimeout = Int($0); model.saveSettings() }
                ), in: 5...120, step: 5)
                Text("ネットワークツールやコマンド実行の待機タイムアウト時間です。").font(.system(size: 13)).foregroundStyle(.secondary)
            }

            Divider()

            // Cache Expiry
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("事実グラフ・キャッシュ有効期限 (分)")
                    Spacer()
                    Text("\(model.settings.cacheExpiryMinutes ?? 10) 分").font(.system(size: 14, design: .monospaced)).bold()
                }
                AccessibleSlider("事実グラフのキャッシュ有効期限（分）", value: Binding(
                    get: { Double(model.settings.cacheExpiryMinutes ?? 10) },
                    set: { model.settings.cacheExpiryMinutes = Int($0); model.saveSettings() }
                ), in: 0...60, step: 1)
                Text("ネットワークトポロジ事実キャッシュの保持時間です (0 = キャッシュ無効)。").font(.system(size: 13)).foregroundStyle(.secondary)
            }

            Divider()

            // IP Version
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("優先 IP バージョン").font(.system(size: 15, weight: .medium))
                    Text("Ping や接続テスト時に優先する IP プロトコルを指定します。").font(.system(size: 13)).foregroundStyle(.secondary)
                }
                Spacer()
                AccessiblePicker("優先 IP バージョン", selection: Binding(
                    get: { model.settings.ipVersion ?? "auto" },
                    set: { model.settings.ipVersion = $0; model.saveSettings() }
                ), options: [("auto", "自動判定 (Auto)"), ("ipv4", "IPv4"), ("ipv6", "IPv6")], showsTitle: false)
                .frame(width: 140)
            }

            Divider()

            // Auto Dry-Run
            AccessibleToggle("自動 Dry-Run 検証", isOn: Binding(
                get: { model.settings.autoDryRun },
                set: { model.settings.autoDryRun = $0; model.saveSettings() }
            )) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("自動 Dry-Run 検証").font(.system(size: 15, weight: .medium))
                    Text("設定投入前に自動的にドライラン構文チェックを行います。").font(.system(size: 13)).foregroundStyle(.secondary)
                }
            }

            Divider()

            // Console Port & Baud Rate
            VStack(alignment: .leading, spacing: 10) {
                Text("シリアルコンソール設定").font(.system(size: 15, weight: .medium))
                HStack(spacing: 12) {
                    AccessiblePicker("ポート", selection: Binding(
                        get: { model.settings.consolePort ?? "" },
                        set: { model.settings.consolePort = $0.isEmpty ? nil : $0; model.saveSettings() }
                    ), options: [("", "未設定 (None)")] + availablePorts.map { ($0, $0) })
                    .frame(maxWidth: .infinity)

                    AccessiblePicker("ボーレート", selection: Binding(
                        get: { model.settings.consoleBaudRate ?? 9600 },
                        set: { model.settings.consoleBaudRate = $0; model.saveSettings() }
                    ), options: [9600, 19200, 38400, 57600, 115200].map { ($0, "\($0) bps") })
                    .frame(width: 140)
                }
            }
        }
    }
}
