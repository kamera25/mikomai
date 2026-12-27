import Foundation
import AppKit
import UniformTypeIdentifiers
import MikomaiDesktopCore
import MikomaiBindings

extension DesktopModel {
    // MARK: - Streaming Chat Operations

    private struct PreparedChatSubmission {
        let sessionID: UUID
        let assistantID: UUID
        let userText: String
        let submissionText: String
        let resume: (taskID: String, saved: Bool)?
        let history: [HistoryEntry]
        let chatAttachments: [ChatAttachment]
        let documents: String
        let knowledge: String
        let modelPath: String
        let usesAppleModel: Bool
        let modelSettings: AppSettings
        let agentConnections: [SavedConnection]
        let showsAgentProgress: Bool
    }

    func send() {
        guard !isLoadingModel else { return }
        let prompt = ChatSubmissionPolicy.normalizedPrompt(draft)
        guard ChatSubmissionPolicy.shouldSubmit(
            prompt: prompt,
            attachmentCount: pendingAttachments.count,
            isWorking: isWorking
        ) else { return }
        if activeSessionID == nil || !sessions.contains(where: { $0.id == activeSessionID }) {
            createSession()
        }
        guard let id = activeSessionID else { return }
        chatQueue.enqueue(QueuedChatSubmission(sessionID: id, prompt: prompt, attachments: pendingAttachments))
        pendingAttachments = []
        attachmentError = ""
        draft = ""
        startNextQueuedSubmission()
    }

    func removeQueuedSubmission(_ id: UUID) { chatQueue.remove(id: id) }

    func startNextQueuedSubmission() {
        guard let submission = chatQueue.takeNext(isWorking: isWorking, validSessionIDs: Set(sessions.map(\.id))) else { return }
        submit(submission)
    }

