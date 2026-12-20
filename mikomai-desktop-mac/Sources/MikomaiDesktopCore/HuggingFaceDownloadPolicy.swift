import Foundation

public enum HuggingFaceDownloadPolicy {
    public static func normalizedRepo(_ raw: String) -> String? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              !trimmed.contains("\\"),
              !trimmed.contains("?"),
              !trimmed.contains("#") else {
            return nil
        }
        let segments = trimmed.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard segments.count == 2,
              segments.allSatisfy(isSafePathSegment) else {
            return nil
        }
        return segments.joined(separator: "/")
    }

    public static func normalizedFilename(_ raw: String) -> String? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              !trimmed.contains("\\"),
              !trimmed.contains("?"),
              !trimmed.contains("#") else {
            return nil
        }
        let segments = trimmed.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard !segments.isEmpty,
              segments.allSatisfy(isSafePathSegment) else {
            return nil
        }
        return segments.joined(separator: "/")
    }

    public static func downloadURL(repo: String, filename: String) -> URL? {
        guard let normalizedRepo = normalizedRepo(repo),
              let normalizedFilename = normalizedFilename(filename),
              var url = URL(string: "https://huggingface.co") else {
            return nil
        }
        for segment in normalizedRepo.split(separator: "/") {
            url.appendPathComponent(String(segment))
        }
        url.appendPathComponent("resolve")
        url.appendPathComponent("main")
        for segment in normalizedFilename.split(separator: "/") {
            url.appendPathComponent(String(segment))
        }
        guard var components = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return nil
        }
        components.queryItems = [URLQueryItem(name: "download", value: "true")]
        return components.url
    }

    public static func progressText(bytesWritten: Int64, totalBytes: Int64) -> String {
        let written = formatByteCount(max(0, bytesWritten))
        if totalBytes > 0 {
            let clamped = min(max(0, bytesWritten), totalBytes)
            let percent = Int((Double(clamped) / Double(totalBytes) * 100.0).rounded(.down))
            let total = formatByteCount(totalBytes)
            return "ダウンロード中… \(percent)% (\(written) / \(total))"
        }
        return "ダウンロード中… \(written)"
    }

    private static func isSafePathSegment(_ segment: String) -> Bool {
        !segment.isEmpty && segment != "." && segment != ".."
    }

    private static func formatByteCount(_ bytes: Int64) -> String {
        let formatter = ByteCountFormatter()
        formatter.countStyle = .file
        formatter.allowedUnits = [.useBytes, .useKB, .useMB, .useGB, .useTB]
        return formatter.string(fromByteCount: bytes)
    }
}
