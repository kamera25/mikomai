using System.Globalization;
using System.Text.Json;
using Mikomai.Bindings;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.Bindings;

/// <summary>
/// Production <see cref="IMikomaiClient"/> backed by the UniFFI Rust service (<c>mikomai_bindings.dll</c>).
/// </summary>
public sealed class UniFfiMikomaiClient : IMikomaiClient, EventListener
{
    private readonly MikomaiService _service;

    public event Action<TaskEventModel>? EventReceived;

    public UniFfiMikomaiClient()
    {
        _service = new MikomaiService();
        _service.Subscribe(this);
    }

    void EventListener.OnEvent(TaskEvent @event)
    {
        EventReceived?.Invoke(MapEvent(@event));
    }

    public string SubmitChat(ChatSendRequest request)
    {
        var history = request.History
            .Select(m => new HistoryEntry(
                m.Role == MessageRole.User ? ChatRole.User : ChatRole.Assistant,
                m.Text))
            .ToArray();

        var attachments = request.Attachments
            .Select<AttachmentItem, ChatAttachment>(a => a.IsImage
                ? new ChatAttachment.Image(a.Name, a.MimeType, a.Data)
                : new ChatAttachment.Text(a.Name, a.TextContent ?? System.Text.Encoding.UTF8.GetString(a.Data)))
            .ToArray();

        var devices = request.Devices
            .Select(d => new RegisteredDevice(d.Id, d.Name, d.Host, d.DeviceType))
            .ToArray();

        var payload = new ChatRequest(
            Version: 1,
            Message: request.Message,
            History: history,
            DocumentsDir: request.DocumentsDirectory,
            KnowledgeDir: request.KnowledgeDirectory,
            Attachments: attachments,
            Devices: devices,
            Agent: request.UseAgent);

        return _service.Submit(new Command.Chat(payload));
    }

    public void CancelTask(string taskId) => _service.Cancel(taskId);
    public void ResumeTask(string taskId) => _service.Resume(taskId);

    public string SubmitSaveSessions(SessionStateModel state)
    {
        var record = new SessionStateRecord(
            state.Sessions.Select(ToRecord).ToArray(),
            state.ActiveSessionId);
        return _service.Submit(new Command.SaveSessions(record));
    }

    public SessionStateModel LoadSessions()
    {
        if (_service.Query(new Query.LoadSessions()) is QueryResponse.Sessions { State: not null } response)
        {
            return new SessionStateModel(
                response.State.Sessions.Select(FromRecord).ToArray(),
                response.State.ActiveSessionId);
        }
        return new SessionStateModel(Array.Empty<SessionItem>(), null);
    }

    public string SubmitSaveConnections(IReadOnlyList<ConnectionItem> connections)
        => _service.Submit(new Command.SaveConnections(connections.Select(ToConnectionRecord).ToArray()));

    public IReadOnlyList<ConnectionItem> LoadConnections()
    {
        if (_service.Query(new Query.LoadConnections()) is QueryResponse.Connections response)
        {
            return response.ConnectionsValue.Select(FromConnectionRecord).ToArray();
        }
        return Array.Empty<ConnectionItem>();
    }

    public string SubmitUpdateCredentials(string connectionId, string? password, string? enablePassword)
        => _service.Submit(new Command.UpdateCredentials(new CredentialUpdate(connectionId, password, enablePassword)));

    public string SubmitUpdateSnmpCredentials(string connectionId, string? community, string? authPassphrase, string? privPassphrase)
        => _service.Submit(new Command.UpdateSnmpCredentials(new SnmpCredentialUpdate(connectionId, community, authPassphrase, privPassphrase)));

    public string SubmitTestConnection(ConnectionItem connection, string? password, string? enablePassword, uint timeoutSeconds = 15)
        => _service.Submit(new Command.TestConnection(new ConnectionTestRequest(
            ToConnectionRecord(connection),
            password,
            enablePassword,
            timeoutSeconds)));

