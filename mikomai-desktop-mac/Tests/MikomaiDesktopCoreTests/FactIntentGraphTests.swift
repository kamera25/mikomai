import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

struct FactIntentGraphTests {
    private func sampleSnapshot() -> FactIntentGraphSnapshot {
        FactIntentGraphSnapshot(
            runs: [
                FactGraphRunRecord(
                    runId: "run-1",
                    sessionId: "sess-1",
                    userPrompt: "R1の経路とARPを確認して",
                    status: "completed",
                    stepCount: 2,
                    createdAt: "2026-12-30T10:00:00Z",
                    updatedAt: "2026-12-30T10:01:00Z"
                )
            ],
            intents: [
                FactGraphIntentRecord(
                    intentId: "int-1",
                    runId: "run-1",
                    lane: "session_io",
                    toolKind: "fetch_routing",
                    deviceId: "R1",
                    paramsJson: #"{"family":"both"}"#,
                    status: "succeeded",
                    resultFactIds: ["F-L1"],
                    errorSummary: nil,
                    createdAt: "2026-12-30T10:00:01Z",
                    finishedAt: "2026-12-30T10:00:03Z"
                )
            ],
            snapshots: [
                FactGraphSnapshotRecord(
                    snapshotId: "snap-1",
                    deviceId: "R1",
                    sourceKind: "routing",
                    status: "observed_data",
                    contentHash: "hash-1",
                    payloadJson: #"{"gateway":"192.0.2.1"}"#,
                    rawCommand: "show ip route",
                    observedAt: "2026-12-30T10:00:02Z",
                    ttlSec: 300,
                    valid: true
                ),
                FactGraphSnapshotRecord(
                    snapshotId: "snap-old",
                    deviceId: "R1",
                    sourceKind: "routing",
                    status: "observed_data",
                    contentHash: "hash-0",
                    payloadJson: #"{"gateway":"198.51.100.1"}"#,
                    rawCommand: "show ip route",
                    observedAt: "2026-12-30T09:50:00Z",
                    ttlSec: 300,
                    valid: false
                )
            ],
            facts: [
                FactGraphFactRecord(
                    factId: "F-L1",
                    tier: 1,
                    provenance: "deterministic",
                    factType: "routing_summary",
                    subjectId: "R1",
                    dedupKey: "default_route",
                    title: "[F-L1] R1 default route",
                    bodyJson: #"{"next_hop":"192.0.2.1"}"#,
                    anomalyFlags: [],
                    seenCount: 1,
                    firstSeenAt: "2026-12-30T10:00:03Z",
                    lastSeenAt: "2026-12-30T10:00:03Z",
                    valid: true,
                    stale: false
                ),
                FactGraphFactRecord(
                    factId: "F-L1-old",
                    tier: 1,
                    provenance: "deterministic",
                    factType: "routing_summary",
                    subjectId: "R1",
                    dedupKey: "default_route",
                    title: "[F-L1-old] R1 old default route",
                    bodyJson: #"{"next_hop":"198.51.100.1"}"#,
                    anomalyFlags: [],
                    seenCount: 1,
                    firstSeenAt: "2026-12-30T09:50:00Z",
                    lastSeenAt: "2026-12-30T09:50:00Z",
                    valid: false,
                    stale: false
                ),
                FactGraphFactRecord(
                    factId: "F-L2",
                    tier: 2,
                    provenance: "deterministic",
                    factType: "diagnosis",
                    subjectId: "R1",
                    dedupKey: "v6_missing",
                    title: "[F-L2] R1 IPv6 default missing",
                    bodyJson: #"{"severity":"warn"}"#,
                    anomalyFlags: ["ipv6_default_missing"],
                    seenCount: 1,
                    firstSeenAt: "2026-12-30T10:00:04Z",
                    lastSeenAt: "2026-12-30T10:00:04Z",
                    valid: true,
                    stale: true
                )
            ],
            factRefs: [
                FactGraphFactRefRecord(
                    parentFactId: "F-L1",
                    refKind: "canonical",
                    refId: "snap-1",
                    refHash: "hash-1"
                ),
                FactGraphFactRefRecord(
                    parentFactId: "F-L2",
                    refKind: "fact",
                    refId: "F-L1",
                    refHash: "hash-f1"
                )
            ],
            supersedesEdges: [
                FactGraphSupersedesRecord(
                    newFactId: "F-L1",
                    oldFactId: "F-L1-old",
                    createdAt: "2026-12-30T10:00:03Z"
                )
            ],
            episodicCards: [
                FactGraphEpisodicCardRecord(
                    cardId: "H-1",
                    runId: "run-1",
                    subjectEntities: ["R1"],
                    title: "[H-1] PAST_CHAT | R1",
                    summary: "R1 の IPv6 デフォルト経路が欠落",
                    createdAt: "2026-12-30T10:01:00Z"
                )
            ]
        )
    }

