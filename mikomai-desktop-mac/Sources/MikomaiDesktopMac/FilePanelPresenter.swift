import AppKit
import UniformTypeIdentifiers

/// Present without a nested modal run loop. Attach to the current window when
/// available; startup or windowless callers use an asynchronous standalone panel.
@MainActor
enum FilePanelPresenter {
    static func present(
        _ panel: NSSavePanel,
        completion: @escaping @MainActor (NSApplication.ModalResponse) -> Void
    ) {
        if let window = NSApp.keyWindow ?? NSApp.mainWindow {
            guard window.attachedSheet == nil else { return }
            panel.beginSheetModal(for: window, completionHandler: completion)
        } else {
            panel.begin(completionHandler: completion)
        }
    }

    static func openFiles(
        allowedContentTypes: [UTType] = [],
        allowsMultipleSelection: Bool = false,
        completion: @escaping @MainActor ([URL]) -> Void
    ) {
        let panel = NSOpenPanel()
        if !allowedContentTypes.isEmpty {
            panel.allowedContentTypes = allowedContentTypes
        }
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = allowsMultipleSelection
        present(panel) { response in
            guard response == .OK, !panel.urls.isEmpty else { return }
            completion(panel.urls)
        }
    }

    static func openFile(
        allowedContentTypes: [UTType] = [],
        completion: @escaping @MainActor (URL) -> Void
    ) {
        openFiles(allowedContentTypes: allowedContentTypes, allowsMultipleSelection: false) { urls in
            if let url = urls.first {
                completion(url)
            }
        }
    }

    static func openDirectory(
        completion: @escaping @MainActor (URL) -> Void
    ) {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        present(panel) { response in
            guard response == .OK, let url = panel.url else { return }
            completion(url)
        }
    }

    static func saveFile(
        title: String? = nil,
        defaultFilename: String,
        allowedContentTypes: [UTType] = [],
        canCreateDirectories: Bool = true,
        completion: @escaping @MainActor (URL) -> Void
    ) {
        let panel = NSSavePanel()
        if let title {
            panel.title = title
        }
        panel.nameFieldStringValue = defaultFilename
        if !allowedContentTypes.isEmpty {
            panel.allowedContentTypes = allowedContentTypes
        }
        panel.canCreateDirectories = canCreateDirectories
        present(panel) { response in
            guard response == .OK, let url = panel.url else { return }
            completion(url)
        }
    }
}
