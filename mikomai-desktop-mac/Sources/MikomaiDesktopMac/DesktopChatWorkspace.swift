import SwiftUI
import AppKit
import Foundation
import MikomaiDesktopCore
import UniformTypeIdentifiers

// MARK: - Chat Workspace

struct DesktopChatWorkspace: View {
    @ObservedObject var model: DesktopModel
    let onSelectConfig: (String) -> Void
    let onShowTraceResults: (UUID) -> Void
    let onSelectFact: (String) -> Void

    @Environment(\.colorScheme) private var colorScheme
    @State private var mentionPresentation = ChatMentionPresentation()
    @State private var isChatInputFocused = false
    @State private var isDropTargeted = false
    @StateObject private var diagramPresentation = NetworkDiagramPresentation()
    @State private var hostSuggestionIndex = 0
    @State private var mentionCompletion: ChatMentionCompletion?
    @State private var isAtChatBottom = true
    @State private var chatScrollFollow = ChatScrollFollowState()
    @State private var loadedSessionID: UUID?
    @State private var preparsedBlocks: [UUID: (text: String, blocks: [ChatMarkdownBlock])] = [:]
    @State private var sessionLoadTask: Task<Void, Never>?

    private var isSessionLoading: Bool {
        guard let session = model.activeSession, !session.messages.isEmpty else { return false }
        return loadedSessionID != session.id
    }

    private var chatBackground: Color {
        colorScheme == .dark ? Color(white: 0.2) : Color(nsColor: .windowBackgroundColor)
    }
    private var mentionContext: ChatMentionContext? { mentionPresentation.context }
    private var showsHostSuggestions: Bool { mentionPresentation.isVisible(candidateCount: hostSuggestions.count) }

    private var hostSuggestions: [HostSuggestion] {
        guard let context = mentionContext else { return [] }
        let hosts = model.availableCompletionHosts
        return HostSuggestionPolicy.find(
            query: context.query,
            availableHosts: hosts,
            recentIPs: model.settings.recentIps,
            labels: HostSuggestionLabels(localhost: "このコンピュータ", pastIps: "過去に投入したIPアドレス")
        )
    }

    private func selectHostSuggestion(_ suggestion: HostSuggestion) {
        mentionCompletion = ChatMentionCompletion(hostname: suggestion.hostname)
        mentionPresentation.dismiss()
        isChatInputFocused = true
    }

    private func handleSuggestionKey(_ key: ChatSuggestionKey) -> Bool {
        guard showsHostSuggestions else { return false }
        switch key {
        case .next: hostSuggestionIndex = (hostSuggestionIndex + 1) % hostSuggestions.count
        case .previous: hostSuggestionIndex = (hostSuggestionIndex + hostSuggestions.count - 1) % hostSuggestions.count
        case .accept: selectHostSuggestion(hostSuggestions[min(hostSuggestionIndex, hostSuggestions.count - 1)])
        case .dismiss: mentionPresentation.dismiss()
        }
        return true
    }

    private func messageRow(_ message: ChatMessage, in session: ChatSession) -> some View {
        let cachedBlocks: [ChatMarkdownBlock]? = {
            guard message.role == .assistant,
                  let entry = preparsedBlocks[message.id],
                  entry.text == message.conversationText else { return nil }
            return entry.blocks
        }()
        let taskID = model.messageTaskIDs[message.id]
        let citedFacts = message.role == .assistant ? model.citedFacts(for: taskID) : []
        let isLastRunning = model.isWorkingInActiveSession && session.messages.last?.id == message.id
        return MessageRow(
            message: message,
            isRunning: isLastRunning,
            taskID: taskID,
            feedbackRating: model.messageFeedbackRatings[message.id],
            preparsedBlocks: cachedBlocks,
            streamingState: isLastRunning ? model.streamingMessageState : nil,
            citedFacts: citedFacts,
            onSelectConfig: onSelectConfig,
            onShowTraceResults: {
                onShowTraceResults(message.id)
            },
            onSelectFact: { fact in
                onSelectFact(fact.factId)
            },
            onFeedback: { rating, comment in
                model.recordMessageFeedback(rating: rating, message: message, in: session, comment: comment)
            }
        )
    }

