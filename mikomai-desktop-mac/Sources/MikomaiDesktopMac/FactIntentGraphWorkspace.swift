import AppKit
import MikomaiBindings
import MikomaiDesktopCore
import SwiftUI

struct FactIntentGraphWorkspace: View {
    @ObservedObject var model: DesktopModel
    @ObservedObject private var store: FactIntentGraphStore

    @State private var visibleLayers: Set<FactGraphLayer> = Set(FactGraphLayer.allCases)
    @State private var searchQuery = ""
    @State private var selectedNodeID: String?
    @State private var dragBaseOffsets: [String: CGSize] = [:]
    @State private var activeDrag: (nodeID: String, translation: CGSize)?
    @State private var zoomScale: CGFloat = 1.0
    @State private var copiedPayload = false

    private let minZoom: CGFloat = 0.45
    private let maxZoom: CGFloat = 1.75

    init(model: DesktopModel) {
        self.model = model
        self._store = ObservedObject(wrappedValue: model.factIntentGraphStore)
    }

    private var graphModel: FactIntentGraphModel {
        guard let snapshot = store.snapshot else {
            return FactIntentGraphModel(
                nodes: [],
                edges: [],
                columns: FactGraphLayer.allCases.filter { visibleLayers.contains($0) }.enumerated().map { idx, layer in
                    FactGraphColumn(
                        layer: layer,
                        x: FactIntentGraphBuilder.canvasPadding + Double(idx) * (FactIntentGraphBuilder.nodeWidth + FactIntentGraphBuilder.columnSpacing),
                        width: FactIntentGraphBuilder.nodeWidth,
                        nodeCount: 0
                    )
                },
                canvasWidth: 1000,
                canvasHeight: 400
            )
        }
        return FactIntentGraphBuilder.build(
            snapshot: snapshot,
            visibleLayers: visibleLayers,
            searchQuery: searchQuery,
            includeInvalid: store.includeInvalid
        )
    }

    private func currentOffset(for nodeID: String) -> CGSize {
        let base = dragBaseOffsets[nodeID] ?? .zero
        if let active = activeDrag, active.nodeID == nodeID {
            return CGSize(
                width: base.width + active.translation.width,
                height: base.height + active.translation.height
            )
        }
        return base
    }

    private func nodePosition(_ node: FactGraphNode) -> CGPoint {
        let offset = currentOffset(for: node.id)
        return CGPoint(x: node.x + offset.width, y: node.y + offset.height)
    }

    var body: some View {
        let graph = graphModel
        let selectedNode = selectedNodeID.flatMap { graph.node(id: $0) }
        let connectedNodes = selectedNodeID.map { graph.connectedNodeIDs(for: $0) }
        let connectedEdges = selectedNodeID.map { graph.connectedEdgeIDs(for: $0) }

        VStack(spacing: 0) {
            toolbar(graph: graph)
            Divider()
            if !store.errorMessage.isEmpty {
                errorBanner(store.errorMessage)
            }
            HStack(spacing: 0) {
                ZStack(alignment: .bottomLeading) {
                    if graph.nodes.isEmpty {
                        emptyState
                    } else {
                        nodeCanvas(
                            graph: graph,
                            connectedNodes: connectedNodes,
                            connectedEdges: connectedEdges
                        )
                    }
                    edgeLegend
                        .padding(12)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(nsColor: .underPageBackgroundColor).opacity(0.45))

                if let selectedNode {
                    Divider()
                    nodeInspector(
                        node: selectedNode,
                        graph: graph
                    )
                    .frame(width: 328)
                    .background(Color(nsColor: .controlBackgroundColor).opacity(0.72))
                }
            }
        }
        .onAppear {
            syncCounts(graph)
            if store.snapshot == nil && !store.isLoading {
                store.refresh()
            }
        }
        .onChange(of: graph.nodes.count) { _ in
            syncCounts(graph)
        }
        .onChange(of: graph.edges.count) { _ in
            syncCounts(graph)
        }
    }