    @Test func projectsAllLayersAndReferenceEdges() {
        let model = FactIntentGraphBuilder.build(
            snapshot: sampleSnapshot(),
            includeInvalid: true
        )

        #expect(model.nodes.count == 8)
        #expect(model.edges.count == 7)

        let kinds = Set(model.edges.map(\.kind))
        #expect(kinds == Set(FactGraphEdgeKind.allCases))
        let oldL1 = model.node(id: FactIntentGraphBuilder.factNodeID("F-L1-old"))!
        #expect(oldL1.status == "superseded")
        #expect(oldL1.badges.contains("superseded"))

        // Verify column order follows Run -> Intent -> L1 -> L0 -> L2 -> L3
        // and X positions strictly increase left-to-right across all 6 layers.
        #expect(model.columns.map(\.layer) == [.run, .intent, .l1, .l0, .l2, .l3])
        let columnXs = model.columns.map(\.x)
        #expect(columnXs.count == 6)
        for index in 1..<columnXs.count {
            #expect(columnXs[index] > columnXs[index - 1])
        }

        // Verify two snapshots in the L0 column do not overlap vertically.
        let l0Nodes = model.nodes.filter { $0.layer == .l0 }.sorted { $0.y < $1.y }
        #expect(l0Nodes.count == 2)
        #expect(l0Nodes[1].y >= l0Nodes[0].y + l0Nodes[0].height)

        // Connected lookups for L1 node should link Intent, L0, L2, superseded old L1, and L3.
        let l1ID = FactIntentGraphBuilder.factNodeID("F-L1")
        let connectedNodes = model.connectedNodeIDs(for: l1ID)
        #expect(connectedNodes.contains(FactIntentGraphBuilder.intentNodeID("int-1")))
        #expect(connectedNodes.contains(FactIntentGraphBuilder.snapshotNodeID("snap-1")))
        #expect(connectedNodes.contains(FactIntentGraphBuilder.factNodeID("F-L1-old")))
        #expect(connectedNodes.contains(FactIntentGraphBuilder.factNodeID("F-L2")))
        #expect(connectedNodes.contains(FactIntentGraphBuilder.cardNodeID("H-1")))
        #expect(model.connectedEdgeIDs(for: l1ID).count == 5)
    }

