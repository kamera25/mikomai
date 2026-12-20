namespace Mikomai.Desktop.Core.Services;

public interface IDispatcherService
{
    void RunOnUIThread(Action action);
}

public sealed class ImmediateDispatcherService : IDispatcherService
{
    public static readonly ImmediateDispatcherService Instance = new();
    public void RunOnUIThread(Action action) => action();
}

public interface IFileDialogService
{
    Task<string?> PickOpenFileAsync(IReadOnlyList<string> extensions, string? title = null);
    Task<string?> PickFolderAsync(string? title = null);
    Task<string?> PickSaveFileAsync(string suggestedFileName, string extensionDescription, string extension);
}

public interface IClipboardService
{
    void CopyText(string text);
}

public interface INotificationService
{
    void ShowToast(string title, string message);
}

public sealed class NoOpNotificationService : INotificationService
{
    public static readonly NoOpNotificationService Instance = new();
    public void ShowToast(string title, string message) { }
}