    private func syncCounts(_ graph: FactIntentGraphModel) {
        let nodes = graph.nodes.count
        let edges = graph.edges.count
        DispatchQueue.main.async {
            if store.displayedNodeCount != nodes {
                store.displayedNodeCount = nodes
            }
            if store.displayedEdgeCount != edges {
                store.displayedEdgeCount = edges
            }
        }
    }

    private func toolbar(graph: FactIntentGraphModel) -> some View {
        HStack(spacing: 8) {
            ForEach(FactGraphLayer.allCases) { layer in
                let isOn = visibleLayers.contains(layer)
                AccessibleButton(
                    "\(layer.displayName)を表示",
                    value: isOn ? "表示中" : "非表示"
                ) {
                    if isOn {
                        if visibleLayers.count > 1 {
                            visibleLayers.remove(layer)
                        }
                    } else {
                        visibleLayers.insert(layer)
                    }
                } label: {
                    Text(layer.shortLabel)
                        .font(.system(size: 11, weight: .semibold))
                        .padding(.horizontal, 9)
                        .frame(minHeight: 26)
                        .foregroundStyle(isOn ? layerColor(layer) : Color.secondary)
                        .background(
                            isOn ? layerColor(layer).opacity(0.16) : Color(nsColor: .textBackgroundColor).opacity(0.6),
                            in: Capsule()
                        )
                        .overlay(
                            Capsule().stroke(
                                isOn ? layerColor(layer).opacity(0.55) : Color(nsColor: .separatorColor).opacity(0.5),
                                lineWidth: 1
                            )
                        )
                        .contentShape(Capsule())
                }
                .accessibleButtonStyle(.plain)
                .accessibleButtonHoverHighlight(cornerRadius: 13)
                .help("\(layer.displayName)（\(layer.detailLabel)）の表示を切り替え")
            }

            Divider().frame(height: 18)

            CompactSearchField(
                text: $searchQuery,
                placeholder: "ID / タイトル / 機器で絞り込み",
                accessibilityLabel: "ノード検索"
            )
            .frame(minWidth: 150, maxWidth: 240, minHeight: 24)

            Spacer(minLength: 4)

            HStack(spacing: 6) {
                Slider(value: $zoomScale, in: minZoom...maxZoom)
                    .frame(width: 110)
                    .controlSize(.small)
                    .accessibilityLabel("表示倍率")
                    .help("スライダーでグラフを拡大・縮小")

                AccessibleButton("表示倍率を100%に戻す") {
                    zoomScale = 1.0
                } label: {
                    Text("\(Int((zoomScale * 100).rounded()))%")
                        .font(.system(size: 11, weight: .medium, design: .monospaced))
                        .frame(minWidth: 42, minHeight: 24)
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
                .accessibleButtonHoverHighlight(cornerRadius: 6)
                .help("100%にリセット")
            }

            AccessibleButton("配置リセット") {
                withAnimation(.easeInOut(duration: 0.18)) {
                    dragBaseOffsets = [:]
                    activeDrag = nil
                }
            } label: {
                Label("配置リセット", systemImage: "arrow.counterclockwise")
                    .font(.system(size: 12))
                    .padding(.horizontal, 8)
                    .frame(minHeight: 26)
                    .contentShape(Rectangle())
            }
            .accessibleButtonStyle(.plain)
            .accessibleButtonHoverHighlight(cornerRadius: 6)
            .help("ノードのドラッグ移動を初期配置に戻す")

            AccessibleButton("DBノードを更新") {
                store.refresh()
            } label: {
                HStack(spacing: 4) {
                    if store.isLoading {
                        ProgressView().controlSize(.small)
                    } else {
                        Image(systemName: "arrow.clockwise")
                    }
                    Text("更新")
                        .font(.system(size: 12, weight: .medium))
                }
                .padding(.horizontal, 10)
                .frame(minHeight: 26)
                .background(Color.accentColor.opacity(0.14), in: RoundedRectangle(cornerRadius: 6))
                .contentShape(Rectangle())
            }
            .accessibleButtonStyle(.plain)
            .accessibleButtonHoverHighlight(cornerRadius: 6)
            .help("SQLite DB から最新状態を再読み込み")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Color(nsColor: .controlBackgroundColor))
    }

    private func errorBanner(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.red)
            Text(message)
                .font(.system(size: 12))
                .foregroundStyle(.red)
                .textSelection(.enabled)
            Spacer()
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Color.red.opacity(0.08))
    }

    private var emptyState: some View {
        VStack(spacing: 12) {
            Image(systemName: "circle.hexagongrid")
                .font(.system(size: 40))
                .foregroundStyle(.secondary.opacity(0.6))
            Text(store.isLoading ? "DBノードを読み込み中…" : "表示できるノードがありません")
                .font(.system(size: 15, weight: .semibold))
            Text("SQLite DB に保存された Run・実行Intent・L0 Snapshot・L1/L2 Fact・L3 Episodic Card と参照線（fact_refs / run_id / result_fact_ids）をノード形式で可視化します。")
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 460)
            if !searchQuery.isEmpty {
                AccessibleButton("検索条件をクリア") {
                    searchQuery = ""
                } label: {
                    Text("検索条件をクリア")
                        .font(.system(size: 12, weight: .medium))
                        .padding(.horizontal, 12)
                        .frame(minHeight: 30)
                        .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
            } else {
                AccessibleButton("再読み込み") {
                    store.refresh()
                } label: {
                    Label("再読み込み", systemImage: "arrow.clockwise")
                        .font(.system(size: 12, weight: .medium))
                        .padding(.horizontal, 12)
                        .frame(minHeight: 30)
                        .background(Color.accentColor.opacity(0.14), in: RoundedRectangle(cornerRadius: 6))
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
            }
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func nodeCanvas(
        graph: FactIntentGraphModel,
        connectedNodes: Set<String>?,
        connectedEdges: Set<String>?
    ) -> some View {
        let scaledWidth = max(600, graph.canvasWidth * zoomScale)
        let scaledHeight = max(360, graph.canvasHeight * zoomScale)
        let nodeByID = Dictionary(uniqueKeysWithValues: graph.nodes.map { ($0.id, $0) })

        return ScrollView([.horizontal, .vertical]) {
            ZStack(alignment: .topLeading) {
                // Background subtle grid
                Canvas { context, size in
                    let step: CGFloat = 28
                    var path = Path()
                    var x: CGFloat = 0
                    while x <= size.width {
                        path.move(to: CGPoint(x: x, y: 0))
                        path.addLine(to: CGPoint(x: x, y: size.height))
                        x += step
                    }
                    var y: CGFloat = 0
                    while y <= size.height {
                        path.move(to: CGPoint(x: 0, y: y))
                        path.addLine(to: CGPoint(x: size.width, y: y))
                        y += step
                    }
                    context.stroke(path, with: .color(Color.secondary.opacity(0.08)), lineWidth: 0.75)
                }

                // Column headers
                ForEach(graph.columns) { column in
                    HStack(spacing: 6) {
                        Text(column.layer.displayName)
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(layerColor(column.layer))
                        Text("(\(column.nodeCount))")
                            .font(.system(size: 11, design: .monospaced))
                            .foregroundStyle(.secondary)
                        Spacer()
                        Text(column.layer.detailLabel)
                            .font(.system(size: 10))
                            .foregroundStyle(.tertiary)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .frame(width: column.width, height: 30)
                    .background(Color(nsColor: .controlBackgroundColor).opacity(0.85), in: RoundedRectangle(cornerRadius: 6))
                    .overlay(
                        RoundedRectangle(cornerRadius: 6)
                            .stroke(layerColor(column.layer).opacity(0.35), lineWidth: 1)
                    )
                    .offset(x: column.x, y: FactIntentGraphBuilder.canvasPadding)
                }

                // Reference edges (Bezier curves with arrowheads)
                Canvas { context, _ in
                    for edge in graph.edges {
                        guard let fromNode = nodeByID[edge.fromID],
                              let toNode = nodeByID[edge.toID] else { continue }
                        let fromPos = nodePosition(fromNode)
                        let toPos = nodePosition(toNode)

                        let fromCenterX = fromPos.x + fromNode.width / 2
                        let toCenterX = toPos.x + toNode.width / 2
                        let forward = toCenterX >= fromCenterX

                        let start = CGPoint(
                            x: forward ? fromPos.x + fromNode.width : fromPos.x,
                            y: fromPos.y + fromNode.height / 2
                        )
                        let end = CGPoint(
                            x: forward ? toPos.x : toPos.x + toNode.width,
                            y: toPos.y + toNode.height / 2
                        )

                        let dx = max(56, abs(end.x - start.x) * 0.45)
                        let ctrl1 = CGPoint(x: forward ? start.x + dx : start.x - dx, y: start.y)
                        let ctrl2 = CGPoint(x: forward ? end.x - dx : end.x + dx, y: end.y)

                        var curve = Path()
                        curve.move(to: start)
                        curve.addCurve(to: end, control1: ctrl1, control2: ctrl2)

                        let isHighlighted = connectedEdges?.contains(edge.id) ?? false
                        let isDimmed = (connectedEdges != nil) && !isHighlighted
                        let baseColor = edgeColor(edge.kind)
                        let strokeColor = isDimmed ? baseColor.opacity(0.14) : (isHighlighted ? baseColor : baseColor.opacity(0.68))
                        let lineWidth: CGFloat = isHighlighted ? 2.6 : 1.5
                        let dash: [CGFloat] = edge.kind.isDashed ? [5, 4] : []

                        context.stroke(
                            curve,
                            with: .color(strokeColor),
                            style: StrokeStyle(lineWidth: lineWidth, lineCap: .round, dash: dash)
                        )

                        // Arrowhead at target port
                        let tangent = CGPoint(x: end.x - ctrl2.x, y: end.y - ctrl2.y)
                        let angle = atan2(tangent.y, tangent.x)
                        let arrowLen: CGFloat = isHighlighted ? 9 : 7
                        var arrow = Path()
                        arrow.move(to: end)
                        arrow.addLine(to: CGPoint(
                            x: end.x - arrowLen * cos(angle - .pi / 6),
                            y: end.y - arrowLen * sin(angle - .pi / 6)
                        ))
                        arrow.addLine(to: CGPoint(
                            x: end.x - arrowLen * cos(angle + .pi / 6),
                            y: end.y - arrowLen * sin(angle + .pi / 6)
                        ))
                        arrow.closeSubpath()
                        context.fill(arrow, with: .color(strokeColor))

                        // Label pill at midpoint when highlighted
                        if isHighlighted {
                            let mid = cubicPoint(p0: start, p1: ctrl1, p2: ctrl2, p3: end, t: 0.5)
                            let text = Text(edge.label)
                                .font(.system(size: 10, weight: .semibold))
                                .foregroundColor(baseColor)
                            let resolved = context.resolve(text)
                            let textSize = resolved.measure(in: CGSize(width: 120, height: 24))
                            let pillRect = CGRect(
                                x: mid.x - textSize.width / 2 - 6,
                                y: mid.y - textSize.height / 2 - 2,
                                width: textSize.width + 12,
                                height: textSize.height + 4
                            )
                            context.fill(
                                Path(roundedRect: pillRect, cornerRadius: 5),
                                with: .color(Color(nsColor: .windowBackgroundColor).opacity(0.95))
                            )
                            context.stroke(
                                Path(roundedRect: pillRect, cornerRadius: 5),
                                with: .color(baseColor.opacity(0.6)),
                                lineWidth: 1
                            )
                            context.draw(resolved, at: mid, anchor: .center)
                        }
                    }
                }
                .allowsHitTesting(false)

                // Node cards
                ForEach(graph.nodes) { node in
                    let isSelected = selectedNodeID == node.id
                    let isDimmed = connectedNodes.map { !$0.contains(node.id) } ?? false
                    let pos = nodePosition(node)

                    nodeCard(node: node, isSelected: isSelected, isDimmed: isDimmed)
                        .position(x: pos.x + node.width / 2, y: pos.y + node.height / 2)
                }
            }
            .frame(width: graph.canvasWidth, height: graph.canvasHeight, alignment: .topLeading)
            .scaleEffect(zoomScale, anchor: .topLeading)
            .frame(width: scaledWidth, height: scaledHeight, alignment: .topLeading)
            .background(RightClickPanBridge())
        }
    }

    private func nodeCard(node: FactGraphNode, isSelected: Bool, isDimmed: Bool) -> some View {
        let accent = layerColor(node.layer)
        let borderColor: Color = isSelected ? accent : (node.stale ? .orange.opacity(0.75) : (!node.valid ? .red.opacity(0.6) : Color(nsColor: .separatorColor).opacity(0.7)))

        return VStack(spacing: 0) {
            // Draggable top header strip (separate from AccessibleButton so drag never conflicts with NSButton click handling)
            HStack(spacing: 5) {
                Text(node.layer.shortLabel)
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(accent)
                Text(node.rawID)
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Spacer(minLength: 2)
                statusBadge(node)
                Image(systemName: "line.3.horizontal")
                    .font(.system(size: 9))
                    .foregroundStyle(.tertiary)
            }
            .padding(.horizontal, 9)
            .frame(height: 24)
            .background(accent.opacity(isSelected ? 0.18 : 0.08))
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 2)
                    .onChanged { value in
                        activeDrag = (node.id, value.translation)
                    }
                    .onEnded { value in
                        let current = dragBaseOffsets[node.id] ?? .zero
                        dragBaseOffsets[node.id] = CGSize(
                            width: current.width + value.translation.width,
                            height: current.height + value.translation.height
                        )
                        activeDrag = nil
                    }
            )

            Divider()

            // Clickable node body (accessible & keyboard focusable)
            AccessibleButton(
                "\(node.layer.displayName) \(node.rawID) \(node.title)",
                value: isSelected ? "選択中" : "未選択",
                fillsWidth: true
            ) {
                selectedNodeID = isSelected ? nil : node.id
            } label: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(node.title)
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.primary)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                    Text(node.subtitle)
                        .font(.system(size: 10.5))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.tail)
                    Spacer(minLength: 0)
                    HStack(spacing: 4) {
                        ForEach(node.badges.prefix(3), id: \.self) { badge in
                            Text(badge)
                                .font(.system(size: 9.5, design: .monospaced))
                                .foregroundStyle(badge == "失効済" ? Color.red : Color.secondary)
                                .padding(.horizontal, 5)
                                .padding(.vertical, 1)
                                .background(
                                    (badge == "失効済" ? Color.red : Color.secondary).opacity(0.12),
                                    in: RoundedRectangle(cornerRadius: 3)
                                )
                                .lineLimit(1)
                        }
                        Spacer(minLength: 0)
                    }
                }
                .padding(.horizontal, 9)
                .padding(.vertical, 7)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .contentShape(Rectangle())
            }
            .accessibleButtonStyle(.plain)
            .help("クリックして参照関係と詳細を表示 / 上部バーをドラッグして移動 / 背景右ドラッグで画面移動")
        }
        .frame(width: node.width, height: node.height)
        .background(Color(nsColor: .textBackgroundColor))
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(borderColor, lineWidth: isSelected ? 2.2 : 1)
        )
        .shadow(color: .black.opacity(isSelected ? 0.18 : 0.06), radius: isSelected ? 8 : 3, y: 2)
        .opacity(isDimmed ? 0.35 : (node.valid ? 1.0 : 0.72))
    }

    private func statusBadge(_ node: FactGraphNode) -> some View {
        let color: Color
        if !node.valid {
            color = .red
        } else if node.stale {
            color = .orange
        } else if node.status == "failed" || node.status == "error" || node.status == "cancelled" {
            color = .red
        } else if node.status == "running" || node.status == "queued" || node.status == "waiting_approval" || node.status == "blocked_approval" {
            color = .yellow
        } else if node.status == "completed" || node.status == "succeeded" || node.status == "live" || node.status == "observed_data" {
            color = .green
        } else {
            color = .secondary
        }
        return Text(node.status)
            .font(.system(size: 9, weight: .medium, design: .monospaced))
            .foregroundStyle(color)
            .padding(.horizontal, 4)
            .padding(.vertical, 1)
            .background(color.opacity(0.14), in: RoundedRectangle(cornerRadius: 3))
            .lineLimit(1)
    }

    private var edgeLegend: some View {
        HStack(spacing: 10) {
            ForEach(FactGraphEdgeKind.allCases, id: \.self) { kind in
                HStack(spacing: 4) {
                    Rectangle()
                        .fill(edgeColor(kind))
                        .frame(width: 14, height: kind.isDashed ? 1.5 : 2)
                    Text(kind.label)
                        .font(.system(size: 10))
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8))
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(Color(nsColor: .separatorColor).opacity(0.5), lineWidth: 0.5)
        )
    }

    private func nodeInspector(node: FactGraphNode, graph: FactIntentGraphModel) -> some View {
        let outgoing = graph.outgoingEdges(for: node.id)
        let incoming = graph.incomingEdges(for: node.id)
        let accent = layerColor(node.layer)

        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 6) {
                        Text(node.layer.displayName)
                            .font(.system(size: 10, weight: .bold))
                            .foregroundStyle(accent)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(accent.opacity(0.15), in: Capsule())
                        statusBadge(node)
                    }
                    Text(node.title)
                        .font(.system(size: 13, weight: .semibold))
                        .textSelection(.enabled)
                    Text(node.rawID)
                        .font(.system(size: 11, design: .monospaced))
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                }
                Spacer()
                AccessibleButton("詳細パネルを閉じる") {
                    selectedNodeID = nil
                } label: {
                    Image(systemName: "xmark")
                        .frame(width: 26, height: 26)
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
                .accessibleButtonHoverHighlight(cornerRadius: 6)
            }
            .padding(12)

            Divider()

            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if !outgoing.isEmpty {
                        referenceSection(title: "参照先 (\(outgoing.count))", edges: outgoing, isOutgoing: true, graph: graph)
                    }
                    if !incoming.isEmpty {
                        referenceSection(title: "被参照 (\(incoming.count))", edges: incoming, isOutgoing: false, graph: graph)
                    }

                    VStack(alignment: .leading, spacing: 6) {
                        Text("メタデータ")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(.secondary)
                        VStack(spacing: 4) {
                            ForEach(node.metadata) { field in
                                HStack(alignment: .top, spacing: 8) {
                                    Text(field.key)
                                        .font(.system(size: 10.5, design: .monospaced))
                                        .foregroundStyle(.secondary)
                                        .frame(width: 104, alignment: .leading)
                                    Text(field.value)
                                        .font(.system(size: 10.5, design: .monospaced))
                                        .foregroundStyle(.primary)
                                        .textSelection(.enabled)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                }
                                .padding(.vertical, 2)
                            }
                        }
                        .padding(8)
                        .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                    }

                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text("ペイロード / 内容")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(.secondary)
                            Spacer()
                            AccessibleButton("ペイロードをコピー") {
                                let pb = NSPasteboard.general
                                pb.clearContents()
                                pb.setString(node.payloadText, forType: .string)
                                copiedPayload = true
                                DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
                                    copiedPayload = false
                                }
                            } label: {
                                Label(copiedPayload ? "コピー済" : "コピー", systemImage: copiedPayload ? "checkmark" : "doc.on.doc")
                                    .font(.system(size: 11))
                                    .padding(.horizontal, 6)
                                    .frame(minHeight: 24)
                                    .contentShape(Rectangle())
                            }
                            .accessibleButtonStyle(.plain)
                            .accessibleButtonHoverHighlight(cornerRadius: 5)
                        }
                        Text(node.payloadText.isEmpty ? "(空)" : node.payloadText)
                            .font(.system(size: 11, design: .monospaced))
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(8)
                            .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                    }
                }
                .padding(12)
            }
        }
    }

    private func referenceSection(
        title: String,
        edges: [FactGraphEdge],
        isOutgoing: Bool,
        graph: FactIntentGraphModel
    ) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(.secondary)
            ForEach(edges) { edge in
                let targetID = isOutgoing ? edge.toID : edge.fromID
                if let target = graph.node(id: targetID) {
                    AccessibleButton(
                        "\(edge.label) \(target.layer.shortLabel) \(target.rawID) を表示",
                        fillsWidth: true
                    ) {
                        selectedNodeID = target.id
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: isOutgoing ? "arrow.right" : "arrow.left")
                                .font(.system(size: 10, weight: .semibold))
                                .foregroundStyle(edgeColor(edge.kind))
                            VStack(alignment: .leading, spacing: 1) {
                                Text("\(edge.label) · \(target.layer.shortLabel) · \(target.rawID)")
                                    .font(.system(size: 10, weight: .medium, design: .monospaced))
                                    .foregroundStyle(.secondary)
                                    .lineLimit(1)
                                Text(target.title)
                                    .font(.system(size: 11.5))
                                    .foregroundStyle(.primary)
                                    .lineLimit(1)
                                    .truncationMode(.tail)
                            }
                            Spacer()
                        }
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                        .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                        .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                        .contentShape(Rectangle())
                    }
                    .accessibleButtonStyle(.plain)
                    .accessibleButtonHoverHighlight(cornerRadius: 6)
                }
            }
        }
    }

    private func layerColor(_ layer: FactGraphLayer) -> Color {
        switch layer {
        case .run: .indigo
        case .intent: .blue
        case .l0: .teal
        case .l1: .green
        case .l2: .orange
        case .l3: .purple
        }
    }

    private func edgeColor(_ kind: FactGraphEdgeKind) -> Color {
        switch kind {
        case .runToIntent: .indigo
        case .intentToFact: .blue
        case .factToCanonical: .teal
        case .factToFact: .orange
        case .cardToRun: .purple
        case .cardToFact: .pink
        }
    }

    private func cubicPoint(p0: CGPoint, p1: CGPoint, p2: CGPoint, p3: CGPoint, t: CGFloat) -> CGPoint {
        let u = 1 - t
        let tt = t * t
        let uu = u * u
        let uuu = uu * u
        let ttt = tt * t
        return CGPoint(
            x: uuu * p0.x + 3 * uu * t * p1.x + 3 * u * tt * p2.x + ttt * p3.x,
            y: uuu * p0.y + 3 * uu * t * p1.y + 3 * u * tt * p2.y + ttt * p3.y
        )
    }
}

