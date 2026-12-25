using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Services;
using Mikomai.Desktop.Core.ViewModels;
using Xunit;

namespace Mikomai.Desktop.Core.Tests;

public sealed class DomainViewModelsTests
{
    [Fact]
    public void MainViewModel_QueuesSubmissionsWhileSendingAndDrainsFIFO()
    {
        var fake = new FakeMikomaiClient();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, NoOpNotificationService.Instance);
        vm.Initialize();

        vm.ComposerText = "最初の質問";
        vm.SendMessage();
        var firstTaskId = fake.LastTaskId!;
        Assert.True(vm.IsSending);
        Assert.Empty(vm.QueuedSubmissions);

        vm.ComposerText = "2番目の質問";
        vm.SendMessage();
        vm.ComposerText = "キャンセル予定";
        vm.SendMessage();
        Assert.Equal(2, vm.QueuedSubmissions.Count);
        Assert.Single(fake.SubmittedChats);

        vm.RemoveQueuedSubmission(vm.QueuedSubmissions[1].Id);
        Assert.Single(vm.QueuedSubmissions);

        fake.Emit(new TaskEventModel(firstTaskId, 1, 1, "CoreResponse", ResponseStatus: 0, ResponseText: "最初の回答"));
        Assert.Equal(2, fake.SubmittedChats.Count);
        Assert.Equal("2番目の質問", fake.SubmittedChats[1].Message);
        Assert.True(vm.IsSending);
        Assert.Empty(vm.QueuedSubmissions);

