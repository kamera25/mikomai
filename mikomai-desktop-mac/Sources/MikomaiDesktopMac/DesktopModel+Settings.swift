import Foundation
import AppKit
import UniformTypeIdentifiers
import MikomaiDesktopCore
import MikomaiBindings

extension DesktopModel {
    // MARK: - Native Settings Management

    func loadSettings() {
        isRestoringPersistence = true
        defer {
            isRestoringPersistence = false
            let directories = LegacyDataNotice.existingDirectories
            if !directories.isEmpty {
                settingsStatusMessage += "\n旧版のデータは読み込みません。不要な場合はFinderで次のディレクトリを確認して削除してください: " + directories.joined(separator: ", ")
            }
        }
        let loaded: (settings: AppSettings, url: URL, source: String?)
        do { loaded = try SettingsManager.load() }
        catch {
            settingsPersistenceAvailable = false
            settingsStatusMessage = "設定を読み込めませんでした: \(error.localizedDescription)"
            return
        }
        let (loadedSettings, url, source) = loaded
        self.settings = loadedSettings
        if let path = loadedSettings.documentsDirectory { documentsDirectory = (path as NSString).expandingTildeInPath }
        if let path = loadedSettings.knowledgeDirectory { knowledgeDirectory = (path as NSString).expandingTildeInPath }
        self.settingsFileURL = url
        self.isSettingsLoaded = source != nil

        if loadedSettings.llmBackend == .apple && supportsAppleModelOS {
            settingsStatusMessage = "SurrealDB の設定を読み込みました: \(url.path)"
            selectedPresetId = AppleModelPolicy.presetID
            modelPath = loadedSettings.modelPath ?? ""
            loadModel()
            return
        }
        if loadedSettings.llmBackend == .apple {
            // The option is hidden on older OS versions; restore GGUF instead.
            settings.llmBackend = .llamacpp
        }

        if source != nil {
            self.settingsStatusMessage = "SurrealDB の設定を読み込みました: \(url.path)"
            if let path = loadedSettings.modelPath, !path.isEmpty {
                let expanded = (path as NSString).expandingTildeInPath
                self.modelPath = expanded
                // Check if matching preset
                let fname = FilePathPolicy.defaultFilename(expanded)
                if let match = ModelPresetCatalog.find(filename: fname) {
                    self.selectedPresetId = match.id
                    self.repoPath = match.repo
                    self.modelFilename = match.filename
                } else {
                    self.selectedPresetId = "custom"
                    self.modelFilename = fname
                }
                if FileManager.default.fileExists(atPath: expanded) {
                    loadModel()
                }
            }
        } else {
            self.modelPath = ""
            self.settingsStatusMessage = "保存済み設定がありません。デフォルト値を使用しています: \(url.path)"
            if !self.modelPath.isEmpty && FileManager.default.fileExists(atPath: self.modelPath) {
                loadModel()
            }
        }

        if !isLoadingModel {
            applyInferenceParams()
        }
    }

    func persistSettingsPaths() {
        guard !isRestoringPersistence && settingsPersistenceAvailable else { return }
        var snapshot = settings
        snapshot.documentsDirectory = documentsDirectory
        snapshot.knowledgeDirectory = knowledgeDirectory
        snapshot.modelPath = modelPath.isEmpty ? nil : modelPath
        do { try SettingsManager.save(snapshot) }
        catch { persistenceError = "設定の保存に失敗しました: \(error.localizedDescription)" }
    }

    func saveSettings() {
        guard settingsPersistenceAvailable else {
            settingsStatusMessage = "読込みエラーのため、設定の上書きを停止しています。"
            return
        }
        var toSave = settings
        toSave.documentsDirectory = documentsDirectory
        toSave.knowledgeDirectory = knowledgeDirectory
        toSave.modelPath = modelPath.isEmpty ? nil : modelPath
        do {
            try SettingsManager.save(toSave)
            self.isSettingsLoaded = true
            self.settingsStatusMessage = "SurrealDB の設定を保存しました: \(settingsFileURL.path)"
            applyInferenceParams()
        } catch {
            self.settingsStatusMessage = "設定の保存に失敗しました: \(error.localizedDescription)"
        }
    }

    func resetSettingsToDefault() {
        self.settings = AppSettings()
        selectedPresetId = "custom"
        refreshModelStatus()
        saveSettings()
        applyInferenceParams()
        self.settingsStatusMessage = "設定をデフォルト値にリセットしました。"
    }

