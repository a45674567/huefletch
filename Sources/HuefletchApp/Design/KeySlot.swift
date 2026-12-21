import AppKit
import SwiftUI
import HuefletchCore

extension EnvironmentValues {
    /// The current Combo Key, so combos read "Tab + K". Set at the root of
    /// every window and panel from the keymap's system keys.
    var comboKey: KeyChord? {
        get { self[ComboKeyEnvironmentKey.self] }
        set { self[ComboKeyEnvironmentKey.self] = newValue }
    }
}

private struct ComboKeyEnvironmentKey: EnvironmentKey {
    static let defaultValue: KeyChord? = nil
}

/// Records the next key press (with ⌃ ⌥ ⇧ ⌘) in the Huefletch window.
/// Holding the Combo Key and pressing another key records a combo
/// ("Tab + K"); the Combo Key pressed and released alone records itself.
/// Esc alone cancels; Delete alone clears the slot. One slot records at a time.
@MainActor
@Observable
final class ChordRecorder {
    static let shared = ChordRecorder()

    private(set) var recordingID: String?
    /// The Combo Key is down: the next key makes a combo.
    private(set) var isComboKeyDown = false
    @ObservationIgnored private var comboKey: KeyChord?
    @ObservationIgnored private var monitor: Any?
    @ObservationIgnored private var onChord: ((KeyChord) -> Void)?
    @ObservationIgnored private var onClear: (() -> Void)?

    func isRecording(_ id: String) -> Bool { recordingID == id }

    func start(id: String, comboKey: KeyChord?, onChord: @escaping (KeyChord) -> Void, onClear: @escaping () -> Void) {
        stop()
        recordingID = id
        self.comboKey = comboKey
        self.onChord = onChord
        self.onClear = onClear
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp]) { @Sendable [weak self] event in
            // Local monitors run synchronously inside NSApplication.sendEvent.
            // Never swallow a key if the monitor cannot process it.
            guard Thread.isMainThread, let self else { return event }
            let chord = KeyChord(Int64(event.keyCode), Self.modifiers(of: event.modifierFlags))
            let up = event.type == .keyUp
            let repeated = !up && event.isARepeat
            MainActor.assumeIsolated { self.handle(chord, up: up, repeated: repeated) }
            // Key-ups go on to the window; key-downs never reach it while recording.
            return event.type == .keyUp ? event : nil
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        recordingID = nil
        isComboKeyDown = false
        comboKey = nil
        onChord = nil
        onClear = nil
    }

    private func handle(_ chord: KeyChord, up: Bool, repeated: Bool) {
        let keyCode = chord.keyCode
        if up {
            // The Combo Key pressed and released alone records itself.
            if isComboKeyDown, let comboKey, keyCode == comboKey.keyCode { finish(comboKey) }
            return
        }
        if keyCode == 53 && chord.modifiers.isEmpty { stop(); return } // Esc cancels
        if isComboKeyDown {
            if let comboKey, keyCode == comboKey.keyCode { return }      // auto-repeat
            finish(chord.asCombo)
            return
        }
        if let comboKey, chord == comboKey, !repeated {
            isComboKeyDown = true // a combo or the Combo Key alone: the next event decides
            return
        }
        if keyCode == 51 && chord.modifiers.isEmpty { onClear?(); stop(); return } // Delete clears
        finish(chord)
    }

    private func finish(_ chord: KeyChord) {
        let handler = onChord
        stop()
        handler?(chord)
    }

    private nonisolated static func modifiers(of flags: NSEvent.ModifierFlags) -> KeyModifiers {
        var result: KeyModifiers = []
        if flags.contains(.shift) { result.insert(.shift) }
        if flags.contains(.control) { result.insert(.control) }
        if flags.contains(.option) { result.insert(.option) }
        if flags.contains(.command) { result.insert(.command) }
        return result
    }
}

/// One key slot: a KeyCap that records a chord on click, with a clear button
/// when assigned (its × turns the theme's error red under the pointer, so it
/// reads as delete). States: assigned, empty "+", recording, conflict (⚠ +
/// tooltip). Combos read with the current Combo Key ("Tab + K").
struct KeySlot: View {
    let id: String
    let chord: KeyChord?
    var conflict: String?
    var minWidth: CGFloat = 52
    let accessibilityName: String
    let onSet: (KeyChord) -> Void
    let onClear: () -> Void

