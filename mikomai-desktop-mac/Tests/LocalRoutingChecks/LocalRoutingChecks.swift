import Foundation
import MikomaiDesktopCore
import MikomaiBindings

private final class Capture: EventListener, @unchecked Sendable {
    private let lock = NSLock()
    private var events: [TaskEvent] = []
    func onEvent(event: TaskEvent) { lock.lock(); events.append(event); lock.unlock() }
    func received(id: String) -> [TaskEvent] { lock.lock(); defer { lock.unlock() }; return events.filter { $0.taskId == id } }
}

@main
struct LocalRoutingChecks {
    static func main() throws {
        let invalid = LocalRoutingUtility.read(scope: .destination, destination: "192.0.2.1;touch")
        precondition(!invalid.success)
        let service = MikomaiService()
        let capture = Capture()
        service.subscribe(listener: capture)
        for goal in ["localhost のデフォルトルートを教えて", "localhost のデフォルトルートはどこ？", "自機のルーティングを確認して", "localhost の8.8.8.8 のネクストホップはどこですか？"] {
            let request = ChatRequest(version: 1, message: goal, history: [], documentsDir: "/nonexistent-mikomai-routing-check", knowledgeDir: "/nonexistent-mikomai-routing-check", attachments: [], devices: [], agent: true)
            let id = try service.submit(command: .chat(request: request))
            let deadline = Date().addingTimeInterval(20)
            var snapshot = try service.taskSnapshot(taskId: id)
            while ![.completed, .failed, .cancelled, .unknown].contains(snapshot.state) && Date() < deadline {
                Thread.sleep(forTimeInterval: 0.005)
                snapshot = try service.taskSnapshot(taskId: id)
            }
            precondition(snapshot.state == .completed, snapshot.result)
            while capture.received(id: id).count < snapshot.events.count && Date() < deadline { Thread.sleep(forTimeInterval: 0.001) }
            let events = capture.received(id: id)
            precondition(events.map(\.seq) == snapshot.events.map(\.seq))
            let observations = events.compactMap { event -> String? in
                guard case let .diagnostic(record) = event.payload,
                      record.data.objectFields["event_type"]?.stringValue == "observation" else { return nil }
                return record.data.objectFields["output"]?.stringValue
            }
            precondition(observations.count == 1, "Expected one measured route observation")
            let evidence = observations[0].trimmingCharacters(in: .whitespacesAndNewlines)
            let chunks = events.compactMap { event -> String? in
                if case let .stream(text, _) = event.payload { return text }
                return nil
            }.joined()
            precondition(chunks == snapshot.result)
            precondition(!evidence.isEmpty && snapshot.result.contains(evidence))
            let expected = goal.contains("ネクストホップ") ? "自機から 8.8.8.8 への経路" : (goal.contains("デフォルト") ? "自機のデフォルトルート" : "自機のルーティングテーブル")
            precondition(snapshot.result.hasPrefix(expected))
            if goal.contains("デフォルト") { precondition(snapshot.result.contains("デフォルトゲートウェイ:") && snapshot.result.contains("使用インターフェース:")) }
            let record = try JSONSerialization.data(withJSONObject: ["query": goal, "status": 0, "text": snapshot.result], options: [.sortedKeys])
            print(String(decoding: record, as: UTF8.self))
        }
    }
}
