import Foundation
import Testing
import MikomaiBindings
import MikomaiDesktopCore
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
        for (message, expected) in [("F220のVLAN設定方法を教えて", DispatchMode.worker), ("router-aの現在状態", .agent), ("trace 8.8.8.8", .fastRouter)] {
            #expect(try NativeDispatch.mode(message, deviceNames: ["router-a", "192.0.2.1"], service: service) == expected)
        }
        if case let .modelPresets(presets) = try service.query(query: .modelPresets) { #expect(presets.contains { $0.id == "gemma-4-e4b-qat" && $0.mmprojFilename == "mmproj-F16.gguf" && $0.mtpFilename == "mtp-gemma-4-E4B-it.gguf" }) } else { Issue.record("Wrong model catalog result") }
        if case let .deviceCatalog(catalog) = try service.query(query: .deviceCatalog) { #expect(catalog.deviceTypes.contains("cisco_ios")) } else { Issue.record("Wrong device catalog result") }
        if case let .pingParse(command) = try service.query(query: .pingParse(input: "ping 192.0.2.1 size 64 count 3 df")) {
            let command = try #require(command)
            #expect(command.count == 3 && command.size == 64 && command.df == true)
            if case let .pingArguments(arguments) = try service.query(query: .pingArguments(command: command)) { #expect(arguments == ["-c", "3", "-s", "64", "-D", "192.0.2.1"]) } else { Issue.record("Wrong ping args result") }
        } else { Issue.record("Wrong ping parse result") }
        if case let .networkError(error) = try service.query(query: .networkError(output: "% Invalid input detected")) { #expect(error?.kind == .invalidInput) } else { Issue.record("Wrong error result") }
        do { _ = try service.query(query: .interfaceCommand(deviceType: "yamaha", interface: nil)); Issue.record("Yamaha requires a LAN") }
        catch let AppError.Failure(code, retryable, _) { #expect(code == .invalidInput); #expect(!retryable) }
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
        for agentMode in [true, false] {
            chat.agent = agentMode
            let chatID = try service.submit(command: .chat(request: chat))
            let chatDeadline = Date().addingTimeInterval(10)
            var chatSnapshot = try service.taskSnapshot(taskId: chatID)
            while ![.completed, .failed].contains(chatSnapshot.state) && Date() < chatDeadline {
                Thread.sleep(forTimeInterval: 0.005)
                chatSnapshot = try service.taskSnapshot(taskId: chatID)
            }
            #expect(chatSnapshot.state == .completed)
            #expect(!chatSnapshot.result.isEmpty)
            let chunks = chatSnapshot.events.compactMap { event -> (String, Bool)? in
                if case let .stream(text, done) = event.payload { return (text, done) }
                return nil
            }
            #expect(chunks.count == 2)
            #expect(chunks.first?.0 == chatSnapshot.result)
            #expect(chunks.first?.1 == false)
            #expect(chunks.last?.0 == "")
            #expect(chunks.last?.1 == true)
        }
        let payloadFixture = try String(contentsOf: root.appendingPathComponent("contracts/fixtures/task-payloads.json"), encoding: .utf8)
        let payloadID = try service.submit(command: .contract(fixtureJson: payloadFixture))
        let payloadDeadline = Date().addingTimeInterval(10)
        var payloadSnapshot = try service.taskSnapshot(taskId: payloadID)
        while ![.completed, .failed].contains(payloadSnapshot.state) && Date() < payloadDeadline {
            Thread.sleep(forTimeInterval: 0.005)
            payloadSnapshot = try service.taskSnapshot(taskId: payloadID)
        }
        #expect(payloadSnapshot.state == .completed)
        #expect(payloadSnapshot.result == "構造化イベントの契約完了")
        #expect(payloadSnapshot.events[2].payload == .stream(text: "日本語の断片", done: false))
        #expect(payloadSnapshot.events[3].payload == .progress(progress: AgentProgress(phase: "調査", nextAction: "取得結果を整理", detail: "内部説明を回答に混ぜない")))
        if case let .lockWait(wait) = payloadSnapshot.events[4].payload { #expect(wait.waitSeconds == 30) } else { Issue.record("Missing typed lock wait") }
        if case let .diagnostic(record) = payloadSnapshot.events[5].payload {
            #expect(record.toolResult?.output == "日本語の観測")
            #expect(record.data.objectFields["large"] == .unsigned(value: UInt64.max))
        } else { Issue.record("Missing diagnostic record") }
        if case let .approval(request) = payloadSnapshot.events[6].payload { #expect(request.planHash == "review-hash"); #expect(request.args.objectFields["commands"]?.stringItems == ["show version"]) } else { Issue.record("Missing approval record") }
        let executions = payloadSnapshot.events.compactMap { event -> OperationExecutionRecord? in
            if case let .operationExecution(result) = event.payload { return result }
            return nil
        }
        #expect(executions.map(\.outcome) == [.completed, .unknown, .failed, .cancelled])
        #expect(executions[0].output == "設定を投入しました" && executions[0].beforeConfig == "hostname old" && executions[0].afterConfig == "hostname fixture")
        #expect(executions[0].diff == ["- hostname old", "+ hostname fixture"] && executions[0].verification == .configurationReadBack)
        #expect(executions[1].afterConfig == nil && executions[1].verification == .incomplete)
        #expect(executions[2].verification == .notRequired && executions[3].outcome == .cancelled)
        let changes = payloadSnapshot.events.compactMap { event -> WatchChangeRecord? in
            if case let .watchChange(change) = event.payload { return change }; return nil
        }
        #expect(changes.count == 2 && changes[1].definition == nil)
        let savedWatch = try #require(changes[0].definition)
        #expect(savedWatch.status == .disabled && savedWatch.name == "監視の記録")
        #expect(savedWatch.lastRunAt != nil && savedWatch.lastError == "機器に接続できませんでした")
        #expect(savedWatch.history.count == 2 && savedWatch.history[0].error == nil)
        #expect(savedWatch.history[0].notifications[0].message == "CPU警告\n確認してください")
        #expect(savedWatch.history[1].notifications.isEmpty && savedWatch.history[1].error == savedWatch.lastError)
        if case let .condition(condition) = savedWatch.ir.steps[1] { #expect(condition.when.operator == .gte) } else { Issue.record("Missing watch condition") }
        let watchRuns = payloadSnapshot.events.compactMap { event -> WatchRunResult? in
            if case let .watchRun(result) = event.payload { return result }; return nil
        }
        #expect(watchRuns.map(\.outcome) == [.completed, .failed, .cancelled, .skipped])
        #expect(watchRuns[0].record?.notifications.first?.message == "CPU警告\n確認してください")
        #expect(watchRuns[1].record?.error == "監視エラー" && watchRuns[2].record?.error == "監視を中止しました")
        #expect(watchRuns[3].record == nil)
        let id=try service.submit(command:.contract(fixtureJson:fixture))
        let deadline=Date().addingTimeInterval(20)
        var snapshot=try service.taskSnapshot(taskId: id)
        while ![.completed, .failed].contains(snapshot.state) && Date()<deadline {Thread.sleep(forTimeInterval:0.005);snapshot=try service.taskSnapshot(taskId: id)}
        #expect(snapshot.state == .completed)
        #expect(snapshot.result==expected["result"] as? String)
        #expect(snapshot.events.map { $0.kind.wireValue }==expected["kinds"] as? [String])
        #expect(snapshot.events.map(\.seq)==Array(1...UInt64(snapshot.events.count)))
        #expect(snapshot.events.allSatisfy{$0.version==2 && $0.taskId==id})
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
