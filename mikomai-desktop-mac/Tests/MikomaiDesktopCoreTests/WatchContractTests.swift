import Foundation
import Testing
import MikomaiBindings
import MikomaiDesktopCore

@Suite(.serialized)
struct WatchContractTests {
    @Test func typedProgramsMutationsAndCanonicalQueriesRoundTrip() async throws {
        let service = MikomaiService()
        let name = "タスク契約-\(UUID().uuidString)"
        try await NativeWatches.start(service: service)
        try await NativeWatches.start(service: service)
        var program = WatchProgram(
            version: 1,
            schedule: .interval(everySeconds: 60),
            steps: [
                TaskStep(
                    id: "s1",
                    tool: .networkShow,
                    device: "router-a",
                    command: "show interfaces",
                    resource: nil,
                    interface: nil,
                    host: nil,
                    destination: nil,
                    scope: nil,
                    count: nil,
                    size: nil,
                    df: nil,
                    port: nil,
                    paramsJson: nil
                )
            ],
            successRules: [.contains(stepId: "s1", pattern: "up", caseSensitive: false)],
            semanticCriterion: nil,
            extractors: [
                OutputExtractor(
                    name: "found",
                    stepId: "s1",
                    label: "有無",
                    ops: [
                        .grep(pattern: "up", caseSensitive: false, regex: false, invert: false),
                        .exists(trueValue: "あり", falseValue: "なし")
                    ],
                    defaultValue: nil,
                    joinAll: false
                )
            ],
            answerTemplate: "状態: {{found}}",
            notification: NotificationPolicy(enabled: true, onFailure: true, onConditionMatch: false, message: "異常検知")
        )
        let created = try await NativeWatches.mutate(.create(request: WatchCreateRequest(name: name, ir: program)), service: service)
        let id = created.id
        #expect(created.definition?.name == name)
        #expect(created.definition?.status == .enabled)
        #expect(created.definition?.ir == program)
        #expect(created.definition?.history.isEmpty == true)
        #expect(try NativeWatches.load(service: service).first(where: { $0.id == id }) == created.definition)
        let paused = try await NativeWatches.mutate(.setEnabled(id: id, enabled: false), service: service)
        #expect(paused.definition?.status == .paused)
        let skipped = try await NativeWatches.run(id: id, service: service)
        #expect(skipped.watchId == id && skipped.outcome == .skipped && skipped.record == nil)
        let updated = try await NativeWatches.mutate(.update(id: id, request: WatchUpdateRequest(name: name + "更新", ir: program)), service: service)
        #expect(updated.definition?.name == name + "更新")
        #expect(updated.definition?.status == .paused)
        let resumed = try await NativeWatches.mutate(.setEnabled(id: id, enabled: true), service: service)
        #expect(resumed.definition?.status == .enabled)
        let deleted = try await NativeWatches.mutate(.delete(id: id), service: service)
        #expect(deleted.id == id && deleted.definition == nil)
        #expect(try NativeWatches.load(service: service).allSatisfy { $0.id != id })
        do {
            _ = try service.submit(command: .mutateWatch(mutation: .delete(id: "invalid")))
            Issue.record("Invalid task ID accepted")
        } catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput && !retryable) }
        do {
            _ = try service.submit(command: .runWatch(watchId: "invalid"))
            Issue.record("Invalid task run ID accepted")
        } catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput && !retryable) }
        program.version = 2
        do {
            _ = try service.submit(command: .mutateWatch(mutation: .create(request: WatchCreateRequest(name: name, ir: program))))
            Issue.record("Invalid task program accepted")
        } catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput && !retryable) }
        try await NativeWatches.stop(service: service)
    }
}
