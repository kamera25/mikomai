import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore

// MARK: - Connection Editor with Keychain

struct ConnectionEditor: View {
    @Environment(\.dismiss) private var dismiss
    @State var connection: SavedConnection
    @State private var password = ""
    @State private var enablePassword = ""
    @State private var snmpEnabled: Bool
    @State private var snmpVersion: String
    @State private var snmpPort: String
    @State private var snmpCommunity = ""
    @State private var snmpSecurityLevel: String
    @State private var snmpUsername: String
    @State private var snmpAuthProtocol: String
    @State private var snmpAuthPassphrase = ""
    @State private var snmpPrivProtocol: String
    @State private var snmpPrivPassphrase = ""
    @State private var snmpContextName: String
    @AppStorage("mikomai.desktop.mac.autoFetchDeviceInfoOnSave") private var autoFetchDeviceInfo = true
    let onSave: (SavedConnection, String?, String?, String?, String?, String?, Bool) -> Void
    let onTestConnection: (SavedConnection, String?, String?, @escaping @Sendable (String) -> Void) async -> ConnectionTestResult
    let onCancelTest: (String) -> Void
    @State private var showsDeviceTypes = false
    @State private var deviceTypeQuery = ""
    @State private var availablePorts: [String] = []
    @State private var isTestingConnection = false
    @State private var activeTestTaskID: String?
    @State private var testTask: Task<Void, Never>?
    @State private var testResult: ConnectionTestResult?
    @State private var testRunID = UUID()
    private let globalConsolePort: String?
    private let isNewConnection: Bool

