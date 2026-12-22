import SwiftUI
import HuefletchCore

final class MIDISetupWindow: NSWindow {
    weak var dial: MIDIDial?
    override func close() {
        dial?.closeSetup()
        super.close()
    }
}

struct MIDISetupView: View {
    let dial: MIDIDial
    let map: Keymap
    let close: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Label("MIDI Controller", systemImage: "pianokeys").font(.title2.bold())
                Spacer()
                Label(dial.live ? "Live input enabled" : "Practice only",
                      systemImage: dial.live ? "dot.radiowaves.left.and.right" : "shield")
                    .foregroundStyle(dial.live ? Color.accentColor : Color.secondary)
            }
            HStack(alignment: .top, spacing: 20) {
                VStack(alignment: .leading, spacing: 14) {
                    source
                    format
                    Text("Assignments").font(.headline)
                    VStack(spacing: 0) {
                        ForEach(MIDIRole.allCases, id: \.self) { role in
                            if role != .encoder { Divider() }
                            row(role)
                        }
                    }
                    .padding(.horizontal, 10)
                    .background(.background, in: RoundedRectangle(cornerRadius: 10))
                    Text("Use a relative CC encoder and momentary CC or Note buttons. Each assignment is saved for this input on this Mac.")
                        .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }.frame(width: 370).disabled(dial.live)
                VStack(alignment: .leading, spacing: 14) {
                    FocusDialPractice(map: map, example: dial.practice).disabled(dial.live)
                    HStack {
                        indicator("Decrease", .decrease)
                        Spacer()
                        indicator("Increase", .increase)
                    }.padding(.horizontal, 8)
                    Label(dial.lastEvent, systemImage: "waveform").monospacedDigit()
                        .foregroundStyle(.secondary).padding(.horizontal, 8)
                }
            }
            Divider()
            HStack(spacing: 16) {
                Text(dial.message).font(.callout).lineLimit(3)
                    .frame(maxWidth: .infinity, minHeight: 45, alignment: .leading).help(dial.message)
                Button("Done", action: close).keyboardShortcut(.cancelAction)
                if dial.live {
                    Button("Stop MIDI Input") { dial.stopLive() }
                } else {
                    Button("Enable Live Input") { dial.enable() }
                        .buttonStyle(.borderedProminent).disabled(!dial.canEnable)
                }
            }
        }
        .padding(22).frame(width: 814)
        .background(Color(nsColor: .windowBackgroundColor))
    }

    private var source: some View {
        HStack {
            Picker("Input", selection: Binding(get: { dial.selected?.id ?? 0 }, set: { id in
                dial.select(dial.sources.first { $0.id == id })
            })) {
                Text(dial.sources.isEmpty ? "No MIDI inputs" : "Choose an input").tag(UInt32(0))
                ForEach(dial.sources) { input in Text(input.name).tag(input.id) }
            }
            Button { dial.refresh() } label: { Image(systemName: "arrow.clockwise") }
                .help("Refresh MIDI inputs").accessibilityLabel("Refresh MIDI inputs")
        }
    }

    private var format: some View {
        VStack(alignment: .leading, spacing: 8) {
            Picker("Encoder", selection: Binding(get: { dial.map.format }, set: { value in
                dial.change { $0.format = value }
            })) {
                ForEach(RelativeFormat.allCases, id: \.self) { format in Text(format.rawValue).tag(format) }
            }
            HStack {
                Text(dial.map.format.example).font(.callout.monospacedDigit()).foregroundStyle(.secondary)
                Spacer()
                Toggle("Reverse", isOn: Binding(get: { dial.map.reversed }, set: { value in
                    dial.change { $0.reversed = value }
                }))
            }
        }.disabled(dial.selected == nil)
    }

    private func row(_ role: MIDIRole) -> some View {
        HStack(spacing: 7) {
            Image(systemName: role.icon).frame(width: 18).foregroundStyle(.secondary)
            Text(role.rawValue).fontWeight(.medium)
            Spacer(minLength: 2)
            Text(dial.map.bindings[role]?.label ?? "—").lineLimit(1)
                .font(.callout.monospacedDigit()).foregroundStyle(.secondary)
                .help(dial.map.bindings[role]?.label ?? "Unassigned")
            Button(dial.learning == role ? "Cancel" : "Learn") { dial.learn(role) }
                .accessibilityLabel(dial.learning == role ? "Cancel learning" : "Learn \(role.rawValue)")
            Button { dial.change { $0.bindings[role] = nil } } label: {
                Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
            }
            .buttonStyle(.plain).disabled(dial.map.bindings[role] == nil)
            .accessibilityLabel("Clear \(role.rawValue)")
        }.frame(height: 42).disabled(dial.selected == nil)
    }

    private func indicator(_ title: String, _ key: FocusKey) -> some View {
        let received = dial.directions.contains(key)
        return Label(title, systemImage: received ? "checkmark.circle.fill" : "circle")
            .foregroundStyle(received ? Color.accentColor : Color.secondary)
            .accessibilityValue(received ? "Received" : "Waiting")
    }
}