        // Verify deleting a session drops its queued submissions.
        var tempSession = vm.SessionStore.CreateNewSession();
        vm.ComposerText = "削除される会話の質問";
        vm.SendMessage();
        Assert.Single(vm.QueuedSubmissions);
        vm.DeleteSession(tempSession.Id);
        Assert.Empty(vm.QueuedSubmissions);
    }

    [Fact]
    public void MainViewModel_CancelRejectsLateChunksAndPreservesPartialText()
    {
        var fake = new FakeMikomaiClient();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, NoOpNotificationService.Instance);
        vm.Initialize();

        vm.ComposerText = "長い調査";
        vm.SendMessage();
        var taskId = fake.LastTaskId!;

        fake.Emit(new TaskEventModel(taskId, 1, 1, "Stream", StreamText: "途中結果"));
        Assert.Equal("途中結果", vm.Messages[1].Text);

        vm.CancelActiveTask();
        Assert.True(vm.IsCancelling);
        Assert.Contains(taskId, fake.CancelledTaskIds);

        fake.Emit(new TaskEventModel(taskId, 2, 1, "Stream", StreamText: "無視されるべき追記"));
        Assert.Equal("途中結果", vm.Messages[1].Text);

        fake.Emit(new TaskEventModel(taskId, 3, 1, "CoreResponse", ResponseStatus: 0, ResponseText: "遅れて届いた最終回答"));
        Assert.False(vm.IsSending);
        Assert.False(vm.IsCancelling);
        Assert.Equal("途中結果\n\n(生成を停止しました)", vm.Messages[1].Text);
    }

    [Fact]
    public void MainViewModel_UpdatesRecentIpsAndResolvesDefaultPathsOnSend()
    {
        var fake = new FakeMikomaiClient();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, NoOpNotificationService.Instance);
        vm.Initialize();

        vm.ComposerText = "198.51.100.42 に接続して確認して";
        vm.SendMessage();

        Assert.Contains("198.51.100.42", vm.Settings.RecentIps);
        Assert.NotEmpty(fake.SavedSettingsHistory);
        Assert.NotNull(fake.LastChatRequest);
        Assert.False(string.IsNullOrWhiteSpace(fake.LastChatRequest!.KnowledgeDirectory));
    }

    [Fact]
    public void SettingsViewModel_AutoConfiguresModelOnStartupWhenModelFileExists()
    {
        var fake = new FakeMikomaiClient
        {
            InitialSettings = SettingsModel.Default with { ModelPath = "/models/gemma.gguf" },
            InitialModelStatus = new ModelStatusModel(LlmBackendKind.LlamaCpp, ReadinessKind.NotLoaded, null, null),
        };
        var vm = new MainViewModel(
            fake,
            ImmediateDispatcherService.Instance,
            NoOpNotificationService.Instance,
            fileExists: path => path == "/models/gemma.gguf");
        vm.Initialize();

        Assert.Single(fake.ConfigureModelCalls);
        Assert.Equal("/models/gemma.gguf", fake.ConfigureModelCalls[0].ModelPath);
        Assert.Equal(ReadinessKind.Available, vm.ModelStatus.Readiness);
    }

    [Fact]
    public void ConnectionsViewModel_TestsCancelsAndValidatesConnections()
    {
        var fake = new FakeMikomaiClient();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, NoOpNotificationService.Instance);
        vm.Initialize();

        var invalid = new ConnectionItem("c1", null, "edge", "", "22", "SSH", "admin", "cisco_ios", false, false);
        Assert.NotNull(vm.ValidateConnection(invalid).ErrorMessage);

        var valid = invalid with { Host = "192.0.2.50" };
        Assert.Null(vm.ValidateConnection(valid).ErrorMessage);

        vm.SaveConnection(valid, "secret", null);
        Assert.True(vm.Connections[0].HasPassword);
        Assert.False(vm.Connections[0].HasEnablePassword);

        vm.StartConnectionTest(vm.Connections[0], null, null, 10);
        Assert.True(vm.IsTestingConnection);
        var testTaskId = fake.LastTestTaskId!;

        fake.Emit(new TaskEventModel(testTaskId, 1, 1, "Completed", LifecycleText: "ログインに成功しました"));
        Assert.False(vm.IsTestingConnection);
        Assert.NotNull(vm.LastConnectionTestResult);
        Assert.True(vm.LastConnectionTestResult!.Succeeded);
        Assert.Equal("ログインに成功しました", vm.LastConnectionTestResult.Message);

        vm.StartConnectionTest(vm.Connections[0]);
        var cancelledTaskId = fake.LastTestTaskId!;
        vm.CancelConnectionTest();
        Assert.False(vm.IsTestingConnection);
        Assert.True(vm.LastConnectionTestResult!.Cancelled);
        Assert.Contains(cancelledTaskId, fake.CancelledTaskIds);
    }

    [Fact]
    public void MainViewModel_HandlesLockWaitAndTaskProposalEvents()
    {
        var fake = new FakeMikomaiClient();
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, NoOpNotificationService.Instance);
        vm.Initialize();

        vm.ComposerText = "ルータを確認して監視タスクを提案して";
        vm.SendMessage();
        var taskId = fake.LastTaskId!;

        fake.Emit(new TaskEventModel(
            taskId, 1, 1, "AwaitingUser",
            LockWait: new DeviceLockWaitItem("router-a", 30, "機器ロック解放を待機中")));
        Assert.True(vm.IsWaitingDeviceLock);
        Assert.Equal("機器ロック解放を待機中", vm.DeviceLockWaitMessage);

        vm.ResumeActiveTask();
        Assert.Contains(taskId, fake.ResumedTaskIds);
        Assert.False(vm.IsWaitingDeviceLock);

        fake.Emit(new TaskEventModel(
            taskId, 2, 1, "TaskProposal",
            TaskProposal: new TaskProposalItem("prop-1", "Create", null, "定期確認", "5分ごとに確認")));
        Assert.NotNull(vm.PendingTaskProposal);
        Assert.Equal("prop-1", vm.PendingTaskProposal!.ProposalId);

        vm.DismissTaskProposal();
        Assert.Null(vm.PendingTaskProposal);
    }

    [Fact]
    public void MainViewModel_ForwardsPropertyChangedFromDomainViewModels()
    {
        var fake = new FakeMikomaiClient
        {
            InitialSettings = SettingsModel.Default with { HistoryLimit = 8 },
        };
        var vm = new MainViewModel(fake, ImmediateDispatcherService.Instance, NoOpNotificationService.Instance);
        var changed = new List<string?>();
        vm.PropertyChanged += (_, e) => changed.Add(e.PropertyName);

        vm.Initialize();
        vm.SelectedRightTab = RightPaneTab.Logs;
        vm.ComposerText = "hello";
        vm.IsWatchRunning = true;

        Assert.Contains(nameof(MainViewModel.Settings), changed);
        Assert.Contains(nameof(MainViewModel.ModelStatus), changed);
        Assert.Contains(nameof(MainViewModel.ActiveSessionId), changed);
        Assert.Contains(nameof(MainViewModel.SelectedRightTab), changed);
        Assert.Contains(nameof(MainViewModel.ComposerText), changed);
        Assert.Contains(nameof(MainViewModel.IsWatchRunning), changed);
    }
}
