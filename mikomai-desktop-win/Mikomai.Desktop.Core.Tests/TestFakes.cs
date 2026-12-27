using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.Tests;

internal sealed class RecordingToast(List<(string Title, string Message)> items) : INotificationService
{
    public void ShowToast(string title, string message) => items.Add((title, message));
}

internal sealed class FakeMikomaiClient : IMikomaiClient
{
    private int _taskCounter;
    public event Action<TaskEventModel>? EventReceived;

    public string? LastTaskId { get; private set; }
    public string? LastTestTaskId { get; private set; }
    public string? ApprovedPlanId { get; private set; }
    public string? RejectedPlanId { get; private set; }
    public string? ExecutedPlanId { get; private set; }
    public Dictionary<string, (string State, string Result)> TaskStatuses { get; } = new();
    public string? DeterministicRerunTaskId { get; private set; }
    public string? LastChatMessage { get; private set; }
    public ChatSendRequest? LastChatRequest { get; private set; }
    public List<ChatSendRequest> SubmittedChats { get; } = new();
    public IReadOnlyList<string>? LastDispatchDeviceNames { get; private set; }
    public SettingsModel InitialSettings { get; set; } = SettingsModel.Default;
    public ModelStatusModel InitialModelStatus { get; set; } = new(LlmBackendKind.LlamaCpp, ReadinessKind.Available, "model.gguf", null);
    public IReadOnlyList<ConnectionItem> InitialConnections { get; set; } = Array.Empty<ConnectionItem>();
    public List<string> RegisteredSchedules { get; } = new();
    public string? RegisterError { get; set; }
    public Dictionary<string, AgentHistoryDetailItem> Histories { get; } = new();
    public List<SettingsModel> SavedSettingsHistory { get; } = new();
    public List<SettingsModel> ConfigureModelCalls { get; } = new();
    public List<string> CancelledTaskIds { get; } = new();
    public List<string> ResumedTaskIds { get; } = new();
    public (ConnectionItem Connection, string? Password, string? EnablePassword, uint Timeout)? LastTestConnection { get; private set; }
    public ConnectionValidationResult? NextValidationResult { get; set; }

    public void Emit(TaskEventModel ev) => EventReceived?.Invoke(ev);

    public string SubmitChat(ChatSendRequest request)
    {
        _taskCounter++;
        LastChatRequest = request;
        LastChatMessage = request.Message;
        SubmittedChats.Add(request);
        return LastTaskId = $"task-{_taskCounter}";
    }

    public void CancelTask(string taskId) => CancelledTaskIds.Add(taskId);
    public void ResumeTask(string taskId) => ResumedTaskIds.Add(taskId);
    public string SubmitSaveSessions(SessionStateModel state) => "save-sessions";
    public SessionStateModel LoadSessions() => new(Array.Empty<SessionItem>(), null);
    public string SubmitSaveConnections(IReadOnlyList<ConnectionItem> connections) => "save-conn";
    public IReadOnlyList<ConnectionItem> LoadConnections() => InitialConnections;
    public string SubmitUpdateCredentials(string connectionId, string? password, string? enablePassword) => "creds";
    public string SubmitUpdateSnmpCredentials(string connectionId, string? community, string? authPassphrase, string? privPassphrase) => "snmp-creds";

    public string SubmitTestConnection(ConnectionItem connection, string? password, string? enablePassword, uint timeoutSeconds = 15)
    {
        _taskCounter++;
        LastTestConnection = (connection, password, enablePassword, timeoutSeconds);
        return LastTestTaskId = $"test-conn-{_taskCounter}";
    }

    public ConnectionValidationResult ValidateConnection(ConnectionItem connection, string baseDriver = "")
    {
        if (NextValidationResult != null)
        {
            return NextValidationResult;
        }
        var defaultPort = ConnectionProtocolPolicy.DefaultPort(connection.ConnectionType);
        return new ConnectionValidationResult(
            string.IsNullOrWhiteSpace(connection.Host) ? "ホストを入力してください。" : null,
            defaultPort,
            string.IsNullOrWhiteSpace(connection.Port) ? defaultPort : connection.Port,
            string.IsNullOrWhiteSpace(baseDriver) ? connection.DeviceType : baseDriver);
    }

    public ConnectionItem ApplyCredentialFlags(ConnectionItem connection, bool? passwordPresent, bool? enablePresent)
        => connection with
        {
            HasPassword = passwordPresent ?? connection.HasPassword,
            HasEnablePassword = enablePresent ?? connection.HasEnablePassword
        };

