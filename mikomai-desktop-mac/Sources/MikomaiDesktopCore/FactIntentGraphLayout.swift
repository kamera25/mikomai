import Foundation
import MikomaiBindings

public enum FactGraphLayer: String, CaseIterable, Identifiable, Sendable, Hashable {
    case run
    case intent
    case l1
    case l0
    case l2
    case l3

    public var id: String { rawValue }

    public var shortLabel: String {
        switch self {
        case .run: "Run"
        case .intent: "Intent"
        case .l0: "L0"
        case .l1: "L1"
        case .l2: "L2"
        case .l3: "L3"
        }
    }

    public var displayName: String {
        switch self {
        case .run: "Run"
        case .intent: "Intent"
        case .l0: "L0 Snapshot"
        case .l1: "L1 Fact"
        case .l2: "L2 Fact"
        case .l3: "L3 Episodic"
        }
    }

    public var detailLabel: String {
        switch self {
        case .run: "実行Run"
        case .intent: "実行Intent"
        case .l0: "正規化観測"
        case .l1: "抽出Fact"
        case .l2: "複合/診断Fact"
        case .l3: "記憶カード"
        }
    }
}

public enum FactGraphEdgeKind: String, CaseIterable, Sendable, Hashable {
    case runToIntent
    case intentToFact
    case factToCanonical
    case factToFact
    case supersedes
    case cardToRun
    case cardToFact

    public var label: String {
        switch self {
        case .runToIntent: "実行"
        case .intentToFact: "生成Fact"
        case .factToCanonical: "L0参照"
        case .factToFact: "L1参照"
        case .supersedes: "置換"
        case .cardToRun: "元Run"
        case .cardToFact: "関連Fact"
        }
    }

    public var isDashed: Bool {
        switch self {
        case .factToCanonical, .supersedes, .cardToFact: true
        case .runToIntent, .intentToFact, .factToFact, .cardToRun: false
        }
    }
}

public struct FactGraphField: Identifiable, Equatable, Sendable {
    public let key: String
    public let value: String

    public var id: String { key }

    public init(key: String, value: String) {
        self.key = key
        self.value = value
    }
}

public struct FactGraphNode: Identifiable, Equatable, Sendable {
    public let id: String
    public let rawID: String
    public let layer: FactGraphLayer
    public let title: String
    public let subtitle: String
    public let status: String
    public let valid: Bool
    public let stale: Bool
    public let timestamp: String
    public let subjectOrDevice: String
    public let badges: [String]
    public let metadata: [FactGraphField]
    public let payloadText: String
    public var x: Double
    public var y: Double
    public let width: Double
    public let height: Double

    public init(
        id: String,
        rawID: String,
        layer: FactGraphLayer,
        title: String,
        subtitle: String,
        status: String,
        valid: Bool,
        stale: Bool,
        timestamp: String,
        subjectOrDevice: String,
        badges: [String],
        metadata: [FactGraphField],
        payloadText: String,
        x: Double = 0,
        y: Double = 0,
        width: Double = FactIntentGraphBuilder.nodeWidth,
        height: Double = FactIntentGraphBuilder.nodeHeight
    ) {
        self.id = id
        self.rawID = rawID
        self.layer = layer
        self.title = title
        self.subtitle = subtitle
        self.status = status
        self.valid = valid
        self.stale = stale
        self.timestamp = timestamp
        self.subjectOrDevice = subjectOrDevice
        self.badges = badges
        self.metadata = metadata
        self.payloadText = payloadText
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }
}

public struct FactGraphEdge: Identifiable, Equatable, Sendable {
    public let id: String
    public let fromID: String
    public let toID: String
    public let kind: FactGraphEdgeKind
    public let label: String
    public let refHash: String?

    public init(
        id: String,
        fromID: String,
        toID: String,
        kind: FactGraphEdgeKind,
        label: String? = nil,
        refHash: String? = nil
    ) {
        self.id = id
        self.fromID = fromID
        self.toID = toID
        self.kind = kind
        self.label = label ?? kind.label
        self.refHash = refHash
    }
}

