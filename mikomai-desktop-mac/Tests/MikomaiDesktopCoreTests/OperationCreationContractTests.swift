import Foundation
import Testing
import MikomaiBindings
import MikomaiDesktopCore

@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_GRAPH_DB_PATH"]?.contains("mikomai-test-") == true))
struct OperationCreationContractTests {
    @Test func creationUsesRegisteredDeviceAndReturnsTypedPlan() async throws {
        let service = MikomaiService()
        let connectionID = UUID().uuidString
        let connection = ConnectionRecord(id: connectionID, sourceId: nil, name: "登録機器", host: "192.0.2.10", port: "22", connectionType: "SSH", username: "admin", deviceType: "furukawa_fitelnet", hasPassword: false, hasEnablePassword: false, snmp: nil, snmpPrompted: false, lastConnectedAt: nil)
        let saveID = try service.submit(command: .saveConnections(connections: [connection]))
        let deadline = Date().addingTimeInterval(10)
        while try service.taskSnapshot(taskId: saveID).state != .completed {
            #expect(Date() < deadline)
            try await Task.sleep(nanoseconds: 5_000_000)
        }
        let plan = try await NativeOperations.create(connectionID: connectionID, proposal: " hostname fixture \n\n interface GigaEthernet 1/4 ", rationale: "作業計画", service: service)
        #expect(plan.status == .pending && plan.target == "登録機器")
        #expect(plan.args.objectFields["commands"]?.stringItems == ["hostname fixture", "interface GigaEthernet 1/4"])
        let device = plan.args.objectFields["deviceSnapshot"]?.objectFields
        #expect(device?["id"]?.stringValue == connectionID)
        #expect(device?["host"]?.stringValue == "192.0.2.10")
        #expect(device?["credentialsFingerprint"]?.stringValue != nil)
        #expect(try await NativeOperations.approve(plan.id, hash: plan.planHash, service: service).status == .approved)
        for proposal in [" \n ", "hostname fixture; reload"] {
            do { _ = try await NativeOperations.create(connectionID: connectionID, proposal: proposal, rationale: "reason", service: service); Issue.record("Invalid commands submitted") }
            catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput && !retryable) }
        }
    }
}
