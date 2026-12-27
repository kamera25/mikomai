using Mikomai.Desktop.Core.Markdown;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.Services;
using Mikomai.Desktop.Core.ViewModels;
using Xunit;

namespace Mikomai.Desktop.Core.Tests;

public sealed class CorePoliciesAndViewModelTests
{
    [Fact]
    public void MarkdownParser_ExtractsHeadingsCodeAndSvgDiagrams()
    {
        var md = """
            # 構成ガイド

            VLAN設定の例です。

            ```cli
            vlan 10
            ```

            ```svg
            <svg xmlns="http://www.w3.org/2000/svg"><text>ルータA</text></svg>
            ```
            """;

        var blocks = MarkdownDocumentBuilder.Parse(md);
        Assert.Equal(4, blocks.Count);
        Assert.IsType<MarkdownHeadingBlock>(blocks[0]);
        Assert.IsType<MarkdownParagraphBlock>(blocks[1]);
        var code = Assert.IsType<MarkdownCodeBlock>(blocks[2]);
        Assert.Equal("cli", code.Language);
        var diagram = Assert.IsType<MarkdownDiagramBlock>(blocks[3]);
        Assert.Contains("ルータA", diagram.SvgSource);
    }

    [Fact]
    public void SvgSecurityPolicy_LocksDownScriptsAndExternalNavigation()
    {
        var html = SvgSecurityPolicy.BuildSandboxedHtml("<svg><script>alert(1)</script></svg>", isDarkTheme: true);
        Assert.Contains("script-src 'none'", html);
        Assert.Contains("data:image/svg+xml;base64,", html);
        Assert.DoesNotContain("<script>", html);
        Assert.True(SvgSecurityPolicy.IsAllowedNavigationUri("about:blank"));
        Assert.True(SvgSecurityPolicy.IsAllowedNavigationUri("data:image/svg+xml;base64,abc"));
        Assert.False(SvgSecurityPolicy.IsAllowedNavigationUri("https://example.com"));
        Assert.False(SvgSecurityPolicy.IsAllowedNavigationUri("javascript:alert(1)"));
    }

    [Fact]
    public void DeviceCompletionPolicy_CompletesHostnameAtCaret()
    {
        var connections = new[]
        {
            new ConnectionItem("1", null, "router-core-1", "192.0.2.1", "22", "SSH", "admin", "cisco_ios", true, false),
            new ConnectionItem("2", null, "switch-edge-2", "192.0.2.2", "22", "SSH", "admin", "cisco_ios", true, false),
        };

        var matches = DeviceCompletionPolicy.Suggest("ping rou", 8, connections);
        Assert.Equal(new[] { "router-core-1" }, matches);

        var (updated, caret) = DeviceCompletionPolicy.ApplyCompletion("ping rou", 8, matches[0]);
        Assert.Equal("ping router-core-1", updated);
        Assert.Equal(updated.Length, caret);
    }

    [Fact]
    public void PaneLayoutAndDiffFormatting_RespectConstraints()
    {
        Assert.Equal(36, PaneLayoutPolicy.MinimumSelectionRowHeight);
        Assert.True(PaneLayoutPolicy.ResizeSidebar(100).Collapsed);
        Assert.Equal(PaneLayoutPolicy.MinSidebarWidth, PaneLayoutPolicy.ResizeSidebar(180).Width);
        Assert.True(PaneLayoutPolicy.ResizeRightPane(120).Collapsed);

        var diff = UnifiedDiffFormatter.Parse(new[] { "@@ -1 +1 @@", "-old", "+new", " same" });
        Assert.Equal(DiffLineKind.Header, diff[0].Kind);
        Assert.Equal(DiffLineKind.Removed, diff[1].Kind);
        Assert.Equal(DiffLineKind.Added, diff[2].Kind);
        Assert.Equal(DiffLineKind.Context, diff[3].Kind);
    }

    [Fact]
    public void MainViewModel_HandlesStreamingApprovalExecutionAndToast()
    {
        var fake = new FakeMikomaiClient();
        var toasts = new List<(string Title, string Message)>();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, new RecordingToast(toasts));
        vm.Initialize();

        vm.ComposerText = "router-a の VLAN 10 を設定して";
        vm.SendMessage();
        Assert.True(vm.IsSending);
        Assert.Equal(2, vm.Messages.Count);

        fake.Emit(new TaskEventModel(fake.LastTaskId!, 1, 1, "Stream", StreamText: "計画を"));
        fake.Emit(new TaskEventModel(fake.LastTaskId!, 1, 1, "Stream", StreamText: "重複無視")); // duplicate seq
        Assert.Equal("計画を", vm.Messages[1].Text);

        var approval = new ApprovalCardItem("plan-1", "sha256-abc", "config", "router-a", "VLAN 10 追加", PlanStatusKind.Pending, "vlan 10", "承認してください");
        fake.Emit(new TaskEventModel(fake.LastTaskId!, 2, 1, "OperationPlan", Approval: approval));
        Assert.Single(vm.PendingApprovals);
        Assert.Contains(toasts, t => t.Title.Contains("承認"));

