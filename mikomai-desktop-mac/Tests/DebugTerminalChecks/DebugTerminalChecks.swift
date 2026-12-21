import AppKit

@main
struct DebugTerminalChecks {
    @MainActor static func main() {
        let scroll = CoreDebugTerminal.makeEditor()
        scroll.frame = NSRect(x: 0, y: 0, width: 320, height: 200)
        scroll.layoutSubtreeIfNeeded()
        let text = (0..<150).map { "line \($0): " + String(repeating: "x", count: 100) }.joined(separator: "\n")
        let coordinator = CoreDebugTerminal.Coordinator()
        var reportedStates: [Bool] = []
        coordinator.onAtBottomChange = { reportedStates.append($0) }
        coordinator.observe(scroll)
        func pump() {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        CoreDebugTerminal.update(scroll, text: text, followsOutput: false)
        pump()
        guard let editor = scroll.documentView as? NSTextView else { fatalError("missing editor") }
        assert(!editor.isEditable && editor.isSelectable)
        assert(!CoreDebugTerminal.isAtBottom(scroll), "long output starting at top is not at bottom")
        assert(reportedStates.last == false, "coordinator reports scrolled up state")
        scroll.contentView.scroll(to: NSPoint(x: 100, y: 120))
        let oldY = scroll.contentView.bounds.origin.y
        CoreDebugTerminal.update(scroll, text: text + "\nappended", followsOutput: true)
        pump()
        assert(abs(scroll.contentView.bounds.origin.y - oldY) < 1, "reading position must survive append")
        assert(scroll.contentView.bounds.origin.x == 0, "updated log must start at left edge")
        assert(!CoreDebugTerminal.isAtBottom(scroll), "still scrolled up after append")
        scroll.contentView.scroll(to: NSPoint(x: 100, y: 120))
        CoreDebugTerminal.scrollToBottom(scroll)
        pump()
        assert(abs(scroll.contentView.bounds.maxY - editor.frame.height) < 1, "scrollToBottom reaches end")
        assert(scroll.contentView.bounds.origin.x == 0, "scrollToBottom aligns to left edge")
        assert(CoreDebugTerminal.isAtBottom(scroll), "scrollToBottom marks bottom")
        assert(reportedStates.last == true, "coordinator reports bottom after scrollToBottom")
        scroll.contentView.scroll(to: NSPoint(x: 100, y: editor.frame.height - scroll.contentView.bounds.height))
        CoreDebugTerminal.update(scroll, text: text + "\nappended\nnew tail", followsOutput: true)
        pump()
        assert(abs(scroll.contentView.bounds.maxY - editor.frame.height) < 1, "follow at end")
        assert(CoreDebugTerminal.isAtBottom(scroll), "still at bottom when following tail")
        scroll.contentView.scroll(to: NSPoint(x: 0, y: 0))
        scroll.reflectScrolledClipView(scroll.contentView)
        pump()
        assert(reportedStates.last == false, "coordinator reports false on manual scroll up")
        CoreDebugTerminal.update(scroll, text: "", followsOutput: false)
        pump()
        assert(scroll.contentView.bounds.origin == .zero, "clear resets viewport")
        assert(CoreDebugTerminal.isAtBottom(scroll), "clear returns to bottom")
        assert(reportedStates.last == true, "coordinator reports true after clear")
        coordinator.stopObserving()
        print("Debug terminal: viewport preservation, left alignment, tail follow, scroll-to-bottom and clear passed")
    }
}