    func applyInferenceParams() {
        guard !isAppleModelSelected else { return }
        let taskID: String
        do { taskID = try NativeModel.submit(NativeModel.configuration(settings: settings)) }
        catch { settingsStatusMessage = "モデル設定エラー: \(NativeModel.errorMessage(error))"; return }
        Task.detached(priority: .userInitiated) {
            do {
                let status = try await NativeModel.wait(taskId: taskID)
                await MainActor.run {
                    guard !self.isLoadingModel else { return }
                    self.modelStatus = NativeModel.displayStatus(status)
                }
            } catch {
                let message = NativeModel.errorMessage(error)
                await MainActor.run { self.settingsStatusMessage = "モデル設定エラー: \(message)" }
            }
        }
    }

    func selectPreset(_ presetId: String) {
        guard !isWorking && !isLoadingModel && !isDownloadingModel else { return }
        downloadProgressText = ""
        if presetId == AppleModelPolicy.presetID {
            guard supportsAppleModelOS else { return }
            selectedPresetId = presetId
            settings.llmBackend = .apple
            saveSettings()
            loadModel()
            return
        }
        if isAppleModelSelected {
            settings.llmBackend = .llamacpp
            modelStatus = "モデル未ロード"
            refreshModelStatus()
            saveSettings()
        }
        selectedPresetId = presetId
        if presetId != "custom", let preset = PRESET_MODELS.first(where: { $0.id == presetId }) {
            repoPath = preset.repo
            modelFilename = preset.filename
            let cachedURL = HuggingFaceHub.modelURL(repo: preset.repo, filename: preset.filename)
            if FileManager.default.fileExists(atPath: cachedURL.path) {
                modelPath = cachedURL.path
            }
        }
    }

    // MARK: - Model Management

    func selectModel() {
        guard !isWorking && !isLoadingModel else { return }
        let panel = NSOpenPanel()
        if let gguf = UTType(filenameExtension: "gguf") { panel.allowedContentTypes = [gguf] }
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        FilePanelPresenter.present(panel) { [self] response in
            guard response == .OK, let url = panel.url else { return }
            selectPreset("custom")
            modelPath = url.path
            settings.modelPath = url.path
            saveSettings()
        }
    }

    func loadModel() {
        guard !isLoadingModel, !isWorking else { return }
        if isAppleModelSelected && !supportsAppleModelOS {
            modelStatus = AppleModelPolicy.unsupportedOSMessage
            return
        }
        let path = isAppleModelSelected ? nil : (modelPath.isEmpty ? nil : modelPath)
        guard isAppleModelSelected || path != nil else { return }
        let configuration: ModelConfiguration
        do { configuration = try NativeModel.configuration(settings: settings, loadPath: path) }
        catch { modelStatus = NativeModel.errorMessage(error); return }
        let taskID: String
        do { taskID = try NativeModel.submit(configuration) }
        catch { modelStatus = NativeModel.errorMessage(error); return }
        isLoadingModel = true
        modelStatus = isAppleModelSelected ? "AFM 3 Core の利用可否を確認中…" : "読み込み中"
        Task.detached(priority: .userInitiated) {
            let display: String
            do { display = NativeModel.displayStatus(try await NativeModel.wait(taskId: taskID)) }
            catch { display = "モデル読み込みエラー: \(NativeModel.errorMessage(error))" }
            await MainActor.run {
                self.modelStatus = display
                self.isLoadingModel = false
            }
        }
    }

    func refreshModelStatus() {
        guard !isLoadingModel else { return }
        do { modelStatus = NativeModel.displayStatus(try NativeModel.status()) }
        catch { modelStatus = "モデル状態エラー: \(NativeModel.errorMessage(error))" }
    }

    func downloadModel() {
        guard !isDownloadingModel, !isLoadingModel, !isWorking else { return }
        guard let repo = HuggingFaceDownloadPolicy.normalizedRepo(repoPath),
              let filename = HuggingFaceDownloadPolicy.normalizedFilename(modelFilename),
              let url = HuggingFaceDownloadPolicy.downloadURL(repo: repo, filename: filename) else {
            downloadProgressText = "エラー: Hugging Face リポジトリまたはファイル名が不正です。"
            return
        }
        let destination = HuggingFaceHub.modelURL(repo: repo, filename: filename)
        isDownloadingModel = true
        downloadProgressText = "ダウンロードを開始しています: \(filename)"
        let onProgress: @Sendable (String) -> Void = { [weak self] text in
            guard let model = self else { return }
            Task { @MainActor in
                guard model.isDownloadingModel else { return }
                model.downloadProgressText = text
            }
        }
        Task { [weak self] in
            do {
                try await HuggingFaceModelDownloader.download(from: url, to: destination, onProgress: onProgress)
                guard let self else { return }
                self.isDownloadingModel = false
                self.downloadProgressText = "ダウンロード完了: \(filename)"
            } catch {
                guard let self else { return }
                self.isDownloadingModel = false
                self.downloadProgressText = "エラー: ダウンロードに失敗しました (\(error.localizedDescription))"
            }
        }
    }

