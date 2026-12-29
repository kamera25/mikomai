import Foundation

/// Portable images are embedded in saved Markdown so history needs no temporary file.
public struct ChatDiagramImage: Equatable {
    public let data: Data
    public let source: String
    public let aspectRatio: Double

    public init?(source: String) {
        let prefix = "data:image/svg+xml;base64,"
        guard source.hasPrefix(prefix), source.utf8.count <= 8 * 1024 * 1024,
              let data = Data(base64Encoded: String(source.dropFirst(prefix.count))),
              let svg = String(data: data, encoding: .utf8),
              let rootRegex = try? NSRegularExpression(pattern: "<svg\\b[^>]*>"),
              let rootMatch = rootRegex.firstMatch(in: svg, range: NSRange(svg.startIndex..., in: svg)),
              let rootRange = Range(rootMatch.range, in: svg) else { return nil }
        let root = String(svg[rootRange])
        self.data = data
        self.source = source
        // Pure-Rust `mikomai-topology` (and legacy nwdiag) export width/height/viewBox SVGs.
        func attribute(_ name: String) -> String? {
            guard let regex = try? NSRegularExpression(pattern: "\\b\(name)\\s*=\\s*[\"']([^\"']+)[\"']"),
                  let match = regex.firstMatch(in: root, range: NSRange(root.startIndex..., in: root)),
                  let range = Range(match.range(at: 1), in: root) else { return nil }
            return String(root[range])
        }
        func dimension(_ name: String) -> Double? {
            attribute(name).flatMap { Double($0.replacingOccurrences(of: "px", with: "")) }
        }
        let viewBox = attribute("viewBox")?.split(whereSeparator: { $0.isWhitespace || $0 == "," }).compactMap { Double($0) }
        let width = dimension("width") ?? (viewBox?.count == 4 ? viewBox?[2] : nil) ?? 800
        let height = dimension("height") ?? (viewBox?.count == 4 ? viewBox?[3] : nil) ?? 400
        self.aspectRatio = width.isFinite && height.isFinite && width > 0 && height > 0 ? width / height : 2
    }

    /// Build the default export filename. Port accommodation diagrams use
    /// `<timestamp>_<hostname>_ポート収容図.<ext>` (e.g. `20261229_132621_NakaokuGW_ポート収容図.svg`).
    public func defaultFilename(title: String = "", fileExtension: String = "svg", now: Date = Date()) -> String {
        let lowerTitle = title.lowercased()
        let isPortDiagram = lowerTitle.contains("port diagram") || title.contains("ポート収容図")
        let ext = fileExtension.trimmingCharacters(in: CharacterSet(charactersIn: "."))
        let safeExt = ext.isEmpty ? "svg" : ext
        guard isPortDiagram else {
            return "network.\(safeExt)"
        }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyyMMdd_HHmmss"
        let timestamp = formatter.string(from: now)

        var hostname = "device"
        if let svg = String(data: data, encoding: .utf8),
           let textRegex = try? NSRegularExpression(pattern: "<text\\b[^>]*>([^<]+)</text>"),
           let match = textRegex.firstMatch(in: svg, range: NSRange(svg.startIndex..., in: svg)),
           let range = Range(match.range(at: 1), in: svg) {
            let candidate = String(svg[range])
                .replacingOccurrences(of: "&amp;", with: "&")
                .replacingOccurrences(of: "&lt;", with: "<")
                .replacingOccurrences(of: "&gt;", with: ">")
                .replacingOccurrences(of: "&quot;", with: "\"")
                .replacingOccurrences(of: "&apos;", with: "'")
                .trimmingCharacters(in: .whitespacesAndNewlines)
            let sanitized = candidate
                .components(separatedBy: CharacterSet(charactersIn: "/\\:*?\"<>|\n\r\t "))
                .filter { !$0.isEmpty }
                .joined(separator: "-")
            if !sanitized.isEmpty {
                hostname = sanitized
            }
        }
        return "\(timestamp)_\(hostname)_ポート収容図.\(safeExt)"
    }
}
