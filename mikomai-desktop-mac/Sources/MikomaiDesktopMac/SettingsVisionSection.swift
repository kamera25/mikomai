import SwiftUI
import Foundation

// MARK: Category 2: Vision Settings

struct SettingsVisionSection: View {
    @ObservedObject var model: DesktopModel

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 8) {
                Text("Vision (画像・マルチモーダル) 設定").font(.system(size: 17, weight: .semibold))
            }
            Text("画像入力に対応したGemma 4 GGUFモデルと、そのモデルに対応するmmprojを設定してください。PNG/JPEG画像をチャットに添付して解析できます。").font(.system(size: 13)).foregroundStyle(.secondary)
            if model.isAppleModelSelected {
                Text("AFM 3 Core は現在、画像入力に対応していません。Vision を使う場合は Gemma を選択してください。")
                    .font(.system(size: 12)).foregroundStyle(.secondary)
            }

            AccessibleToggle("Visionを有効にする", isOn: Binding(
                get: { model.settings.visionEnabled },
                set: { model.settings.visionEnabled = $0; model.saveSettings() }
            )) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Vision 機能を有効化").font(.system(size: 15, weight: .medium))
                    Text("トポロジ図や機器外観の画像を読み取って分析するマルチモーダル機能を有効化します。").font(.system(size: 13)).foregroundStyle(.secondary)
                }
            }

            Divider()

            VStack(alignment: .leading, spacing: 6) {
                Text("マルチモーダルプロジェクター (mmproj)").font(.system(size: 14, weight: .medium))
                Text("GGUF マルチモーダルプロジェクターファイル (例: mmproj-F16.gguf) のパスを指定します。").font(.system(size: 13)).foregroundStyle(.secondary)
                HStack(spacing: 8) {
                    TextField("mmproj ファイルパス", text: Binding(
                        get: { model.settings.mmprojPath ?? "" },
                        set: { model.settings.mmprojPath = $0.isEmpty ? nil : $0; model.saveSettings() }
                    ))
                    .textFieldStyle(.roundedBorder)

                    AccessibleButton("Visionのmmprojファイルを選択") {
                        model.selectMmprojModel()
                    }
                }
            }
        }
        .disabled(model.isAppleModelSelected)
    }
}
