using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Mikomai.Desktop.Core.ViewModels;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class AgentTasksView : UserControl
{
    private MainViewModel? _viewModel;

    public AgentTasksView()
    {
        InitializeComponent();
    }

    public void Bind(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        TaskList.ItemsSource = viewModel.AgentTasks;
        AuditList.ItemsSource = viewModel.AuditRecords;
    }

    private void OnRefreshClick(object sender, RoutedEventArgs e) => _viewModel?.RefreshAgentTasks();
    private void OnDeleteAllClick(object sender, RoutedEventArgs e) => _viewModel?.DeleteAllAgentTasks();

    private void OnRerunTaskClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string taskId })
        {
            _viewModel?.RerunAgentTask(taskId);
        }
    }

    private async void OnRegisterTaskClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel == null || sender is not FrameworkElement { Tag: string taskId })
        {
            return;
        }
        var inputBox = new TextBox
        {
            PlaceholderText = "例: 5分ごと / 毎日 09:00 / 毎週月曜 10:00",
        };
        var errorText = new TextBlock
        {
            Foreground = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.OrangeRed),
            TextWrapping = TextWrapping.Wrap,
            Visibility = Visibility.Collapsed,
        };
        var panel = new StackPanel { Spacing = 8 };
        panel.Children.Add(new TextBlock { Text = "どの頻度で実行しますか？" });
        panel.Children.Add(inputBox);
        panel.Children.Add(errorText);

        var dialog = new ContentDialog
        {
            Title = "タスクとして登録",
            Content = panel,
            PrimaryButtonText = "登録",
            CloseButtonText = "キャンセル",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = XamlRoot,
        };
        var goal = (sender as FrameworkElement)?.DataContext is Mikomai.Desktop.Core.Models.AgentTaskSummaryItem item
            ? item.Goal
            : taskId;
        dialog.Opened += (_, _) => inputBox.Focus(FocusState.Programmatic);
        dialog.PrimaryButtonClick += (_, args) =>
        {
            var error = _viewModel.EnqueueTaskRegistration(taskId, goal, inputBox.Text);
            if (error != null)
            {
                args.Cancel = true;
                errorText.Text = error;
                errorText.Visibility = Visibility.Visible;
                inputBox.Focus(FocusState.Programmatic);
            }
        };
        await dialog.ShowAsync();
    }

    private void OnDeleteTaskClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string taskId })
        {
            _viewModel?.DeleteAgentTask(taskId);
        }
    }
}
