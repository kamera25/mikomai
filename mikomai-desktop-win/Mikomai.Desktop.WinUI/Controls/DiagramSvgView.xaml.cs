using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Web.WebView2.Core;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.WinUI.Services;
using WinRT.Interop;

namespace Mikomai.Desktop.WinUI.Controls;

/// <summary>
/// Renders SVG network diagrams inside a locked-down WebView2 (scripts and external resources disabled).
/// Mirrors macOS <c>DiagramSVGView</c> security policy.
/// </summary>
public sealed partial class DiagramSvgView : UserControl
{
    private string _svgSource = string.Empty;
    private bool _initialized;

    public DiagramSvgView()
    {
        InitializeComponent();
        Loaded += OnLoaded;
    }

    public void SetDiagram(string title, string svgSource)
    {
        TitleText.Text = string.IsNullOrWhiteSpace(title) ? "ネットワーク構成図" : title;
        _svgSource = svgSource;
        RenderCurrent();
    }

    private async void OnLoaded(object sender, RoutedEventArgs e)
    {
        if (_initialized)
        {
            return;
        }
        try
        {
            await DiagramBrowser.EnsureCoreWebView2Async();
            var core = DiagramBrowser.CoreWebView2;
            core.Settings.IsScriptEnabled = false;
            core.Settings.AreDevToolsEnabled = false;
            core.Settings.AreDefaultContextMenusEnabled = false;
            core.Settings.IsStatusBarEnabled = false;
            core.Settings.IsWebMessageEnabled = false;
            core.NavigationStarting += (_, args) =>
            {
                if (!SvgSecurityPolicy.IsAllowedNavigationUri(args.Uri))
                {
                    args.Cancel = true;
                }
            };
            core.NewWindowRequested += (_, args) => args.Handled = true;
            core.AddWebResourceRequestedFilter("*", CoreWebView2WebResourceContext.All);
            core.WebResourceRequested += (_, args) =>
            {
                if (!SvgSecurityPolicy.IsAllowedNavigationUri(args.Request.Uri))
                {
                    args.Response = core.Environment.CreateWebResourceResponse(null, 403, "Blocked", string.Empty);
                }
            };
            _initialized = true;
            RenderCurrent();
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"WebView2 init failed: {ex.Message}");
        }
    }

    private void RenderCurrent()
    {
        if (!_initialized || string.IsNullOrWhiteSpace(_svgSource))
        {
            return;
        }
        var isDark = ActualTheme == ElementTheme.Dark;
        var html = SvgSecurityPolicy.BuildSandboxedHtml(_svgSource, isDark);
        DiagramBrowser.NavigateToString(html);
    }

    private async void OnSaveSvgClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(_svgSource) || App.MainWindowInstance == null)
        {
            return;
        }
        var hwnd = WindowNative.GetWindowHandle(App.MainWindowInstance);
        var picker = new WinUIFileDialogService(hwnd);
        var path = await picker.PickSaveFileAsync("network-diagram.svg", "SVG Image", ".svg");
        if (!string.IsNullOrWhiteSpace(path))
        {
            await File.WriteAllTextAsync(path, _svgSource);
        }
    }
}
