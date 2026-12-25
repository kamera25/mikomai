using System.Text;
using System.Text.RegularExpressions;
using Mikomai.Desktop.Core.Models;

namespace Mikomai.Desktop.Core.Policies;

public static class DataPathsPolicy
{
    public static string AppDataDirectory
    {
        get
        {
            var overrideDir = Environment.GetEnvironmentVariable("MIKOMAI_DATA_DIR");
            if (!string.IsNullOrWhiteSpace(overrideDir))
            {
                return overrideDir;
            }
            if (OperatingSystem.IsWindows())
            {
                var appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
                return Path.Combine(appData, "Mikomai");
            }
            if (OperatingSystem.IsMacOS())
            {
                var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
                return ResolveMacOsAppDataDirectory(home);
            }
            var xdg = Environment.GetEnvironmentVariable("XDG_DATA_HOME");
            var baseDir = !string.IsNullOrWhiteSpace(xdg)
                ? xdg
                : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".local", "share");
            return Path.Combine(baseDir, "mikomai");
        }
    }

    private static readonly string[] MacOsDataMarkers =
    [
        "surrealdb",
        "settings.json",
        "watches.json",
        "artifacts",
        "knowledge",
        "models",
        "agent-events",
    ];

    internal static string ResolveMacOsAppDataDirectory(string home)
    {
        var support = Path.Combine(home, "Library", "Application Support");
        var canonical = Path.Combine(support, "Mikomai");
        var legacy = Path.Combine(support, "MikomaiDesktopMac");
        var canonicalHasData = MacOsDataMarkers.Any(marker =>
            File.Exists(Path.Combine(canonical, marker)) || Directory.Exists(Path.Combine(canonical, marker)));
        if (!canonicalHasData && Directory.Exists(legacy))
        {
            return legacy;
        }
        return canonical;
    }

    public static string ModelCacheDirectory
    {
        get
        {
            var overrideDir = Environment.GetEnvironmentVariable("MIKOMAI_E5_CACHE_DIR");
            if (!string.IsNullOrWhiteSpace(overrideDir))
            {
                return overrideDir;
            }
            if (OperatingSystem.IsWindows())
            {
                var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                return Path.Combine(localAppData, "Mikomai", "models");
            }
            if (OperatingSystem.IsMacOS())
            {
                return Path.Combine(AppDataDirectory, "models");
            }
            return Path.Combine(AppDataDirectory, "models");
        }
    }

    public static string ArtifactsDirectory => Path.Combine(AppDataDirectory, "artifacts");
    public static string SurrealDbDirectory => Path.Combine(AppDataDirectory, "surrealdb");
    public static string KnowledgeDirectory => Path.Combine(AppDataDirectory, "knowledge");

    public static string ExpandTilde(string path)
    {
        if (string.IsNullOrEmpty(path) || path[0] != '~')
        {
            return path;
        }
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        if (string.IsNullOrEmpty(home))
        {
            return path;
        }
        if (path.Length == 1)
        {
            return home;
        }
        if (path[1] is '/' or '\\')
        {
            return Path.Combine(home, path[2..]);
        }
        return path;
    }

    public static string ResolveDocumentsDirectory(
        string? configured,
        string? envOverride = null,
        string? baseDirectory = null,
        string? currentDirectory = null,
        Func<string, bool>? directoryExists = null)
    {
        if (!string.IsNullOrWhiteSpace(configured))
        {
            return ExpandTilde(configured.Trim());
        }
        var env = envOverride ?? Environment.GetEnvironmentVariable("MIKOMAI_DOCS_DIR");
        if (!string.IsNullOrWhiteSpace(env))
        {
            return ExpandTilde(env.Trim());
        }
        var exists = directoryExists ?? Directory.Exists;
        var effectiveBase = baseDirectory ?? AppContext.BaseDirectory;
        var bundled = !string.IsNullOrWhiteSpace(effectiveBase)
            ? Path.Combine(effectiveBase, "nw-docs")
            : string.Empty;
        if (!string.IsNullOrEmpty(bundled) && exists(bundled))
        {
            return bundled;
        }
        var effectiveCurrent = currentDirectory ?? Environment.CurrentDirectory;
        if (!string.IsNullOrWhiteSpace(effectiveCurrent))
        {
            var repoDocs = Path.Combine(effectiveCurrent, "nw-docs");
            if (exists(repoDocs))
            {
                return repoDocs;
            }
        }
        return !string.IsNullOrEmpty(bundled) ? bundled : string.Empty;
    }

    public static string ResolveKnowledgeDirectory(string? configured, string? envOverride = null)
    {
        if (!string.IsNullOrWhiteSpace(configured))
        {
            return ExpandTilde(configured.Trim());
        }
        var env = envOverride ?? Environment.GetEnvironmentVariable("MIKOMAI_KNOWLEDGE_DIR");
        if (!string.IsNullOrWhiteSpace(env))
        {
            return ExpandTilde(env.Trim());
        }
        return KnowledgeDirectory;
    }
}

