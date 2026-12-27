import AppKit
import SwiftUI

/// Handles list-wide shortcuts for the history sidebars. Text fields and
/// composers keep their own Select All and Delete behavior.
struct HistoryListKeyboardBridge: NSViewRepresentable {
    let onSelectAll: () -> Void
    let onDelete: () -> Void

    func makeNSView(context: Context) -> HistoryListKeyboardObserverView {
        let view = HistoryListKeyboardObserverView()
        view.onSelectAll = onSelectAll
        view.onDelete = onDelete
        return view
    }

    func updateNSView(_ view: HistoryListKeyboardObserverView, context: Context) {
        view.onSelectAll = onSelectAll
        view.onDelete = onDelete
    }
}

@MainActor
final class HistoryListKeyboardObserverView: NSView {
    var onSelectAll: () -> Void = {}
    var onDelete: () -> Void = {}

    private var keyMonitor: Any?

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if newWindow == nil { removeMonitor() }
        super.viewWillMove(toWindow: newWindow)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        removeMonitor()
        guard window != nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            return self.handleKeyDown(event)
        }
    }

    private func removeMonitor() {
        if let keyMonitor { NSEvent.removeMonitor(keyMonitor) }
        keyMonitor = nil
    }

    private func handleKeyDown(_ event: NSEvent) -> NSEvent? {
        guard let window, event.window === window, window.attachedSheet == nil else { return event }
        // Editable controls and composers keep their native shortcuts.
        if let responder = window.firstResponder, responder is NSTextView || responder is NSTextField {
            return event
        }
        let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
        if event.keyCode == 0, modifiers == [.control] || modifiers == [.command] {
            onSelectAll()
            return nil
        }
        if (event.keyCode == 51 || event.keyCode == 117),
           modifiers.intersection([.command, .control, .option]).isEmpty {
            onDelete()
            return nil
        }
        return event
    }
}
