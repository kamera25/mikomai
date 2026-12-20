using System;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Collections.Concurrent;
using System.Threading;
using Mikomai.Bindings;
sealed class Listener : EventListener {
    internal ConcurrentQueue<TaskEvent> Events = new();
    public void OnEvent(TaskEvent value) { Events.Enqueue(value); }
}
static class Program {
    static void Main(string[] args) {
        bool serve=args[0]=="--serve"; if(serve) args=args.Skip(1).ToArray();
        using var service = new MikomaiService();
        if (Environment.GetEnvironmentVariable("MIKOMAI_TEST_WATCH_CONTRACT") == "1") WatchContracts.Run(service);
        foreach (var (message, expected) in new[] { ("F220のVLAN設定方法を教えて", DispatchMode.Worker), ("router-aの現在状態", DispatchMode.Agent), ("trace 8.8.8.8", DispatchMode.FastRouter) }) {
            if (service.Query(new Query.Dispatch(message, new[] { "router-a", "192.0.2.1" })) is not QueryResponse.Dispatch dispatch || dispatch.Mode != expected) throw new Exception("dispatch query mismatch");
        }
        if (Environment.GetEnvironmentVariable("MIKOMAI_TEST_HISTORY_CONTRACT") == "1") {
            var tasks = (service.Query(new Query.AgentTasks()) as QueryResponse.AgentTasks)?.Tasks ?? throw new Exception("Wrong history response");
            var statuses = new[] { AgentTaskStatus.Unknown, AgentTaskStatus.Failed, AgentTaskStatus.Completed, AgentTaskStatus.AwaitingInput, AgentTaskStatus.AwaitingApproval, AgentTaskStatus.Running, AgentTaskStatus.Pending };
            if (tasks.Length != 7 || !tasks.Select(t => t.Status).SequenceEqual(statuses) || tasks.Any(t => t.EventCount != 11 || !t.Goal.StartsWith("契約の履歴"))) throw new Exception("typed history mismatch");
            try { service.Submit(new Command.DeleteAgentTask("bad-id")); throw new Exception("invalid history ID accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.InvalidInput && !error.retryable) { }
            string WaitDeletion(Command command) {
                var id = service.Submit(command); var deadline = DateTime.UtcNow.AddSeconds(10);
                while (true) {
                    var snapshot = service.TaskSnapshot(id);
                    if (snapshot.State == TaskState.Completed) return id;
                    if (snapshot.State == TaskState.Failed || DateTime.UtcNow > deadline) throw new Exception("history deletion failed: " + snapshot.Result);
                    Thread.Sleep(5);
                }
            }
            if (service.Query(new Query.AgentHistory(tasks[0].TaskId)) is not QueryResponse.AgentHistory agentHistory || agentHistory.History.Events.Length != 11 || agentHistory.History.InitialPrompt != "最初の依頼\nVLAN 100を確認してください" || agentHistory.History.Events[7].Payload is not AgentHistoryPayload.State { Status: AgentTaskStatus.Running, Progress.Phase: "計画" } || agentHistory.History.Events[10].Payload is not AgentHistoryPayload.Other { Name: "custom_extension_event" }) throw new Exception("typed history detail mismatch");
            if (service.Query(new Query.OperationAudit()) is not QueryResponse.OperationAudit audit || audit.Records.Length != 1 || audit.Records[0].OperationClass != OperationClass.Change || audit.Records[0].Details is not StructuredValue.Object fields || fields.Fields["password"] is not StructuredValue.Text { Value: "[REDACTED]" } || fields.Fields["large"] is not StructuredValue.Unsigned { Value: ulong.MaxValue }) throw new Exception("typed operation audit mismatch");
            try { service.Query(new Query.AgentHistory("bad-id")); throw new Exception("invalid history lookup accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.InvalidInput) { }
            try { service.Query(new Query.AgentHistory(Guid.NewGuid().ToString())); throw new Exception("missing history lookup accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.NotFound) { }
            var deletion = WaitDeletion(new Command.DeleteAgentTask(tasks[0].TaskId));
            if (service.Query(new Query.AgentTasks()) is not QueryResponse.AgentTasks remaining || !remaining.Tasks.Select(t => t.TaskId).SequenceEqual(tasks.Skip(1).Select(t => t.TaskId))) throw new Exception("single deletion mismatch");
            var all = WaitDeletion(new Command.DeleteAllAgentTasks());
            using var reader = new MikomaiService();
            if (reader.Query(new Query.AgentTasks()) is not QueryResponse.AgentTasks empty || empty.Tasks.Length != 0 || reader.TaskSnapshot(deletion).State != TaskState.Completed || reader.TaskSnapshot(all).State != TaskState.Completed) throw new Exception("history deletion removed scheduled task journal");
        }
        if (Environment.GetEnvironmentVariable("MIKOMAI_TEST_OPERATION_ID") is string operationId) {
            var operationHash = Environment.GetEnvironmentVariable("MIKOMAI_TEST_OPERATION_HASH")!;
            using var operationReader = new MikomaiService();
            OperationPlanRecord ReadPlan(MikomaiService source) => source.Query(new Query.OperationPlan(operationId)) is QueryResponse.OperationPlan response ? response.Record : throw new Exception("unexpected operation response");
            TaskState ApprovePlan(MikomaiService source, string hash) {
                var taskId = source.Submit(new Command.ApproveOperation(operationId, hash));
                var deadline = DateTime.UtcNow.AddSeconds(10);
                while (true) {
                    var snapshot = source.TaskSnapshot(taskId);
                    if (new[] { TaskState.Completed, TaskState.Failed, TaskState.Cancelled, TaskState.Unknown }.Contains(snapshot.State)) return snapshot.State;
                    if (DateTime.UtcNow > deadline) throw new Exception("operation approval timeout");
                    Thread.Sleep(5);
                }
            }
            var pendingPlan = ReadPlan(operationReader);
            if (pendingPlan.Status != OperationStatus.Pending || pendingPlan.OperationClass != OperationClass.Change || pendingPlan.Rationale != "契約用の変更計画" || pendingPlan.Args is not StructuredValue.Object) throw new Exception("operation record mismatch");
            if (ApprovePlan(service, new string('0', 64)) != TaskState.Failed || ReadPlan(operationReader).Status != OperationStatus.Pending) throw new Exception("wrong hash approval mutated plan");
            if (ApprovePlan(service, operationHash) != TaskState.Completed || ReadPlan(operationReader).Status != OperationStatus.Approved || ReadPlan(service).PlanHash != operationHash) throw new Exception("canonical approval mismatch");
            if (ApprovePlan(operationReader, operationHash) != TaskState.Failed) throw new Exception("duplicate approval accepted");
            try { service.Submit(new Command.ApproveOperation(operationId, "bad-hash")); throw new Exception("invalid hash submitted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.InvalidInput && !error.retryable) { }
            try { service.Query(new Query.OperationPlan("bad-id")); throw new Exception("invalid plan ID accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.InvalidInput && !error.retryable) { }
            try { service.Query(new Query.OperationPlan(Guid.NewGuid().ToString())); throw new Exception("unknown plan accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.NotFound && !error.retryable) { }
        }
        var listener = new Listener(); service.Subscribe(listener);
        if (service.Query(new Query.ModelPresets()) is not QueryResponse.ModelPresets presets || !presets.Presets.Any(p => p.Id == "gemma-4-e4b-qat" && p.MmprojFilename == "mmproj-F16.gguf" && p.MtpFilename == "mtp-gemma-4-E4B-it.gguf")) throw new Exception("model catalog query mismatch");
        if (service.Query(new Query.DeviceCatalog()) is not QueryResponse.DeviceCatalog catalog || !catalog.Catalog.DeviceTypes.Contains("cisco_ios")) throw new Exception("device catalog query mismatch");
        if (service.Query(new Query.PingParse("ping 192.0.2.1 size 64 count 3 df")) is not QueryResponse.PingParse ping || ping.Command is not { Count: 3, Size: 64, Df: true }) throw new Exception("ping parse mismatch");
        if (service.Query(new Query.PingArguments(ping.Command)) is not QueryResponse.PingArguments pingArgs || !pingArgs.Arguments!.SequenceEqual(new[] { "-c", "3", "-s", "64", "-D", "192.0.2.1" })) throw new Exception("ping args mismatch");
        if (service.Query(new Query.NetworkError("% Invalid input detected")) is not QueryResponse.NetworkError { Error.Kind: DeviceOutputErrorKind.InvalidInput }) throw new Exception("device error query mismatch");
        try { service.Query(new Query.InterfaceCommand("yamaha", null)); throw new Exception("Yamaha requires a LAN"); }
        catch (AppException.Failure error) { if (error.code != ErrorCode.InvalidInput || error.retryable) throw new Exception("interface error mismatch"); }
        var modelConfig = new ModelConfiguration(RuntimeLlmBackend.Llamacpp, null, 0.3f, 1.1f, 2048, 128, false, null, true, null);
        var modelID = service.Submit(new Command.ConfigureModel(modelConfig));
        var modelDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot modelTask;
        do { modelTask = service.TaskSnapshot(modelID); if (DateTime.UtcNow > modelDeadline) throw new Exception("model configuration timeout"); Thread.Sleep(5); } while (!new[] { TaskState.Completed, TaskState.Failed, TaskState.Cancelled, TaskState.Unknown }.Contains(modelTask.State));
        if (modelTask.State != TaskState.Completed || service.Query(new Query.ModelStatus()) is not QueryResponse.ModelStatus { Status.Backend: RuntimeLlmBackend.Llamacpp, Status.Readiness: ModelReadiness.NotLoaded, Status.ModelPath: null }) throw new Exception("model configuration/state mismatch");
        try { service.Submit(new Command.ConfigureModel(modelConfig with { Temperature = float.NaN })); throw new Exception("invalid inference value accepted"); }
        catch (AppException.Failure error) { if (error.code != ErrorCode.InvalidInput) throw new Exception("model error code mismatch"); }
        var connection = new ConnectionRecord(Guid.NewGuid().ToString(), "inventory-1", "router", "2001:db8::1", "23", "Telnet", "admin", "cisco_xr", true, false);
        if (service.Query(new Query.ConnectionPolicy(connection, "cisco_xr_ssh")) is not QueryResponse.ConnectionPolicy { Policy.DefaultPort: "23", Policy.Driver: "cisco_xr_telnet", Policy.Issue: null }) throw new Exception("connection policy mismatch");
        if (service.Query(new Query.ApplyCredentialFlags(connection, null, true)) is not QueryResponse.Connection { ConnectionValue.HasPassword: true, ConnectionValue.HasEnablePassword: true }) throw new Exception("credential flags mismatch");
        try { service.Submit(new Command.SaveConnections(new[] { connection with { Host = "localhost;touch" } })); throw new Exception("invalid connection accepted"); }
        catch (AppException.Failure error) { if (error.code != ErrorCode.InvalidInput) throw new Exception("connection error mismatch"); }
        var saveID = service.Submit(new Command.SaveConnections(new[] { connection }));
        var saveDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot saved;
        do { saved = service.TaskSnapshot(saveID); if (DateTime.UtcNow > saveDeadline) throw new Exception("connection save timeout"); Thread.Sleep(5); } while (saved.State != TaskState.Completed && saved.State != TaskState.Failed);
        if (saved.State != TaskState.Completed || service.Query(new Query.LoadConnections()) is not QueryResponse.Connections records || records.ConnectionsValue.Length != 1 || records.ConnectionsValue[0] != connection) throw new Exception("connection save/load mismatch");
        if (Environment.GetEnvironmentVariable("MIKOMAI_TEST_CREDENTIAL_CONTRACT") == "1") {
            var credentialId = Guid.NewGuid().ToString();
            void UpdateCredential(string? password, string? enable) {
                var taskId = service.Submit(new Command.UpdateCredentials(new CredentialUpdate(credentialId, password, enable)));
                var deadline = DateTime.UtcNow.AddSeconds(10);
                while (true) {
                    var snapshot = service.TaskSnapshot(taskId);
                    if (snapshot.State == TaskState.Completed) { if (!string.IsNullOrEmpty(snapshot.Result)) throw new Exception("credential result must be empty"); return; }
                    if (new[] { TaskState.Failed, TaskState.Cancelled, TaskState.Unknown }.Contains(snapshot.State)) throw new Exception(snapshot.Result);
                    if (DateTime.UtcNow > deadline) throw new Exception("credential update timeout");
                    Thread.Sleep(5);
                }
            }
            try { UpdateCredential("fixture-password 日本語", "fixture-enable"); UpdateCredential(null, ""); UpdateCredential("", null); }
            finally { UpdateCredential("", ""); }
            try { service.Submit(new Command.UpdateCredentials(new CredentialUpdate("bad-id", "fixture-password", null))); throw new Exception("invalid credential ID accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.InvalidInput && !error.retryable) { }
        }
        var createPlanId = service.Submit(new Command.CreateOperationPlan(connection.Id, " hostname fixture \n\n interface GigaEthernet 1/4 ", "作業計画"));
        var createDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot createdTask;
        do { createdTask = service.TaskSnapshot(createPlanId); if (DateTime.UtcNow > createDeadline) throw new Exception("operation creation timeout"); Thread.Sleep(5); } while (!new[] { TaskState.Completed, TaskState.Failed, TaskState.Cancelled, TaskState.Unknown }.Contains(createdTask.State));
        if (createdTask.State != TaskState.Completed) throw new Exception(createdTask.Result);
        var createdRequest = createdTask.Events.Select(e => e.Payload).OfType<TaskEventPayload.Approval>().Single().Request;
        if (service.Query(new Query.OperationPlan(createdRequest.Id)) is not QueryResponse.OperationPlan createdPlan || createdPlan.Record.Status != OperationStatus.Pending || createdPlan.Record.PlanHash != createdRequest.PlanHash || createdPlan.Record.Target != connection.Name) throw new Exception("typed creation mismatch");
        if (createdPlan.Record.Args is not StructuredValue.Object createdArgs || createdArgs.Fields["commands"] is not StructuredValue.Array createdCommands || !createdCommands.Items.OfType<StructuredValue.Text>().Select(v => v.Value).SequenceEqual(new[] { "hostname fixture", "interface GigaEthernet 1/4" }) || createdArgs.Fields["deviceSnapshot"] is not StructuredValue.Object createdDevice || createdDevice.Fields["id"] is not StructuredValue.Text { Value: var createdDeviceId } || createdDeviceId != connection.Id) throw new Exception("registered snapshot mismatch");
        foreach (var unsafeProposal in new[] { " \n ", "hostname fixture; reload" }) {
            try { service.Submit(new Command.CreateOperationPlan(connection.Id, unsafeProposal, "reason")); throw new Exception("invalid commands accepted"); }
            catch (AppException.Failure error) when (error.code == ErrorCode.InvalidInput && !error.retryable) { }
        }
        var sessionId = Guid.NewGuid().ToString();
        var messageId = Guid.NewGuid().ToString();
        var history = new SessionStateRecord(new[] { new SessionRecord(sessionId, "日本語の会話", new[] {
            new SessionMessageRecord(messageId, ChatRole.Assistant, "観測完了", "目標", new[] { new SessionProgressRecord(Guid.NewGuid().ToString(), "確認", "保存", "詳細") }, new[] { "note.md" }, new[] { new SessionToolRecord(Guid.NewGuid().ToString(), "self_ping", "measured output", true, "ping 192.0.2.1", sessionId, messageId, false) }) }, 1234.0) }, sessionId);
        if (service.Query(new Query.EditSessions(history, new SessionEdit.Rename(sessionId.ToUpperInvariant(), "  名前変更  "), 1235.0)) is not QueryResponse.Sessions { State: {} renamed } || renamed.Sessions[0].Title != "名前変更" || renamed.Sessions[0].Messages[0].ProbeResults![0].Command != "ping 192.0.2.1") throw new Exception("session editing mismatch");
        var sessionSaveID = service.Submit(new Command.SaveSessions(history));
        var sessionDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot sessionSaved;
        do { sessionSaved = service.TaskSnapshot(sessionSaveID); if (DateTime.UtcNow > sessionDeadline) throw new Exception("session save timeout"); Thread.Sleep(5); } while (sessionSaved.State != TaskState.Completed && sessionSaved.State != TaskState.Failed);
        if (sessionSaved.State != TaskState.Completed || service.Query(new Query.LoadSessions()) is not QueryResponse.Sessions { State: {} restored } || restored.ActiveSessionId != sessionId || restored.Sessions[0].Messages[0].AgentProgress![0].Phase != "確認" || restored.Sessions[0].Messages[0].ProbeResults![0].MessageId != messageId) throw new Exception("session save/load mismatch");
        var settings = new SettingsRecord(7, 0.3, 1.2, "/資料", "/knowledge", "/models/example.gguf", RuntimeLlmBackend.Apple, new[] { "192.0.2.1" }, 45, "ipv6", "/dev/tty.usbserial", 115200, true, false, true, false, true, false, 15, 16384, 4096, 700, true, true, "/models/mmproj.gguf", true, "/models/mtp-gemma-4-E4B-it.gguf");
        var settingsSaveID = service.Submit(new Command.SaveSettings(settings));
        var settingsDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot settingsSaved;
        do { settingsSaved = service.TaskSnapshot(settingsSaveID); if (DateTime.UtcNow > settingsDeadline) throw new Exception("settings save timeout"); Thread.Sleep(5); } while (settingsSaved.State != TaskState.Completed && settingsSaved.State != TaskState.Failed);
        if (settingsSaved.State != TaskState.Completed || service.Query(new Query.LoadSettings()) is not QueryResponse.Settings { SettingsValue: {} restoredSettings } || JsonSerializer.Serialize(restoredSettings) != JsonSerializer.Serialize(settings)) throw new Exception("settings save/load mismatch");
        try { service.Submit(new Command.SaveSettings(settings with { Temperature = double.PositiveInfinity })); throw new Exception("invalid settings accepted"); }
        catch (AppException.Failure error) { if (error.code != ErrorCode.InvalidInput) throw new Exception("settings error mismatch"); }
        if (service.Query(new Query.LegacyLocations()) is not QueryResponse.LegacyLocations) throw new Exception("legacy locations contract mismatch");
        if (service.Query(new Query.HostNetwork(new HostNetworkRequest.Routes(RouteScope.Table, null))) is not QueryResponse.HostNetwork { Observation.Succeeded: true, Observation.ExitCode: 0, Observation.Command: "/usr/sbin/netstat -rn" } routeTable || String.IsNullOrEmpty(routeTable.Observation.Stdout)) throw new Exception("host route observation mismatch");
        try { service.Query(new Query.HostNetwork(new HostNetworkRequest.Routes(RouteScope.Destination, "192.0.2.1;touch"))); throw new Exception("unsafe destination accepted"); }
        catch (AppException.Failure error) { if (error.code != ErrorCode.InvalidInput || error.retryable) throw new Exception("host query error mismatch"); }
        try { service.Cancel("missing"); throw new Exception("Missing task cancellation must fail"); }
        catch (AppException.Failure error) {
            if (error.code!=ErrorCode.NotFound || error.retryable || String.IsNullOrEmpty(error.userMessage))
                throw new Exception("typed error contract mismatch");
        }
        var chat = new ChatRequest(1, "こんにちは", new[] { new HistoryEntry(ChatRole.User, "前の質問\n続き"), new HistoryEntry(ChatRole.Assistant, "前の回答") }, "", "", new ChatAttachment[] { new ChatAttachment.Text("note.md", "日本語メモ"), new ChatAttachment.Image("fake.png", "image/png", new byte[] { 1, 2, 3 }) }, new[] { new RegisteredDevice("router", "router-01", "192.0.2.1", "furukawa_fitelnet") }, true);
        try { service.Submit(new Command.Chat(chat)); throw new Exception("Invalid image bytes must fail before task registration"); }
        catch (AppException.Failure error) {
            if (error.code != ErrorCode.InvalidInput || error.retryable) throw new Exception("typed input validation mismatch");
        }
        chat = chat with { Attachments = Array.Empty<ChatAttachment>() };
        foreach (var agentMode in new[] { true, false }) {
            chat = chat with { Agent = agentMode };
            var chatID = service.Submit(new Command.Chat(chat));
            var chatDeadline = DateTime.UtcNow.AddSeconds(10);
            Snapshot chatSnapshot;
            do {
                chatSnapshot = service.TaskSnapshot(chatID);
                if (DateTime.UtcNow > chatDeadline) throw new Exception("typed chat timeout");
                Thread.Sleep(5);
            } while (chatSnapshot.State != TaskState.Completed && chatSnapshot.State != TaskState.Failed);
            if (chatSnapshot.State != TaskState.Completed || String.IsNullOrEmpty(chatSnapshot.Result)) throw new Exception("typed chat did not complete: " + chatSnapshot.Result);
            var chunks = chatSnapshot.Events.Select(e => e.Payload).OfType<TaskEventPayload.Stream>().ToArray();
            if (chunks.Length != 2 || chunks[0].Text != chatSnapshot.Result || chunks[0].Done || !chunks[1].Done || chunks[1].Text != "") throw new Exception("chat stream contract mismatch");
        }
        var payloadID = service.Submit(new Command.Contract(File.ReadAllText(Path.Combine(Path.GetDirectoryName(args[0])!, "task-payloads.json"))));
        var payloadDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot payloadSnapshot;
        do {
            payloadSnapshot = service.TaskSnapshot(payloadID);
            if (DateTime.UtcNow > payloadDeadline) throw new Exception("payload contract timeout");
            Thread.Sleep(5);
        } while (payloadSnapshot.State != TaskState.Completed && payloadSnapshot.State != TaskState.Failed);
        if (payloadSnapshot.State != TaskState.Completed || payloadSnapshot.Result != "構造化イベントの契約完了") throw new Exception("payload fixture failed");
        var bodies = payloadSnapshot.Events.Select(e => e.Payload).ToArray();
        if (bodies[2] is not TaskEventPayload.Stream { Text: "日本語の断片", Done: false }) throw new Exception("stream payload mismatch");
        if (bodies[3] is not TaskEventPayload.Progress { ProgressValue.Phase: "調査" }) throw new Exception("progress payload mismatch");
        if (bodies[4] is not TaskEventPayload.LockWait { Wait.WaitSeconds: 30 }) throw new Exception("lock payload mismatch");
        if (bodies[5] is not TaskEventPayload.Diagnostic { Record.ToolResult.Output: "日本語の観測" } diagnostic || diagnostic.Record.Data is not StructuredValue.Object data || data.Fields["large"] is not StructuredValue.Unsigned { Value: ulong.MaxValue }) throw new Exception("diagnostic payload mismatch");
        if (bodies[6] is not TaskEventPayload.Approval { Request.PlanHash: "review-hash" }) throw new Exception("approval payload mismatch");
        var executions = bodies.OfType<TaskEventPayload.OperationExecution>().Select(p => p.Result).ToArray();
        if (!executions.Select(r => r.Outcome).SequenceEqual(new[] { OperationOutcome.Completed, OperationOutcome.Unknown, OperationOutcome.Failed, OperationOutcome.Cancelled })) throw new Exception("execution outcomes mismatch");
        if (executions[0] is not { Output: "設定を投入しました", BeforeConfig: "hostname old", AfterConfig: "hostname fixture", Verification: OperationVerification.ConfigurationReadBack } || !executions[0].Diff.SequenceEqual(new[] { "- hostname old", "+ hostname fixture" }) || executions[1] is not { AfterConfig: null, Verification: OperationVerification.Incomplete } || executions[2].Verification != OperationVerification.NotRequired) throw new Exception("typed execution record mismatch");
        var watchChanges = bodies.OfType<TaskEventPayload.WatchChange>().Select(p => p.Change).ToArray();
        if (watchChanges.Length != 2 || watchChanges[1].Definition != null || watchChanges[0].Definition is not { Name: "監視の記録", Status: WatchStatus.Disabled, LastRunAt: not null, LastError: "機器に接続できませんでした" } savedWatch || savedWatch.History.Length != 2 || savedWatch.History[0].Error != null || savedWatch.History[0].Notifications[0].Message != "CPU警告\n確認してください" || savedWatch.History[1].Notifications.Length != 0 || savedWatch.History[1].Error != savedWatch.LastError || savedWatch.Ir.Steps[1] is not WatchStep.Condition { Record.When.Operator: WatchComparisonOperator.Gte }) throw new Exception("watch history payload mismatch");
        var watchRuns = bodies.OfType<TaskEventPayload.WatchRun>().Select(p => p.Result).ToArray();
        if (!watchRuns.Select(r => r.Outcome).SequenceEqual(new[] { WatchRunOutcome.Completed, WatchRunOutcome.Failed, WatchRunOutcome.Cancelled, WatchRunOutcome.Skipped }) || watchRuns[0].Record?.Notifications[0].Message != "CPU警告\n確認してください" || watchRuns[1].Record?.Error != "監視エラー" || watchRuns[2].Record?.Error != "監視を中止しました" || watchRuns[3].Record != null) throw new Exception("typed watch run payload mismatch");
        var id = service.Submit(new Command.Contract(File.ReadAllText(args[0])));
        var deadline = DateTime.UtcNow.AddSeconds(20);
        Snapshot snapshot;
        do { snapshot=service.TaskSnapshot(id); if (DateTime.UtcNow>deadline) throw new Exception("contract timeout");Thread.Sleep(5); } while(snapshot.State!=TaskState.Completed && snapshot.State!=TaskState.Failed);
        if (snapshot.State!=TaskState.Completed) throw new Exception(snapshot.Result);
        var events=snapshot.Events;
        if (!events.Select(e=>e.Seq).SequenceEqual(Enumerable.Range(1,events.Length).Select(n=>(ulong)n))) throw new Exception("event sequence gap");
        if(events.Any(e=>e.Version!=2||e.TaskId!=id)) throw new Exception("event contract mismatch");
        while(listener.Events.Count(e=>e.TaskId==id)<events.Length && DateTime.UtcNow<deadline) Thread.Sleep(1);
        if(!listener.Events.Where(e=>e.TaskId==id).Select(e=>e.Seq).SequenceEqual(events.Select(e=>e.Seq))) throw new Exception("callback and query differ");
        using var independent = new MikomaiService();
        try { independent.Cancel(id); throw new Exception("Independent service must not own another service's task"); }
        catch (AppException.Failure error) {
            if (error.code!=ErrorCode.NotFound || error.retryable) throw new Exception("service isolation contract mismatch");
        }
        Console.WriteLine(JsonSerializer.Serialize(new {version=1,kinds=events.Select(e=>e.Kind.WireValue()).ToArray(),result=snapshot.Result}));
        if(serve) Console.ReadLine();
    }
}
