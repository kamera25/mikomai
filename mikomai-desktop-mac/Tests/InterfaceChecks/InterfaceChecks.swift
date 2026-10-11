import MikomaiDesktopCore
import MikomaiBindings

// Explicit opt-in read against a saved target. Isolated graph/events, no settings writes.
@main struct InterfaceCheck {
    static func main() async throws {
        let sourceService = MikomaiService()
        guard case let .connections(records) = try sourceService.query(query: .loadConnections) else {
            fatalError("connection query returned a different result")
        }
        let target = ProcessInfo.processInfo.environment["MIKOMAI_INTERFACE_CHECK_TARGET"]!
        let interface = ProcessInfo.processInfo.environment["MIKOMAI_INTERFACE_CHECK_LAN"] ?? "LAN1"
        let connections = try records.map { try SavedConnection(record: $0) }
        guard let connection = connections.first(where: { $0.name == target }) else {
            fatalError("saved target not found")
        }
        let root = URL(fileURLWithPath: ProcessInfo.processInfo.environment["MIKOMAI_EXECUTION_CHECK_DIR"]!)
        setenv("MIKOMAI_DATA_DIR", root.appendingPathComponent("data").path, 1)
        setenv("MIKOMAI_GRAPH_DB_PATH", root.appendingPathComponent("graph").path, 1)
        try NativeConnections.save([connection])
        let prompt = ProcessInfo.processInfo.environment["MIKOMAI_INTERFACE_CHECK_PROMPT"] ?? "\(target)の\(interface)がupしているか確認して"
        var settings = DesktopSettings()
        if let backend = ProcessInfo.processInfo.environment["MIKOMAI_INTERFACE_CHECK_BACKEND"] {
            precondition(backend == "apple" || backend == "llamacpp", "unknown backend")
            settings.llmBackend = backend == "apple" ? .apple : .llamacpp
        }
        let model = ProcessInfo.processInfo.environment["MIKOMAI_INTERFACE_CHECK_MODEL"]
        _ = try await NativeModel.configure(NativeModel.configuration(settings: settings, loadPath: model))
        let answer = DesktopModel.askRustStreaming(prompt, history: [], documents: "", knowledge: root.path,
            attachments: [], connections: [connection],
            onOperationPlan: { _ in fatalError("read-only check must not propose changes") },
            onDebug: { print($0); fflush(stdout) }, onToolResult: { _ in }, onChunk: { _, _ in })
        precondition(!answer.contains("エラー:"), answer)
        precondition(answer.contains("upです") || answer.contains("downです") || answer.contains("確認不能") || answer.contains("確認できませんでした"), answer)
        print(answer)
    }
}
