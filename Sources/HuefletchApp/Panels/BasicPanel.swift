import AppKit
import SwiftUI
import HuefletchCore

struct BasicPanel: View {
    let store: CommandStore
    var preview: [String: BasicCoordinator.Reading]? = nil
    var detachedRow: String?
    var ownerID: UUID?
    var sample: PanelLayout?
    var sampleFocus: FocusDial?
    private var focus: FocusDial { sampleFocus ?? store.basic.focus }
    private var session: BasicCoordinator { store.basic }
    private var layout: PanelLayout { sample ?? store.layouts.current }
    private var matches: Bool {
        preview != nil || (store.isConnected && PanelWorkspace.resolve(store.context) == layout.workspace)
    }
    @State private var hovered: String?

    var body: some View {
        if let id = detachedRow {
            if ownerID == layout.id && layout.detached.contains(id) {
                PanelChrome(title: layout.name, subtitle: layout.workspace.rawValue, trailing: AnyView(
                    Button {
                        store.layouts.detach(id, in: layout.id, enabled: false)
                    } label: {
                        Image(systemName: "arrow.down.right.and.arrow.up.left").frame(width: 26, height: 26)
                    }.buttonStyle(.plain).help("Return to editing panel").accessibilityLabel("Return to editing panel")
                )) {
                    control(id).padding(8)
                }.frame(width: 316)
            }
        } else {
            PanelChrome(title: "Editing", subtitle: layout.workspace.rawValue, trailing: AnyView(header)) {
                VStack(spacing: 6) {
                    layoutPicker
                    linkRow
                    if let id = focus.parameter, layout.parameters.contains(id) {
                        let revision = session.revision
                        FocusDialBar(dial: focus, map: store.keymap.keymap,
                                     value: session.targets[id] ?? (preview ?? session.readings)[id]?.value) { key in
                            if matches && preview == nil {
                                session.turn(key, map: store.keymap.keymap, revision: revision)
                            }
                        }.disabled(preview == nil && (!matches || !session.canFocus))
                    }
                    Divider()
                    ForEach(layout.rows.filter { !layout.detached.contains($0) }, id: \.self) { id in
                        control(id)
                    }
                    if !layout.detached.isEmpty {
                        Button("Dock All (\(layout.detached.count))") { store.layouts.dockAll() }
                            .buttonStyle(.link).controlSize(.small)
                    }
                    if layout.workspace == .develop && layout.needsLink {
                        Divider()
                        ComparisonBar(store: store, sample: preview != nil)
                    }
                    if !layout.parameters.isEmpty {
                        Divider()
                        Label("Scroll on a slider · Shift for alternate steps", systemImage: "computermouse")
                            .font(.caption).foregroundStyle(.secondary).padding(.vertical, 4)
                    }
                }
                .padding(10)
            }
            .frame(width: 334)
        }
    }

    private var header: some View {
        HStack(spacing: 4) {
            let pinned = !store.layouts.follows
            Button { store.layouts.pin(pinned ? nil : layout.workspace) } label: {
                Image(systemName: pinned ? "pin.fill" : "pin").frame(width: 26, height: 26)
            }
            .help(pinned ? "Follow Lightroom" : "Keep this workspace visible")
            .accessibilityLabel(pinned ? "Follow Lightroom" : "Pin workspace")
            Button { FloatingPanels.shared.closeBasic() } label: {
                Image(systemName: "xmark").frame(width: 26, height: 26)
            }.accessibilityLabel("Close editing panel")
        }.buttonStyle(.plain)
    }

    private var layoutPicker: some View {
        HStack(spacing: 8) {
            Picker("Layout", selection: Binding(get: { layout.id }, set: { store.layouts.select($0) })) {
                ForEach(store.layouts.choices(for: layout.workspace)) { choice in
                    Text(choice.name).tag(choice.id)
                }
            }.labelsHidden()
            Button { FloatingPanels.shared.editLayouts(store) } label: {
                Image(systemName: "slider.horizontal.3").frame(width: 20)
            }.help("Edit layouts").accessibilityLabel("Edit layouts")
        }.padding(.horizontal, 6)
    }

