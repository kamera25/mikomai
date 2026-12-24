import Combine
import Foundation
import MikomaiBindings
import MikomaiDesktopCore

@MainActor
final class SessionStore: ObservableObject {
    private let service: any MikomaiServiceProtocol
    @Published var sessions: [ChatSession] = []
    @Published var activeSessionID: UUID?
    var persistenceAvailable = true
    var onPersistenceError: (@MainActor (String) -> Void)?

    private var sessionsSaveTask: Task<Void, Never>?
    private var pendingSessionsRecord: SessionStateRecord?

    init(service: any MikomaiServiceProtocol = desktopService) {
        self.service = service
    }

    var activeSession: ChatSession? {
        sessions.first(where: { $0.id == activeSessionID })
    }

    func load() {
        do {
            if let state: ChatSessionState = try NativeSessions.load(service: service) {
                sessions = state.sessions
                activeSessionID = state.activeSessionID
            }
        } catch {
            persistenceAvailable = false
            onPersistenceError?("保存データを読み込めませんでした: \(error.localizedDescription)")
        }
        if sessions.isEmpty {
            _ = createSession()
        }
    }

    @discardableResult
    func createSession() -> ChatSession {
        let newSession = ChatSession(title: "新しい会話")
        sessions.insert(newSession, at: 0)
        activeSessionID = newSession.id
        persist()
        return newSession
    }

    @discardableResult
    func select(_ id: UUID) -> Bool {
        guard sessions.contains(where: { $0.id == id }) else { return false }
        if activeSessionID != id {
            activeSessionID = id
            persist()
        }
        return true
    }

    func deleteSession(_ id: UUID) {
        sessions.removeAll { $0.id == id }
        if activeSessionID == nil || !sessions.contains(where: { $0.id == activeSessionID }) {
            activeSessionID = sessions.first?.id
        }
        if sessions.isEmpty {
            let fallback = ChatSession(title: "新しい会話")
            sessions = [fallback]
            activeSessionID = fallback.id
        }
        persist()
    }

    func renameSession(_ id: UUID, title: String) {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              let index = sessions.firstIndex(where: { $0.id == id }),
              sessions[index].title != trimmed else { return }
        sessions[index].title = trimmed
        persist()
    }

    func persist() {
        guard persistenceAvailable else { return }
        pendingSessionsRecord = NativeSessions.makeRecord(sessions: sessions, activeSessionID: activeSessionID)
        guard sessionsSaveTask == nil else { return }
        let service = self.service
        sessionsSaveTask = Task.detached(priority: .utility) { [weak self] in
            while let self {
                let record = await MainActor.run { () -> SessionStateRecord? in
                    guard let next = self.pendingSessionsRecord else {
                        self.sessionsSaveTask = nil
                        return nil
                    }
                    self.pendingSessionsRecord = nil
                    return next
                }
                guard let record else { return }
                do {
                    try NativeSessions.save(record: record, service: service)
                } catch {
                    let message = error.localizedDescription
                    await MainActor.run {
                        self.onPersistenceError?("会話を保存できませんでした: \(message)")
                    }
                }
            }
        }
    }

    func flushSynchronously() {
        guard persistenceAvailable else { return }
        let record = pendingSessionsRecord ?? NativeSessions.makeRecord(sessions: sessions, activeSessionID: activeSessionID)
        pendingSessionsRecord = nil
        do {
            try NativeSessions.save(record: record, service: service)
        } catch {
            onPersistenceError?("会話を保存できませんでした: \(error.localizedDescription)")
        }
    }
}
