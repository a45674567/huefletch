import AppKit
import SwiftUI
import HuefletchCore

struct BasicPanel: View {
    let store: CommandStore
    var preview: [String: BasicCoordinator.Reading]? = nil
    private var session: BasicCoordinator { store.basic }
    @State private var hovered: String?

    var body: some View {
        let linked = session.active || preview != nil
        PanelChrome(title: "Basic", subtitle: "Develop", trailing: AnyView(
            Button { FloatingPanels.shared.closeBasic() } label: {
                Image(systemName: "xmark").foregroundStyle(.secondary)
                    .frame(width: 28, height: 28).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Close Basic panel")
        )) {
            VStack(spacing: 6) {
                HStack(spacing: 8) {
                    Image(systemName: linked ? "link" : "link.badge.plus")
                        .foregroundStyle(linked ? Color.accentColor : Color.secondary)
                        .accessibilityHidden(true)
                    Text(status).font(.callout).foregroundStyle(.secondary)
                        .lineLimit(3).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    Button(linked ? "Unlink" : "Link Selection") {
                        if linked { session.stop() } else { store.linkBasic() }
                    }
                    .disabled(!linked && !canLink)
                    .controlSize(.small)
                }
                .padding(.horizontal, 8)
                .frame(minHeight: 38)
                Divider()
                ForEach(BasicCoordinator.controls, id: \.self) { id in
                    row(id, reading: (preview ?? session.readings)[id])
                }
                Divider()
                Label("Scroll on a slider · Shift for alternate steps", systemImage: "computermouse")
                    .font(.caption).foregroundStyle(.secondary).padding(.vertical, 4)
            }
            .padding(10)
        }
        .frame(width: 334)
    }

    private var canLink: Bool {
        store.isConnected && store.context.module == "develop" && !store.context.isMasking
    }

    private var status: String {
        if preview != nil { return "Linked to selection" }
        if !store.isConnected { return "Waiting for Lightroom Classic" }
        if !canLink { return store.context.isMasking ? "Close Masking to adjust the photo." : "Switch to Develop." }
        return session.syncing ? "Updating Lightroom…" : session.status
    }

    private func row(_ id: String, reading: BasicCoordinator.Reading?) -> some View {
        let key = ParameterKey(scope: .develop, id: id)
        let map = store.keymap.keymap
        let value = session.targets[id] ?? reading?.value ?? 0
        let format = id == "Exposure" ? "%+.2f EV" : "%+.0f"
        let shown = reading == nil ? "—" : String(format: format, value)
        return VStack(spacing: 4) {
            HStack(spacing: 8) {
                if let chord = map.slot(for: key)?.dial {
                    Text(map.displayText(for: chord)).font(.caption.monospaced().weight(.medium))
                        .padding(.horizontal, 5).padding(.vertical, 2)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
                }
                Text(id).font(.body.weight(.medium))
                Spacer()
                Text(shown).monospacedDigit().foregroundStyle(.secondary)
                Button { session.reset(id) } label: {
                    Image(systemName: "arrow.counterclockwise").frame(width: 22, height: 22)
                }
                .buttonStyle(.plain).disabled(reading == nil)
                .accessibilityLabel("Reset \(id)").help("Reset \(id) in Lightroom")
            }
            BasicSlider(label: id, reading: reading, value: value, input: map.input,
                        change: { session.set(id, $0) }, scroll: { steps, shift in
                guard let pair = map.steps(for: key), let descriptor = ParameterCatalog.descriptor(for: key) else { return }
                let amount = shift != map.input.swapNormalAndCoarse ? pair.coarse : pair.normal
                let delta = Double(steps) * amount
                let limit = descriptor.maximumDelta
                session.step(id, by: min(limit, max(-limit, delta)))
            })
            .frame(height: 20)
        }
        .padding(.horizontal, 9).padding(.vertical, 5)
        .background(Color.accentColor.opacity(hovered == id && reading != nil ? 0.10 : 0),
                    in: RoundedRectangle(cornerRadius: 9))
        .onHover { inside in
            if inside { hovered = id } else if hovered == id { hovered = nil }
        }
    }
}

/// Keep wheel handling local to the slider. No global event monitor is needed.
private struct BasicSlider: NSViewRepresentable {
    let label: String
    let reading: BasicCoordinator.Reading?
    let value: Double
    let input: InputOptions
    let change: (Double) -> Void
    let scroll: (Int, Bool) -> Void

    final class Control: NSSlider {
        var change: ((Double) -> Void)?
        var scroll: ((Int, Bool) -> Void)?
        var inverted = false
        var accumulator = ScrollStepAccumulator()

        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        @objc func changed() {
            if isEnabled { change?(doubleValue) }
        }

        override func scrollWheel(with event: NSEvent) {
            guard isEnabled, !event.modifierFlags.contains(.command),
                  !event.modifierFlags.contains(.control) else { return }
            if event.phase.contains(.began) { accumulator.reset() }
            let shift = event.modifierFlags.contains(.shift)
            let vertical = event.scrollingDeltaY
            let raw = vertical == 0 && shift ? event.scrollingDeltaX : vertical
            let delta = Double(raw) * (event.isDirectionInvertedFromDevice != inverted ? -1 : 1)
            let steps = accumulator.steps(lineDelta: delta, pointDelta: delta,
                                          isContinuous: event.hasPreciseScrollingDeltas,
                                          isMomentum: !event.momentumPhase.isEmpty)
            if steps != 0 { scroll?(steps, shift) }
        }
    }

    func makeNSView(context: Context) -> Control {
        let control = Control()
        control.target = control
        control.action = #selector(Control.changed)
        control.isContinuous = true
        return control
    }

    func updateNSView(_ control: Control, context: Context) {
        control.change = change
        control.scroll = scroll
        control.inverted = input.invertWheel
        control.accumulator.pointsPerStep = input.trackpadPointsPerStep
        control.setAccessibilityLabel(label)
        control.isEnabled = reading != nil
        if reading == nil { control.accumulator.reset() }
        control.minValue = reading?.minimum ?? -1
        control.maxValue = reading?.maximum ?? 1
        if control.doubleValue != value { control.doubleValue = value }
    }
}