    public ConnectionValidationResult ValidateConnection(ConnectionItem connection, string baseDriver = "")
    {
        if (_service.Query(new Query.ConnectionPolicy(ToConnectionRecord(connection), baseDriver)) is QueryResponse.ConnectionPolicy response)
        {
            return new ConnectionValidationResult(
                response.Policy.Issue?.Message,
                response.Policy.DefaultPort,
                response.Policy.EffectivePort,
                response.Policy.Driver);
        }
        var defaultPort = Policies.ConnectionProtocolPolicy.DefaultPort(connection.ConnectionType);
        return new ConnectionValidationResult(null, defaultPort, string.IsNullOrWhiteSpace(connection.Port) ? defaultPort : connection.Port, connection.DeviceType);
    }

    public ConnectionItem ApplyCredentialFlags(ConnectionItem connection, bool? passwordPresent, bool? enablePresent)
    {
        if (_service.Query(new Query.ApplyCredentialFlags(ToConnectionRecord(connection), passwordPresent, enablePresent)) is QueryResponse.Connection response)
        {
            return FromConnectionRecord(response.ConnectionValue);
        }
        return connection with
        {
            HasPassword = passwordPresent ?? connection.HasPassword,
            HasEnablePassword = enablePresent ?? connection.HasEnablePassword
        };
    }

    private static ConnectionRecord ToConnectionRecord(ConnectionItem c) => new(
        c.Id,
        c.SourceId,
        c.Name,
        c.Host,
        c.Port,
        string.IsNullOrWhiteSpace(c.ConnectionType) ? "SSH" : c.ConnectionType,
        c.Username,
        c.DeviceType,
        c.HasPassword,
        c.HasEnablePassword,
        c.Snmp == null ? null : new SnmpConfig(
            c.Snmp.Enabled,
            c.Snmp.Version,
            c.Snmp.Port,
            c.Snmp.SecurityLevel,
            c.Snmp.Username,
            c.Snmp.AuthProtocol,
            c.Snmp.PrivProtocol,
            c.Snmp.ContextName,
            c.Snmp.HasCommunity,
            c.Snmp.HasAuthPassphrase,
            c.Snmp.HasPrivPassphrase),
        c.SnmpPrompted,
        null);

    private static ConnectionItem FromConnectionRecord(ConnectionRecord c) => new(
        c.Id,
        c.SourceId,
        c.Name,
        c.Host,
        c.Port,
        c.ConnectionType ?? "SSH",
        c.Username,
        c.DeviceType,
        c.HasPassword,
        c.HasEnablePassword,
        c.Snmp == null ? null : new SnmpConfigItem(
            c.Snmp.Enabled,
            c.Snmp.Version,
            c.Snmp.Port,
            c.Snmp.SecurityLevel,
            c.Snmp.Username,
            c.Snmp.AuthProtocol,
            c.Snmp.PrivProtocol,
            c.Snmp.ContextName,
            c.Snmp.HasCommunity,
            c.Snmp.HasAuthPassphrase,
            c.Snmp.HasPrivPassphrase),
        c.SnmpPrompted);

    public string SubmitCreateOperationPlan(string connectionId, string proposal, string rationale)
        => _service.Submit(new Command.CreateOperationPlan(connectionId, proposal, rationale));

    public string SubmitApproveOperation(string planId, string planHash)
        => _service.Submit(new Command.ApproveOperation(planId, planHash));

    public string SubmitRejectOperation(string planId, string planHash)
        => _service.Submit(new Command.RejectOperation(planId, planHash));

    public string SubmitExecuteApproved(string planId, string planHash)
        => _service.Submit(new Command.ExecuteApproved(planId, planHash));

    public (string State, string Result)? GetTaskStatus(string taskId)
    {
        if (_service.Query(new Query.Task(taskId)) is QueryResponse.Task response)
        {
            return (response.Snapshot.State.ToString(), response.Snapshot.Result);
        }
        return null;
    }

    public string SubmitReadDevice(string target, IReadOnlyList<string> commands, uint timeoutSeconds = 30)
        => _service.Submit(new Command.ReadDevice(target, commands.ToArray(), timeoutSeconds));

