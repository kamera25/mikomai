using Microsoft.UI.Xaml;
using Microsoft.Windows.AppNotifications;
using Mikomai.Desktop.Core.Bindings;
using Mikomai.Desktop.Core.ViewModels;
using Mikomai.Desktop.WinUI.Services;

namespace Mikomai.Desktop.WinUI;

public partial class App : Application
{
    public static MainWindow? MainWindowInstance { get; private set; }
    private MainViewModel? _viewModel;
    private WinUIToastNotificationService? _notifications;

    public App()
    {
        InitializeComponent();
        UnhandledException += OnUnhandledException;
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _notifications = new WinUIToastNotificationService();
        _notifications.Register();

        var client = new UniFfiMikomaiClient();
        var window = new MainWindow();
        MainWindowInstance = window;

        var dispatcher = new WinUIDispatcherService(window.DispatcherQueue);
        _viewModel = new MainViewModel(client, dispatcher, _notifications);
        window.BindViewModel(_viewModel);
        window.Closed += (_, _) =>
        {
            _viewModel?.Dispose();
            _notifications?.Unregister();
        };
        window.Activate();
        _viewModel.Initialize();
    }

    private void OnUnhandledException(object sender, Microsoft.UI.Xaml.UnhandledExceptionEventArgs e)
    {
        System.Diagnostics.Debug.WriteLine($"Unhandled UI exception: {e.Exception}");
    }
}
