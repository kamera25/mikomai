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
        var chat = new ChatRequest(1, "こんにちは", new[] { new HistoryEntry(ChatRole.User, "前の質問\n続き"), new HistoryEntry(ChatRole.Assistant, "前の回答") }, "", "", new ChatAttachment[] { new ChatAttachment.Text("note.md", "日本語メモ"), new ChatAttachment.Image("fake.png", "image/png", new byte[] { 1, 2, 3 }) }, new[] { new RegisteredDevice("router", "router-01", "192.0.2.1", "furukawa_fitelnet") }, true);
        try { service.Submit(new Command.Chat(chat)); throw new Exception("Invalid image bytes must fail before task registration"); }
        catch (AppException.Failure error) {
            if (error.code != ErrorCode.InvalidInput || error.retryable) throw new Exception("typed input validation mismatch");
        }
        chat = chat with { Attachments = Array.Empty<ChatAttachment>() };
        var chatID = service.Submit(new Command.Chat(chat));
        var chatDeadline = DateTime.UtcNow.AddSeconds(10);
        Snapshot chatSnapshot;
        do {
            chatSnapshot = service.Query(new Query.Task(chatID));
            if (DateTime.UtcNow > chatDeadline) throw new Exception("typed chat timeout");
            Thread.Sleep(5);
        } while (chatSnapshot.State != TaskState.Completed && chatSnapshot.State != TaskState.Failed);
        if (chatSnapshot.State != TaskState.Completed || String.IsNullOrEmpty(chatSnapshot.Result)) throw new Exception("typed chat did not complete: " + chatSnapshot.Result);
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
        Console.WriteLine(JsonSerializer.Serialize(new {version=1,kinds=events.Select(e=>e.Kind.WireValue()).ToArray(),result=snapshot.Result}));
        if(serve) Console.ReadLine();
    }
}
