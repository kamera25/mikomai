import Foundation
import AppKit
import MikomaiBindings
import MikomaiDesktopCore

extension DesktopModel {
    // MARK: - Monitoring & Watch Lifecycle

    private func subscribeToWatches() {
        guard watchListener == nil else { return }
        let listener = WatchEventListener { [weak self] result in
            Task { @MainActor [weak self] in
                guard let self else { return }
                if let record = result.record {
                    if !record.notifications.isEmpty {
                        let message = record.notifications.map(\.message).joined(separator: "\n")
                        self.watchStatus = message
                        self.watchAlert = WatchAlert(message: message)
                        NSSound.beep()
                    } else if let error = record.error { self.watchStatus = error }
                }
                self.refreshWatches()
                self.refreshAgentTasks()
            }
        }
        desktopService.subscribe(listener: listener)
        watchListener = listener
    }
    func startWatchService() {
        guard !updatingWatches else { return }
        subscribeToWatches()
        updatingWatches = true
        Task { @MainActor in
            defer { updatingWatches = false }
            do { try await NativeWatches.start(); watchRunning = true; watchStatus = "定期監視を実行中" }
            catch { watchStatus = error.localizedDescription }
            refreshWatches()
        }
    }
    func stopWatchService() {
        Task { @MainActor in
            do { try await NativeWatches.stop(); watchRunning = false; watchStatus = "監視サービスを停止しました" }
            catch { watchStatus = error.localizedDescription }
        }
    }

    func refreshWatches() {
        watchRefreshRevision &+= 1
        let revision = watchRefreshRevision
        Task.detached(priority: .userInitiated) { [weak self] in
            do {
                let loaded = try NativeWatches.load()
                await MainActor.run {
                    guard let self, self.watchRefreshRevision == revision else { return }
                    self.watches = loaded
                }
            } catch {
                let message = error.localizedDescription
                await MainActor.run {
                    guard let self, self.watchRefreshRevision == revision else { return }
                    self.watchStatus = message
                }
            }
        }
    }

    func createCPUWatch() {
        guard !updatingWatches else { return }
        guard !watchDevice.isEmpty, let interval = Int(watchInterval), interval > 0,
              let threshold = Double(watchThreshold), (0...100).contains(threshold) else {
            watchStatus = "機器、正の監視間隔、0〜100のしきい値を指定してください"; return
        }
        let ir = NativeWatches.cpuProgram(device: watchDevice, interval: interval, threshold: threshold, message: watchMessage)
        let editingID = watchEditingID
        let mutation: WatchMutation = editingID.map { .update(id: $0, request: WatchUpdateRequest(name: watchName, ir: ir)) }
            ?? .create(request: WatchCreateRequest(name: watchName, ir: ir))
        updateWatch(mutation, message: editingID == nil ? "監視設定を作成しました" : "監視設定を更新しました") {
            if self.watchEditingID == editingID { self.watchEditingID = nil }
        }
    }

    private func updateWatch(_ mutation: WatchMutation, message: String, onSuccess: @escaping () -> Void = {}) {
        guard !updatingWatches else { return }
        updatingWatches = true
        Task { @MainActor in
            defer { updatingWatches = false }
            do {
                if !watchRunning {
                    subscribeToWatches()
                    try await NativeWatches.start()
                    watchRunning = true
                }
                try await NativeWatches.mutate(mutation)
                watchStatus = message
                onSuccess()
            } catch { watchStatus = error.localizedDescription }
            refreshWatches()
        }
    }

    func editWatch(_ watch: NativeWatch) {
        watchEditingID = watch.id
        watchName = watch.name
        watchInterval = String(watch.ir.schedule.every.dropLast())
        for step in watch.ir.steps {
            switch step {
            case .probe(let call): watchDevice = call.args.device
            case .condition(let condition):
                watchThreshold = String(condition.when.right)
                if let notification = condition.thenActions.first { watchMessage = notification.args.message }
            }
        }
    }

    func setWatch(_ watch: NativeWatch, enabled: Bool) {
        updateWatch(.setEnabled(id: watch.id, enabled: enabled), message: enabled ? "監視を有効にしました" : "監視を停止しました")
    }

    func runWatch(_ watch: NativeWatch) {
        guard !updatingWatches else { return }
        updatingWatches = true
        Task { @MainActor in
            defer { updatingWatches = false }
            do {
                let result = try await NativeWatches.run(id: watch.id)
                watchStatus = result.record?.error ?? (result.outcome == .skipped ? "監視を見送りました" : "監視を実行しました")
            } catch { watchStatus = error.localizedDescription }
            refreshWatches()
        }
    }

    func deleteWatch(_ watch: NativeWatch) {
        updateWatch(.delete(id: watch.id), message: "監視を削除しました") {
            if self.watchEditingID == watch.id { self.watchEditingID = nil }
        }
    }
}
