using System;
using System.Linq;
using System.Threading;
using Mikomai.Bindings;

static class WatchContracts {
    internal static void Run(MikomaiService service) {
        Snapshot Complete(Command command) {
            var id = service.Submit(command); var deadline = DateTime.UtcNow.AddSeconds(10);
            while (true) {
                var snapshot = service.TaskSnapshot(id);
                if (snapshot.State == TaskState.Completed) return snapshot;
                if (snapshot.State is TaskState.Failed or TaskState.Unknown or TaskState.Cancelled || DateTime.UtcNow > deadline) throw new Exception("task control failed: " + snapshot.Result);
                Thread.Sleep(5);
            }
        }
        Complete(new Command.StartWatch());
        Complete(new Command.StartWatch());
        try {
            var name = "タスク契約-" + Guid.NewGuid();
            var program = new WatchProgram(
                1,
                new TaskSchedule.Interval(60),
                new[] {
                    new TaskStep("s1", TaskTool.NetworkShow, "router-a", "show interfaces", null, null, null, null, null, null, null, null, null, null)
                },
                new SuccessRule[] {
                    new SuccessRule.Contains("s1", "up", false)
                },
                null,
                new[] {
                    new OutputExtractor(
                        "found",
                        "s1",
                        "有無",
                        new ParseOp[] {
                            new ParseOp.Grep("up", false, false, false),
                            new ParseOp.Exists("あり", "なし")
                        },
                        null,
                        false
                    )
                },
                "状態: {{found}}",
                new NotificationPolicy(true, true, false, "異常検知")
            );
            WatchChangeRecord Mutate(WatchMutation mutation) {
                var id = service.Submit(new Command.MutateWatch(mutation));
                var deadline = DateTime.UtcNow.AddSeconds(10);
                while (true) {
                    var snapshot = service.TaskSnapshot(id);
                    if (snapshot.State == TaskState.Completed) {
                        if (snapshot.Result != "") throw new Exception("task command leaked JSON result");
                        var changes = snapshot.Events.Where(e => e.Kind == TaskEventKind.WatchChanged).ToArray();
                        if (changes.Length != 1 || changes[0].Payload is not TaskEventPayload.WatchChange body) throw new Exception("missing typed task change");
                        return body.Change;
                    }
                    if (snapshot.State is TaskState.Failed or TaskState.Unknown or TaskState.Cancelled || DateTime.UtcNow > deadline) throw new Exception("task mutation failed: " + snapshot.Result);
                    Thread.Sleep(5);
                }
            }
            WatchDefinition[] Load() => service.Query(new Query.LoadWatches()) is QueryResponse.Watches result ? result.Definitions : throw new Exception("wrong task query response");
            var created = Mutate(new WatchMutation.Create(new WatchCreateRequest(name, program)));
            var id = created.Id;
            var watch = Load().Single(w => w.Id == id);
            if (watch.Name != name || watch.Status != WatchStatus.Enabled || watch.History.Length != 0 || watch.Ir.Steps.Length != 1 || watch.Ir.Steps[0].Tool != TaskTool.NetworkShow) throw new Exception("task program roundtrip mismatch");
            if (Mutate(new WatchMutation.SetEnabled(id, false)).Definition?.Status != WatchStatus.Paused) throw new Exception("task pause mismatch");
            var skipped = Complete(new Command.RunWatch(id)).Events.Select(e => e.Payload).OfType<TaskEventPayload.WatchRun>().Single().Result;
            if (skipped.WatchId != id || skipped.Outcome != WatchRunOutcome.Skipped || skipped.Record != null) throw new Exception("paused task run mismatch");
            if (Mutate(new WatchMutation.Update(id, new WatchUpdateRequest(name + "更新", program))).Definition is not { Name: var updatedName, Status: WatchStatus.Paused } || updatedName != name + "更新") throw new Exception("task update mismatch");
            if (Mutate(new WatchMutation.SetEnabled(id, true)).Definition?.Status != WatchStatus.Enabled) throw new Exception("task resume mismatch");
            var deleted = Mutate(new WatchMutation.Delete(id));
            if (deleted.Id != id || deleted.Definition != null || Load().Any(w => w.Id == id)) throw new Exception("task delete mismatch");
            try { service.Submit(new Command.MutateWatch(new WatchMutation.Delete("bad-id"))); throw new Exception("invalid task ID accepted"); }
            catch (AppException.Failure e) when (e.code == ErrorCode.InvalidInput && !e.retryable) { }
            try { service.Submit(new Command.MutateWatch(new WatchMutation.Create(new WatchCreateRequest(name, program with { Version = 2 })))); throw new Exception("invalid task program accepted"); }
            catch (AppException.Failure e) when (e.code == ErrorCode.InvalidInput && !e.retryable) { }
        } finally {
            Complete(new Command.StopWatch());
        }
    }
}
