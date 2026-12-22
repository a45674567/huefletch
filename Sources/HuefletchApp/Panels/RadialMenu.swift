import SwiftUI
import HuefletchCore

private struct Sector: Shape {
    let index: Int

    func path(in rect: CGRect) -> Path {
        let center = CGPoint(x: rect.midX, y: rect.midY)
        let angle = Double(index) * 45 - 90
        var path = Path()
        path.addArc(center: center, radius: rect.width / 2 - 4,
                    startAngle: .degrees(angle - 22), endAngle: .degrees(angle + 22), clockwise: false)
        path.addArc(center: center, radius: 64,
                    startAngle: .degrees(angle + 22), endAngle: .degrees(angle - 22), clockwise: true)
        path.closeSubpath()
        return path
    }
}

struct RadialMenu: View {
    let layer: RadialLayer
    let report: RadialLayer.Report
    let selected: Int?
    let editing: Bool
    let choose: (Int) -> Void
    @State private var hover: Int?
    static let size: CGFloat = 380

    static func hit(x: Double, y: Double) -> Int? {
        let r = hypot(x, y)
        guard r.isFinite, r <= size / 2 - 4 else { return nil }
        if r < 61 { return RadialLayer.opener }
        guard r >= 64 else { return nil }
        let angle = atan2(y, x) * 180 / .pi
        return Int(floor((angle + 90 + 360 + 22.5) / 45)) % 8
    }

    var body: some View {
        ZStack {
            Circle().fill(.regularMaterial)
                .overlay(Circle().strokeBorder(.primary.opacity(0.15), lineWidth: 1))
            ForEach(0..<8, id: \.self) { slot in
                if let action = layer.action(at: slot) { wedge(action, slot: slot) }
            }
            Button { choose(RadialLayer.opener) } label: {
                VStack(spacing: 5) {
                    Image(systemName: editing ? "keyboard" : "xmark").font(.headline)
                    Text(layer.space.rawValue).font(.headline)
                    Text(editing ? "Menu key" : "Close").font(.caption).foregroundStyle(.secondary)
                }
                .frame(width: 120, height: 120)
                .background(Circle().fill(Color(nsColor: .controlBackgroundColor)))
                .overlay(Circle().strokeBorder(Color.accentColor.opacity(hover == 8 || selected == 8 ? 1 : 0), lineWidth: 2))
                .contentShape(Circle())
            }.buttonStyle(.plain).accessibilityLabel(editing ? "Select menu key" : "Close radial menu")
        }
        .frame(width: Self.size, height: Self.size)
        .onContinuousHover { phase in
            if case .active(let p) = phase {
                hover = Self.hit(x: p.x - Self.size / 2, y: p.y - Self.size / 2)
            } else { hover = nil }
        }
    }

    private func wedge(_ action: RadialAction, slot: Int) -> some View {
        let radians = Double(slot) * .pi / 4
        let highlighted = (hover ?? selected) == slot
        let shape = Sector(index: slot)
        return Button { choose(slot) } label: {
            ZStack {
                shape.fill(highlighted ? Color.accentColor.opacity(0.23) : Color.primary.opacity(0.065))
                VStack(spacing: 4) {
                    Image(systemName: action.icon).font(.system(size: 19, weight: .medium))
                        .foregroundStyle(Color.accentColor)
                    Text(action.title).font(.callout.weight(.medium)).lineLimit(1).minimumScaleFactor(0.8)
                    if let key = layer.keys[slot], report.errors[slot] == nil {
                        Text(key.displayText).font(.caption.monospaced()).lineLimit(1)
                    }
                }.frame(width: 83).offset(x: 126 * sin(radians), y: -126 * cos(radians))
            }.frame(width: Self.size, height: Self.size).contentShape(shape)
        }.buttonStyle(.plain).accessibilityLabel(action.title)
            .accessibilityHint(editing ? "Select this menu position" : "Run in \(layer.space.rawValue)")
    }
}

final class RadialEditorWindow: NSWindow {
    override func close() {
        ChordRecorder.shared.stop()
        super.close()
    }
}

struct RadialEditor: View {
    let store: CommandStore
    let close: () -> Void
    @State private var draft: RadialLayer
    @State private var selected = 0

    @State private var showDial: Bool

    init(store: CommandStore, space: PanelWorkspace, dial: Bool = false, close: @escaping () -> Void) {
        _showDial = State(initialValue: dial && FocusKey.supports(space))
        self.store = store
        self.close = close
        _draft = State(initialValue: store.radial.layer(for: space))
    }

