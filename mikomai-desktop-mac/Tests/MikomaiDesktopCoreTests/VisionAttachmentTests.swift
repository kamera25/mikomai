import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

@Suite struct VisionAttachmentTests {
    let png = Data([0x89,0x50,0x4e,0x47,0x0d,0x0a,0x1a,0x0a])
    @Test func imageAndTextUseTypedRecordsWithoutLosingBytes() throws {
        let image = try ImageAttachmentPolicy.prepare(name: "diagram.png", data: png, existing: [], visionEnabled: true)
        let text = PendingAttachment(name: "note.md", text: "メモ")
        let records = NativeAttachmentRecords.prepare([image, text])
        #expect(records == [.image(name: "diagram.png", mimeType: "image/png", data: png), .text(name: "note.md", text: "メモ")])
        #expect(image.byteCount == png.count)
    }
    @Test func disabledVisionAndFakeImageAreRejected() {
        #expect(throws: ImageAttachmentError.self) {
            try ImageAttachmentPolicy.prepare(name: "diagram.png", data: png, existing: [], visionEnabled: false)
        }
        #expect(throws: ImageAttachmentError.self) {
            try ImageAttachmentPolicy.prepare(name: "diagram.png", data: Data("fake".utf8), existing: [], visionEnabled: true)
        }
    }
    @Test func textOnlyKeepsFileNamesAndContentsSeparate() {
        #expect(NativeAttachmentRecords.prepare([PendingAttachment(name: "note.md", text: "メモ")]) == [.text(name: "note.md", text: "メモ")])
    }
    @Test func imageCountAndByteLimitsAreEnforced() throws {
        let existing = (0..<4).map { PendingAttachment(name: "\($0).png", text: "", imageData: png, mimeType: "image/png") }
        #expect(throws: ImageAttachmentError.self) {
            try ImageAttachmentPolicy.prepare(name: "fifth.png", data: png, existing: existing, visionEnabled: true)
        }
        #expect(throws: ImageAttachmentError.self) {
            try ImageAttachmentPolicy.prepare(name: "big.png", data: Data(repeating: 0, count: ImageAttachmentPolicy.maxFileBytes + 1), existing: [], visionEnabled: true)
        }
    }
}