private struct CompactSearchField: NSViewRepresentable {
    @Binding var text: String
    let placeholder: String
    let accessibilityLabel: String

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> NSTextField {
        let field = NSTextField()
        field.isEditable = true
        field.isSelectable = true
        field.isBezeled = true
        field.bezelStyle = .roundedBezel
        field.font = .systemFont(ofSize: 12)
        field.placeholderString = placeholder
        field.setAccessibilityLabel(accessibilityLabel)
        field.delegate = context.coordinator
        field.stringValue = text
        return field
    }

    func updateNSView(_ field: NSTextField, context: Context) {
        context.coordinator.parent = self
        if field.placeholderString != placeholder {
            field.placeholderString = placeholder
        }
        if field.accessibilityLabel() != accessibilityLabel {
            field.setAccessibilityLabel(accessibilityLabel)
        }
        if field.stringValue != text {
            field.stringValue = text
        }
    }

    final class Coordinator: NSObject, NSTextFieldDelegate {
        var parent: CompactSearchField
        init(_ parent: CompactSearchField) { self.parent = parent }

        func controlTextDidChange(_ obj: Notification) {
            guard let field = obj.object as? NSTextField else { return }
            parent.text = field.stringValue
        }
    }
}

/// Enables right-click drag panning on empty areas of the enclosing NSScrollView.
private struct RightClickPanBridge: NSViewRepresentable {
    func makeNSView(context: Context) -> PanBridgeView {
        PanBridgeView()
    }

