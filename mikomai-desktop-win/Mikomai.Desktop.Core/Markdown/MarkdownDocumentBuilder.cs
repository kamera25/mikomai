using Markdig;
using Markdig.Syntax;
using Markdig.Syntax.Inlines;

namespace Mikomai.Desktop.Core.Markdown;

public abstract record MarkdownBlockItem;

public sealed record MarkdownHeadingBlock(int Level, string Text) : MarkdownBlockItem;
public sealed record MarkdownParagraphBlock(string Text) : MarkdownBlockItem;
public sealed record MarkdownCodeBlock(string Language, string Code) : MarkdownBlockItem;
public sealed record MarkdownDiagramBlock(string Title, string SvgSource) : MarkdownBlockItem;
public sealed record MarkdownQuoteBlock(string Text) : MarkdownBlockItem;
public sealed record MarkdownListBlock(bool Ordered, IReadOnlyList<string> Items) : MarkdownBlockItem;
public sealed record MarkdownRuleBlock : MarkdownBlockItem;

public static class MarkdownDocumentBuilder
{
    private static readonly MarkdownPipeline Pipeline = new MarkdownPipelineBuilder()
        .UseAdvancedExtensions()
        .Build();

    public static IReadOnlyList<MarkdownBlockItem> Parse(string markdown)
    {
        if (string.IsNullOrEmpty(markdown))
        {
            return Array.Empty<MarkdownBlockItem>();
        }

        var document = Markdig.Markdown.Parse(markdown, Pipeline);
        var blocks = new List<MarkdownBlockItem>();
        foreach (var block in document)
        {
            switch (block)
            {
                case HeadingBlock heading:
                    blocks.Add(new MarkdownHeadingBlock(heading.Level, FlattenInlines(heading.Inline)));
                    break;
                case FencedCodeBlock fenced:
                    {
                        var lang = (fenced.Info ?? string.Empty).Trim();
                        var code = fenced.Lines.ToString().TrimEnd('\r', '\n');
                        if (IsSvgDiagram(lang, code))
                        {
                            blocks.Add(new MarkdownDiagramBlock("ネットワーク構成図", code));
                        }
                        else
                        {
                            blocks.Add(new MarkdownCodeBlock(lang, code));
                        }
                        break;
                    }
                case CodeBlock indented:
                    blocks.Add(new MarkdownCodeBlock(string.Empty, indented.Lines.ToString().TrimEnd('\r', '\n')));
                    break;
                case QuoteBlock quote:
                    blocks.Add(new MarkdownQuoteBlock(ExtractQuoteText(quote)));
                    break;
                case ListBlock list:
                    blocks.Add(ExtractList(list));
                    break;
                case ThematicBreakBlock:
                    blocks.Add(new MarkdownRuleBlock());
                    break;
                case ParagraphBlock paragraph:
                    {
                        var text = FlattenInlines(paragraph.Inline);
                        if (LooksLikeRawSvg(text))
                        {
                            blocks.Add(new MarkdownDiagramBlock("ネットワーク構成図", text.Trim()));
                        }
                        else if (!string.IsNullOrWhiteSpace(text))
                        {
                            blocks.Add(new MarkdownParagraphBlock(text));
                        }
                        break;
                    }
            }
        }
        return blocks;
    }

    private static bool IsSvgDiagram(string language, string content)
    {
        var trimmed = content.TrimStart();
        return (language.Equals("svg", StringComparison.OrdinalIgnoreCase)
                || language.Equals("xml", StringComparison.OrdinalIgnoreCase)
                || language.Equals("nwdiag-svg", StringComparison.OrdinalIgnoreCase))
               && trimmed.Contains("<svg", StringComparison.OrdinalIgnoreCase)
               && trimmed.Contains("</svg>", StringComparison.OrdinalIgnoreCase);
    }

    private static bool LooksLikeRawSvg(string content)
    {
        var trimmed = content.TrimStart();
        return trimmed.StartsWith("<svg", StringComparison.OrdinalIgnoreCase)
               && trimmed.Contains("</svg>", StringComparison.OrdinalIgnoreCase);
    }

    private static string ExtractQuoteText(QuoteBlock quote)
    {
        var lines = new List<string>();
        foreach (var child in quote)
        {
            if (child is ParagraphBlock p)
            {
                lines.Add(FlattenInlines(p.Inline));
            }
            else if (child is LeafBlock leaf && leaf.Inline != null)
            {
                lines.Add(FlattenInlines(leaf.Inline));
            }
        }
        return string.Join("\n", lines);
    }

    private static MarkdownListBlock ExtractList(ListBlock list)
    {
        var items = new List<string>();
        foreach (var item in list.OfType<ListItemBlock>())
        {
            var parts = new List<string>();
            foreach (var child in item)
            {
                if (child is ParagraphBlock p)
                {
                    parts.Add(FlattenInlines(p.Inline));
                }
                else if (child is FencedCodeBlock code)
                {
                    parts.Add(code.Lines.ToString().TrimEnd('\r', '\n'));
                }
            }
            items.Add(string.Join("\n", parts));
        }
        return new MarkdownListBlock(list.IsOrdered, items);
    }

    private static string FlattenInlines(ContainerInline? container)
    {
        if (container == null)
        {
            return string.Empty;
        }
        var buffer = new List<string>();
        foreach (var inline in container)
        {
            buffer.Add(inline switch
            {
                LiteralInline literal => literal.Content.ToString(),
                CodeInline code => $"`{code.Content}`",
                LineBreakInline => "\n",
                LinkInline link => $"{FlattenInlines(link)} ({link.Url})",
                ContainerInline nested => FlattenInlines(nested),
                _ => string.Empty
            });
        }
        return string.Concat(buffer);
    }
}