public struct FactGraphColumn: Identifiable, Equatable, Sendable {
    public let layer: FactGraphLayer
    public let x: Double
    public let width: Double
    public let nodeCount: Int

    public var id: String { layer.id }

    public init(layer: FactGraphLayer, x: Double, width: Double, nodeCount: Int) {
        self.layer = layer
        self.x = x
        self.width = width
        self.nodeCount = nodeCount
    }
}

public struct FactIntentGraphModel: Equatable, Sendable {
    public let nodes: [FactGraphNode]
    public let edges: [FactGraphEdge]
    public let columns: [FactGraphColumn]
    public let canvasWidth: Double
    public let canvasHeight: Double

    public init(
        nodes: [FactGraphNode],
        edges: [FactGraphEdge],
        columns: [FactGraphColumn],
        canvasWidth: Double,
        canvasHeight: Double
    ) {
        self.nodes = nodes
        self.edges = edges
        self.columns = columns
        self.canvasWidth = canvasWidth
        self.canvasHeight = canvasHeight
    }

    public func node(id: String) -> FactGraphNode? {
        nodes.first { $0.id == id }
    }

    public func incomingEdges(for nodeID: String) -> [FactGraphEdge] {
        edges.filter { $0.toID == nodeID }
    }

    public func outgoingEdges(for nodeID: String) -> [FactGraphEdge] {
        edges.filter { $0.fromID == nodeID }
    }

    public func connectedNodeIDs(for nodeID: String) -> Set<String> {
        var result: Set<String> = [nodeID]
        for edge in edges {
            if edge.fromID == nodeID { result.insert(edge.toID) }
            if edge.toID == nodeID { result.insert(edge.fromID) }
        }
        return result
    }

    public func connectedEdgeIDs(for nodeID: String) -> Set<String> {
        Set(edges.filter { $0.fromID == nodeID || $0.toID == nodeID }.map(\.id))
    }
}

public enum FactIntentGraphBuilder {
    public static let nodeWidth: Double = 244
    public static let nodeHeight: Double = 104
    public static let columnSpacing: Double = 96
    public static let rowSpacing: Double = 34
    public static let canvasPadding: Double = 32
    public static let columnHeaderHeight: Double = 24

    public static func runNodeID(_ id: String) -> String { "run:\(id)" }
    public static func intentNodeID(_ id: String) -> String { "intent:\(id)" }
    public static func snapshotNodeID(_ id: String) -> String { "snap:\(id)" }
    public static func factNodeID(_ id: String) -> String { "fact:\(id)" }
    public static func cardNodeID(_ id: String) -> String { "card:\(id)" }

