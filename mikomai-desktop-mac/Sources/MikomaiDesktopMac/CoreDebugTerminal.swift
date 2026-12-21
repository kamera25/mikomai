import SwiftUI
import AppKit

/// A read-only editor keeps its viewport when text changes; new lines follow
/// only when the reader was already at the end.
struct CoreDebugTerminal: NSViewRepresentable {
    let text: String
    let followsOutput: Bool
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
        context.coordinator.observe(scroll)
        Self.update(scroll, text: text, followsOutput: followsOutput)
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

    static func update(_ scroll: NSScrollView, text: String, followsOutput: Bool) {
        guard let editor = scroll.documentView as? NSTextView, editor.string != text,
              let storage = editor.textStorage, let layout = editor.layoutManager,
              let container = editor.textContainer else { return }
        let origin = scroll.contentView.bounds.origin
        let visibleHeight = scroll.contentView.bounds.height
        let wasAtBottom = origin.y + visibleHeight >= editor.frame.height - 24
        let old = editor.string
        let selection = editor.selectedRanges
        let attributes: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: 11, weight: .regular),
            .foregroundColor: NSColor(red: 0.64, green: 0.9, blue: 0.72, alpha: 1)
        ]
        if !old.isEmpty, text.hasPrefix(old) {
            storage.append(NSAttributedString(string: String(text.dropFirst(old.count)), attributes: attributes))
        } else {
            storage.setAttributedString(NSAttributedString(string: text, attributes: attributes))
        }
        // Lay out the entire document before clamping the viewport to its new size.
        layout.ensureLayout(for: container)
        let used = layout.usedRect(for: container)
        editor.setFrameSize(NSSize(
            width: max(scroll.contentView.bounds.width, ceil(used.maxX) + 20),
            height: max(visibleHeight, ceil(used.maxY) + 20)
        ))
        let length = storage.length
        editor.selectedRanges = selection.map { value in
            let range = value.rangeValue
            let location = min(range.location, length)
            return NSValue(range: NSRange(location: location, length: min(range.length, length - location)))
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
