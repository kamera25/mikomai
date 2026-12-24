import SwiftUI
import AppKit
import Foundation
import MikomaiBindings
import Darwin
import MikomaiDesktopCore
import UniformTypeIdentifiers

// MARK: - Enums & Models

enum Workspace: String, CaseIterable, Identifiable {
    case chat = "チャット"
    case connections = "機器情報一覧"
    case agentHistory = "エージェント履歴"
    case monitoring = "タスク"
    case settings = "設定"

    var id: String { rawValue }
    var icon: String {
        switch self {
        case .chat: "bubble.left.and.bubble.right"
        case .connections: "point.3.connected.trianglepath.dotted"
        case .agentHistory: "clock.arrow.circlepath"
        case .monitoring: "checklist"
        case .settings: "gearshape"
        }
    }
}

// MARK: - Native Settings Model

typealias AppSettings = DesktopSettings

// MARK: - Model Presets

let PRESET_MODELS = ModelPresetCatalog.presets

// MARK: - Hugging Face Hub Helper

enum HuggingFaceHub {
    static var cacheDirectory: URL {
        if let env = ProcessInfo.processInfo.environment["HF_HUB_CACHE"], !env.isEmpty {
            return URL(fileURLWithPath: env)
        }
        if let envHome = ProcessInfo.processInfo.environment["HF_HOME"], !envHome.isEmpty {
            return URL(fileURLWithPath: envHome).appendingPathComponent("hub")
        }
        return FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent(".cache/huggingface/hub")
    }

    static func modelURL(repo: String, filename: String) -> URL {
        cacheDirectory.appendingPathComponent(repo).appendingPathComponent(filename)
    }

    static func modelExists(repo: String, filename: String) -> Bool {
        let url = modelURL(repo: repo, filename: filename)
        return FileManager.default.fileExists(atPath: url.path)
    }
}

// MARK: - Serial Port Helper

enum SerialPortDetector {
    static func listPorts() -> [String] {
        let fm = FileManager.default
        guard let files = try? fm.contentsOfDirectory(atPath: "/dev") else { return [] }
        return files
            .filter { $0.hasPrefix("cu.") || $0.hasPrefix("tty.") }
            .map { "/dev/\($0)" }
            .sorted()
    }
}

// MARK: - Native Settings Store

enum AppDataPaths {
    static let canonicalDirectoryName = "Mikomai"
    static let legacyDirectoryName = "MikomaiDesktopMac"
    private static let dataMarkers = [
        "surrealdb",
        "settings.json",
        "watches.json",
        "artifacts",
        "knowledge",
        "models",
        "agent-events",
    ]

    static func appDataDirectory(
        base: URL = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support", isDirectory: true),
        fileManager: FileManager = .default
    ) -> URL {
        let canonical = base.appendingPathComponent(canonicalDirectoryName, isDirectory: true)
        let legacy = base.appendingPathComponent(legacyDirectoryName, isDirectory: true)
        let canonicalHasData = dataMarkers.contains { marker in
            fileManager.fileExists(atPath: canonical.appendingPathComponent(marker).path)
        }
        if !canonicalHasData && fileManager.fileExists(atPath: legacy.path) {
            return legacy
        }
        return canonical
    }
}

enum SettingsManager {
    static var settingsURL: URL {
        if let path = ProcessInfo.processInfo.environment["MIKOMAI_GRAPH_DB_PATH"] { return URL(fileURLWithPath: path) }
        return AppDataPaths.appDataDirectory().appendingPathComponent("surrealdb")
    }

    static func load(service: any MikomaiServiceProtocol = desktopService) throws -> (settings: AppSettings, url: URL, source: String?) {
        let decoded: AppSettings? = try NativeSettings.load(service: service)
        return (decoded ?? AppSettings(), settingsURL, decoded == nil ? nil : "native")
    }
    static func save(_ settings: AppSettings, service: any MikomaiServiceProtocol = desktopService) throws {
        try NativeSettings.save(settings, service: service)
    }

}

// MARK: - Chat & Saved Connections Models

struct NativeOperationPlan: Identifiable {
    let id: String
    let planHash: String
    let status: OperationStatus
    let toolId: String
    let rationale: String
    var target: String?
    let args: NativeOperationPlanArgs
}

struct NativeOperationPlanArgs: Decodable {
    let commands: [String]?
    let deviceSnapshot: NativeDeviceSnapshot
}

struct NativeDeviceSnapshot: Codable, Equatable {
    let id: String
    let name: String
    let host: String
    let username: String
    let deviceType: String
    let connectionType: String
    let port: String
    let credentialsFingerprint: String

}

struct NetworkOperationOutput: Sendable {
    let success: Bool
    let stdout: String
    let stderr: String
    var command: String? = nil
    var exitCode: Int32? = nil
}


extension NativeOperationPlan {
    init?(request: ApprovalRequest) {
        self.init(record: OperationPlanRecord(id: request.id, planHash: request.planHash, toolId: request.toolId, target: request.target, rationale: request.rationale, status: request.status, operationClass: .change, args: request.args))
    }
    init?(record: OperationPlanRecord) {
        let fields = record.args.objectFields
        let device = fields["deviceSnapshot"]?.objectFields ?? [:]
        guard let deviceID = device["id"]?.stringValue,
              let name = device["name"]?.stringValue,
              let host = device["host"]?.stringValue,
              let username = device["username"]?.stringValue,
              let deviceType = device["deviceType"]?.stringValue,
              let connectionType = device["connectionType"]?.stringValue,
              let port = device["port"]?.stringValue,
              let fingerprint = device["credentialsFingerprint"]?.stringValue else { return nil }
        self.init(id: record.id, planHash: record.planHash, status: record.status, toolId: record.toolId, rationale: record.rationale, target: record.target, args: NativeOperationPlanArgs(commands: fields["commands"]?.stringItems, deviceSnapshot: NativeDeviceSnapshot(id: deviceID, name: name, host: host, username: username, deviceType: deviceType, connectionType: connectionType, port: port, credentialsFingerprint: fingerprint)))
    }
}
