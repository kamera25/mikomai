import Foundation
import MikomaiBindings

public struct ChatMessage: Identifiable, Codable, Equatable {
    public enum Role: String, Codable { case user, assistant }

    public var id: UUID
    public var role: Role
    public var text: String
    public var agentGoal: String?
    public var agentProgress: [AgentProgressEntry]?
    public var attachments: [String]
    public var probeResults: [AgentToolResult]?

    public var hasProbeResults: Bool { !(probeResults ?? []).isEmpty }
    public var displayedProbeResults: [AgentToolResult] {
        var seen = Set<String>()
        return (probeResults ?? []).reversed().filter {
            seen.insert($0.probeDisplayName ?? $0.tool).inserted
        }.reversed()
    }

    public var conversationText: String {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let plannerErrors = ["エラー: action Observe requires a tool or target", "エラー: action Verify requires a tool or target", "エラー: planner omitted a read-only tool"]
        if plannerErrors.contains(trimmed),
           let summary = (probeResults ?? []).reversed().compactMap({ ProbeResultPresentation.pingStatisticsSummary($0) }).first {
            return summary
        }
        if hasProbeResults,
           ProbeResultPresentation.legacyResult(from: text, messageID: id) != nil
            || (probeResults ?? []).contains(where: {
                $0.output.trimmingCharacters(in: .whitespacesAndNewlines) == trimmed
            }) {
            return ""
        }
        return text
    }

    public init(id: UUID = UUID(), role: Role, text: String, attachments: [String] = []) {
        self.id = id
        self.role = role
        self.text = text
        self.attachments = attachments
    }

    private enum CodingKeys: String, CodingKey { case id, role, text, attachments, agentGoal, agentProgress, probeResults }

    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        id = try values.decodeIfPresent(UUID.self, forKey: .id) ?? UUID()
        role = try values.decode(Role.self, forKey: .role)
        text = try values.decode(String.self, forKey: .text)
        agentGoal = try values.decodeIfPresent(String.self, forKey: .agentGoal)
        agentProgress = try values.decodeIfPresent([AgentProgressEntry].self, forKey: .agentProgress)
        attachments = try values.decodeIfPresent([String].self, forKey: .attachments) ?? []
        probeResults = try values.decodeIfPresent([AgentToolResult].self, forKey: .probeResults)
        if role == .assistant, probeResults == nil,
           let legacy = ProbeResultPresentation.legacyResult(from: text, messageID: id) {
            probeResults = [legacy]
        }
    }
}

public enum GreetingPresentation {
    public static func isGreeting(_ text: String) -> Bool {
        let normalized = text.trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased()
            .trimmingCharacters(in: CharacterSet(charactersIn: "!！?？。、,. "))
        return ["こんにちは", "こんばんは", "おはよう", "おはようございます", "やあ", "hello", "hi", "hey"].contains(normalized)
    }
}

public struct ChatSession: Identifiable, Codable, Equatable {
    public var id: UUID
    public var title: String
    public var messages: [ChatMessage]
    public var updatedAt: Date

    public init(id: UUID = UUID(), title: String, messages: [ChatMessage] = [], updatedAt: Date = Date()) {
        self.id = id
        self.title = title
        self.messages = messages
        self.updatedAt = updatedAt
    }
}

public struct ChatSessionState: Equatable, Codable {
    public var sessions: [ChatSession]
    public var activeSessionID: UUID?
    public init(sessions: [ChatSession] = [], activeSessionID: UUID? = nil) {
        self.sessions = sessions
        self.activeSessionID = activeSessionID
        apply(.normalize)
    }
    private mutating func apply(_ edit: SessionEdit) {
        guard case let .sessions(record) = NativeQueries.request(.editSessions(state: nativeRecord, edit: edit, now: Date().timeIntervalSinceReferenceDate)), let record else { NativeQueries.unexpected() }
        do { self = try Self(record: record) }
        catch { preconditionFailure("Session policy changed ID: \(error)") }
    }
    @discardableResult public mutating func create(title: String = "新しい会話") -> ChatSession {
        apply(.create(title: title))
        return sessions[0]
    }
    public mutating func select(_ id: UUID) { apply(.select(id: id.uuidString)) }
    public mutating func delete(_ id: UUID) { apply(.delete(id: id.uuidString)) }
    public mutating func rename(_ id: UUID, to title: String) { apply(.rename(id: id.uuidString, title: title)) }

}

