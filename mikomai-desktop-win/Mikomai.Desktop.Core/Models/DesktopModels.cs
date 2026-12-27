namespace Mikomai.Desktop.Core.Models;

public enum WorkspacePage
{
    Chat,
    AgentTasks,
    Connections,
    Monitoring,
    Settings
}

public enum RightPaneTab
{
    Diff,
    Execution,
    Logs,
    Debug
}

public enum MessageRole
{
    User,
    Assistant
}

public enum LlmBackendKind
{
    LlamaCpp,
    Apple
}

public enum ReadinessKind
{
    Available,
    NotLoaded,
    Unavailable,
    Unknown
}

public enum PlanStatusKind
{
    Unknown,
    Pending,
    Approved,
    Executing,
    Executed,
    Failed,
    Rejected
}

public enum ExecutionOutcomeKind
{
    Completed,
    Failed,
    Cancelled,
    Unknown
}

public enum WatchStatusKind
{
    Enabled,
    Paused,
    Completed
}

public sealed record SessionProgressItem(
    string Id,
    string Phase,
    string NextAction,
    string Detail);

public sealed record ToolExecutionItem(
    string Id,
    string Tool,
    string Command,
    string Output,
    bool Succeeded,
    bool IsHistorical = false);

public sealed record AttachmentItem(
    string Name,
    string MimeType,
    byte[] Data,
    string? TextContent = null)
{
    public bool IsImage => MimeType.StartsWith("image/", StringComparison.OrdinalIgnoreCase);
}

public sealed record ChatMessageItem(
    string Id,
    MessageRole Role,
    string Text,
    string? AgentGoal = null,
    IReadOnlyList<SessionProgressItem>? AgentProgress = null,
    IReadOnlyList<string>? Attachments = null,
    IReadOnlyList<ToolExecutionItem>? ProbeResults = null);

public sealed record SessionItem(
    string Id,
    string Title,
    IReadOnlyList<ChatMessageItem> Messages,
    double UpdatedAt);

public sealed record SessionStateModel(
    IReadOnlyList<SessionItem> Sessions,
    string? ActiveSessionId);

public sealed record ApprovalCardItem(
    string PlanId,
    string PlanHash,
    string ToolId,
    string? Target,
    string Rationale,
    PlanStatusKind Status,
    string ArgsSummary,
    string Message);

public sealed record OperationExecutionItem(
    string PlanId,
    ExecutionOutcomeKind Outcome,
    string Output,
    string Message,
    string? BeforeConfig,
    string? AfterConfig,
    IReadOnlyList<string> DiffLines);

public sealed record SnmpConfigItem(
    bool Enabled = false,
    string Version = "v2c",
    string Port = "161",
    string SecurityLevel = "authPriv",
    string Username = "",
    string AuthProtocol = "SHA256",
    string PrivProtocol = "AES128",
    string ContextName = "",
    bool HasCommunity = false,
    bool HasAuthPassphrase = false,
    bool HasPrivPassphrase = false);

public sealed record ConnectionItem(
    string Id,
    string? SourceId,
    string Name,
    string Host,
    string Port,
    string ConnectionType,
    string Username,
    string DeviceType,
    bool HasPassword,
    bool HasEnablePassword,
    SnmpConfigItem? Snmp = null,
    bool SnmpPrompted = false)
{
    public string DisplaySubtitle => string.IsNullOrWhiteSpace(Host)
        ? ConnectionType
        : $"{ConnectionType} · {Host}{(string.IsNullOrWhiteSpace(Port) ? "" : $":{Port}")}{(Snmp?.Enabled == true ? $" · SNMP {Snmp.Version}" : "")}";
}

public sealed record WatchStepRunItem(
    string StepId,
    string Tool,
    string Target,
    string Command,
    string Output,
    string? Error,
    ulong DurationMs);

public sealed record WatchRunItem(
    string RunId,
    string StartedAt,
    string CompletedAt,
    string Outcome,
    string JudgmentSource,
    float? Confidence,
    string JudgmentReason,
    IReadOnlyList<WatchStepRunItem> Steps,
    IReadOnlyList<string> Notifications,
    string? Error,
    string? Answer = null)
{
    public string DisplaySummary => string.IsNullOrWhiteSpace(Answer) ? JudgmentReason : Answer;
}

public sealed record WatchItem(
    string Id,
    string Name,
    WatchStatusKind Status,
    string Schedule,
    string Target,
    string Resource,
    string ThresholdOperator,
    double ThresholdValue,
    string NotificationText,
    string CreatedAt,
    string? LastRunAt,
    string? LastError,
    uint UnreadNotifications,
    IReadOnlyList<string> StepSummaries,
    IReadOnlyList<WatchRunItem> History)
{
    public bool IsEnabled => Status == WatchStatusKind.Enabled;
    public bool CanToggle => Status != WatchStatusKind.Completed;
    public string StatusLabel => Status switch
    {
        WatchStatusKind.Enabled => "有効",
        WatchStatusKind.Paused => "一時停止",
        WatchStatusKind.Completed => "完了",
        _ => "不明"
    };
}

