import AppKit
import SwiftUI

struct SynthBackground: View {
    var body: some View { Synth.abyss.ignoresSafeArea() }
}

struct ControlGroupSurface<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Synth.Radius.container, style: .continuous)
        content
            .background(Synth.panel)
            .clipShape(shape)
            .overlay(shape.strokeBorder(Synth.gridLine, lineWidth: 0.5).allowsHitTesting(false))
    }
}

struct ScreenHeader: View {
    let title: String
    var readout: String?

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(title).font(.title.bold()).accessibilityAddTraits(.isHeader)
            if let readout { Text(readout).font(.callout).foregroundStyle(.secondary) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct SettingsSection<Content: View>: View {
    let title: String
    var systemImage: String? = nil
    var footer: String?
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionTitle(title: title, systemImage: systemImage).padding(.leading, 4)
            ControlGroupSurface {
                VStack(alignment: .leading, spacing: 0) { content }
            }
            if let footer {
                Text(footer).font(.callout).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true).padding(.horizontal, 6)
            }
        }
    }
}

struct SettingRow<Control: View>: View {
    let title: String
    var detail: String?
    @ViewBuilder var control: Control

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                SettingText(title: title, detail: detail).frame(minWidth: 200, alignment: .leading)
                Spacer(minLength: 4)
                control.fixedSize(horizontal: true, vertical: false)
            }
            VStack(alignment: .leading, spacing: 8) {
                SettingText(title: title, detail: detail)
                control
            }
        }
        .padding(.horizontal, Synth.rowInset)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .bottom) { Divider().padding(.leading, Synth.rowInset) }
    }
}

struct SettingText: View {
    let title: String
    var detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(title).font(.body.weight(.medium))
            if let detail {
                Text(detail).font(.callout).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

struct SectionTitle: View {
    let title: String
    var systemImage: String?

    var body: some View {
        HStack(spacing: 8) {
            if let systemImage {
                Image(systemName: systemImage).frame(width: 16).foregroundStyle(.secondary).accessibilityHidden(true)
            }
            Text(title)
        }.font(.headline).accessibilityAddTraits(.isHeader)
    }
}

extension Synth {
    static var rowDivider: Color { gridLine }
    static let rowInset: CGFloat = 16
}

struct KeyCap: View {
    enum State { case assigned, empty, recording, conflict }

    let text: String
    var state: State = .assigned
    var minWidth: CGFloat = 36

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 7, style: .continuous)
        let highlight = state == .conflict ? Synth.error : Synth.teal
        HStack(spacing: 3) {
            if state == .empty {
                Image(systemName: "plus").foregroundStyle(.secondary)
            } else {
                if state == .conflict {
                    Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Synth.error)
                }
                Text(text).font(.system(size: 12, weight: .medium, design: .rounded))
                    .lineLimit(1).minimumScaleFactor(0.84)
            }
        }
        .foregroundStyle(.primary)
        .padding(.horizontal, 6)
        .frame(minWidth: minWidth, minHeight: 28)
        .background(state == .empty ? Color.clear : highlight.opacity(state == .recording ? 0.21 : 0.09), in: shape)
        .overlay(shape.strokeBorder(state == .empty ? Synth.gridLine : highlight.opacity(0.6),
                                    lineWidth: state == .recording ? 2 : 0.7))
        .contentShape(shape)
    }
}

struct NumberFieldStyle: TextFieldStyle {
    var width: CGFloat? = nil

    func _body(configuration: TextField<Self._Label>) -> some View {
        configuration.textFieldStyle(.roundedBorder)
            .font(.body.monospacedDigit()).multilineTextAlignment(.trailing)
            .frame(width: width)
    }
}

struct SelectionMenu<Item: Hashable>: View {
    struct Group {
        let title: String?
        let items: [Item]
    }

    let title: String
    let accessibilityLabel: String
    let groups: [Group]
    let selection: Item?
    let itemTitle: (Item) -> String
    let onSelect: (Item) -> Void


    init(title: String, accessibilityLabel: String, items: [Item], selection: Item?,
         itemTitle: @escaping (Item) -> String, onSelect: @escaping (Item) -> Void) {
        self.init(title: title, accessibilityLabel: accessibilityLabel, groups: [Group(title: nil, items: items)],
                  selection: selection, itemTitle: itemTitle, onSelect: onSelect)
    }

    init(title: String, accessibilityLabel: String, groups: [Group], selection: Item?,
         itemTitle: @escaping (Item) -> String, onSelect: @escaping (Item) -> Void) {
        self.title = title
        self.accessibilityLabel = accessibilityLabel
        self.groups = groups
        self.selection = selection
        self.itemTitle = itemTitle
        self.onSelect = onSelect
    }

    var body: some View {
        Menu {
            ForEach(groups.indices, id: \.self) { index in
                let group = groups[index]
                if let heading = group.title {
                    Section(heading) { choices(group) }
                } else {
                    choices(group)
                }
            }
        } label: {
            Text(title).lineLimit(1)
        }
        .accessibilityLabel(accessibilityLabel)
        .accessibilityValue(title)
    }

    private func choices(_ group: Group) -> some View {
        ForEach(group.items, id: \.self) { item in
            Button { onSelect(item) } label: {
                if item == selection {
                    Label(itemTitle(item), systemImage: "checkmark")
                } else {
                    Text(itemTitle(item))
                }
            }
        }
    }
}

/// Native menu anchor for the command editor.
@MainActor
final class MenuAnchor {
    struct Entry {
        let title: String
        let isChecked: Bool
        let action: () -> Void
    }

    struct Section {
        let title: String?
        let entries: [Entry]
    }

    weak var view: NSView?