        vm.ApproveOperation(approval);
        Assert.Equal(PlanStatusKind.Approved, vm.PendingApprovals[0].Status);
        Assert.Equal("plan-1", fake.ApprovedPlanId);
        Assert.Equal("plan-1", fake.ExecutedPlanId);

        fake.Emit(new TaskEventModel(
            fake.LastTaskId!, 3, 1, "OperationExecution",
            Execution: new OperationExecutionItem("plan-1", ExecutionOutcomeKind.Completed, "ok", "完了", "old", "new", new[] { "-old", "+new" })));
        Assert.Equal(PlanStatusKind.Executed, vm.PendingApprovals[0].Status);
        Assert.Equal(RightPaneTab.Diff, vm.SelectedRightTab);
        Assert.Equal(2, vm.DiffLines.Count);

        fake.Emit(new TaskEventModel(fake.LastTaskId!, 4, 1, "CoreResponse", ResponseStatus: 0, ResponseText: "VLAN 10 を適用しました"));
        Assert.False(vm.IsSending);
        Assert.Equal("VLAN 10 を適用しました", vm.Messages[1].Text);
        Assert.Contains(toasts, t => t.Title.Contains("完了"));
    }

    [Fact]
    public async Task MainViewModel_WaitsForApprovalBeforeExecutingAndHandlesRejectAndUnknown()
    {
        var fake = new FakeMikomaiClient();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, new RecordingToast(new()));
        vm.Initialize();

        var asyncCard = new ApprovalCardItem("plan-async", "hash-async", "network_config", "r1", "理由", PlanStatusKind.Pending, "hostname r1", "承認してください");
        vm.PendingApprovals.Add(asyncCard);
        fake.TaskStatuses["approve-plan-async"] = ("Running", string.Empty);

        vm.ApproveOperation(asyncCard);
        Assert.Equal("plan-async", fake.ApprovedPlanId);
        Assert.Null(fake.ExecutedPlanId);
        Assert.Equal(PlanStatusKind.Pending, vm.PendingApprovals[0].Status);

        fake.TaskStatuses["approve-plan-async"] = ("Completed", string.Empty);
        var deadline = DateTime.UtcNow.AddSeconds(5);
        while (fake.ExecutedPlanId == null && DateTime.UtcNow < deadline)
        {
            await Task.Delay(10);
        }
        Assert.Equal("plan-async", fake.ExecutedPlanId);
        Assert.Equal(PlanStatusKind.Approved, vm.PendingApprovals[0].Status);

        fake.Emit(
            new TaskEventModel("exec-task", 1, 2, "OperationExecution",
                Execution: new OperationExecutionItem("plan-async", ExecutionOutcomeKind.Unknown, "", "結果不明", "old", null, Array.Empty<string>())));
        Assert.Equal(PlanStatusKind.Unknown, vm.PendingApprovals[0].Status);

        var failedCard = new ApprovalCardItem("plan-fail", "hash-fail", "network_config", "r1", "理由", PlanStatusKind.Pending, "hostname r1", "承認してください");
        vm.PendingApprovals.Add(failedCard);
        fake.TaskStatuses["approve-plan-fail"] = ("Failed", "approval hash mismatch");
        vm.ApproveOperation(failedCard);
        Assert.Equal("plan-async", fake.ExecutedPlanId);
        Assert.Equal(PlanStatusKind.Pending, vm.PendingApprovals[1].Status);

        var rejectCard = new ApprovalCardItem("plan-reject", "hash-reject", "network_config", "r1", "理由", PlanStatusKind.Pending, "hostname r1", "承認してください");
        vm.PendingApprovals.Add(rejectCard);
        vm.RejectOperation(rejectCard);
        Assert.Equal("plan-reject", fake.RejectedPlanId);
        Assert.Equal(PlanStatusKind.Rejected, vm.PendingApprovals[2].Status);
    }

    [Fact]
    public async Task MainViewModel_RerunUsesDeterministicWhenAvailableAndFallsBackToChat()
    {
        var fake = new FakeMikomaiClient
        {
            Histories =
            {
                ["hist-det"] = new AgentHistoryDetailItem("hist-det", "router-a 確認", "router-a を確認して", true, 1),
                ["hist-llm"] = new AgentHistoryDetailItem("hist-llm", "VLAN 質問", "F220 の VLAN 設定方法は？", false, 0),
            }
        };
        var toasts = new List<(string Title, string Message)>();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, new RecordingToast(toasts));
        vm.Initialize();

        vm.RerunAgentTask("hist-det");
        Assert.Equal("hist-det", fake.DeterministicRerunTaskId);
        Assert.Equal(WorkspacePage.Chat, vm.CurrentPage);
        Assert.Equal(2, vm.Messages.Count);
        Assert.Equal("router-a を確認して", vm.Messages[0].Text);
        fake.Emit(new TaskEventModel(fake.LastTaskId!, 1, 1, "Stream", StreamText: "### 決定的な再実行結果"));
        Assert.Equal("### 決定的な再実行結果", vm.Messages[1].Text);
        fake.Emit(new TaskEventModel(fake.LastTaskId!, 2, 1, "CoreResponse", ResponseStatus: 0, ResponseText: "### 決定的な再実行結果"));
        Assert.False(vm.IsSending);

        vm.RerunAgentTask("hist-llm");
        Assert.Equal("F220 の VLAN 設定方法は？", fake.LastChatMessage);

        Assert.NotNull(vm.EnqueueTaskRegistration("hist-det", "router-a 確認", "   "));

        fake.RegisterError = "頻度を解釈できませんでした";
        Assert.Null(vm.EnqueueTaskRegistration("hist-det", "router-a 確認", "不明な頻度"));
        await WaitForRegistrationQueueAsync(vm);
        Assert.Contains(toasts, t => t.Title == "タスク登録に失敗しました" && t.Message == "頻度を解釈できませんでした");

        fake.RegisterError = null;
        Assert.Null(vm.EnqueueTaskRegistration("hist-det", "router-a 確認", "5分ごと"));
        Assert.Null(vm.EnqueueTaskRegistration("hist-det", "router-a 確認2", "毎日 09:00"));
        await WaitForRegistrationQueueAsync(vm);
        Assert.Equal(new[] { "不明な頻度", "5分ごと", "毎日 09:00" }, fake.RegisteredSchedules);
        Assert.Equal(2, toasts.Count(t => t.Title == "タスクを登録しました"));
    }

    [Fact]
    public void ChatHistoryPolicy_SelectsCompleteTurnsAndSkipsWhitespace()
    {
        var messages = new[]
        {
            new ChatMessageItem("1", MessageRole.User, "質問1"),
            new ChatMessageItem("2", MessageRole.Assistant, "回答1"),
            new ChatMessageItem("3", MessageRole.User, "質問2"),
            new ChatMessageItem("4", MessageRole.Assistant, "   "),
            new ChatMessageItem("5", MessageRole.User, "質問3"),
            new ChatMessageItem("6", MessageRole.Assistant, "回答3"),
        };

        Assert.Empty(ChatHistoryPolicy.SelectEntries(messages, 0));

        var lastTwo = ChatHistoryPolicy.SelectEntries(messages, 2);
        Assert.Equal(new[] { "3", "5", "6" }, lastTwo.Select(m => m.Id));

        var all = ChatHistoryPolicy.SelectEntries(messages, 10);
        Assert.Equal(new[] { "1", "2", "3", "5", "6" }, all.Select(m => m.Id));
    }

    [Fact]
    public void MainViewModel_SendMessageAppliesHistoryLimitAndPassesConnectionHosts()
    {
        var fake = new FakeMikomaiClient
        {
            InitialSettings = SettingsModel.Default with { HistoryLimit = 1 },
            InitialConnections =
            [
                new ConnectionItem("c1", null, "router-core", "192.0.2.10", "22", "SSH", "admin", "cisco_ios", true, false),
                new ConnectionItem("c2", null, "switch-edge", "192.0.2.20", "22", "SSH", "admin", "cisco_ios", true, false),
            ],
        };
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, new RecordingToast(new()));
        vm.Initialize();

        vm.Messages.Add(new ChatMessageItem("u1", MessageRole.User, "最初の質問"));
        vm.Messages.Add(new ChatMessageItem("a1", MessageRole.Assistant, "最初の回答"));
        vm.Messages.Add(new ChatMessageItem("u2", MessageRole.User, "直近の質問"));
        vm.Messages.Add(new ChatMessageItem("a2", MessageRole.Assistant, "直近の回答"));

        vm.ComposerText = "192.0.2.10 の状態を確認して";
        vm.SendMessage();

        Assert.NotNull(fake.LastDispatchDeviceNames);
        Assert.Contains("router-core", fake.LastDispatchDeviceNames);
        Assert.Contains("192.0.2.10", fake.LastDispatchDeviceNames);
        Assert.Contains("switch-edge", fake.LastDispatchDeviceNames);
        Assert.Contains("192.0.2.20", fake.LastDispatchDeviceNames);

        Assert.NotNull(fake.LastChatRequest);
        Assert.Equal(new[] { "u2", "a2" }, fake.LastChatRequest!.History.Select(m => m.Id));
    }

    private static async Task WaitForRegistrationQueueAsync(MainViewModel vm)
    {
        for (var i = 0; i < 50; i++)
        {
            await vm.TaskRegistrationDrainTask;
            if (vm.TaskRegistrationDrainTask.IsCompleted)
            {
                await Task.Delay(10);
                if (vm.TaskRegistrationDrainTask.IsCompleted) return;
            }
        }
    }
}
