import SwiftUI
import AppKit

// MARK: - Window & Toolbar AppKit Helpers

struct WindowAccessor: NSViewRepresentable {
    @Binding var window: NSWindow?

    final class ObserverView: NSView {
        var onWindowChange: ((NSWindow?) -> Void)?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            KeyboardNavigation.schedule(in: window)
            onWindowChange?(window)
        }
    }

    func makeNSView(context: Context) -> ObserverView {
        let view = ObserverView()
        view.onWindowChange = { newWindow in
            DispatchQueue.main.async {
                self.window = newWindow
            }
        }
        return view
    }

    func updateNSView(_ nsView: ObserverView, context: Context) {
        nsView.onWindowChange = { newWindow in
            DispatchQueue.main.async {
                self.window = newWindow
            }
        }
        if window != nsView.window && nsView.window != nil {
            DispatchQueue.main.async {
                self.window = nsView.window
            }
        }
    }
}

struct WindowTitleDragRegion: NSViewRepresentable {
    final class DragView: NSView {
        override var mouseDownCanMoveWindow: Bool { true }

        override func mouseDown(with event: NSEvent) {
            // The custom toolbar title consumes AppKit's titlebar clicks.
            // Handle the second click before starting another drag session.
            if event.clickCount == 2 {
                window?.performZoom(nil)
                return
            }
            window?.performDrag(with: event)
        }
    }

    func makeNSView(context: Context) -> DragView { DragView() }
    func updateNSView(_ nsView: DragView, context: Context) {}
}

struct ToolbarHeaderSizing: NSViewRepresentable {
    @Binding var rightPaneWidth: CGFloat
    let showsRightPane: Bool

    final class ObserverView: NSView {
        var onResize: ((NSWindow) -> Void)?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            NotificationCenter.default.removeObserver(self)
            postsFrameChangedNotifications = true
            if let window {
                NotificationCenter.default.addObserver(self, selector: #selector(resized),
                    name: NSWindow.didResizeNotification, object: window)
                NotificationCenter.default.addObserver(self, selector: #selector(resized),
                    name: NSSplitView.didResizeSubviewsNotification, object: nil)
                NotificationCenter.default.addObserver(self, selector: #selector(resized),
                    name: NSView.frameDidChangeNotification, object: self)
                resized()
            }
        }

        @objc private func resized() {
            DispatchQueue.main.async { [weak self] in
                guard let self, let window = self.window else { return }
                self.onResize?(window)
            }
        }

        deinit { NotificationCenter.default.removeObserver(self) }
    }

    func makeNSView(context: Context) -> ObserverView { ObserverView() }

    func updateNSView(_ nsView: ObserverView, context: Context) {
        nsView.onResize = { window in
            if showsRightPane, let content = window.contentView,
               let split = Self.mainSplit(in: content), let pane = split.arrangedSubviews.last {
                let paneFrame = pane.convert(pane.bounds, to: nil)
                let headerFrame = nsView.convert(nsView.bounds, to: nil)
                let width = headerFrame.maxX - paneFrame.minX + split.dividerThickness
                if width > 0 && abs(rightPaneWidth - width) > 0.5 { rightPaneWidth = width }
            }
        }
        if showsRightPane {
            DispatchQueue.main.async {
                if let window = nsView.window { nsView.onResize?(window) }
            }
        }
    }

    private static func mainSplit(in view: NSView) -> NSSplitView? {
        if let split = view as? NSSplitView, split.isVertical, split.arrangedSubviews.count > 1 { return split }
        return view.subviews.lazy.compactMap { mainSplit(in: $0) }.first
    }
}
