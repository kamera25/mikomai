import Testing
@testable import MikomaiDesktopCore

@Suite
struct HuggingFaceDownloadPolicyTests {
    @Test func buildsResolveURLForShippedPresets() {
        for preset in ModelPresetCatalog.presets {
            let url = HuggingFaceDownloadPolicy.downloadURL(repo: preset.repo, filename: preset.filename)
            #expect(url?.absoluteString == "https://huggingface.co/\(preset.repo)/resolve/main/\(preset.filename)?download=true")
        }
    }

    @Test func trimsWhitespaceAndAllowsSubdirectoryFilename() {
        let url = HuggingFaceDownloadPolicy.downloadURL(
            repo: " unsloth/gemma-4-E4B-it-qat-GGUF ",
            filename: " Q4_K_XL/model file.gguf "
        )
        #expect(url?.absoluteString == "https://huggingface.co/unsloth/gemma-4-E4B-it-qat-GGUF/resolve/main/Q4_K_XL/model%20file.gguf?download=true")
    }

    @Test func rejectsInvalidRepoAndPathTraversal() {
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "", filename: "model.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "only-owner", filename: "model.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "a/b/c", filename: "model.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "../owner/repo", filename: "model.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/..", filename: "model.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/repo", filename: "") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/repo", filename: "../secret.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/repo", filename: "/abs.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/repo", filename: "dir\\file.gguf") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/repo", filename: "model.gguf?foo=bar") == nil)
        #expect(HuggingFaceDownloadPolicy.downloadURL(repo: "owner/repo", filename: "model.gguf#frag") == nil)
    }

    @Test func formatsProgressWithAndWithoutTotalSize() {
        let known = HuggingFaceDownloadPolicy.progressText(bytesWritten: 500_000, totalBytes: 1_000_000)
        #expect(known.hasPrefix("ダウンロード中… 50% ("))
        #expect(known.contains(" / "))

        let unknown = HuggingFaceDownloadPolicy.progressText(bytesWritten: 500_000, totalBytes: -1)
        #expect(unknown.hasPrefix("ダウンロード中… "))
        #expect(!unknown.contains("%"))
    }
}
