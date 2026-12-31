import Foundation

public struct ChatMarkdownBlock: Equatable, Sendable {
    public enum TableAlignment: Equatable, Sendable {
        case leading
        case center
        case trailing
    }

    public enum Kind: Equatable, Sendable {
        case heading(Int, String)
        case paragraph(String)
        case code(String, String)
        case bullet(String)
        case quote(String)
        case table(headers: [String], rows: [[String]], alignments: [TableAlignment])
        case image(String, String)
        case imageFile(URL)
        case separator
    }

    public let kind: Kind

    public init(kind: Kind) { self.kind = kind }
}

public enum ChatMarkdownParser {
    private static func splitTableCells(_ line: String) -> [String] {
        var trimmed = line.trimmingCharacters(in: .whitespaces)
        if trimmed.hasPrefix("|") { trimmed.removeFirst() }
        if trimmed.hasSuffix("|") && !trimmed.hasSuffix("\\|") { trimmed.removeLast() }
        var cells: [String] = []
        var current = ""
        var escaped = false
        for char in trimmed {
            if escaped {
                if char == "|" {
                    current.append("|")
                } else {
                    current.append("\\")
                    current.append(char)
                }
                escaped = false
            } else if char == "\\" {
                escaped = true
            } else if char == "|" {
                cells.append(current.trimmingCharacters(in: .whitespaces))
                current.removeAll(keepingCapacity: true)
            } else {
                current.append(char)
            }
        }
        if escaped { current.append("\\") }
        cells.append(current.trimmingCharacters(in: .whitespaces))
        return cells
    }

    private static func parseTableAlignments(_ separatorLine: String, columnCount: Int) -> [ChatMarkdownBlock.TableAlignment]? {
        guard separatorLine.contains("|") || separatorLine.contains("-") else { return nil }
        let cells = splitTableCells(separatorLine)
        guard cells.count == columnCount, !cells.isEmpty else { return nil }
        var alignments: [ChatMarkdownBlock.TableAlignment] = []
        alignments.reserveCapacity(cells.count)
        for cell in cells {
            guard !cell.isEmpty else { return nil }
            let startsWithColon = cell.hasPrefix(":")
            let endsWithColon = cell.hasSuffix(":")
            var inner = cell[...]
            if startsWithColon { inner = inner.dropFirst() }
            if endsWithColon { inner = inner.dropLast() }
            guard !inner.isEmpty, inner.allSatisfy({ $0 == "-" }) else { return nil }
            if startsWithColon && endsWithColon {
                alignments.append(.center)
            } else if endsWithColon {
                alignments.append(.trailing)
            } else {
                alignments.append(.leading)
            }
        }
        return alignments
    }

    /// Formats a parsed Markdown table as TSV so pasting into spreadsheets or plain text preserves columns and rows.
    public static func tableCopyText(headers: [String], rows: [[String]]) -> String {
        func sanitizeCell(_ cell: String) -> String {
            cell
                .replacingOccurrences(of: "\r\n", with: " ")
                .replacingOccurrences(of: "\n", with: " ")
                .replacingOccurrences(of: "\r", with: " ")
                .replacingOccurrences(of: "\t", with: " ")
        }
        let headerLine = headers.map(sanitizeCell).joined(separator: "\t")
        let rowLines = rows.map { $0.map(sanitizeCell).joined(separator: "\t") }
        return ([headerLine] + rowLines).joined(separator: "\n")
    }

