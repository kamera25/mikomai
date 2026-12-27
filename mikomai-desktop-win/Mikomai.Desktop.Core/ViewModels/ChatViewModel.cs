using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class ChatViewModel : ObservableObject
{
    private readonly IMikomaiClient _client;
    private readonly INotificationService _notifications;
    private readonly IDispatcherService _dispatcher;
    private readonly Action<string?> _setStatus;
    private readonly Action<string?> _setError;
    private readonly Action<string> _log;
    private readonly List<SessionProgressItem> _activeProgress = new();

    private string? _activeChatTaskId;
    private string? _activeRequestId;
    private string? _streamingMessageId;
    private string? _streamingSessionId;
    private int _streamUpdatesSinceSessionSync;

    public ObservableCollection<ChatMessageItem> Messages { get; } = new();
    public ObservableCollection<AttachmentItem> PendingAttachments { get; } = new();
    public ObservableCollection<string> DeviceSuggestions { get; } = new();
    public ObservableCollection<HostSuggestionItem> HostSuggestions { get; } = new();
    public ObservableCollection<QueuedChatSubmissionItem> QueuedSubmissions { get; } = new();
    public ObservableCollection<ApprovalCardItem> PendingApprovals { get; } = new();
    public ObservableCollection<SessionProgressItem> ActiveProgress { get; } = new();

    public ChatScrollFollowState ScrollFollow { get; } = new();
    public ChatResponseLifecycle ResponseLifecycle { get; } = new();
    public ChatSubmissionQueue SubmissionQueue { get; } = new();

    [ObservableProperty] private string _composerText = string.Empty;
    [ObservableProperty] private int _composerCaretIndex;
    [ObservableProperty] private bool _isSending;
    [ObservableProperty] private bool _isCancelling;
    [ObservableProperty] private bool _isWaitingDeviceLock;
    [ObservableProperty] private string? _deviceLockWaitMessage;
    [ObservableProperty] private TaskProposalItem? _pendingTaskProposal;

    public ChatViewModel(
        IMikomaiClient client,
        INotificationService notifications,
        IDispatcherService dispatcher,
        Action<string?> setStatus,
        Action<string?> setError,
        Action<string> log)
    {
        _client = client;
        _notifications = notifications;
        _dispatcher = dispatcher;
        _setStatus = setStatus;
        _setError = setError;
        _log = log;
    }

    public void LoadSessionMessages(IReadOnlyList<ChatMessageItem> messages)
        => CollectionHelpers.ReplaceAll(Messages, messages);

    public void ClearActiveProgress()
    {
        ActiveProgress.Clear();
        _activeProgress.Clear();
    }

    public void UpdateComposerSuggestions(
        int caretIndex,
        IReadOnlyList<ConnectionItem> connections,
        IReadOnlyList<string> recentIps)
    {
        ComposerCaretIndex = caretIndex;
        var hosts = DeviceCompletionPolicy.ExtractMentionContext(ComposerText, caretIndex) is { } mention
            ? _client.SuggestHosts(
                mention.Query,
                connections,
                recentIps,
                DeviceCompletionPolicy.LocalhostDetailLabel,
                DeviceCompletionPolicy.RecentIpDetailLabel)
            : DeviceCompletionPolicy.SuggestHosts(ComposerText, caretIndex, connections, recentIps);
        CollectionHelpers.ReplaceAll(HostSuggestions, hosts);
        CollectionHelpers.ReplaceAll(DeviceSuggestions, hosts.Select(h => h.Hostname));
    }

    public void AcceptSuggestion(string suggestion)
    {
        var (text, caret) = DeviceCompletionPolicy.ApplyCompletion(ComposerText, ComposerCaretIndex, suggestion);
        ComposerText = text;
        ComposerCaretIndex = caret;
        DeviceSuggestions.Clear();
        HostSuggestions.Clear();
    }

    public void AddAttachment(AttachmentItem attachment) => PendingAttachments.Add(attachment);

    public void RemoveAttachment(string name)
    {
        var target = PendingAttachments.FirstOrDefault(a => a.Name == name);
        if (target != null)
        {
            PendingAttachments.Remove(target);
        }
    }

    public void RemoveQueuedSubmission(string submissionId)
    {
        SubmissionQueue.Remove(submissionId);
        SyncQueuedSubmissions();
    }

    public void OnSessionDeleted(string sessionId)
    {
        SubmissionQueue.RemoveForSession(sessionId);
        SyncQueuedSubmissions();
    }

    public void SendMessage(
        Func<string> ensureActiveSessionId,
        SessionViewModel sessionStore,
        SettingsViewModel settingsStore,
        IReadOnlyList<ConnectionItem> connections)
    {
        var prompt = ChatSubmissionPolicy.NormalizedPrompt(ComposerText);
        if (!ChatSubmissionPolicy.HasContent(prompt, PendingAttachments.Count))
        {
            return;
        }
        var sessionId = ensureActiveSessionId();
        var attachments = PendingAttachments.ToArray();
        SubmissionQueue.Enqueue(new QueuedChatSubmissionItem(
            Guid.NewGuid().ToString(),
            sessionId,
            prompt,
            attachments));
        SyncQueuedSubmissions();

        ComposerText = string.Empty;
        PendingAttachments.Clear();
        DeviceSuggestions.Clear();
        HostSuggestions.Clear();
        ScrollFollow.OnUserSentMessage();

        TryStartNextQueuedSubmission(sessionStore, settingsStore, connections);
    }

    public void TryStartNextQueuedSubmission(
        SessionViewModel sessionStore,
        SettingsViewModel settingsStore,
        IReadOnlyList<ConnectionItem> connections)
    {
        var validIds = new HashSet<string>(sessionStore.Sessions.Select(s => s.Id), StringComparer.Ordinal);
        var next = SubmissionQueue.TakeNext(ResponseLifecycle.IsWorking, validIds);
        SyncQueuedSubmissions();
        if (next == null)
        {
            return;
        }
        DispatchSubmission(next, sessionStore, settingsStore, connections);
    }

    private void DispatchSubmission(
        QueuedChatSubmissionItem submission,
        SessionViewModel sessionStore,
        SettingsViewModel settingsStore,
        IReadOnlyList<ConnectionItem> connections)
    {
        var targetSession = sessionStore.GetSession(submission.SessionId);
        if (targetSession == null)
        {
            return;
        }
        _setError(null);

        var isActive = sessionStore.ActiveSessionId == submission.SessionId;
        var baseMessages = isActive ? (IReadOnlyList<ChatMessageItem>)Messages : targetSession.Messages;
        var historySnapshot = _client.SelectHistoryEntries(baseMessages, settingsStore.Settings.HistoryLimit);
        var userText = string.IsNullOrEmpty(submission.Prompt)
            ? ChatSubmissionPolicy.DefaultAttachmentPrompt
            : submission.Prompt;

        if (!string.IsNullOrEmpty(submission.Prompt))
        {
            settingsStore.RecordRecentHosts(submission.Prompt);
        }

        var userMessage = new ChatMessageItem(
            Guid.NewGuid().ToString(),
            MessageRole.User,
            userText,
            Attachments: submission.Attachments.Select(a => a.Name).ToArray());

        var updatedMessages = baseMessages.ToList();
        var shouldSetTitle = updatedMessages.Count == 0 && !string.IsNullOrWhiteSpace(userText);
        updatedMessages.Add(userMessage);
        if (isActive)
        {
            Messages.Add(userMessage);
        }
        if (shouldSetTitle)
        {
            var title = ChatSubmissionPolicy.FormatSessionTitle(userText);
            sessionStore.UpdateSession(submission.SessionId, s => s with { Title = title });
        }

        var useAgent = false;
        try
        {
            var deviceNames = connections
                .SelectMany(c => new[] { c.Name, c.Host })
                .Where(v => !string.IsNullOrWhiteSpace(v))
                .Distinct(StringComparer.OrdinalIgnoreCase)
                .ToArray();
            var mode = _client.ResolveDispatchMode(userText, deviceNames);
            useAgent = string.Equals(mode, "Agent", StringComparison.OrdinalIgnoreCase);
        }
        catch
        {
            useAgent = false;
        }

        var assistantMessage = new ChatMessageItem(
            Guid.NewGuid().ToString(),
            MessageRole.Assistant,
            string.Empty,
            useAgent ? userText : null);
        updatedMessages.Add(assistantMessage);
        if (isActive)
        {
            Messages.Add(assistantMessage);
        }
        sessionStore.UpdateSessionMessages(submission.SessionId, updatedMessages.ToArray());

        _activeProgress.Clear();
        ActiveProgress.Clear();
        _activeRequestId = ResponseLifecycle.Begin(submission.SessionId);
        _streamingMessageId = assistantMessage.Id;
        _streamingSessionId = submission.SessionId;
        IsSending = true;
        IsCancelling = false;
        IsWaitingDeviceLock = false;
        DeviceLockWaitMessage = null;

        var docsDir = DataPathsPolicy.ResolveDocumentsDirectory(settingsStore.Settings.DocumentsDirectory);
        var knowledgeDir = DataPathsPolicy.ResolveKnowledgeDirectory(settingsStore.Settings.KnowledgeDirectory);

        try
        {
            _activeChatTaskId = _client.SubmitChat(new ChatSendRequest(
                userText,
                historySnapshot,
                docsDir,
                knowledgeDir,
                submission.Attachments,
                connections.ToArray(),
                useAgent));
            _log($"タスク開始: {_activeChatTaskId} ({(useAgent ? "Agent" : "Worker")})");
        }
        catch (Exception ex)
        {
            var errText = $"エラー: {ex.Message}";
            ReplaceTargetMessage(submission.SessionId, assistantMessage.Id, m => m with { Text = errText }, sessionStore);
            FinishActiveRequest();
            _setError($"送信エラー: {ex.Message}");
            sessionStore.PersistSessions();
            TryStartNextQueuedSubmission(sessionStore, settingsStore, connections);
        }
    }

    public void StartDeterministicRerun(
        string taskId,
        string prompt,
        SessionViewModel sessionStore)
    {
        if (ResponseLifecycle.IsWorking)
        {
            return;
        }
        var session = sessionStore.CreateNewSession();
        _setError(null);
        var userMessage = new ChatMessageItem(Guid.NewGuid().ToString(), MessageRole.User, prompt);
        var assistantMessage = new ChatMessageItem(Guid.NewGuid().ToString(), MessageRole.Assistant, "決定的な再実行を実行中...");
        Messages.Add(userMessage);
        Messages.Add(assistantMessage);
        var title = ChatSubmissionPolicy.FormatSessionTitle(prompt);
        sessionStore.UpdateSession(session.Id, s => s with { Title = title });
        sessionStore.UpdateSessionMessages(session.Id, Messages.ToArray());

        _activeProgress.Clear();
        ActiveProgress.Clear();
        _activeRequestId = ResponseLifecycle.Begin(session.Id);
        _streamingMessageId = assistantMessage.Id;
        _streamingSessionId = session.Id;
        IsSending = true;
        IsCancelling = false;
        IsWaitingDeviceLock = false;
        DeviceLockWaitMessage = null;

        try
        {
            _activeChatTaskId = _client.SubmitRerunAgentTaskDeterministic(taskId);
            _setStatus("決定的な再実行を実行中…");
            sessionStore.PersistSessions();
        }
        catch (Exception ex)
        {
            ReplaceTargetMessage(session.Id, assistantMessage.Id, m => m with { Text = $"エラー: {ex.Message}" }, sessionStore);
            FinishActiveRequest();
            _setError($"再実行エラー: {ex.Message}");
            sessionStore.PersistSessions();
        }
    }

    public void CancelActiveTask()
    {
        if (!ChatSubmissionPolicy.CanStop(IsSending, IsCancelling))
        {
            return;
        }
        ResponseLifecycle.Cancel();
        IsCancelling = true;
        if (!string.IsNullOrEmpty(_activeChatTaskId))
        {
            try
            {
                _client.CancelTask(_activeChatTaskId);
                _setStatus("キャンセルを要求しました…");
            }
            catch (Exception ex)
            {
                _setError($"キャンセル失敗: {ex.Message}");
            }
        }
    }

    public void ResumeActiveTask()
    {
        if (string.IsNullOrEmpty(_activeChatTaskId))
        {
            return;
        }
        try
        {
            _client.ResumeTask(_activeChatTaskId);
            IsWaitingDeviceLock = false;
            DeviceLockWaitMessage = null;
        }
        catch (Exception ex)
        {
            _setError($"再開失敗: {ex.Message}");
        }
    }

    public void ApproveOperation(ApprovalCardItem card)
    {
        try
        {
            var approveTaskId = _client.SubmitApproveOperation(card.PlanId, card.PlanHash);
            _setStatus($"計画 {card.PlanId} を承認中…");
            var immediate = _client.GetTaskStatus(approveTaskId);
            if (immediate is { } status && IsTerminalTaskState(status.State))
            {
                CompleteApproveOperation(card, status.State, status.Result);
                return;
            }
            _ = Task.Run(async () =>
            {
                var finalStatus = await WaitForTerminalTaskAsync(approveTaskId, TimeSpan.FromSeconds(30)).ConfigureAwait(false);
                _dispatcher.RunOnUIThread(() => CompleteApproveOperation(card, finalStatus.State, finalStatus.Result));
            });
        }
        catch (Exception ex)
        {
            _setError($"承認エラー: {ex.Message}");
        }
    }

    private void CompleteApproveOperation(ApprovalCardItem card, string state, string result)
    {
        if (state == "Completed")
        {
            UpdateApprovalStatus(card.PlanId, PlanStatusKind.Approved);
            _setStatus($"計画 {card.PlanId} を承認しました。実行を開始します。");
            try
            {
                _client.SubmitExecuteApproved(card.PlanId, card.PlanHash);
            }
            catch (Exception ex)
            {
                _setError($"実行開始エラー: {ex.Message}");
            }
            return;
        }
        var message = string.IsNullOrWhiteSpace(result) ? $"承認が完了しませんでした ({state})" : result;
        _setError($"承認エラー: {message}");
    }

    public void RejectOperation(ApprovalCardItem card)
    {
        try
        {
            var rejectTaskId = _client.SubmitRejectOperation(card.PlanId, card.PlanHash);
            var immediate = _client.GetTaskStatus(rejectTaskId);
            if (immediate is { } status && IsTerminalTaskState(status.State))
            {
                CompleteRejectOperation(card, status.State, status.Result);
                return;
            }
            _ = Task.Run(async () =>
            {
                var finalStatus = await WaitForTerminalTaskAsync(rejectTaskId, TimeSpan.FromSeconds(30)).ConfigureAwait(false);
                _dispatcher.RunOnUIThread(() => CompleteRejectOperation(card, finalStatus.State, finalStatus.Result));
            });
        }
        catch (Exception ex)
        {
            _setError($"却下エラー: {ex.Message}");
        }
    }

    private void CompleteRejectOperation(ApprovalCardItem card, string state, string result)
    {
        if (state == "Completed")
        {
            UpdateApprovalStatus(card.PlanId, PlanStatusKind.Rejected);
            _setStatus($"計画 {card.PlanId} を却下しました。");
            return;
        }
        var message = string.IsNullOrWhiteSpace(result) ? $"却下が完了しませんでした ({state})" : result;
        _setError($"却下エラー: {message}");
    }

    private static bool IsTerminalTaskState(string state)
        => state is "Completed" or "Failed" or "Cancelled" or "Unknown";

    private async Task<(string State, string Result)> WaitForTerminalTaskAsync(string taskId, TimeSpan timeout)
    {
        var deadline = DateTime.UtcNow + timeout;
        while (DateTime.UtcNow < deadline)
        {
            try
            {
                if (_client.GetTaskStatus(taskId) is { } status && IsTerminalTaskState(status.State))
                {
                    return status;
                }
            }
            catch (Exception ex)
            {
                return ("Failed", ex.Message);
            }
            await Task.Delay(20).ConfigureAwait(false);
        }
        return ("Timeout", "操作の完了確認がタイムアウトしました。");
    }

    public void DismissTaskProposal() => PendingTaskProposal = null;

    public void HandleTaskEvent(
        TaskEventModel ev,
        SessionViewModel sessionStore,
        Action<OperationExecutionItem> onExecution,
        Action onQueueDrain)
    {
        if (ev.Progress != null
            && ev.TaskId == _activeChatTaskId
            && _activeRequestId != null
            && ResponseLifecycle.AcceptsChunk(_activeRequestId))
        {
            _activeProgress.Add(ev.Progress);
            ActiveProgress.Add(ev.Progress);
        }

        if (ev.Approval != null)
        {
            PendingApprovals.Add(ev.Approval);
            _notifications.ShowToast("承認が必要です", $"{ev.Approval.Target ?? ev.Approval.ToolId}: {ev.Approval.Rationale}");
        }

        if (ev.LockWait != null && ev.TaskId == _activeChatTaskId)
        {
            IsWaitingDeviceLock = true;
            DeviceLockWaitMessage = ev.LockWait.Message;
        }

        if (ev.TaskProposal != null && ev.TaskId == _activeChatTaskId)
        {
            PendingTaskProposal = ev.TaskProposal;
        }

        if (ev.Execution != null)
        {
            var nextStatus = ev.Execution.Outcome switch
            {
                ExecutionOutcomeKind.Completed => PlanStatusKind.Executed,
                ExecutionOutcomeKind.Unknown => PlanStatusKind.Unknown,
                _ => PlanStatusKind.Failed
            };
            UpdateApprovalStatus(ev.Execution.PlanId, nextStatus);
            onExecution(ev.Execution);
        }

        if (ev.StreamText != null
            && ev.TaskId == _activeChatTaskId
            && _streamingMessageId != null
            && _streamingSessionId != null
            && _activeRequestId != null
            && ResponseLifecycle.AcceptsChunk(_activeRequestId))
        {
            _streamUpdatesSinceSessionSync++;
            var syncSession = _streamUpdatesSinceSessionSync >= 16;
            if (syncSession)
            {
                _streamUpdatesSinceSessionSync = 0;
            }
            ReplaceTargetMessage(
                _streamingSessionId,
                _streamingMessageId,
                m => m with { Text = m.Text == "決定的な再実行を実行中..." ? ev.StreamText : m.Text + ev.StreamText },
                sessionStore,
                syncSession);
        }

        if (ev.ResponseText != null && ev.TaskId == _activeChatTaskId)
        {
            var wasCancelling = ResponseLifecycle.IsCancelling;
            var sessionId = _streamingSessionId;
            if (_streamingMessageId != null && sessionId != null)
            {
                var currentText = GetTargetMessageText(sessionId, _streamingMessageId, sessionStore);
                var finalText = ResponseLifecycle.FinalText(currentText, ev.ResponseText);
                var progressSnapshot = _activeProgress.ToArray();
                ReplaceTargetMessage(
                    sessionId,
                    _streamingMessageId,
                    m => m with
                    {
                        Text = finalText,
                        AgentProgress = progressSnapshot.Length > 0 ? progressSnapshot : m.AgentProgress
                    },
                    sessionStore);
            }
            FinishActiveRequest();
            _setStatus(null);
            sessionStore.PersistSessions();
            if (ev.ResponseStatus is 0 && !wasCancelling)
            {
                _notifications.ShowToast("応答が完了しました", "Mikomai の処理が完了しました。");
            }
            onQueueDrain();
        }
        else if (ev.TaskId == _activeChatTaskId && ev.Kind is "Failed" or "Cancelled" or "Completed")
        {
            var sessionId = _streamingSessionId;
            if (ResponseLifecycle.IsCancelling && _streamingMessageId != null && sessionId != null)
            {
                var currentText = GetTargetMessageText(sessionId, _streamingMessageId, sessionStore);
                var finalText = ResponseLifecycle.FinalText(currentText, string.Empty);
                ReplaceTargetMessage(sessionId, _streamingMessageId, m => m with { Text = finalText }, sessionStore);
            }
            FinishActiveRequest();
            sessionStore.PersistSessions();
            onQueueDrain();
        }
    }

    public void UpdateApprovalStatus(string planId, PlanStatusKind status)
    {
        for (var i = 0; i < PendingApprovals.Count; i++)
        {
            if (PendingApprovals[i].PlanId == planId)
            {
                PendingApprovals[i] = PendingApprovals[i] with { Status = status };
            }
        }
    }

    private void FinishActiveRequest()
    {
        if (_activeRequestId != null)
        {
            ResponseLifecycle.Finish(_activeRequestId);
        }
        _activeRequestId = null;
        _activeChatTaskId = null;
        _streamingMessageId = null;
        _streamingSessionId = null;
        _streamUpdatesSinceSessionSync = 0;
        IsSending = false;
        IsCancelling = false;
        IsWaitingDeviceLock = false;
        DeviceLockWaitMessage = null;
    }

    private void SyncQueuedSubmissions()
        => CollectionHelpers.ReplaceAll(QueuedSubmissions, SubmissionQueue.Submissions);

    private string GetTargetMessageText(string sessionId, string messageId, SessionViewModel sessionStore)
    {
        if (sessionStore.ActiveSessionId == sessionId)
        {
            var activeMsg = Messages.FirstOrDefault(m => m.Id == messageId);
            if (activeMsg != null)
            {
                return activeMsg.Text;
            }
        }
        return sessionStore.GetSession(sessionId)?.Messages.FirstOrDefault(m => m.Id == messageId)?.Text ?? string.Empty;
    }

    private void ReplaceTargetMessage(
        string sessionId,
        string messageId,
        Func<ChatMessageItem, ChatMessageItem> transform,
        SessionViewModel sessionStore,
        bool syncSessionStore = true)
    {
        if (sessionStore.ActiveSessionId == sessionId)
        {
            for (var i = 0; i < Messages.Count; i++)
            {
                if (Messages[i].Id == messageId)
                {
                    Messages[i] = transform(Messages[i]);
                    if (syncSessionStore)
                    {
                        sessionStore.UpdateSessionMessages(sessionId, Messages.ToArray());
                    }
                    return;
                }
            }
        }
        var session = sessionStore.GetSession(sessionId);
        if (session == null)
        {
            return;
        }
        var copy = session.Messages.ToList();
        for (var i = 0; i < copy.Count; i++)
        {
            if (copy[i].Id == messageId)
            {
                copy[i] = transform(copy[i]);
                sessionStore.UpdateSessionMessages(sessionId, copy.ToArray());
                return;
            }
        }
    }
}