public static class SvgSecurityPolicy
{
    public const string ContentSecurityPolicy =
        "default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none';";

    /// <summary>
    /// Wraps SVG markup as a base64 data-URI image inside a CSP-locked HTML document.
    /// Scripts, external stylesheets, external images, and active SVG events cannot execute.
    /// </summary>
    public static string BuildSandboxedHtml(string svgMarkup, bool isDarkTheme)
    {
        var trimmed = (svgMarkup ?? string.Empty).Trim();
        var base64 = Convert.ToBase64String(Encoding.UTF8.GetBytes(trimmed));
        var background = isDarkTheme ? "#1E1E1E" : "#FFFFFF";
        return $$"""
            <!DOCTYPE html>
            <html lang="ja">
            <head>
            <meta charset="utf-8" />
            <meta http-equiv="Content-Security-Policy" content="{{ContentSecurityPolicy}}" />
            <style>
              html, body {
                margin: 0;
                padding: 8px;
                background: {{background}};
                display: flex;
                align-items: center;
                justify-content: center;
                overflow: auto;
              }
              img {
                max-width: 100%;
                height: auto;
                display: block;
              }
            </style>
            </head>
            <body>
              <img alt="ネットワーク構成図" src="data:image/svg+xml;base64,{{base64}}" />
            </body>
            </html>
            """;
    }

    public static bool IsAllowedNavigationUri(string? uri)
    {
        if (string.IsNullOrWhiteSpace(uri))
        {
            return false;
        }
        return uri.Equals("about:blank", StringComparison.OrdinalIgnoreCase)
               || uri.StartsWith("data:text/html", StringComparison.OrdinalIgnoreCase)
               || uri.StartsWith("data:image/svg+xml", StringComparison.OrdinalIgnoreCase);
    }
}

public static class UnifiedDiffFormatter
{
    public static IReadOnlyList<DiffLineItem> Parse(IEnumerable<string> rawLines)
    {
        var result = new List<DiffLineItem>();
        var number = 1;
        foreach (var line in rawLines)
        {
            var kind = line.StartsWith("@@", StringComparison.Ordinal)
                       || line.StartsWith("--- ", StringComparison.Ordinal)
                       || line.StartsWith("+++ ", StringComparison.Ordinal)
                ? DiffLineKind.Header
                : line.StartsWith('+')
                    ? DiffLineKind.Added
                    : line.StartsWith('-')
                        ? DiffLineKind.Removed
                        : DiffLineKind.Context;

            var prefix = kind switch
            {
                DiffLineKind.Added => "+",
                DiffLineKind.Removed => "-",
                DiffLineKind.Header => " ",
                _ => " "
            };
            result.Add(new DiffLineItem(number++, prefix, line, kind));
        }
        return result;
    }
}

public static class DeviceCompletionPolicy
{
    public const string LocalhostDetailLabel = "このコンピュータ";
    public const string RecentIpDetailLabel = "過去に投入したIPアドレス";

    private static readonly Regex RecentHostRegex = new(
        @"@([a-zA-Z0-9.-]+)|\b(?:\d{1,3}\.){3}\d{1,3}\b",
        RegexOptions.Compiled);

    public static string NormalizeFullWidthAscii(string value)
    {
        if (string.IsNullOrEmpty(value))
        {
            return value;
        }
        var buffer = value.ToCharArray();
        var changed = false;
        for (var i = 0; i < buffer.Length; i++)
        {
            if (buffer[i] is >= '\uFF01' and <= '\uFF5E')
            {
                buffer[i] = (char)(buffer[i] - 0xFEE0);
                changed = true;
            }
        }
        return changed ? new string(buffer) : value;
    }

    public static (int Start, int Length, string Query)? ExtractMentionContext(string input, int caretIndex)
    {
        if (string.IsNullOrEmpty(input))
        {
            return null;
        }
        var safeCaret = Math.Clamp(caretIndex, 0, input.Length);
        var atIndex = input.LastIndexOfAny(new[] { '@', '＠' }, safeCaret == 0 ? 0 : safeCaret - 1, safeCaret);
        if (atIndex < 0)
        {
            return null;
        }
        var rawQuery = input[(atIndex + 1)..safeCaret];
        if (rawQuery.Any(char.IsWhiteSpace))
        {
            return null;
        }
        return (atIndex, safeCaret - atIndex, NormalizeFullWidthAscii(rawQuery));
    }

