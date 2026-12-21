import SwiftUI
import AppKit
import Foundation
import Darwin
import MikomaiDesktopCore
import UniformTypeIdentifiers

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
                    Text("ネットワーク機器の接続情報を登録できます。資格情報はKeychainに安全に保存します。").font(.system(size: 14)).foregroundStyle(.secondary)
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
                        Text(verbatim: connection.hasPassword ? "*****" : "未設定")
                            .font(.system(size: 13))
                            .foregroundStyle(connection.hasPassword ? Color.primary : Color.secondary)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)のパスワード", text: connection.hasPassword ? "*****" : "未設定")
                            .help(connection.hasPassword ? "パスワードを登録済み" : "パスワード未設定")
                    }.width(90)
                    TableColumn("Enable") { connection in
                        Text(verbatim: connection.hasEnablePassword ? "*****" : "未設定")
                            .font(.system(size: 13))
                            .foregroundStyle(connection.hasEnablePassword ? Color.primary : Color.secondary)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .keyboardReadable("\(connection.name)のEnableパスワード", text: connection.hasEnablePassword ? "*****" : "未設定")
                            .help(connection.hasEnablePassword ? "Enableパスワードを登録済み" : "Enableパスワード未設定")
                    }.width(90)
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
            HStack {
                Text("接続情報は機器ごとに登録・編集できます。資格情報は macOS Keychain に暗号化保存されます。")
                    .font(.system(size: 13)).foregroundStyle(.secondary)
                Spacer()
            }.padding(12).background(Color(nsColor: .controlBackgroundColor).opacity(0.5))
        }
    }
}

// MARK: - Connection Editor with Keychain

struct ConnectionEditor: View {
    @Environment(\.dismiss) private var dismiss
    @State var connection: SavedConnection
    @State private var password = ""
    @State private var enablePassword = ""
    let onSave: (SavedConnection, String?, String?) -> Void
    let onTestConnection: (SavedConnection, String?, String?, @escaping @Sendable (String) -> Void) async -> ConnectionTestResult
    @State private var showsDeviceTypes = false
    @State private var deviceTypeQuery = ""
    @State private var isTestingConnection = false
    @State private var activeTestTaskID: String?
    @State private var testTask: Task<Void, Never>?
    @State private var testResult: ConnectionTestResult?
    @State private var testRunID = UUID()
    private let isNewConnection: Bool

    init(
        connection: SavedConnection,
        onTestConnection: @escaping (SavedConnection, String?, String?, @escaping @Sendable (String) -> Void) async -> ConnectionTestResult = { connection, password, enablePassword, onTaskID in
            await NativeConnections.test(connection, password: password, enablePassword: enablePassword, onTaskID: onTaskID)
        },
        onSave: @escaping (SavedConnection, String?, String?) -> Void
    ) {
        self._connection = State(initialValue: connection)
        self.isNewConnection = connection.name.isEmpty
        self.onTestConnection = onTestConnection
        self.onSave = onSave
        self._password = State(initialValue: "")
        self._enablePassword = State(initialValue: "")
    }

    static func normalizedProtocol(for connectionType: String?) -> String {
        switch (connectionType ?? "SSH").lowercased() {
        case "telnet": return "Telnet"
        case "console", "serial": return "Console"
        default: return "SSH"
        }
    }

