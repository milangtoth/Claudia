import SwiftUI

let claudeOrange = Color(red: 0.851, green: 0.467, blue: 0.341)

// MARK: - Shared chrome

struct CardChrome<Content: View>: View {
    let prompt: PromptView
    let queueCount: Int
    @EnvironmentObject var store: PetStore
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                Circle().fill(claudeOrange).frame(width: 7, height: 7)
                Text(prompt.project).font(.caption.weight(.semibold))
                if let t = prompt.sessionTitle, !t.isEmpty {
                    Text("· \(t)").font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 4)
                if queueCount > 1 {
                    Text("1 of \(queueCount)")
                        .font(.caption2.weight(.medium))
                        .padding(.horizontal, 6).padding(.vertical, 2)
                        .background(Capsule().fill(.quaternary))
                }
            }
            content
            HStack {
                Button("Answer in Claude app") { store.client.release(prompt.id) }
                    .buttonStyle(.link)
                    .font(.caption)
                Spacer()
                Text("⌥⌘C to focus").font(.caption2).foregroundStyle(.tertiary)
            }
        }
        .padding(14)
        .frame(width: 360, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(.regularMaterial)
                .shadow(color: .black.opacity(0.25), radius: 10, y: 4)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .strokeBorder(Color.primary.opacity(0.08))
        )
    }
}

/// One numbered option row, styled like Claude Code's prompt options.
struct OptionRow: View {
    let number: Int
    let label: String
    var detail: String? = nil
    var selected = false
    var checkbox: Bool? = nil
    let action: () -> Void
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text("\(number)")
                    .font(.caption.monospacedDigit().weight(.bold))
                    .foregroundStyle(selected ? .white : .secondary)
                    .frame(width: 18, height: 18)
                    .background(RoundedRectangle(cornerRadius: 5).fill(selected ? claudeOrange : Color.primary.opacity(0.08)))
                if let checkbox {
                    Image(systemName: checkbox ? "checkmark.square.fill" : "square")
                        .foregroundStyle(checkbox ? claudeOrange : .secondary)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(label).font(.callout.weight(.medium)).multilineTextAlignment(.leading)
                    if let detail, !detail.isEmpty {
                        Text(detail).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.leading)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8).padding(.vertical, 6)
            .contentShape(Rectangle())
            .background(RoundedRectangle(cornerRadius: 8).fill(hover || selected ? Color.primary.opacity(0.07) : .clear))
        }
        .buttonStyle(.plain)
        .onHover { hover = $0 }
    }
}

struct FeedbackField: View {
    let placeholder: String
    @Binding var text: String
    let send: String
    let onSend: () -> Void
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 6) {
            TextField(placeholder, text: $text, axis: .vertical)
                .textFieldStyle(.roundedBorder)
                .lineLimit(1...4)
                .focused($focused)
                .onSubmit(onSend)
            Button(send, action: onSend).keyboardShortcut(.return, modifiers: [.command])
        }
        .onAppear { focused = true }
    }
}

// MARK: - Body renderers

struct CodeBody: View {
    let text: String
    let format: String

    var body: some View {
        ScrollView(.vertical) {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Array(text.components(separatedBy: "\n").enumerated()), id: \.offset) { _, line in
                    Text(line.isEmpty ? " " : line)
                        .font(.system(size: 11, design: .monospaced))
                        .foregroundStyle(color(line))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(bg(line))
                }
            }
            .textSelection(.enabled)
            .padding(8)
        }
        .frame(maxWidth: .infinity, maxHeight: 180, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(RoundedRectangle(cornerRadius: 8).fill(Color.primary.opacity(0.06)))
    }

    private func color(_ l: String) -> Color {
        guard format == "diff" else { return .primary }
        if l.hasPrefix("+ ") { return Color(red: 0.2, green: 0.6, blue: 0.3) }
        if l.hasPrefix("- ") { return Color(red: 0.8, green: 0.3, blue: 0.3) }
        return .primary
    }

    private func bg(_ l: String) -> Color {
        guard format == "diff" else { return .clear }
        if l.hasPrefix("+ ") { return .green.opacity(0.10) }
        if l.hasPrefix("- ") { return .red.opacity(0.10) }
        return .clear
    }
}

