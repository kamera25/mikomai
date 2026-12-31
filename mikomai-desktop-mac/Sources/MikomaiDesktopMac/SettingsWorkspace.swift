import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore

struct SettingsWorkspace: View {
    @ObservedObject var model: DesktopModel
    @State private var selectedCategory = 0
    @State private var availablePorts: [String] = []
    @State private var presetModelExists: [String: Bool] = [:]
    @State private var currentModelExists = false

    private let categories: [(title: String, icon: String)] = [
        ("チャット・通信", "bubble.left.and.bubble.right"),
        ("LLM モデル", "cpu"),
        ("Vision (画像)", "photo"),
        ("ナレッジ RAG", "books.vertical"),
        ("設定", "arrow.triangle.2.circlepath")
    ]

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                HStack {
                    Text("設定")
                        .font(.system(size: 14, weight: .semibold))
                    Spacer()
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .frame(minHeight: 52)
                Divider()
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 2) {
                        ForEach(categories.indices, id: \.self) { index in
                            let isSelected = selectedCategory == index
                            HistorySelectionRow(categories[index].title, isSelected: isSelected, action: { selectedCategory = index }) {
                                HStack(spacing: 8) {
                                    Image(systemName: categories[index].icon)
                                        .font(.system(size: 14, weight: .medium))
                                        .foregroundStyle(isSelected ? .primary : .secondary)
                                        .frame(width: 20, alignment: .center)
                                    Text(categories[index].title)
                                        .font(.system(size: 14, weight: isSelected ? .semibold : .medium))
                                        .foregroundStyle(.primary)
                                        .lineLimit(1)
                                    Spacer(minLength: 0)
                                }
                            }
                            .accessibilityLabel(categories[index].title)
                        }
                    }
                    .padding(8)
                }
                Spacer(minLength: 0)
            }
            .frame(width: 248)
            .frame(maxHeight: .infinity)
            .background(Color(nsColor: .controlBackgroundColor).opacity(0.7))
            .accessibleButtonHoverHighlight(cornerRadius: 6)

            Divider()

            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Text(categories[selectedCategory].title)
                        .font(.system(size: 24, weight: .bold))
                        .padding(.bottom, 4)
                    VStack(alignment: .leading, spacing: 20) {
                        switch selectedCategory {
                        case 0: SettingsChatNetworkSection(model: model, availablePorts: availablePorts)
                        case 1: SettingsModelSection(model: model, presetModelExists: presetModelExists, currentModelExists: currentModelExists)
                        case 2: SettingsVisionSection(model: model)
                        case 3: SettingsKnowledgeSection(model: model)
                        case 4: SettingsNativeSection(model: model)
                        default: EmptyView()
                        }
                    }
                    .padding(20)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 12))
                    .overlay {
                        RoundedRectangle(cornerRadius: 12)
                            .strokeBorder(Color(nsColor: .separatorColor).opacity(0.5), lineWidth: 1)
                    }
                }
                .padding(28)
                .frame(maxWidth: 880, alignment: .leading)
                .frame(maxWidth: .infinity, alignment: .topLeading)
            }
            .background(Color(nsColor: .underPageBackgroundColor))
        }
        .accessibleButtonHoverHighlight(cornerRadius: 6)
        .onAppear {
            refreshAvailablePorts()
            refreshModelExistence()
        }
        .onChange(of: model.repoPath) { _ in refreshCurrentModelExistence() }
        .onChange(of: model.modelFilename) { _ in refreshCurrentModelExistence() }
        .onChange(of: model.isDownloadingModel) { downloading in
            if !downloading { refreshModelExistence() }
        }
    }

    private func refreshAvailablePorts() {
        Task.detached(priority: .userInitiated) {
            let ports = SerialPortDetector.listPorts()
            await MainActor.run { availablePorts = ports }
        }
    }

    private func refreshModelExistence() {
        let presets = PRESET_MODELS.map { ($0.id, $0.repo, $0.filename) }
        let repo = model.repoPath
        let filename = model.modelFilename
        Task.detached(priority: .userInitiated) {
            var map: [String: Bool] = [:]
            for (id, presetRepo, presetFile) in presets {
                map[id] = HuggingFaceHub.modelExists(repo: presetRepo, filename: presetFile)
            }
            let current = HuggingFaceHub.modelExists(repo: repo, filename: filename)
            await MainActor.run {
                presetModelExists = map
                currentModelExists = current
            }
        }
    }

    private func refreshCurrentModelExistence() {
        let repo = model.repoPath
        let filename = model.modelFilename
        Task.detached(priority: .userInitiated) {
            let exists = HuggingFaceHub.modelExists(repo: repo, filename: filename)
            await MainActor.run {
                guard model.repoPath == repo, model.modelFilename == filename else { return }
                currentModelExists = exists
            }
        }
    }
}

struct FolderPickerRow: View {
    let title: String
    @Binding var path: String

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(title).font(.system(size: 14, weight: .medium))
            HStack(spacing: 8) {
                TextField("フォルダのパス", text: $path).textFieldStyle(.roundedBorder).accessibilityLabel(title)
                AccessibleButton("\(title)を選択", action: {
                    FilePanelPresenter.openDirectory { url in
                        path = url.path
                    }
                }) {
                    Text("選択…")
                }
            }
        }
    }
}
