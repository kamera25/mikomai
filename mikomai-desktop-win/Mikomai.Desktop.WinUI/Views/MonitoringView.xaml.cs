using System.ComponentModel;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.ViewModels;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class MonitoringView : UserControl
{
    private MainViewModel? _viewModel;
    private WatchItem? _selected;

    public MonitoringView()
    {
        InitializeComponent();
    }

    public void Bind(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        WatchList.ItemsSource = viewModel.Watches;
        viewModel.PropertyChanged += OnPropertyChanged;
        UpdateButton();
    }

    private void OnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MainViewModel.IsWatchRunning))
        {
            UpdateButton();
        }
    }

    private void UpdateButton()
    {
        SchedulerButton.Content = _viewModel?.IsWatchRunning == true ? "スケジューラ停止" : "スケジューラ開始";
    }

    private void OnToggleSchedulerClick(object sender, RoutedEventArgs e) => _viewModel?.ToggleWatchScheduler();

    private void OnTaskSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        _selected = WatchList.SelectedItem as WatchItem;
        if (_selected == null)
        {
            DetailTitle.Text = "左の一覧からタスクを選択してください";
            DetailSubtitle.Text = string.Empty;
            ToggleButton.Visibility = Visibility.Collapsed;
            DeleteTaskButton.Visibility = Visibility.Collapsed;
            HistoryList.ItemsSource = null;
            return;
        }
        if (_selected.UnreadNotifications > 0)
        {
            _viewModel?.ClearWatchUnread(_selected.Id);
        }
        DetailTitle.Text = _selected.Name;
        DetailSubtitle.Text = $"{_selected.StatusLabel} · {_selected.Schedule}";
        ToggleButton.Visibility = _selected.CanToggle ? Visibility.Visible : Visibility.Collapsed;
        ToggleButton.Content = _selected.IsEnabled ? "一時停止" : "再開";
        DeleteTaskButton.Visibility = Visibility.Visible;
        HistoryList.ItemsSource = _selected.History.Reverse().ToArray();
    }

    private void OnToggleEnabledClick(object sender, RoutedEventArgs e)
    {
        if (_selected != null)
        {
            _viewModel?.SetWatchEnabled(_selected.Id, !_selected.IsEnabled);
        }
    }

    private void OnDeleteClick(object sender, RoutedEventArgs e)
    {
        if (_selected != null)
        {
            _viewModel?.DeleteWatch(_selected.Id);
        }
    }

    private void OnDeleteRunClick(object sender, RoutedEventArgs e)
    {
        if (_selected != null && sender is FrameworkElement { Tag: string runId })
        {
            _viewModel?.DeleteWatchRun(_selected.Id, runId);
        }
    }
}