/// Tiny block-level markdown renderer (headings, bullets, code fences,
/// inline styles via AttributedString).
struct MarkdownBody: View {
    let text: String

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(blocks.enumerated()), id: \.offset) { _, b in
                    render(b)
                }
            }
            .textSelection(.enabled)
            .padding(10)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxHeight: 300)
        .fixedSize(horizontal: false, vertical: true)
        .background(RoundedRectangle(cornerRadius: 8).fill(Color.primary.opacity(0.05)))
    }

    enum Block { case heading(Int, String), bullet(String, Int), code(String), para(String) }

    var blocks: [Block] {
        var out: [Block] = []
        var inCode = false
        var code: [String] = []
        for raw in text.components(separatedBy: "\n") {
            if raw.trimmingCharacters(in: .whitespaces).hasPrefix("```") {
                if inCode { out.append(.code(code.joined(separator: "\n"))); code = [] }
                inCode.toggle()
                continue
            }
            if inCode { code.append(raw); continue }
            let line = raw.trimmingCharacters(in: .whitespaces)
            if line.isEmpty { continue }
            if line.hasPrefix("#") {
                let level = line.prefix(while: { $0 == "#" }).count
                out.append(.heading(level, String(line.dropFirst(level)).trimmingCharacters(in: .whitespaces)))
            } else if line.hasPrefix("- ") || line.hasPrefix("* ") {
                let indent = raw.prefix(while: { $0 == " " }).count / 2
                out.append(.bullet(String(line.dropFirst(2)), indent))
            } else if let r = line.range(of: #"^\d+\.\s"#, options: .regularExpression) {
                let indent = raw.prefix(while: { $0 == " " }).count / 2
                out.append(.bullet(String(line[..<r.upperBound]).trimmingCharacters(in: .whitespaces) + " " + line[r.upperBound...], indent))
            } else {
                out.append(.para(line))
            }
        }
        if !code.isEmpty { out.append(.code(code.joined(separator: "\n"))) }
        return out
    }

    private func inline(_ s: String) -> Text {
        if let a = try? AttributedString(markdown: s, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) {
            return Text(a)
        }
        return Text(s)
    }

    @ViewBuilder
    private func render(_ b: Block) -> some View {
        switch b {
        case let .heading(level, s):
            inline(s).font(level <= 1 ? .headline : (level == 2 ? .subheadline.weight(.bold) : .callout.weight(.semibold)))
                .padding(.top, 4)
        case let .bullet(s, indent):
            HStack(alignment: .firstTextBaseline, spacing: 5) {
                Text(s.first?.isNumber == true ? "" : "•").foregroundStyle(.secondary)
                inline(s).font(.callout)
            }
            .padding(.leading, CGFloat(indent) * 12)
        case let .code(s):
            Text(s).font(.system(size: 11, design: .monospaced))
                .padding(6)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 6).fill(Color.primary.opacity(0.06)))
        case let .para(s):
            inline(s).font(.callout)
        }
    }
}

// MARK: - Permission

struct PermissionCard: View {
    let prompt: PromptView
    let p: PermissionPrompt
    let queueCount: Int
    @EnvironmentObject var store: PetStore
    @State private var denying = false
    @State private var feedback = ""

    var body: some View {
        CardChrome(prompt: prompt, queueCount: queueCount) {
            VStack(alignment: .leading, spacing: 4) {
                Text(p.title).font(.headline)
                if let s = p.subtitle, !s.isEmpty {
                    Text(s).font(.callout).foregroundStyle(.secondary).lineLimit(3).textSelection(.enabled)
                }
            }
            if let body = p.body {
                CodeBody(text: body, format: p.bodyFormat)
            }
            Text("Do you want to proceed?").font(.callout)
            VStack(spacing: 2) {
                OptionRow(number: 1, label: p.allowLabel) { allow() }
                if let always = p.alwaysLabel {
                    OptionRow(number: 2, label: always) { allowAlways() }
                }
                OptionRow(number: p.alwaysLabel == nil ? 2 : 3, label: p.denyLabel, selected: denying) {
                    denying.toggle()
                }
            }
            if denying {
                FeedbackField(placeholder: "Tell Claude what to do differently (optional)", text: $feedback, send: "Deny") {
                    store.client.answerPermission(prompt.id, choice: "deny", message: feedback)
                }
            }
        }
        .onChange(of: store.keyTick) { _, _ in
            switch store.lastKey {
            case .number(1), .confirm: if !denying { allow() }
            case .number(2): p.alwaysLabel != nil ? allowAlways() : denying.toggle()
            case .number(3): if p.alwaysLabel != nil { denying.toggle() }
            case .cancel:
                if denying { store.client.answerPermission(prompt.id, choice: "deny", message: feedback) } else { denying = true }
            default: break
            }
        }
    }

    private func allow() { store.client.answerPermission(prompt.id, choice: "allow") }
    private func allowAlways() { store.client.answerPermission(prompt.id, choice: "allow_always") }
}

// MARK: - AskUserQuestion

struct QuestionCard: View {
    let prompt: PromptView
    let questions: [Question]
    let queueCount: Int
    @EnvironmentObject var store: PetStore
    @State private var picks: [String: Set<String>] = [:]
    @State private var other: [String: String] = [:]
    @State private var otherOpen: Set<String> = []

    private var single: Bool { questions.count == 1 && !questions[0].multiSelect }

