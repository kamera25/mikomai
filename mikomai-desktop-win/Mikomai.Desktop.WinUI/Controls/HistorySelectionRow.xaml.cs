using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Mikomai.Desktop.WinUI.Controls;

/// <summary>
/// Full-width selectable row with vertical padding included in the hit target and at least 36pt height.
/// Mirrors macOS <c>HistorySelectionRow</c>.
/// </summary>
public sealed partial class HistorySelectionRow : UserControl
{
    public static readonly DependencyProperty TitleProperty =
        DependencyProperty.Register(nameof(Title), typeof(string), typeof(HistorySelectionRow), new PropertyMetadata(string.Empty));

    public static readonly DependencyProperty SubtitleProperty =
        DependencyProperty.Register(nameof(Subtitle), typeof(string), typeof(HistorySelectionRow), new PropertyMetadata(string.Empty, OnSubtitleChanged));

    public static readonly DependencyProperty GlyphProperty =
        DependencyProperty.Register(nameof(Glyph), typeof(string), typeof(HistorySelectionRow), new PropertyMetadata("\uE8BD"));

    public static readonly DependencyProperty IsSelectedProperty =
        DependencyProperty.Register(nameof(IsSelected), typeof(bool), typeof(HistorySelectionRow), new PropertyMetadata(false, OnIsSelectedChanged));

    public string Title
    {
        get => (string)GetValue(TitleProperty);
        set => SetValue(TitleProperty, value);
    }

    public string Subtitle
    {
        get => (string)GetValue(SubtitleProperty);
        set => SetValue(SubtitleProperty, value);
    }

    public string Glyph
    {
        get => (string)GetValue(GlyphProperty);
        set => SetValue(GlyphProperty, value);
    }

    public bool IsSelected
    {
        get => (bool)GetValue(IsSelectedProperty);
        set => SetValue(IsSelectedProperty, value);
    }

    public event RoutedEventHandler? Invoked;

    public HistorySelectionRow()
    {
        InitializeComponent();
        SubtitleText.Visibility = Visibility.Collapsed;
    }

    private void OnRowClick(object sender, RoutedEventArgs e) => Invoked?.Invoke(this, e);

    private static void OnSubtitleChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        var row = (HistorySelectionRow)d;
        row.SubtitleText.Visibility = string.IsNullOrWhiteSpace(e.NewValue as string)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private static void OnIsSelectedChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        var row = (HistorySelectionRow)d;
        var selected = (bool)e.NewValue;
        row.RowButton.Background = selected
            ? (Brush)Application.Current.Resources["SubtleFillColorSecondaryBrush"]
            : new SolidColorBrush(Microsoft.UI.Colors.Transparent);
    }
}