    public string SubmitStartWatch() => _service.Submit(new Command.StartWatch());
    public string SubmitStopWatch() => _service.Submit(new Command.StopWatch());
    public string SubmitRunWatch(string watchId) => _service.Submit(new Command.RunWatch(watchId));

    public string SubmitCreateWatch(WatchDraft draft)
        => _service.Submit(new Command.MutateWatch(new WatchMutation.Create(new WatchCreateRequest(draft.Name, BuildProgram(draft)))));

    public string SubmitUpdateWatch(string watchId, WatchDraft draft)
        => _service.Submit(new Command.MutateWatch(new WatchMutation.Update(watchId, new WatchUpdateRequest(draft.Name, BuildProgram(draft)))));

    public string SubmitSetWatchEnabled(string watchId, bool enabled)
        => _service.Submit(new Command.MutateWatch(new WatchMutation.SetEnabled(watchId, enabled)));

    public string SubmitDeleteWatch(string watchId)
        => _service.Submit(new Command.MutateWatch(new WatchMutation.Delete(watchId)));

    public string SubmitDeleteWatchRun(string watchId, string runId)
        => _service.Submit(new Command.MutateWatch(new WatchMutation.DeleteRun(watchId, runId)));

    public string SubmitClearWatchUnread(string watchId)
        => _service.Submit(new Command.MutateWatch(new WatchMutation.ClearUnread(watchId)));

    public IReadOnlyList<WatchItem> LoadWatches()
    {
        if (_service.Query(new Query.LoadWatches()) is QueryResponse.Watches response)
        {
            return response.Definitions.Select(FromWatchDefinition).ToArray();
        }
        return Array.Empty<WatchItem>();
    }

    public IReadOnlyList<AgentTaskSummaryItem> LoadAgentTasks()
    {
        if (_service.Query(new Query.AgentTasks()) is QueryResponse.AgentTasks response)
        {
            return response.Tasks.Select(t =>
            {
                var canRegister = false;
                if (_service.Query(new Query.AgentHistory(t.TaskId)) is QueryResponse.AgentHistory historyResponse)
                {
                    canRegister = historyResponse.History.CanRegisterTask;
                }
                return new AgentTaskSummaryItem(
                    t.TaskId,
                    t.StartedAt,
                    t.Goal,
                    t.LastEventAt,
                    t.EventCount,
                    t.Status.ToString(),
                    canRegister);
            }).ToArray();
        }
        return Array.Empty<AgentTaskSummaryItem>();
    }

    public AgentHistoryDetailItem? LoadAgentHistory(string taskId)
    {
        if (_service.Query(new Query.AgentHistory(taskId)) is QueryResponse.AgentHistory response)
        {
            var h = response.History;
            return new AgentHistoryDetailItem(
                h.Summary.TaskId,
                h.Summary.Goal,
                h.InitialPrompt,
                h.CanRegisterTask,
                h.DeterministicSteps.Length);
        }
        return null;
    }

    public string SubmitRerunAgentTaskDeterministic(string taskId)
        => _service.Submit(new Command.RerunAgentTaskDeterministic(taskId));

    public string? RegisterTaskFromAgentHistory(string taskId, string scheduleText)
    {
        try
        {
            var submittedId = _service.Submit(new Command.RegisterTaskFromAgentHistory(taskId, scheduleText));
            var deadline = DateTime.UtcNow.AddSeconds(30);
            while (DateTime.UtcNow < deadline)
            {
                if (_service.Query(new Query.Task(submittedId)) is not QueryResponse.Task taskResponse)
                {
                    Thread.Sleep(20);
                    continue;
                }
                var snapshot = taskResponse.Snapshot;
                switch (snapshot.State)
                {
                    case TaskState.Completed:
                        return null;
                    case TaskState.Failed:
                        return string.IsNullOrWhiteSpace(snapshot.Result)
                            ? "頻度を解釈できませんでした。例: 5分ごと / 毎日 09:00 / 毎週月曜 10:00"
                            : snapshot.Result;
                    case TaskState.Cancelled:
                        return "タスク登録が中止されました。";
                    case TaskState.Unknown:
                        return "タスク登録の結果を確認できませんでした。";
                }
                Thread.Sleep(20);
            }
            return "タスク登録がタイムアウトしました。";
        }
        catch (AppException.Failure ex)
        {
            return ex.userMessage;
        }
        catch (Exception ex)
        {
            return ex.Message;
        }
    }

