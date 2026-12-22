using System.Text;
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
    public static IReadOnlyList<string> Suggest(string input, int caretIndex, IReadOnlyList<ConnectionItem> connections)
    {
        var token = ExtractCurrentToken(input, caretIndex, out _);
        if (string.IsNullOrWhiteSpace(token))
        {
            return Array.Empty<string>();
        }
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var matches = new List<string>();
        foreach (var connection in connections)
        {
            foreach (var candidate in new[] { connection.Name, connection.Host })
            {
                if (!string.IsNullOrWhiteSpace(candidate)
                    && candidate.StartsWith(token, StringComparison.OrdinalIgnoreCase)
                    && seen.Add(candidate))
                {
                    matches.Add(candidate);
                }
            }
        }
        matches.Sort(StringComparer.OrdinalIgnoreCase);
        return matches;
    }

    public static (string Text, int CaretIndex) ApplyCompletion(string input, int caretIndex, string completion)
    {
        _ = ExtractCurrentToken(input, caretIndex, out var start);
        var safeCaret = Math.Clamp(caretIndex, 0, input.Length);
        var before = input[..start];
        var after = input[safeCaret..];
        var updated = before + completion + after;
        return (updated, before.Length + completion.Length);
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
