using Mikomai.Desktop.Core.Models;

namespace Mikomai.Desktop.Core.Policies;

public static class ChatSubmissionPolicy
{
    public const int MaxSessionTitleLength = 36;
    public const string DefaultSessionTitle = "新しい会話";
    public const string DefaultAttachmentPrompt = "添付ファイルを確認してください。";

    public static string NormalizedPrompt(string? prompt)
        => (prompt ?? string.Empty).Trim();

    public static bool HasContent(string? prompt, int attachmentCount)
        => !string.IsNullOrEmpty(NormalizedPrompt(prompt)) || attachmentCount > 0;

    public static bool CanStop(bool isWorking, bool isCancelling)
        => isWorking && !isCancelling;

    public static string FormatSessionTitle(string? text)
    {
        var trimmed = NormalizedPrompt(text);
        if (string.IsNullOrEmpty(trimmed))
        {
            return DefaultSessionTitle;
        }
        return trimmed.Length > MaxSessionTitleLength
            ? trimmed[..MaxSessionTitleLength]
            : trimmed;
    }
}

/// <summary>
/// Keeps pending chat submissions outside conversation history until the engine is free.
/// Mirrors macOS <c>ChatSubmissionQueue</c>.
/// </summary>
public sealed class ChatSubmissionQueue
{
    private readonly List<QueuedChatSubmissionItem> _submissions = new();

    public IReadOnlyList<QueuedChatSubmissionItem> Submissions => _submissions;

    public void Enqueue(QueuedChatSubmissionItem submission)
    {
        if (!ChatSubmissionPolicy.HasContent(submission.Prompt, submission.Attachments.Count))
        {
            return;
        }
        _submissions.Add(submission);
    }

    public QueuedChatSubmissionItem? TakeNext(bool isWorking, IReadOnlySet<string> validSessionIds)
    {
        if (isWorking)
        {
            return null;
        }
        _submissions.RemoveAll(s => !validSessionIds.Contains(s.SessionId));
        if (_submissions.Count == 0)
        {
            return null;
        }
        var next = _submissions[0];
        _submissions.RemoveAt(0);
        return next;
    }

    public void Remove(string submissionId)
        => _submissions.RemoveAll(s => s.Id == submissionId);

    public void RemoveForSession(string sessionId)
        => _submissions.RemoveAll(s => s.SessionId == sessionId);
}

/// <summary>
/// Owns a single in-flight chat/rerun request until completion, including cancellation cleanup.
/// Mirrors macOS <c>ChatResponseLifecycle</c>.
/// </summary>
public sealed class ChatResponseLifecycle
{
    public string? RequestId { get; private set; }
    public string? SessionId { get; private set; }
    public bool IsCancelling { get; private set; }
    public bool IsWorking => RequestId != null;

    public string? Begin(string sessionId)
    {
        if (IsWorking)
        {
            return null;
        }
        var id = Guid.NewGuid().ToString();
        RequestId = id;
        SessionId = sessionId;
        IsCancelling = false;
        return id;
    }

    public bool ShowsProgress(string? sessionId)
        => IsWorking && SessionId == sessionId;

    public bool AcceptsChunk(string requestId)
        => RequestId == requestId && !IsCancelling;

    public string FinalText(string streamed, string answer)
    {
        if (!IsCancelling)
        {
            return answer;
        }
        var partial = (streamed ?? string.Empty).Trim();
        return string.IsNullOrEmpty(partial)
            ? "生成を停止しました。"
            : $"{partial}\n\n(生成を停止しました)";
    }

    public void Cancel()
    {
        if (!IsWorking)
        {
            return;
        }
        IsCancelling = true;
    }

    public void Finish(string requestId)
    {
        if (RequestId != requestId)
        {
            return;
        }
        RequestId = null;
        SessionId = null;
        IsCancelling = false;
    }
}

public static class ConnectionProtocolPolicy
{
    public static string NormalizeProtocol(string? connectionType)
        => (connectionType ?? "SSH").ToLowerInvariant() switch
        {
            "telnet" => "Telnet",
            "console" or "serial" => "Console",
            _ => "SSH"
        };

    public static string DefaultPort(string? connectionType)
        => NormalizeProtocol(connectionType) switch
        {
            "Telnet" => "23",
            "Console" => string.Empty,
            _ => "22"
        };
}
