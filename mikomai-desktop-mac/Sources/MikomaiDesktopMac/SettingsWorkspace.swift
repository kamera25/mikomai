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

    private let categories: [(title: String, icon: String, color: Color)] = [
        ("チャット・通信", "bubble.left.and.bubble.right.fill", .blue),
        ("LLM モデル", "cpu", .purple),
        ("Vision (画像)", "photo.fill", .pink),
        ("ナレッジ RAG", "books.vertical.fill", .orange),
        ("設定", "arrow.triangle.2.circlepath", .green)
    ]

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 6) {
                Text("設定")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 12).padding(.bottom, 8)
                ForEach(categories.indices, id: \.self) { index in
                    HistorySelectionRow(categories[index].title, isSelected: selectedCategory == index, action: { selectedCategory = index }) {
                        HStack(spacing: 10) {
                            Image(systemName: categories[index].icon)
                                .font(.system(size: 15, weight: .medium))
                                .foregroundStyle(.white)
                                .frame(width: 26, height: 26)
                                .background(categories[index].color.gradient, in: RoundedRectangle(cornerRadius: 6))
                            Text(categories[index].title)
                                .font(.system(size: 15, weight: selectedCategory == index ? .semibold : .regular))
                            Spacer(minLength: 0)
                        }
                        .foregroundStyle(selectedCategory == index ? Color.white : Color.primary)
                        .padding(.horizontal, 10).padding(.vertical, 8)
                        .background(selectedCategory == index ? Color.accentColor : .clear, in: RoundedRectangle(cornerRadius: 8))
                        .contentShape(Rectangle())
                    }
                    .accessibilityLabel(categories[index].title)
                }
                Spacer()
            }
            .padding(12)
            .frame(width: 210)
            .frame(maxHeight: .infinity)
            .background(.regularMaterial)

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