    public static func build(
        snapshot: FactIntentGraphSnapshot,
        visibleLayers: Set<FactGraphLayer> = Set(FactGraphLayer.allCases),
        searchQuery: String = "",
        includeInvalid: Bool = false,
        runFilterID: String? = nil,
        timeZone: TimeZone = .current,
        now: Date = Date()
    ) -> FactIntentGraphModel {
        let trimmedQuery = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let snapshotByID = Dictionary(snapshot.snapshots.map { ($0.snapshotId, $0) }, uniquingKeysWith: { first, _ in first })
        let factRefsByParent = Dictionary(grouping: snapshot.factRefs, by: \.parentFactId)
        let supersededFactIDs = Set(snapshot.supersedesEdges.map(\.oldFactId))

        // Index intents by run for derived L3 -> Fact lineage edges.
        var factIDsByRun: [String: Set<String>] = [:]
        var intentsByRun: [String: Set<String>] = [:]
        for intent in snapshot.intents {
            intentsByRun[intent.runId, default: []].insert(intent.intentId)
            for fid in intent.resultFactIds {
                factIDsByRun[intent.runId, default: []].insert(fid)
            }
        }

        // Pre-compute run scope if a specific runFilterID is requested.
        let allowedRuns: Set<String>?
        let allowedIntents: Set<String>?
        let allowedFacts: Set<String>?
        let allowedSnapshots: Set<String>?
        let allowedCards: Set<String>?
        if let runFilterID, !runFilterID.isEmpty {
            let runIntents = intentsByRun[runFilterID] ?? []
            var runFacts = factIDsByRun[runFilterID] ?? []
            // Include L1 facts referenced by L2 facts in this run.
            var factRefExpand = true
            while factRefExpand {
                factRefExpand = false
                for ref in snapshot.factRefs where runFacts.contains(ref.parentFactId) && ref.refKind == "fact" {
                    if runFacts.insert(ref.refId).inserted {
                        factRefExpand = true
                    }
                }
            }
            var runSnaps: Set<String> = []
            for ref in snapshot.factRefs where runFacts.contains(ref.parentFactId) && ref.refKind == "canonical" {
                runSnaps.insert(ref.refId)
            }
            let runCards = Set(snapshot.episodicCards.filter { $0.runId == runFilterID }.map(\.cardId))
            allowedRuns = [runFilterID]
            allowedIntents = runIntents
            allowedFacts = runFacts
            allowedSnapshots = runSnaps
            allowedCards = runCards
        } else {
            allowedRuns = nil
            allowedIntents = nil
            allowedFacts = nil
            allowedSnapshots = nil
            allowedCards = nil
        }

        var nodesByLayer: [FactGraphLayer: [FactGraphNode]] = [:]
        for layer in FactGraphLayer.allCases {
            nodesByLayer[layer] = []
        }

        if visibleLayers.contains(.run) {
            for run in snapshot.runs {
                if let allowedRuns, !allowedRuns.contains(run.runId) { continue }
                let node = makeRunNode(run, timeZone: timeZone)
                if matchesSearch(node, query: trimmedQuery) {
                    nodesByLayer[.run, default: []].append(node)
                }
            }
        }

        if visibleLayers.contains(.intent) {
            for intent in snapshot.intents {
                if let allowedIntents, !allowedIntents.contains(intent.intentId) { continue }
                let node = makeIntentNode(intent, timeZone: timeZone)
                if matchesSearch(node, query: trimmedQuery) {
                    nodesByLayer[.intent, default: []].append(node)
                }
            }
        }

        if visibleLayers.contains(.l0) {
            for snap in snapshot.snapshots {
                if !includeInvalid && !snap.valid { continue }
                if let allowedSnapshots, !allowedSnapshots.contains(snap.snapshotId) { continue }
                let node = makeSnapshotNode(snap, timeZone: timeZone, now: now)
                if matchesSearch(node, query: trimmedQuery) {
                    nodesByLayer[.l0, default: []].append(node)
                }
            }
        }

        var seenActiveFactKeys: Set<String> = []
        for fact in snapshot.facts {
            let isSuperseded = supersededFactIDs.contains(fact.factId)
            if !includeInvalid {
                if !fact.valid || fact.stale || isSuperseded { continue }
                let dedupGroupKey = "\(fact.factType)\u{0}\(fact.subjectId)\u{0}\(fact.dedupKey)"
                if !seenActiveFactKeys.insert(dedupGroupKey).inserted { continue }
            }
            if let allowedFacts, !allowedFacts.contains(fact.factId) { continue }
            let layer: FactGraphLayer = fact.tier == 2 ? .l2 : .l1
            guard visibleLayers.contains(layer) else { continue }
            let expiresAt = earliestExpirationDate(
                forFactID: fact.factId,
                snapshotByID: snapshotByID,
                factRefsByParent: factRefsByParent
            )
            let node = makeFactNode(
                fact,
                layer: layer,
                isSuperseded: isSuperseded,
                expiresAt: expiresAt,
                timeZone: timeZone,
                now: now
            )
            if matchesSearch(node, query: trimmedQuery) {
                nodesByLayer[layer, default: []].append(node)
            }
        }

        if visibleLayers.contains(.l3) {
            for card in snapshot.episodicCards {
                if let allowedCards, !allowedCards.contains(card.cardId) { continue }
                let node = makeCardNode(card, timeZone: timeZone)
                if matchesSearch(node, query: trimmedQuery) {
                    nodesByLayer[.l3, default: []].append(node)
                }
            }
        }

        // Lay out columns left-to-right for all visible layers.
        let orderedActiveLayers = FactGraphLayer.allCases.filter { visibleLayers.contains($0) }
        var laidOutNodes: [FactGraphNode] = []
        var columns: [FactGraphColumn] = []
        var maxColumnHeight: Double = 0

        for (colIndex, layer) in orderedActiveLayers.enumerated() {
            let colX = canvasPadding + Double(colIndex) * (nodeWidth + columnSpacing)
            let rawNodes = nodesByLayer[layer] ?? []
            columns.append(FactGraphColumn(layer: layer, x: colX, width: nodeWidth, nodeCount: rawNodes.count))
            for (rowIndex, var node) in rawNodes.enumerated() {
                node.x = colX
                node.y = canvasPadding + columnHeaderHeight + Double(rowIndex) * (nodeHeight + rowSpacing)
                laidOutNodes.append(node)
                maxColumnHeight = max(maxColumnHeight, node.y + node.height)
            }
        }

        let visibleNodeIDs = Set(laidOutNodes.map(\.id))
        var edges: [FactGraphEdge] = []
        var seenEdgeIDs: Set<String> = []

        func appendEdge(_ edge: FactGraphEdge) {
            guard visibleNodeIDs.contains(edge.fromID),
                  visibleNodeIDs.contains(edge.toID),
                  edge.fromID != edge.toID,
                  seenEdgeIDs.insert(edge.id).inserted else {
                return
            }
            edges.append(edge)
        }

        // 1. Run -> Intent
        for intent in snapshot.intents {
            let fromID = runNodeID(intent.runId)
            let toID = intentNodeID(intent.intentId)
            appendEdge(FactGraphEdge(
                id: "run-intent:\(intent.runId)->\(intent.intentId)",
                fromID: fromID,
                toID: toID,
                kind: .runToIntent
            ))

            // 2. Intent -> Fact
            for factID in intent.resultFactIds {
                appendEdge(FactGraphEdge(
                    id: "intent-fact:\(intent.intentId)->\(factID)",
                    fromID: toID,
                    toID: factNodeID(factID),
                    kind: .intentToFact
                ))
            }
        }

        // 3. Fact -> Canonical (L0) & 4. Fact -> Fact (L1)
        for ref in snapshot.factRefs {
            let fromID = factNodeID(ref.parentFactId)
            if ref.refKind == "canonical" {
                appendEdge(FactGraphEdge(
                    id: "fact-canon:\(ref.parentFactId)->\(ref.refId)",
                    fromID: fromID,
                    toID: snapshotNodeID(ref.refId),
                    kind: .factToCanonical,
                    refHash: ref.refHash
                ))
            } else {
                appendEdge(FactGraphEdge(
                    id: "fact-fact:\(ref.parentFactId)->\(ref.refId)",
                    fromID: fromID,
                    toID: factNodeID(ref.refId),
                    kind: .factToFact,
                    refHash: ref.refHash
                ))
            }
        }

        // 4b. Supersedes (new Fact -> old Fact)
        for sup in snapshot.supersedesEdges {
            appendEdge(FactGraphEdge(
                id: "supersedes:\(sup.newFactId)->\(sup.oldFactId)",
                fromID: factNodeID(sup.newFactId),
                toID: factNodeID(sup.oldFactId),
                kind: .supersedes
            ))
        }

        // 5. L3 Card -> Run & 6. L3 Card -> Fact (derived via shared run_id)
        for card in snapshot.episodicCards {
            let fromID = cardNodeID(card.cardId)
            appendEdge(FactGraphEdge(
                id: "card-run:\(card.cardId)->\(card.runId)",
                fromID: fromID,
                toID: runNodeID(card.runId),
                kind: .cardToRun
            ))
            for factID in (factIDsByRun[card.runId] ?? []).sorted() {
                appendEdge(FactGraphEdge(
                    id: "card-fact:\(card.cardId)->\(factID)",
                    fromID: fromID,
                    toID: factNodeID(factID),
                    kind: .cardToFact
                ))
            }
        }

        let colCount = max(1, orderedActiveLayers.count)
        let canvasWidth = canvasPadding * 2 + Double(colCount) * nodeWidth + Double(max(0, colCount - 1)) * columnSpacing
        let canvasHeight = max(360, maxColumnHeight + canvasPadding)

        return FactIntentGraphModel(
            nodes: laidOutNodes,
            edges: edges,
            columns: columns,
            canvasWidth: canvasWidth,
            canvasHeight: canvasHeight
        )
    }

