using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class MonitoringViewModel : ObservableObject
{
    private readonly IMikomaiClient _client;
    private readonly INotificationService _notifications;
    private readonly Action<string?> _setStatus;
    private readonly Action<string?> _setError;
    private readonly Action<string> _log;

    public ObservableCollection<WatchItem> Watches { get; } = new();

    [ObservableProperty] private WatchItem? _selectedWatch;
    [ObservableProperty] private bool _isWatchRunning;

    public ulong TotalUnreadNotifications
        => Watches.Aggregate(0UL, (sum, watch) => sum + watch.UnreadNotifications);

    public MonitoringViewModel(
        IMikomaiClient client,
        INotificationService notifications,
        Action<string?> setStatus,
        Action<string?> setError,
        Action<string> log)
    {
        _client = client;
        _notifications = notifications;
        _setStatus = setStatus;
        _setError = setError;
        _log = log;
    }

    public void Load() => RefreshWatches();

    public void RefreshWatches()
    {
        CollectionHelpers.ReplaceAll(Watches, _client.LoadWatches());
        OnPropertyChanged(nameof(TotalUnreadNotifications));
    }

    public void ToggleWatchScheduler()
    {
        try
        {
            if (IsWatchRunning)
            {
                _client.SubmitStopWatch();
                IsWatchRunning = false;
                _setStatus("監視スケジューラを停止しました。");
            }
            else
            {
                _client.SubmitStartWatch();
                IsWatchRunning = true;
                _setStatus("監視スケジューラを開始しました。");
            }
        }
        catch (Exception ex)
        {
            _setError($"監視制御エラー: {ex.Message}");
        }
    }

    public void CreateWatch(WatchDraft draft)
    {
        try
        {
            _client.SubmitCreateWatch(draft);
            RefreshWatches();
            _setStatus($"監視「{draft.Name}」を作成しました。");
        }
        catch (Exception ex)
        {
            _setError($"監視作成エラー: {ex.Message}");
        }
    }

    public void SetWatchEnabled(string watchId, bool enabled)
    {
        try
        {
            _client.SubmitSetWatchEnabled(watchId, enabled);
            RefreshWatches();
        }
        catch (Exception ex)
        {
            _setError($"監視更新エラー: {ex.Message}");
        }
    }

    public void RunWatchNow(string watchId)
    {
        try
        {
            _client.SubmitRunWatch(watchId);
            _setStatus("監視タスクを即時実行しました。");
        }
        catch (Exception ex)
        {
            _setError($"監視実行エラー: {ex.Message}");
        }
    }

    public void DeleteWatch(string watchId)
    {
        try
        {
            _client.SubmitDeleteWatch(watchId);
            RefreshWatches();
        }
        catch (Exception ex)
        {
            _setError($"タスク削除エラー: {ex.Message}");
        }
    }

    public void DeleteWatchRun(string watchId, string runId)
    {
        try
        {
            _client.SubmitDeleteWatchRun(watchId, runId);
            RefreshWatches();
        }
        catch (Exception ex)
        {
            _setError($"実行ログ削除エラー: {ex.Message}");
        }
    }

    public void ClearWatchUnread(string watchId)
    {
        try
        {
            _client.SubmitClearWatchUnread(watchId);
            RefreshWatches();
        }
        catch (Exception ex)
        {
            _setError($"既読更新エラー: {ex.Message}");
        }
    }

    public void HandleTaskEvent(TaskEventModel ev)
    {
        if (ev.WatchChangedId != null)
        {
            RefreshWatches();
        }
        if (ev.WatchNotifications is { Count: > 0 })
        {
            foreach (var note in ev.WatchNotifications)
            {
                _notifications.ShowToast("Mikomai 監視通知", note);
                _log($"[Watch通知] {note}");
            }
            RefreshWatches();
        }
    }
}