    private var selectedProtocol: String {
        Self.normalizedProtocol(for: connection.connectionType)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(isNewConnection ? "機器を追加" : "機器情報を編集").font(.system(size: 18, weight: .semibold))
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    AccessibleTextField(title: "名前（必須）", text: $connection.name, help: inputHelp("必須項目。機器を識別する名前を、文字・数字と . - _ で入力してください。", field: "名前"))
                    ConnectionProtocolTabBox(
                        options: ["SSH", "Telnet", "Console"],
                        selection: Binding(
                            get: { selectedProtocol },
                            set: { connection.selectConnectionType($0) }
                        )
                    ) {
                        VStack(alignment: .leading, spacing: 12) {
                            if selectedProtocol == "Console" {
                                AccessibleTextField(
                                    title: "シリアルデバイス（必須）",
                                    text: $connection.host,
                                    help: inputHelp("必須項目。シリアルポートのパス（例: /dev/tty.usbserial-0001）またはホスト名を入力してください。", field: "ホスト"),
                                    placeholder: "/dev/tty.usbserial-..."
                                )
                                AccessibleTextField(title: "ユーザー名", text: $connection.username, help: inputHelp("接続時のユーザー名。省略可能です。128文字以内で入力してください。", field: "ユーザー名"))
                                Text("Console 接続では TCP ポートは使用しません。")
                                    .font(.system(size: 12))
                                    .foregroundStyle(.secondary)
                            } else {
                                AccessibleTextField(title: "ホスト名またはIPアドレス（必須）", text: $connection.host, help: inputHelp("必須項目。接続先のホスト名、IPv4またはIPv6アドレスを入力してください。", field: "ホスト"))
                                AccessibleTextField(title: "ポート", text: $connection.port, help: inputHelp("1から65535の数値。空欄の場合は接続方式の既定値、\(connection.defaultPort)を使用します。", field: "ポート"))
                                AccessibleTextField(title: "ユーザー名", text: $connection.username, help: inputHelp("接続時のユーザー名。省略可能です。128文字以内で入力してください。", field: "ユーザー名"))
                            }
                        }
                    }
                    LabeledContent("機器タイプ") {
                        AccessibleButton("機器タイプを選択", value: DeviceTypeCatalog.displayName(for: connection.deviceType)) {
                            deviceTypeQuery = ""
                            showsDeviceTypes = true
                        } label: {
                            HStack {
                                Text(DeviceTypeCatalog.displayName(for: connection.deviceType))
                                Image(systemName: "chevron.up.chevron.down")
                            }
                        }
                        .sheet(isPresented: $showsDeviceTypes) {
                            VStack(spacing: 8) {
                                Text("機器タイプを選択").font(.headline)
                                AccessibleTextField(title: "機器タイプを検索", text: $deviceTypeQuery, help: "機器名またはベンダー名で候補を絞り込みます。Tabで候補に移動し、Enterで選択します。", defersTabNavigation: true)
                                ScrollView {
                                    VStack(spacing: 2) {
                                        ForEach(DeviceTypeCatalog.matching(deviceTypeQuery), id: \.self) { id in
                                            HistorySelectionRow(
                                                DeviceTypeCatalog.optionLabel(for: id), isSelected: DeviceTypeCatalog.canonicalID(for: connection.deviceType) == id,
                                                action: {
                                                    connection.deviceType = id
                                                    showsDeviceTypes = false
                                                }
                                            ) {
                                                Text(DeviceTypeCatalog.optionLabel(for: id))
                                            }
                                        }
                                        if DeviceTypeCatalog.matching(deviceTypeQuery).isEmpty {
                                            Text("一致する機器タイプがありません")
                                                .foregroundStyle(.secondary).padding()
                                                .keyboardReadable("検索結果", text: "一致する機器タイプがありません")
                                        }
                                    }
                                }
                                HStack {
                                    Spacer()
                                    AccessibleButton("機器タイプの選択をキャンセル") { showsDeviceTypes = false }
                                        .accessibleCancelAction()
                                }
                            }
                            .padding(12).frame(width: 360, height: 380)
                            .background(KeyboardNavigationScope())
                        }
                    }

                    VStack(alignment: .leading, spacing: 14) {
                        Text("資格情報 (Keychain)").font(.headline).accessibilityAddTraits(.isHeader)
                        AccessibleTextField(title: "パスワード", text: $password, help: "接続時に使用するパスワード。入力内容は保護され、Keychainに保存されます。" + (connection.hasPassword ? " 登録済み。空欄で保存すると現在のパスワードを保持します。" : " 未登録。省略可能です。"), isSecure: true, placeholder: connection.hasPassword ? "*****" : "")
                        if connection.hasPassword {
                            Text("登録済み（変更する場合のみ入力）").font(.system(size: 12)).foregroundStyle(.secondary)
                        }
                        AccessibleTextField(title: "Enable パスワード", text: $enablePassword, help: "特権モードで使用するパスワード。入力内容は保護され、Keychainに保存されます。" + (connection.hasEnablePassword ? " 登録済み。空欄で保存すると現在のEnableパスワードを保持します。" : " 未登録。省略可能です。"), isSecure: true, placeholder: connection.hasEnablePassword ? "*****" : "")
                        if connection.hasEnablePassword {
                            Text("登録済み（変更する場合のみ入力）").font(.system(size: 12)).foregroundStyle(.secondary)
                        }
                        Text("パスワードは macOS Keychain に暗号化されて安全に保管されます。平文ファイルには保存されません。")
                            .font(.system(size: 12)).foregroundStyle(.secondary)
                            .keyboardReadable("資格情報の保存について", text: "パスワードはmacOS Keychainに暗号化して保存されます。")
                    }
                }.frame(maxWidth: .infinity, alignment: .leading).padding(2)
            }
            if let validationError = connection.validationError {
                Text(validationError).font(.system(size: 13)).foregroundStyle(.red)
                    .keyboardReadable("入力エラー", text: validationError)
            }
            if isTestingConnection {
                HStack(spacing: 8) {
                    ProgressView().controlSize(.small)
                    Text("ログインを確認しています...")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                        .keyboardReadable("接続テスト状態", text: "ログインを確認しています")
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .background(Color(nsColor: .controlBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
            } else if let result = testResult {
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: result.succeeded ? "checkmark.circle.fill" : (result.cancelled ? "minus.circle.fill" : "xmark.circle.fill"))
                        .foregroundStyle(result.succeeded ? Color.green : (result.cancelled ? Color.secondary : Color.red))
                        .padding(.top, 1)
                    Text(result.message)
                        .font(.system(size: 12))
                        .foregroundStyle(result.succeeded ? Color.primary : (result.cancelled ? Color.secondary : Color.red))
                        .fixedSize(horizontal: false, vertical: true)
                        .keyboardReadable("接続テスト結果", text: result.message)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .background(
                    (result.succeeded ? Color.green : (result.cancelled ? Color.secondary : Color.red)).opacity(0.08),
                    in: RoundedRectangle(cornerRadius: 6)
                )
            }
            HStack {
                AccessibleButton("テスト接続") {
                    startConnectionTest()
                }
                .disabled(connection.validationError != nil || isTestingConnection)
                .help("現在の入力内容と登録済みの資格情報を使って、機器へのログインを確認します。")
                if isTestingConnection {
                    AccessibleButton("中止") {
                        cancelConnectionTest()
                    }
                    .help("実行中の接続テストを中止します。")
                }
                Spacer()
                AccessibleButton("キャンセル") {
                    cancelConnectionTest()
                    dismiss()
                }.accessibleCancelAction()
                AccessibleButton("保存") {
                    cancelConnectionTest()
                    var toSave = connection
                    toSave.connectionType = selectedProtocol
                    guard toSave.validationError == nil else { return }
                    onSave(toSave, password.isEmpty ? nil : password, enablePassword.isEmpty ? nil : enablePassword)
                    dismiss()
                }
                .accessibleDefaultAction()
                .disabled(connection.validationError != nil)
            }
        }.padding(18).frame(width: 480, height: 620)
        .background(KeyboardNavigationScope())
        .onChange(of: connection) { _ in
            if !isTestingConnection { testResult = nil }
        }
        .onChange(of: password) { _ in
            if !isTestingConnection { testResult = nil }
        }
        .onChange(of: enablePassword) { _ in
            if !isTestingConnection { testResult = nil }
        }
        .onDisappear {
            cancelConnectionTest()
        }
    }
    private func startConnectionTest() {
        var toTest = connection
        toTest.connectionType = selectedProtocol
        guard toTest.validationError == nil, !isTestingConnection else { return }
        let pwd = password.isEmpty ? nil : password
        let enPwd = enablePassword.isEmpty ? nil : enablePassword
        let runID = UUID()
        testRunID = runID
        testResult = nil
        isTestingConnection = true
        activeTestTaskID = nil
        testTask = Task { @MainActor in
            let result = await onTestConnection(toTest, pwd, enPwd) { taskID in
                Task { @MainActor in
                    guard testRunID == runID else {
                        NativeConnections.cancelTest(taskID: taskID)
                        return
                    }
                    activeTestTaskID = taskID
                }
            }
            guard testRunID == runID else { return }
            isTestingConnection = false
            activeTestTaskID = nil
            testTask = nil
            testResult = result
        }
    }
    private func cancelConnectionTest() {
        guard isTestingConnection || activeTestTaskID != nil || testTask != nil else { return }
        testRunID = UUID()
        if let taskID = activeTestTaskID {
            NativeConnections.cancelTest(taskID: taskID)
        }
        testTask?.cancel()
        testTask = nil
        activeTestTaskID = nil
        isTestingConnection = false
    }
    private func inputHelp(_ description: String, field: String) -> String {
        guard let error = connection.validationError, error.hasPrefix(field) else { return description }
        return description + " 入力エラー: " + error
    }

}

