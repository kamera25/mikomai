import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

struct HostNetworkQueryTests {
    @Test func readsMeasuredRouteTableThroughTypedPort() throws {
        let service = MikomaiService()
        guard case let .hostNetwork(result) = try service.query(query: .hostNetwork(request: .routes(scope: .table, destination: nil))) else { Issue.record("wrong result"); return }
        #expect(result.command == "/usr/sbin/netstat -rn")
        #expect(result.succeeded)
        #expect(result.exitCode == 0)
        #expect(!result.stdout.isEmpty)
    }
    @Test func rejectsDestinationBeforeExecuting() throws {
        let service = MikomaiService()
        do {
            _ = try service.query(query: .hostNetwork(request: .routes(scope: .destination, destination: "192.0.2.1;touch")))
            Issue.record("invalid route accepted")
        } catch AppError.Failure(let code, let retryable, _) {
            #expect(code == .invalidInput)
            #expect(!retryable)
        }
    }
    @Test func neighborUtilityReturnsMeasuredCommandAndExitStatus() {
        let result = LocalNDPUtility.read()
        #expect(result.command == "/usr/sbin/ndp -a")
        #expect(result.exitCode != nil)
        #expect(result.success == (result.exitCode == 0))
    }
}
