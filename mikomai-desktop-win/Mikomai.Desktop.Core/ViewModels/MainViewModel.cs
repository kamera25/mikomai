using System.Collections.ObjectModel;
using System.ComponentModel;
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
    private readonly HashSet<(string TaskId, ulong Seq)> _seenEvents = new();

    public SessionViewModel SessionStore { get; }
    public ChatViewModel Chat { get; }
    public ConnectionsViewModel ConnectionStore { get; }
    public MonitoringViewModel Monitoring { get; }
    public AgentTasksViewModel AgentTaskStore { get; }
    public SettingsViewModel SettingsStore { get; }
    public RightPaneViewModel RightPane { get; }

    [ObservableProperty] private WorkspacePage _currentPage = WorkspacePage.Chat;
    [ObservableProperty] private bool _isSidebarVisible = true;
    [ObservableProperty] private double _sidebarWidth = PaneLayoutPolicy.DefaultSidebarWidth;
    [ObservableProperty] private string? _statusBanner;
    [ObservableProperty] private string? _errorBanner;

    // Collection forwarding (preserves WinUI ItemsSource & existing test API)
    public ObservableCollection<SessionItem> Sessions => SessionStore.Sessions;
    public ObservableCollection<ChatMessageItem> Messages => Chat.Messages;
    public ObservableCollection<AttachmentItem> PendingAttachments => Chat.PendingAttachments;
    public ObservableCollection<string> DeviceSuggestions => Chat.DeviceSuggestions;
    public ObservableCollection<HostSuggestionItem> HostSuggestions => Chat.HostSuggestions;
    public ObservableCollection<QueuedChatSubmissionItem> QueuedSubmissions => Chat.QueuedSubmissions;
    public ObservableCollection<ApprovalCardItem> PendingApprovals => Chat.PendingApprovals;
    public ObservableCollection<SessionProgressItem> ActiveProgress => Chat.ActiveProgress;
    public ObservableCollection<DiffLineItem> DiffLines => RightPane.DiffLines;
    public ObservableCollection<string> ExecutionLines => RightPane.ExecutionLines;
    public ObservableCollection<string> LogLines => RightPane.LogLines;
    public ObservableCollection<DebugLogEntry> DebugEntries => RightPane.DebugEntries;
    public ObservableCollection<ConnectionItem> Connections => ConnectionStore.Connections;
    public ObservableCollection<WatchItem> Watches => Monitoring.Watches;
    public ObservableCollection<AgentTaskSummaryItem> AgentTasks => AgentTaskStore.AgentTasks;
    public ObservableCollection<OperationAuditItem> AuditRecords => AgentTaskStore.AuditRecords;
    public ObservableCollection<ModelPresetItem> ModelPresets => SettingsStore.ModelPresets;
    public ObservableCollection<string> DeviceTypes => ConnectionStore.DeviceTypes;
    public ObservableCollection<string> LegacyLocations => SettingsStore.LegacyLocations;

    public ChatScrollFollowState ScrollFollow => Chat.ScrollFollow;
    public Task TaskRegistrationDrainTask => AgentTaskStore.TaskRegistrationDrainTask;
    public ulong TotalUnreadNotifications => Monitoring.TotalUnreadNotifications;

    // Property forwarding (preserves WinUI PropertyChanged bindings)
    public RightPaneTab SelectedRightTab
    {
        get => RightPane.SelectedRightTab;
        set => RightPane.SelectedRightTab = value;
    }

    public bool IsRightPaneVisible
    {
        get => RightPane.IsRightPaneVisible;
        set => RightPane.IsRightPaneVisible = value;
    }

    public double RightPaneWidth
    {
        get => RightPane.RightPaneWidth;
        set => RightPane.RightPaneWidth = value;
    }

    public string? ActiveSessionId
    {
        get => SessionStore.ActiveSessionId;
        set => SessionStore.ActiveSessionId = value;
    }

    public string ComposerText
    {
        get => Chat.ComposerText;
        set => Chat.ComposerText = value;
    }

    public int ComposerCaretIndex
    {
        get => Chat.ComposerCaretIndex;
        set => Chat.ComposerCaretIndex = value;
    }

    public bool IsSending => Chat.IsSending;
    public bool IsCancelling => Chat.IsCancelling;
    public bool IsWaitingDeviceLock => Chat.IsWaitingDeviceLock;
    public string? DeviceLockWaitMessage => Chat.DeviceLockWaitMessage;
    public TaskProposalItem? PendingTaskProposal => Chat.PendingTaskProposal;

    public bool IsWatchRunning
    {
        get => Monitoring.IsWatchRunning;
        set => Monitoring.IsWatchRunning = value;
    }

    public bool IsRenamingSession
    {
        get => SessionStore.IsRenamingSession;
        set => SessionStore.IsRenamingSession = value;
    }

    public string RenameDraft
    {
        get => SessionStore.RenameDraft;
        set => SessionStore.RenameDraft = value;
    }

    public SettingsModel Settings
    {
        get => SettingsStore.Settings;
        set => SettingsStore.Settings = value;
    }

    public ModelStatusModel ModelStatus
    {
        get => SettingsStore.ModelStatus;
        set => SettingsStore.ModelStatus = value;
    }

    public ConnectionItem? SelectedConnection
    {
        get => ConnectionStore.SelectedConnection;
        set => ConnectionStore.SelectedConnection = value;
    }

    public bool IsTestingConnection => ConnectionStore.IsTestingConnection;
    public ConnectionTestResultItem? LastConnectionTestResult => ConnectionStore.LastTestResult;

    public WatchItem? SelectedWatch
    {
        get => Monitoring.SelectedWatch;
        set => Monitoring.SelectedWatch = value;
    }

    public AgentTaskSummaryItem? SelectedAgentTask
    {
        get => AgentTaskStore.SelectedAgentTask;
        set => AgentTaskStore.SelectedAgentTask = value;
    }

    public MainViewModel(
        IMikomaiClient client,
        IDispatcherService? dispatcher = null,
        INotificationService? notifications = null,
        Func<string, bool>? fileExists = null)
    {
        _client = client;
        _dispatcher = dispatcher ?? ImmediateDispatcherService.Instance;
        var toast = notifications ?? NoOpNotificationService.Instance;

        Action<string?> setStatus = message => StatusBanner = message;
        Action<string?> setError = message => ErrorBanner = message;

        RightPane = new RightPaneViewModel();
        Chat = new ChatViewModel(client, toast, _dispatcher, setStatus, setError, RightPane.AppendLog);
        SessionStore = new SessionViewModel(
            client,
            RightPane.AppendLog,
            session =>
            {
                Chat.LoadSessionMessages(session.Messages);
                Chat.ClearActiveProgress();
                CurrentPage = WorkspacePage.Chat;
            },
            sessionId => Chat.OnSessionDeleted(sessionId));
        SettingsStore = new SettingsViewModel(client, fileExists, setStatus, setError, RightPane.AppendLog);
        ConnectionStore = new ConnectionsViewModel(client, setStatus, setError);
        Monitoring = new MonitoringViewModel(client, toast, setStatus, setError, RightPane.AppendLog);
        AgentTaskStore = new AgentTasksViewModel(client, _dispatcher, toast, setStatus, setError);

        RightPane.PropertyChanged += OnSubViewModelPropertyChanged;
        Chat.PropertyChanged += OnSubViewModelPropertyChanged;
        SessionStore.PropertyChanged += OnSubViewModelPropertyChanged;
        SettingsStore.PropertyChanged += OnSubViewModelPropertyChanged;
        ConnectionStore.PropertyChanged += OnConnectionStorePropertyChanged;
        Monitoring.PropertyChanged += OnSubViewModelPropertyChanged;
        AgentTaskStore.PropertyChanged += OnSubViewModelPropertyChanged;

        _client.EventReceived += OnClientEvent;
    }

    public void Initialize()
    {
        try
        {
            SettingsStore.Load();
            ConnectionStore.Load();
            Monitoring.Load();
            AgentTaskStore.Load();
            SessionStore.Load();
        }
        catch (Exception ex)
        {
            ErrorBanner = $"初期化エラー: {ex.Message}";
            RightPane.AppendLog($"初期化エラー: {ex.Message}");
        }
    }

    [RelayCommand]
    public void NavigateTo(WorkspacePage page) => CurrentPage = page;

    [RelayCommand]
    public void SelectRightTab(RightPaneTab tab) => RightPane.SelectRightTab(tab);

    [RelayCommand]
    public void ToggleSidebar() => IsSidebarVisible = !IsSidebarVisible;

    [RelayCommand]
    public void ToggleRightPane() => RightPane.ToggleRightPane();

    public void ApplySidebarResize(double requestedWidth)
    {
        var (width, collapsed) = PaneLayoutPolicy.ResizeSidebar(requestedWidth);
        SidebarWidth = width;
        IsSidebarVisible = !collapsed;
    }

    public void ApplyRightPaneResize(double requestedWidth) => RightPane.ApplyRightPaneResize(requestedWidth);

    [RelayCommand]
    public void CreateNewSession()
    {
        SyncCurrentMessagesIfActive();
        SessionStore.CreateNewSession();
    }

    [RelayCommand]
    public void SelectSession(string sessionId)
    {
        if (SessionStore.ActiveSessionId != sessionId)
        {
            SyncCurrentMessagesIfActive();
        }
        SessionStore.SelectSession(sessionId);
    }

    [RelayCommand]
    public void BeginRenameActiveSession() => SessionStore.BeginRenameActiveSession();

    [RelayCommand]
    public void CommitRenameSession() => SessionStore.CommitRenameSession();

    [RelayCommand]
    public void CancelRenameSession() => SessionStore.CancelRenameSession();

    [RelayCommand]
    public void DeleteSession(string sessionId) => SessionStore.DeleteSession(sessionId);

    public void UpdateComposerSuggestions(int caretIndex)
        => Chat.UpdateComposerSuggestions(caretIndex, ConnectionStore.Connections, SettingsStore.Settings.RecentIps);

    public void AcceptSuggestion(string suggestion) => Chat.AcceptSuggestion(suggestion);

    public void AddAttachment(AttachmentItem attachment) => Chat.AddAttachment(attachment);

    [RelayCommand]
    public void RemoveAttachment(string name) => Chat.RemoveAttachment(name);

    public void RemoveQueuedSubmission(string submissionId) => Chat.RemoveQueuedSubmission(submissionId);

    [RelayCommand]
    public void SendMessage()
        => Chat.SendMessage(
            () => SessionStore.ActiveSessionId ?? SessionStore.CreateNewSession().Id,
            SessionStore,
            SettingsStore,
            ConnectionStore.Connections);

    [RelayCommand]
    public void CancelActiveTask() => Chat.CancelActiveTask();

    public void ResumeActiveTask() => Chat.ResumeActiveTask();

    [RelayCommand]
    public void ApproveOperation(ApprovalCardItem card) => Chat.ApproveOperation(card);

    [RelayCommand]
    public void RejectOperation(ApprovalCardItem card) => Chat.RejectOperation(card);

    public void DismissTaskProposal() => Chat.DismissTaskProposal();

    public ConnectionValidationResult ValidateConnection(ConnectionItem item, string baseDriver = "")
        => ConnectionStore.ValidateConnection(item, baseDriver);

    public void SaveConnection(
        ConnectionItem item,
        string? password,
        string? enablePassword,
        string? snmpCommunity = null,
        string? snmpAuthPassphrase = null,
        string? snmpPrivPassphrase = null)
        => ConnectionStore.SaveConnection(item, password, enablePassword, snmpCommunity, snmpAuthPassphrase, snmpPrivPassphrase);

    [RelayCommand]
    public void DeleteConnection(string connectionId) => ConnectionStore.DeleteConnection(connectionId);

    public void StartConnectionTest(
        ConnectionItem item,
        string? password = null,
        string? enablePassword = null,
        uint timeoutSeconds = 15)
        => ConnectionStore.StartConnectionTest(item, password, enablePassword, timeoutSeconds);

    public void CancelConnectionTest() => ConnectionStore.CancelConnectionTest();

    [RelayCommand]
    public void ToggleWatchScheduler() => Monitoring.ToggleWatchScheduler();

    public void CreateWatch(WatchDraft draft) => Monitoring.CreateWatch(draft);
    public void SetWatchEnabled(string watchId, bool enabled) => Monitoring.SetWatchEnabled(watchId, enabled);
    public void RunWatchNow(string watchId) => Monitoring.RunWatchNow(watchId);
    public void DeleteWatch(string watchId) => Monitoring.DeleteWatch(watchId);
    public void DeleteWatchRun(string watchId, string runId) => Monitoring.DeleteWatchRun(watchId, runId);
    public void ClearWatchUnread(string watchId) => Monitoring.ClearWatchUnread(watchId);

    [RelayCommand]
    public void RefreshAgentTasks() => AgentTaskStore.RefreshAgentTasks();

    [RelayCommand]
    public void DeleteAgentTask(string taskId) => AgentTaskStore.DeleteAgentTask(taskId);

    [RelayCommand]
    public void DeleteAllAgentTasks() => AgentTaskStore.DeleteAllAgentTasks();

    [RelayCommand]
    public void RerunAgentTask(string taskId)
    {
        var history = AgentTaskStore.LoadHistoryForRerun(taskId);
        if (history == null)
        {
            return;
        }
        var prompt = string.IsNullOrWhiteSpace(history.InitialPrompt)
            ? history.Goal
            : history.InitialPrompt.Trim();
        if (history.CanRegisterTask)
        {
            SyncCurrentMessagesIfActive();
            Chat.StartDeterministicRerun(taskId, prompt, SessionStore);
            return;
        }
        SyncCurrentMessagesIfActive();
        SessionStore.CreateNewSession();
        ComposerText = prompt;
        SendMessage();
    }

    public string? EnqueueTaskRegistration(string taskId, string goal, string scheduleText)
        => AgentTaskStore.EnqueueTaskRegistration(taskId, goal, scheduleText, Monitoring.RefreshWatches);

    [RelayCommand]
    public void SaveSettings(SettingsModel updated) => SettingsStore.SaveSettings(updated);

    public void Dispose()
    {
        _client.EventReceived -= OnClientEvent;
        RightPane.PropertyChanged -= OnSubViewModelPropertyChanged;
        Chat.PropertyChanged -= OnSubViewModelPropertyChanged;
        SessionStore.PropertyChanged -= OnSubViewModelPropertyChanged;
        SettingsStore.PropertyChanged -= OnSubViewModelPropertyChanged;
        ConnectionStore.PropertyChanged -= OnConnectionStorePropertyChanged;
        Monitoring.PropertyChanged -= OnSubViewModelPropertyChanged;
        AgentTaskStore.PropertyChanged -= OnSubViewModelPropertyChanged;
        _client.Dispose();
    }

    private void SyncCurrentMessagesIfActive()
    {
        if (SessionStore.ActiveSessionId is { } activeId && SessionStore.HasSession(activeId))
        {
            SessionStore.UpdateSessionMessages(activeId, Chat.Messages.ToArray());
        }
    }

    private void OnSubViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
        => OnPropertyChanged(e.PropertyName);

    private void OnConnectionStorePropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(ConnectionsViewModel.LastTestResult))
        {
            OnPropertyChanged(nameof(LastConnectionTestResult));
            return;
        }
        OnPropertyChanged(e.PropertyName);
    }

    private void OnClientEvent(TaskEventModel ev)
        => _dispatcher.RunOnUIThread(() => ApplyEvent(ev));

    private void ApplyEvent(TaskEventModel ev)
    {
        if (!_seenEvents.Add((ev.TaskId, ev.Seq)))
        {
            return;
        }

        if (ev.Debug != null)
        {
            RightPane.ApplyDebug(ev.Debug);
        }

        if (!string.IsNullOrEmpty(ev.LifecycleText))
        {
            RightPane.AppendLog($"[{ev.Kind}] {ev.LifecycleText}");
        }

        ConnectionStore.HandleTaskEvent(ev);
        Monitoring.HandleTaskEvent(ev);
        Chat.HandleTaskEvent(
            ev,
            SessionStore,
            execution =>
            {
                RightPane.ApplyExecution(execution);
                AgentTaskStore.RefreshAuditRecords();
            },
            () => Chat.TryStartNextQueuedSubmission(SessionStore, SettingsStore, ConnectionStore.Connections));
    }
}
