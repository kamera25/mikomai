import Foundation
import Testing
import MikomaiBindings
import MikomaiDesktopCore

@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_TEST_CREDENTIAL_CONTRACT"] == "1"))
struct CredentialContractTests {
    @Test func updatesAreEphemeralAndOmittedFieldsArePreserved() async throws {
        let service = MikomaiService()
        let id = UUID().uuidString
        let connection = ConnectionRecord(id: id, sourceId: nil, name: "credential-contract", host: "192.0.2.10", port: "22", connectionType: "SSH", username: "admin", deviceType: "furukawa_fitelnet", hasPassword: false, hasEnablePassword: false, snmp: nil, snmpPrompted: false, lastConnectedAt: nil)
        let saveID = try service.submit(command: .saveConnections(connections: [connection]))
        while try service.taskSnapshot(taskId: saveID).state != .completed { try await Task.sleep(nanoseconds: 5_000_000) }
        func fingerprint() async throws -> String {
            let plan = try await NativeOperations.create(connectionID: id, proposal: "hostname fixture", rationale: "credential contract", service: service)
            return try #require(plan.args.objectFields["deviceSnapshot"]?.objectFields["credentialsFingerprint"]?.stringValue)
        }
        let empty = try await fingerprint()
        do {
            let taskID = try await NativeCredentials.update(id: id, password: "fixture-password 日本語", enablePassword: nil, service: service)
            #expect(try service.taskSnapshot(taskId: taskID).result.isEmpty)
            let changed = try await fingerprint()
            #expect(changed != empty)
            try await NativeCredentials.update(id: id, password: nil, enablePassword: nil, service: service)
            #expect(try await fingerprint() == changed)
            try await NativeCredentials.update(id: id, password: "", enablePassword: "", service: service)
            #expect(try await fingerprint() == empty)
        } catch {
            try? await NativeCredentials.update(id: id, password: "", enablePassword: "", service: service)
            throw error
        }
        do { try await NativeCredentials.update(id: "bad-id", password: "fixture-password", enablePassword: nil, service: service); Issue.record("Invalid credential ID submitted") }
        catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput && !retryable) }
    }
}