    private var linkRow: some View {
        let linked = session.active || preview != nil
        return HStack(spacing: 8) {
            Text(status).font(.callout).foregroundStyle(.secondary)
                .lineLimit(3).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if linked && !layout.parameters.isEmpty {
                let enabled = focus.parameter != nil
                let revision = session.revision
                Button {
                    guard revision == session.revision, preview == nil else { return }
                    if enabled { session.clearFocus() }
                    else { session.turn(.next, map: store.keymap.keymap, revision: revision) }
                } label: {
                    Image(systemName: "dial.medium").frame(width: 22, height: 22)
                        .foregroundStyle(enabled ? Color.accentColor : Color.secondary)
                }
                .buttonStyle(.plain).disabled(preview == nil && (!matches || !session.canFocus))
                .help(enabled ? "Close Focus Dial" : "Open Focus Dial")
                .accessibilityLabel(enabled ? "Close Focus Dial" : "Open Focus Dial")
            }
            if layout.needsLink {
                Button(linked ? "Unlink" : "Link Selection") {
                    if linked { session.stop() } else { store.linkBasic() }
                }.disabled(!linked && !matches).controlSize(.small)
            }
        }
        .padding(.horizontal, 8).frame(minHeight: 28)
    }

    private var status: String {
        if !matches {
            if !store.isConnected { return "Waiting for Lightroom Classic" }
            if store.layouts.follows { return "Open Library or Develop in Lightroom." }
            return "Switch to \(layout.workspace.rawValue) or unpin this panel."
        }
        if layout.workspace == .library { return "Actions apply to the current selection." }
        if layout.workspace == .remove { return "Choose a mode, then finish in Lightroom." }
        if !layout.needsLink { return "Actions apply to the current photo." }
        if preview != nil { return "Linked to selection" }
        if !session.active && layout.workspace == .masking && session.status == "Select one photo in Develop." {
            return "Select a finished mask before linking."
        }
        return session.syncing ? "Updating Lightroom…" : session.status
    }

