import Foundation
import Testing
import MikomaiBindings
@testable import MikomaiDesktopCore

@Suite
struct AgentTaskPresentationTests {
    private func history(_ payloads: [AgentHistoryPayload]) -> AgentHistory {
        AgentHistory(summary: AgentTaskSummary(taskId: "task", startedAt: "", goal: "fallback", lastEventAt: "", eventCount: UInt64(payloads.count), status: .completed, registeredWatchId: nil, registeredWatchName: nil),
            initialPrompt: "最初の依頼", events: payloads.map { AgentHistoryEvent(timestamp: nil, payload: $0) }, deterministicSteps: [], canRegisterTask: false)
    }
    @Test func nativeAgentTaskPreservesRegisteredWatchMetadata() {
        let unregistered = NativeAgentTask(record: AgentTaskSummary(
            taskId: "task-1", startedAt: "", goal: "CPU確認", lastEventAt: "", eventCount: 2, status: .completed,
            registeredWatchId: nil, registeredWatchName: nil
        ))
        #expect(!unregistered.isTaskRegistered)
        let registered = NativeAgentTask(record: AgentTaskSummary(
            taskId: "task-2", startedAt: "", goal: "CPU確認", lastEventAt: "", eventCount: 2, status: .completed,
            registeredWatchId: "watch-123", registeredWatchName: "定期CPU確認"
        ))
        #expect(registered.isTaskRegistered)
        #expect(registered.registeredWatchId == "watch-123")
        #expect(registered.registeredWatchName == "定期CPU確認")
    }
    @Test func typedPayloadsKeepLabelsIconsAndMeasuredOutput() {
        let record = history([
            .started(goal: nil), .goalSet(goal: "F220のVLAN設定方法を教えて"),
            .decision(actionType: "OBSERVE", objective: "F220のVLAN設定を検索", reasons: ["NW-DBを検索する必要がある"], parameters: .object(fields: ["large": .unsigned(value: UInt64.max)])),
            .action(tool: "query_nw_db", target: "DB", parameters: .object(fields: ["query": .text(value: "vlan")])),
            .result(tool: "query_nw_db", success: true, error: nil, output: "vlan database", data: .null),
            .result(tool: "netmiko", success: false, error: "ConnectionFailed", output: "ConnectionFailed", data: .null),
            .observation(output: "CPU usage: 91%", data: .null),
            .state(status: .running, statusLabel: "Running", progress: AgentProgress(phase: "計画", nextAction: "観測結果から次の操作を選択", detail: "目的と収集済みの情報を確認しています"), data: .null),
            .approval(message: "提案を確認してください"), .finished(answer: "調査完了", error: nil),
            .other(name: "custom_extension_event", detail: "カスタムログメッセージ", data: .null)
        ])
        let items = AgentTaskHistoryPresentation.items(from: record)
        #expect(items.count == 11)
        #expect(items[0].detail == "fallback")
        #expect(items[1].title == "目標設定")
        #expect(items[2].title == "判断: OBSERVE" && items[2].detail.contains("NW-DB"))
        #expect(items[2].detail.contains("18446744073709551615"))
        #expect(items[3].title == "実行: query_nw_db" && items[3].detail.contains("DB"))
        #expect(items[4].title == "成功: query_nw_db" && items[4].detail == "vlan database" && items[4].icon == .completed)
        #expect(items[5].title.contains("失敗") && items[5].detail == "ConnectionFailed" && items[5].icon == .failed)
        #expect(items[6].detail == "CPU usage: 91%" && items[6].icon == .observation)
        #expect(items[7].title == "状態 (計画)" && items[7].detail.contains("次: 観測結果から次の操作を選択") && items[7].icon == .running)
        #expect(items[8].icon == .awaitingApproval)
        #expect(items[9].title == "完了" && items[9].detail == "調査完了")
        #expect(items[10].title == "custom_extension_event" && items[10].detail == "カスタムログメッセージ")
    }
    @Test func typedStatesFinishedFailuresAndDiagnosticFallbacksRemainReadable() {
        let statuses: [AgentTaskStatus] = [.pending, .running, .awaitingApproval, .awaitingInput, .completed, .failed, .unknown]
        let icons: [AgentTaskHistoryIcon] = [.pending, .running, .awaitingApproval, .awaitingInput, .completed, .failed, .unknown]
        for (status, icon) in zip(statuses, icons) { #expect(AgentTaskHistoryIcon(status: status) == icon) }
        let record = history([.finished(answer: nil, error: "agent failed"), .observation(output: nil, data: .object(fields: ["actual": .text(value: "measured")])),
            .other(name: "extension", detail: nil, data: .boolean(value: false))])
        let items = AgentTaskHistoryPresentation.items(from: record)
        #expect(items[0].title == "失敗" && items[0].detail == "agent failed")
        #expect(items[1].detail.contains("measured"))
        #expect(items[2].detail == "false")
        #expect(AgentTaskHistoryPresentation.items(from: history([])).isEmpty)
    }

    @Test func dateLabelsAndDayBoundariesUseTheCalendarTimezone() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "Asia/Tokyo"))
        let locale = Locale(identifier: "ja_JP")
        let now = try #require(AgentTaskHistoryPresentation.parseTimestamp("2026-10-01T15:00:00Z"))
        let thisYear = try #require(AgentTaskHistoryPresentation.parseTimestamp("2026-10-01T15:04:05.123Z"))
        let lastYear = try #require(AgentTaskHistoryPresentation.parseTimestamp("2025-10-01T15:04:05Z"))

        #expect(AgentTaskHistoryPresentation.timeLabel(thisYear, calendar: calendar, locale: locale) == "00:04")
        #expect(AgentTaskHistoryPresentation.dateLabel(thisYear, now: now, calendar: calendar, locale: locale) == "10月2日")
        #expect(AgentTaskHistoryPresentation.dateLabel(lastYear, now: now, calendar: calendar, locale: locale) == "2025年10月2日")

        let yearEndNow = try #require(AgentTaskHistoryPresentation.parseTimestamp("2026-12-31T15:00:00Z"))
        #expect(AgentTaskHistoryPresentation.dateLabel(thisYear, now: yearEndNow, calendar: calendar, locale: locale) == "2026年10月2日")

        let midnightBefore = try #require(AgentTaskHistoryPresentation.parseTimestamp("2026-10-01T14:59:00Z"))
        let midnightAfter = try #require(AgentTaskHistoryPresentation.parseTimestamp("2026-10-01T15:00:00Z"))
        let items = [
            AgentTaskHistoryItem(id: 0, eventType: "state_updated", timestamp: midnightBefore, icon: .pending, title: "状態", detail: "pending"),
            AgentTaskHistoryItem(id: 1, eventType: "state_updated", timestamp: nil, icon: .unknown, title: "状態", detail: "unknown"),
            AgentTaskHistoryItem(id: 2, eventType: "state_updated", timestamp: midnightAfter, icon: .running, title: "状態", detail: "running"),
            AgentTaskHistoryItem(id: 3, eventType: "state_updated", timestamp: midnightBefore, icon: .pending, title: "状態", detail: "pending")
        ]
        #expect(AgentTaskHistoryPresentation.startsNewDay(at: 0, in: items, calendar: calendar))
        #expect(!AgentTaskHistoryPresentation.startsNewDay(at: 1, in: items, calendar: calendar))
        #expect(AgentTaskHistoryPresentation.startsNewDay(at: 2, in: items, calendar: calendar))
        #expect(AgentTaskHistoryPresentation.startsNewDay(at: 3, in: items, calendar: calendar))
    }

    @Test func typedHistoryKeepsFractionalAndInvalidTimes() {
        var record = history([.started(goal: nil), .finished(answer: "回答", error: nil)])
        record.events[0].timestamp = "not-a-date"
        record.events[1].timestamp = "2026-10-01T15:04:05.123Z"
        let items = AgentTaskHistoryPresentation.items(from: record)
        #expect(items[0].timestamp == nil)
        #expect(items[1].timestamp != nil)
    }

    @Test func groupsAgentSummariesByLocalUpdateDayWithoutReordering() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "Asia/Tokyo"))
        let tasks = [
            NativeAgentTask(taskId: "newer", goal: "newer", status: .running, startedAt: "", lastEventAt: "2026-10-02T02:30:00Z", eventCount: 2),
            NativeAgentTask(taskId: "same-day", goal: "same day", status: .pending, startedAt: "", lastEventAt: "2026-10-01T15:04:05.123Z", eventCount: 1),
            NativeAgentTask(taskId: "previous-day", goal: "previous day", status: .completed, startedAt: "", lastEventAt: "2026-10-01T14:59:00Z", eventCount: 4),
            NativeAgentTask(taskId: "bad-date", goal: "bad date", status: .unknown, startedAt: "", lastEventAt: "not-a-date", eventCount: 0)
        ]

        let groups = AgentTaskHistoryPresentation.taskDateGroups(tasks, calendar: calendar)

        #expect(groups.count == 3)
        #expect(groups[0].tasks.map(\.id) == ["newer", "same-day"])
        #expect(groups[1].tasks.map(\.id) == ["previous-day"])
        #expect(groups[2].date == nil)
        #expect(groups[2].tasks.map(\.id) == ["bad-date"])
        let time = try #require(AgentTaskHistoryPresentation.parseTimestamp(tasks[0].lastEventAt))
        #expect(AgentTaskHistoryPresentation.timeLabel(time, calendar: calendar, locale: Locale(identifier: "ja_JP")) == "11:30")
        #expect(AgentTaskHistoryPresentation.taskUpdateTimeLabel(tasks[0].lastEventAt, calendar: calendar, locale: Locale(identifier: "ja_JP")) == "11:30")
        #expect(AgentTaskHistoryPresentation.taskUpdateTimeLabel("not-a-date", calendar: calendar, locale: Locale(identifier: "ja_JP")) == "時刻不明")
        #expect(AgentTaskHistoryPresentation.dateLabel(try #require(groups[0].date), now: time, calendar: calendar, locale: Locale(identifier: "ja_JP")) == "10月2日")
    }

    @Test func replacesPortableArtifactsAndEmbeddedDataURIsWithReadableLabels() {
        let svgPayload = "data:image/svg+xml;base64,PD94bWwgdmVyc2lvbj0iMS4wIiBlbmNvZGluZz0iVVRGLTgiPz4KPHN2Zz48L3N2Zz4="
        let record = history([
            .observation(output: "__PORTABLE_ARTIFACT__![Network Diagram](\(svgPayload))", data: .null),
            .result(tool: "self_network_nwdiag", success: true, error: nil, output: "![NW図](\(svgPayload))", data: .null),
            .finished(answer: "図を生成しました。\n\n![Network Diagram](\(svgPayload))", error: nil),
            .observation(output: nil, data: .object(fields: ["content": .text(value: "__PORTABLE_ARTIFACT__![社内LAN](data:image/png;base64,iVBORw0KGgo=)")])),
            .observation(output: "![](data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=)", data: .null),
            .observation(output: "添付: data:application/pdf;base64,JVBERi0=", data: .null),
            .observation(output: "raw: data:image/jpeg;base64,AA==", data: .null),
            .observation(output: "説明文に data:image/png と data:application/pdf を含みます。", data: .null),
            .observation(output: "生データ: data:application/octet-stream;base64,AAAA", data: .null)
        ])

        let items = AgentTaskHistoryPresentation.items(from: record)
        #expect(items[0].detail == "[NW図（SVG画像データを省略）]")
        #expect(items[1].detail == "[NW図（SVG画像データを省略）]")
        #expect(items[2].detail == "図を生成しました。\n\n[NW図（SVG画像データを省略）]")
        #expect(items[3].detail.contains("[社内LAN（PNG画像データを省略）]"))
        #expect(!items[3].detail.contains("iVBORw0KGgo="))
        #expect(!items[3].detail.contains("__PORTABLE_ARTIFACT__"))
        #expect(items[4].detail == "[SVG画像データを省略]")
        #expect(items[5].detail == "添付: [PDFデータを省略]")
        #expect(items[6].detail == "raw: [JPEG画像データを省略]")
        #expect(items[7].detail == "説明文に data:image/png と data:application/pdf を含みます。")
        #expect(items[8].detail == "生データ: [埋め込みデータを省略]")
    }
}

@Suite struct AgentProgressTests {
    @Test func progressTransportIsSeparateFromAnswerAndPersistsAcrossReload() throws {
        let entry = AgentProgressEntry(phase: "実行", nextAction: "結果を確認", detail: "get_state · sw1")
        var message = ChatMessage(role: .assistant, text: "診断完了")
        message.agentGoal = "sw1を診断"
        message.agentProgress = [entry]
        let restored = try JSONDecoder().decode(ChatMessage.self, from: JSONEncoder().encode(message))
        #expect(restored == message)
        #expect(restored.text == "診断完了")
        #expect(restored.agentProgress?.first?.detail == "get_state · sw1")
    }

    @Test func legacyMessagesRemainReadableWithoutProgress() throws {
        let message = try JSONDecoder().decode(ChatMessage.self, from: Data(#"{"role":"assistant","text":"以前の回答"}"#.utf8))
        #expect(message.agentProgress == nil)
        #expect(message.text == "以前の回答")
    }
}