public struct PendingAttachment: Identifiable, Equatable {
    public let id: UUID
    public let name: String
    public let text: String
    public let imageData: Data?
    public let fileData: Data?
    public let mimeType: String?
    public var byteCount: Int { imageData?.count ?? fileData?.count ?? text.utf8.count }

    public init(id: UUID = UUID(), name: String, text: String, imageData: Data? = nil, fileData: Data? = nil, mimeType: String? = nil) {
        self.id = id
        self.name = name
        self.text = text
        self.imageData = imageData
        self.fileData = fileData
        self.mimeType = mimeType
    }
}

public enum ChatSubmissionPolicy {
    public static func normalizedPrompt(_ prompt: String) -> String {
        prompt.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    public static func hasContent(prompt: String, attachmentCount: Int) -> Bool {
        !normalizedPrompt(prompt).isEmpty || attachmentCount > 0
    }

    public static func shouldSubmit(prompt: String, attachmentCount: Int, isWorking: Bool) -> Bool {
        hasContent(prompt: prompt, attachmentCount: attachmentCount)
    }

    public static func canStop(isWorking: Bool, isCancelling: Bool) -> Bool {
        isWorking && !isCancelling
    }
}

public struct ChatSuggestionVisibilityState: Equatable {
    public private(set) var isVisible = false

    public init() {}

    public mutating func updateForInput(hasMentionQuery: Bool, candidateCount: Int) {
        isVisible = hasMentionQuery && candidateCount > 0
    }

    public mutating func updateCandidates(count: Int) {
        if count == 0 { isVisible = false }
    }

    public mutating func dismissForEscape() {
        isVisible = false
    }
}

public enum AttachmentReadError: LocalizedError, Equatable {
    case unsupportedType
    case duplicate
    case tooLarge
    case totalTooLarge
    case invalidEncoding
    case containsNull

    public var errorDescription: String? {
        switch self {
        case .unsupportedType: "この形式のファイルは添付できません。"
        case .duplicate: "同じ名前のファイルは添付済みです。"
        case .tooLarge: "ファイルは64 KiB以下にしてください。"
        case .totalTooLarge: "添付ファイルの合計は128 KiB以下にしてください。"
        case .invalidEncoding: "UTF-8テキストではありません。"
        case .containsNull: "NUL文字を含むファイルは添付できません。"
        }
    }
}

public enum TextAttachmentPolicy {
    public static let maxFileBytes = 64 * 1024
    public static let maxTotalBytes = 128 * 1024
    private static let supportedExtensions: Set<String> = ["txt", "md", "csv", "json", "yaml", "yml", "xml", "log"]

    public static func prepare(
        name: String,
        data: Data,
        existingNames: Set<String> = [],
        currentTotalBytes: Int = 0
    ) throws -> PendingAttachment {
        guard supportedExtensions.contains(URL(fileURLWithPath: name).pathExtension.lowercased()) else {
            throw AttachmentReadError.unsupportedType
        }
        guard !existingNames.contains(name) else { throw AttachmentReadError.duplicate }
        guard data.count <= maxFileBytes else { throw AttachmentReadError.tooLarge }
        guard currentTotalBytes + data.count <= maxTotalBytes else { throw AttachmentReadError.totalTooLarge }
        guard let text = String(data: data, encoding: .utf8) else { throw AttachmentReadError.invalidEncoding }
        guard !text.unicodeScalars.contains(where: { $0.value == 0 }) else { throw AttachmentReadError.containsNull }
        return PendingAttachment(name: name, text: text)
    }
}

public enum AttachmentMediaPolicy {
    private static let imageExtensions: Set<String> = [
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "heic", "heif", "tiff"
    ]

    public static func isImagePath(_ path: String) -> Bool {
        imageExtensions.contains(URL(fileURLWithPath: path).pathExtension.lowercased())
    }