    private func loadActiveSession() {
        sessionLoadTask?.cancel()
        sessionLoadTask = nil
        guard let session = model.activeSession else {
            loadedSessionID = nil
            preparsedBlocks = [:]
            return
        }
        let targetID = session.id
        if session.messages.isEmpty {
            preparsedBlocks = [:]
            loadedSessionID = targetID
            return
        }
        if loadedSessionID == targetID {
            return
        }
        preparsedBlocks = [:]
        let items = session.messages.compactMap { message -> (UUID, String)? in
            guard message.role == .assistant else { return nil }
            let text = message.conversationText
            guard !text.isEmpty else { return nil }
            return (message.id, text)
        }
        sessionLoadTask = Task {
            let parsed = await Task.detached(priority: .userInitiated) {
                var result: [UUID: (text: String, blocks: [ChatMarkdownBlock])] = [:]
                result.reserveCapacity(items.count)
                for (id, text) in items {
                    if Task.isCancelled { return [UUID: (text: String, blocks: [ChatMarkdownBlock])]() }
                    result[id] = (text: text, blocks: ChatMarkdownParser.parse(text))
                }
                return result
            }.value
            guard !Task.isCancelled, model.activeSessionID == targetID else { return }
            preparsedBlocks = parsed
            loadedSessionID = targetID
            sessionLoadTask = nil
        }
    }