    @Test func filtersInvalidAndStaleAndLayersAndSearch() {
        let activeOnly = FactIntentGraphBuilder.build(
            snapshot: sampleSnapshot(),
            includeInvalid: false
        )
        #expect(activeOnly.node(id: FactIntentGraphBuilder.snapshotNodeID("snap-old")) == nil)
        #expect(activeOnly.node(id: FactIntentGraphBuilder.factNodeID("F-L1-old")) == nil)
        #expect(activeOnly.node(id: FactIntentGraphBuilder.factNodeID("F-L2")) == nil)
        #expect(activeOnly.node(id: FactIntentGraphBuilder.factNodeID("F-L1")) != nil)

        let defaultModel = FactIntentGraphBuilder.build(snapshot: sampleSnapshot())
        #expect(defaultModel.node(id: FactIntentGraphBuilder.factNodeID("F-L1-old")) == nil)
        #expect(defaultModel.node(id: FactIntentGraphBuilder.factNodeID("F-L1")) != nil)

        let l1ToL3Only = FactIntentGraphBuilder.build(
            snapshot: sampleSnapshot(),
            visibleLayers: [.l1, .l2, .l3],
            includeInvalid: true
        )
        #expect(l1ToL3Only.columns.map(\.layer) == [.l1, .l2, .l3])
        #expect(l1ToL3Only.edges.allSatisfy { $0.kind == .factToFact || $0.kind == .supersedes || $0.kind == .cardToFact })

        let searched = FactIntentGraphBuilder.build(
            snapshot: sampleSnapshot(),
            searchQuery: "ipv6",
            includeInvalid: true
        )
        #expect(searched.node(id: FactIntentGraphBuilder.factNodeID("F-L2")) != nil)
        #expect(searched.node(id: FactIntentGraphBuilder.cardNodeID("H-1")) != nil)
        #expect(searched.node(id: FactIntentGraphBuilder.snapshotNodeID("snap-1")) == nil)
    }

    @Test func formatsObservedAtInTimeZoneAndComputesFactExpiration() {
        let jst = TimeZone(secondsFromGMT: 9 * 3600)!
        let now = FactIntentGraphBuilder.parseISO8601("2026-12-30T10:01:02Z")!
        let model = FactIntentGraphBuilder.build(
            snapshot: sampleSnapshot(),
            includeInvalid: true,
            timeZone: jst,
            now: now
        )

        let snap = model.node(id: FactIntentGraphBuilder.snapshotNodeID("snap-1"))!
        let snapObserved = snap.metadata.first { $0.key == "observed_at" }?.value ?? ""
        let snapExpires = snap.metadata.first { $0.key == "expires_at" }?.value ?? ""
        #expect(snapObserved.contains("2026-12-30 19:00:02"))
        #expect(snapExpires.contains("2026-12-30 19:05:02"))
        #expect(snapExpires.contains("残4m"))

        let l1 = model.node(id: FactIntentGraphBuilder.factNodeID("F-L1"))!
        let l1Expires = l1.metadata.first { $0.key == "expires_at" }?.value ?? ""
        #expect(l1Expires.contains("2026-12-30 19:05:02"))
        #expect(l1.badges.contains("残4m"))

        let l2 = model.node(id: FactIntentGraphBuilder.factNodeID("F-L2"))!
        let l2Expires = l2.metadata.first { $0.key == "expires_at" }?.value ?? ""
        #expect(l2Expires.contains("2026-12-30 19:05:02"))

        // Past `now` marks expiration as 失効済
        let lateNow = FactIntentGraphBuilder.parseISO8601("2026-12-30T10:10:00Z")!
        let expiredModel = FactIntentGraphBuilder.build(
            snapshot: sampleSnapshot(),
            timeZone: jst,
            now: lateNow
        )
        let expiredSnap = expiredModel.node(id: FactIntentGraphBuilder.snapshotNodeID("snap-1"))!
        let expiredExpires = expiredSnap.metadata.first { $0.key == "expires_at" }?.value ?? ""
        #expect(expiredExpires.contains("失効済"))
        #expect(expiredSnap.badges.contains("失効済"))
    }

