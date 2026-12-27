using Mikomai.Desktop.Core.Models;

namespace Mikomai.Desktop.Core.Services;

public interface IMikomaiClient : IDisposable
{
    event Action<TaskEventModel>? EventReceived;

    string SubmitChat(ChatSendRequest request);
    void CancelTask(string taskId);
    void ResumeTask(string taskId);

    string SubmitSaveSessions(SessionStateModel state);
    SessionStateModel LoadSessions();

    string SubmitSaveConnections(IReadOnlyList<ConnectionItem> connections);
    IReadOnlyList<ConnectionItem> LoadConnections();
    string SubmitUpdateCredentials(string connectionId, string? password, string? enablePassword);
    string SubmitUpdateSnmpCredentials(string connectionId, string? community, string? authPassphrase, string? privPassphrase);
    string SubmitTestConnection(ConnectionItem connection, string? password, string? enablePassword, uint timeoutSeconds = 15);
    ConnectionValidationResult ValidateConnection(ConnectionItem connection, string baseDriver = "");
    ConnectionItem ApplyCredentialFlags(ConnectionItem connection, bool? passwordPresent, bool? enablePresent);

    string SubmitCreateOperationPlan(string connectionId, string proposal, string rationale);
    string SubmitApproveOperation(string planId, string planHash);
    string SubmitRejectOperation(string planId, string planHash);
    string SubmitExecuteApproved(string planId, string planHash);
    (string State, string Result)? GetTaskStatus(string taskId);

    string SubmitReadDevice(string target, IReadOnlyList<string> commands, uint timeoutSeconds = 30);

    string SubmitStartWatch();
    string SubmitStopWatch();
    string SubmitRunWatch(string watchId);
    string SubmitCreateWatch(WatchDraft draft);
    string SubmitUpdateWatch(string watchId, WatchDraft draft);
    string SubmitSetWatchEnabled(string watchId, bool enabled);
    string SubmitDeleteWatch(string watchId);
    string SubmitDeleteWatchRun(string watchId, string runId);
    string SubmitClearWatchUnread(string watchId);
    IReadOnlyList<WatchItem> LoadWatches();

    IReadOnlyList<AgentTaskSummaryItem> LoadAgentTasks();
    AgentHistoryDetailItem? LoadAgentHistory(string taskId);
    string SubmitRerunAgentTaskDeterministic(string taskId);
    string? RegisterTaskFromAgentHistory(string taskId, string scheduleText);
    string SubmitDeleteAgentTask(string taskId);
    string SubmitDeleteAllAgentTasks();
    IReadOnlyList<OperationAuditItem> LoadOperationAudit();

    SettingsModel LoadSettings();
    string SubmitSaveSettings(SettingsModel settings);
    string SubmitConfigureModel(SettingsModel settings);
    ModelStatusModel LoadModelStatus();
    IReadOnlyList<ModelPresetItem> LoadModelPresets();
    IReadOnlyList<string> LoadDeviceTypes();
    string ResolveDispatchMode(string message, IReadOnlyList<string> deviceNames);
    IReadOnlyList<HostSuggestionItem> SuggestHosts(string query, IReadOnlyList<ConnectionItem> connections, IReadOnlyList<string> recentIps, string localhostLabel, string pastIpsLabel);
    IReadOnlyList<string> ExtractRecentHosts(string text);
    IReadOnlyList<string> UpdateRecentHosts(IReadOnlyList<string> hosts, IReadOnlyList<string> current, int limit = 10);
    IReadOnlyList<ChatMessageItem> SelectHistoryEntries(IReadOnlyList<ChatMessageItem> messages, long turnLimit);
    string SubmitResumeTask(ChatSendRequest request, string taskId, bool saved);
}