    func openModelDirectory() {
        let dir = HuggingFaceHub.cacheDirectory
        NSWorkspace.shared.open(dir)
    }

    func openSettingsDirectory() {
        let dir = settingsFileURL.deletingLastPathComponent()
        NSWorkspace.shared.open(dir)
    }
}

private enum HuggingFaceModelDownloader {
    static func download(
        from url: URL,
        to destination: URL,
        onProgress: @escaping @Sendable (String) -> Void
    ) async throws {
        try await withCheckedThrowingContinuation { continuation in
            let delegate = DownloadDelegate(
                destination: destination,
                continuation: continuation,
                onProgress: onProgress
            )
            let queue = OperationQueue()
            queue.maxConcurrentOperationCount = 1
            let session = URLSession(configuration: .default, delegate: delegate, delegateQueue: queue)
            let task = session.downloadTask(with: url)
            task.resume()
            session.finishTasksAndInvalidate()
        }
    }

    private final class DownloadDelegate: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
        private let destination: URL
        private var continuation: CheckedContinuation<Void, Error>?
        private let onProgress: @Sendable (String) -> Void
        private var completionError: Error?
        private var lastReportedPercent = -1
        private var lastReportTime: TimeInterval = 0

        init(
            destination: URL,
            continuation: CheckedContinuation<Void, Error>,
            onProgress: @escaping @Sendable (String) -> Void
        ) {
            self.destination = destination
            self.continuation = continuation
            self.onProgress = onProgress
        }

        func urlSession(
            _ session: URLSession,
            downloadTask: URLSessionDownloadTask,
            didWriteData bytesWritten: Int64,
            totalBytesWritten: Int64,
            totalBytesExpectedToWrite: Int64
        ) {
            let now = ProcessInfo.processInfo.systemUptime
            let percent = totalBytesExpectedToWrite > 0
                ? Int((Double(min(max(0, totalBytesWritten), totalBytesExpectedToWrite)) / Double(totalBytesExpectedToWrite) * 100.0).rounded(.down))
                : -1
            let percentChanged = percent >= 0 && percent != lastReportedPercent
            let timeElapsed = now - lastReportTime >= 0.25
            guard percentChanged || timeElapsed else { return }
            lastReportedPercent = percent
            lastReportTime = now
            onProgress(HuggingFaceDownloadPolicy.progressText(
                bytesWritten: totalBytesWritten,
                totalBytes: totalBytesExpectedToWrite
            ))
        }

        func urlSession(
            _ session: URLSession,
            downloadTask: URLSessionDownloadTask,
            didFinishDownloadingTo location: URL
        ) {
            if let http = downloadTask.response as? HTTPURLResponse,
               !(200...299).contains(http.statusCode) {
                completionError = NSError(
                    domain: "HuggingFaceModelDownloader",
                    code: http.statusCode,
                    userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode)"]
                )
                return
            }

            let fm = FileManager.default
            let parent = destination.deletingLastPathComponent()
            let stagedURL = parent.appendingPathComponent(".downloading-\(UUID().uuidString)")
            do {
                try fm.createDirectory(at: parent, withIntermediateDirectories: true)
                try fm.moveItem(at: location, to: stagedURL)
                if fm.fileExists(atPath: destination.path) {
                    _ = try fm.replaceItemAt(destination, withItemAt: stagedURL)
                } else {
                    try fm.moveItem(at: stagedURL, to: destination)
                }
            } catch {
                try? fm.removeItem(at: stagedURL)
                completionError = error
            }
        }

        func urlSession(
            _ session: URLSession,
            task: URLSessionTask,
            didCompleteWithError error: Error?
        ) {
            guard let continuation else { return }
            self.continuation = nil
            if let finalError = completionError ?? error {
                continuation.resume(throwing: finalError)
            } else {
                continuation.resume()
            }
        }
    }
}