    private static func matchesSearch(_ node: FactGraphNode, query: String) -> Bool {
        guard !query.isEmpty else { return true }
        if node.rawID.lowercased().contains(query) { return true }
        if node.title.lowercased().contains(query) { return true }
        if node.subtitle.lowercased().contains(query) { return true }
        if node.subjectOrDevice.lowercased().contains(query) { return true }
        if node.status.lowercased().contains(query) { return true }
        if node.payloadText.lowercased().contains(query) { return true }
        return false
    }

    private static func makeRunNode(_ run: FactGraphRunRecord, timeZone: TimeZone) -> FactGraphNode {
        let badges = ["steps:\(run.stepCount)"]
        let metadata = [
            FactGraphField(key: "run_id", value: run.runId),
            FactGraphField(key: "session_id", value: run.sessionId),
            FactGraphField(key: "status", value: run.status),
            FactGraphField(key: "step_count", value: String(run.stepCount)),
            FactGraphField(key: "created_at", value: formatLocalTimestamp(run.createdAt, timeZone: timeZone)),
            FactGraphField(key: "updated_at", value: formatLocalTimestamp(run.updatedAt, timeZone: timeZone)),
        ]
        return FactGraphNode(
            id: runNodeID(run.runId),
            rawID: run.runId,
            layer: .run,
            title: run.userPrompt.isEmpty ? run.runId : run.userPrompt,
            subtitle: "session: \(run.sessionId)",
            status: run.status,
            valid: true,
            stale: false,
            timestamp: formatLocalTimestamp(run.updatedAt, timeZone: timeZone),
            subjectOrDevice: run.sessionId,
            badges: badges,
            metadata: metadata,
            payloadText: run.userPrompt
        )
    }