public sealed record AgentTaskSummaryItem(
    string TaskId,
    string StartedAt,
    string Goal,
    string LastEventAt,
    ulong EventCount,
    string StatusText,
    bool CanRegisterTask = false);

public sealed record AgentHistoryDetailItem(
    string TaskId,
    string Goal,
    string InitialPrompt,
    bool CanRegisterTask,
    int DeterministicStepCount);

public sealed record OperationAuditItem(
    string Id,
    string Timestamp,
    string ToolId,
    string? Target,
    string OperationClass,
    string Outcome,
    string DetailsSummary,
    string IntegrityHash);

public sealed record DebugLogEntry(
    string Timestamp,
    string TaskId,
    ulong Seq,
    string Kind,
    string Summary,
    string RawJson);

public sealed record DiffLineItem(
    int LineNumber,
    string Prefix,
    string Content,
    DiffLineKind Kind);

public enum DiffLineKind
{
    Context,
    Added,
    Removed,
    Header
}

public sealed record ModelStatusModel(
    LlmBackendKind Backend,
    ReadinessKind Readiness,
    string? ModelPath,
    string? Reason);

public sealed record ModelPresetItem(
    string Id,
    string Name,
    string Repo,
    string Filename,
    string? MmprojFilename,
    string? MtpFilename = null);

public sealed record SettingsModel(
    long HistoryLimit,
    double Temperature,
    double RepetitionPenalty,
    string? DocumentsDirectory,
    string? KnowledgeDirectory,
    string? ModelPath,
    LlmBackendKind LlmBackend,
    IReadOnlyList<string> RecentIps,
    long? McpTimeout,
    string? IpVersion,
    string? ConsolePort,
    long? ConsoleBaudRate,
    bool PreloadKnowledge,
    bool PreloadAnalysis,
    bool PreloadRag,
    bool PreloadPlotter,
    bool PreloadBuilder,
    bool PreloadSummarization,
    long? CacheExpiryMinutes,
    long NCtx,
    long MaxGen,
    long PromptKeepTokens,
    bool VisionEnabled,
    bool AutoDryRun,
    string? MmprojPath,
    bool MtpEnabled = true,
    string? MtpModelPath = null)
{
    public static SettingsModel Default { get; } = new(
        HistoryLimit: 5,
        Temperature: 0.0,
        RepetitionPenalty: 1.1,
        DocumentsDirectory: null,
        KnowledgeDirectory: null,
        ModelPath: null,
        LlmBackend: LlmBackendKind.LlamaCpp,
        RecentIps: Array.Empty<string>(),
        McpTimeout: 30,
        IpVersion: "auto",
        ConsolePort: null,
        ConsoleBaudRate: 9600,
        PreloadKnowledge: false,
        PreloadAnalysis: false,
        PreloadRag: false,
        PreloadPlotter: false,
        PreloadBuilder: false,
        PreloadSummarization: false,
        CacheExpiryMinutes: 10,
        NCtx: 8192,
        MaxGen: 2048,
        PromptKeepTokens: 500,
        VisionEnabled: false,
        AutoDryRun: false,
        MmprojPath: null,
        MtpEnabled: true,
        MtpModelPath: null);
}

public sealed record HostSuggestionItem(
    string Hostname,
    string Detail);

public sealed record QueuedChatSubmissionItem(
    string Id,
    string SessionId,
    string Prompt,
    IReadOnlyList<AttachmentItem> Attachments);

public sealed record ConnectionValidationResult(
    string? ErrorMessage,
    string DefaultPort,
    string EffectivePort,
    string Driver);

public sealed record ConnectionTestResultItem(
    bool Succeeded,
    bool Cancelled,
    string Message);

public sealed record DeviceLockWaitItem(
    string Device,
    ulong WaitSeconds,
    string Message);

public sealed record TaskProposalItem(
    string ProposalId,
    string Action,
    string? TaskId,
    string Name,
    string Summary);

public sealed record TaskEventModel(
    string TaskId,
    ulong Seq,
    uint Version,
    string Kind,
    string? LifecycleText = null,
    string? StreamText = null,
    bool StreamDone = false,
    int? ResponseStatus = null,
    string? ResponseText = null,
    SessionProgressItem? Progress = null,
    ApprovalCardItem? Approval = null,
    OperationExecutionItem? Execution = null,
    DebugLogEntry? Debug = null,
    string? WatchChangedId = null,
    IReadOnlyList<string>? WatchNotifications = null,
    DeviceLockWaitItem? LockWait = null,
    TaskProposalItem? TaskProposal = null);

public sealed record ChatSendRequest(
    string Message,
    IReadOnlyList<ChatMessageItem> History,
    string DocumentsDirectory,
    string KnowledgeDirectory,
    IReadOnlyList<AttachmentItem> Attachments,
    IReadOnlyList<ConnectionItem> Devices,
    bool UseAgent);

public sealed record WatchDraft(
    string Name,
    string Schedule,
    string Target,
    string Resource,
    string Operator,
    double Threshold,
    string NotificationMessage);