    var body: some View {
        let map = store.keymap.keymap
        let report = draft.analyze(map)
        let changed = draft != store.radial.layer(for: draft.space)
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Picker("Controls", selection: $showDial) {
                    Text("Radial Menu").tag(false)
                    if FocusKey.supports(draft.space) { Text("Focus Dial").tag(true) }
                }
                .labelsHidden().pickerStyle(.segmented).fixedSize()
                .onChange(of: showDial) { _, showing in
                    ChordRecorder.shared.stop()
                    selected = showing ? FocusKey.decrease.rawValue : 0
                }
                Spacer()
                Picker("Workspace", selection: Binding(get: { draft.space }, set: { space in
                    ChordRecorder.shared.stop()
                    draft = store.radial.layer(for: space)
                    if !FocusKey.supports(space) { showDial = false }
                    selected = showDial ? FocusKey.decrease.rawValue : 0
                })) {
                    ForEach(PanelWorkspace.allCases, id: \.self) { space in Text(space.rawValue).tag(space) }
                }.fixedSize().disabled(changed)
            }
            if showDial {
                dialPage(report)
            } else {
                radialPage(report)
            }
            notice(report).frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
            Divider()
            footer(changed, report)
        }
        .padding(22).frame(width: 802)
        .background(Color(nsColor: .windowBackgroundColor))
        .onDisappear { ChordRecorder.shared.stop() }
    }

    private func dialPage(_ report: RadialLayer.Report) -> some View {
        HStack(spacing: 24) {
            FocusDialPractice(map: store.keymap.keymap)
            VStack(alignment: .leading, spacing: 12) {
                Text("Controller keys").font(.headline)
                Text("Assign a key to each direction on a programmable dial, or use your keyboard. Send one press and release per tick.")
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                VStack(spacing: 0) {
                    ForEach(FocusKey.allCases) { key in
                        if key != .decrease { Divider() }
                        row(key.rawValue, report)
                    }
                }.padding(6).background(.background, in: RoundedRectangle(cornerRadius: 10))
                Button("Clear Dial Keys") {
                    ChordRecorder.shared.stop()
                    for key in FocusKey.allCases { draft.keys[key.rawValue] = nil }
                }.disabled(!FocusKey.allCases.contains { draft.keys[$0.rawValue] != nil })
            }
        }.frame(minHeight: 389)
    }

    private func radialPage(_ report: RadialLayer.Report) -> some View {
        HStack(spacing: 24) {
            RadialMenu(layer: draft, report: report, selected: selected, editing: true) { selected = $0 }
            VStack(spacing: 0) {
                row(8, report)
                ForEach(0..<8, id: \.self) { index in
                    Divider()
                    row(index, report)
                }
            }.padding(6).background(.background, in: RoundedRectangle(cornerRadius: 10))
        }
    }

    private func footer(_ changed: Bool, _ report: RadialLayer.Report) -> some View {
        HStack {
            if !showDial {
                Button("Restore Menu Defaults") {
                    ChordRecorder.shared.stop()
                    draft.actions = RadialLayer(draft.space).actions
                    for slot in 0...RadialLayer.opener { draft.keys[slot] = nil }
                }
            }
            Spacer()
            if changed { Button("Revert") { ChordRecorder.shared.stop(); draft = store.radial.layer(for: draft.space) } }
            Button("Cancel", action: close).keyboardShortcut(.cancelAction)
            Button("Save") {
                store.radial.save(draft, map: store.keymap.keymap)
                close()
            }.disabled(!report.errors.isEmpty || !draft.valid).keyboardShortcut(.defaultAction)
        }
    }

    private func row(_ index: Int, _ report: RadialLayer.Report) -> some View {
        let dialKey = FocusKey(rawValue: index)
        let title = dialKey?.title ?? draft.action(at: index)?.title ?? "Open or close menu"
        let issue = report.errors[index] ?? report.warnings[index]
        return HStack(spacing: 8) {
            if let dialKey {
                Image(systemName: dialKey.icon).frame(width: 24)
                Text(title).font(.body.weight(.medium))
            } else {
                Button { selected = index } label: {
                    Image(systemName: index == 8 ? "circle.grid.2x2" : "\(index+1).circle")
                        .font(.title3).frame(width: 24, height: 26)
                }.buttonStyle(.plain).accessibilityLabel("Locate \(title)")
                if index == 8 {
                    Text(title).font(.body.weight(.medium))
                } else {
                    Picker("Action \(index + 1)", selection: Binding(get: { draft.actions[index] }, set: { value in
                        selected = index
                        draft.actions[index] = value
                    })) {
                        ForEach(RadialAction.choices(draft.space)) { item in
                            Label(item.title, systemImage: item.icon).tag(item.id)
                        }
                    }.labelsHidden().frame(width: 160)
                }
            }
            Spacer(minLength: 0)
            KeySlot(id: "radial.\(draft.space.rawValue).\(index)", chord: draft.keys[index], conflict: issue,
                    accessibilityName: "Shortcut for \(title)",
                    onSet: { chord in selected = index; draft.keys[index] = chord },
                    onClear: { selected = index; draft.keys[index] = nil })
                .environment(\.comboKey, nil)
        }
        .padding(.horizontal, 8).frame(height: 41)
        .background(Color.accentColor.opacity(selected == index ? 0.13 : 0), in: RoundedRectangle(cornerRadius: 6))
    }

    @ViewBuilder private func notice(_ report: RadialLayer.Report) -> some View {
        if let error = report.errors[selected] ?? report.errors.sorted(by: { $0.key < $1.key }).first?.value {
            Label(error, systemImage: "exclamationmark.octagon").foregroundStyle(.red)
        } else if let warning = report.warnings[selected] ?? report.warnings.sorted(by: { $0.key < $1.key }).first?.value {
            Label(warning, systemImage: "exclamationmark.triangle")
        } else if showDial {
            Text("Link a selection, then use Next slider or Previous slider to start. The dial clears when the link changes. Save before switching workspaces.")
                .font(.callout).foregroundStyle(.secondary)
        } else {
            Text("Choose a position, then change its action or record a shortcut with +. Keys work in this workspace even when the menu is closed. Save before switching workspaces.")
                .font(.callout).foregroundStyle(.secondary)
        }
    }
}