    private static func makeIntentNode(_ intent: FactGraphIntentRecord, timeZone: TimeZone) -> FactGraphNode {
        var badges = [intent.lane]
        if !intent.resultFactIds.isEmpty {
            badges.append("facts:\(intent.resultFactIds.count)")
        }
        var metadata = [
            FactGraphField(key: "intent_id", value: intent.intentId),
            FactGraphField(key: "run_id", value: intent.runId),
            FactGraphField(key: "lane", value: intent.lane),
            FactGraphField(key: "tool_kind", value: intent.toolKind),
            FactGraphField(key: "device_id", value: intent.deviceId ?? "-"),
            FactGraphField(key: "status", value: intent.status),
            FactGraphField(key: "created_at", value: formatLocalTimestamp(intent.createdAt, timeZone: timeZone)),
            FactGraphField(key: "finished_at", value: intent.finishedAt.map { formatLocalTimestamp($0, timeZone: timeZone) } ?? "-"),
        ]
        if let err = intent.errorSummary, !err.isEmpty {
            metadata.append(FactGraphField(key: "error_summary", value: err))
        }
        if !intent.resultFactIds.isEmpty {
            metadata.append(FactGraphField(key: "result_fact_ids", value: intent.resultFactIds.joined(separator: ", ")))
        }
        let payload = prettyJSON(intent.paramsJson)
        return FactGraphNode(
            id: intentNodeID(intent.intentId),
            rawID: intent.intentId,
            layer: .intent,
            title: intent.toolKind,
            subtitle: intent.deviceId.map { "device: \($0)" } ?? "lane: \(intent.lane)",
            status: intent.status,
            valid: true,
            stale: false,
            timestamp: formatLocalTimestamp(intent.finishedAt ?? intent.createdAt, timeZone: timeZone),
            subjectOrDevice: intent.deviceId ?? intent.lane,
            badges: badges,
            metadata: metadata,
            payloadText: payload
        )
    }