    public static func parse(_ source: String) -> [ChatMarkdownBlock] {
        let lines = source.components(separatedBy: .newlines)
        var result: [ChatMarkdownBlock] = []
        var paragraph: [String] = []
        var index = 0

        func flushParagraph() {
            guard !paragraph.isEmpty else { return }
            // Chat answers use single newlines for intentional line breaks.
            result.append(ChatMarkdownBlock(kind: .paragraph(paragraph.joined(separator: "\n"))))
            paragraph.removeAll(keepingCapacity: true)
        }

        while index < lines.count {
            let line = lines[index]
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.isEmpty { flushParagraph(); index += 1; continue }
            let savedImagePrefix = "SVGを保存しました: "
            if trimmed.hasPrefix(savedImagePrefix) {
                let path = String(trimmed.dropFirst(savedImagePrefix.count))
                let url = URL(fileURLWithPath: path)
                if path.hasPrefix("/"), url.pathExtension.lowercased() == "svg" {
                    flushParagraph()
                    result.append(ChatMarkdownBlock(kind: .imageFile(url)))
                    index += 1
                    continue
                }
            }
            if trimmed.hasPrefix("!["), let divider = trimmed.range(of: "]("), trimmed.hasSuffix(")") {
                let title = String(trimmed[trimmed.index(trimmed.startIndex, offsetBy: 2)..<divider.lowerBound])
                let source = String(trimmed[divider.upperBound..<trimmed.index(before: trimmed.endIndex)])
                if ChatDiagramImage(source: source) != nil {
                    flushParagraph()
                    result.append(ChatMarkdownBlock(kind: .image(title, source)))
                    index += 1
                    continue
                }
            }
            if trimmed.hasPrefix("```") {
                flushParagraph()
                let language = String(trimmed.dropFirst(3)).trimmingCharacters(in: .whitespaces)
                index += 1
                var code: [String] = []
                while index < lines.count && !lines[index].trimmingCharacters(in: .whitespaces).hasPrefix("```") {
                    code.append(lines[index]); index += 1
                }
                if index < lines.count { index += 1 }
                result.append(ChatMarkdownBlock(kind: .code(language, code.joined(separator: "\n"))))
                continue
            }
            if ["---", "***", "___"].contains(trimmed) {
                flushParagraph(); result.append(ChatMarkdownBlock(kind: .separator)); index += 1; continue
            }
            let hashCount = trimmed.prefix(while: { $0 == "#" }).count
            if (1...6).contains(hashCount), trimmed.dropFirst(hashCount).first == " " {
                flushParagraph()
                result.append(ChatMarkdownBlock(kind: .heading(hashCount, String(trimmed.dropFirst(hashCount)).trimmingCharacters(in: .whitespaces))))
                index += 1
                continue
            }
            if trimmed.hasPrefix("> ") {
                flushParagraph(); result.append(ChatMarkdownBlock(kind: .quote(String(trimmed.dropFirst(2))))); index += 1; continue
            }
            if ["- ", "* ", "+ "].contains(where: { trimmed.hasPrefix($0) }) {
                flushParagraph(); result.append(ChatMarkdownBlock(kind: .bullet(String(trimmed.dropFirst(2))))); index += 1; continue
            }
            if trimmed.contains("|"), index + 1 < lines.count {
                let headerCells = splitTableCells(trimmed)
                let nextTrimmed = lines[index + 1].trimmingCharacters(in: .whitespaces)
                if headerCells.count >= 2 || trimmed.hasPrefix("|"),
                   let alignments = parseTableAlignments(nextTrimmed, columnCount: headerCells.count) {
                    flushParagraph()
                    index += 2
                    var rows: [[String]] = []
                    while index < lines.count {
                        let rowTrimmed = lines[index].trimmingCharacters(in: .whitespaces)
                        if rowTrimmed.isEmpty || !rowTrimmed.contains("|") { break }
                        var cells = splitTableCells(rowTrimmed)
                        if cells.count < headerCells.count {
                            cells.append(contentsOf: Array(repeating: "", count: headerCells.count - cells.count))
                        } else if cells.count > headerCells.count {
                            cells = Array(cells.prefix(headerCells.count))
                        }
                        rows.append(cells)
                        index += 1
                    }
                    result.append(ChatMarkdownBlock(kind: .table(headers: headerCells, rows: rows, alignments: alignments)))
                    continue
                }
            }
            paragraph.append(trimmed)
            index += 1
        }
        flushParagraph()
        return result
    }
}
