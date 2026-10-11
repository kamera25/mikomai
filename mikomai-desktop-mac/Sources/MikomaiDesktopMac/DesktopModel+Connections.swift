import Foundation
import MikomaiDesktopCore
extension DesktopModel {
    func saveConnection(_ connection: SavedConnection, password: String? = nil, enablePassword: String? = nil) async {
        guard connection.validationError == nil, !updatingConnections.contains(connection.id) else { return }
        updatingConnections.insert(connection.id)
        defer { updatingConnections.remove(connection.id) }
        do {
            try await NativeCredentials.update(id: connection.id.uuidString, password: password, enablePassword: enablePassword)
            let updated = ConnectionCredentialPolicy.applying(password: password, enablePassword: enablePassword, to: connection)
            connections = ConnectionInventoryPolicy.saving(updated, into: connections)
            if editingConnection?.id == connection.id { editingConnection = nil }
        } catch { persistenceError = error.localizedDescription }
    }
    func deleteConnection(_ id: UUID) async {
        guard !updatingConnections.contains(id) else { return }
        updatingConnections.insert(id)
        defer { updatingConnections.remove(id) }
        do {
            try await NativeCredentials.update(id: id.uuidString, password: "", enablePassword: "")
            connections = ConnectionInventoryPolicy.removing(id, from: connections)
        } catch { persistenceError = error.localizedDescription }
    }
}