    /// TTLs at or above 1 year (365 days) are treated as effectively non-expiring in node cards.
    public static let longTTLThresholdSec: Int64 = 365 * 24 * 60 * 60

    private static func makeSnapshotNode(_ snap: FactGraphSnapshotRecord, timeZone: TimeZone, now: Date) -> FactGraphNode {
        let hasLongTTL = snap.ttlSec >= longTTLThresholdSec
        var badges: [String] = hasLongTTL ? [] : ["ttl:\(snap.ttlSec)s"]
        let observedLocal = formatLocalTimestamp(snap.observedAt, timeZone: timeZone)
        let expiresValue: String
        if let observedDate = parseISO8601(snap.observedAt) {
            let expiresDate = observedDate.addingTimeInterval(Double(snap.ttlSec))
            let formatted = formatExpiration(expiresAt: expiresDate, now: now, timeZone: timeZone)
            expiresValue = "\(formatted.formatted) (\(formatted.badge))"
            if !hasLongTTL {
                badges.append(formatted.badge)
            }
        } else {
            expiresValue = "-"
        }
        if !snap.valid { badges.append("invalid") }
        let metadata = [
            FactGraphField(key: "snapshot_id", value: snap.snapshotId),
            FactGraphField(key: "device_id", value: snap.deviceId ?? "-"),
            FactGraphField(key: "source_kind", value: snap.sourceKind),
            FactGraphField(key: "status", value: snap.status),
            FactGraphField(key: "content_hash", value: snap.contentHash),
            FactGraphField(key: "raw_command", value: snap.rawCommand ?? "-"),
            FactGraphField(key: "observed_at", value: observedLocal),
            FactGraphField(key: "ttl_sec", value: String(snap.ttlSec)),
            FactGraphField(key: "expires_at", value: expiresValue),
            FactGraphField(key: "valid", value: snap.valid ? "true" : "false"),
        ]
        return FactGraphNode(
            id: snapshotNodeID(snap.snapshotId),
            rawID: snap.snapshotId,
            layer: .l0,
            title: snap.sourceKind,
            subtitle: snap.deviceId.map { "device: \($0)" } ?? "global",
            status: snap.status,
            valid: snap.valid,
            stale: false,
            timestamp: observedLocal,
            subjectOrDevice: snap.deviceId ?? "global",
            badges: badges,
            metadata: metadata,
            payloadText: prettyJSON(snap.payloadJson)
        )
    }

