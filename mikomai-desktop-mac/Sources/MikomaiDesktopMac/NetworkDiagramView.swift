import SwiftUI
import AppKit
import WebKit
import UniformTypeIdentifiers
import MikomaiDesktopCore

struct NetworkDiagramView: View {
    let title: String
    let image: ChatDiagramImage
    @Environment(\.expandNetworkDiagram) private var expandDiagram
    @State private var saveError: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title.isEmpty ? "NW図" : title).font(.headline)
            DiagramSVGView(source: image.source, alternativeText: title.isEmpty ? "ネットワーク構成図" : title)
                .aspectRatio(image.aspectRatio, contentMode: .fit)
                .frame(maxWidth: .infinity, maxHeight: 600)
                .accessibilityLabel(title.isEmpty ? "ネットワーク構成図" : title)
                .overlay(alignment: .bottomTrailing) {
                    DiagramControls(expanded: false, onExpand: {
                        expandDiagram(image, title)
                    }, onSave: {
                        saveDiagram(image, title: title) { saveError = $0 }
                    })
                    .padding(12)
                }
            if let saveError { Text(saveError).font(.caption).foregroundStyle(.red) }
        }
        .padding(10)
        .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
    }
}

/// A compact PiP-style control surface, floating over the image itself.
private struct DiagramControls: View {
    let expanded: Bool
    let onExpand: () -> Void
    let onSave: () -> Void

    var body: some View {
        HStack(spacing: 4) {
            action(expanded ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right",
                   label: expanded ? "チャットへ戻る" : "チャット画面いっぱいに拡大", action: onExpand)
            action("square.and.arrow.down", label: "SVGを保存", action: onSave)
        }
        .padding(6)
        .modifier(DiagramGlassSurface())
    }

    private func action(_ symbol: String, label: String, action: @escaping () -> Void) -> some View {
        AccessibleButton(label, action: action) {
            Image(systemName: symbol)
                .font(.system(size: 17, weight: .medium))
                .frame(width: 36, height: 36)
                .contentShape(Rectangle())
        }
        .accessibleButtonStyle(.plain)
        .help(label)
        .accessibilityLabel(label)
    }
}

private struct DiagramGlassSurface: ViewModifier {
    @ViewBuilder func body(content: Content) -> some View {
        if #available(macOS 26.0, *) {
            content.glassEffect(.regular.interactive(), in: Capsule())
        } else {
            content.background(.ultraThinMaterial, in: Capsule())
                .overlay { Capsule().strokeBorder(.white.opacity(0.3), lineWidth: 0.5) }
        }
    }
}

private struct ExpandNetworkDiagramKey: EnvironmentKey {
    static let defaultValue: @MainActor @Sendable (ChatDiagramImage, String) -> Void = { _, _ in }
}

extension EnvironmentValues {
    var expandNetworkDiagram: @MainActor @Sendable (ChatDiagramImage, String) -> Void {
        get { self[ExpandNetworkDiagramKey.self] }
        set { self[ExpandNetworkDiagramKey.self] = newValue }
    }
}

@MainActor
final class NetworkDiagramPresentation: ObservableObject {
    @Published private(set) var image: ChatDiagramImage?
    @Published private(set) var title: String = ""
    func show(_ image: ChatDiagramImage, title: String = "") {
        self.image = image
        self.title = title
    }
    func close() {
        image = nil
        title = ""
    }
}

struct ChatDiagramExpansion: ViewModifier {
    @ObservedObject var presentation: NetworkDiagramPresentation

    func body(content: Content) -> some View {
        content
            .environment(\.expandNetworkDiagram, { image, title in presentation.show(image, title: title) })
            .allowsHitTesting(presentation.image == nil)
            .disabled(presentation.image != nil)
            .accessibilityHidden(presentation.image != nil)
            .overlay {
                if let image = presentation.image {
                    ExpandedNetworkDiagram(image: image, title: presentation.title, onClose: presentation.close)
                }
            }
    }
}

private struct ExpandedNetworkDiagram: View {
    let image: ChatDiagramImage
    let title: String
    let onClose: () -> Void
    @State private var saveError: String?

    var body: some View {
        GeometryReader { geometry in
            ZStack(alignment: .bottomTrailing) {
                Color.white
                if let rendered = NSImage(data: image.data) {
                    Image(nsImage: rendered)
                        .resizable()
                        .scaledToFit()
                        .frame(width: geometry.size.width, height: geometry.size.height)
                        .accessibilityLabel("ネットワーク構成図")
                } else {
                    DiagramSVGView(source: image.source, alternativeText: "ネットワーク構成図")
                        .frame(width: geometry.size.width, height: geometry.size.height)
                }
                VStack(alignment: .trailing, spacing: 8) {
                    if let saveError {
                        Text(saveError).foregroundStyle(.red).padding(10)
                            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8))
                    }
                    DiagramControls(expanded: true, onExpand: onClose, onSave: {
                        saveDiagram(image, title: title) { saveError = $0 }
                    })
                }.padding(24)
            }
        }
        .onExitCommand(perform: onClose)
    }
}

@MainActor
private func saveDiagram(
    _ image: ChatDiagramImage,
    title: String = "",
    onError: @escaping @MainActor (String?) -> Void
) {
    FilePanelPresenter.saveFile(
        defaultFilename: image.defaultFilename(title: title, fileExtension: "svg"),
        allowedContentTypes: [UTType(filenameExtension: "svg") ?? .xml]
    ) { url in
        do { try image.data.write(to: url, options: .atomic); onError(nil) }
        catch { onError("SVGを保存できません: \(error.localizedDescription)") }
    }
}

/// SVG is loaded as an image, keeping scripts and external resources disabled.
struct DiagramSVGView: NSViewRepresentable {
    let source: String
    var alternativeText = "ネットワーク構成図"

    func makeNSView(context: Context) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.defaultWebpagePreferences.allowsContentJavaScript = false
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.setValue(false, forKey: "drawsBackground")
        return view
    }
    func updateNSView(_ view: WKWebView, context: Context) {
        view.setAccessibilityLabel(alternativeText)
        guard context.coordinator.source != source || context.coordinator.alternativeText != alternativeText else { return }
        context.coordinator.source = source
        context.coordinator.alternativeText = alternativeText
        let escapedAlternativeText = alternativeText
            .replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "\"", with: "&quot;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
        // source is a validated base64 data URL and cannot contain HTML delimiters.
        view.loadHTMLString("""
        <!doctype html><html><head><meta name="viewport" content="width=device-width">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">
        <style>html,body{margin:0;width:100%;height:100%;overflow:auto;background:white}img{display:block;width:100%;height:100%;object-fit:contain}</style>
        </head><body><img alt="\(escapedAlternativeText)" src="\(source)"></body></html>
        """, baseURL: nil)
    }
    func makeCoordinator() -> Coordinator { Coordinator() }
    final class Coordinator {
        var source: String?
        var alternativeText: String?
    }
}
