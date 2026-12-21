import Foundation
import AppKit
import UniformTypeIdentifiers
import MikomaiDesktopCore
import MikomaiBindings

extension DesktopModel {
    // MARK: - Streaming Chat Operations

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
        let id = submission.sessionID
        let prompt = submission.prompt
        let attachments = submission.attachments
        guard let index = sessions.firstIndex(where: { $0.id == id }) else { return }
        let recentHostCandidates = Self.recentHostCandidates(in: prompt)
        if !recentHostCandidates.isEmpty {
            let updated = HostSuggestionPolicy.updateRecentHosts(recentHostCandidates, current: settings.recentIps)
            if updated != settings.recentIps {
                settings.recentIps = updated
                saveSettings()
            }
        }

        let history = ChatHistoryPolicy.entries(
            messages: sessions[index].messages, turnLimit: settings.historyLimit
        ).map { HistoryEntry(role: $0.role == .user ? .user : .assistant, text: $0.text) }

        let chatAttachments = NativeAttachmentRecords.prepare(attachments)
        let attachedNames = attachments.map(\.name)
        let userText = prompt.isEmpty ? "添付ファイルを確認してください。" : prompt
        let submissionText: String
        if let taskID = pendingSavedAgentTaskIDs.removeValue(forKey: id) {
            submissionText = "__MIKOMAI_RESUME_SAVED__\(taskID)"
        } else if let taskID = pendingAgentTaskIDs.removeValue(forKey: id) {
            submissionText = "__MIKOMAI_RESUME__\(taskID)\n\(userText)"
        } else {
            submissionText = userText
        }

        let assistantMsg = ChatMessage(role: .assistant, text: "")
        let assistantID = assistantMsg.id
        withBatchSessionUpdate {
            sessions[index].messages.append(ChatMessage(role: .user, text: userText, attachments: attachedNames))
            if sessions[index].messages.count == 1 { sessions[index].title = String(userText.prefix(36)) }
            sessions[index].messages.append(assistantMsg)
            sessions[index].updatedAt = Date()
        }
        persistSessions()

        let documents = (documentsDirectory as NSString).expandingTildeInPath
        let knowledge = (knowledgeDirectory as NSString).expandingTildeInPath
        let modelP = (modelPath as NSString).expandingTildeInPath
        let usesAppleModel = isAppleModelSelected
        let modelSettings = settings
        let agentConnections = connections
        guard let requestID = chatResponse.begin(sessionID: id) else { return }
        let dispatchMode: DispatchMode
        do { dispatchMode = try Self.dispatchMode(submissionText, connections: agentConnections) }
        catch {
            if let messageIndex = sessions[index].messages.firstIndex(where: { $0.id == assistantID }) {
                sessions[index].messages[messageIndex].text = "実行方式の確認エラー: \(NativeModel.errorMessage(error))"
            }
            chatResponse.finish(requestID)
            startNextQueuedSubmission()
            return
        }
        let isAgentRequest = dispatchMode == .agent
        let showsAgentProgress = isAgentRequest && !GreetingPresentation.isGreeting(userText)
        if showsAgentProgress, let messageIndex = sessions[index].messages.firstIndex(where: { $0.id == assistantID }) {
            withBatchSessionUpdate {
                sessions[index].messages[messageIndex].agentGoal = userText
                sessions[index].messages[messageIndex].agentProgress = [AgentProgressEntry(phase: "準備", nextAction: "実行環境を確認して計画を作成", detail: "Agentを起動しています")]
            }
        }

