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

    private void OnDeleteTaskClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string taskId })
        {
            _viewModel?.DeleteAgentTask(taskId);
        }
    }
}