    func updateNSView(_ nsView: PanBridgeView, context: Context) {}

    final class PanBridgeView: NSView {
        nonisolated(unsafe) private var monitor: Any?
        private var isPanning = false
        private var startScreenPoint: NSPoint = .zero
        private var startOrigin: NSPoint = .zero

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            removeMonitor()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(
                matching: [.rightMouseDown, .rightMouseDragged, .rightMouseUp]
            ) { [weak self] event in
                guard let self else { return event }
                return self.handle(event)
            }
        }

        deinit {
            if let monitor {
                NSEvent.removeMonitor(monitor)
            }
        }

        private func removeMonitor() {
            if let monitor {
                NSEvent.removeMonitor(monitor)
                self.monitor = nil
            }
            if isPanning {
                NSCursor.pop()
                isPanning = false
            }
        }

        private func enclosingScrollView() -> NSScrollView? {
            var current: NSView? = self
            while let view = current {
                if let scroll = view as? NSScrollView {
                    return scroll
                }
                current = view.superview
            }
            return nil
        }

        private func handle(_ event: NSEvent) -> NSEvent? {
            guard let win = window, event.window == win,
                  let scrollView = enclosingScrollView(),
                  let contentView = win.contentView else {
                return event
            }

            switch event.type {
            case .rightMouseDown:
                let pointInScroll = scrollView.convert(event.locationInWindow, from: nil)
                guard scrollView.bounds.contains(pointInScroll) else { return event }
                // Do not start canvas pan when right-clicking on a node card button.
                let pointInContent = contentView.convert(event.locationInWindow, from: nil)
                if let hit = contentView.hitTest(pointInContent), hit is NSButton {
                    return event
                }
                isPanning = true
                startScreenPoint = NSEvent.mouseLocation
                startOrigin = scrollView.contentView.bounds.origin
                NSCursor.closedHand.push()
                return nil

            case .rightMouseDragged:
                guard isPanning else { return event }
                let current = NSEvent.mouseLocation
                let dx = current.x - startScreenPoint.x
                let dy = current.y - startScreenPoint.y
                let clipView = scrollView.contentView
                let docBounds = scrollView.documentView?.bounds ?? clipView.bounds
                let isFlipped = clipView.isFlipped
                let newX = startOrigin.x - dx
                let newY = isFlipped ? (startOrigin.y + dy) : (startOrigin.y - dy)
                let maxX = max(0, docBounds.width - clipView.bounds.width)
                let maxY = max(0, docBounds.height - clipView.bounds.height)
                let clamped = NSPoint(
                    x: min(max(0, newX), maxX),
                    y: min(max(0, newY), maxY)
                )
                clipView.scroll(to: clamped)
                scrollView.reflectScrolledClipView(clipView)
                return nil

            case .rightMouseUp:
                guard isPanning else { return event }
                isPanning = false
                NSCursor.pop()
                return nil

            default:
                return event
            }
        }
    }
}
