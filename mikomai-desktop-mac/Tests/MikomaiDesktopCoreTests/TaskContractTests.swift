import Foundation
import Testing
import MikomaiBindings
@Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["MIKOMAI_GRAPH_DB_PATH"]?.contains("mikomai-test-") == true))
struct TaskContractTests {
    final class Listener: EventListener, @unchecked Sendable {
        let lock=NSLock();var events:[TaskEvent]=[]
        func onEvent(event:TaskEvent) {lock.lock();events.append(event);lock.unlock()}
        func received(id:String)->[UInt64] {lock.lock();defer{lock.unlock()};return events.filter{$0.taskId==id}.map(\.seq)}
    }
    @Test func sameFixtureMatchesCallbacksSnapshotsAndCLIContract() throws {
        let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let fixture=try String(contentsOf:root.appendingPathComponent("contracts/fixtures/task-lifecycle.json"),encoding:.utf8)
        let expected=try JSONSerialization.jsonObject(with:Data(contentsOf:root.appendingPathComponent("contracts/fixtures/task-lifecycle.expected.json"))) as! [String:Any]
        let service=MikomaiService();let listener=Listener();service.subscribe(listener:listener)
        do {
            try service.cancel(taskId: "missing")
            Issue.record("Missing task cancellation must fail")
        } catch let AppError.Failure(code, retryable, userMessage) {
            #expect(code == .notFound)
            #expect(!retryable)
            #expect(!userMessage.isEmpty)
        }
        var chat = ChatRequest(version: 1, message: "こんにちは", history: [HistoryEntry(role: .user, text: "前の質問\n続き"), HistoryEntry(role: .assistant, text: "前の回答")], documentsDir: "", knowledgeDir: "", attachments: [.text(name: "note.md", text: "日本語メモ")], devices: [RegisteredDevice(id: "router", hostname: "router-01", ip: "192.0.2.1", deviceType: "furukawa_fitelnet")], agent: true)
        chat.attachments.append(.image(name: "fake.png", mimeType: "image/png", data: Data([1, 2, 3])))
        do {
            _ = try service.submit(command: .chat(request: chat))
            Issue.record("Invalid image bytes must fail before registering a task")
        } catch let AppError.Failure(code, retryable, _) {
            #expect(code == .invalidInput)
            #expect(!retryable)
        }
        chat.attachments = []
        let chatID = try service.submit(command: .chat(request: chat))
        let chatDeadline = Date().addingTimeInterval(10)
        var chatSnapshot = try service.query(query: .task(taskId: chatID))
        while ![.completed, .failed].contains(chatSnapshot.state) && Date() < chatDeadline {
            Thread.sleep(forTimeInterval: 0.005)
            chatSnapshot = try service.query(query: .task(taskId: chatID))
        }
        #expect(chatSnapshot.state == .completed)
        #expect(!chatSnapshot.result.isEmpty)
        let id=try service.submit(command:.contract(fixtureJson:fixture))
        let deadline=Date().addingTimeInterval(20)
        var snapshot=try service.query(query:.task(taskId:id))
        while ![.completed, .failed].contains(snapshot.state) && Date()<deadline {Thread.sleep(forTimeInterval:0.005);snapshot=try service.query(query:.task(taskId:id))}
        #expect(snapshot.state == .completed)
        #expect(snapshot.result==expected["result"] as? String)
        #expect(snapshot.events.map { $0.kind.wireValue }==expected["kinds"] as? [String])
        #expect(snapshot.events.map(\.seq)==Array(1...UInt64(snapshot.events.count)))
        #expect(snapshot.events.allSatisfy{$0.version==1 && $0.taskId==id})
        while listener.received(id:id).count<snapshot.events.count && Date()<deadline {Thread.sleep(forTimeInterval:0.001)}
        #expect(listener.received(id:id)==snapshot.events.map(\.seq))
        let independent = MikomaiService()
        do {
            try independent.cancel(taskId: id)
            Issue.record("Independent service must not own another service's task")
        } catch let AppError.Failure(code, retryable, _) {
            #expect(code == .notFound)
            #expect(!retryable)
        }
        if let path=ProcessInfo.processInfo.environment["MIKOMAI_CONTRACT_RESULT_PATH"] {
            let result:[String:Any]=["version":1,"kinds":snapshot.events.map { $0.kind.wireValue },"result":snapshot.result]
            try JSONSerialization.data(withJSONObject:result,options:[.sortedKeys]).write(to:URL(fileURLWithPath:path))
        }
    }
}