    private var sessionLoadingView: some View {
        VStack(spacing: 12) {
            ProgressView()
                .progressViewStyle(.circular)
                .controlSize(.regular)
            Text("読み込み中…")
                .font(.system(size: 14))
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(chatBackground)
        .accessibilityIdentifier("chat-session-loading")
        .accessibilityElement(children: .combine)
        .accessibilityLabel("読み込み中…")
    }

    var body: some View {
        VStack(spacing: 0) {
            GeometryReader { geometry in
                ScrollViewReader { proxy in
                    Group {
                        if isSessionLoading {
                            sessionLoadingView
                        } else {
                            ScrollView {
                                LazyVStack(alignment: .leading, spacing: 18) {
                                    if model.activeSession?.messages.isEmpty ?? true { emptyState }
                                    if let session = model.activeSession {
                                        ForEach(session.messages) { message in
                                            messageRow(message, in: session).id(message.id)
                                        }
                                    }
                                    if model.isWorkingInActiveSession && model.activeSession?.messages.last?.agentProgress == nil {
                                        WorkingStatusView(isCancelling: model.isCancelling)
                                        if model.chatWaitingDeviceDecision, model.activeRustTaskID != nil {
                                            AccessibleButton("機器のロック待ちを続ける") { model.resumeActiveChatTask() }
                                        }
                                    }
                                    ForEach(model.queuedSubmissionsInActiveSession) { submission in
                                        QueuedSubmissionView(submission: submission) {
                                            model.removeQueuedSubmission(submission.id)
                                        }
                                    }
                                }
                                .frame(width: min(760, max(0, geometry.size.width - 48)))
                                .frame(maxWidth: .infinity).padding(.horizontal, 24).padding(.vertical, 24)
                                .id("chatBottom")
                                .background(ChatScrollObserver { top, atBottom in
                                    chatScrollFollow.observe(contentTop: top, isAtBottom: atBottom)
                                    isAtChatBottom = atBottom
                                    chatScrollFollow.updateViewport(isAtBottom: atBottom)
                                })
                            }
                            .overlay(alignment: .bottom) {
                                if !isAtChatBottom {
                                    AccessibleButton("最新のメッセージへ移動") {
                                        chatScrollFollow.resume()
                                        proxy.scrollTo("chatBottom", anchor: .bottom)
                                    } label: {
                                        Label("一番下に移動", systemImage: "arrow.down")
                                            .font(.system(size: 14, weight: .medium))
                                            .padding(.horizontal, 14).padding(.vertical, 8)
                                            .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
                                            .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color(nsColor: .separatorColor), lineWidth: 0.7))
                                    }
                                    .accessibilityIdentifier("chat-scroll-to-bottom")
                                    .accessibilityLabel("最新のメッセージへ移動")
                                    .accessibleButtonStyle(.plain).padding(.bottom, 8)
                                }
                            }
                        }
                    }
                    .onAppear {
                        loadActiveSession()
                    }
                    .onReceive(
                        model.streamingMessageState.$version
                            .throttle(for: .milliseconds(100), scheduler: DispatchQueue.main, latest: true)
                    ) { _ in
                        if !isSessionLoading && chatScrollFollow.followsOutput && model.streamingMessageState.messageID != nil {
                            proxy.scrollTo("chatBottom", anchor: .bottom)
                        }
                    }
                    .onChange(of: model.activeSession?.messages.last?.text ?? "") { _ in
                        if !isSessionLoading && chatScrollFollow.followsOutput { proxy.scrollTo("chatBottom", anchor: .bottom) }
                    }
                    .onChange(of: model.activeSession?.messages.count ?? 0) { _ in
                        if !isSessionLoading && chatScrollFollow.followsOutput { proxy.scrollTo("chatBottom", anchor: .bottom) }
                    }
                    .onChange(of: model.queuedSubmissionsInActiveSession.last?.id) { _ in
                        if !isSessionLoading && chatScrollFollow.followsOutput { proxy.scrollTo("chatBottom", anchor: .bottom) }
                    }
                    .onChange(of: model.activeSessionID) { _ in
                        isAtChatBottom = true
                        chatScrollFollow.resetForSessionChange()
                        loadActiveSession()
                    }
                    .onChange(of: loadedSessionID) { id in
                        guard id != nil, id == model.activeSessionID else { return }
                        DispatchQueue.main.async {
                            proxy.scrollTo("chatBottom", anchor: .bottom)
                        }
                    }
                }
            }
            composer
        }
        .background(chatBackground)
        .dropDestination(for: URL.self) { urls, _ in
            guard !urls.isEmpty else { return false }
            return model.attachFiles(at: urls)
        } isTargeted: { targeted in
            withAnimation(.easeInOut(duration: 0.15)) {
                isDropTargeted = targeted
            }
        }
        .overlay {
            if isDropTargeted {
                dropOverlay
            }
        }
        .modifier(ChatDiagramExpansion(presentation: diagramPresentation))
        .accessibleButtonHoverHighlight(cornerRadius: 6)
        .onChange(of: model.activeSessionID) { _ in diagramPresentation.close() }
        .onDisappear {
            sessionLoadTask?.cancel()
            sessionLoadTask = nil
            diagramPresentation.close()
        }
    }

    private var dropOverlay: some View {
        ZStack {
            Color.accentColor.opacity(0.08)
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: [8, 4]))
                .padding(16)
            VStack(spacing: 12) {
                Image(systemName: "arrow.down.doc.fill")
                    .font(.system(size: 38))
                    .foregroundStyle(Color.accentColor)
                Text("ファイルをドロップして添付")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(.primary)
                Text("テキスト (.txt, .md, .json, .yaml, .xml, .log)、拡張 MIB (.mib, .my, .smi)、画像 (.png, .jpg)")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.primary)
                    .multilineTextAlignment(.center)
            }
            .padding(24)
            .background(Color(nsColor: .windowBackgroundColor), in: RoundedRectangle(cornerRadius: 12))
            .shadow(color: Color.black.opacity(0.12), radius: 8, x: 0, y: 4)
        }
        .allowsHitTesting(false)
        .transition(.opacity)
    }

    private static let cachedAppIcon: NSImage? = {
        guard let iconURL = Bundle.module.url(forResource: "AppIcon", withExtension: "icns") else { return nil }
        return NSImage(contentsOf: iconURL)
    }()

    private var emptyState: some View {
        VStack(spacing: 24) {
            if let icon = Self.cachedAppIcon {
                Image(nsImage: icon)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 72, height: 72)
                    .accessibilityHidden(true)
            } else {
                Image(systemName: "network")
                    .font(.system(size: 50))
                    .foregroundStyle(Color.accentColor)
                    .accessibilityHidden(true)
            }
            Text("Mikomaiです。何をお手伝いしましょうか？")
                .font(.system(size: 23, weight: .semibold))
                .multilineTextAlignment(.center)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 220, maximum: 380))], spacing: 12) {
                suggestion("VLANの設定方法を調べる", icon: "network",
                    prompt: "F220のVLAN設定方法を、設定例と確認コマンドを含めて教えてください。")
                suggestion("MACアドレスを確認する", icon: "desktopcomputer",
                    prompt: "CiscoスイッチでMACアドレステーブルを確認するコマンドと、結果の読み方を教えてください。")
                suggestion("通信トラブルを調査する", icon: "antenna.radiowaves.left.and.right",
                    prompt: "ネットワークの通信トラブルを切り分けるための、PingとTracerouteを使った調査手順を教えてください。")
                suggestion("サブネットを設計する", icon: "square.grid.2x2",
                    prompt: "192.168.10.0/24を4つの同じ大きさのサブネットに分割し、それぞれのネットワークアドレス、利用可能なIP範囲、ブロードキャストアドレスを示してください。")
            }
        }
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .padding(.top, 48)
        .padding(.bottom, 24)
    }

    private func suggestion(_ title: String, icon: String, prompt: String) -> some View {
        AccessibleButton(title, fillsWidth: true) {
            mentionPresentation.dismiss()
            model.draft = prompt
            model.send()
        } label: {
            VStack(alignment: .leading, spacing: 12) {
                Image(systemName: icon)
                    .font(.system(size: 20))
                    .foregroundStyle(Color.accentColor)
                Text(title)
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(.primary)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, minHeight: 76, alignment: .leading)
            .padding(16)
            .background(Color(nsColor: .controlBackgroundColor).opacity(0.65), in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).stroke(Color(nsColor: .separatorColor).opacity(0.5), lineWidth: 0.7))
            .contentShape(RoundedRectangle(cornerRadius: 10))
        }
        .accessibleButtonStyle(.plain)
        .help("クリックして実行")
        .accessibilityLabel(title)
    }

    private var composer: some View {
        VStack(alignment: .leading, spacing: 6) {
            if showsHostSuggestions {
                ScrollViewReader { suggestionProxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 2) {
                            ForEach(Array(hostSuggestions.enumerated()), id: \.element.id) { index, suggestion in
                                let icon: String = {
                                    if suggestion.hostname == "localhost" { return "desktopcomputer" }
                                    if suggestion.ip == "過去に投入したIPアドレス",
                                       IPAddressPolicy.isGlobalIP(suggestion.hostname) {
                                        return "globe"
                                    }
                                    return "point.3.connected.trianglepath.dotted"
                                }()
                                HistorySelectionRow("\(suggestion.hostname)、\(suggestion.ip)", isSelected: index == hostSuggestionIndex, action: {
                                    selectHostSuggestion(suggestion)
                                }) {
                                    HStack(spacing: 8) {
                                        Image(systemName: icon).font(.system(size: 11)).foregroundStyle(.secondary)
                                            .accessibilityHidden(true)
                                        Text(suggestion.hostname).font(.system(size: 14, weight: .medium))
                                        Text(suggestion.ip).font(.system(size: 13)).foregroundStyle(.secondary)
                                        Spacer(minLength: 0)
                                    }
                                }
                                .accessibilityLabel("\(suggestion.hostname)、\(suggestion.ip)")
                                .id(index)
                                .onHover { hovering in if hovering { hostSuggestionIndex = index } }
                            }
                        }
                    }
                    .frame(height: min(180, CGFloat(hostSuggestions.count) * 44))
                    .onChange(of: hostSuggestionIndex) { index in suggestionProxy.scrollTo(index) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(4)
                .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 5))
            }
            if !model.pendingAttachments.isEmpty {
                ScrollView(.horizontal) {
                    HStack(spacing: 6) {
                        ForEach(model.pendingAttachments) { attachment in
                            HStack(spacing: 5) {
                                Image(systemName: "doc.text")
                                Text(attachment.name).lineLimit(1)
                                AccessibleButton("添付を削除: \(attachment.name)") { model.removeAttachment(attachment.id) } label: {
                                    Image(systemName: "xmark").font(.system(size: 9, weight: .semibold))
                                }.accessibleButtonStyle(.plain).help("添付を削除").accessibilityLabel("添付を削除: \(attachment.name)")
                            }
                            .font(.system(size: 13)).padding(.horizontal, 8).padding(.vertical, 5)
                            .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 5))
                        }
                    }
                }.scrollIndicators(.hidden)
            }
            if !model.attachmentError.isEmpty {
                Text(model.attachmentError).font(.system(size: 13)).foregroundStyle(.red)
            }
            if let proposal = model.pendingTaskProposal {
                TaskProposalCard(
                    proposal: proposal,
                    onApprove: { model.approvePendingTaskProposal() },
                    onDismiss: { model.dismissPendingTaskProposal() }
                )
            }
            HStack(alignment: .bottom, spacing: 10) {
                AccessibleButton("ファイルを添付", action: model.selectAttachments) {
                    Image(systemName: "paperclip")
                        .font(.system(size: 15))
                        .foregroundStyle(.secondary)
                        .frame(width: 28, height: 28)
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain).help("テキスト・PNG/JPEG画像を添付").accessibilityLabel("ファイルを添付")

                ChatComposer(text: $model.draft, isFocused: $isChatInputFocused,
                             isEnabled: true, onSubmit: model.send,
                             onEscape: { mentionPresentation.dismiss() },
                             onSuggestionKey: handleSuggestionKey,
                             onMentionContextChanged: { context in
                                 guard mentionContext != context else { return }
                                 hostSuggestionIndex = 0
                                 mentionPresentation.update(context: context)
                             }, completion: mentionCompletion,
                             onFileDrop: { urls in model.attachFiles(at: urls) },
                             onDragTargetChanged: { targeted in
                                 withAnimation(.easeInOut(duration: 0.15)) {
                                     isDropTargeted = targeted
                                 }
                             })
                    .padding(.horizontal, 4)
                    .padding(.vertical, 4)

                if model.isWorking && !ChatSubmissionPolicy.hasContent(prompt: model.draft, attachmentCount: model.pendingAttachments.count) {
                    AccessibleButton(model.isCancelling ? "停止処理中" : "生成を停止", action: model.stop) { Image(systemName: "stop.fill")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(.white).frame(width: 30, height: 30)
                            .background(Color(red: 0.86, green: 0.08, blue: 0.24), in: Circle()) }
                        .accessibleButtonStyle(.plain)
                        .disabled(!ChatSubmissionPolicy.canStop(isWorking: model.isWorking, isCancelling: model.isCancelling))
                        .help(model.isCancelling ? "停止処理中" : "生成を停止")
                        .accessibilityLabel(model.isCancelling ? "停止処理中" : "生成を停止")
                } else {
                    AccessibleButton(model.isWorking ? "次回送信予定に追加" : "送信", action: model.send) {
                        Image(systemName: ChatSubmissionPolicy.hasContent(prompt: model.draft, attachmentCount: model.pendingAttachments.count) ? "paperplane.fill" : "arrow.up")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(.white).frame(width: 30, height: 30)
                            .background(ChatSubmissionPolicy.hasContent(prompt: model.draft, attachmentCount: model.pendingAttachments.count) ? Color.accentColor : Color.gray.opacity(0.55), in: Circle())
                    }
                    .accessibleButtonStyle(.plain)
                    .disabled(model.isLoadingModel || !ChatSubmissionPolicy.hasContent(prompt: model.draft, attachmentCount: model.pendingAttachments.count))
                    .help(model.isWorking ? "次回送信予定に追加 (Enter)" : "送信 (Enter、Shift+Enter で改行)")
                    .accessibilityLabel(model.isWorking ? "次回送信予定に追加" : "送信")
                }
            }
        }
        .padding(10).background(Color(nsColor: .textBackgroundColor)).clipShape(RoundedRectangle(cornerRadius: 7))
        .overlay(RoundedRectangle(cornerRadius: 7).stroke(isDropTargeted ? Color.accentColor : Color(nsColor: .separatorColor), lineWidth: isDropTargeted ? 1.5 : 0.7))
        .frame(maxWidth: 760).padding(.horizontal, 22).padding(.top, 10).padding(.bottom, 14)
        .frame(maxWidth: .infinity).background(chatBackground)
        .onAppear {
            isChatInputFocused = true
        }
        .onChange(of: model.isWorking) { isWorking in
            if !isWorking { isChatInputFocused = true }
        }
        .onChange(of: hostSuggestions.map(\.hostname)) { _ in
            hostSuggestionIndex = min(hostSuggestionIndex, max(0, hostSuggestions.count - 1))
        }
    }
}
