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
        var listener = new Listener(); service.Subscribe(listener);
        try { service.Cancel("missing"); throw new Exception("Missing task cancellation must fail"); }
        catch (AppException.Failure error) {
            if (error.code!=ErrorCode.NotFound || error.retryable || String.IsNullOrEmpty(error.userMessage))
                throw new Exception("typed error contract mismatch");
        }
        var id = service.Submit(new Command.Contract(File.ReadAllText(args[0])));
        var deadline = DateTime.UtcNow.AddSeconds(20);
        Snapshot snapshot;
        do { snapshot=service.Query(new Query.Task(id)); if (DateTime.UtcNow>deadline) throw new Exception("contract timeout");Thread.Sleep(5); } while(snapshot.State!=TaskState.Completed && snapshot.State!=TaskState.Failed);
        if (snapshot.State!=TaskState.Completed) throw new Exception(snapshot.Result);
        var events=snapshot.Events;
        if (!events.Select(e=>e.Seq).SequenceEqual(Enumerable.Range(1,events.Length).Select(n=>(ulong)n))) throw new Exception("event sequence gap");
        if(events.Any(e=>e.Version!=1||e.TaskId!=id)) throw new Exception("event contract mismatch");
        while(listener.Events.Count(e=>e.TaskId==id)<events.Length && DateTime.UtcNow<deadline) Thread.Sleep(1);
        if(!listener.Events.Where(e=>e.TaskId==id).Select(e=>e.Seq).SequenceEqual(events.Select(e=>e.Seq))) throw new Exception("callback and query differ");
        using var independent = new MikomaiService();
        try { independent.Cancel(id); throw new Exception("Independent service must not own another service's task"); }
        catch (AppException.Failure error) {
            if (error.code!=ErrorCode.NotFound || error.retryable) throw new Exception("service isolation contract mismatch");
        }
        Console.WriteLine(JsonSerializer.Serialize(new {version=1,kinds=events.Select(e=>e.Kind).ToArray(),result=snapshot.Result}));
        if(serve) Console.ReadLine();
    }
}
