import Combine
import Foundation
import MikomaiBindings
import MikomaiDesktopCore

@MainActor
final class FactIntentGraphStore: ObservableObject {
    private let service: any MikomaiServiceProtocol

    @Published var snapshot: FactIntentGraphSnapshot?
    @Published var isLoading = false
    @Published var isPruning = false
    @Published var errorMessage = ""
    @Published var lastPruneSummary = ""
    @Published var includeInvalid = false
    @Published var lastUpdated: Date?
    @Published var displayedNodeCount = 0
    @Published var displayedEdgeCount = 0
    @Published var selectedFactHistory: [FactHistoryEntryRecord] = []
    @Published var selectedSnapshotHistory: [SnapshotHistoryEntryRecord] = []
    @Published var isLoadingHistory = false
    @Published var historyErrorMessage = ""

    private var requestRevision: UInt64 = 0
    private var historyRequestRevision: UInt64 = 0

    init(service: any MikomaiServiceProtocol = desktopService) {
        self.service = service
    }

    func refresh() {
        requestRevision &+= 1
        let revision = requestRevision
        let includeInvalid = self.includeInvalid
        let service = self.service
        isLoading = true
        errorMessage = ""

        Task.detached(priority: .userInitiated) { [weak self] in
            do {
                let loaded = try NativeFactIntentGraph.load(
                    includeInvalid: includeInvalid,
                    limit: 200,
                    service: service
                )
                let now = Date()
                await MainActor.run {
                    guard let self, self.requestRevision == revision else { return }
                    self.snapshot = loaded
                    self.lastUpdated = now
                    self.errorMessage = ""
                    self.isLoading = false
                }
            } catch {
                let message = NativeModel.errorMessage(error)
                await MainActor.run {
                    guard let self, self.requestRevision == revision else { return }
                    self.errorMessage = message
                    self.isLoading = false
                }
            }
        }
    }

    func prune(retentionSeconds: Int64 = 0, keepSnapshotsPerKey: UInt32 = 2) {
        guard !isPruning else { return }
        isPruning = true
        errorMessage = ""
        let service = self.service

        Task { [weak self] in
            do {
                let result = try await NativeFactIntentGraph.prune(
                    retentionSeconds: retentionSeconds,
                    keepSnapshotsPerKey: keepSnapshotsPerKey,
                    service: service
                )
                guard let self else { return }
                self.lastPruneSummary = "整理済: Fact \(result.deletedFacts)件 / L0 \(result.deletedSnapshots)件"
                self.isPruning = false
                self.refresh()
            } catch {
                guard let self else { return }
                self.errorMessage = NativeModel.errorMessage(error)
                self.isPruning = false
            }
        }
    }

    func clearHistory() {
        historyRequestRevision &+= 1
        selectedFactHistory = []
        selectedSnapshotHistory = []
        historyErrorMessage = ""
        isLoadingHistory = false
    }

    func loadHistory(for node: FactGraphNode) {
        historyRequestRevision &+= 1
        let revision = historyRequestRevision
        selectedFactHistory = []
        selectedSnapshotHistory = []
        historyErrorMessage = ""

        guard let snapshot else {
            isLoadingHistory = false
            return
        }

        switch node.layer {
        case .l1, .l2:
            guard let fact = snapshot.facts.first(where: { $0.factId == node.rawID }) else {
                isLoadingHistory = false
                return
            }
            let service = self.service
            isLoadingHistory = true
            Task.detached(priority: .userInitiated) { [weak self] in
                do {
                    let entries = try NativeFactIntentGraph.loadFactHistory(
                        factType: fact.factType,
                        subjectID: fact.subjectId,
                        dedupKey: fact.dedupKey,
                        limit: 20,
                        service: service
                    )
                    await MainActor.run {
                        guard let self, self.historyRequestRevision == revision else { return }
                        self.selectedFactHistory = entries
                        self.isLoadingHistory = false
                    }
                } catch {
                    let message = NativeModel.errorMessage(error)
                    await MainActor.run {
                        guard let self, self.historyRequestRevision == revision else { return }
                        self.historyErrorMessage = message
                        self.isLoadingHistory = false
                    }
                }
            }
        case .l0:
            guard let snap = snapshot.snapshots.first(where: { $0.snapshotId == node.rawID }) else {
                isLoadingHistory = false
                return
            }
            let service = self.service
            isLoadingHistory = true
            Task.detached(priority: .userInitiated) { [weak self] in
                do {
                    let entries = try NativeFactIntentGraph.loadSnapshotHistory(
                        deviceID: snap.deviceId,
                        sourceKind: snap.sourceKind,
                        rawCommand: snap.rawCommand,
                        limit: 20,
                        service: service
                    )
                    await MainActor.run {
                        guard let self, self.historyRequestRevision == revision else { return }
                        self.selectedSnapshotHistory = entries
                        self.isLoadingHistory = false
                    }
                } catch {
                    let message = NativeModel.errorMessage(error)
                    await MainActor.run {
                        guard let self, self.historyRequestRevision == revision else { return }
                        self.historyErrorMessage = message
                        self.isLoadingHistory = false
                    }
                }
            }
        default:
            isLoadingHistory = false
        }
    }
}