    public string SubmitDeleteAgentTask(string taskId) => _service.Submit(new Command.DeleteAgentTask(taskId));
    public string SubmitDeleteAllAgentTasks() => _service.Submit(new Command.DeleteAllAgentTasks());

    public IReadOnlyList<OperationAuditItem> LoadOperationAudit()
    {
        if (_service.Query(new Query.OperationAudit()) is QueryResponse.OperationAudit response)
        {
            return response.Records.Select(r => new OperationAuditItem(
                r.Id,
                r.Timestamp,
                r.ToolId,
                r.Target,
                r.OperationClass.ToString(),
                r.Outcome,
                FormatStructuredValue(r.Details),
                r.IntegrityHash)).ToArray();
        }
        return Array.Empty<OperationAuditItem>();
    }

    public SettingsModel LoadSettings()
    {
        if (_service.Query(new Query.LoadSettings()) is QueryResponse.Settings { SettingsValue: not null } response)
        {
            var s = response.SettingsValue;
            return new SettingsModel(
                s.HistoryLimit,
                s.Temperature,
                s.RepetitionPenalty,
                s.DocumentsDirectory,
                s.KnowledgeDirectory,
                s.ModelPath,
                s.LlmBackend == RuntimeLlmBackend.Apple ? LlmBackendKind.Apple : LlmBackendKind.LlamaCpp,
                s.RecentIps,
                s.McpTimeout,
                s.IpVersion,
                s.ConsolePort,
                s.ConsoleBaudRate,
                s.PreloadKnowledge,
                s.PreloadAnalysis,
                s.PreloadRag,
                s.PreloadPlotter,
                s.PreloadBuilder,
                s.PreloadSummarization,
                s.CacheExpiryMinutes,
                s.NCtx,
                s.MaxGen,
                s.PromptKeepTokens,
                s.VisionEnabled,
                s.AutoDryRun,
                s.MmprojPath,
                s.MtpEnabled,
                s.MtpModelPath);
        }
        return SettingsModel.Default;
    }

    public string SubmitSaveSettings(SettingsModel settings)
        => _service.Submit(new Command.SaveSettings(ToSettingsRecord(settings)));

    public string SubmitConfigureModel(SettingsModel settings)
        => _service.Submit(new Command.ConfigureModel(new ModelConfiguration(
            settings.LlmBackend == LlmBackendKind.Apple ? RuntimeLlmBackend.Apple : RuntimeLlmBackend.Llamacpp,
            settings.ModelPath,
            (float)settings.Temperature,
            (float)settings.RepetitionPenalty,
            (uint)Math.Clamp(settings.NCtx, 256, uint.MaxValue),
            (uint)Math.Clamp(settings.MaxGen, 64, uint.MaxValue),
            settings.VisionEnabled,
            settings.MmprojPath,
            settings.MtpEnabled,
            settings.MtpModelPath)));

    public ModelStatusModel LoadModelStatus()
    {
        if (_service.Query(new Query.ModelStatus()) is QueryResponse.ModelStatus response)
        {
            var s = response.Status;
            return new ModelStatusModel(
                s.Backend == RuntimeLlmBackend.Apple ? LlmBackendKind.Apple : LlmBackendKind.LlamaCpp,
                s.Readiness switch
                {
                    ModelReadiness.Available => ReadinessKind.Available,
                    ModelReadiness.NotLoaded => ReadinessKind.NotLoaded,
                    ModelReadiness.Unavailable => ReadinessKind.Unavailable,
                    _ => ReadinessKind.Unknown
                },
                s.ModelPath,
                s.Reason);
        }
        return new ModelStatusModel(LlmBackendKind.LlamaCpp, ReadinessKind.Unknown, null, null);
    }

