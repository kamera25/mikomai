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
    @Published var includeInvalid = true
    @Published var lastUpdated: Date?
    @Published var displayedNodeCount = 0
    @Published var displayedEdgeCount = 0

    private var requestRevision: UInt64 = 0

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
}
