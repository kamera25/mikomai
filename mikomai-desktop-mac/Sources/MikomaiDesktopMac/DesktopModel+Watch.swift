import Foundation
import AppKit
import MikomaiBindings
import MikomaiDesktopCore

extension DesktopModel {
    // MARK: - Monitoring & Watch Lifecycle

    func startWatchService() {
        guard watchCallbackContext == nil else { refreshWatches(); return }
        let box = WatchCallbackBox() { [weak self] data in
            Task { @MainActor [weak self] in
                guard let self, let value = try? JSONDecoder().decode(LegacyWatchNotice.self, from: data) else { return }
                self.watchStatus = value.message
                self.watchAlert = WatchAlert(message: value.message)
                NSSound.beep()
                self.refreshWatches()
            }
        }
        let context = Unmanaged.passRetained(box).toOpaque()
        let response = mikomai_watch_start(watchNotificationBridge, context)
        defer { mikomai_result_free(response) }
        if response.status == 0 {
            watchCallbackBox = box
            watchCallbackContext = context
            if watchStatus == "監視サービス未起動" { watchStatus = "定期監視を実行中" }
            refreshWatches()
        } else {
            Unmanaged<WatchCallbackBox>.fromOpaque(context).release()
            watchStatus = response.message.map { String(cString: $0) } ?? "監視サービスを開始できませんでした"
        }
        refreshAgentTasks()
    }

    func stopWatchService() {
        guard let context = watchCallbackContext else { return }
        let response = mikomai_watch_stop()
        let succeeded = response.status == 0
        let message = response.message.map { String(cString: $0) }
        mikomai_result_free(response)
        guard succeeded else { watchStatus = message ?? "監視サービスの停止に失敗しました"; return }
        watchCallbackContext = nil
        watchCallbackBox = nil
        Unmanaged<WatchCallbackBox>.fromOpaque(context).release()
        watchStatus = message ?? "監視サービスを停止しました"
    }

    func refreshWatches() {
        do { watches = try NativeWatches.load() }
        catch { watchStatus = error.localizedDescription }
    }

    func createCPUWatch() {
        guard !updatingWatches else { return }
        if watchCallbackContext == nil {
            startWatchService()
            guard watchCallbackContext != nil else { return }
        }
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
        let response = watch.id.withCString { mikomai_watch_run_now($0) }
        watchStatus = Self.consumeRust(response)
        refreshWatches()
    }

    func deleteWatch(_ watch: NativeWatch) {
        updateWatch(.delete(id: watch.id), message: "監視を削除しました") {
            if self.watchEditingID == watch.id { self.watchEditingID = nil }
        }
    }
}