    public IReadOnlyList<ModelPresetItem> LoadModelPresets()
    {
        if (_service.Query(new Query.ModelPresets()) is QueryResponse.ModelPresets response)
        {
            return response.Presets.Select(p => new ModelPresetItem(p.Id, p.Name, p.Repo, p.Filename, p.MmprojFilename, p.MtpFilename)).ToArray();
        }
        return Array.Empty<ModelPresetItem>();
    }

    public IReadOnlyList<string> LoadDeviceTypes()
    {
        if (_service.Query(new Query.DeviceCatalog()) is QueryResponse.DeviceCatalog response)
        {
            return response.Catalog.DeviceTypes;
        }
        return Array.Empty<string>();
    }

    public string ResolveDispatchMode(string message, IReadOnlyList<string> deviceNames)
    {
        if (_service.Query(new Query.Dispatch(message, deviceNames.ToArray())) is QueryResponse.Dispatch response)
        {
            return response.Mode.ToString();
        }
        return "Worker";
    }

    public IReadOnlyList<HostSuggestionItem> SuggestHosts(
        string query,
        IReadOnlyList<ConnectionItem> connections,
        IReadOnlyList<string> recentIps,
        string localhostLabel,
        string pastIpsLabel)
    {
        var entries = connections
            .Select(c => new HostSuggestionEntry(c.Name, c.Host))
            .ToArray();
        if (_service.Query(new Query.SuggestHosts(query, entries, recentIps.ToArray(), localhostLabel, pastIpsLabel)) is QueryResponse.HostSuggestions response)
        {
            return response.Suggestions.Select(s => new HostSuggestionItem(s.Hostname, s.Ip)).ToArray();
        }
        return Array.Empty<HostSuggestionItem>();
    }

    public IReadOnlyList<string> ExtractRecentHosts(string text)
    {
        if (_service.Query(new Query.ExtractRecentHosts(text)) is QueryResponse.ExtractedHosts response)
        {
            return response.Hosts;
        }
        return Array.Empty<string>();
    }

    public IReadOnlyList<string> UpdateRecentHosts(IReadOnlyList<string> hosts, IReadOnlyList<string> current, int limit = 10)
    {
        var cap = (uint)Math.Max(0, limit);
        if (_service.Query(new Query.UpdateRecentHosts(hosts.ToArray(), current.ToArray(), cap)) is QueryResponse.RecentHosts response)
        {
            return response.Hosts;
        }
        return current;
    }

    public IReadOnlyList<ChatMessageItem> SelectHistoryEntries(IReadOnlyList<ChatMessageItem> messages, long turnLimit)
    {
        if (turnLimit <= 0 || messages.Count == 0)
        {
            return Array.Empty<ChatMessageItem>();
        }
        var inputs = messages
            .Select(m => new HistoryTurnInput(m.Role == MessageRole.User, !string.IsNullOrWhiteSpace(m.Text)))
            .ToArray();
        if (_service.Query(new Query.SelectHistoryIndices(inputs, (uint)Math.Min(turnLimit, uint.MaxValue))) is QueryResponse.HistoryIndices response)
        {
            return response.Indices
                .Where(i => i < (uint)messages.Count)
                .Select(i => messages[(int)i])
                .ToArray();
        }
        return Array.Empty<ChatMessageItem>();
    }

    public string SubmitResumeTask(ChatSendRequest request, string taskId, bool saved)
    {
        var history = request.History
            .Select(m => new HistoryEntry(m.Role == MessageRole.User ? ChatRole.User : ChatRole.Assistant, m.Text))
            .ToArray();
        var attachments = request.Attachments
            .Select<AttachmentItem, ChatAttachment>(a => a.IsImage
                ? new ChatAttachment.Image(a.Name, a.MimeType, a.Data)
                : new ChatAttachment.Text(a.Name, a.TextContent ?? System.Text.Encoding.UTF8.GetString(a.Data)))
            .ToArray();
        var devices = request.Devices
            .Select(d => new RegisteredDevice(d.Id, d.Name, d.Host, d.DeviceType))
            .ToArray();
        var payload = new ChatRequest(
            Version: 1,
            Message: request.Message,
            History: history,
            DocumentsDir: request.DocumentsDirectory,
            KnowledgeDir: request.KnowledgeDirectory,
            Attachments: attachments,
            Devices: devices,
            Agent: true);
        return _service.Submit(new Command.ResumeTask(payload, taskId, saved));
    }