    private static func makeFactNode(
        _ fact: FactGraphFactRecord,
        layer: FactGraphLayer,
        isSuperseded: Bool,
        expiresAt: Date?,
        timeZone: TimeZone,
        now: Date
    ) -> FactGraphNode {
        var badges: [String] = []
        if !fact.provenance.isEmpty && fact.provenance != "deterministic" {
            badges.append(fact.provenance)
        }
        badges.append("seen:\(fact.seenCount)")
        let expiresValue: String
        if let expiresAt {
            let formatted = formatExpiration(expiresAt: expiresAt, now: now, timeZone: timeZone)
            expiresValue = "\(formatted.formatted) (\(formatted.badge))"
            let isLongTTL = expiresAt.timeIntervalSince(now) >= Double(longTTLThresholdSec)
            if fact.valid && !fact.stale && !isLongTTL {
                badges.append(formatted.badge)
            }
        } else {
            expiresValue = "-"
        }
        if isSuperseded && !fact.valid {
            badges.append("superseded")
        } else if !fact.valid {
            badges.append("invalid")
        }
        if fact.stale { badges.append("stale") }
        if !fact.anomalyFlags.isEmpty {
            badges.append("anomaly:\(fact.anomalyFlags.count)")
        }
        let firstSeenLocal = formatLocalTimestamp(fact.firstSeenAt, timeZone: timeZone)
        let lastSeenLocal = formatLocalTimestamp(fact.lastSeenAt, timeZone: timeZone)
        var metadata = [
            FactGraphField(key: "fact_id", value: fact.factId),
            FactGraphField(key: "tier", value: "L\(fact.tier)"),
            FactGraphField(key: "provenance", value: fact.provenance),
            FactGraphField(key: "fact_type", value: fact.factType),
            FactGraphField(key: "subject_id", value: fact.subjectId),
            FactGraphField(key: "dedup_key", value: fact.dedupKey),
            FactGraphField(key: "seen_count", value: String(fact.seenCount)),
            FactGraphField(key: "first_seen_at", value: firstSeenLocal),
            FactGraphField(key: "last_seen_at", value: lastSeenLocal),
            FactGraphField(key: "expires_at", value: expiresValue),
            FactGraphField(key: "valid", value: fact.valid ? "true" : "false"),
            FactGraphField(key: "stale", value: fact.stale ? "true" : "false"),
            FactGraphField(key: "superseded", value: isSuperseded ? "true" : "false"),
        ]
        if !fact.anomalyFlags.isEmpty {
            metadata.append(FactGraphField(key: "anomaly_flags", value: fact.anomalyFlags.joined(separator: ", ")))
        }
        let status: String
        if isSuperseded && !fact.valid {
            status = "superseded"
        } else if !fact.valid {
            status = "invalid"
        } else if fact.stale {
            status = "stale"
        } else {
            status = "live"
        }
        return FactGraphNode(
            id: factNodeID(fact.factId),
            rawID: fact.factId,
            layer: layer,
            title: fact.title,
            subtitle: "\(fact.factType) · \(fact.subjectId)",
            status: status,
            valid: fact.valid,
            stale: fact.stale,
            timestamp: lastSeenLocal,
            subjectOrDevice: fact.subjectId,
            badges: badges,
            metadata: metadata,
            payloadText: prettyJSON(fact.bodyJson)
        )
    }

    private static func makeCardNode(_ card: FactGraphEpisodicCardRecord, timeZone: TimeZone) -> FactGraphNode {
        let subjects = card.subjectEntities.joined(separator: ", ")
        let createdLocal = formatLocalTimestamp(card.createdAt, timeZone: timeZone)
        let metadata = [
            FactGraphField(key: "card_id", value: card.cardId),
            FactGraphField(key: "run_id", value: card.runId),
            FactGraphField(key: "subject_entities", value: subjects.isEmpty ? "-" : subjects),
            FactGraphField(key: "created_at", value: createdLocal),
        ]
        return FactGraphNode(
            id: cardNodeID(card.cardId),
            rawID: card.cardId,
            layer: .l3,
            title: card.title,
            subtitle: subjects.isEmpty ? "run: \(card.runId)" : subjects,
            status: "episodic",
            valid: true,
            stale: false,
            timestamp: createdLocal,
            subjectOrDevice: subjects.isEmpty ? card.runId : subjects,
            badges: ["hint_only"],
            metadata: metadata,
            payloadText: card.summary
        )
    }