    public static IReadOnlyList<HostSuggestionItem> SuggestHosts(
        string input,
        int caretIndex,
        IReadOnlyList<ConnectionItem> connections,
        IReadOnlyList<string>? recentIps = null)
    {
        if (ExtractMentionContext(input, caretIndex) is { } mention)
        {
            var query = mention.Query;
            var results = new List<HostSuggestionItem>();
            var seenIps = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            if (query.Length == 0
                || "localhost".Contains(query, StringComparison.OrdinalIgnoreCase)
                || LocalhostDetailLabel.Contains(query, StringComparison.Ordinal))
            {
                results.Add(new HostSuggestionItem("localhost", LocalhostDetailLabel));
                seenIps.Add("127.0.0.1");
                seenIps.Add("localhost");
            }

            foreach (var connection in connections)
            {
                if (!string.Equals(connection.Name, "localhost", StringComparison.OrdinalIgnoreCase)
                    && (query.Length == 0
                        || connection.Name.Contains(query, StringComparison.OrdinalIgnoreCase)
                        || connection.Host.Contains(query, StringComparison.OrdinalIgnoreCase)))
                {
                    results.Add(new HostSuggestionItem(connection.Name, connection.Host));
                }
                if (!string.IsNullOrWhiteSpace(connection.Host))
                {
                    seenIps.Add(connection.Host);
                }
            }

            if (recentIps != null)
            {
                foreach (var ip in recentIps)
                {
                    if (!string.IsNullOrWhiteSpace(ip)
                        && !seenIps.Contains(ip)
                        && (query.Length == 0
                            || ip.Contains(query, StringComparison.OrdinalIgnoreCase)
                            || RecentIpDetailLabel.Contains(query, StringComparison.Ordinal)))
                    {
                        results.Add(new HostSuggestionItem(ip, RecentIpDetailLabel));
                        seenIps.Add(ip);
                    }
                }
            }

            return results;
        }

        var token = ExtractCurrentToken(input, caretIndex, out _);
        if (string.IsNullOrWhiteSpace(token))
        {
            return Array.Empty<HostSuggestionItem>();
        }
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var matches = new List<HostSuggestionItem>();
        foreach (var connection in connections)
        {
            if (!string.IsNullOrWhiteSpace(connection.Name)
                && connection.Name.StartsWith(token, StringComparison.OrdinalIgnoreCase)
                && seen.Add(connection.Name))
            {
                matches.Add(new HostSuggestionItem(connection.Name, connection.Host));
            }
            if (!string.IsNullOrWhiteSpace(connection.Host)
                && connection.Host.StartsWith(token, StringComparison.OrdinalIgnoreCase)
                && seen.Add(connection.Host))
            {
                matches.Add(new HostSuggestionItem(connection.Host, connection.Name));
            }
        }
        if (recentIps != null)
        {
            foreach (var ip in recentIps)
            {
                if (!string.IsNullOrWhiteSpace(ip)
                    && ip.StartsWith(token, StringComparison.OrdinalIgnoreCase)
                    && seen.Add(ip))
                {
                    matches.Add(new HostSuggestionItem(ip, RecentIpDetailLabel));
                }
            }
        }
        matches.Sort((a, b) => StringComparer.OrdinalIgnoreCase.Compare(a.Hostname, b.Hostname));
        return matches;
    }

    public static IReadOnlyList<string> Suggest(string input, int caretIndex, IReadOnlyList<ConnectionItem> connections)
        => Suggest(input, caretIndex, connections, recentIps: null);

    public static IReadOnlyList<string> Suggest(
        string input,
        int caretIndex,
        IReadOnlyList<ConnectionItem> connections,
        IReadOnlyList<string>? recentIps)
        => SuggestHosts(input, caretIndex, connections, recentIps)
            .Select(h => h.Hostname)
            .ToArray();

    public static (string Text, int CaretIndex) ApplyCompletion(string input, int caretIndex, string completion)
    {
        var safeCaret = Math.Clamp(caretIndex, 0, input.Length);
        if (ExtractMentionContext(input, safeCaret) is { } mention)
        {
            var beforeMention = input[..mention.Start];
            var afterMention = input[safeCaret..];
            var inserted = completion + " ";
            return (beforeMention + inserted + afterMention, beforeMention.Length + inserted.Length);
        }

        _ = ExtractCurrentToken(input, safeCaret, out var start);
        var before = input[..start];
        var after = input[safeCaret..];
        var updated = before + completion + after;
        return (updated, before.Length + completion.Length);
    }

