using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.ViewModels;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class MonitoringView : UserControl
{
    private MainViewModel? _viewModel;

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

    private void OnCreateWatchClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel == null || string.IsNullOrWhiteSpace(WatchNameBox.Text) || string.IsNullOrWhiteSpace(WatchTargetBox.Text))
        {
            return;
        }
        if (!double.TryParse(ThresholdBox.Text, out var threshold))
        {
            threshold = 80;
        }
        _viewModel.CreateWatch(new WatchDraft(
            WatchNameBox.Text.Trim(),
            string.IsNullOrWhiteSpace(WatchScheduleBox.Text) ? "60s" : WatchScheduleBox.Text.Trim(),
            WatchTargetBox.Text.Trim(),
            "cpu",
            ">",
            threshold,
            string.IsNullOrWhiteSpace(NotifyBox.Text) ? "CPU警告" : NotifyBox.Text.Trim()));
        WatchNameBox.Text = string.Empty;
    }

    private void OnRunNowClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string id })
        {
            _viewModel?.RunWatchNow(id);
        }
    }

    private void OnToggleEnabledClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: WatchItem item })
        {
            _viewModel?.SetWatchEnabled(item.Id, !item.IsEnabled);
        }
    }

    private void OnDeleteClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string id })
        {
            _viewModel?.DeleteWatch(id);
        }
    }
}