    private static func earliestExpirationDate(
        forFactID factID: String,
        snapshotByID: [String: FactGraphSnapshotRecord],
        factRefsByParent: [String: [FactGraphFactRefRecord]],
        visited: Set<String> = []
    ) -> Date? {
        if visited.contains(factID) { return nil }
        var nextVisited = visited
        nextVisited.insert(factID)

        var earliest: Date?
        for ref in factRefsByParent[factID] ?? [] {
            let candidate: Date?
            if ref.refKind == "canonical" {
                if let snap = snapshotByID[ref.refId],
                   let observed = parseISO8601(snap.observedAt) {
                    candidate = observed.addingTimeInterval(Double(snap.ttlSec))
                } else {
                    candidate = nil
                }
            } else {
                candidate = earliestExpirationDate(
                    forFactID: ref.refId,
                    snapshotByID: snapshotByID,
                    factRefsByParent: factRefsByParent,
                    visited: nextVisited
                )
            }
            if let candidate {
                if let current = earliest {
                    earliest = min(current, candidate)
                } else {
                    earliest = candidate
                }
            }
        }
        return earliest
    }

    public static func parseISO8601(_ raw: String) -> Date? {
        let fractional = ISO8601DateFormatter()
        fractional.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = fractional.date(from: raw) {
            return date
        }
        let standard = ISO8601DateFormatter()
        standard.formatOptions = [.withInternetDateTime]
        return standard.date(from: raw)
    }

    public static func displayTitleWithoutIDPrefix(_ title: String, factID: String? = nil) -> String {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        if let factID = factID?.trimmingCharacters(in: .whitespacesAndNewlines),
           !factID.isEmpty {
            let prefix = "[\(factID)]"
            if trimmed.hasPrefix(prefix) {
                let remainder = trimmed.dropFirst(prefix.count).trimmingCharacters(in: .whitespacesAndNewlines)
                return remainder.isEmpty ? trimmed : remainder
            }
        }
        guard trimmed.hasPrefix("["),
              let closeIndex = trimmed.firstIndex(of: "]") else {
            return trimmed
        }
        let inner = trimmed[trimmed.index(after: trimmed.startIndex)..<closeIndex]
        guard !inner.isEmpty,
              !inner.contains(where: { $0.isWhitespace }) else {
            return trimmed
        }
        let remainder = trimmed[trimmed.index(after: closeIndex)...].trimmingCharacters(in: .whitespacesAndNewlines)
        return remainder.isEmpty ? trimmed : remainder
    }

    public static func formatLocalTimestamp(_ raw: String, timeZone: TimeZone = .current) -> String {
        guard let date = parseISO8601(raw) else { return raw }
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = timeZone
        formatter.dateFormat = "yyyy-MM-dd HH:mm:ss zzz"
        return formatter.string(from: date)
    }

    public static func formatExpiration(
        expiresAt: Date,
        now: Date = Date(),
        timeZone: TimeZone = .current
    ) -> (formatted: String, badge: String, isExpired: Bool) {
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = timeZone
        formatter.dateFormat = "yyyy-MM-dd HH:mm:ss zzz"
        let formatted = formatter.string(from: expiresAt)

        let remaining = expiresAt.timeIntervalSince(now)
        if remaining <= 0 {
            return (formatted, "失効済", true)
        }
        let totalSec = Int(remaining.rounded(.down))
        let days = totalSec / 86_400
        let hours = (totalSec % 86_400) / 3_600
        let minutes = (totalSec % 3_600) / 60
        let seconds = totalSec % 60
        let badge: String
        if days > 0 {
            badge = "残\(days)d\(hours)h"
        } else if hours > 0 {
            badge = "残\(hours)h\(minutes)m"
        } else if minutes > 0 {
            badge = "残\(minutes)m"
        } else {
            badge = "残\(seconds)s"
        }
        return (formatted, badge, false)
    }

    private static func prettyJSON(_ raw: String) -> String {
        guard let data = raw.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data),
              let formatted = try? JSONSerialization.data(
                  withJSONObject: object,
                  options: [.prettyPrinted, .sortedKeys]
              ),
              let text = String(data: formatted, encoding: .utf8) else {
            return raw
        }
        return text
    }
}