    public void Dispose() => _service.Dispose();

    private static SettingsRecord ToSettingsRecord(SettingsModel s) => new(
        s.HistoryLimit,
        s.Temperature,
        s.RepetitionPenalty,
        s.DocumentsDirectory,
        s.KnowledgeDirectory,
        s.ModelPath,
        s.LlmBackend == LlmBackendKind.Apple ? RuntimeLlmBackend.Apple : RuntimeLlmBackend.Llamacpp,
        s.RecentIps.ToArray(),
        s.McpTimeout,
        s.IpVersion,
        s.ConsolePort,
        s.ConsoleBaudRate,
        s.PreloadKnowledge,
        s.PreloadAnalysis,
        s.PreloadRag,
        s.PreloadPlotter,
        s.PreloadBuilder,
        s.PreloadSummarization,
        s.CacheExpiryMinutes,
        s.NCtx,
        s.MaxGen,
        s.PromptKeepTokens,
        s.VisionEnabled,
        s.AutoDryRun,
        s.MmprojPath,
        s.MtpEnabled,
        s.MtpModelPath);

    private static SessionRecord ToRecord(SessionItem item) => new(
        item.Id,
        item.Title,
        item.Messages.Select(m => new SessionMessageRecord(
            m.Id,
            m.Role == MessageRole.User ? ChatRole.User : ChatRole.Assistant,
            m.Text,
            m.AgentGoal,
            m.AgentProgress?.Select(p => new SessionProgressRecord(p.Id, p.Phase, p.NextAction, p.Detail)).ToArray(),
            (m.Attachments ?? Array.Empty<string>()).ToArray(),
            m.ProbeResults?.Select(t => new SessionToolRecord(t.Id, t.Tool, t.Output, t.Succeeded, t.Command, item.Id, m.Id, t.IsHistorical)).ToArray())).ToArray(),
        item.UpdatedAt);

    private static SessionItem FromRecord(SessionRecord record) => new(
        record.Id,
        record.Title,
        record.Messages.Select(m => new ChatMessageItem(
            m.Id,
            m.Role == ChatRole.User ? MessageRole.User : MessageRole.Assistant,
            m.Text,
            m.AgentGoal,
            m.AgentProgress?.Select(p => new SessionProgressItem(p.Id, p.Phase, p.NextAction, p.Detail)).ToArray(),
            m.Attachments,
            m.ProbeResults?.Select(t => new ToolExecutionItem(t.Id, t.Tool, t.Command, t.Output, t.Succeeded, t.IsHistorical ?? false)).ToArray())).ToArray(),
        record.UpdatedAt);

    private static WatchProgram BuildProgram(WatchDraft draft)
    {
        var seconds = ulong.TryParse(draft.Schedule.TrimEnd('s'), out var s) && s > 0 ? s : 60UL;
        var op = draft.Operator switch
        {
            "==" or "eq" => WatchComparisonOperator.Eq,
            "!=" or "ne" => WatchComparisonOperator.Ne,
            ">=" or "gte" => WatchComparisonOperator.Gte,
            "<" or "lt" => WatchComparisonOperator.Lt,
            "<=" or "lte" => WatchComparisonOperator.Lte,
            _ => WatchComparisonOperator.Gt
        };
        return new WatchProgram(
            1,
            new TaskSchedule.Interval(seconds),
            new[]
            {
                new TaskStep("s1", TaskTool.GetState, draft.Target, null, draft.Resource, null, null, null, null, null, null, null, null, null)
            },
            new SuccessRule[]
            {
                new SuccessRule.NumericCompare("s1", "usage", op, draft.Threshold)
            },
            null,
            Array.Empty<OutputExtractor>(),
            null,
            new NotificationPolicy(true, true, false, draft.NotificationMessage));
    }