    public static func isImageFile(name: String, mediaType: String?) -> Bool {
        mediaType?.hasPrefix("image/") == true || isImagePath(name)
    }
}

public struct SavedSnmpConfig: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var version: String
    public var port: String
    public var securityLevel: String
    public var username: String
    public var authProtocol: String
    public var privProtocol: String
    public var contextName: String
    public var hasCommunity: Bool
    public var hasAuthPassphrase: Bool
    public var hasPrivPassphrase: Bool

    public init(
        enabled: Bool = false,
        version: String = "v2c",
        port: String = "161",
        securityLevel: String = "authPriv",
        username: String = "",
        authProtocol: String = "SHA256",
        privProtocol: String = "AES128",
        contextName: String = "",
        hasCommunity: Bool = false,
        hasAuthPassphrase: Bool = false,
        hasPrivPassphrase: Bool = false
    ) {
        self.enabled = enabled
        self.version = version
        self.port = port
        self.securityLevel = securityLevel
        self.username = username
        self.authProtocol = authProtocol
        self.privProtocol = privProtocol
        self.contextName = contextName
        self.hasCommunity = hasCommunity
        self.hasAuthPassphrase = hasAuthPassphrase
        self.hasPrivPassphrase = hasPrivPassphrase
    }

    var nativeRecord: SnmpConfig {
        SnmpConfig(
            enabled: enabled,
            version: version,
            port: port,
            securityLevel: securityLevel,
            username: username,
            authProtocol: authProtocol,
            privProtocol: privProtocol,
            contextName: contextName,
            hasCommunity: hasCommunity,
            hasAuthPassphrase: hasAuthPassphrase,
            hasPrivPassphrase: hasPrivPassphrase
        )
    }

    public init(record: SnmpConfig) {
        self.init(
            enabled: record.enabled,
            version: record.version,
            port: record.port,
            securityLevel: record.securityLevel,
            username: record.username,
            authProtocol: record.authProtocol,
            privProtocol: record.privProtocol,
            contextName: record.contextName,
            hasCommunity: record.hasCommunity,
            hasAuthPassphrase: record.hasAuthPassphrase,
            hasPrivPassphrase: record.hasPrivPassphrase
        )
    }
}

public struct SavedConnection: Identifiable, Codable, Equatable, Sendable {
    public var id: UUID
    public var sourceID: String?
    public var name: String
    public var host: String
    public var port: String
    public var connectionType: String?
    public var username: String
    public var deviceType: String
    public var hasPassword: Bool
    public var hasEnablePassword: Bool
    public var snmp: SavedSnmpConfig?
    public var snmpPrompted: Bool

    public init(
        id: UUID = UUID(), sourceID: String? = nil, name: String, host: String, port: String = "22",
        connectionType: String? = "SSH", username: String = "", deviceType: String = "cisco_ios", hasPassword: Bool = false,
        hasEnablePassword: Bool = false, snmp: SavedSnmpConfig? = nil, snmpPrompted: Bool = false
    ) {
        self.id = id
        self.sourceID = sourceID
        self.name = name
        self.host = host
        self.port = port
        self.connectionType = connectionType
        self.username = username
        self.deviceType = deviceType
        self.hasPassword = hasPassword
        self.hasEnablePassword = hasEnablePassword
        self.snmp = snmp
        self.snmpPrompted = snmpPrompted
    }

    var nativeRecord: ConnectionRecord {
        ConnectionRecord(id: id.uuidString, sourceId: sourceID, name: name, host: host, port: port,
            connectionType: connectionType, username: username, deviceType: deviceType,
            hasPassword: hasPassword, hasEnablePassword: hasEnablePassword,
            snmp: snmp?.nativeRecord, snmpPrompted: snmpPrompted)
    }
    public init(record: ConnectionRecord) throws {
        guard let id = UUID(uuidString: record.id) else {
            throw AppError.Failure(code: .storage, retryable: false, userMessage: "保存された接続のIDが不正です。")
        }
        self.init(id: id, sourceID: record.sourceId, name: record.name, host: record.host,
            port: record.port, connectionType: record.connectionType, username: record.username,
            deviceType: record.deviceType, hasPassword: record.hasPassword, hasEnablePassword: record.hasEnablePassword,
            snmp: record.snmp.map(SavedSnmpConfig.init(record:)), snmpPrompted: record.snmpPrompted)
    }
    static func policyRecord(_ record: ConnectionRecord) -> SavedConnection {
        do { return try SavedConnection(record: record) }
        catch { preconditionFailure("Connection policy changed ID: \(error)") }
    }
    private func policy(base: String = "") -> ConnectionPolicy {
        guard case let .connectionPolicy(policy) = NativeQueries.request(.connectionPolicy(connection: nativeRecord, base: base)) else { NativeQueries.unexpected() }
        return policy
    }
    public var validationError: String? { policy().issue?.message }
    public var defaultPort: String { policy().defaultPort }
    public var effectivePort: String { policy().effectivePort }
    public mutating func selectConnectionType(_ type: String) {
        guard case let .connection(record) = NativeQueries.request(.selectConnectionType(connection: nativeRecord, kind: type)) else { NativeQueries.unexpected() }
        self = Self.policyRecord(record)
    }
    public func transportDeviceType(_ base: String) -> String { policy(base: base).driver }

}

