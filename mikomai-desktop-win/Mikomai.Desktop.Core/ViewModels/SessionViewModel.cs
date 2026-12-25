using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class SessionViewModel : ObservableObject
{
    private readonly IMikomaiClient _client;
    private readonly Action<string> _log;
    private readonly Action<SessionItem> _onActiveSessionChanged;
    private readonly Action<string> _onSessionDeleted;

    public ObservableCollection<SessionItem> Sessions { get; } = new();

    [ObservableProperty] private string? _activeSessionId;
    [ObservableProperty] private bool _isRenamingSession;
    [ObservableProperty] private string _renameDraft = string.Empty;

    public SessionViewModel(
        IMikomaiClient client,
        Action<string> log,
        Action<SessionItem> onActiveSessionChanged,
        Action<string> onSessionDeleted)
    {
        _client = client;
        _log = log;
        _onActiveSessionChanged = onActiveSessionChanged;
        _onSessionDeleted = onSessionDeleted;
    }

    public void Load()
    {
        var sessionState = _client.LoadSessions();
        CollectionHelpers.ReplaceAll(Sessions, sessionState.Sessions);
        if (Sessions.Count == 0)
        {
            CreateNewSession();
            return;
        }
        var target = sessionState.ActiveSessionId is { } activeId && Sessions.Any(s => s.Id == activeId)
            ? activeId
            : Sessions[0].Id;
        SelectSession(target);
    }

    public bool HasSession(string sessionId) => Sessions.Any(s => s.Id == sessionId);

    public SessionItem? GetSession(string sessionId) => Sessions.FirstOrDefault(s => s.Id == sessionId);

    public SessionItem CreateNewSession()
    {
        var id = Guid.NewGuid().ToString();
        var session = new SessionItem(
            id,
            ChatSubmissionPolicy.DefaultSessionTitle,
            Array.Empty<ChatMessageItem>(),
            DateTimeOffset.UtcNow.ToUnixTimeSeconds());
        Sessions.Insert(0, session);
        ActiveSessionId = id;
        IsRenamingSession = false;
        _onActiveSessionChanged(session);
        PersistSessions();
        return session;
    }

    public void SelectSession(string sessionId)
    {
        var session = Sessions.FirstOrDefault(s => s.Id == sessionId);
        if (session == null)
        {
            return;
        }
        ActiveSessionId = session.Id;
        IsRenamingSession = false;
        _onActiveSessionChanged(session);
        PersistSessions();
    }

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

    public void CommitRenameSession()
    {
        if (ActiveSessionId == null || string.IsNullOrWhiteSpace(RenameDraft))
        {
            IsRenamingSession = false;
            return;
        }
        UpdateSession(ActiveSessionId, s => s with
        {
            Title = RenameDraft.Trim(),
            UpdatedAt = DateTimeOffset.UtcNow.ToUnixTimeSeconds()
        });
        IsRenamingSession = false;
        PersistSessions();
    }

    public void CancelRenameSession() => IsRenamingSession = false;

    public void DeleteSession(string sessionId)
    {
        var index = Sessions.ToList().FindIndex(s => s.Id == sessionId);
        if (index < 0)
        {
            return;
        }
        Sessions.RemoveAt(index);
        _onSessionDeleted(sessionId);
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

    public void UpdateSession(string sessionId, Func<SessionItem, SessionItem> transform)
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

    public void UpdateSessionMessages(string sessionId, IReadOnlyList<ChatMessageItem> messages)
        => UpdateSession(sessionId, s => s with
        {
            Messages = messages,
            UpdatedAt = DateTimeOffset.UtcNow.ToUnixTimeSeconds()
        });

    public void PersistSessions()
    {
        try
        {
            _client.SubmitSaveSessions(new SessionStateModel(Sessions.ToArray(), ActiveSessionId));
        }
        catch (Exception ex)
        {
            _log($"セッション保存失敗: {ex.Message}");
        }
    }
}