    public string SubmitCreateOperationPlan(string connectionId, string proposal, string rationale) => "create-plan";
    public string SubmitApproveOperation(string planId, string planHash)
    {
        ApprovedPlanId = planId;
        TaskStatuses.TryAdd("approve-" + planId, ("Completed", string.Empty));
        return "approve-" + planId;
    }
    public string SubmitRejectOperation(string planId, string planHash)
    {
        RejectedPlanId = planId;
        TaskStatuses.TryAdd("reject-" + planId, ("Completed", string.Empty));
        return "reject-" + planId;
    }
    public string SubmitExecuteApproved(string planId, string planHash) => ExecutedPlanId = planId;
    public (string State, string Result)? GetTaskStatus(string taskId)
        => TaskStatuses.TryGetValue(taskId, out var status) ? status : null;
    public string SubmitReadDevice(string target, IReadOnlyList<string> commands, uint timeoutSeconds = 30) => "read";
    public string SubmitStartWatch() => "start-watch";
    public string SubmitStopWatch() => "stop-watch";
    public string SubmitRunWatch(string watchId) => "run-watch";
    public string SubmitCreateWatch(WatchDraft draft) => "create-watch";
    public string SubmitUpdateWatch(string watchId, WatchDraft draft) => "update-watch";
    public string SubmitSetWatchEnabled(string watchId, bool enabled) => "toggle-watch";
    public string SubmitDeleteWatch(string watchId) => "delete-watch";
    public string SubmitDeleteWatchRun(string watchId, string runId) => "delete-watch-run";
    public string SubmitClearWatchUnread(string watchId) => "clear-watch-unread";
    public IReadOnlyList<WatchItem> LoadWatches() => Array.Empty<WatchItem>();
    public IReadOnlyList<AgentTaskSummaryItem> LoadAgentTasks() => Array.Empty<AgentTaskSummaryItem>();
    public AgentHistoryDetailItem? LoadAgentHistory(string taskId) => Histories.GetValueOrDefault(taskId);
    public string SubmitRerunAgentTaskDeterministic(string taskId) { DeterministicRerunTaskId = taskId; return LastTaskId = "det-task-1"; }
    public string? RegisterTaskFromAgentHistory(string taskId, string scheduleText) { RegisteredSchedules.Add(scheduleText); return RegisterError; }
    public string SubmitDeleteAgentTask(string taskId) => "del-task";
    public string SubmitDeleteAllAgentTasks() => "del-all";
    public IReadOnlyList<OperationAuditItem> LoadOperationAudit() => Array.Empty<OperationAuditItem>();
    public SettingsModel LoadSettings() => InitialSettings;
    public string SubmitSaveSettings(SettingsModel settings) { SavedSettingsHistory.Add(settings); return "save-settings"; }
    public string SubmitConfigureModel(SettingsModel settings)
    {
        ConfigureModelCalls.Add(settings);
        InitialModelStatus = InitialModelStatus with { Readiness = ReadinessKind.Available, ModelPath = settings.ModelPath };
        return "cfg-model";
    }
    public ModelStatusModel LoadModelStatus() => InitialModelStatus;
    public IReadOnlyList<ModelPresetItem> LoadModelPresets() => Array.Empty<ModelPresetItem>();
    public IReadOnlyList<string> LoadDeviceTypes() => new[] { "cisco_ios", "fitelnet_f220" };
    public string ResolveDispatchMode(string message, IReadOnlyList<string> deviceNames) { LastDispatchDeviceNames = deviceNames; return "Agent"; }
    public IReadOnlyList<HostSuggestionItem> SuggestHosts(string query, IReadOnlyList<ConnectionItem> connections, IReadOnlyList<string> recentIps, string localhostLabel, string pastIpsLabel)
        => Mikomai.Desktop.Core.Policies.DeviceCompletionPolicy.SuggestHosts("@" + query, 1 + query.Length, connections, recentIps);
    public IReadOnlyList<string> ExtractRecentHosts(string text)
        => Mikomai.Desktop.Core.Policies.DeviceCompletionPolicy.ExtractRecentHostCandidates(text);
    public IReadOnlyList<string> UpdateRecentHosts(IReadOnlyList<string> hosts, IReadOnlyList<string> current, int limit = 10)
        => Mikomai.Desktop.Core.Policies.DeviceCompletionPolicy.UpdateRecentHosts(hosts, current, limit);
    public IReadOnlyList<ChatMessageItem> SelectHistoryEntries(IReadOnlyList<ChatMessageItem> messages, long turnLimit)
        => Mikomai.Desktop.Core.Policies.ChatHistoryPolicy.SelectEntries(messages, turnLimit);
    public string SubmitResumeTask(ChatSendRequest request, string taskId, bool saved) => LastTaskId = $"resume-{taskId}";
    public void Dispose() { }
}
