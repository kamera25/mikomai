import SwiftUI
import AppKit
import MikomaiDesktopCore

// MARK: - Markdown Message View

struct MarkdownMessage: View {
    let blocks: [ChatMarkdownBlock]
    var onSelectConfig: (String) -> Void = { _ in }

    init(text: String, onSelectConfig: @escaping (String) -> Void = { _ in }) {
        self.blocks = ChatMarkdownParser.parse(text)
        self.onSelectConfig = onSelectConfig
    }

    init(blocks: [ChatMarkdownBlock], onSelectConfig: @escaping (String) -> Void = { _ in }) {
        self.blocks = blocks
        self.onSelectConfig = onSelectConfig
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                switch block.kind {
                case let .heading(level, content):
                    inline(content)
                        .font(.system(size: level == 3 ? 23 : level == 4 ? 20 : 17, weight: .semibold))
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, level <= 2 ? 5 : 2)
                        .accessibilityAddTraits(.isHeader)
                case let .paragraph(content):
                    inline(content)
                        .font(.system(size: 15))
                        .lineSpacing(3)
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                case let .code(language, content):
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            if !language.isEmpty { Text(language).font(.system(size: 12, weight: .medium)).foregroundStyle(.secondary) }
                            Spacer()
                            AccessibleButton("コピー") {
                                ChatMessageClipboard.copy(text: content)
                            }
                            .accessibleButtonStyle(.plain)
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                            AccessibleButton("変更計画として確認") { onSelectConfig(content) }
                                .accessibleButtonStyle(.plain).font(.system(size: 12))
                                .disabled(content.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                        }
                        Text(content)
                            .font(.system(size: 14, design: .monospaced))
                            .textSelection(.enabled)
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(10).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                case let .bullet(content):
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text("•").foregroundStyle(.secondary)
                        inline(content)
                            .font(.system(size: 15))
                            .lineSpacing(3)
                            .multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                    }.padding(.leading, 4)
                case let .quote(content):
                    inline(content)
                        .font(.system(size: 15))
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.leading, 10).overlay(alignment: .leading) { Rectangle().fill(Color.accentColor.opacity(0.45)).frame(width: 2) }
                case let .table(headers, rows, alignments):
                    MarkdownTableView(headers: headers, rows: rows, alignments: alignments)
                case let .image(title, source):
                    if let image = ChatDiagramImage(source: source) {
                        NetworkDiagramView(title: title, image: image)
                    }
                case let .imageFile(url):
                    Link(destination: url) {
                        Label("画像ファイル", systemImage: "photo")
                    }
                    .font(.system(size: 15))
                    .help(url.path)
                    .accessibilityLabel("画像ファイル: \(url.lastPathComponent)")
                    .environment(\.openURL, OpenURLAction { destination in
                        NSWorkspace.shared.open(destination) ? .handled : .discarded
                    })
                case .separator:
                    Divider()
                }
            }
        }
        .textSelection(.enabled)
    }

    private func inline(_ source: String) -> Text {
        if let attributed = try? AttributedString(markdown: source, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) {
            return Text(attributed)
        }
        return Text(source)
    }

}

private struct MarkdownTableView: View {
    let headers: [String]
    let rows: [[String]]
    let alignments: [ChatMarkdownBlock.TableAlignment]

    @State private var hoveredRow: Int?
    @State private var showsCopyConfirmation = false

    private func inline(_ source: String) -> Text {
        if let attributed = try? AttributedString(markdown: source, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) {
            return Text(attributed)
        }
        return Text(source)
    }

    private func gridAlignment(for alignment: ChatMarkdownBlock.TableAlignment) -> HorizontalAlignment {
        switch alignment {
        case .leading: return .leading
        case .center: return .center
        case .trailing: return .trailing
        }
    }

    private func rowBackground(for rowIndex: Int) -> Color {
        if hoveredRow == rowIndex {
            return Color.accentColor.opacity(0.14)
        }
        return rowIndex.isMultiple(of: 2) ? Color.clear : Color(nsColor: .controlBackgroundColor).opacity(0.45)
    }

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            HStack {
                Spacer()
                AccessibleButton("表をコピー") {
                    let copied = ChatMessageClipboard.copy(text: ChatMarkdownParser.tableCopyText(headers: headers, rows: rows))
                    if copied {
                        showsCopyConfirmation = true
                        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
                            showsCopyConfirmation = false
                        }
                    }
                } label: {
                    Label(showsCopyConfirmation ? "コピーしました" : "コピー", systemImage: showsCopyConfirmation ? "checkmark" : "doc.on.doc")
                        .font(.system(size: 12))
                        .foregroundStyle(showsCopyConfirmation ? Color.accentColor : Color.secondary)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 3)
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
                .help(showsCopyConfirmation ? "コピーしました" : "表をコピー")
                .accessibilityLabel("表をコピー")
            }

            ScrollView(.horizontal, showsIndicators: true) {
                Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                    GridRow {
                        ForEach(Array(headers.enumerated()), id: \.offset) { column, header in
                            inline(header)
                                .font(.system(size: 13, weight: .semibold))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 6)
                                .frame(maxWidth: .infinity, alignment: Alignment(horizontal: gridAlignment(for: alignments.indices.contains(column) ? alignments[column] : .leading), vertical: .center))
                                .background(Color(nsColor: .controlBackgroundColor))
                        }
                    }
                    Divider()
                    ForEach(Array(rows.enumerated()), id: \.offset) { rowIndex, row in
                        GridRow {
                            ForEach(Array(row.enumerated()), id: \.offset) { column, cell in
                                inline(cell)
                                    .font(.system(size: 13))
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 5)
                                    .frame(maxWidth: .infinity, alignment: Alignment(horizontal: gridAlignment(for: alignments.indices.contains(column) ? alignments[column] : .leading), vertical: .center))
                                    .background(rowBackground(for: rowIndex))
                                    .contentShape(Rectangle())
                                    .onHover { isHovering in
                                        if isHovering {
                                            hoveredRow = rowIndex
                                        } else if hoveredRow == rowIndex {
                                            hoveredRow = nil
                                        }
                                    }
                            }
                        }
                        if rowIndex + 1 < rows.count {
                            Divider()
                        }
                    }
                }
                .animation(.easeInOut(duration: 0.12), value: hoveredRow)
                .overlay(
                    RoundedRectangle(cornerRadius: 6)
                        .stroke(Color(nsColor: .separatorColor), lineWidth: 1)
                )
                .clipShape(RoundedRectangle(cornerRadius: 6))
            }
        }
    }
}
