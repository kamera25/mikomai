using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.ViewModels;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class RightPaneView : UserControl
{
    private MainViewModel? _viewModel;

    public RightPaneView()
    {
        InitializeComponent();
    }

    public void Bind(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        DiffList.ItemsSource = viewModel.DiffLines;
        ExecutionList.ItemsSource = viewModel.ExecutionLines;
        LogsList.ItemsSource = viewModel.LogLines;
        DebugList.ItemsSource = viewModel.DebugEntries;
        viewModel.PropertyChanged += OnPropertyChanged;
        UpdateVisibleTab();
    }

    private void OnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MainViewModel.SelectedRightTab))
        {
            UpdateVisibleTab();
        }
    }

    private void OnTabClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel != null && sender is FrameworkElement { Tag: string tag } && Enum.TryParse<RightPaneTab>(tag, out var tab))
        {
            _viewModel.SelectRightTab(tab);
        }
    }

    private void UpdateVisibleTab()
    {
        var tab = _viewModel?.SelectedRightTab ?? RightPaneTab.Diff;
        DiffPanel.Visibility = tab == RightPaneTab.Diff ? Visibility.Visible : Visibility.Collapsed;
        ExecutionPanel.Visibility = tab == RightPaneTab.Execution ? Visibility.Visible : Visibility.Collapsed;
        LogsPanel.Visibility = tab == RightPaneTab.Logs ? Visibility.Visible : Visibility.Collapsed;
        DebugPanel.Visibility = tab == RightPaneTab.Debug ? Visibility.Visible : Visibility.Collapsed;
    }
}
