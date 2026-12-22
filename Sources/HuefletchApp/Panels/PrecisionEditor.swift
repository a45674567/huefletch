import AppKit
import SwiftUI
import Observation
import HuefletchCore

/// Drafts belong to a single link. Typing and nudging never send requests.
@MainActor @Observable
final class PrecisionDraft {
    let revision: UUID
    let controls: [String]
    private(set) var parameter: String
    private(set) var original: BasicCoordinator.Reading
    var text: String
    let locale: Locale

    init(id: String, controls: [String], reading: BasicCoordinator.Reading, revision: UUID, locale: Locale = .current) {
        self.parameter = id
        self.controls = controls
        self.original = reading
        self.revision = revision
        self.locale = locale
        text = Self.format(reading.value, locale: locale)
    }

    static func format(_ value: Double, locale: Locale) -> String {
        let formatter = NumberFormatter()
        formatter.locale = locale
        formatter.numberStyle = .decimal
        formatter.usesGroupingSeparator = false
        formatter.maximumFractionDigits = 6
        formatter.minusSign = "-"
        return formatter.string(from: NSNumber(value: value)) ?? String(value)
    }

    static func parse(_ raw: String, locale: Locale) -> Double? {
        var clean = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard (1...32).contains(clean.utf8.count) else { return nil }
        clean = clean.replacingOccurrences(of: "−", with: "-")
        if let separator = locale.decimalSeparator, separator != "." {
            clean = clean.replacingOccurrences(of: separator, with: ".")
        }
        // Accept localized decimal digits but never grouping, units or exponent notation.
        var ascii = ""
        for c in clean {
            if c == "." || c == "-" || c == "+" { ascii.append(c) }
            else if c.isNumber, let digit = c.wholeNumberValue, (0...9).contains(digit),
                    c.unicodeScalars.allSatisfy({ CharacterSet.decimalDigits.contains($0) }) {
                ascii += String(digit)
            } else { return nil }
        }
        guard let number = Double(ascii), number.isFinite else { return nil }
        return number
    }

    var value: Double? {
        guard let v = Self.parse(text, locale: locale), (original.minimum...original.maximum).contains(v) else { return nil }
        return v
    }
    var changed: Bool { value != original.value }

    func restore() { text = Self.format(original.value, locale: locale) }

    func nudge(direction: Int, shift: Bool, map: Keymap) {
        let key = ParameterKey(scope: .develop, id: parameter)
        guard let value, let step = map.steps(for: key) else { return }
        let increment = shift != map.input.swapNormalAndCoarse ? step.coarse : step.normal
        let target = max(original.minimum, min(original.maximum, value + Double(direction.signum()) * increment))
        text = Self.format(target, locale: locale)
    }

    func select(_ id: String, in session: BasicCoordinator) {
        guard !changed, controls.contains(id), revision == session.revision, session.canRunTool,
              let reading = session.readings[id] else { return }
        parameter = id
        original = reading
        restore()
    }

    func cycle(_ offset: Int, in session: BasicCoordinator) {
        guard let index = controls.firstIndex(of: parameter) else { return }
        select(controls[(index + offset.signum() + controls.count) % controls.count], in: session)
    }
}

/// Handle only the value window's own key events. Global monitoring stays
/// scoped to Lightroom, so typing here works without Accessibility access.
@MainActor
final class PrecisionWindow: NSWindow {
    weak var draft: PrecisionDraft?
    weak var owner: CommandStore?

    override func sendEvent(_ event: NSEvent) {
        if event.type == .keyDown, isKeyWindow, let owner, let draft,
           let editor = firstResponder as? NSTextView, !editor.hasMarkedText() {
            let flags = event.modifierFlags.intersection([.shift, .control, .option, .command])
            if (flags.isEmpty || flags == .shift) && (event.keyCode == 125 || event.keyCode == 126) {
                draft.nudge(direction: event.keyCode == 126 ? 1 : -1, shift: flags == .shift,
                            map: owner.keymap.keymap)
                return
            }
            if flags == .command, let key = event.charactersIgnoringModifiers, key == "[" || key == "]" {
                draft.cycle(key == "]" ? 1 : -1, in: owner.basic)
                return
            }
        }
        super.sendEvent(event)
    }
}

struct PrecisionEditor: View {
    let store: CommandStore
    @Bindable var draft: PrecisionDraft
    let sample: Bool
    let close: () -> Void
    @FocusState private var focused: Bool

    private var current: Bool {
        sample || (store.basic.revision == draft.revision && store.basic.canRunTool &&
                   store.basic.readings[draft.parameter] == draft.original)
    }
    private var canSubmit: Bool { current && draft.value != nil && draft.changed }
    private var limits: String {
        let lo = PrecisionDraft.format(draft.original.minimum, locale: draft.locale)
        let hi = PrecisionDraft.format(draft.original.maximum, locale: draft.locale)
        return "\(lo) to \(hi)"
    }

    private func apply() {
        guard !sample, canSubmit, let value = draft.value else { return }
        if store.basic.submit(draft.parameter, value: value, original: draft.original, revision: draft.revision) {
            close()
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Picker("Control", selection: Binding(get: { draft.parameter }, set: {
                    draft.select($0, in: store.basic)
                })) {
                    ForEach(draft.controls, id: \.self) { id in Text(PanelWorkspace.label(id)).tag(id) }
                }.disabled(draft.changed || !current)
                Button { draft.cycle(-1, in: store.basic) } label: { Image(systemName: "chevron.left") }
                    .disabled(draft.changed || !current || draft.controls.count < 2)
                    .help("Previous control (⌘[)").accessibilityLabel("Previous control")
                Button { draft.cycle(1, in: store.basic) } label: { Image(systemName: "chevron.right") }
                    .disabled(draft.changed || !current || draft.controls.count < 2)
                    .help("Next control (⌘])").accessibilityLabel("Next control")
            }
            HStack {
                TextField("Value", text: $draft.text).focused($focused)
                    .textFieldStyle(.roundedBorder).font(.title2.monospacedDigit())
                    .accessibilityLabel(PanelWorkspace.label(draft.parameter))
                    .onSubmit { apply() }
                Text(limits).foregroundStyle(.secondary).monospacedDigit()
            }
            Group {
                if !current { Text("Selection or value changed. Close and reopen this editor.") }
                else if draft.value == nil { Text("Enter a number from \(limits).") }
                else { Text("↑ ↓ adjust · Shift for alternate steps · ⌘[ and ⌘] change controls") }
            }.font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                .frame(minHeight: 34, alignment: .topLeading)
            Divider()
            HStack {
                Button("Revert") { draft.restore() }.disabled(!draft.changed)
                Spacer()
                Button("Cancel", action: close).keyboardShortcut(.cancelAction)
                Button("Apply") { apply() }.keyboardShortcut(.defaultAction).disabled(!canSubmit)
            }
        }.padding(20).frame(width: 396)
            .background(Color(nsColor: .windowBackgroundColor))
            .onAppear { focused = !sample }
            .onChange(of: draft.parameter) { _, _ in focused = true }
    }
}

struct PrecisionButton: View {
    let store: CommandStore
    let id: String
    let text: String
    let enabled: Bool

    var body: some View {
        Button { FloatingPanels.shared.editNumber(store, parameter: id) } label: {
            Text(text).monospacedDigit().foregroundStyle(.secondary).lineLimit(1).frame(minHeight: 22)
        }
        .buttonStyle(.plain).disabled(!enabled)
        .help("Enter a precise value for \(PanelWorkspace.label(id))")
        .accessibilityLabel("Edit \(PanelWorkspace.label(id)), \(text)")
    }
}
