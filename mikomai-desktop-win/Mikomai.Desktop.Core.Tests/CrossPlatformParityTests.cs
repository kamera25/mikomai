using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Xunit;

namespace Mikomai.Desktop.Core.Tests;

public sealed class CrossPlatformParityTests
{
    [Fact]
    public void SettingsModel_DefaultMatchesRustCanonicalDefaults()
    {
        var defaults = SettingsModel.Default;
        Assert.Equal(5, defaults.HistoryLimit);
        Assert.Equal(0.0, defaults.Temperature);
        Assert.Equal(1.1, defaults.RepetitionPenalty);
        Assert.Equal(30, defaults.McpTimeout);
        Assert.Equal("auto", defaults.IpVersion);
        Assert.Equal(9600, defaults.ConsoleBaudRate);
        Assert.Equal(10, defaults.CacheExpiryMinutes);
        Assert.Equal(8192, defaults.NCtx);
        Assert.Equal(2048, defaults.MaxGen);
        Assert.Equal(500, defaults.PromptKeepTokens);
        Assert.True(defaults.MtpEnabled);
    }

    [Fact]
    public void DataPathsPolicy_ResolvesDocumentsKnowledgeAndTildeExpansion()
    {
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        Assert.Equal(Path.Combine(home, "docs"), DataPathsPolicy.ExpandTilde("~/docs"));
        Assert.Equal(home, DataPathsPolicy.ExpandTilde("~"));
        Assert.Equal("/abs/path", DataPathsPolicy.ExpandTilde("/abs/path"));

        var bundled = Path.Combine("/opt/mikomai", "nw-docs");
        var repo = Path.Combine("/repo/mikomai", "nw-docs");

        Assert.Equal(
            Path.Combine(home, "custom-docs"),
            DataPathsPolicy.ResolveDocumentsDirectory("~/custom-docs", envOverride: "/env-docs", baseDirectory: "/opt/mikomai", currentDirectory: "/repo/mikomai", directoryExists: _ => true));
        Assert.Equal(
            bundled,
            DataPathsPolicy.ResolveDocumentsDirectory(null, envOverride: "", baseDirectory: "/opt/mikomai", currentDirectory: "/repo/mikomai", directoryExists: p => p == bundled));
        Assert.Equal(
            repo,
            DataPathsPolicy.ResolveDocumentsDirectory(null, envOverride: "", baseDirectory: "/opt/mikomai", currentDirectory: "/repo/mikomai", directoryExists: p => p == repo));
        Assert.Equal(
            Path.Combine(home, "custom-knowledge"),
            DataPathsPolicy.ResolveKnowledgeDirectory("~/custom-knowledge", envOverride: "/env-knowledge"));
        Assert.Equal(
            DataPathsPolicy.KnowledgeDirectory,
            DataPathsPolicy.ResolveKnowledgeDirectory(null, envOverride: ""));
    }

    [Fact]
    public void SessionTitlePolicy_TruncatesAt36CharsMatchingMacOS()
    {
        Assert.Equal("新しい会話", ChatSubmissionPolicy.FormatSessionTitle("   "));
        var longText = new string('あ', 45);
        var formatted = ChatSubmissionPolicy.FormatSessionTitle($"  {longText}  ");
        Assert.Equal(36, formatted.Length);
        Assert.Equal(new string('あ', 36), formatted);
    }

    [Fact]
    public void DeviceCompletionPolicy_SupportsAtAndFullWidthMentionsLocalhostAndRecentIps()
    {
        var connections = new[]
        {
            new ConnectionItem("1", null, "router-core", "10.0.0.1", "22", "SSH", "admin", "cisco_ios", true, false),
            new ConnectionItem("2", null, "Local-Edge", "192.0.2.5", "22", "SSH", "admin", "cisco_ios", true, false),
        };
        var recent = new[] { "10.0.0.1", "10.0.0.2" };

        var bare = DeviceCompletionPolicy.SuggestHosts("@", 1, connections, recent);
        Assert.Equal(new[] { "localhost", "router-core", "Local-Edge", "10.0.0.2" }, bare.Select(h => h.Hostname));
        Assert.Equal(DeviceCompletionPolicy.LocalhostDetailLabel, bare[0].Detail);
        Assert.Equal(DeviceCompletionPolicy.RecentIpDetailLabel, bare[3].Detail);

        var fullWidth = DeviceCompletionPolicy.SuggestHosts("＠ＬＯＣＡＬ", 6, connections, recent);
        Assert.Equal(new[] { "localhost", "Local-Edge" }, fullWidth.Select(h => h.Hostname));

        var (replaced, caret) = DeviceCompletionPolicy.ApplyCompletion("check @", 7, "localhost");
        Assert.Equal("check localhost ", replaced);
        Assert.Equal(replaced.Length, caret);

        var extracted = DeviceCompletionPolicy.ExtractRecentHostCandidates("ping @router-core and 198.51.100.1 then 198.51.100.1");
        Assert.Equal(new[] { "router-core", "198.51.100.1" }, extracted);

        var current = Enumerable.Range(1, 10).Select(i => $"192.0.2.{i}").ToArray();
        var updated = DeviceCompletionPolicy.UpdateRecentHosts(["198.51.100.1", current[0], "198.51.100.2"], current);
        Assert.Equal(10, updated.Count);
        Assert.Equal(new[] { "198.51.100.1", "192.0.2.1", "198.51.100.2" }, updated.Take(3));
    }

    [Fact]
    public void ChatSubmissionQueueAndLifecycle_MatchesMacOSQueueAndCancellationSemantics()
    {
        var lifecycle = new ChatResponseLifecycle();
        var queue = new ChatSubmissionQueue();
        var first = lifecycle.Begin("s1");
        Assert.NotNull(first);
        Assert.Null(lifecycle.Begin("s1"));

        var queued = new QueuedChatSubmissionItem("q1", "s1", "次の質問", Array.Empty<AttachmentItem>());
        queue.Enqueue(new QueuedChatSubmissionItem("q-empty", "s1", "   ", Array.Empty<AttachmentItem>()));
        queue.Enqueue(new QueuedChatSubmissionItem("q-deleted", "deleted", "破棄", Array.Empty<AttachmentItem>()));
        queue.Enqueue(queued);
        Assert.Null(queue.TakeNext(lifecycle.IsWorking, new HashSet<string> { "s1" }));

        lifecycle.Cancel();
        Assert.True(lifecycle.IsCancelling);
        Assert.False(lifecycle.AcceptsChunk(first!));
        Assert.Equal("途中\n\n(生成を停止しました)", lifecycle.FinalText("途中", "遅れた回答"));
        Assert.Equal("生成を停止しました。", lifecycle.FinalText("", "遅れた回答"));

        lifecycle.Finish("stale-id");
        Assert.True(lifecycle.IsWorking);

        lifecycle.Finish(first!);
        Assert.False(lifecycle.IsWorking);
        var next = queue.TakeNext(lifecycle.IsWorking, new HashSet<string> { "s1" });
        Assert.Equal(queued, next);
    }
}
