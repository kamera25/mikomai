import SwiftUI
import MikomaiBindings
import MikomaiDesktopCore

private struct StreamingMarkdownContent: View {
    @ObservedObject var state: StreamingMessageState
    let messageID: UUID
    let onSelectConfig: (String) -> Void

    var body: some View {
        let isActive = state.messageID == messageID
        let blocks = isActive ? state.renderedBlocks : []
        let rawText = isActive ? state.text : ""
        if !blocks.isEmpty {
            MarkdownMessage(blocks: blocks, onSelectConfig: onSelectConfig)
                .frame(maxWidth: .infinity, alignment: .leading)
                .keyboardReadable(
                    "AIの発言",
                    text: rawText,
                    preservesChildren: true
                )
        } else if !rawText.isEmpty {
            Text(rawText)
                .font(.system(size: 15))
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

struct MessageRow: View {
    let message: ChatMessage
    var isRunning = false
    var taskID: String? = nil
    var feedbackRating: MessageFeedbackRating? = nil
    var preparsedBlocks: [ChatMarkdownBlock]? = nil
    var streamingState: StreamingMessageState? = nil
    var citedFacts: [FactGraphFactRecord] = []
    var onSelectConfig: (String) -> Void = { _ in }
    var onShowTraceResults: () -> Void = {}
    var onSelectFact: (FactGraphFactRecord) -> Void = { _ in }
    var onFeedback: (MessageFeedbackRating, String?) -> Void = { _, _ in }
    @AppStorage("mikomai.desktop.mac.developerMode") private var developerMode = false
    @State private var showsCopyConfirmation = false
    @State private var copyFeedbackGeneration = 0
    @State private var showsTaskIDCopyConfirmation = false
    @State private var taskIDCopyFeedbackGeneration = 0
    @State private var showsBadFeedbackSheet = false
    @State private var badFeedbackComment = ""
    @State private var feedbackConfirmationText: String?
    @State private var ratingFeedbackGeneration = 0
    private func readableConversation(from blocks: [ChatMarkdownBlock]) -> String {
        blocks.compactMap { block -> String? in
            switch block.kind {
            case let .heading(_, content), let .paragraph(content), let .bullet(content), let .quote(content):
                if let attributed = try? AttributedString(markdown: content, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) {
                    return String(attributed.characters)
                }
                return content
            case let .code(language, content): return "コード \(language)\n\(content)"
            case let .table(headers, rows, _):
                let lines = [headers.joined(separator: " | ")] + rows.map { $0.joined(separator: " | ") }
                return lines.joined(separator: "\n")
            case let .image(title, _): return title.isEmpty ? "ネットワーク構成図" : title
            case let .imageFile(url): return "画像ファイル: \(url.lastPathComponent)"
            case .separator: return nil
            }
        }.joined(separator: "\n")
    }
    var body: some View {
        let conversationText = message.conversationText
        let markdownBlocks: [ChatMarkdownBlock] = (message.role == .assistant && !conversationText.isEmpty)
            ? (preparsedBlocks ?? ChatMarkdownParser.parse(conversationText))
            : []
        VStack(alignment: message.role == .user ? .trailing : .leading, spacing: 6) {
            Group {
                if message.role == .user {
                    HStack {
                        Spacer(minLength: 48)
                        VStack(alignment: .leading, spacing: 6) {
                            Text(message.text).font(.system(size: 15)).textSelection(.enabled)
                                .multilineTextAlignment(.leading)
                                .fixedSize(horizontal: false, vertical: true)
                            ForEach(message.attachments, id: \.self) { name in
                                Label(name, systemImage: "doc.text").font(.system(size: 13))
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                        }
                        .foregroundStyle(.white)
                        .padding(.horizontal, 14).padding(.vertical, 10)
                        .background(Color.blue, in: RoundedRectangle(cornerRadius: 12))
                        .keyboardReadable("ユーザーの発言", text: ([message.text] + message.attachments.map { "添付ファイル: \($0)" }).joined(separator: "\n"))
                    }
                } else {
                    if !message.hasProbeResults, let entries = message.agentProgress, !entries.isEmpty {
                        AgentProgressView(goal: message.agentGoal ?? "", entries: entries, isRunning: isRunning)
                    }
                    if let streamingState, isRunning {
                        StreamingMarkdownContent(
                            state: streamingState,
                            messageID: message.id,
                            onSelectConfig: onSelectConfig
                        )
                    } else if !conversationText.isEmpty {
                        MarkdownMessage(blocks: markdownBlocks, onSelectConfig: onSelectConfig)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .keyboardReadable(
                                "AIの発言",
                                text: isRunning ? conversationText : readableConversation(from: markdownBlocks),
                                preservesChildren: true
                            )
                    }
                    if message.hasProbeResults {
                        VStack(alignment: .leading, spacing: 6) {
                            ForEach(message.displayedProbeResults) { result in
                                if let name = result.probeDisplayName {
                                    Text("\(name)を実行しました。")
                                        .font(.system(size: 15))
                                        .keyboardReadable("エージェントの実行結果", text: "\(name)を実行しました。")
                                    AccessibleButton("\(name)の結果を右ペインに表示", action: onShowTraceResults) {
                                        Label("\(name)の結果", systemImage: "terminal")
                                            .font(.system(size: 13))
                                            .padding(.vertical, 4)
                                            .fixedSize(horizontal: false, vertical: true)
                                            .contentShape(Rectangle())
                                    }
                                    .accessibleButtonStyle(.plain)
                                    .accessibilityLabel("\(name)の結果を右ペインに表示")
                                }
                            }
                        }
                        .padding(.vertical, 8)
                    }
                }
            }
            if message.role == .assistant && !citedFacts.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(citedFacts, id: \.factId) { fact in
                            let isRag = fact.factType == "rag_reference"
                            let isWarning = !isRag && (fact.stale || !fact.valid || !fact.anomalyFlags.isEmpty)
                            let iconName = isRag ? "book.closed" : (isWarning ? "exclamationmark.triangle" : "checkmark.shield")
                            AccessibleButton("\(isRag ? "RAG参照" : "Fact") \(fact.factId) を右ペインに表示") {
                                onSelectFact(fact)
                            } label: {
                                HStack(spacing: 4) {
                                    Image(systemName: iconName)
                                        .font(.system(size: 11, weight: .medium))
                                    Text(shortFactCitationLabel(fact))
                                        .font(.system(size: 11, weight: .medium))
                                        .lineLimit(1)
                                }
                                .foregroundStyle(.secondary)
                                .padding(.horizontal, 9)
                                .padding(.vertical, 4)
                                .background(Color.secondary.opacity(0.08), in: Capsule())
                                .overlay(
                                    Capsule()
                                        .stroke(Color.secondary.opacity(0.22), lineWidth: 1)
                                )
                                .contentShape(Rectangle())
                            }
                            .accessibleButtonStyle(.plain)
                            .help(fact.title)
                            .accessibilityLabel("\(isRag ? "引用RAG資料" : "引用Fact") \(fact.title)")
                        }
                    }
                    .padding(.vertical, 1)
                }
            }
            HStack(spacing: 4) {
                let copyText = ChatMessageFeedbackLogger.copyableText(for: message)
                let canSendFeedback = ChatMessageFeedbackLogger.canSubmitFeedback(for: message)
                AccessibleButton("メッセージをコピー") {
                    guard ChatMessageClipboard.copy(text: copyText) else { return }
                    showsCopyConfirmation = true
                    copyFeedbackGeneration += 1
                } label: {
                    Image(systemName: showsCopyConfirmation ? "checkmark" : "doc.on.doc")
                        .font(.system(size: 14))
                        .foregroundStyle(.secondary)
                        .frame(width: 28, height: 26)
                        .contentShape(Rectangle())
                }
                .accessibleButtonStyle(.plain)
                .help("メッセージをコピー")
                .accessibilityLabel("メッセージをコピー")
                .disabled(copyText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .overlay(alignment: message.role == .user ? .topTrailing : .topLeading) {
                    if showsCopyConfirmation {
                        feedbackBubble("コピーしました", alignment: message.role == .user ? .trailing : .leading)
                    }
                }
                .task(id: copyFeedbackGeneration) {
                    guard showsCopyConfirmation else { return }
                    do { try await Task.sleep(for: .milliseconds(1200)) }
                    catch { return }
                    showsCopyConfirmation = false
                }
                .onDisappear { showsCopyConfirmation = false }

                if message.role == .assistant && developerMode {
                    let trimmedTaskID = taskID?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                    AccessibleButton("タスクIDをコピー") {
                        guard !trimmedTaskID.isEmpty, ChatMessageClipboard.copy(text: trimmedTaskID) else { return }
                        showsTaskIDCopyConfirmation = true
                        taskIDCopyFeedbackGeneration += 1
                    } label: {
                        Image(systemName: showsTaskIDCopyConfirmation ? "checkmark" : "number")
                            .font(.system(size: 14))
                            .foregroundStyle(.secondary)
                            .frame(width: 28, height: 26)
                            .contentShape(Rectangle())
                    }
                    .accessibleButtonStyle(.plain)
                    .help(trimmedTaskID.isEmpty ? "タスクIDは未取得です" : "タスクIDをコピー (\(trimmedTaskID))")
                    .accessibilityLabel("タスクIDをコピー")
                    .disabled(trimmedTaskID.isEmpty)
                    .overlay(alignment: .topLeading) {
                        if showsTaskIDCopyConfirmation {
                            feedbackBubble("タスクIDをコピーしました", alignment: .leading)
                        }
                    }
                    .task(id: taskIDCopyFeedbackGeneration) {
                        guard showsTaskIDCopyConfirmation else { return }
                        do { try await Task.sleep(for: .milliseconds(1200)) }
                        catch { return }
                        showsTaskIDCopyConfirmation = false
                    }
                    .onDisappear { showsTaskIDCopyConfirmation = false }

                    AccessibleButton("Goodとしてログに記録") {
                        onFeedback(.good, nil)
                        feedbackConfirmationText = "Goodを記録しました"
                        ratingFeedbackGeneration += 1
                    } label: {
                        Image(systemName: feedbackRating == .good ? "hand.thumbsup.fill" : "hand.thumbsup")
                            .font(.system(size: 14))
                            .foregroundStyle(feedbackRating == .good ? Color.green : .secondary)
                            .frame(width: 28, height: 26)
                            .contentShape(Rectangle())
                    }
                    .accessibleButtonStyle(.plain)
                    .help("Goodとしてログに記録")
                    .accessibilityLabel("Goodとしてログに記録")
                    .disabled(isRunning || !canSendFeedback)

                    AccessibleButton("Badとしてログに記録") {
                        badFeedbackComment = ""
                        showsBadFeedbackSheet = true
                    } label: {
                        Image(systemName: feedbackRating == .bad ? "hand.thumbsdown.fill" : "hand.thumbsdown")
                            .font(.system(size: 14))
                            .foregroundStyle(feedbackRating == .bad ? Color.red : .secondary)
                            .frame(width: 28, height: 26)
                            .contentShape(Rectangle())
                    }
                    .accessibleButtonStyle(.plain)
                    .help("Badとしてコメント付きでログに記録")
                    .accessibilityLabel("Badとしてログに記録")
                    .disabled(isRunning || !canSendFeedback)
                    .sheet(isPresented: $showsBadFeedbackSheet) {
                        BadFeedbackCommentSheet(
                            comment: $badFeedbackComment,
                            taskID: taskID,
                            onCancel: {
                                showsBadFeedbackSheet = false
                            },
                            onSubmit: { comment in
                                onFeedback(.bad, comment)
                                showsBadFeedbackSheet = false
                                feedbackConfirmationText = "Badを記録しました"
                                ratingFeedbackGeneration += 1
                            }
                        )
                    }
                    .overlay(alignment: .topLeading) {
                        if let text = feedbackConfirmationText {
                            feedbackBubble(text, alignment: .leading)
                        }
                    }
                    .task(id: ratingFeedbackGeneration) {
                        guard feedbackConfirmationText != nil else { return }
                        do { try await Task.sleep(for: .milliseconds(1200)) }
                        catch { return }
                        feedbackConfirmationText = nil
                    }
                    .onDisappear { feedbackConfirmationText = nil }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: message.role == .user ? .trailing : .leading)
    }

    private func feedbackBubble(_ text: String, alignment: Alignment) -> some View {
        VStack(spacing: 0) {
            Text(text)
                .font(.system(size: 13))
                .foregroundStyle(.primary)
                .padding(.horizontal, 10).padding(.vertical, 6)
                .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 7))
            CopyConfirmationTail()
                .fill(Color(nsColor: .controlBackgroundColor))
                .frame(width: 10, height: 5)
                .frame(maxWidth: .infinity, alignment: alignment)
                .padding(.horizontal, 9)
        }
        .fixedSize()
        .offset(y: -34)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

private struct CopyConfirmationTail: Shape {
    func path(in rect: CGRect) -> Path {
        Path { path in
            path.move(to: CGPoint(x: rect.minX, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.midX, y: rect.maxY))
            path.closeSubpath()
        }
    }
}

private struct BadFeedbackCommentSheet: View {
    @Binding var comment: String
    let taskID: String?
    let onCancel: () -> Void
    let onSubmit: (String?) -> Void
    @FocusState private var isCommentFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Badフィードバックのコメント")
                .font(.system(size: 17, weight: .semibold))
            Text("何が問題だったか、どのように改善してほしいかを入力してください（任意）。このコメントは定期解析の修正方針に利用されます。")
                .font(.system(size: 13))
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            if let taskID, !taskID.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                Text("タスクID: \(taskID)")
                    .font(.system(size: 12, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
            TextEditor(text: $comment)
                .font(.system(size: 14))
                .frame(minHeight: 120)
                .padding(6)
                .background(Color(nsColor: .textBackgroundColor))
                .overlay(
                    RoundedRectangle(cornerRadius: 6)
                        .stroke(Color(nsColor: .separatorColor), lineWidth: 1)
                )
                .focused($isCommentFocused)
                .accessibilityLabel("Badフィードバックのコメント")
            HStack {
                Spacer()
                Button("キャンセル", role: .cancel, action: onCancel)
                    .keyboardShortcut(.cancelAction)
                Button("送信") {
                    let trimmed = comment.trimmingCharacters(in: .whitespacesAndNewlines)
                    onSubmit(trimmed.isEmpty ? nil : trimmed)
                }
                .buttonStyle(.borderedProminent)
            }
        }
        .padding(20)
        .frame(width: 460)
        .onAppear {
            isCommentFocused = true
        }
    }
}

private func shortFactCitationLabel(_ fact: FactGraphFactRecord) -> String {
    let parts = fact.title
        .split(separator: "|")
        .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
    if parts.count >= 3 {
        let kind = parts[1]
        let metric = parts[2]
        return "\(fact.subjectId) · \(kind) · \(metric)"
    }
    return "\(fact.subjectId) · \(fact.factId)"
}
