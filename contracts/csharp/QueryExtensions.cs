using System;
using Mikomai.Bindings;
static class QueryExtensions {
    internal static Snapshot TaskSnapshot(this MikomaiService service, string taskID) =>
        service.Query(new Query.Task(taskID)) is QueryResponse.Task result ? result.Snapshot : throw new Exception("Task query returned a different result");
}