    func submit(_ submission: QueuedChatSubmission) {
        guard let prepared = prepareChatSubmission(submission) else { return }
        guard let requestID = chatResponse.begin(sessionID: prepared.sessionID) else { return }
        let service = self.service

        if prepared.showsAgentProgress,
           let sIdx = sessionStore.sessions.firstIndex(where: { $0.id == prepared.sessionID }),
           let mIdx = sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == prepared.assistantID }) {
            sessionStore.sessions[sIdx].messages[mIdx].agentGoal = prepared.userText
            sessionStore.sessions[sIdx].messages[mIdx].agentProgress = [
                AgentProgressEntry(phase: "準備", nextAction: "実行環境を確認して計画を作成", detail: "Agentを起動しています")
            ]
        }

        Task.detached(priority: .userInitiated) { [weak self] in
            guard let self else { return }
            let ready = await self.ensureLocalModelLoadedIfNeeded(prepared: prepared, requestID: requestID, service: service)
            guard ready else { return }

            let finalAnswer = Self.askRustStreaming(
                prepared.submissionText,
                history: prepared.history,
                documents: prepared.documents,
                knowledge: prepared.knowledge,
                attachments: prepared.chatAttachments,
                connections: prepared.agentConnections,
                resume: prepared.resume,
                service: service,
                onTaskState: { state in
                    DispatchQueue.main.async {
                        self.chatWaitingDeviceDecision = state == "awaiting_user"
                    }
                },
                onTaskID: { taskID in
                    DispatchQueue.main.async {
                        self.activeRustTaskID = taskID
                        if self.chatResponse.isCancelling { try? service.cancel(taskId: taskID) }
                    }
                },
                onOperationPlan: { request in
                    DispatchQueue.main.async {
                        self.handleChatOperationPlan(
                            request,
                            requestID: requestID,
                            sessionID: prepared.sessionID,
                            assistantID: prepared.assistantID,
                            userText: prepared.userText
                        )
                    }
                },
                onTaskProposal: { proposal in
                    DispatchQueue.main.async {
                        guard self.chatResponse.acceptsChunk(for: requestID) else { return }
                        self.watchStore.pendingTaskProposal = proposal
                    }
                },
                onProgress: { progress in
                    DispatchQueue.main.async {
                        self.handleChatProgress(
                            progress,
                            requestID: requestID,
                            sessionID: prepared.sessionID,
                            assistantID: prepared.assistantID
                        )
                    }
                },
                onDebug: { json in
                    DispatchQueue.main.async { self.debugRecords.append(CoreDebugRecord(json: json)) }
                },
                onToolResult: { result in
                    DispatchQueue.main.async {
                        self.handleChatToolResult(
                            result,
                            sessionID: prepared.sessionID,
                            assistantID: prepared.assistantID
                        )
                    }
                }
            ) { chunk, _ in
                DispatchQueue.main.async {
                    self.handleChatChunk(
                        chunk,
                        requestID: requestID,
                        sessionID: prepared.sessionID,
                        assistantID: prepared.assistantID
                    )
                }
            }

            // Use the same FIFO main queue as callback delivery. This both
            // wakes AppKit and applies all reported events before finalization.
            await withCheckedContinuation { (completion: CheckedContinuation<Void, Never>) in
                DispatchQueue.main.async {
                    defer { completion.resume() }
                    self.finalizeChatResponse(
                        requestID: requestID,
                        sessionID: prepared.sessionID,
                        assistantID: prepared.assistantID,
                        finalAnswer: finalAnswer
                    )
                }
            }

            await self.agentTaskStore.refreshAfterChat()
        }
    }

    private func prepareChatSubmission(_ submission: QueuedChatSubmission) -> PreparedChatSubmission? {
        let id = submission.sessionID
        let prompt = submission.prompt
        let attachments = submission.attachments
        guard let index = sessionStore.sessions.firstIndex(where: { $0.id == id }) else { return nil }

        let recentHostCandidates = Self.recentHostCandidates(in: prompt)
        if !recentHostCandidates.isEmpty {
            let updated = HostSuggestionPolicy.updateRecentHosts(recentHostCandidates, current: settingsStore.settings.recentIps)
            if updated != settingsStore.settings.recentIps {
                settingsStore.settings.recentIps = updated
                settingsStore.saveSettings()
            }
        }

        let history = ChatHistoryPolicy.entries(
            messages: sessionStore.sessions[index].messages,
            turnLimit: settingsStore.settings.historyLimit
        ).map { HistoryEntry(role: $0.role == .user ? .user : .assistant, text: $0.text) }

        let chatAttachments = NativeAttachmentRecords.prepare(attachments)
        let attachedNames = attachments.map(\.name)
        let userText = prompt.isEmpty ? "添付ファイルを確認してください。" : prompt
        let resume: (taskID: String, saved: Bool)?
        if let taskID = pendingSavedAgentTaskIDs.removeValue(forKey: id) {
            resume = (taskID: taskID, saved: true)
        } else if let taskID = pendingAgentTaskIDs.removeValue(forKey: id) {
            resume = (taskID: taskID, saved: false)
        } else {
            resume = nil
        }
        let submissionText = userText

        let assistantMsg = ChatMessage(role: .assistant, text: "")
        let assistantID = assistantMsg.id
        sessionStore.sessions[index].messages.append(ChatMessage(role: .user, text: userText, attachments: attachedNames))
        if sessionStore.sessions[index].messages.count == 1 {
            sessionStore.sessions[index].title = String(userText.prefix(36))
        }
        sessionStore.sessions[index].messages.append(assistantMsg)
        sessionStore.sessions[index].updatedAt = Date()
        sessionStore.persist()

        let agentConnections = connectionStore.connections
        let dispatchMode: DispatchMode
        if resume != nil {
            dispatchMode = .agent
        } else {
            do {
                dispatchMode = try Self.dispatchMode(submissionText, connections: agentConnections, service: service)
            } catch {
                if let messageIndex = sessionStore.sessions[index].messages.firstIndex(where: { $0.id == assistantID }) {
                    sessionStore.sessions[index].messages[messageIndex].text = "実行方式の確認エラー: \(NativeModel.errorMessage(error))"
                    sessionStore.persist()
                }
                return nil
            }
        }

        let showsAgentProgress = dispatchMode == .agent && !GreetingPresentation.isGreeting(userText)
        return PreparedChatSubmission(
            sessionID: id,
            assistantID: assistantID,
            userText: userText,
            submissionText: submissionText,
            resume: resume,
            history: history,
            chatAttachments: chatAttachments,
            documents: (settingsStore.documentsDirectory as NSString).expandingTildeInPath,
            knowledge: (settingsStore.knowledgeDirectory as NSString).expandingTildeInPath,
            modelPath: (settingsStore.modelPath as NSString).expandingTildeInPath,
            usesAppleModel: settingsStore.isAppleModelSelected,
            modelSettings: settingsStore.settings,
            agentConnections: agentConnections,
            showsAgentProgress: showsAgentProgress
        )
    }

    private func ensureLocalModelLoadedIfNeeded(
        prepared: PreparedChatSubmission,
        requestID: UUID,
        service: any MikomaiServiceProtocol
    ) async -> Bool {
        let currentModel = try? NativeModel.status(service: service)
        if !prepared.usesAppleModel && (currentModel?.backend != .llamacpp || currentModel?.readiness == .notLoaded) && !prepared.modelPath.isEmpty {
            if prepared.showsAgentProgress {
                await MainActor.run {
                    guard self.chatResponse.acceptsChunk(for: requestID),
                          let sIdx = self.sessionStore.sessions.firstIndex(where: { $0.id == prepared.sessionID }),
                          let mIdx = self.sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == prepared.assistantID }) else { return }
                    self.sessionStore.sessions[sIdx].messages[mIdx].agentProgress?.append(
                        AgentProgressEntry(phase: "モデル準備", nextAction: "モデルを読み込んで調査を開始", detail: "ローカルモデルを読み込んでいます")
                    )
                }
            }
            do {
                _ = try await NativeModel.configure(
                    NativeModel.configuration(settings: prepared.modelSettings, loadPath: prepared.modelPath),
                    service: service,
                    onTaskID: { taskID in
                        DispatchQueue.main.async {
                            guard self.chatResponse.requestID == requestID else { return }
                            self.activeRustTaskID = taskID
                            if self.chatResponse.isCancelling { try? service.cancel(taskId: taskID) }
                        }
                    }
                )
            } catch {
                let errorMessage = NativeModel.errorMessage(error)
                await MainActor.run {
                    guard self.chatResponse.requestID == requestID else { return }
                    if let sIdx = self.sessionStore.sessions.firstIndex(where: { $0.id == prepared.sessionID }),
                       let mIdx = self.sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == prepared.assistantID }) {
                        self.sessionStore.sessions[sIdx].messages[mIdx].text = self.isCancelling ? "生成を停止しました。" : "モデル読み込みエラー: \(errorMessage)"
                        self.sessionStore.persist()
                    }
                    self.activeRustTaskID = nil
                    self.chatResponse.finish(requestID)
                    self.startNextQueuedSubmission()
                }
                return false
            }
            await MainActor.run {
                self.refreshModelStatus()
            }
        }

        return await MainActor.run {
            guard self.chatResponse.requestID == requestID else { return false }
            if self.isCancelling {
                if let sIdx = self.sessionStore.sessions.firstIndex(where: { $0.id == prepared.sessionID }),
                   let mIdx = self.sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == prepared.assistantID }) {
                    self.sessionStore.sessions[sIdx].messages[mIdx].text = "生成を停止しました。"
                    self.sessionStore.persist()
                }
                self.chatResponse.finish(requestID)
                self.startNextQueuedSubmission()
                return false
            }
            return true
        }
    }

    private func handleChatOperationPlan(
        _ request: ApprovalRequest,
        requestID: UUID,
        sessionID: UUID,
        assistantID: UUID,
        userText: String
    ) {
        guard chatResponse.acceptsChunk(for: requestID),
              let plan = NativeOperationPlan(request: request) else { return }
        if let sIdx = sessionStore.sessions.firstIndex(where: { $0.id == sessionID }),
           let mIdx = sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
            sessionStore.sessions[sIdx].messages[mIdx].agentGoal = userText
            sessionStore.sessions[sIdx].messages[mIdx].agentProgress =
                (sessionStore.sessions[sIdx].messages[mIdx].agentProgress ?? []) +
                [AgentProgressEntry(phase: "承認待ち", nextAction: "変更計画を確認して承認", detail: plan.rationale)]
            sessionStore.persist()
        }
        operationPlan = plan
        var args = request.args.objectFields
        if ["network_tftp_upload", "network_ftp_upload"].contains(plan.toolId), args["attachment_sha256"] != nil {
            let snapshot = args["deviceSnapshot"]?.objectFields ?? [:]
            let port = args["port"]?.foundationValue ?? (plan.toolId == "network_ftp_upload" ? 21 : 69)
            args["送信先"] = .text(value: "\(snapshot["host"]?.stringValue ?? ""):\(port)")
            args.removeValue(forKey: "local_path")
            args.removeValue(forKey: "attachment_sha256")
        }
        args.removeValue(forKey: "deviceSnapshot")
        operationProposal = plan.args.commands?.joined(separator: "\n")
            ?? String(decoding: (try? JSONSerialization.data(withJSONObject: args.mapValues(\.foundationValue), options: [.prettyPrinted, .sortedKeys])) ?? Data(), as: UTF8.self)
        operationPhase = "エージェント提案を確認中"
        operationLogs = []
    }

    private func handleChatProgress(
        _ progress: AgentProgress,
        requestID: UUID,
        sessionID: UUID,
        assistantID: UUID
    ) {
        guard chatResponse.acceptsChunk(for: requestID),
              let sIdx = sessionStore.sessions.firstIndex(where: { $0.id == sessionID }),
              let mIdx = sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }),
              sessionStore.sessions[sIdx].messages[mIdx].agentProgress != nil else { return }
        sessionStore.sessions[sIdx].messages[mIdx].agentProgress?.append(
            AgentProgressEntry(phase: progress.phase, nextAction: progress.nextAction, detail: progress.detail)
        )
    }

    private func handleChatToolResult(
        _ result: AgentToolResult,
        sessionID: UUID,
        assistantID: UUID
    ) {
        guard sessionStore.sessions.contains(where: { $0.id == sessionID }) else { return }
        var result = result
        result.sessionID = sessionID
        result.messageID = assistantID
        if result.isLocalProbe {
            if let sIdx = sessionStore.sessions.firstIndex(where: { $0.id == sessionID }),
               let mIdx = sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                sessionStore.sessions[sIdx].messages[mIdx].probeResults =
                    (sessionStore.sessions[sIdx].messages[mIdx].probeResults ?? []) + [result]
            }
            selectedExecutionMessageID = assistantID
        } else {
            recentToolResults.insert(result, at: 0)
            recentToolResults = Array(recentToolResults.prefix(8))
        }
    }

    private func handleChatChunk(
        _ chunk: String,
        requestID: UUID,
        sessionID: UUID,
        assistantID: UUID
    ) {
        guard chatResponse.acceptsChunk(for: requestID),
              let sIdx = sessionStore.sessions.firstIndex(where: { $0.id == sessionID }),
              let mIdx = sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) else { return }
        sessionStore.sessions[sIdx].messages[mIdx].text += chunk
        sessionStore.sessions[sIdx].updatedAt = Date()
    }

    private func finalizeChatResponse(
        requestID: UUID,
        sessionID: UUID,
        assistantID: UUID,
        finalAnswer: String
    ) {
        guard chatResponse.requestID == requestID else { return }
        defer {
            chatResponse.finish(requestID)
            startNextQueuedSubmission()
        }
        guard let sIdx = sessionStore.sessions.firstIndex(where: { $0.id == sessionID }),
              let mIdx = sessionStore.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) else {
            return
        }
        var displayAnswer = finalAnswer
        if !isCancelling, finalAnswer.hasPrefix("__MIKOMAI_CHOICE__"),
           let payload = finalAnswer.dropFirst("__MIKOMAI_CHOICE__".count).data(using: .utf8),
           let choice = try? JSONSerialization.jsonObject(with: payload) as? [String: Any],
           let taskID = choice["task_id"] as? String,
           let text = choice["text"] as? String {
            pendingAgentTaskIDs[sessionID] = taskID
            displayAnswer = text
            if let options = choice["question"] as? [String: Any],
               let values = options["options"] as? [String], !values.isEmpty {
                displayAnswer += "\n\n" + values.enumerated().map { "\($0.offset + 1). \($0.element)" }.joined(separator: "\n")
            }
        }
        if sessionStore.sessions[sIdx].messages[mIdx].agentProgress != nil {
            let phase: String
            let nextAction: String
            let detail: String
            if isCancelling {
                phase = "停止"; nextAction = "必要に応じて再開"; detail = "生成を停止しました"
            } else if finalAnswer.hasPrefix("エラー:") {
                phase = "失敗"; nextAction = "エラー内容と接続設定を確認"; detail = displayAnswer
            } else if pendingAgentTaskIDs[sessionID] != nil || displayAnswer.hasPrefix("### ❓ 確認要求") {
                phase = "確認待ち"; nextAction = "確認事項に回答"; detail = "追加の情報が必要です"
            } else if displayAnswer.hasPrefix("### ✅ 承認待ち") {
                phase = "承認待ち"; nextAction = "変更計画を確認して承認"; detail = "承認後に変更を実行できます"
            } else {
                phase = "完了"; nextAction = "回答と実行結果を確認"; detail = "調査結果を回答にまとめました"
            }
            sessionStore.sessions[sIdx].messages[mIdx].agentProgress?.append(
                AgentProgressEntry(phase: phase, nextAction: nextAction, detail: detail)
            )
        }
        // The FFI result is authoritative. Reporter status and queued
        // chunks must never remain in the saved final answer.
        sessionStore.sessions[sIdx].messages[mIdx].text = chatResponse.finalText(
            streamed: sessionStore.sessions[sIdx].messages[mIdx].text,
            answer: displayAnswer
        )
        sessionStore.sessions[sIdx].updatedAt = Date()
        sessionStore.persist()
    }

    static func recentHostCandidates(in text: String) -> [String] {
        let pattern = #"@([a-zA-Z0-9.-]+)|\b(?:\d{1,3}\.){3}\d{1,3}\b"#
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return [] }
        let range = NSRange(text.startIndex..., in: text)
        var seen = Set<String>()
        return regex.matches(in: text, range: range).compactMap { match in
            let capture = match.range(at: 1).location == NSNotFound ? match.range : match.range(at: 1)
            guard let swiftRange = Range(capture, in: text) else { return nil }
            let value = String(text[swiftRange])
            return seen.insert(value).inserted ? value : nil
        }
    }

    @discardableResult
    func attachFiles(at urls: [URL]) -> Bool {
        var loaded = pendingAttachments
        var totalBytes = loaded.filter { $0.imageData == nil && $0.fileData == nil }.reduce(0) { $0 + $1.byteCount }
        var anyAdded = false
        for url in urls {
            var isDir: ObjCBool = false
            if FileManager.default.fileExists(atPath: url.path, isDirectory: &isDir), isDir.boolValue {
                continue
            }
            guard !loaded.contains(where: { $0.name == url.lastPathComponent }) else { continue }
            let hasScope = url.startAccessingSecurityScopedResource()
            defer { if hasScope { url.stopAccessingSecurityScopedResource() } }
            do {
                let handle = try FileHandle(forReadingFrom: url)
                defer { try? handle.close() }
                let isImage = ImageAttachmentPolicy.isImage(name: url.lastPathComponent)
                let isDocument = DocumentAttachmentPolicy.isDocument(name: url.lastPathComponent)
                let limit = isImage ? ImageAttachmentPolicy.maxFileBytes : (isDocument ? DocumentAttachmentPolicy.maxFileBytes : TextAttachmentPolicy.maxFileBytes)
                let data = try handle.read(upToCount: limit + 1) ?? Data()
                let attachment: PendingAttachment
                if isImage {
                    attachment = try ImageAttachmentPolicy.prepare(
                        name: url.lastPathComponent,
                        data: data,
                        existing: loaded,
                        visionEnabled: settings.visionEnabled && !(settings.mmprojPath ?? "").isEmpty
                    )
                } else if isDocument {
                    attachment = try DocumentAttachmentPolicy.prepare(
                        name: url.lastPathComponent,
                        data: data,
                        existing: loaded
                    )
                } else {
                    attachment = try TextAttachmentPolicy.prepare(
                        name: url.lastPathComponent,
                        data: data,
                        existingNames: Set(loaded.map(\.name)),
                        currentTotalBytes: totalBytes
                    )
                    totalBytes += attachment.byteCount
                }
                loaded.append(attachment)
                anyAdded = true
            } catch {
                attachmentError = "\(url.lastPathComponent): \(error.localizedDescription)"
                pendingAttachments = loaded
                return false
            }
        }
        pendingAttachments = loaded
        if anyAdded {
            attachmentError = ""
        }
        return anyAdded
    }

    func selectAttachments() {
        let allowedTypes: [UTType] = [
            .pdf, .html,
            .plainText, .commaSeparatedText, .json, .yaml, .xml, .png, .jpeg,
            UTType(filenameExtension: "md") ?? .plainText,
            UTType(filenameExtension: "htm") ?? .html,
            UTType(filenameExtension: "log") ?? .plainText
        ]
        FilePanelPresenter.openFiles(allowedContentTypes: allowedTypes, allowsMultipleSelection: true) { [weak self] urls in
            self?.attachFiles(at: urls)
        }
    }

    func removeAttachment(_ id: UUID) { pendingAttachments.removeAll { $0.id == id } }

    func stop() {
        guard isWorking, !isCancelling else { return }
        chatResponse.cancel()
        if let taskID = activeRustTaskID { try? service.cancel(taskId: taskID) }
    }
}