private struct ConnectionProtocolTabBox<Content: View>: View {
    @Environment(\.colorScheme) private var colorScheme
    let options: [String]
    @Binding var selection: String
    @ViewBuilder let content: () -> Content

    var body: some View {
        ZStack(alignment: .top) {
            content()
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 14)
                .padding(.top, 22)
                .padding(.bottom, 14)
                .background(
                    colorScheme == .dark
                        ? Color.white.opacity(0.04)
                        : Color(nsColor: .controlBackgroundColor).opacity(0.45),
                    in: RoundedRectangle(cornerRadius: 6)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 6)
                        .stroke(Color(nsColor: .separatorColor).opacity(colorScheme == .dark ? 0.65 : 0.75), lineWidth: 1)
                )
                .padding(.top, 13)

            HStack(spacing: 1) {
                ForEach(options, id: \.self) { option in
                    let isSelected = selection == option
                    AccessibleButton(option, value: isSelected ? "選択中" : "未選択") {
                        selection = option
                    } label: {
                        Text(option)
                            .font(.system(size: 12, weight: isSelected ? .semibold : .regular))
                            .foregroundStyle(isSelected ? Color.primary : Color.secondary)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 4)
                            .frame(minHeight: 22)
                            .background(
                                isSelected
                                    ? (colorScheme == .dark ? Color.white.opacity(0.22) : Color.white)
                                    : Color.clear,
                                in: RoundedRectangle(cornerRadius: 5)
                            )
                            .shadow(color: isSelected && colorScheme == .light ? Color.black.opacity(0.10) : .clear, radius: 1, y: 0.5)
                            .contentShape(RoundedRectangle(cornerRadius: 5))
                    }
                    .accessibleButtonStyle(.plain)
                    .accessibleButtonHoverHighlight(cornerRadius: 5)
                    .help("接続方式: \(option)")
                    .accessibilityLabel(option)
                }
            }
            .padding(2)
            .background(
                colorScheme == .dark
                    ? Color(nsColor: .windowBackgroundColor)
                    : Color(nsColor: .controlBackgroundColor),
                in: RoundedRectangle(cornerRadius: 6)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 6)
                    .stroke(Color(nsColor: .separatorColor).opacity(colorScheme == .dark ? 0.65 : 0.75), lineWidth: 0.8)
            )
        }
    }
}
