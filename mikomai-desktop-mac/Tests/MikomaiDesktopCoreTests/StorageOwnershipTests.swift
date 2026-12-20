import Foundation
import Testing
import MikomaiBindings

@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_GRAPH_DB_PATH"]?.contains("mikomai-test-") == true))
struct StorageOwnershipTests {
    private func completed(_ service: MikomaiService, id: String) async throws {
        let deadline = Date().addingTimeInterval(10)
        var snapshot = try service.taskSnapshot(taskId: id)
        while ![.completed, .failed].contains(snapshot.state) && Date() < deadline {
            try await Task.sleep(for: .milliseconds(5))
            snapshot = try service.taskSnapshot(taskId: id)
        }
        #expect(snapshot.state == .completed)
    }

    @Test func survivorPersistsTasksAfterOriginalOwnerIsReleased() async throws {
        // Run this suite alone against a fresh DB to make this handle its first owner.
        var owner: MikomaiService? = MikomaiService()
        var configuration = ModelConfiguration(backend: .llamacpp, modelPath: nil,
            temperature: 0.3, repetitionPenalty: 1.1, contextTokens: 2048,
            maxOutputTokens: 128, visionEnabled: false, projectorPath: nil,
            mtpEnabled: true, mtpModelPath: nil)
        let originalID = try owner!.submit(command: .configureModel(configuration: configuration))
        try await completed(owner!, id: originalID)
        let survivor = MikomaiService()
        #expect(try survivor.taskSnapshot(taskId: originalID).state == .completed)
        owner = nil

        configuration.contextTokens = 4096
        let survivorID = try survivor.submit(command: .configureModel(configuration: configuration))
        try await completed(survivor, id: survivorID)
        #expect(try survivor.taskSnapshot(taskId: originalID).state == .completed)
        do {
            try survivor.cancel(taskId: originalID)
            Issue.record("Shared storage must not transfer task ownership")
        } catch let AppError.Failure(code, retryable, _) {
            #expect(code == .notFound)
            #expect(!retryable)
        }
    }
}