    func popUp(_ sections: [Section]) {
        guard let view else { return }
        let menu = NSMenu()
        menu.autoenablesItems = false
        // Miami's menus are always dark; Galerist's follow the app.
        menu.appearance = ThemeController.windowAppearance
        for (index, section) in sections.enumerated() {
            if index > 0 { menu.addItem(.separator()) }
            if let title = section.title {
                let header = NSMenuItem(title: title, action: nil, keyEquivalent: "")
                header.isEnabled = false
                menu.addItem(header)
            }
            for entry in section.entries {
                let item = ClosureMenuItem(title: entry.title, handler: entry.action)
                item.state = entry.isChecked ? .on : .off
                menu.addItem(item)
            }
        }
        menu.minimumWidth = view.bounds.width
        let below = NSPoint(x: 0, y: view.isFlipped ? view.bounds.height + 4 : -4)
        menu.popUp(positioning: nil, at: below, in: view)
    }
}

/// An NSMenuItem that runs a closure.
final class ClosureMenuItem: NSMenuItem {
    private let handler: () -> Void

    init(title: String, handler: @escaping () -> Void) {
        self.handler = handler
        super.init(title: title, action: #selector(run), keyEquivalent: "")
        target = self
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    @objc private func run() { handler() }
}

/// The AppKit view behind a button that pops a `MenuAnchor` menu.
struct MenuAnchorView: NSViewRepresentable {
    let anchor: MenuAnchor

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        anchor.view = view
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        anchor.view = nsView
    }
}

/// Keep keyboard increments, direct manipulation and the value display in sync.
struct AdjustmentSlider: View {
    @Binding var value: Double
    let range: ClosedRange<Double>
    var step: Double?
    let readout: String
    var accessibilityLabel: String
    var lowLabel: String?
    var highLabel: String?

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            VStack(spacing: 2) {
                Slider(value: Binding(get: { value }, set: { newValue in
                    let snapped = step.flatMap { $0 > 0 ? (newValue / $0).rounded() * $0 : nil } ?? newValue
                    value = min(range.upperBound, max(range.lowerBound, snapped))
                }), in: range)
                .accessibilityLabel(accessibilityLabel)
                .accessibilityValue(readout)
                .help(readout)
                if lowLabel != nil || highLabel != nil {
                    HStack {
                        Text(lowLabel ?? "")
                        Spacer()
                        Text(highLabel ?? "")
                    }.font(.subheadline).foregroundStyle(.secondary).accessibilityHidden(true)
                }
            }.frame(width: 188)
            Text(readout).monospacedDigit().frame(minWidth: 60, minHeight: 22, alignment: .trailing)
                .accessibilityHidden(true)
            if let step, step > 0 {
                Stepper(accessibilityLabel, value: $value, in: range, step: step)
                    .labelsHidden().accessibilityValue(readout)
            }
        }
    }
}

struct StatusPill: View {
    enum Tone { case good, waiting, off }
    let text: String
    let systemImage: String
    var tone: Tone

    var body: some View {
        Label(text, systemImage: systemImage)
            .font(.callout.weight(.medium))
            .foregroundStyle(tone == .good ? Color.primary : Color.secondary)
    }
}

/// Big monospaced value with its unit, as in the overlay and summaries.
struct ValueReadout: View {
    let value: String
    var unit: String?
    var size: CGFloat = 34
    var accent: Color = Synth.teal

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 4) {
            Text(value)
                .font(SynthFont.font(.mono, size: size, weight: .semibold))
                .monospacedDigit()
                .foregroundStyle(Synth.ice)
                .shadow(color: .clear, radius: 8)
            if let unit, !unit.isEmpty {
                Text(unit)
                    .font(SynthFont.font(.mono, size: size * 0.44, weight: .semibold))
                    .foregroundStyle(accent)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Window chrome

/// Makes the hosting window full-size content with a transparent title bar,
/// so the Synth top bar sits beside the traffic lights.
struct SynthWindowChrome: NSViewRepresentable {
    /// Called once with the hosting window after it is configured.
    var onConfigure: ((NSWindow) -> Void)? = nil

    final class Coordinator {
        weak var configuredWindow: NSWindow?
        var configuredTheme: AppTheme?
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        DispatchQueue.main.async { configure(view.window, coordinator: context.coordinator) }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        DispatchQueue.main.async { configure(nsView.window, coordinator: context.coordinator) }
    }

    private func configure(_ window: NSWindow?, coordinator: Coordinator) {
        guard let window else { return }
        if coordinator.configuredWindow === window {
            // Same window: only a theme change needs its colours again.
            if coordinator.configuredTheme != Synth.theme { applyTheme(to: window, coordinator: coordinator) }
            return
        }
        coordinator.configuredWindow = window
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.styleMask.insert(.fullSizeContentView)
        // The SwiftUI toolbar (background hidden) makes the title bar 52 pt
        // tall so the traffic lights sit centred in the header row.
        window.toolbarStyle = .unified
        window.titlebarSeparatorStyle = .none
        // Dragging works from the title bar row; moving by the background
        // would compete with clicks on SwiftUI controls.
        window.isMovableByWindowBackground = false
        window.isOpaque = true
        applyTheme(to: window, coordinator: coordinator)
        // No text field starts focused: keystrokes must never land in a step field by accident.
        window.makeFirstResponder(nil)
        window.initialFirstResponder = nil
        onConfigure?(window)
    }

    /// Miami: always dark on the abyss colour. Galerist: the page colour, and
    /// the window follows the app's light/dark appearance.
    private func applyTheme(to window: NSWindow, coordinator: Coordinator) {
        coordinator.configuredTheme = Synth.theme
        window.backgroundColor = .windowBackgroundColor
        window.appearance = ThemeController.windowAppearance
    }
}
