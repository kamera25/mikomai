using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Mikomai.Desktop.Core.Markdown;
using Mikomai.Desktop.WinUI.Services;

namespace Mikomai.Desktop.WinUI.Controls;

/// <summary>
/// Renders Markdown AST natively into WinUI controls, delegating SVG fences to sandboxed <see cref="DiagramSvgView"/>.
/// </summary>
public sealed partial class MarkdownMessageView : UserControl
{
    public static readonly DependencyProperty MarkdownProperty =
        DependencyProperty.Register(nameof(Markdown), typeof(string), typeof(MarkdownMessageView), new PropertyMetadata(string.Empty, OnMarkdownChanged));

    public string Markdown
    {
        get => (string)GetValue(MarkdownProperty);
        set => SetValue(MarkdownProperty, value);
    }

    public MarkdownMessageView()
    {
        InitializeComponent();
    }

    private static void OnMarkdownChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        var view = (MarkdownMessageView)d;
        view.Rebuild(e.NewValue as string ?? string.Empty);
    }

    private void Rebuild(string text)
    {
        BlocksPanel.Children.Clear();
        foreach (var block in MarkdownDocumentBuilder.Parse(text))
        {
            switch (block)
            {
                case MarkdownHeadingBlock heading:
                    BlocksPanel.Children.Add(new TextBlock
                    {
                        Text = heading.Text,
                        FontWeight = FontWeights.SemiBold,
                        FontSize = heading.Level switch { 1 => 20, 2 => 17, 3 => 15, _ => 14 },
                        TextWrapping = TextWrapping.Wrap,
                        IsTextSelectionEnabled = true
                    });
                    break;

                case MarkdownParagraphBlock paragraph:
                    var rich = new RichTextBlock { TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true };
                    var p = new Paragraph();
                    p.Inlines.Add(new Run { Text = paragraph.Text });
                    rich.Blocks.Add(p);
                    BlocksPanel.Children.Add(rich);
                    break;

                case MarkdownCodeBlock code:
                    BlocksPanel.Children.Add(BuildCodeBlock(code));
                    break;

                case MarkdownDiagramBlock diagram:
                    var svgView = new DiagramSvgView();
                    svgView.SetDiagram(diagram.Title, diagram.SvgSource);
                    BlocksPanel.Children.Add(svgView);
                    break;

                case MarkdownQuoteBlock quote:
                    BlocksPanel.Children.Add(new Border
                    {
                        BorderThickness = new Thickness(3, 0, 0, 0),
                        BorderBrush = (Brush)Application.Current.Resources["AccentFillColorDefaultBrush"],
                        Padding = new Thickness(12, 4, 8, 4),
                        Child = new TextBlock
                        {
                            Text = quote.Text,
                            TextWrapping = TextWrapping.Wrap,
                            IsTextSelectionEnabled = true,
                            Opacity = 0.85
                        }
                    });
                    break;

                case MarkdownListBlock list:
                    var listPanel = new StackPanel { Spacing = 4, Margin = new Thickness(8, 0, 0, 0) };
                    for (var i = 0; i < list.Items.Count; i++)
                    {
                        var marker = list.Ordered ? $"{i + 1}." : "•";
                        listPanel.Children.Add(new TextBlock
                        {
                            Text = $"{marker} {list.Items[i]}",
                            TextWrapping = TextWrapping.Wrap,
                            IsTextSelectionEnabled = true
                        });
                    }
                    BlocksPanel.Children.Add(listPanel);
                    break;

                case MarkdownRuleBlock:
                    BlocksPanel.Children.Add(new Border
                    {
                        Height = 1,
                        Margin = new Thickness(0, 4, 0, 4),
                        Background = (Brush)Application.Current.Resources["DividerStrokeColorDefaultBrush"]
                    });
                    break;
            }
        }
    }

    private static FrameworkElement BuildCodeBlock(MarkdownCodeBlock code)
    {
        var copyButton = new Button
        {
            Content = "コピー",
            HorizontalAlignment = HorizontalAlignment.Right,
            Padding = new Thickness(8, 2, 8, 2),
            FontSize = 11
        };
        copyButton.Click += (_, _) => WinUIClipboardService.Instance.CopyText(code.Code);

        var header = new Grid();
        header.Children.Add(new TextBlock
        {
            Text = string.IsNullOrWhiteSpace(code.Language) ? "code" : code.Language,
            FontSize = 11,
            Opacity = 0.65,
            VerticalAlignment = VerticalAlignment.Center
        });
        header.Children.Add(copyButton);

        var body = new TextBlock
        {
            Text = code.Code,
            FontFamily = new FontFamily("Cascadia Code, Consolas, Courier New"),
            FontSize = 12,
            TextWrapping = TextWrapping.Wrap,
            IsTextSelectionEnabled = true
        };

        return new Border
        {
            CornerRadius = new CornerRadius(6),
            Padding = new Thickness(10, 8, 10, 8),
            Background = (Brush)Application.Current.Resources["SubtleFillColorSecondaryBrush"],
            BorderThickness = new Thickness(1),
            BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"],
            Child = new StackPanel
            {
                Spacing = 6,
                Children = { header, body }
            }
        };
    }
}
