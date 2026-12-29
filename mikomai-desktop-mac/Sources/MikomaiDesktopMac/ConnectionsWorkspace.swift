import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore

// MARK: - Connections Workspace

struct ConnectionsWorkspace: View {
    @ObservedObject var model: DesktopModel
    @State private var selectedConnectionID: SavedConnection.ID?

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("機器情報一覧").font(.system(size: 15, weight: .semibold))
                Spacer()
                AccessibleButton("機器を追加") { model.editingConnection = SavedConnection(name: "", host: "") } label: { Label("機器を追加", systemImage: "plus") }
                    .accessibleButtonStyle(.prominent).controlSize(.small)
            }.padding(16)
            Divider()
            if model.connections.isEmpty {
                VStack(spacing: 9) {
                    Image(systemName: "point.3.connected.trianglepath.dotted").font(.system(size: 24)).foregroundStyle(.secondary)
                    Text("登録した機器はありません").font(.system(size: 16, weight: .semibold))
                    Text("ネットワーク機器の接続情報を登録できます。").font(.system(size: 14)).foregroundStyle(.secondary)
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                Table(model.connections, selection: $selectedConnectionID) {
                    TableColumn("名前") { connection in
                        Text(connection.name.isEmpty ? "未設定" : connection.name)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)の名前", text: connection.name)
                    }
                    TableColumn("ホスト") { connection in
                        Text(connection.host.isEmpty ? "未設定" : connection.host)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)のホスト", text: connection.host)
                    }
                    TableColumn("接続方式") { connection in
                        let protocolName = ConnectionEditor.normalizedProtocol(for: connection.connectionType)
                        Text(protocolName)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)の接続方式", text: protocolName)
                    }.width(72)
                    TableColumn("ポート") { connection in
                        let isConsole = ConnectionEditor.normalizedProtocol(for: connection.connectionType) == "Console"
                        let portText = isConsole ? "—" : (connection.port.isEmpty ? "未設定" : connection.port)
                        Text(portText)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)のポート", text: portText)
                    }.width(50)
                    TableColumn("ユーザー") { connection in
                        Text(connection.username.isEmpty ? "未設定" : connection.username)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)のユーザー", text: connection.username)
                    }
                    TableColumn("機器タイプ") { connection in
                        Text(DeviceTypeCatalog.displayName(for: connection.deviceType))
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)の機器タイプ", text: DeviceTypeCatalog.displayName(for: connection.deviceType))
                    }
                    TableColumn("パスワード") { connection in
                        Group {
                            if connection.hasPassword {
                                Image(systemName: "checkmark.circle.fill")
                                    .font(.system(size: 14))
                                    .foregroundStyle(.primary)
                            } else {
                                Text("未設定")
                                    .font(.system(size: 13))
                                    .foregroundStyle(.secondary)
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: 36, alignment: .center)
                        .keyboardReadable("\(connection.name)のパスワード", text: connection.hasPassword ? "設定済み" : "未設定")
                        .help(connection.hasPassword ? "パスワードを登録済み" : "パスワード未設定")
                    }.width(72)
                    TableColumn("Enable") { connection in
                        Group {
                            if connection.hasEnablePassword {
                                Image(systemName: "checkmark.circle.fill")
                                    .font(.system(size: 14))
                                    .foregroundStyle(.primary)
                            } else {
                                Text("未設定")
                                    .font(.system(size: 13))
                                    .foregroundStyle(.secondary)
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: 36, alignment: .center)
                        .keyboardReadable("\(connection.name)のEnableパスワード", text: connection.hasEnablePassword ? "設定済み" : "未設定")
                        .help(connection.hasEnablePassword ? "Enableパスワードを登録済み" : "Enableパスワード未設定")
                    }.width(64)
                    TableColumn("最終接続日時") { connection in
                        let displayText = connection.lastConnectedAt.flatMap {
                            $0.isEmpty ? nil : ScheduledTaskPresentation.formatTimestamp($0)
                        } ?? "未接続"
                        Text(displayText)
                            .foregroundStyle(displayText == "未接続" ? Color.secondary : Color.primary)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)の最終接続日時", text: displayText)
                    }.width(142)
                    TableColumn("操作") { connection in
                        HStack(spacing: 6) {
                            AccessibleButton("機器を編集: \(connection.name)") {
                                model.editingConnection = connection
                            } label: {
                                Image(systemName: "pencil")
                            }
                            .help("編集").accessibilityLabel("機器を編集: \(connection.name)")

                            AccessibleButton("機器を削除: \(connection.name)", role: .destructive) {
                                Task { await model.deleteConnection(connection.id) }
                            } label: {
                                Image(systemName: "trash")
                            }
                            .help("削除").accessibilityLabel("機器を削除: \(connection.name)")
                        }
                        .accessibleButtonStyle(.plain)
                        .disabled(model.updatingConnections.contains(connection.id))
                        .accessibilityElement(children: .contain)
                    }.width(115)
                }
                .contextMenu(forSelectionType: SavedConnection.ID.self) { ids in
                    if let connection = model.connections.first(where: { ids.contains($0.id) }) {
                        Button("編集") { model.editingConnection = connection }
                    }
                } primaryAction: { ids in
                    if let connection = model.connections.first(where: { ids.contains($0.id) }) {
                        model.editingConnection = connection
                    }
                }
            }
            Spacer(minLength: 0)
        }
    }
}
