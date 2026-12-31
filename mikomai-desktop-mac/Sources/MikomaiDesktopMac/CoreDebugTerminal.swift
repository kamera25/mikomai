import SwiftUI
import AppKit

/// A read-only editor keeps its viewport when text changes; new lines follow
/// only when the reader was already at the end.
struct CoreDebugTerminal: NSViewRepresentable {
    let text: String
    let followsOutput: Bool
    var wrapsLines: Bool = false
    var scrollToBottomRequest: Int = 0
    var onAtBottomChange: ((Bool) -> Void)? = nil

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = Self.makeEditor()
        context.coordinator.onAtBottomChange = onAtBottomChange
        context.coordinator.observe(scroll)
        return scroll
    }

    static func makeEditor() -> NSScrollView {
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        scroll.hasHorizontalScroller = true
        scroll.autohidesScrollers = true
        scroll.backgroundColor = NSColor(red: 0.06, green: 0.07, blue: 0.09, alpha: 1)
        let editor = NSTextView(frame: .zero)
        editor.isEditable = false
        editor.isSelectable = true
        editor.isRichText = false
        editor.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
        editor.textColor = NSColor(red: 0.64, green: 0.9, blue: 0.72, alpha: 1)
        editor.backgroundColor = scroll.backgroundColor
        editor.textContainerInset = NSSize(width: 10, height: 10)
        editor.minSize = .zero
        editor.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        editor.isHorizontallyResizable = true
        editor.isVerticallyResizable = true
        editor.textContainer?.widthTracksTextView = false
        editor.textContainer?.containerSize = editor.maxSize
        editor.setAccessibilityLabel("デバッグログ")
        scroll.documentView = editor
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.onAtBottomChange = onAtBottomChange
        context.coordinator.wrapsLines = wrapsLines
        context.coordinator.observe(scroll)
        Self.update(scroll, text: text, followsOutput: followsOutput, wrapsLines: wrapsLines)
        if context.coordinator.lastScrollToBottomRequest != scrollToBottomRequest {
            context.coordinator.lastScrollToBottomRequest = scrollToBottomRequest
            Self.scrollToBottom(scroll)
        }
        context.coordinator.scheduleObservation()
    }

    static func dismantleNSView(_ scroll: NSScrollView, coordinator: Coordinator) {
        coordinator.stopObserving()
    }

    static func isAtBottom(_ scroll: NSScrollView, tolerance: CGFloat = 1) -> Bool {
        guard let document = scroll.documentView else { return true }
        let visible = scroll.documentVisibleRect
        let bounds = document.bounds
        let remaining = document.isFlipped ? bounds.maxY - visible.maxY : visible.minY - bounds.minY
        return remaining <= tolerance
    }

    static func scrollToBottom(_ scroll: NSScrollView) {
        guard let document = scroll.documentView else { return }
        let visibleHeight = scroll.contentView.bounds.height
        let maximumY = max(0, document.frame.height - visibleHeight)
        // Always show the beginning of the line, never center wide JSON records.
        scroll.contentView.scroll(to: NSPoint(x: 0, y: maximumY))
        scroll.reflectScrolledClipView(scroll.contentView)
    }

    @discardableResult
    private static func applyWrapping(
        _ scroll: NSScrollView,
        editor: NSTextView,
        container: NSTextContainer,
        wrapsLines: Bool
    ) -> Bool {
        let changed = editor.isHorizontallyResizable == wrapsLines
            || container.widthTracksTextView != wrapsLines
            || scroll.hasHorizontalScroller == wrapsLines
        guard changed else { return false }
        scroll.hasHorizontalScroller = !wrapsLines
        editor.isHorizontallyResizable = !wrapsLines
        container.widthTracksTextView = wrapsLines
        if !wrapsLines {
            container.containerSize = NSSize(
                width: CGFloat.greatestFiniteMagnitude,
                height: CGFloat.greatestFiniteMagnitude
            )
        }
        return true
    }

    static func update(_ scroll: NSScrollView, text: String, followsOutput: Bool, wrapsLines: Bool = false) {
        guard let editor = scroll.documentView as? NSTextView,
              let storage = editor.textStorage, let layout = editor.layoutManager,
              let container = editor.textContainer else { return }
        let textChanged = editor.string != text
        let wrapChanged = applyWrapping(scroll, editor: editor, container: container, wrapsLines: wrapsLines)
        let visibleSize = scroll.contentView.bounds.size
        let widthChanged = wrapsLines && abs(editor.frame.width - max(0, visibleSize.width)) > 0.5
        guard textChanged || wrapChanged || widthChanged else { return }
        let origin = scroll.contentView.bounds.origin
        let visibleHeight = visibleSize.height
        let wasAtBottom = origin.y + visibleHeight >= editor.frame.height - 24
        let old = editor.string
        let selection = editor.selectedRanges
        if textChanged {
            let attributes: [NSAttributedString.Key: Any] = [
                .font: NSFont.monospacedSystemFont(ofSize: 11, weight: .regular),
                .foregroundColor: NSColor(red: 0.64, green: 0.9, blue: 0.72, alpha: 1)
            ]
            if !old.isEmpty, text.hasPrefix(old) {
                storage.append(NSAttributedString(string: String(text.dropFirst(old.count)), attributes: attributes))
            } else {
                storage.setAttributedString(NSAttributedString(string: text, attributes: attributes))
            }
        }
        let targetWidth = max(0, visibleSize.width)
        if wrapsLines {
            let containerWidth = max(1, targetWidth - editor.textContainerInset.width * 2)
            container.containerSize = NSSize(width: containerWidth, height: .greatestFiniteMagnitude)
        }
        // Lay out the entire document before clamping the viewport to its new size.
        layout.ensureLayout(for: container)
        let used = layout.usedRect(for: container)
        let editorWidth = wrapsLines ? targetWidth : max(targetWidth, ceil(used.maxX) + 20)
        editor.setFrameSize(NSSize(
            width: editorWidth,
            height: max(visibleHeight, ceil(used.maxY) + 20)
        ))
        if textChanged {
            let length = storage.length
            editor.selectedRanges = selection.map { value in
                let range = value.rangeValue
                let location = min(range.location, length)
                return NSValue(range: NSRange(location: location, length: min(range.length, length - location)))
            }
        }
        let maximumY = max(0, editor.frame.height - visibleHeight)
        let y = followsOutput && wasAtBottom ? maximumY : min(origin.y, maximumY)
        // Always show the beginning of the line, never center wide JSON records.
        scroll.contentView.scroll(to: NSPoint(x: 0, y: y))
        scroll.reflectScrolledClipView(scroll.contentView)
    }

    @MainActor
    final class Coordinator: NSObject {
        var onAtBottomChange: ((Bool) -> Void)?
        var wrapsLines = false
        var lastScrollToBottomRequest = 0
        private weak var observedScrollView: NSScrollView?
        private var observers: [NSObjectProtocol] = []
        private var updatePending = false
        private var lastAtBottom: Bool?

        func observe(_ scroll: NSScrollView) {
            guard observedScrollView !== scroll else { return }
            stopObserving()
            observedScrollView = scroll
            lastAtBottom = nil
            scroll.contentView.postsBoundsChangedNotifications = true
            scroll.documentView?.postsFrameChangedNotifications = true
            var targets: [(Notification.Name, AnyObject)] = [
                (NSView.boundsDidChangeNotification, scroll.contentView),
                (NSView.frameDidChangeNotification, scroll.contentView),
            ]
            if let document = scroll.documentView {
                targets.append((NSView.frameDidChangeNotification, document))
            }
            for (name, object) in targets {
                observers.append(NotificationCenter.default.addObserver(
                    forName: name, object: object, queue: .main
                ) { [weak self] _ in
                    MainActor.assumeIsolated { self?.scheduleObservation() }
                })
            }
        }

        func scheduleObservation() {
            guard !updatePending else { return }
            updatePending = true
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.updatePending = false
                if let scroll = self.observedScrollView, self.wrapsLines,
                   let editor = scroll.documentView as? NSTextView {
                    CoreDebugTerminal.update(scroll, text: editor.string, followsOutput: false, wrapsLines: true)
                }
                self.reportBottomState()
            }
        }

        func reportBottomState() {
            guard let scroll = observedScrollView else { return }
            let atBottom = CoreDebugTerminal.isAtBottom(scroll)
            guard atBottom != lastAtBottom else { return }
            lastAtBottom = atBottom
            onAtBottomChange?(atBottom)
        }

        func stopObserving() {
            observers.forEach { NotificationCenter.default.removeObserver($0) }
            observers.removeAll()
            observedScrollView = nil
            lastAtBottom = nil
        }
    }
}