    private static string FormatSchedule(TaskSchedule schedule) => schedule switch
    {
        TaskSchedule.Interval i when i.EverySeconds % 86400 == 0 => $"{i.EverySeconds / 86400}日ごと",
        TaskSchedule.Interval i when i.EverySeconds % 3600 == 0 => $"{i.EverySeconds / 3600}時間ごと",
        TaskSchedule.Interval i when i.EverySeconds % 60 == 0 => $"{i.EverySeconds / 60}分ごと",
        TaskSchedule.Interval i => $"{i.EverySeconds}秒ごと",
        TaskSchedule.Daily d => $"毎日 {d.Hour:D2}:{d.Minute:D2}",
        TaskSchedule.Weekly w => $"毎週 {w.Hour:D2}:{w.Minute:D2}",
        TaskSchedule.Once o => $"1回限り ({o.RunAt})",
        _ => schedule.ToString() ?? string.Empty
    };

    private static WatchItem FromWatchDefinition(WatchDefinition def)
    {
        var firstStep = def.Ir.Steps.FirstOrDefault();
        var target = firstStep?.Device ?? firstStep?.Host ?? "localhost";
        var resource = firstStep?.Resource ?? firstStep?.Command ?? string.Empty;
        var op = string.Empty;
        var threshold = 0.0;
        if (def.Ir.SuccessRules.OfType<SuccessRule.NumericCompare>().FirstOrDefault() is { } nc)
        {
            op = nc.Operator.ToString();
            threshold = nc.Right;
        }
        var stepSummaries = def.Ir.Steps.Select(s =>
            $"[{s.Device ?? s.Host ?? "localhost"}] {s.Command ?? s.Tool.ToString()}").ToArray();
        var status = def.Status switch
        {
            WatchStatus.Enabled => WatchStatusKind.Enabled,
            WatchStatus.Completed => WatchStatusKind.Completed,
            _ => WatchStatusKind.Paused
        };

        return new WatchItem(
            def.Id,
            def.Name,
            status,
            FormatSchedule(def.Ir.Schedule),
            target,
            resource,
            op,
            threshold,
            def.Ir.Notification.Message,
            def.CreatedAt,
            def.LastRunAt,
            def.LastError,
            def.UnreadNotifications,
            stepSummaries,
            def.History.Select(h => new WatchRunItem(
                h.RunId,
                h.StartedAt,
                h.CompletedAt,
                h.Outcome.ToString(),
                h.JudgmentSource.ToString(),
                h.Confidence,
                h.JudgmentReason,
                h.Steps.Select(st => new WatchStepRunItem(
                    st.StepId, st.Tool.ToString(), st.Target, st.Command, st.Output, st.Error, st.DurationMs)).ToArray(),
                h.Notifications.Select(n => n.Message).ToArray(),
                h.Error,
                h.Answer)).ToArray());
    }

