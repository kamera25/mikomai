import Combine
import Foundation
import AppKit
import MikomaiBindings
import MikomaiDesktopCore

@MainActor
final class WatchStore: ObservableObject {
    private let service: any MikomaiServiceProtocol

    @Published var watches: [NativeWatch] = []
    @Published var updatingWatches = false
    @Published var watchStatus = "スケジューラ未起動"
    @Published var watchAlert: WatchAlert?
    @Published var selectedWatchID: String?
    @Published var pendingTaskProposal: TaskProposal?

    var watchRefreshRevision: UInt64 = 0
    var watchListener: WatchEventListener?
    var watchRunning = false

    init(service: any MikomaiServiceProtocol = desktopService) {
        self.service = service
    }

    var totalUnreadTaskNotifications: Int {
        watches.reduce(0) { $0 + Int($1.unreadNotifications) }
    }

    private func subscribeToWatches(onAgentTaskUpdate: @escaping @MainActor () -> Void = {}) {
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
                    } else if let error = record.error {
                        self.watchStatus = error
                    }
                }
                self.refreshWatches()
                onAgentTaskUpdate()
            }
        }
        service.subscribe(listener: listener)
        watchListener = listener
    }

    func startWatchService(onAgentTaskUpdate: @escaping @MainActor () -> Void = {}) {
        guard !updatingWatches else { return }
        subscribeToWatches(onAgentTaskUpdate: onAgentTaskUpdate)
        updatingWatches = true
        let service = self.service
        Task { @MainActor in
            defer { updatingWatches = false }
            do {
                try await NativeWatches.start(service: service)
                watchRunning = true
                watchStatus = "スケジューラ稼働中"
            } catch {
                watchStatus = error.localizedDescription
            }
            refreshWatches()
        }
    }

    func stopWatchService() {
        let service = self.service
        Task { @MainActor in
            do {
                try await NativeWatches.stop(service: service)
                watchRunning = false
                watchStatus = "スケジューラ停止中"
            } catch {
                watchStatus = error.localizedDescription
            }
        }
    }

    func refreshWatches() {
        watchRefreshRevision &+= 1
        let revision = watchRefreshRevision
        let service = self.service
        Task.detached(priority: .userInitiated) { [weak self] in
            do {
                let loaded = try NativeWatches.load(service: service)
                await MainActor.run {
                    guard let self, self.watchRefreshRevision == revision else { return }
                    self.watches = loaded
                    if let selected = self.selectedWatchID, !loaded.contains(where: { $0.id == selected }) {
                        self.selectedWatchID = loaded.first?.id
                    } else if self.selectedWatchID == nil {
                        self.selectedWatchID = loaded.first?.id
                    }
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

    private func updateWatch(_ mutation: WatchMutation, message: String, onSuccess: @escaping () -> Void = {}) {
        guard !updatingWatches else { return }
        updatingWatches = true
        let service = self.service
        Task { @MainActor in
            defer { updatingWatches = false }
            do {
                if !watchRunning {
                    subscribeToWatches()
                    try await NativeWatches.start(service: service)
                    watchRunning = true
                }
                try await NativeWatches.mutate(mutation, service: service)
                watchStatus = message
                onSuccess()
            } catch {
                watchStatus = error.localizedDescription
            }
            refreshWatches()
        }
    }

    func setWatch(_ watch: NativeWatch, enabled: Bool) {
        updateWatch(
            .setEnabled(id: watch.id, enabled: enabled),
            message: enabled ? "タスクを再開しました" : "タスクを一時停止しました"
        )
    }

    func deleteWatch(_ watch: NativeWatch) {
        deleteWatches([watch])
    }

    func deleteWatches(_ watches: [NativeWatch]) {
        guard !updatingWatches, !watches.isEmpty else { return }
        updatingWatches = true
        let service = self.service
        Task { @MainActor in
            defer { updatingWatches = false }
            do {
                if !watchRunning {
                    subscribeToWatches()
                    try await NativeWatches.start(service: service)
                    watchRunning = true
                }
                for watch in watches {
                    try await NativeWatches.mutate(.delete(id: watch.id), service: service)
                    if self.selectedWatchID == watch.id {
                        self.selectedWatchID = nil
                    }
                }
                watchStatus = watches.count == 1
                    ? "タスクを削除しました"
                    : "\(watches.count)件のタスクを削除しました"
            } catch {
                watchStatus = error.localizedDescription
            }
            refreshWatches()
        }
    }

    func deleteWatchRun(_ watch: NativeWatch, runID: String) {
        updateWatch(.deleteRun(id: watch.id, runId: runID), message: "実行ログを削除しました")
    }

    func clearWatchUnread(_ watch: NativeWatch) {
        guard watch.unreadNotifications > 0 else { return }
        let service = self.service
        Task { @MainActor in
            do {
                if !watchRunning {
                    subscribeToWatches()
                    try await NativeWatches.start(service: service)
                    watchRunning = true
                }
                try await NativeWatches.mutate(.clearUnread(id: watch.id), service: service)
                refreshWatches()
            } catch {
                watchStatus = error.localizedDescription
            }
        }
    }

    func approvePendingTaskProposal(onMessage: @escaping @MainActor (String) -> Void) {
        guard let proposal = pendingTaskProposal else { return }
        let mutation: WatchMutation?
        let message: String
        switch proposal.action {
        case .create:
            guard let ir = proposal.ir else { return }
            mutation = .create(request: WatchCreateRequest(name: proposal.name, ir: ir))
            message = "タスク「\(proposal.name)」を起票しました"
        case .update:
            guard let id = proposal.taskId, let ir = proposal.ir else { return }
            mutation = .update(id: id, request: WatchUpdateRequest(name: proposal.name, ir: ir))
            message = "タスク「\(proposal.name)」を更新しました"
        case .pause:
            guard let id = proposal.taskId else { return }
            mutation = .setEnabled(id: id, enabled: false)
            message = "タスク「\(proposal.name)」を一時停止しました"
        case .resume:
            guard let id = proposal.taskId else { return }
            mutation = .setEnabled(id: id, enabled: true)
            message = "タスク「\(proposal.name)」を再開しました"
        case .delete:
            guard let id = proposal.taskId else { return }
            mutation = .delete(id: id)
            message = "タスク「\(proposal.name)」を削除しました"
        }
        guard let mutation else { return }
        pendingTaskProposal = nil
        updateWatch(mutation, message: message) {
            onMessage(message)
        }
    }

    func dismissPendingTaskProposal() {
        pendingTaskProposal = nil
    }
}
