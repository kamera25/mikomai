using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class MainViewModel : ObservableObject, IDisposable
{
    private readonly IMikomaiClient _client;
    private readonly IDispatcherService _dispatcher;
    private readonly INotificationService _notifications;
    private readonly HashSet<(string TaskId, ulong Seq)> _seenEvents = new();
    private readonly List<SessionProgressItem> _activeProgress = new();
    private string? _activeChatTaskId;
    private string? _streamingMessageId;

    public ObservableCollection<SessionItem> Sessions { get; } = new();
    public ObservableCollection<ChatMessageItem> Messages { get; } = new();
    public ObservableCollection<AttachmentItem> PendingAttachments { get; } = new();
    public ObservableCollection<string> DeviceSuggestions { get; } = new();
    public ObservableCollection<ApprovalCardItem> PendingApprovals { get; } = new();
    public ObservableCollection<SessionProgressItem> ActiveProgress { get; } = new();
    public ObservableCollection<DiffLineItem> DiffLines { get; } = new();
    public ObservableCollection<string> ExecutionLines { get; } = new();
    public ObservableCollection<string> LogLines { get; } = new();
    public ObservableCollection<DebugLogEntry> DebugEntries { get; } = new();
    public ObservableCollection<ConnectionItem> Connections { get; } = new();
    public ObservableCollection<WatchItem> Watches { get; } = new();
    public ObservableCollection<AgentTaskSummaryItem> AgentTasks { get; } = new();
    public ObservableCollection<OperationAuditItem> AuditRecords { get; } = new();
    public ObservableCollection<ModelPresetItem> ModelPresets { get; } = new();
    public ObservableCollection<string> DeviceTypes { get; } = new();
    public ObservableCollection<string> LegacyLocations { get; } = new();

    public ChatScrollFollowState ScrollFollow { get; } = new();

    [ObservableProperty] private WorkspacePage _currentPage = WorkspacePage.Chat;
    [ObservableProperty] private RightPaneTab _selectedRightTab = RightPaneTab.Diff;
    [ObservableProperty] private bool _isSidebarVisible = true;
    [ObservableProperty] private double _sidebarWidth = PaneLayoutPolicy.DefaultSidebarWidth;
    [ObservableProperty] private bool _isRightPaneVisible = true;
    [ObservableProperty] private double _rightPaneWidth = PaneLayoutPolicy.DefaultRightPaneWidth;

    [ObservableProperty] private string? _activeSessionId;
    [ObservableProperty] private string _composerText = string.Empty;
    [ObservableProperty] private int _composerCaretIndex;
    [ObservableProperty] private bool _isSending;
    [ObservableProperty] private bool _isWatchRunning;
    [ObservableProperty] private string? _statusBanner;
    [ObservableProperty] private string? _errorBanner;
    [ObservableProperty] private bool _isRenamingSession;
    [ObservableProperty] private string _renameDraft = string.Empty;

    [ObservableProperty] private SettingsModel _settings = SettingsModel.Default;
    [ObservableProperty] private ModelStatusModel _modelStatus = new(LlmBackendKind.LlamaCpp, ReadinessKind.Unknown, null, null);
    [ObservableProperty] private ConnectionItem? _selectedConnection;
    [ObservableProperty] private WatchItem? _selectedWatch;
    [ObservableProperty] private AgentTaskSummaryItem? _selectedAgentTask;

    public MainViewModel(
        IMikomaiClient client,
        IDispatcherService? dispatcher = null,
        INotificationService? notifications = null)
    {
        _client = client;
        _dispatcher = dispatcher ?? ImmediateDispatcherService.Instance;
        _notifications = notifications ?? NoOpNotificationService.Instance;
        _client.EventReceived += OnClientEvent;
    }

    public void Initialize()
    {
        try
        {
            Settings = _client.LoadSettings();
            ModelStatus = _client.LoadModelStatus();
            ReplaceAll(ModelPresets, _client.LoadModelPresets());
            ReplaceAll(DeviceTypes, _client.LoadDeviceTypes());
            ReplaceAll(LegacyLocations, _client.LoadLegacyLocations());
            ReplaceAll(Connections, _client.LoadConnections());
            ReplaceAll(Watches, _client.LoadWatches());
            ReplaceAll(AgentTasks, _client.LoadAgentTasks());
            ReplaceAll(AuditRecords, _client.LoadOperationAudit());

            var sessionState = _client.LoadSessions();
            ReplaceAll(Sessions, sessionState.Sessions);
            if (Sessions.Count == 0)
            {
                CreateNewSession();
            }
            else
            {
                var target = sessionState.ActiveSessionId is { } activeId && Sessions.Any(s => s.Id == activeId)
                    ? activeId
                    : Sessions[0].Id;
                SelectSession(target);
            }
        }
        catch (Exception ex)
        {
            ErrorBanner = $"初期化エラー: {ex.Message}";
            LogLines.Add($"[{DateTimeOffset.Now:HH:mm:ss}] 初期化エラー: {ex.Message}");
        }
    }

    [RelayCommand]
    public void NavigateTo(WorkspacePage page) => CurrentPage = page;

    [RelayCommand]
    public void SelectRightTab(RightPaneTab tab)
    {
        SelectedRightTab = tab;
        IsRightPaneVisible = true;
    }

    [RelayCommand]
    public void ToggleSidebar() => IsSidebarVisible = !IsSidebarVisible;

    [RelayCommand]
    public void ToggleRightPane() => IsRightPaneVisible = !IsRightPaneVisible;

    public void ApplySidebarResize(double requestedWidth)
    {
        var (width, collapsed) = PaneLayoutPolicy.ResizeSidebar(requestedWidth);
        SidebarWidth = width;
        IsSidebarVisible = !collapsed;
    }

    public void ApplyRightPaneResize(double requestedWidth)
    {
        var (width, collapsed) = PaneLayoutPolicy.ResizeRightPane(requestedWidth);
        RightPaneWidth = width;
        IsRightPaneVisible = !collapsed;
    }

    [RelayCommand]
    public void CreateNewSession()
    {
        var id = Guid.NewGuid().ToString();
        var session = new SessionItem(id, "新しい会話", Array.Empty<ChatMessageItem>(), DateTimeOffset.UtcNow.ToUnixTimeSeconds());
        Sessions.Insert(0, session);
        ActiveSessionId = id;
        Messages.Clear();
        ActiveProgress.Clear();
        _activeProgress.Clear();
        CurrentPage = WorkspacePage.Chat;
        PersistSessions();
    }

    [RelayCommand]
    public void SelectSession(string sessionId)
    {
        var session = Sessions.FirstOrDefault(s => s.Id == sessionId);
        if (session == null)
        {
            return;
        }
        ActiveSessionId = session.Id;
        ReplaceAll(Messages, session.Messages);
        IsRenamingSession = false;
        CurrentPage = WorkspacePage.Chat;
        PersistSessions();
    }

    [RelayCommand]
    public void BeginRenameActiveSession()
    {
        var session = Sessions.FirstOrDefault(s => s.Id == ActiveSessionId);
        if (session == null)
        {
            return;
        }
        RenameDraft = session.Title;
        IsRenamingSession = true;
    }

    [RelayCommand]
    public void CommitRenameSession()
    {
        if (ActiveSessionId == null || string.IsNullOrWhiteSpace(RenameDraft))
        {
            IsRenamingSession = false;
            return;
        }
        UpdateSession(ActiveSessionId, s => s with { Title = RenameDraft.Trim(), UpdatedAt = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
        IsRenamingSession = false;
        PersistSessions();
    }

    [RelayCommand]
    public void CancelRenameSession() => IsRenamingSession = false;

    [RelayCommand]
    public void DeleteSession(string sessionId)
    {
        var index = Sessions.ToList().FindIndex(s => s.Id == sessionId);
        if (index < 0)
        {
            return;
        }
        Sessions.RemoveAt(index);
        if (Sessions.Count == 0)
        {
            CreateNewSession();
            return;
        }
        if (ActiveSessionId == sessionId)
        {
            SelectSession(Sessions[Math.Min(index, Sessions.Count - 1)].Id);
        }
        PersistSessions();
    }

    public void UpdateComposerSuggestions(int caretIndex)
    {
        ComposerCaretIndex = caretIndex;
        ReplaceAll(DeviceSuggestions, DeviceCompletionPolicy.Suggest(ComposerText, caretIndex, Connections));
    }

    public void AcceptSuggestion(string suggestion)
    {
        var (text, caret) = DeviceCompletionPolicy.ApplyCompletion(ComposerText, ComposerCaretIndex, suggestion);
        ComposerText = text;
        ComposerCaretIndex = caret;
        DeviceSuggestions.Clear();
    }

    public void AddAttachment(AttachmentItem attachment) => PendingAttachments.Add(attachment);

    [RelayCommand]
    public void RemoveAttachment(string name)
    {
        var target = PendingAttachments.FirstOrDefault(a => a.Name == name);
        if (target != null)
        {
            PendingAttachments.Remove(target);
        }
    }

    [RelayCommand]
    public void SendMessage()
    {
        var message = ComposerText.Trim();
        if (string.IsNullOrEmpty(message) && PendingAttachments.Count == 0)
        {
            return;
        }
        if (ActiveSessionId == null)
        {
            CreateNewSession();
        }

        ErrorBanner = null;
        var historySnapshot = ChatHistoryPolicy.SelectEntries(Messages, Settings.HistoryLimit);
        var attachments = PendingAttachments.ToArray();
        var userMessage = new ChatMessageItem(
            Guid.NewGuid().ToString(),
            MessageRole.User,
            message,
            Attachments: attachments.Select(a => a.Name).ToArray());

        Messages.Add(userMessage);
        if (Messages.Count == 1 && !string.IsNullOrWhiteSpace(message))
        {
            var title = message.Length > 28 ? message[..28] + "…" : message;
            UpdateSession(ActiveSessionId!, s => s with { Title = title });
        }
        SyncActiveSessionMessages();
        ComposerText = string.Empty;
        PendingAttachments.Clear();
        DeviceSuggestions.Clear();
        ScrollFollow.OnUserSentMessage();

        var useAgent = false;
        try
        {
            var deviceNames = Connections
                .SelectMany(c => new[] { c.Name, c.Host })
                .Where(v => !string.IsNullOrWhiteSpace(v))
                .Distinct(StringComparer.OrdinalIgnoreCase)
                .ToArray();
            var mode = _client.ResolveDispatchMode(message, deviceNames);
            useAgent = string.Equals(mode, "Agent", StringComparison.OrdinalIgnoreCase);
        }
        catch
        {
            useAgent = false;
        }

        _streamingMessageId = Guid.NewGuid().ToString();
        Messages.Add(new ChatMessageItem(_streamingMessageId, MessageRole.Assistant, string.Empty, useAgent ? message : null));
        _activeProgress.Clear();
        ActiveProgress.Clear();
        IsSending = true;

        try
        {
            _activeChatTaskId = _client.SubmitChat(new ChatSendRequest(
                message,
                historySnapshot,
                Settings.DocumentsDirectory ?? string.Empty,
                Settings.KnowledgeDirectory ?? string.Empty,
                attachments,
                Connections.ToArray(),
                useAgent));
            LogLines.Add($"[{DateTimeOffset.Now:HH:mm:ss}] タスク開始: {_activeChatTaskId} ({(useAgent ? "Agent" : "Worker")})");
        }
        catch (Exception ex)
        {
            IsSending = false;
            ErrorBanner = $"送信エラー: {ex.Message}";
            ReplaceMessage(_streamingMessageId, m => m with { Text = $"エラー: {ex.Message}" });
            _streamingMessageId = null;
        }
    }

    [RelayCommand]
    public void CancelActiveTask()
    {
        if (string.IsNullOrEmpty(_activeChatTaskId))
        {
            return;
        }
        try
        {
            _client.CancelTask(_activeChatTaskId);
            StatusBanner = "キャンセルを要求しました…";
        }
        catch (Exception ex)
        {
            ErrorBanner = $"キャンセル失敗: {ex.Message}";
        }
    }

    [RelayCommand]
    public void ApproveOperation(ApprovalCardItem card)
    {
        try
        {
            _client.SubmitApproveOperation(card.PlanId, card.PlanHash);
            UpdateApprovalStatus(card.PlanId, PlanStatusKind.Approved);
            StatusBanner = $"計画 {card.PlanId} を承認しました。実行を開始します。";
            _client.SubmitExecuteApproved(card.PlanId, card.PlanHash);
        }
        catch (Exception ex)
        {
            ErrorBanner = $"承認エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void RejectOperation(ApprovalCardItem card)
    {
        UpdateApprovalStatus(card.PlanId, PlanStatusKind.Rejected);
        StatusBanner = $"計画 {card.PlanId} を却下しました。";
    }

    public void SaveConnection(ConnectionItem item, string? password, string? enablePassword)
    {
        var existingIndex = Connections.ToList().FindIndex(c => c.Id == item.Id);
        var updated = item with
        {
            HasPassword = !string.IsNullOrEmpty(password) || item.HasPassword,
            HasEnablePassword = !string.IsNullOrEmpty(enablePassword) || item.HasEnablePassword
        };
        if (existingIndex >= 0)
        {
            Connections[existingIndex] = updated;
        }
        else
        {
            Connections.Add(updated);
        }
        try
        {
            _client.SubmitSaveConnections(Connections.ToArray());
            if (password != null || enablePassword != null)
            {
                _client.SubmitUpdateCredentials(updated.Id, password, enablePassword);
            }
            StatusBanner = $"接続「{updated.Name}」を保存しました。";
        }
        catch (Exception ex)
        {
            ErrorBanner = $"接続保存エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void DeleteConnection(string connectionId)
    {
        var target = Connections.FirstOrDefault(c => c.Id == connectionId);
        if (target == null)
        {
            return;
        }
        Connections.Remove(target);
        try
        {
            _client.SubmitSaveConnections(Connections.ToArray());
            StatusBanner = $"接続「{target.Name}」を削除しました。";
        }
        catch (Exception ex)
        {
            ErrorBanner = $"接続削除エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void ToggleWatchScheduler()
    {
        try
        {
            if (IsWatchRunning)
            {
                _client.SubmitStopWatch();
                IsWatchRunning = false;
                StatusBanner = "監視スケジューラを停止しました。";
            }
            else
            {
                _client.SubmitStartWatch();
                IsWatchRunning = true;
                StatusBanner = "監視スケジューラを開始しました。";
            }
        }
        catch (Exception ex)
        {
            ErrorBanner = $"監視制御エラー: {ex.Message}";
        }
    }

    public void CreateWatch(WatchDraft draft)
    {
        try
        {
            _client.SubmitCreateWatch(draft);
            ReplaceAll(Watches, _client.LoadWatches());
            StatusBanner = $"監視「{draft.Name}」を作成しました。";
        }
        catch (Exception ex)
        {
            ErrorBanner = $"監視作成エラー: {ex.Message}";
        }
    }

    public void SetWatchEnabled(string watchId, bool enabled)
    {
        try
        {
            _client.SubmitSetWatchEnabled(watchId, enabled);
            ReplaceAll(Watches, _client.LoadWatches());
        }
        catch (Exception ex)
        {
            ErrorBanner = $"監視更新エラー: {ex.Message}";
        }
    }

    public void RunWatchNow(string watchId)
    {
        try
        {
            _client.SubmitRunWatch(watchId);
            StatusBanner = "監視タスクを即時実行しました。";
        }
        catch (Exception ex)
        {
            ErrorBanner = $"監視実行エラー: {ex.Message}";
        }
    }

    public void DeleteWatch(string watchId)
    {
        try
        {
            _client.SubmitDeleteWatch(watchId);
            ReplaceAll(Watches, _client.LoadWatches());
        }
        catch (Exception ex)
        {
            ErrorBanner = $"タスク削除エラー: {ex.Message}";
        }
    }

    public void DeleteWatchRun(string watchId, string runId)
    {
        try
        {
            _client.SubmitDeleteWatchRun(watchId, runId);
            ReplaceAll(Watches, _client.LoadWatches());
        }
        catch (Exception ex)
        {
            ErrorBanner = $"実行ログ削除エラー: {ex.Message}";
        }
    }

    public void ClearWatchUnread(string watchId)
    {
        try
        {
            _client.SubmitClearWatchUnread(watchId);
            ReplaceAll(Watches, _client.LoadWatches());
        }
        catch (Exception ex)
        {
            ErrorBanner = $"既読更新エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void RefreshAgentTasks()
    {
        try
        {
            ReplaceAll(AgentTasks, _client.LoadAgentTasks());
            ReplaceAll(AuditRecords, _client.LoadOperationAudit());
        }
        catch (Exception ex)
        {
            ErrorBanner = $"履歴取得エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void DeleteAgentTask(string taskId)
    {
        try
        {
            _client.SubmitDeleteAgentTask(taskId);
            RefreshAgentTasks();
        }
        catch (Exception ex)
        {
            ErrorBanner = $"タスク削除エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void DeleteAllAgentTasks()
    {
        try
        {
            _client.SubmitDeleteAllAgentTasks();
            RefreshAgentTasks();
        }
        catch (Exception ex)
        {
            ErrorBanner = $"履歴全削除エラー: {ex.Message}";
        }
    }

    [RelayCommand]
    public void RerunAgentTask(string taskId)
    {
        try
        {
            var history = _client.LoadAgentHistory(taskId);
            if (history == null)
            {
                ErrorBanner = "履歴を読み込めませんでした。";
                return;
            }
            var prompt = string.IsNullOrWhiteSpace(history.InitialPrompt) ? history.Goal : history.InitialPrompt.Trim();
            if (history.CanRegisterTask)
            {
                CreateNewSession();
                ErrorBanner = null;
                var userMessage = new ChatMessageItem(Guid.NewGuid().ToString(), MessageRole.User, prompt);
                var assistantMessage = new ChatMessageItem(Guid.NewGuid().ToString(), MessageRole.Assistant, "決定的な再実行を実行中...");
                Messages.Add(userMessage);
                Messages.Add(assistantMessage);
                var title = prompt.Length > 28 ? prompt[..28] + "…" : prompt;
                UpdateSession(ActiveSessionId!, s => s with { Title = title });
                SyncActiveSessionMessages();
                _streamingMessageId = assistantMessage.Id;
                _activeChatTaskId = _client.SubmitRerunAgentTaskDeterministic(taskId);
                IsSending = true;
                StatusBanner = "決定的な再実行を実行中…";
                PersistSessions();
                return;
            }
            CreateNewSession();
            ComposerText = prompt;
            SendMessage();
        }
        catch (Exception ex)
        {
            ErrorBanner = $"再実行エラー: {ex.Message}";
        }
    }

    private readonly Queue<(string TaskId, string Goal, string ScheduleText)> _taskRegistrationQueue = new();
    private bool _isProcessingTaskRegistrationQueue;
    public Task TaskRegistrationDrainTask { get; private set; } = Task.CompletedTask;

    public string? EnqueueTaskRegistration(string taskId, string goal, string scheduleText)
    {
        var trimmed = scheduleText.Trim();
        if (string.IsNullOrEmpty(trimmed))
        {
            return "頻度を解釈できませんでした。例: 5分ごと / 毎日 09:00 / 毎週月曜 10:00";
        }
        int pendingCount;
        lock (_taskRegistrationQueue)
        {
            _taskRegistrationQueue.Enqueue((taskId, goal, trimmed));
            pendingCount = _taskRegistrationQueue.Count + (_isProcessingTaskRegistrationQueue ? 1 : 0);
        }
        ErrorBanner = null;
        StatusBanner = $"タスク「{goal}」の登録を受け付けました（キュー処理中: {pendingCount}件）。";
        StartNextTaskRegistration();
        return null;
    }

    private void StartNextTaskRegistration()
    {
        (string TaskId, string Goal, string ScheduleText) item;
        lock (_taskRegistrationQueue)
        {
            if (_isProcessingTaskRegistrationQueue || _taskRegistrationQueue.Count == 0)
            {
                return;
            }
            _isProcessingTaskRegistrationQueue = true;
            item = _taskRegistrationQueue.Dequeue();
        }
        TaskRegistrationDrainTask = Task.Run(() =>
        {
            var error = _client.RegisterTaskFromAgentHistory(item.TaskId, item.ScheduleText);
            _dispatcher.RunOnUIThread(() =>
            {
                lock (_taskRegistrationQueue)
                {
                    _isProcessingTaskRegistrationQueue = false;
                }
                if (error == null)
                {
                    var message = $"タスク「{item.Goal}」を登録しました。";
                    ErrorBanner = null;
                    StatusBanner = message;
                    ReplaceAll(Watches, _client.LoadWatches());
                    _notifications.ShowToast("タスクを登録しました", message);
                }
                else
                {
                    var message = $"タスク「{item.Goal}」の登録に失敗しました: {error}";
                    ErrorBanner = message;
                    StatusBanner = null;
                    _notifications.ShowToast("タスク登録に失敗しました", error);
                }
                StartNextTaskRegistration();
            });
        });
    }

    [RelayCommand]
    public void SaveSettings(SettingsModel updated)
    {
        Settings = updated;
        try
        {
            _client.SubmitSaveSettings(updated);
            _client.SubmitConfigureModel(updated);
            ModelStatus = _client.LoadModelStatus();
            StatusBanner = "設定を保存しました。";
        }
        catch (Exception ex)
        {
            ErrorBanner = $"設定保存エラー: {ex.Message}";
        }
    }

    public void Dispose()
    {
        _client.EventReceived -= OnClientEvent;
        _client.Dispose();
    }

    private void OnClientEvent(TaskEventModel ev)
    {
        _dispatcher.RunOnUIThread(() => ApplyEvent(ev));
    }

    private void ApplyEvent(TaskEventModel ev)
    {
        if (!_seenEvents.Add((ev.TaskId, ev.Seq)))
        {
            return;
        }

        if (ev.Debug != null)
        {
            DebugEntries.Add(ev.Debug);
        }

        if (!string.IsNullOrEmpty(ev.LifecycleText))
        {
            LogLines.Add($"[{DateTimeOffset.Now:HH:mm:ss}] [{ev.Kind}] {ev.LifecycleText}");
        }

        if (ev.Progress != null && ev.TaskId == _activeChatTaskId)
        {
            _activeProgress.Add(ev.Progress);
            ActiveProgress.Add(ev.Progress);
        }

        if (ev.Approval != null)
        {
            PendingApprovals.Add(ev.Approval);
            _notifications.ShowToast("承認が必要です", $"{ev.Approval.Target ?? ev.Approval.ToolId}: {ev.Approval.Rationale}");
        }

        if (ev.Execution != null)
        {
            ExecutionLines.Add($"--- 計画 {ev.Execution.PlanId} ({ev.Execution.Outcome}) ---");
            if (!string.IsNullOrEmpty(ev.Execution.Output))
            {
                ExecutionLines.Add(ev.Execution.Output);
            }
            if (ev.Execution.DiffLines.Count > 0)
            {
                ReplaceAll(DiffLines, UnifiedDiffFormatter.Parse(ev.Execution.DiffLines));
                SelectedRightTab = RightPaneTab.Diff;
                IsRightPaneVisible = true;
            }
            UpdateApprovalStatus(
                ev.Execution.PlanId,
                ev.Execution.Outcome == ExecutionOutcomeKind.Completed ? PlanStatusKind.Executed : PlanStatusKind.Failed);
            ReplaceAll(AuditRecords, _client.LoadOperationAudit());
        }

        if (ev.WatchChangedId != null)
        {
            ReplaceAll(Watches, _client.LoadWatches());
        }

        if (ev.WatchNotifications is { Count: > 0 })
        {
            foreach (var note in ev.WatchNotifications)
            {
                _notifications.ShowToast("Mikomai 監視通知", note);
                LogLines.Add($"[{DateTimeOffset.Now:HH:mm:ss}] [Watch通知] {note}");
            }
            ReplaceAll(Watches, _client.LoadWatches());
        }

        if (ev.StreamText != null && ev.TaskId == _activeChatTaskId && _streamingMessageId != null)
        {
            ReplaceMessage(_streamingMessageId, m => m with
            {
                Text = m.Text == "決定的な再実行を実行中..." ? ev.StreamText : m.Text + ev.StreamText
            });
        }

        if (ev.ResponseText != null && ev.TaskId == _activeChatTaskId)
        {
            if (_streamingMessageId != null)
            {
                var progressSnapshot = _activeProgress.ToArray();
                ReplaceMessage(_streamingMessageId, m => m with
                {
                    Text = ev.ResponseText,
                    AgentProgress = progressSnapshot.Length > 0 ? progressSnapshot : m.AgentProgress
                });
            }
            IsSending = false;
            _activeChatTaskId = null;
            _streamingMessageId = null;
            StatusBanner = null;
            SyncActiveSessionMessages();
            PersistSessions();
            if (ev.ResponseStatus is 0)
            {
                _notifications.ShowToast("応答が完了しました", "Mikomai の処理が完了しました。");
            }
        }
        else if (ev.TaskId == _activeChatTaskId && ev.Kind is "Failed" or "Cancelled" or "Completed")
        {
            IsSending = false;
            _activeChatTaskId = null;
            _streamingMessageId = null;
            SyncActiveSessionMessages();
            PersistSessions();
        }
    }

    private void UpdateApprovalStatus(string planId, PlanStatusKind status)
    {
        for (var i = 0; i < PendingApprovals.Count; i++)
        {
            if (PendingApprovals[i].PlanId == planId)
            {
                PendingApprovals[i] = PendingApprovals[i] with { Status = status };
            }
        }
    }

    private void ReplaceMessage(string messageId, Func<ChatMessageItem, ChatMessageItem> transform)
    {
        for (var i = 0; i < Messages.Count; i++)
        {
            if (Messages[i].Id == messageId)
            {
                Messages[i] = transform(Messages[i]);
                return;
            }
        }
    }

    private void UpdateSession(string sessionId, Func<SessionItem, SessionItem> transform)
    {
        for (var i = 0; i < Sessions.Count; i++)
        {
            if (Sessions[i].Id == sessionId)
            {
                Sessions[i] = transform(Sessions[i]);
                return;
            }
        }
    }

    private void SyncActiveSessionMessages()
    {
        if (ActiveSessionId == null)
        {
            return;
        }
        var snapshot = Messages.ToArray();
        UpdateSession(ActiveSessionId, s => s with { Messages = snapshot, UpdatedAt = DateTimeOffset.UtcNow.ToUnixTimeSeconds() });
    }

    private void PersistSessions()
    {
        try
        {
            _client.SubmitSaveSessions(new SessionStateModel(Sessions.ToArray(), ActiveSessionId));
        }
        catch (Exception ex)
        {
            LogLines.Add($"[{DateTimeOffset.Now:HH:mm:ss}] セッション保存失敗: {ex.Message}");
        }
    }

    private static void ReplaceAll<T>(ObservableCollection<T> target, IEnumerable<T> source)
    {
        target.Clear();
        foreach (var item in source)
        {
            target.Add(item);
        }
    }
}
