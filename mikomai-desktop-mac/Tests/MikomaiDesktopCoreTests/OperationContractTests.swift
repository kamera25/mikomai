import Foundation
import Testing
import MikomaiBindings
import MikomaiDesktopCore

@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_TEST_OPERATION_ID"] != nil))
struct OperationContractTests {
    @Test func typedApprovalAndCanonicalLookup() async throws {
        let id = try #require(ProcessInfo.processInfo.environment["MIKOMAI_TEST_OPERATION_ID"])
        let hash = try #require(ProcessInfo.processInfo.environment["MIKOMAI_TEST_OPERATION_HASH"])
        let service = MikomaiService()
        let reader = MikomaiService()
        let pending = try NativeOperations.plan(id, service: reader)
        #expect(pending.status == .pending && pending.operationClass == .change)
        #expect(pending.rationale == "契約用の変更計画")
        #expect(pending.args.objectFields["commands"]?.stringItems == ["hostname fixture"])
        do { _ = try await NativeOperations.approve(id, hash: String(repeating: "0", count: 64), service: service); Issue.record("Wrong hash approved") }
        catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidState && !retryable) }
        #expect(try NativeOperations.plan(id, service: reader).status == .pending)
        let approved = try await NativeOperations.approve(id, hash: hash, service: service)
        #expect(approved.status == .approved && approved.planHash == hash)
        #expect(try NativeOperations.plan(id, service: reader).status == .approved)
        do { _ = try await NativeOperations.approve(id, hash: hash, service: reader); Issue.record("Duplicate approval accepted") }
        catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidState && !retryable) }
        for (query, expected) in [(Query.operationPlan(planId: "bad-id"), ErrorCode.invalidInput), (.operationPlan(planId: UUID().uuidString), .notFound)] {
            do { _ = try service.query(query: query); Issue.record("Invalid lookup accepted") }
            catch let AppError.Failure(code, retryable, _) { #expect(code == expected && !retryable) }
        }
        do { _ = try service.submit(command: .approveOperation(planId: id, planHash: "bad-hash")); Issue.record("Invalid hash submitted") }
        catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput && !retryable) }
        do { _ = try await NativeOperations.reject(id, hash: hash, service: service); Issue.record("Approved plan rejected") }
        catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidState && !retryable) }
    }
}