    public static IReadOnlyList<string> ExtractRecentHostCandidates(string text)
    {
        if (string.IsNullOrEmpty(text))
        {
            return Array.Empty<string>();
        }
        var seen = new HashSet<string>(StringComparer.Ordinal);
        var result = new List<string>();
        foreach (Match match in RecentHostRegex.Matches(text))
        {
            var value = match.Groups[1].Success ? match.Groups[1].Value : match.Value;
            if (!string.IsNullOrEmpty(value) && seen.Add(value))
            {
                result.Add(value);
            }
        }
        return result;
    }

    public static IReadOnlyList<string> UpdateRecentHosts(
        IEnumerable<string> hosts,
        IReadOnlyList<string> current,
        int limit = 10)
    {
        var incoming = hosts as IReadOnlyCollection<string> ?? hosts.ToArray();
        if (incoming.Count == 0)
        {
            return current;
        }
        var cap = Math.Max(0, limit);
        var seen = new HashSet<string>(StringComparer.Ordinal);
        var updated = new List<string>(cap);
        foreach (var candidate in incoming.Concat(current))
        {
            if (updated.Count >= cap)
            {
                break;
            }
            if (seen.Add(candidate))
            {
                updated.Add(candidate);
            }
        }
        return updated;
    }

    private static string ExtractCurrentToken(string input, int caretIndex, out int tokenStart)
    {
        if (string.IsNullOrEmpty(input))
        {
            tokenStart = 0;
            return string.Empty;
        }
        var safeCaret = Math.Clamp(caretIndex, 0, input.Length);
        var start = safeCaret;
        while (start > 0 && !char.IsWhiteSpace(input[start - 1]))
        {
            start--;
        }
        tokenStart = start;
        return input[start..safeCaret];
    }
}

public sealed class ChatScrollFollowState
{
    private const double BottomTolerance = 24.0;

    public bool IsFollowingBottom { get; private set; } = true;

    public void OnScrollChanged(double verticalOffset, double scrollableHeight)
    {
        var distanceFromBottom = scrollableHeight - verticalOffset;
        IsFollowingBottom = distanceFromBottom <= BottomTolerance;
    }

    public void OnUserSentMessage() => IsFollowingBottom = true;

    public void ResumeFollowing() => IsFollowingBottom = true;
}

public static class PaneLayoutPolicy
{
    public const double MinSidebarWidth = 220;
    public const double DefaultSidebarWidth = 264;
    public const double MaxSidebarWidth = 420;
    public const double SidebarCollapseThreshold = 140;

    public const double MinRightPaneWidth = 300;
    public const double DefaultRightPaneWidth = 400;
    public const double MaxRightPaneWidth = 720;
    public const double RightPaneCollapseThreshold = 180;

    public const double MinimumSelectionRowHeight = 36;

    public static (double Width, bool Collapsed) ResizeSidebar(double requestedWidth)
    {
        if (requestedWidth < SidebarCollapseThreshold)
        {
            return (DefaultSidebarWidth, true);
        }
        return (Math.Clamp(requestedWidth, MinSidebarWidth, MaxSidebarWidth), false);
    }

    public static (double Width, bool Collapsed) ResizeRightPane(double requestedWidth)
    {
        if (requestedWidth < RightPaneCollapseThreshold)
        {
            return (DefaultRightPaneWidth, true);
        }
        return (Math.Clamp(requestedWidth, MinRightPaneWidth, MaxRightPaneWidth), false);
    }
}

public static class ChatHistoryPolicy
{
    public static IReadOnlyList<ChatMessageItem> SelectEntries(
        IReadOnlyList<ChatMessageItem> messages,
        long turnLimit)
    {
        if (turnLimit <= 0 || messages.Count == 0)
        {
            return Array.Empty<ChatMessageItem>();
        }
        var userStarts = new List<int>();
        for (var i = 0; i < messages.Count; i++)
        {
            if (messages[i].Role == MessageRole.User)
            {
                userStarts.Add(i);
            }
        }
        if (userStarts.Count == 0)
        {
            return Array.Empty<ChatMessageItem>();
        }
        var keep = turnLimit >= userStarts.Count ? userStarts.Count : (int)turnLimit;
        var startIndex = userStarts[userStarts.Count - keep];
        var selected = new List<ChatMessageItem>();
        for (var i = startIndex; i < messages.Count; i++)
        {
            if (!string.IsNullOrWhiteSpace(messages[i].Text))
            {
                selected.Add(messages[i]);
            }
        }
        return selected;
    }
}
