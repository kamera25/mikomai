import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore

// MARK: Category 1: LLM Model Settings

struct SettingsModelSection: View {
    @ObservedObject var model: DesktopModel
    let presetModelExists: [String: Bool]
    let currentModelExists: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("ローカル LLM モデル設定").font(.system(size: 17, weight: .semibold))

            // Presets
            VStack(alignment: .leading, spacing: 6) {
                Text("モデルプリセット").font(.system(size: 14, weight: .medium))
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(PRESET_MODELS) { preset in
                        let exists = presetModelExists[preset.id] ?? false
                        modelSelectionRow(preset.id, title: "\(preset.name) \(exists ? "(✓ DL済)" : "(未DL)")")
                    }
                    if model.supportsAppleModelOS {
                        modelSelectionRow(AppleModelPolicy.presetID, title: "AFM 3 Core (macOS 27 以降 / Experimental)")
                    }
                    modelSelectionRow("custom", title: "カスタムモデル (任意の GGUF)")
                }
                .disabled(model.isWorking || model.isLoadingModel || model.isDownloadingModel)
                if !model.supportsAppleModelOS {
                    Text(AppleModelPolicy.unsupportedOSMessage)
                        .font(.system(size: 11))
                        .foregroundStyle(.secondary)
                }
            }

            if model.isAppleModelSelected {
                VStack(alignment: .leading, spacing: 10) {
                    Text(model.modelStatus)
                        .font(.system(size: 13))
                        .foregroundStyle(model.modelStatus.hasPrefix("エラー") ? .red : .secondary)
                    Text("Apple Intelligence のオンデバイスモデルを使用します。GGUF のダウンロードは不要です。")
                        .font(.system(size: 13)).foregroundStyle(.secondary)
                    Text("長い会話履歴や参考資料は入力上限に合わせて短縮します。大きな添付資料や画像入力には、Gemma のモデルを選択してください。")
                        .font(.system(size: 12)).foregroundStyle(.secondary)
                    AccessibleButton(model.isLoadingModel ? "確認中…" : "利用可否を再確認") { model.loadModel() }
                        .disabled(model.isWorking || model.isLoadingModel || model.isDownloadingModel)
                }
            } else {
                // Hugging Face Repo & Filename
                VStack(alignment: .leading, spacing: 10) {
                    HStack(spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Hugging Face リポジトリ").font(.system(size: 13, weight: .medium))
                            TextField("unsloth/gemma-4-E4B-it-qat-GGUF", text: $model.repoPath)
                                .accessibilityLabel("Hugging Faceリポジトリ")
                                .textFieldStyle(.roundedBorder)
                                .disabled(model.selectedPresetId != "custom" || model.isDownloadingModel)
                        }

                        VStack(alignment: .leading, spacing: 2) {
                            Text("GGUF ファイル名").font(.system(size: 13, weight: .medium))
                            TextField("gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf", text: $model.modelFilename)
                                .accessibilityLabel("GGUFファイル名")
                                .textFieldStyle(.roundedBorder)
                                .disabled(model.selectedPresetId != "custom" || model.isDownloadingModel)
                        }
                    }

                    // Presence check
                    let exists = currentModelExists
                    let canDownload = HuggingFaceDownloadPolicy.downloadURL(repo: model.repoPath, filename: model.modelFilename) != nil
                    HStack(spacing: 6) {
                        Circle().fill(exists ? Color.green : Color.secondary).frame(width: 8, height: 8)
                        Text(exists ? "HuggingFace キャッシュに配置済みです" : "HuggingFace キャッシュに未ダウンロードです")
                            .font(.system(size: 13))
                            .foregroundStyle(exists ? Color.green : Color.secondary)
                        Spacer()
                        if exists {
                            AccessibleButton("このモデルを適用") {
                                model.applyCachedModel()
                            }
                            .accessibleButtonStyle(.prominent)
                            .controlSize(.small)
                        } else {
                            AccessibleButton(model.isDownloadingModel ? "ダウンロード中…" : "ダウンロード") {
                                model.downloadModel()
                            }
                            .accessibleButtonStyle(.prominent)
                            .controlSize(.small)
                            .disabled(!canDownload || model.isDownloadingModel || model.isLoadingModel || model.isWorking)
                        }
                        AccessibleButton("キャッシュフォルダを開く") {
                            model.openModelDirectory()
                        }
                        .accessibleButtonStyle(.standard)
                        .controlSize(.small)
                    }

                    if !model.downloadProgressText.isEmpty {
                        Text(model.downloadProgressText)
                            .font(.system(size: 12))
                            .foregroundStyle(model.downloadProgressText.hasPrefix("エラー") ? .red : .secondary)
                    }
                }

                Divider()

                // Direct local GGUF file path
                VStack(alignment: .leading, spacing: 6) {
                    Text("現在ロード対象の GGUF ファイルパス").font(.system(size: 14, weight: .medium))
                    HStack(spacing: 8) {
                        TextField("ローカル GGUF パス", text: Binding(
                            get: { model.modelPath },
                            set: { model.updateModelPath($0) }
                        ))
                        .textFieldStyle(.roundedBorder)
                        AccessibleButton("GGUFモデルファイルを選択") { model.selectModel() }
                        AccessibleButton(model.isLoadingModel ? "読み込み中…" : "読み込む") { model.loadModel() }
                            .disabled(model.modelPath.isEmpty || model.isLoadingModel)
                    }
                    Text(model.modelStatus)
                        .font(.system(size: 13))
                        .foregroundStyle(model.modelStatus.hasPrefix("エラー") ? .red : .secondary)
                }

                Divider()

                // Multi-Token Prediction (MTP) speculative decoding
                VStack(alignment: .leading, spacing: 8) {
                    AccessibleToggle("MTPを有効にする", isOn: Binding(
                        get: { model.settings.mtpEnabled },
                        set: { model.settings.mtpEnabled = $0; model.saveSettings() }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("MTP (Multi-Token Prediction) を有効化").font(.system(size: 14, weight: .medium))
                            Text("通常テキスト応答で複数トークンを先読みして高速化します。未指定時はモデルと同じディレクトリ（または MTP/）の mtp-*.gguf を自動検出します。").font(.system(size: 12)).foregroundStyle(.secondary)
                        }
                    }
                    if model.settings.mtpEnabled {
                        HStack(spacing: 8) {
                            TextField("自動検出（任意で mtp-*.gguf を指定）", text: Binding(
                                get: { model.settings.mtpModelPath ?? "" },
                                set: { model.settings.mtpModelPath = $0.isEmpty ? nil : $0; model.saveSettings() }
                            ))
                            .textFieldStyle(.roundedBorder)
                            AccessibleButton("MTPドラフターを選択") {
                                model.selectMtpModel()
                            }
                        }
                    }
                }

                Divider()

                // Advanced context & generation parameters
                VStack(alignment: .leading, spacing: 12) {
                    Text("詳細コンテキスト & 生成パラメータ").font(.system(size: 15, weight: .medium))

                    HStack(spacing: 14) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("コンテキスト長 (n_ctx)").font(.system(size: 13))
                            TextField("8192", value: Binding(
                                get: { model.settings.nCtx },
                                set: { model.settings.nCtx = $0; model.saveSettings() }
                            ), formatter: NumberFormatter())
                            .accessibilityLabel("コンテキスト長")
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 100)
                        }

                        VStack(alignment: .leading, spacing: 4) {
                            Text("最大生成トークン (max_gen)").font(.system(size: 13))
                            TextField("2048", value: Binding(
                                get: { model.settings.maxGen },
                                set: { model.settings.maxGen = $0; model.saveSettings() }
                            ), formatter: NumberFormatter())
                            .accessibilityLabel("最大生成トークン数")
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 100)
                        }

                        VStack(alignment: .leading, spacing: 4) {
                            Text("保持トークン数 (prompt_keep)").font(.system(size: 13))
                            TextField("500", value: Binding(
                                get: { model.settings.promptKeepTokens },
                                set: { model.settings.promptKeepTokens = $0; model.saveSettings() }
                            ), formatter: NumberFormatter())
                            .accessibilityLabel("保持トークン数")
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 100)
                        }
                    }
                }

                Divider()

                // KV Cache Preload options
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        Text("ワーカー別 KV キャッシュ・プリロード").font(.system(size: 15, weight: .medium))
                        Text("準備中")
                            .font(.system(size: 11, weight: .medium))
                            .padding(.horizontal, 6).padding(.vertical, 2)
                            .background(Color.secondary.opacity(0.2), in: Capsule())
                            .foregroundStyle(.secondary)
                    }
                    Text("モデルロード時に各専門ワーカーのシステムプロンプトを KV キャッシュに事前展開する機能です（今後の推論エンジン更新で有効化予定）。").font(.system(size: 13)).foregroundStyle(.secondary)

                    VStack(alignment: .leading, spacing: 12) {
                        AccessibleToggle("ナレッジワーカー", isOn: Binding(
                            get: { model.settings.preloadKnowledge },
                            set: { model.settings.preloadKnowledge = $0; model.saveSettings() }
                        ))
                        Divider()
                        AccessibleToggle("アナリストワーカー", isOn: Binding(
                            get: { model.settings.preloadAnalysis },
                            set: { model.settings.preloadAnalysis = $0; model.saveSettings() }
                        ))
                        Divider()
                        AccessibleToggle("RAG ワーカー", isOn: Binding(
                            get: { model.settings.preloadRag },
                            set: { model.settings.preloadRag = $0; model.saveSettings() }
                        ))
                        Divider()
                        AccessibleToggle("ビルダーワーカー", isOn: Binding(
                            get: { model.settings.preloadBuilder },
                            set: { model.settings.preloadBuilder = $0; model.saveSettings() }
                        ))
                        Divider()
                        AccessibleToggle("プロッターワーカー", isOn: Binding(
                            get: { model.settings.preloadPlotter },
                            set: { model.settings.preloadPlotter = $0; model.saveSettings() }
                        ))
                        Divider()
                        AccessibleToggle("要約ワーカー", isOn: Binding(
                            get: { model.settings.preloadSummarization },
                            set: { model.settings.preloadSummarization = $0; model.saveSettings() }
                        ))
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(16)
                    .background(Color(nsColor: .windowBackgroundColor).opacity(0.55), in: RoundedRectangle(cornerRadius: 10))
                    .overlay {
                        RoundedRectangle(cornerRadius: 10)
                            .strokeBorder(Color(nsColor: .separatorColor).opacity(0.45), lineWidth: 1)
                    }
                }
            }
        }
    }

    private func modelSelectionRow(_ id: String, title: String) -> some View {
        HistorySelectionRow(title, isSelected: model.selectedPresetId == id, action: { model.selectPreset(id) }) {
            HStack(spacing: 8) {
                Image(systemName: model.selectedPresetId == id ? "largecircle.fill.circle" : "circle")
                    .foregroundStyle(model.selectedPresetId == id ? Color.accentColor : Color.secondary)
                Text(title).font(.system(size: 13))
            }
        }
        .accessibilityLabel(title)
        .accessibilityValue(model.selectedPresetId == id ? "選択中" : "未選択")
    }
}
