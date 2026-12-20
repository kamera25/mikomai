using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.ViewModels;
using Mikomai.Desktop.WinUI.Services;
using WinRT.Interop;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class SettingsView : UserControl
{
    private MainViewModel? _viewModel;

    public SettingsView()
    {
        InitializeComponent();
        PathsInfoText.Text =
            $"データ保存先: {DataPathsPolicy.AppDataDirectory}\nモデルキャッシュ: {DataPathsPolicy.ModelCacheDirectory}";
    }

    public void Bind(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        viewModel.PropertyChanged += OnPropertyChanged;
        LoadFromViewModel();
    }

    private void OnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(MainViewModel.Settings) or nameof(MainViewModel.ModelStatus))
        {
            LoadFromViewModel();
        }
    }

    private void LoadFromViewModel()
    {
        if (_viewModel == null)
        {
            return;
        }
        var s = _viewModel.Settings;
        ModelPathBox.Text = s.ModelPath ?? string.Empty;
        MmprojPathBox.Text = s.MmprojPath ?? string.Empty;
        VisionCheckBox.IsChecked = s.VisionEnabled;
        AutoDryRunCheckBox.IsChecked = s.AutoDryRun;
        TempBox.Text = s.Temperature.ToString("0.00");
        CtxBox.Text = s.NCtx.ToString();
        MaxGenBox.Text = s.MaxGen.ToString();
        DocsDirBox.Text = s.DocumentsDirectory ?? string.Empty;
        ConsolePortBox.Text = s.ConsolePort ?? string.Empty;

        var st = _viewModel.ModelStatus;
        ModelStatusText.Text = $"{st.Backend} / {st.Readiness}" + (string.IsNullOrEmpty(st.Reason) ? "" : $" ({st.Reason})");
    }

    private async void OnPickModelClick(object sender, RoutedEventArgs e)
    {
        var path = await PickFileAsync(".gguf");
        if (path != null) ModelPathBox.Text = path;
    }

    private async void OnPickMmprojClick(object sender, RoutedEventArgs e)
    {
        var path = await PickFileAsync(".gguf");
        if (path != null) MmprojPathBox.Text = path;
    }

    private async void OnPickDocsClick(object sender, RoutedEventArgs e)
    {
        if (App.MainWindowInstance == null) return;
        var hwnd = WindowNative.GetWindowHandle(App.MainWindowInstance);
        var picker = new WinUIFileDialogService(hwnd);
        var folder = await picker.PickFolderAsync();
        if (folder != null) DocsDirBox.Text = folder;
    }

    private static async Task<string?> PickFileAsync(string ext)
    {
        if (App.MainWindowInstance == null) return null;
        var hwnd = WindowNative.GetWindowHandle(App.MainWindowInstance);
        return await new WinUIFileDialogService(hwnd).PickOpenFileAsync(new[] { ext });
    }

    private void OnSaveClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel == null) return;
        var cur = _viewModel.Settings;
        var temp = double.TryParse(TempBox.Text, out var t) ? t : cur.Temperature;
        var ctx = long.TryParse(CtxBox.Text, out var c) ? c : cur.NCtx;
        var maxGen = long.TryParse(MaxGenBox.Text, out var g) ? g : cur.MaxGen;

        _viewModel.SaveSettings(cur with
        {
            ModelPath = string.IsNullOrWhiteSpace(ModelPathBox.Text) ? null : ModelPathBox.Text.Trim(),
            MmprojPath = string.IsNullOrWhiteSpace(MmprojPathBox.Text) ? null : MmprojPathBox.Text.Trim(),
            VisionEnabled = VisionCheckBox.IsChecked == true,
            AutoDryRun = AutoDryRunCheckBox.IsChecked == true,
            Temperature = temp,
            NCtx = ctx,
            MaxGen = maxGen,
            DocumentsDirectory = string.IsNullOrWhiteSpace(DocsDirBox.Text) ? null : DocsDirBox.Text.Trim(),
            ConsolePort = string.IsNullOrWhiteSpace(ConsolePortBox.Text) ? null : ConsolePortBox.Text.Trim()
        });
    }
}