    private func control(_ id: String) -> some View {
        let key = ParameterKey(scope: .develop, id: id)
        let map = store.keymap.keymap
        let reading = (preview ?? session.readings)[id]
        let title = PanelWorkspace.label(id)
        let slider = !id.hasPrefix("@")
        let inherited = id.hasPrefix("local_") && map.input.followSelectedMask
            ? map.slot(for: ParameterKey(scope: .develop, id: String(id.dropFirst(6))))?.dial : nil
        let value = session.targets[id] ?? reading?.value ?? 0
        let format = id.hasSuffix("Exposure") ? "%+.2f EV" : id == "straightenAngle" ? "%+.2f°" : "%+.0f"
        let shown = reading == nil ? "—" : String(format: format, value)
        let layoutID = layout.id
        return VStack(spacing: 4) {
            HStack(spacing: 8) {
                if slider, let chord = map.slot(for: key)?.dial ?? inherited {
                    Text(map.displayText(for: chord)).font(.caption.monospaced().weight(.medium))
                        .padding(.horizontal, 5).padding(.vertical, 2)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
                }
                Text(title).font(.body.weight(.medium)).lineLimit(1)
                if id == "@Mixer" {
                    Text(layout.mixer.rawValue).foregroundStyle(.secondary)
                }
                Spacer()
                if slider {
                    PrecisionButton(store: store, id: id, text: shown,
                                    enabled: reading != nil && matches && (session.canRunTool || preview != nil))
                    Button { if layoutID == store.layouts.current.id { session.reset(id) } } label: {
                        Image(systemName: "arrow.counterclockwise").frame(width: 22, height: 22)
                    }
                    .buttonStyle(.plain).disabled(reading == nil || !matches)
                    .accessibilityLabel("Reset \(title)").help("Reset \(title) in Lightroom")
                }
                if detachedRow == nil {
                    Button { store.layouts.detach(id, in: layoutID, enabled: true) } label: {
                        Image(systemName: "arrow.up.right.square").frame(width: 22, height: 22)
                    }.buttonStyle(.plain).help("Detach \(title)").accessibilityLabel("Detach \(title)")
                }
            }
            if id == "@Curve" {
                CurvePanel(store: store, layoutID: layoutID, readings: preview ?? session.readings,
                           matches: matches, sample: preview != nil)
            } else if id == "@Presets" {
                PresetPanel(store: store, layoutID: layoutID, matches: matches, sample: preview != nil)
            } else if id == "@Composition" {
                CompositionPanel(store: store, layoutID: layoutID, matches: matches, sample: preview != nil)
            } else if id == "@Grade" || id == "@Mixer" {
                ColorControls(store: store, layout: layout, grading: id == "@Grade",
                              readings: preview ?? session.readings, matches: matches)
            } else if slider {
                BasicSlider(label: title, reading: matches ? reading : nil, value: value, input: map.input,
                            change: { if layoutID == store.layouts.current.id { session.set(id, $0) } },
                            scroll: { steps, shift in
                    guard layoutID == store.layouts.current.id,
                          let pair = map.steps(for: key), let descriptor = ParameterCatalog.descriptor(for: key) else { return }
                    let amount = shift != map.input.swapNormalAndCoarse ? pair.coarse : pair.normal
                    let delta = Double(steps) * amount
                    let limit = descriptor.maximumDelta
                    session.step(id, by: min(limit, max(-limit, delta)))
                }).frame(height: 20)
            } else {
                WorkspaceButtons(store: store, group: id, layoutID: layoutID, enabled: matches)
            }
        }
        .padding(.horizontal, 9).padding(.vertical, 5)
        .background(Color.accentColor.opacity(focus.parameter == id || (hovered == id && reading != nil) ? 0.10 : 0),
                    in: RoundedRectangle(cornerRadius: 9))
        .onHover { inside in
            if inside { hovered = id } else if hovered == id { hovered = nil }
        }
    }
}

/// Keep wheel handling local to the slider. No global event monitor is needed.
struct BasicSlider: NSViewRepresentable {
    @AppStorage("org.huefletch.panel-speed") private var fasterScroll = false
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
        var speed = DialScrollSpeed()
        var accelerate = false
        var accumulator = ScrollStepAccumulator()

        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        @objc func changed() {
            if isEnabled { change?(doubleValue) }
        }

        override func scrollWheel(with event: NSEvent) {
            guard isEnabled, !event.modifierFlags.contains(.command),
                  !event.modifierFlags.contains(.control) else { return }
            if event.phase.contains(.began) { accumulator.reset(); speed = DialScrollSpeed() }
            let shift = event.modifierFlags.contains(.shift)
            let vertical = event.scrollingDeltaY
            let raw = vertical == 0 && shift ? event.scrollingDeltaX : vertical
            let delta = Double(raw) * (event.isDirectionInvertedFromDevice != inverted ? -1 : 1)
            let steps = accumulator.steps(lineDelta: delta, pointDelta: delta,
                                          isContinuous: event.hasPreciseScrollingDeltas,
                                          isMomentum: !event.momentumPhase.isEmpty)
            let adjusted = speed.scale(steps, at: event.timestamp, enabled: accelerate, shift: shift)
            if adjusted != 0 { scroll?(adjusted, shift) }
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
        control.accelerate = fasterScroll
        control.accumulator.pointsPerStep = input.trackpadPointsPerStep
        control.setAccessibilityLabel(label)
        control.isEnabled = reading != nil
        if reading == nil { control.accumulator.reset(); control.speed = DialScrollSpeed() }
        control.minValue = reading?.minimum ?? -1
        control.maxValue = reading?.maximum ?? 1
        if control.doubleValue != value { control.doubleValue = value }
    }
}