public struct HostSuggestion: Equatable, Identifiable, Sendable {
    public var hostname: String
    public var ip: String
    public var id: String { "\(hostname)\u{0}\(ip)" }

    public init(hostname: String, ip: String) {
        self.hostname = hostname
        self.ip = ip
    }
}

public struct HostSuggestionLabels: Equatable {
    public var localhost: String
    public var pastIps: String

    public init(localhost: String, pastIps: String) {
        self.localhost = localhost
        self.pastIps = pastIps
    }
}

public enum HostSuggestionPolicy {
    public static func find(
        query: String,
        availableHosts: [HostSuggestion],
        recentIPs: [String],
        labels: HostSuggestionLabels
    ) -> [HostSuggestion] {
        let loweredQuery = query.lowercased()
        var suggestions: [HostSuggestion] = []
        var seenIPs = Set<String>()

        if query.isEmpty || "localhost".contains(loweredQuery) || labels.localhost.contains(query) {
            suggestions.append(HostSuggestion(hostname: "localhost", ip: labels.localhost))
            seenIPs.formUnion(["127.0.0.1", "localhost"])
        }

        for host in availableHosts {
            if host.hostname != "localhost",
               (query.isEmpty || host.hostname.lowercased().contains(loweredQuery) || host.ip.contains(query)) {
                suggestions.append(host)
            }
            seenIPs.insert(host.ip)
        }

        for ip in recentIPs where (query.isEmpty || ip.lowercased().contains(loweredQuery) || labels.pastIps.contains(query)) && !seenIPs.contains(ip) {
            suggestions.append(HostSuggestion(hostname: ip, ip: labels.pastIps))
            seenIPs.insert(ip)
        }
        return suggestions
    }

    public static func updateRecentHosts(_ hosts: [String], current: [String], limit: Int = 10) -> [String] {
        guard !hosts.isEmpty else { return current }
        var seen = Set<String>()
        return (hosts + current).filter { seen.insert($0).inserted }.prefix(max(0, limit)).map { $0 }
    }
}

public enum ConnectionInventoryPolicy {
    public static func saving(_ connection: SavedConnection, into connections: [SavedConnection]) -> [SavedConnection] {
        guard connection.validationError == nil else { return connections }
        guard case let .connections(records) = NativeQueries.request(.saveConnectionInList(connection: connection.nativeRecord, connections: connections.map(\.nativeRecord))) else { NativeQueries.unexpected() }
        return records.map(SavedConnection.policyRecord)
    }

    public static func removing(_ id: UUID, from connections: [SavedConnection]) -> [SavedConnection] {
        guard case let .connections(records) = NativeQueries.request(.removeConnectionFromList(id: id.uuidString, connections: connections.map(\.nativeRecord))) else { NativeQueries.unexpected() }
        return records.map(SavedConnection.policyRecord)
    }
}

public enum ConnectionCredentialPolicy {
    public static func applying(
        password: String?,
        enablePassword: String?,
        to connection: SavedConnection
    ) -> SavedConnection {
        guard case let .connection(record) = NativeQueries.request(.applyCredentialFlags(connection: connection.nativeRecord,
            passwordPresent: password.map { !$0.isEmpty }, enablePresent: enablePassword.map { !$0.isEmpty })) else { NativeQueries.unexpected() }
        return SavedConnection.policyRecord(record)
    }
}