    @Environment(\.comboKey) private var comboKey
    @State private var isHovering = false
    @State private var isHoveringClear = false
    private var recorder: ChordRecorder { .shared }

    var body: some View {
        let recording = recorder.isRecording(id)
        let state: KeyCap.State = recording ? .recording : chord == nil ? .empty : conflict != nil ? .conflict : .assigned
        let text = chord?.displayText(comboKey: comboKey)
        HStack(spacing: 2) {
            Button {
                if recording {
                    recorder.stop()
                } else {
                    recorder.start(id: id, comboKey: comboKey, onChord: onSet, onClear: onClear)
                }
            } label: {
                KeyCap(text: recording ? recordingPrompt : (text ?? "+"), state: state, minWidth: minWidth)
            }
            .buttonStyle(.plain)
            .themedTooltip(conflict ?? (chord == nil ? "Click, then press a key (Esc cancels)" : "Click to record another key; Delete clears"))
            .accessibilityLabel(accessibilityName)
            .accessibilityValue(recording ? "Recording, press a key" : text ?? "Not assigned")
            .accessibilityHint(conflict ?? "Records a new key")

            if chord != nil && !recording {
                Button(action: onClear) {
                    Image(systemName: "xmark")
                        .font(.system(size: 10, weight: .medium))
                        .foregroundStyle(isHoveringClear ? Synth.error : isHovering ? Synth.ice : Synth.steel)
                        .frame(width: 20, height: 24)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .onHover { isHoveringClear = $0 }
                .opacity(isHovering ? 1 : 0.55)
                .accessibilityLabel("Clear \(accessibilityName)")
            } else {
                Color.clear.frame(width: 20, height: 24).accessibilityHidden(true)
            }
        }
        .onHover { isHovering = $0 }
    }

    /// "PRESS", or "TAB + …" while the Combo Key is held during recording.
    private var recordingPrompt: String {
        guard recorder.isComboKeyDown, let comboKey else { return "Press…" }
        return "\(comboKey.displayText) + …"
    }
}

struct SynthSearchField: View {
    let prompt: String
    @Binding var text: String
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            TextField(prompt, text: $text).textFieldStyle(.plain).focused($focused)
                .onExitCommand { if text.isEmpty { focused = false } else { text = "" } }
            if !text.isEmpty {
                Button { text = ""; focused = true } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary).frame(width: 20, height: 20)
                }.buttonStyle(.plain).accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, 8).frame(height: 28)
        .background(Synth.panel, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(
            focused ? Color(nsColor: .keyboardFocusIndicatorColor) : Synth.gridLine, lineWidth: focused ? 2 : 0.7))
    }
}

struct SynthSegmented<Item: Hashable>: View {
    let items: [Item]
    @Binding var selection: Item
    let title: (Item) -> String

    var body: some View {
        Picker(title(selection), selection: $selection) {
            ForEach(items, id: \.self) { item in Text(title(item)).tag(item) }
        }.pickerStyle(.segmented).labelsHidden().fixedSize()
    }
}

struct CollapsibleHeader: View {
    let title: String
    let count: Int
    let isExpanded: Bool
    let toggle: () -> Void

    var body: some View {
        Button(action: toggle) {
            HStack(spacing: 8) {
                Image(systemName: isExpanded ? "chevron.down" : "chevron.forward")
                    .font(.subheadline.bold()).foregroundStyle(.secondary).frame(width: 14)
                Text(title).font(.headline)
                Spacer()
                if count > 0 {
                    Text("\(count)").font(.callout.monospacedDigit()).foregroundStyle(.secondary)
                        .padding(.horizontal, 8).padding(.vertical, 2)
                        .background(.quaternary, in: Capsule())
                }
            }
            .padding(.horizontal, 12).frame(minHeight: 36)
            .background(Synth.panel, in: RoundedRectangle(cornerRadius: 9))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(title)
        .accessibilityValue("\(count) assigned, \(isExpanded ? "expanded" : "collapsed")")
        .accessibilityHint(isExpanded ? "Collapse group" : "Expand group")
    }
}
