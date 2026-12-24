import Foundation
import MikomaiBindings

private func sessionUUID(_ value: String) throws -> UUID {
    guard let id = UUID(uuidString: value) else {
        throw AppError.Failure(code: .storage, retryable: false, userMessage: "保存された会話のIDが不正です。")
    }
    return id
}
extension ChatSessionState {
    var nativeRecord: SessionStateRecord {
        NativeSessions.makeRecord(sessions: sessions, activeSessionID: activeSessionID)
    }
    init(record: SessionStateRecord) throws {
        sessions = try record.sessions.map { session in
            let messages = try session.messages.map { record in
                var message = ChatMessage(id: try sessionUUID(record.id), role: record.role == .user ? .user : .assistant, text: record.text, attachments: record.attachments)
                message.agentGoal = record.agentGoal
                message.agentProgress = try record.agentProgress?.map { p in
                    var entry = AgentProgressEntry(phase: p.phase, nextAction: p.nextAction, detail: p.detail)
                    entry.id = try sessionUUID(p.id)
                    return entry
                }
                message.probeResults = try record.probeResults?.map { t in
                    var result = AgentToolResult(id: try sessionUUID(t.id), tool: t.tool, output: t.output, succeeded: t.succeeded,
                        command: t.command, sessionID: try t.sessionId.map(sessionUUID), messageID: try t.messageId.map(sessionUUID))
                    result.isHistorical = t.isHistorical
                    return result
                }
                if message.role == .assistant, message.probeResults == nil,
                   let legacy = ProbeResultPresentation.legacyResult(from: message.text, messageID: message.id) { message.probeResults = [legacy] }
                return message
            }
            return ChatSession(id: try sessionUUID(session.id), title: session.title, messages: messages, updatedAt: Date(timeIntervalSinceReferenceDate: session.updatedAt))
        }
        activeSessionID = try record.activeSessionId.map(sessionUUID)
    }
}
public enum NativeSessions {
    public static func load(service: any MikomaiServiceProtocol = desktopService) throws -> ChatSessionState? {
        guard case let .sessions(record) = try service.query(query: .loadSessions) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Session query returned a different result")
        }
        return try record.map { try ChatSessionState(record: $0) }
    }
    public static func save(_ state: ChatSessionState, service: any MikomaiServiceProtocol = desktopService) throws {
        try save(record: state.nativeRecord, service: service)
    }
    public static func save(sessions: [ChatSession], activeSessionID: UUID?, service: any MikomaiServiceProtocol = desktopService) throws {
        try save(record: makeRecord(sessions: sessions, activeSessionID: activeSessionID), service: service)
    }
    public static func makeRecord(sessions: [ChatSession], activeSessionID: UUID?) -> SessionStateRecord {
        SessionStateRecord(sessions: sessions.map { session in
            SessionRecord(id: session.id.uuidString, title: session.title, messages: session.messages.map { message in
                SessionMessageRecord(id: message.id.uuidString, role: message.role == .user ? .user : .assistant,
                    text: message.text, agentGoal: message.agentGoal, agentProgress: message.agentProgress?.map {
                        SessionProgressRecord(id: $0.id.uuidString, phase: $0.phase, nextAction: $0.nextAction, detail: $0.detail)
                    }, attachments: message.attachments, probeResults: message.probeResults?.map {
                        SessionToolRecord(id: $0.id.uuidString, tool: $0.tool, output: $0.output, succeeded: $0.succeeded,
                            command: $0.command, sessionId: $0.sessionID?.uuidString, messageId: $0.messageID?.uuidString, isHistorical: $0.isHistorical)
                    })
            }, updatedAt: session.updatedAt.timeIntervalSinceReferenceDate)
        }, activeSessionId: activeSessionID?.uuidString)
    }
    public static func save(record: SessionStateRecord, service: any MikomaiServiceProtocol = desktopService) throws {
        let taskId = try service.submit(command: .saveSessions(state: record))
        try NativeTaskCompletion.waitForStore(taskId: taskId, service: service)
    }
}