    private static TaskEventModel MapEvent(TaskEvent ev)
    {
        var kind = ev.Kind.ToString();
        return ev.Payload switch
        {
            TaskEventPayload.Lifecycle life => new TaskEventModel(ev.TaskId, ev.Seq, ev.Version, kind, LifecycleText: life.Text),
            TaskEventPayload.Stream stream => new TaskEventModel(ev.TaskId, ev.Seq, ev.Version, kind, StreamText: stream.Text, StreamDone: stream.Done),
            TaskEventPayload.Response resp => new TaskEventModel(ev.TaskId, ev.Seq, ev.Version, kind, ResponseStatus: resp.Status, ResponseText: resp.Text),
            TaskEventPayload.Progress prog => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                Progress: new SessionProgressItem($"{ev.TaskId}:{ev.Seq}", prog.ProgressValue.Phase, prog.ProgressValue.NextAction, prog.ProgressValue.Detail)),
            TaskEventPayload.Approval appr => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                Approval: new ApprovalCardItem(
                    appr.Request.Id,
                    appr.Request.PlanHash,
                    appr.Request.ToolId,
                    appr.Request.Target,
                    appr.Request.Rationale,
                    MapPlanStatus(appr.Request.Status),
                    FormatStructuredValue(appr.Request.Args),
                    appr.Request.Message)),
            TaskEventPayload.OperationExecution exec => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                Execution: new OperationExecutionItem(
                    exec.Result.PlanId,
                    exec.Result.Outcome switch
                    {
                        OperationOutcome.Completed => ExecutionOutcomeKind.Completed,
                        OperationOutcome.Failed => ExecutionOutcomeKind.Failed,
                        OperationOutcome.Cancelled => ExecutionOutcomeKind.Cancelled,
                        _ => ExecutionOutcomeKind.Unknown
                    },
                    exec.Result.Output,
                    exec.Result.Message,
                    exec.Result.BeforeConfig,
                    exec.Result.AfterConfig,
                    exec.Result.Diff)),
            TaskEventPayload.Diagnostic diag => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                Debug: new DebugLogEntry(
                    diag.Record.Timestamp ?? DateTimeOffset.Now.ToString("O", CultureInfo.InvariantCulture),
                    ev.TaskId,
                    ev.Seq,
                    diag.Record.Kind.ToString(),
                    FormatStructuredValue(diag.Record.Data),
                    JsonSerializer.Serialize(new
                    {
                        task_id = ev.TaskId,
                        seq = ev.Seq,
                        version = ev.Version,
                        kind = diag.Record.Kind.ToString(),
                        data = FormatStructuredValue(diag.Record.Data)
                    }))),
            TaskEventPayload.WatchChange changed => new TaskEventModel(ev.TaskId, ev.Seq, ev.Version, kind, WatchChangedId: changed.Change.Id),
            TaskEventPayload.WatchRun run => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                WatchNotifications: run.Result.Record?.Notifications.Select(n => n.Message).ToArray()),
            TaskEventPayload.LockWait lw => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                LockWait: new DeviceLockWaitItem(lw.Wait.Device, lw.Wait.WaitSeconds, lw.Wait.Message)),
            TaskEventPayload.TaskProposal tp => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                TaskProposal: new TaskProposalItem(
                    tp.Proposal.ProposalId,
                    tp.Proposal.Action.ToString(),
                    tp.Proposal.TaskId,
                    tp.Proposal.Name,
                    tp.Proposal.Summary)),
            TaskEventPayload.Data data => new TaskEventModel(
                ev.TaskId, ev.Seq, ev.Version, kind,
                LifecycleText: FormatStructuredValue(data.Value)),
            _ => new TaskEventModel(ev.TaskId, ev.Seq, ev.Version, kind)
        };
    }

    private static PlanStatusKind MapPlanStatus(OperationStatus status) => status switch
    {
        OperationStatus.Pending => PlanStatusKind.Pending,
        OperationStatus.Approved => PlanStatusKind.Approved,
        OperationStatus.Executing => PlanStatusKind.Executing,
        OperationStatus.Executed => PlanStatusKind.Executed,
        OperationStatus.Failed => PlanStatusKind.Failed,
        OperationStatus.Rejected => PlanStatusKind.Rejected,
        _ => PlanStatusKind.Unknown
    };

    private static string FormatStructuredValue(StructuredValue value) => value switch
    {
        StructuredValue.Null => "null",
        StructuredValue.Boolean b => b.Value ? "true" : "false",
        StructuredValue.Text t => t.Value,
        StructuredValue.Integer i => i.Value.ToString(CultureInfo.InvariantCulture),
        StructuredValue.Unsigned u => u.Value.ToString(CultureInfo.InvariantCulture),
        StructuredValue.Float f => f.Value.ToString(CultureInfo.InvariantCulture),
        StructuredValue.Array a => "[" + string.Join(", ", a.Items.Select(FormatStructuredValue)) + "]",
        StructuredValue.Object o => JsonSerializer.Serialize(o.Fields.ToDictionary(kv => kv.Key, kv => FormatStructuredValue(kv.Value))),
        _ => value.ToString() ?? string.Empty
    };
}