    var body: some View {
        CardChrome(prompt: prompt, queueCount: queueCount) {
            // Many or long questions scroll, so the card never runs off
            // the screen; the header and buttons stay put.
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 10) { questionList }
            }
            .frame(maxHeight: Self.maxListHeight)
            .fixedSize(horizontal: false, vertical: true)
            if !single {
                HStack {
                    Spacer()
                    Button("Submit answers") { submit() }
                        .buttonStyle(.borderedProminent)
                        .tint(claudeOrange)
                        .disabled(!complete)
                }
            }
        }
        .onChange(of: store.keyTick) { _, _ in
            guard let q = questions.first(where: { answer(for: $0).isEmpty }) ?? questions.first else { return }
            switch store.lastKey {
            case let .number(n) where n >= 1 && n <= q.options.count: toggle(q, q.options[n - 1].label)
            case let .number(n) where n == q.options.count + 1: otherOpen.insert(q.question)
            case .confirm: if complete { submit() }
            case .cancel: store.client.release(prompt.id)
            default: break
            }
        }
    }

    /// Room for the questions: the screen minus the crab, the card's own
    /// header and buttons, and the panel margins.
    static var maxListHeight: CGFloat {
        let screen = NSScreen.main?.visibleFrame.height ?? 800
        return max(200, screen - 330)
    }

    @ViewBuilder private var questionList: some View {
            ForEach(Array(questions.enumerated()), id: \.offset) { _, q in
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 6) {
                        if !q.header.isEmpty {
                            Text(q.header.uppercased())
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(claudeOrange)
                                .padding(.horizontal, 6).padding(.vertical, 2)
                                .background(Capsule().fill(claudeOrange.opacity(0.15)))
                        }
                        if q.multiSelect { Text("Select all that apply").font(.caption2).foregroundStyle(.secondary) }
                    }
                    Text(q.question).font(.headline).fixedSize(horizontal: false, vertical: true)
                    VStack(spacing: 2) {
                        ForEach(Array(q.options.enumerated()), id: \.offset) { i, opt in
                            let on = picks[q.question, default: []].contains(opt.label)
                            OptionRow(number: i + 1, label: opt.label, detail: opt.description,
                                      selected: on && !q.multiSelect, checkbox: q.multiSelect ? on : nil) {
                                toggle(q, opt.label)
                            }
                        }
                        OptionRow(number: q.options.count + 1, label: "Other…",
                                  selected: otherOpen.contains(q.question)) {
                            if otherOpen.contains(q.question) { otherOpen.remove(q.question) } else { otherOpen.insert(q.question) }
                        }
                    }
                    if otherOpen.contains(q.question) {
                        FeedbackField(placeholder: "Type your answer", text: Binding(
                            get: { other[q.question, default: ""] },
                            set: { other[q.question] = $0 }
                        ), send: single ? "Send" : "OK") {
                            if single { submit() }
                        }
                    }
                }
            }
    }

    private func toggle(_ q: Question, _ label: String) {
        var set = picks[q.question, default: []]
        if q.multiSelect {
            if set.contains(label) { set.remove(label) } else { set.insert(label) }
        } else {
            set = [label]
            otherOpen.remove(q.question)
        }
        picks[q.question] = set
        if single { submit() }
    }

    private func answer(for q: Question) -> [String] {
        var labels = q.options.map(\.label).filter { picks[q.question, default: []].contains($0) }
        if otherOpen.contains(q.question) {
            let t = other[q.question, default: ""].trimmingCharacters(in: .whitespacesAndNewlines)
            if !t.isEmpty {
                if q.multiSelect { labels.append(t) } else { labels = [t] }
            }
        }
        return labels
    }

    private var complete: Bool { questions.allSatisfy { !answer(for: $0).isEmpty } }

    private func submit() {
        guard complete else { return }
        var out: [String: [String]] = [:]
        for q in questions { out[q.question] = answer(for: q) }
        store.client.answerQuestion(prompt.id, answers: out)
    }
}

// MARK: - ExitPlanMode

struct PlanCard: View {
    let prompt: PromptView
    let plan: String
    let queueCount: Int
    @EnvironmentObject var store: PetStore
    @State private var revising = false
    @State private var feedback = ""

    var body: some View {
        CardChrome(prompt: prompt, queueCount: queueCount) {
            Text("Claude has a plan").font(.headline)
            MarkdownBody(text: plan)
            Text("Would you like to proceed?").font(.callout)
            VStack(spacing: 2) {
                OptionRow(number: 1, label: "Yes, approve the plan") { approve() }
                OptionRow(number: 2, label: "No, keep planning", selected: revising) { revising.toggle() }
            }
            if revising {
                FeedbackField(placeholder: "What should change? (optional)", text: $feedback, send: "Send") {
                    store.client.answerPlan(prompt.id, approve: false, feedback: feedback)
                }
            }
        }
        .onChange(of: store.keyTick) { _, _ in
            switch store.lastKey {
            case .number(1), .confirm: if !revising { approve() }
            case .number(2): revising.toggle()
            case .cancel: if revising { store.client.answerPlan(prompt.id, approve: false, feedback: feedback) } else { revising = true }
            default: break
            }
        }
    }

    private func approve() { store.client.answerPlan(prompt.id, approve: true) }
}

struct PromptCard: View {
    let prompt: PromptView
    let queueCount: Int

    var body: some View {
        switch prompt.kind {
        case let .permission(p): PermissionCard(prompt: prompt, p: p, queueCount: queueCount)
        case let .question(qs): QuestionCard(prompt: prompt, questions: qs, queueCount: queueCount)
        case let .plan(text): PlanCard(prompt: prompt, plan: text, queueCount: queueCount)
        }
    }
}
