import Combine
import Foundation
import MikomaiBindings
import MikomaiDesktopCore

@MainActor
final class ConnectionStore: ObservableObject {
    private let service: any MikomaiServiceProtocol
    @Published var connections: [SavedConnection] = []
    @Published var editingConnection: SavedConnection?
    @Published var updatingConnections: Set<UUID> = []
    var persistenceAvailable = true
    var onPersistenceError: (@MainActor (String) -> Void)?

    init(service: any MikomaiServiceProtocol = desktopService) {
        self.service = service
    }

    var availableCompletionHosts: [HostSuggestion] {
        connections.map { HostSuggestion(hostname: $0.name, ip: $0.host) }
    }

    func load() {
        do {
            connections = try NativeConnections.load(service: service)
        } catch {
            persistenceAvailable = false
            onPersistenceError?("保存データを読み込めませんでした: \(error.localizedDescription)")
        }
    }

    func save(
        _ connection: SavedConnection,
        password: String? = nil,
        enablePassword: String? = nil,
        snmpCommunity: String? = nil,
        snmpAuthPassphrase: String? = nil,
        snmpPrivPassphrase: String? = nil,
        autoFetchDeviceInfo: Bool = false
    ) async {
        guard connection.validationError == nil, !updatingConnections.contains(connection.id) else { return }
        updatingConnections.insert(connection.id)
        defer { updatingConnections.remove(connection.id) }
        do {
            try await NativeCredentials.update(id: connection.id.uuidString, password: password, enablePassword: enablePassword, service: service)
            if snmpCommunity != nil || snmpAuthPassphrase != nil || snmpPrivPassphrase != nil {
                try await NativeCredentials.updateSnmp(
                    id: connection.id.uuidString,
                    community: snmpCommunity,
                    authPassphrase: snmpAuthPassphrase,
                    privPassphrase: snmpPrivPassphrase,
                    service: service
                )
            }
            var updated = ConnectionCredentialPolicy.applying(password: password, enablePassword: enablePassword, to: connection)
            if var snmp = updated.snmp {
                if let c = snmpCommunity { snmp.hasCommunity = !c.isEmpty }
                if let a = snmpAuthPassphrase { snmp.hasAuthPassphrase = !a.isEmpty }
                if let p = snmpPrivPassphrase { snmp.hasPrivPassphrase = !p.isEmpty }
                updated.snmp = snmp
            }
            connections = ConnectionInventoryPolicy.saving(updated, into: connections)
            persist()
            if editingConnection?.id == connection.id { editingConnection = nil }
            if autoFetchDeviceInfo {
                let target = updated
                let svc = service
                Task.detached(priority: .utility) {
                    let result = await NativeConnections.fetchVersion(for: target, service: svc)
                    if case let .failure(error) = result {
                        fputs("[mikomai] auto-fetch show version failed for \(target.name): \(error.localizedDescription)\n", stderr)
                    }
                }
            }
        } catch {
            onPersistenceError?(error.localizedDescription)
        }
    }

    func delete(_ id: UUID) async {
        guard !updatingConnections.contains(id) else { return }
        updatingConnections.insert(id)
        defer { updatingConnections.remove(id) }
        do {
            try await NativeCredentials.update(id: id.uuidString, password: "", enablePassword: "", service: service)
            try? await NativeCredentials.updateSnmp(id: id.uuidString, community: "", authPassphrase: "", privPassphrase: "", service: service)
            connections = ConnectionInventoryPolicy.removing(id, from: connections)
            persist()
        } catch {
            onPersistenceError?(error.localizedDescription)
        }
    }

    func test(
        _ connection: SavedConnection,
        password: String? = nil,
        enablePassword: String? = nil,
        onTaskID: (@Sendable (String) -> Void)? = nil
    ) async -> ConnectionTestResult {
        await NativeConnections.test(connection, password: password, enablePassword: enablePassword, onTaskID: onTaskID, service: service)
    }

    func cancelTest(taskID: String) {
        NativeConnections.cancelTest(taskID: taskID, service: service)
    }

    func persist() {
        guard persistenceAvailable else { return }
        do {
            try NativeConnections.save(connections, service: service)
        } catch {
            onPersistenceError?("接続情報を保存できませんでした: \(error.localizedDescription)")
        }
    }
}
