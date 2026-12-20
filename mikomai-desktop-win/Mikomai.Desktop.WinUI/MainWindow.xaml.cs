using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.ViewModels;
using Windows.System;

namespace Mikomai.Desktop.WinUI;

public sealed partial class MainWindow : Window
{
    private MainViewModel? _viewModel;

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
    }

    public void BindViewModel(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        SessionList.ItemsSource = viewModel.Sessions;

        ChatWorkspace.Bind(viewModel);
        AgentTasksWorkspace.Bind(viewModel);
        ConnectionsWorkspace.Bind(viewModel);
        MonitoringWorkspace.Bind(viewModel);
        SettingsWorkspace.Bind(viewModel);
        RightPane.Bind(viewModel);

        viewModel.PropertyChanged += OnViewModelPropertyChanged;
        ApplyLayoutState();
        ApplyActivePage();
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (_viewModel == null)
        {
            return;
        }
        switch (e.PropertyName)
        {
            case nameof(MainViewModel.CurrentPage):
                ApplyActivePage();
                break;
            case nameof(MainViewModel.IsSidebarVisible):
            case nameof(MainViewModel.SidebarWidth):
            case nameof(MainViewModel.IsRightPaneVisible):
            case nameof(MainViewModel.RightPaneWidth):
                ApplyLayoutState();
                break;
            case nameof(MainViewModel.StatusBanner):
                StatusInfoBar.Message = _viewModel.StatusBanner ?? string.Empty;
                StatusInfoBar.IsOpen = !string.IsNullOrEmpty(_viewModel.StatusBanner);
                break;
            case nameof(MainViewModel.ErrorBanner):
                ErrorInfoBar.Message = _viewModel.ErrorBanner ?? string.Empty;
                ErrorInfoBar.IsOpen = !string.IsNullOrEmpty(_viewModel.ErrorBanner);
                break;
        }
    }

    private void ApplyActivePage()
    {
        var page = _viewModel?.CurrentPage ?? WorkspacePage.Chat;
        ChatWorkspace.Visibility = page == WorkspacePage.Chat ? Visibility.Visible : Visibility.Collapsed;
        AgentTasksWorkspace.Visibility = page == WorkspacePage.AgentTasks ? Visibility.Visible : Visibility.Collapsed;
        ConnectionsWorkspace.Visibility = page == WorkspacePage.Connections ? Visibility.Visible : Visibility.Collapsed;
        MonitoringWorkspace.Visibility = page == WorkspacePage.Monitoring ? Visibility.Visible : Visibility.Collapsed;
        SettingsWorkspace.Visibility = page == WorkspacePage.Settings ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ApplyLayoutState()
    {
        if (_viewModel == null)
        {
            return;
        }
        SidebarPanel.Visibility = _viewModel.IsSidebarVisible ? Visibility.Visible : Visibility.Collapsed;
        SidebarColumn.Width = _viewModel.IsSidebarVisible ? new GridLength(_viewModel.SidebarWidth) : new GridLength(0);
        RightPane.Visibility = _viewModel.IsRightPaneVisible ? Visibility.Visible : Visibility.Collapsed;
        RightPaneColumn.Width = _viewModel.IsRightPaneVisible ? new GridLength(_viewModel.RightPaneWidth) : new GridLength(0);
    }

    private void OnToggleSidebarClick(object sender, RoutedEventArgs e) => _viewModel?.ToggleSidebar();
    private void OnToggleRightPaneClick(object sender, RoutedEventArgs e) => _viewModel?.ToggleRightPane();
    private void OnNewChatClick(object sender, RoutedEventArgs e) => _viewModel?.CreateNewSession();

    private void OnSessionRowInvoked(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string sessionId })
        {
            _viewModel?.SelectSession(sessionId);
        }
    }

    private void OnNavRowInvoked(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string tag } && Enum.TryParse<WorkspacePage>(tag, out var page))
        {
            _viewModel?.NavigateTo(page);
        }
    }

    private void OnRootKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (_viewModel == null)
        {
            return;
        }
        var ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control);
        if (e.Key == VirtualKey.N && ctrl.HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down))
        {
            _viewModel.CreateNewSession();
            e.Handled = true;
        }
        else if (e.Key == VirtualKey.F2)
        {
            _viewModel.BeginRenameActiveSession();
            e.Handled = true;
        }
        else if (e.Key == VirtualKey.Escape && _viewModel.IsRenamingSession)
        {
            _viewModel.CancelRenameSession();
            e.Handled = true;
        }
    }
}
