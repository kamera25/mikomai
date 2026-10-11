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
                if (snapshot.State is TaskState.Failed or TaskState.Unknown or TaskState.Cancelled || DateTime.UtcNow > deadline) throw new Exception("watch control failed: " + snapshot.Result);
                Thread.Sleep(5);
            }
        }
        Complete(new Command.StartWatch());
        Complete(new Command.StartWatch());
        try {
            var name = "監視契約-" + Guid.NewGuid();
            var program = new WatchProgram(1, new WatchSchedule("60s"), new WatchStep[] {
                new WatchStep.Probe(new WatchCallStep("cpu", WatchPrimitive.GetState, new WatchStateArgs("router-a", WatchResource.Cpu))),
                new WatchStep.Condition(new WatchWhenStep(new WatchComparison(new WatchReference("cpu.usage"), WatchComparisonOperator.Gt, 80), new[] {
                    new WatchNotificationAction("notify", new WatchNotificationArgs("CPU警告\n確認してください")),
                    new WatchNotificationAction("notify", new WatchNotificationArgs("追加通知"))
                }))
            });
            WatchChangeRecord Mutate(WatchMutation mutation) {
                var id = service.Submit(new Command.MutateWatch(mutation));
                var deadline = DateTime.UtcNow.AddSeconds(10);
                while (true) {
                    var snapshot = service.TaskSnapshot(id);
                    if (snapshot.State == TaskState.Completed) {
                        if (snapshot.Result != "") throw new Exception("watch command leaked JSON result");
                        var changes = snapshot.Events.Where(e => e.Kind == TaskEventKind.WatchChanged).ToArray();
                        if (changes.Length != 1 || changes[0].Payload is not TaskEventPayload.WatchChange body) throw new Exception("missing typed watch change");
                        return body.Change;
                    }
                    if (snapshot.State is TaskState.Failed or TaskState.Unknown or TaskState.Cancelled || DateTime.UtcNow > deadline) throw new Exception("watch mutation failed: " + snapshot.Result);
                    Thread.Sleep(5);
                }
            }
            WatchDefinition[] Load() => service.Query(new Query.LoadWatches()) is QueryResponse.Watches result ? result.Definitions : throw new Exception("wrong watch query response");
            var created = Mutate(new WatchMutation.Create(new WatchCreateRequest(name, program)));
            var id = created.Id;
            var watch = Load().Single(w => w.Id == id);
            if (watch.Name != name || watch.Status != WatchStatus.Enabled || watch.History.Length != 0 || watch.Ir.Steps[1] is not WatchStep.Condition { Record.ThenActions.Length: 2 } || watch.Ir.Steps[0] is not WatchStep.Probe { Record.Args.Resource: WatchResource.Cpu }) throw new Exception("watch program roundtrip mismatch");
            if (Mutate(new WatchMutation.SetEnabled(id, false)).Definition?.Status != WatchStatus.Disabled) throw new Exception("watch disable mismatch");
            var skipped = Complete(new Command.RunWatch(id)).Events.Select(e => e.Payload).OfType<TaskEventPayload.WatchRun>().Single().Result;
            if (skipped.WatchId != id || skipped.Outcome != WatchRunOutcome.Skipped || skipped.Record != null) throw new Exception("disabled watch run mismatch");
            if (Mutate(new WatchMutation.Update(id, new WatchUpdateRequest(name + "更新", program))).Definition is not { Name: var updatedName, Status: WatchStatus.Disabled } || updatedName != name + "更新") throw new Exception("watch update mismatch");
            if (Mutate(new WatchMutation.SetEnabled(id, true)).Definition?.Status != WatchStatus.Enabled) throw new Exception("watch enable mismatch");
            var deleted = Mutate(new WatchMutation.Delete(id));
            if (deleted.Id != id || deleted.Definition != null || Load().Any(w => w.Id == id)) throw new Exception("watch delete mismatch");
            try { service.Submit(new Command.MutateWatch(new WatchMutation.Delete("bad-id"))); throw new Exception("invalid watch ID accepted"); }
            catch (AppException.Failure e) when (e.code == ErrorCode.InvalidInput && !e.retryable) { }
            try { service.Submit(new Command.MutateWatch(new WatchMutation.Create(new WatchCreateRequest(name, program with { Version = 2 })))); throw new Exception("invalid watch program accepted"); }
            catch (AppException.Failure e) when (e.code == ErrorCode.InvalidInput && !e.retryable) { }
        } finally {
            Complete(new Command.StopWatch());
        }
    }
}
