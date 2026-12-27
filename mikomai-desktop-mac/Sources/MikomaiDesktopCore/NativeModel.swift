import Foundation
import MikomaiBindings

public enum NativeModel {
    public static func configuration(settings: DesktopSettings, loadPath: String? = nil) throws -> ModelConfiguration {
        guard let context = UInt32(exactly: settings.nCtx), let output = UInt32(exactly: settings.maxGen) else {
            throw AppError.Failure(code: .invalidInput, retryable: false, userMessage: "推論トークン数が不正です。")
        }
        let projector = settings.mmprojPath.flatMap { $0.isEmpty ? nil : $0 }
        let mtpPath = settings.mtpModelPath.flatMap { $0.isEmpty ? nil : $0 }
        return ModelConfiguration(backend: settings.llmBackend == .apple ? .apple : .llamacpp,
            modelPath: loadPath, temperature: Float(settings.temperature),
            repetitionPenalty: Float(settings.repetitionPenalty), contextTokens: context,
            maxOutputTokens: output, visionEnabled: settings.visionEnabled, projectorPath: projector,
            mtpEnabled: settings.mtpEnabled, mtpModelPath: mtpPath)
    }
    public static func status(service: any MikomaiServiceProtocol = desktopService) throws -> ModelStatusRecord {
        guard case let .modelStatus(status) = try service.query(query: .modelStatus) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Model query returned a different result")
        }
        return status
    }
    public static func submit(_ configuration: ModelConfiguration, service: any MikomaiServiceProtocol = desktopService) throws -> String {
        try service.submit(command: .configureModel(configuration: configuration))
    }
    public static func configure(_ configuration: ModelConfiguration, service: any MikomaiServiceProtocol = desktopService, onTaskID: (@Sendable (String) -> Void)? = nil) async throws -> ModelStatusRecord {
        let taskId = try submit(configuration, service: service)
        onTaskID?(taskId)
        return try await wait(taskId: taskId, service: service)
    }
    public static func wait(taskId: String, service: any MikomaiServiceProtocol = desktopService) async throws -> ModelStatusRecord {
        while true {
            let snapshot = try service.taskSnapshot(taskId: taskId)
            switch snapshot.state {
            case .completed: return try status(service: service)
            case .failed: throw AppError.Failure(code: .internal, retryable: false, userMessage: snapshot.result)
            case .cancelled: throw AppError.Failure(code: .cancelled, retryable: false, userMessage: "モデル設定が中止されました。")
            case .unknown: throw AppError.Failure(code: .unknown, retryable: false, userMessage: "モデル設定の結果を確認できませんでした。")
            default:
                do { try await Task.sleep(nanoseconds: 5_000_000) }
                catch { try? service.cancel(taskId: taskId); throw error }
            }
        }
    }
    public static func errorMessage(_ error: Error) -> String {
        if case let AppError.Failure(_, _, userMessage) = error { return userMessage }
        return error.localizedDescription
    }
    public static func displayStatus(_ status: ModelStatusRecord) -> String {
        switch status.readiness {
        case .available:
            return status.backend == .apple ? "利用可能: AFM 3 Core" : "読み込み済み: \(status.modelPath.map { URL(fileURLWithPath: $0).lastPathComponent } ?? "")"
        case .notLoaded: return "モデル未ロード"
        case .unavailable, .unknown: return status.reason ?? "モデルの利用可否を確認できませんでした。"
        }
    }
}