        Task.detached(priority: .userInitiated) {
            // Auto-load model if configured but not yet loaded in Rust FFI
            let currentModel = try? NativeModel.status()
            if !usesAppleModel && (currentModel?.backend != .llamacpp || currentModel?.readiness == .notLoaded) && !modelP.isEmpty {
                if showsAgentProgress {
                    await MainActor.run {
                        guard self.chatResponse.acceptsChunk(for: requestID),
                              let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                              let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) else { return }
                        self.withBatchSessionUpdate {
                            self.sessions[sIdx].messages[mIdx].agentProgress?.append(AgentProgressEntry(phase: "モデル準備", nextAction: "モデルを読み込んで調査を開始", detail: "ローカルモデルを読み込んでいます"))
                        }
                    }
                }
                do {
                    _ = try await NativeModel.configure(NativeModel.configuration(settings: modelSettings, loadPath: modelP), onTaskID: { taskID in
                        DispatchQueue.main.async {
                            guard self.chatResponse.requestID == requestID else { return }
                            self.activeRustTaskID = taskID
                            if self.chatResponse.isCancelling { try? desktopService.cancel(taskId: taskID) }
                        }
                    })
                }
                catch {
                    let errorMessage = NativeModel.errorMessage(error)
                    await MainActor.run {
                        guard self.chatResponse.requestID == requestID else { return }
                        if let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                           let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                            self.sessions[sIdx].messages[mIdx].text = self.isCancelling ? "生成を停止しました。" : "モデル読み込みエラー: \(errorMessage)"
                        }
                        self.activeRustTaskID = nil
                        self.chatResponse.finish(requestID)
                        self.startNextQueuedSubmission()
                    }
                    return
                }
                await MainActor.run {
                    self.refreshModelStatus()
                }
            }

            let shouldRun = await MainActor.run {
                guard self.chatResponse.requestID == requestID else { return false }
                if self.isCancelling {
                    if let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                       let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                        self.sessions[sIdx].messages[mIdx].text = "生成を停止しました。"
                    }
                    self.chatResponse.finish(requestID)
                    self.startNextQueuedSubmission()
                    return false
                }
                return true
            }
            guard shouldRun else { return }

            let finalAnswer = Self.askRustStreaming(
                submissionText,
                history: history,
                documents: documents,
                knowledge: knowledge,
                attachments: chatAttachments,
                connections: agentConnections,
                onTaskState: { state in DispatchQueue.main.async { self.chatWaitingDeviceDecision = state == "awaiting_user" } },
                onTaskID: { taskID in
                    DispatchQueue.main.async {
                        self.activeRustTaskID = taskID
                        if self.chatResponse.isCancelling { try? desktopService.cancel(taskId:taskID) }
                    }
                },
                onOperationPlan: { request in
                    DispatchQueue.main.async {
                        guard self.chatResponse.acceptsChunk(for: requestID),
                              let plan = NativeOperationPlan(request: request) else { return }
                        if let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                           let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                            self.withBatchSessionUpdate {
                                self.sessions[sIdx].messages[mIdx].agentGoal = userText
                                self.sessions[sIdx].messages[mIdx].agentProgress = (self.sessions[sIdx].messages[mIdx].agentProgress ?? []) + [AgentProgressEntry(phase: "承認待ち", nextAction: "変更計画を確認して承認", detail: plan.rationale)]
                            }
                            self.persistSessions()
                        }
                        self.operationPlan = plan
                        var args = request.args.objectFields
                        if ["network_tftp_upload", "network_ftp_upload"].contains(plan.toolId), args["attachment_sha256"] != nil {
                            let snapshot = args["deviceSnapshot"]?.objectFields ?? [:]
                            let port = args["port"]?.foundationValue ?? (plan.toolId == "network_ftp_upload" ? 21 : 69)
                            args["送信先"] = .text(value: "\(snapshot["host"]?.stringValue ?? ""):\(port)")
                            args.removeValue(forKey: "local_path")
                            args.removeValue(forKey: "attachment_sha256")
                        }
                        args.removeValue(forKey: "deviceSnapshot")
                        self.operationProposal = plan.args.commands?.joined(separator: "\n") ?? String(decoding: (try? JSONSerialization.data(withJSONObject: args.mapValues(\.foundationValue), options: [.prettyPrinted, .sortedKeys])) ?? Data(), as: UTF8.self)
                        self.operationPhase = "エージェント提案を確認中"
                        self.operationLogs = []
                    }
                },
                onTaskProposal: { proposal in
                    DispatchQueue.main.async {
                        guard self.chatResponse.acceptsChunk(for: requestID) else { return }
                        self.pendingTaskProposal = proposal
                    }
                },
                onProgress: { progress in
                    DispatchQueue.main.async {
                        guard self.chatResponse.acceptsChunk(for: requestID),
                              let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                              let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }),
                              self.sessions[sIdx].messages[mIdx].agentProgress != nil else { return }
                        self.withBatchSessionUpdate {
                            self.sessions[sIdx].messages[mIdx].agentProgress?.append(AgentProgressEntry(phase: progress.phase, nextAction: progress.nextAction, detail: progress.detail))
                        }
                    }
                },
                onDebug: { json in
                    DispatchQueue.main.async { self.debugRecords.append(CoreDebugRecord(json: json)) }
                },
                onToolResult: { result in
                    DispatchQueue.main.async {
                        guard self.sessions.contains(where: { $0.id == id }) else { return }
                        var result = result
                        result.sessionID = id
                        result.messageID = assistantID
                        if result.isLocalProbe {
                            if let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                               let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) {
                                self.withBatchSessionUpdate {
                                    self.sessions[sIdx].messages[mIdx].probeResults =
                                        (self.sessions[sIdx].messages[mIdx].probeResults ?? []) + [result]
                                }
                            }
                            self.selectedExecutionMessageID = assistantID
                        } else {
                            self.recentToolResults.insert(result, at: 0)
                            self.recentToolResults = Array(self.recentToolResults.prefix(8))
                        }
                    }
                }
            ) { chunk, _ in
                DispatchQueue.main.async {
                    guard self.chatResponse.acceptsChunk(for: requestID),
                          let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                          let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) else { return }
                    self.withBatchSessionUpdate {
                        self.sessions[sIdx].messages[mIdx].text += chunk
                        self.sessions[sIdx].updatedAt = Date()
                    }
                }
            }
            // Use the same FIFO main queue as callback delivery. This both
            // wakes AppKit and applies all reported events before finalization.
            await withCheckedContinuation { (completion: CheckedContinuation<Void, Never>) in
                DispatchQueue.main.async {
                    defer { completion.resume() }
                    guard self.chatResponse.requestID == requestID else { return }
                    defer {
                        self.chatResponse.finish(requestID)
                        self.startNextQueuedSubmission()
                    }
                    guard let sIdx = self.sessions.firstIndex(where: { $0.id == id }),
                          let mIdx = self.sessions[sIdx].messages.firstIndex(where: { $0.id == assistantID }) else {
                        return
                    }
                    var displayAnswer = finalAnswer
                    if !self.isCancelling, finalAnswer.hasPrefix("__MIKOMAI_CHOICE__"),
                       let payload = finalAnswer.dropFirst("__MIKOMAI_CHOICE__".count).data(using: .utf8),
                       let choice = try? JSONSerialization.jsonObject(with: payload) as? [String: Any],
                       let taskID = choice["task_id"] as? String,
                       let text = choice["text"] as? String {
                        self.pendingAgentTaskIDs[id] = taskID
                        displayAnswer = text
                        if let options = choice["question"] as? [String: Any],
                           let values = options["options"] as? [String], !values.isEmpty {
                            displayAnswer += "\n\n" + values.enumerated().map { "\($0.offset + 1). \($0.element)" }.joined(separator: "\n")
                        }
                    }
                    self.withBatchSessionUpdate {
                        if self.sessions[sIdx].messages[mIdx].agentProgress != nil {
                            let phase: String
                            let nextAction: String
                            let detail: String
                            if self.isCancelling {
                                phase = "停止"; nextAction = "必要に応じて再開"; detail = "生成を停止しました"
                            } else if finalAnswer.hasPrefix("エラー:") {
                                phase = "失敗"; nextAction = "エラー内容と接続設定を確認"; detail = displayAnswer
                            } else if self.pendingAgentTaskIDs[id] != nil || displayAnswer.hasPrefix("### ❓ 確認要求") {
                                phase = "確認待ち"; nextAction = "確認事項に回答"; detail = "追加の情報が必要です"
                            } else if displayAnswer.hasPrefix("### ✅ 承認待ち") {
                                phase = "承認待ち"; nextAction = "変更計画を確認して承認"; detail = "承認後に変更を実行できます"
                            } else {
                                phase = "完了"; nextAction = "回答と実行結果を確認"; detail = "調査結果を回答にまとめました"
                            }
                            self.sessions[sIdx].messages[mIdx].agentProgress?.append(AgentProgressEntry(phase: phase, nextAction: nextAction, detail: detail))
                        }
                        // The FFI result is authoritative. Reporter status and queued
                        // chunks must never remain in the saved final answer.
                        self.sessions[sIdx].messages[mIdx].text = self.chatResponse.finalText(
                            streamed: self.sessions[sIdx].messages[mIdx].text, answer: displayAnswer
                        )
                        self.sessions[sIdx].updatedAt = Date()
                    }
                    self.persistSessions()
                }
            }
            // Audit listing can perform disk/DB work; keep it off the UI queue
            // and outside the response lifecycle so completion paints promptly.
            let historyRevision = await MainActor.run { self.agentTaskRevision }
            do {
                let tasks = try NativeAgentTasks.list()
                await MainActor.run {
                    guard self.agentTaskRevision == historyRevision else { return }
                    self.agentTaskError = ""
                    self.agentTasks = tasks
                    if let selectedID = self.selectedAgentTaskID,
                       let selected = tasks.first(where: { $0.id == selectedID }) {
                        self.loadAgentTaskHistory(selected)
                    } else if self.selectedAgentTaskID != nil {
                        self.selectedAgentTaskID = nil
                        self.selectedTaskHistory = []
                    }
                }
            } catch {
                await MainActor.run {
                    guard self.agentTaskRevision == historyRevision else { return }
                    self.agentTaskError = NativeModel.errorMessage(error)
                }
            }
        }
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
        var totalBytes = loaded.filter { $0.imageData == nil }.reduce(0) { $0 + $1.byteCount }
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
                let limit = isImage ? ImageAttachmentPolicy.maxFileBytes : TextAttachmentPolicy.maxFileBytes
                let data = try handle.read(upToCount: limit + 1) ?? Data()
                let attachment: PendingAttachment
                if isImage {
                    attachment = try ImageAttachmentPolicy.prepare(name: url.lastPathComponent, data: data, existing: loaded,
                        visionEnabled: settings.visionEnabled && !(settings.mmprojPath ?? "").isEmpty)
                } else {
                    attachment = try TextAttachmentPolicy.prepare(name: url.lastPathComponent, data: data,
                        existingNames: Set(loaded.map(\.name)), currentTotalBytes: totalBytes)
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
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [
            .plainText, .commaSeparatedText, .json, .yaml, .xml, .png, .jpeg,
            UTType(filenameExtension: "md") ?? .plainText,
            UTType(filenameExtension: "log") ?? .plainText
        ]
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = true
        FilePanelPresenter.present(panel) { [self] response in
            guard response == .OK else { return }
            attachFiles(at: panel.urls)
        }
    }

    func removeAttachment(_ id: UUID) { pendingAttachments.removeAll { $0.id == id } }

    func stop() {
        guard isWorking, !isCancelling else { return }
        chatResponse.cancel()
        if let taskID = activeRustTaskID { try? desktopService.cancel(taskId:taskID) }
    }
}