    init(
        connection: SavedConnection,
        globalConsolePort: String? = nil,
        initialSnmpCommunity: String? = nil,
        onTestConnection: @escaping (SavedConnection, String?, String?, @escaping @Sendable (String) -> Void) async -> ConnectionTestResult = { connection, password, enablePassword, onTaskID in
            await NativeConnections.test(connection, password: password, enablePassword: enablePassword, onTaskID: onTaskID)
        },
        onCancelTest: @escaping (String) -> Void = { taskID in
            NativeConnections.cancelTest(taskID: taskID)
        },
        onSave: @escaping (SavedConnection, String?, String?, String?, String?, String?, Bool) -> Void
    ) {
        self._connection = State(initialValue: connection)
        self.globalConsolePort = globalConsolePort
        self.isNewConnection = connection.name.isEmpty
        self.onTestConnection = onTestConnection
        self.onCancelTest = onCancelTest
        self.onSave = onSave
        self._password = State(initialValue: "")
        self._enablePassword = State(initialValue: "")
        let snmp = connection.snmp ?? SavedSnmpConfig()
        self._snmpEnabled = State(initialValue: snmp.enabled)
        self._snmpVersion = State(initialValue: snmp.version)
        self._snmpPort = State(initialValue: snmp.port.isEmpty ? "161" : snmp.port)
        self._snmpCommunity = State(initialValue: initialSnmpCommunity ?? "")
        self._snmpSecurityLevel = State(initialValue: snmp.securityLevel)
        self._snmpUsername = State(initialValue: snmp.username)
        self._snmpAuthProtocol = State(initialValue: snmp.authProtocol)
        self._snmpPrivProtocol = State(initialValue: snmp.privProtocol)
        self._snmpContextName = State(initialValue: snmp.contextName)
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
                                HStack(alignment: .center, spacing: 8) {
                                    AccessiblePicker(
                                        "シリアルデバイス（必須）",
                                        selection: Binding(
                                            get: { consoleSelectedPort },
                                            set: { connection.host = $0 }
                                        ),
                                        options: consolePortOptions
                                    )
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .help("接続に使用するシリアルポートを選択してください。既定ではグローバル設定のシリアル設定を使用します。")
                                    AccessibleButton("シリアルデバイス一覧を更新") {
                                        refreshAvailablePorts()
                                    } label: {
                                        Image(systemName: "arrow.clockwise")
                                    }
                                    .help("接続中のシリアルポートを再スキャンします。")
                                }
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

                    Divider()

                    VStack(alignment: .leading, spacing: 12) {
                        Toggle("SNMP 情報を登録（オプション）", isOn: $snmpEnabled)
                            .font(.headline)
                        if snmpEnabled {
                            Picker("SNMP バージョン", selection: $snmpVersion) {
                                Text("v2c").tag("v2c")
                                Text("v3").tag("v3")
                                Text("v1").tag("v1")
                            }
                            .pickerStyle(.segmented)
                            AccessibleTextField(title: "SNMP ポート", text: $snmpPort, help: "既定値は 161 です。", placeholder: "161")
                            if snmpVersion == "v3" {
                                AccessibleTextField(title: "SNMPv3 ユーザー名（必須）", text: $snmpUsername, help: "SNMPv3 USM ユーザー名。")
                                Picker("セキュリティレベル", selection: $snmpSecurityLevel) {
                                    Text("authPriv").tag("authPriv")
                                    Text("authNoPriv").tag("authNoPriv")
                                    Text("noAuthNoPriv").tag("noAuthNoPriv")
                                }
                                if snmpSecurityLevel != "noAuthNoPriv" {
                                    Picker("認証プロトコル", selection: $snmpAuthProtocol) {
                                        Text("SHA256").tag("SHA256")
                                        Text("SHA1").tag("SHA1")
                                        Text("MD5").tag("MD5")
                                    }
                                    AccessibleTextField(
                                        title: "認証パスフレーズ (Keychain)",
                                        text: $snmpAuthPassphrase,
                                        help: "SNMPv3 認証パスフレーズ。Keychain に保存されます。",
                                        isSecure: true,
                                        placeholder: connection.snmp?.hasAuthPassphrase == true ? "*****" : ""
                                    )
                                }
                                if snmpSecurityLevel == "authPriv" {
                                    Picker("暗号化プロトコル", selection: $snmpPrivProtocol) {
                                        Text("AES128").tag("AES128")
                                        Text("DES").tag("DES")
                                    }
                                    AccessibleTextField(
                                        title: "暗号化パスフレーズ (Keychain)",
                                        text: $snmpPrivPassphrase,
                                        help: "SNMPv3 暗号化パスフレーズ。Keychain に保存されます。",
                                        isSecure: true,
                                        placeholder: connection.snmp?.hasPrivPassphrase == true ? "*****" : ""
                                    )
                                }
                                AccessibleTextField(title: "コンテキスト名", text: $snmpContextName, help: "省略可能です。")
                            } else {
                                AccessibleTextField(
                                    title: "コミュニティ名 (Keychain)",
                                    text: $snmpCommunity,
                                    help: "SNMPv1/v2c コミュニティ名。Keychain に安全に保存されます。",
                                    isSecure: true,
                                    placeholder: connection.snmp?.hasCommunity == true ? "*****" : "public"
                                )
                            }
                            Text("SNMP の秘密情報（コミュニティ名 / パスフレーズ）は macOS Keychain に保存されます。")
                                .font(.system(size: 12))
                                .foregroundStyle(.secondary)
                        }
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
                Toggle("保存時に機器情報を自動取得", isOn: $autoFetchDeviceInfo)
                    .toggleStyle(.checkbox)
                    .font(.system(size: 13))
                    .help("保存時に show version を実行して機器情報を取得し、グラフ DB に登録します。ポート収容図の出力でも利用されます。")
                Spacer(minLength: 0)
            }
            .padding(.top, 2)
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
                    var snmpConfig = toSave.snmp ?? SavedSnmpConfig()
                    snmpConfig.enabled = snmpEnabled
                    snmpConfig.version = snmpVersion
                    snmpConfig.port = snmpPort.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "161" : snmpPort.trimmingCharacters(in: .whitespacesAndNewlines)
                    snmpConfig.securityLevel = snmpSecurityLevel
                    snmpConfig.username = snmpUsername.trimmingCharacters(in: .whitespacesAndNewlines)
                    snmpConfig.authProtocol = snmpAuthProtocol
                    snmpConfig.privProtocol = snmpPrivProtocol
                    snmpConfig.contextName = snmpContextName.trimmingCharacters(in: .whitespacesAndNewlines)
                    toSave.snmp = snmpEnabled ? snmpConfig : (toSave.snmp != nil ? snmpConfig : nil)
                    toSave.snmpPrompted = true
                    guard toSave.validationError == nil else { return }
                    onSave(
                        toSave,
                        password.isEmpty ? nil : password,
                        enablePassword.isEmpty ? nil : enablePassword,
                        snmpCommunity.isEmpty ? nil : snmpCommunity,
                        snmpAuthPassphrase.isEmpty ? nil : snmpAuthPassphrase,
                        snmpPrivPassphrase.isEmpty ? nil : snmpPrivPassphrase,
                        autoFetchDeviceInfo
                    )
                    dismiss()
                }
                .accessibleDefaultAction()
                .disabled(connection.validationError != nil)
            }
        }.padding(18).frame(width: 620, height: 720)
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
        .onAppear {
            refreshAvailablePorts()
        }
        .onChange(of: connection.connectionType) { _ in
            if selectedProtocol == "Console" {
                refreshAvailablePorts()
            }
        }
        .onDisappear {
            cancelConnectionTest()
        }
    }

    private var normalizedGlobalConsolePort: String? {
        guard let trimmed = globalConsolePort?.trimmingCharacters(in: .whitespacesAndNewlines), !trimmed.isEmpty else {
            return nil
        }
        return trimmed
    }

    private var consolePortOptions: [(String, String)] {
        var ports = availablePorts
        if connection.host.hasPrefix("/dev/") && !ports.contains(connection.host) {
            ports.insert(connection.host, at: 0)
        }
        let globalLabel: String
        if let global = normalizedGlobalConsolePort {
            globalLabel = "グローバル設定のシリアル設定 (\(global))"
        } else {
            globalLabel = "グローバル設定のシリアル設定（未設定）"
        }
        return [("", globalLabel)] + ports.map { ($0, $0) }
    }

    private var consoleSelectedPort: String {
        if connection.host.hasPrefix("/dev/") && consolePortOptions.contains(where: { $0.0 == connection.host }) {
            return connection.host
        }
        return ""
    }

    private var effectiveConnection: SavedConnection {
        var resolved = connection
        resolved.connectionType = selectedProtocol
        if selectedProtocol == "Console" && consoleSelectedPort.isEmpty, let global = normalizedGlobalConsolePort {
            resolved.host = global
        }
        return resolved
    }

    private func refreshAvailablePorts() {
        Task.detached(priority: .userInitiated) {
            let ports = SerialPortDetector.listPorts()
            await MainActor.run { availablePorts = ports }
        }
    }

    private func startConnectionTest() {
        let toTest = effectiveConnection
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
                        onCancelTest(taskID)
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
            onCancelTest(taskID)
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
