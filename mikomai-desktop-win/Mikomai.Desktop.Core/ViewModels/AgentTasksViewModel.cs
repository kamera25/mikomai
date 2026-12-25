using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class AgentTasksViewModel : ObservableObject
{
    private readonly IMikomaiClient _client;
    private readonly IDispatcherService _dispatcher;
    private readonly INotificationService _notifications;
    private readonly Action<string?> _setStatus;
    private readonly Action<string?> _setError;
    private readonly Queue<(string TaskId, string Goal, string ScheduleText)> _taskRegistrationQueue = new();
    private bool _isProcessingTaskRegistrationQueue;

    public ObservableCollection<AgentTaskSummaryItem> AgentTasks { get; } = new();
    public ObservableCollection<OperationAuditItem> AuditRecords { get; } = new();

    [ObservableProperty] private AgentTaskSummaryItem? _selectedAgentTask;

    public Task TaskRegistrationDrainTask { get; private set; } = Task.CompletedTask;

    public AgentTasksViewModel(
        IMikomaiClient client,
        IDispatcherService dispatcher,
        INotificationService notifications,
        Action<string?> setStatus,
        Action<string?> setError)
    {
        _client = client;
        _dispatcher = dispatcher;
        _notifications = notifications;
        _setStatus = setStatus;
        _setError = setError;
    }

    public void Load() => RefreshAgentTasks();

    public void RefreshAgentTasks()
    {
        try
        {
            CollectionHelpers.ReplaceAll(AgentTasks, _client.LoadAgentTasks());
            RefreshAuditRecords();
        }
        catch (Exception ex)
        {
            _setError($"履歴取得エラー: {ex.Message}");
        }
    }

    public void RefreshAuditRecords()
        => CollectionHelpers.ReplaceAll(AuditRecords, _client.LoadOperationAudit());

    public void DeleteAgentTask(string taskId)
    {
        try
        {
            _client.SubmitDeleteAgentTask(taskId);
            RefreshAgentTasks();
        }
        catch (Exception ex)
        {
            _setError($"タスク削除エラー: {ex.Message}");
        }
    }

    public void DeleteAllAgentTasks()
    {
        try
        {
            _client.SubmitDeleteAllAgentTasks();
            RefreshAgentTasks();
        }
        catch (Exception ex)
        {
            _setError($"履歴全削除エラー: {ex.Message}");
        }
    }

    public AgentHistoryDetailItem? LoadHistoryForRerun(string taskId)
    {
        try
        {
            var history = _client.LoadAgentHistory(taskId);
            if (history == null)
            {
                _setError("履歴を読み込めませんでした。");
            }
            return history;
        }
        catch (Exception ex)
        {
            _setError($"再実行エラー: {ex.Message}");
            return null;
        }
    }

    public string? EnqueueTaskRegistration(string taskId, string goal, string scheduleText, Action onWatchesUpdated)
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
        _setError(null);
        _setStatus($"タスク「{goal}」の登録を受け付けました（キュー処理中: {pendingCount}件）。");
        StartNextTaskRegistration(onWatchesUpdated);
        return null;
    }

    private void StartNextTaskRegistration(Action onWatchesUpdated)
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
                    _setError(null);
                    _setStatus(message);
                    onWatchesUpdated();
                    _notifications.ShowToast("タスクを登録しました", message);
                }
                else
                {
                    var message = $"タスク「{item.Goal}」の登録に失敗しました: {error}";
                    _setError(message);
                    _setStatus(null);
                    _notifications.ShowToast("タスク登録に失敗しました", error);
                }
                StartNextTaskRegistration(onWatchesUpdated);
            });
        });
    }
}