    @Test func hidesLongTTLAndDeterministicBadgesOnNodes() {
        let jst = TimeZone(secondsFromGMT: 9 * 3600)!
        let now = FactIntentGraphBuilder.parseISO8601("2026-12-30T10:01:02Z")!
        let snapshot = FactIntentGraphSnapshot(
            runs: [],
            intents: [],
            snapshots: [
                FactGraphSnapshotRecord(
                    snapshotId: "snap-rag-1",
                    deviceId: "nw-docs",
                    sourceKind: "rag_document",
                    status: "observed_data",
                    contentHash: "hash-rag",
                    payloadJson: #"{"excerpt":"test"}"#,
                    rawCommand: "VLAN",
                    observedAt: "2026-12-30T10:00:00Z",
                    ttlSec: 315_360_000,
                    valid: true
                )
            ],
            facts: [
                FactGraphFactRecord(
                    factId: "F-RAG",
                    tier: 1,
                    provenance: "deterministic",
                    factType: "rag_reference",
                    subjectId: "nw-docs",
                    dedupKey: "rag-1",
                    title: "[F-RAG] doc",
                    bodyJson: #"{}"#,
                    anomalyFlags: [],
                    seenCount: 1,
                    firstSeenAt: "2026-12-30T10:00:00Z",
                    lastSeenAt: "2026-12-30T10:00:00Z",
                    valid: true,
                    stale: false
                ),
                FactGraphFactRecord(
                    factId: "F-LLM",
                    tier: 2,
                    provenance: "llm_inferred",
                    factType: "diagnosis",
                    subjectId: "R1",
                    dedupKey: "llm-1",
                    title: "[F-LLM] note",
                    bodyJson: #"{}"#,
                    anomalyFlags: [],
                    seenCount: 2,
                    firstSeenAt: "2026-12-30T10:00:00Z",
                    lastSeenAt: "2026-12-30T10:00:00Z",
                    valid: true,
                    stale: false
                )
            ],
            factRefs: [
                FactGraphFactRefRecord(
                    parentFactId: "F-RAG",
                    refKind: "canonical",
                    refId: "snap-rag-1",
                    refHash: "hash-rag"
                )
            ],
            supersedesEdges: [],
            episodicCards: []
        )

        let model = FactIntentGraphBuilder.build(
            snapshot: snapshot,
            timeZone: jst,
            now: now
        )

        let ragSnap = model.node(id: FactIntentGraphBuilder.snapshotNodeID("snap-rag-1"))!
        #expect(ragSnap.badges.allSatisfy { !$0.hasPrefix("ttl:") && !$0.hasPrefix("残") })

        let ragFact = model.node(id: FactIntentGraphBuilder.factNodeID("F-RAG"))!
        #expect(!ragFact.badges.contains("deterministic"))
        #expect(ragFact.badges.allSatisfy { !$0.hasPrefix("残") })
        #expect(ragFact.badges.contains("seen:1"))

        let llmFact = model.node(id: FactIntentGraphBuilder.factNodeID("F-LLM"))!
        #expect(llmFact.badges.contains("llm_inferred"))
        #expect(llmFact.badges.contains("seen:2"))
    }

    @Test func stripsLeadingBracketedIDFromSidebarFactTitle() {
        #expect(
            FactIntentGraphBuilder.displayTitleWithoutIDPrefix(
                "[F-104] R1 | routing(v4/v6) | 14件 | 1m ago",
                factID: "F-104"
            ) == "R1 | routing(v4/v6) | 14件 | 1m ago"
        )
        #expect(
            FactIntentGraphBuilder.displayTitleWithoutIDPrefix(
                "[fact-abc123] 198.51.100.1 | arp | 3件 | 0s ago",
                factID: "other-id"
            ) == "198.51.100.1 | arp | 3件 | 0s ago"
        )
        #expect(
            FactIntentGraphBuilder.displayTitleWithoutIDPrefix(
                "R1 | arp | 3件 | 0s ago",
                factID: "F-106"
            ) == "R1 | arp | 3件 | 0s ago"
        )
        #expect(
            FactIntentGraphBuilder.displayTitleWithoutIDPrefix(
                "[F-104]",
                factID: "F-104"
            ) == "[F-104]"
        )
        #expect(
            FactIntentGraphBuilder.displayTitleWithoutIDPrefix(
                "[note with space] R1 | arp | 3件",
                factID: "F-106"
            ) == "[note with space] R1 | arp | 3件"
        )
    }
}
