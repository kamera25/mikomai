using Microsoft.UI.Dispatching;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;
using Mikomai.Desktop.Core.Services;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage.Pickers;
using WinRT.Interop;

namespace Mikomai.Desktop.WinUI.Services;

public sealed class WinUIDispatcherService(DispatcherQueue queue) : IDispatcherService
{
    public void RunOnUIThread(Action action)
    {
        if (queue.HasThreadAccess)
        {
            action();
            return;
        }
        queue.TryEnqueue(() => action());
    }
}

public sealed class WinUIClipboardService : IClipboardService
{
    public static readonly WinUIClipboardService Instance = new();

    public void CopyText(string text)
    {
        var package = new DataPackage();
        package.SetText(text);
        Clipboard.SetContent(package);
    }
}

public sealed class WinUIFileDialogService(IntPtr windowHandle) : IFileDialogService
{
    public async Task<string?> PickOpenFileAsync(IReadOnlyList<string> extensions, string? title = null)
    {
        var picker = new FileOpenPicker();
        InitializeWithWindow.Initialize(picker, windowHandle);
        foreach (var ext in extensions)
        {
            picker.FileTypeFilter.Add(ext.StartsWith('.') ? ext : "." + ext);
        }
        var file = await picker.PickSingleFileAsync();
        return file?.Path;
    }

    public async Task<string?> PickFolderAsync(string? title = null)
    {
        var picker = new FolderPicker();
        InitializeWithWindow.Initialize(picker, windowHandle);
        picker.FileTypeFilter.Add("*");
        var folder = await picker.PickSingleFolderAsync();
        return folder?.Path;
    }

    public async Task<string?> PickSaveFileAsync(string suggestedFileName, string extensionDescription, string extension)
    {
        var picker = new FileSavePicker { SuggestedFileName = suggestedFileName };
        InitializeWithWindow.Initialize(picker, windowHandle);
        picker.FileTypeChoices.Add(extensionDescription, new[] { extension.StartsWith('.') ? extension : "." + extension });
        var file = await picker.PickSaveFileAsync();
        return file?.Path;
    }
}

public sealed class WinUIToastNotificationService : INotificationService
{
    private bool _registered;

    public void Register()
    {
        try
        {
            AppNotificationManager.Default.Register();
            _registered = true;
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Toast registration unavailable: {ex.Message}");
        }
    }

    public void Unregister()
    {
        if (!_registered)
        {
            return;
        }
        try
        {
            AppNotificationManager.Default.Unregister();
        }
        catch
        {
            // Ignore shutdown errors.
        }
        _registered = false;
    }

    public void ShowToast(string title, string message)
    {
        if (!_registered)
        {
            return;
        }
        try
        {
            var notification = new AppNotificationBuilder()
                .AddText(title)
                .AddText(message)
                .BuildNotification();
            AppNotificationManager.Default.Show(notification);
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Toast show failed: {ex.Message}");
        }
    }
}