public enum ImageAttachmentError: LocalizedError {
    case disabled, invalidImage, tooLarge, tooMany, totalTooLarge
    public var errorDescription: String? {
        switch self {
        case .disabled: "画像を添付するには設定でVisionを有効にし、対応するmmprojを指定してください。"
        case .invalidImage: "PNGまたはJPEGの画像を選択してください。"
        case .tooLarge: "画像は1ファイル8 MiB以下にしてください。"
        case .tooMany: "画像は4ファイル以下にしてください。"
        case .totalTooLarge: "画像の合計は16 MiB以下にしてください。"
        }
    }
}
public enum ImageAttachmentPolicy {
    public static let maxFileBytes = 8 * 1024 * 1024
    public static let maxTotalBytes = 16 * 1024 * 1024
    public static func isImage(name: String) -> Bool { ["png", "jpg", "jpeg"].contains(URL(fileURLWithPath: name).pathExtension.lowercased()) }
    public static func prepare(name: String, data: Data, existing: [PendingAttachment], visionEnabled: Bool) throws -> PendingAttachment {
        guard visionEnabled else { throw ImageAttachmentError.disabled }
        guard !existing.contains(where: { $0.name == name }) else { throw AttachmentReadError.duplicate }
        guard data.count <= maxFileBytes else { throw ImageAttachmentError.tooLarge }
        let images = existing.filter { $0.imageData != nil }
        guard images.count < 4 else { throw ImageAttachmentError.tooMany }
        guard images.reduce(0, { $0 + $1.byteCount }) + data.count <= maxTotalBytes else { throw ImageAttachmentError.totalTooLarge }
        let ext = URL(fileURLWithPath: name).pathExtension.lowercased()
        let mime: String
        if ext == "png" && data.starts(with: [0x89,0x50,0x4e,0x47,0x0d,0x0a,0x1a,0x0a]) { mime = "image/png" }
        else if ["jpg", "jpeg"].contains(ext) && data.starts(with: [0xff,0xd8]) { mime = "image/jpeg" }
        else { throw ImageAttachmentError.invalidImage }
        return PendingAttachment(name: name, text: "", imageData: data, mimeType: mime)
    }
}
public enum DocumentAttachmentPolicy {
    public static let maxFileBytes = 20 * 1024 * 1024
    public static let maxTotalBytes = 32 * 1024 * 1024
    public static let maxFiles = 4
    private static let supportedExtensions: Set<String> = ["pdf", "html", "htm"]

    public static func isDocument(name: String) -> Bool {
        supportedExtensions.contains(URL(fileURLWithPath: name).pathExtension.lowercased())
    }

    public static func prepare(name: String, data: Data, existing: [PendingAttachment]) throws -> PendingAttachment {
        guard isDocument(name: name) else { throw AttachmentReadError.unsupportedType }
        guard !existing.contains(where: { $0.name == name }) else { throw AttachmentReadError.duplicate }
        guard data.count <= maxFileBytes else { throw AttachmentReadError.tooLarge }
        let docs = existing.filter { $0.fileData != nil }
        guard docs.count < maxFiles else { throw AttachmentReadError.tooLarge }
        guard docs.reduce(0, { $0 + $1.byteCount }) + data.count <= maxTotalBytes else { throw AttachmentReadError.totalTooLarge }
        let ext = URL(fileURLWithPath: name).pathExtension.lowercased()
        let mime = ext == "pdf" ? "application/pdf" : "text/html"
        return PendingAttachment(name: name, text: "", fileData: data, mimeType: mime)
    }
}

public enum NativeAttachmentRecords {
    public static func prepare(_ attachments: [PendingAttachment]) -> [ChatAttachment] {
        attachments.map { attachment in
            if let data = attachment.imageData {
                return .image(name: attachment.name, mimeType: attachment.mimeType ?? "", data: data)
            }
            if let data = attachment.fileData {
                return .file(name: attachment.name, mimeType: attachment.mimeType ?? "application/octet-stream", data: data)
            }
            return .text(name: attachment.name, text: attachment.text)
        }
    }
}
