import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_GRAPH_DB_PATH"]?.contains("mikomai-test-") == true))
struct ModelRuntimeTests {
    @Test func typedConfigurationValidatesFailuresAndLoadsConfiguredModel() async throws {
        // Use the app's persistent service owner for this UI runtime integration.
        let settings = DesktopSettings()
        let status = try await NativeModel.configure(NativeModel.configuration(settings: settings))
        #expect(status.backend == .llamacpp)
        #expect(status.readiness == .notLoaded)
        #expect(status.modelPath == nil)
        #expect(NativeModel.displayStatus(status) == "モデル未ロード")
        var invalid = settings
        invalid.temperature = .infinity
        do {
            _ = try await NativeModel.configure(NativeModel.configuration(settings: invalid))
            Issue.record("invalid inference value was accepted")
        } catch let AppError.Failure(code, _, _) { #expect(code == .invalidInput) }
        do {
            _ = try await NativeModel.configure(NativeModel.configuration(settings: settings, loadPath: "/nonexistent/mikomai-swift-model.gguf"))
            Issue.record("missing model was accepted")
        } catch { #expect(NativeModel.errorMessage(error).contains("does not exist")) }
        #expect(try NativeModel.status().readiness == .notLoaded)
        if let path = ProcessInfo.processInfo.environment["MIKOMAI_TEST_GGUF"] {
            let loaded = try await NativeModel.configure(NativeModel.configuration(settings: settings, loadPath: path))
            #expect(loaded.readiness == .available)
            #expect(loaded.modelPath == path)
            #expect(NativeModel.displayStatus(loaded).contains(URL(fileURLWithPath: path).lastPathComponent))
            print("PASS typed model configuration loaded real GGUF: \(path)")
        }
    }
}
