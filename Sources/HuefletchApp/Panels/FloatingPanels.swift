import AppKit
import Observation
import SwiftUI
import HuefletchCore

/// A floating, non-activating panel: Lightroom stays the active app while it
/// is used. It is dragged by its background and remembers where it was left.
@MainActor
final class SynthPanel: NSPanel {
    /// The Key Reference search field needs keyboard focus; the Palette does not.
    var allowsKey = false
    override var canBecomeKey: Bool { allowsKey }
    override var canBecomeMain: Bool { false }
}

/// Lets the first click in an inactive panel act immediately, and tells
/// its owner when the SwiftUI content changes size.
final class FirstMouseHostingView<Content: View>: NSHostingView<Content> {
    /// Called when the content's ideal size may have changed (a row came or went).
    var onContentSizeChange: (() -> Void)?

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func invalidateIntrinsicContentSize() {
        super.invalidateIntrinsicContentSize()
        onContentSizeChange?()
    }
}

@MainActor
private final class PanelHost {
    let panel: SynthPanel
    private let positionKey: String
    private var moveObserver: MainObservation?
    private let hosting: FirstMouseHostingView<AnyView>
    /// Builds the panel's SwiftUI root; called again after a theme change.
    private let makeContent: () -> AnyView

    init(positionKey: String, allowsKey: Bool, content makeContent: @escaping () -> AnyView) {
        self.positionKey = positionKey
        self.makeContent = makeContent
        let hosting = FirstMouseHostingView(rootView: AnyView(ThemedPanelRoot(theme: Synth.theme, content: makeContent())))
        self.hosting = hosting
        hosting.sizingOptions = [.intrinsicContentSize]
        let panel = SynthPanel(
            contentRect: NSRect(x: 0, y: 0, width: 320, height: 300),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: true
        )
        panel.allowsKey = allowsKey
        panel.becomesKeyOnlyIfNeeded = true
        panel.level = .floating
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.isMovableByWindowBackground = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.appearance = ThemeController.windowAppearance
        panel.isExcludedFromWindowsMenu = true
        panel.contentView = hosting
        self.panel = panel
        moveObserver = MainObservation(NSWindow.didMoveNotification, object: panel) { [weak self] in
            self?.savePosition()
        }
        hosting.onContentSizeChange = { [weak self] in
            // After the layout pass that reported it, not inside it.
            Task { @MainActor in self?.fitToContent() }
        }
    }

    /// Draws the content again in the current theme (colours, fonts and
    /// corners are read when the views are built), keeping the top edge.
    func rebuild() {
        panel.appearance = ThemeController.windowAppearance
        hosting.rootView = AnyView(ThemedPanelRoot(theme: Synth.theme, content: makeContent()))
        fitToContent()
        panel.invalidateShadow()
    }

    /// Follows the content's size while the panel is up, keeping its top
    /// edge in place (e.g. the Palette's mask hint appearing).
    private func fitToContent() {
        guard panel.isVisible, let content = panel.contentView else { return }
        let size = content.fittingSize
        let frame = panel.frame
        guard size.width > 0, size.height > 0,
              abs(size.height - frame.height) > 0.5 || abs(size.width - frame.width) > 0.5 else { return }
        var next = NSRect(x: frame.minX, y: frame.maxY - size.height, width: size.width, height: size.height)
        // A taller layout may otherwise grow below the dock on a tool switch.
        if let visible = panel.screen?.visibleFrame {
            next.origin.y = max(visible.minY, min(next.minY, visible.maxY - size.height))
            next.origin.x = max(visible.minX, min(next.minX, visible.maxX - size.width))
        }
        panel.setFrame(next, display: true)
    }

    private var savedOrigin: NSPoint? {
        guard let value = UserDefaults.standard.string(forKey: positionKey) else { return nil }
        let point = NSPointFromString(value)
        // Ignore a position on a monitor that is no longer connected.
        return NSScreen.screens.contains { $0.frame.insetBy(dx: -20, dy: -20).contains(point) } ? point : nil
    }

    private func savePosition() {
        guard panel.isVisible else { return }
        UserDefaults.standard.set(NSStringFromPoint(panel.frame.origin), forKey: positionKey)
    }

    func resetPosition() {
        UserDefaults.standard.removeObject(forKey: positionKey)
    }

    /// Shows the panel at its saved place, or at `fallback` (a top-left point).
    func show(fallbackTopLeft fallback: NSPoint, atPointer: Bool = false) {
        panel.contentView?.layoutSubtreeIfNeeded()
        let size = panel.contentView?.fittingSize ?? panel.frame.size
        var origin = (atPointer ? nil : savedOrigin) ?? NSPoint(x: fallback.x, y: fallback.y - size.height)
        let point = atPointer ? NSEvent.mouseLocation : NSPoint(x: origin.x + 10, y: origin.y + 10)
        if let screen = NSScreen.screens.first(where: { $0.frame.contains(point) }) ?? NSScreen.main {
            let visible = screen.visibleFrame
            origin.x = min(max(origin.x, visible.minX), visible.maxX - size.width)
            origin.y = min(max(origin.y, visible.minY), visible.maxY - size.height)
        }
        panel.setFrame(NSRect(origin: origin, size: size), display: true)
        panel.orderFrontRegardless()
    }

    func hide() {
        panel.orderOut(nil)
    }
}

/// Shows the Palette and the Key Reference when the store asks for them.
@MainActor
final class FloatingPanels {
    static let shared = FloatingPanels()

    private weak var store: CommandStore?
    private var basic: PanelHost?
    private var detached = [String: PanelHost]()
    private var editor: NSWindow?
    private var precision: PrecisionWindow?
    private var radial: PanelHost?
    private var radialEditor: NSWindow?
    private var profiles: NSWindow?
    private var diagnostics: NSWindow?
    private var midiWindow: MIDISetupWindow?
    private var radialFocus: MainObservation?
    private var radialTimeout: Task<Void, Never>?
    private var focusObserver: MainObservation?
    private var palette: PanelHost?
    private var keyReference: PanelHost?
    private var isPreviewingPalette = false
    private var themeObserver: MainObservation?

    /// Called at launch from the menu bar item; later calls do nothing.
    func attach(_ store: CommandStore) {
        guard self.store == nil else { return }
        self.store = store
        observe()
        sync()
        // Miami ↔ Galerist: the panels are rebuilt in the new look at once,
        // even while they are on screen.
        themeObserver = MainObservation(.synthThemeDidChange) { [weak self] in
            self?.rebuildForTheme()
        }
    }

    private func rebuildForTheme() {
        radial?.rebuild()
        basic?.rebuild()
        for host in detached.values { host.rebuild() }
        palette?.rebuild()
        keyReference?.rebuild()
    }

    func closeRadial() {
        radialTimeout?.cancel()
        radialTimeout = nil
        radialFocus = nil
        radial?.hide()
        radial = nil
    }

    func toggleRadial(_ owner: CommandStore, space: PanelWorkspace) {
        if radial != nil { closeRadial(); return }
        attach(owner)
        let layer = owner.radial.layer(for: space)
        let report = layer.analyze(owner.keymap.keymap)
        let revision = owner.layerRevision
        let menu = PanelHost(positionKey: "org.huefletch.radial-origin", allowsKey: false) {
            AnyView(RadialMenu(layer: layer, report: report, selected: nil, editing: false) { [weak self, weak owner] slot in
                if slot == RadialLayer.opener { self?.closeRadial() }
                else { owner?.runRadial(slot, revision: revision) }
            })
        }
        radial = menu
        let point = NSEvent.mouseLocation
        let radius = RadialMenu.size / 2
        menu.show(fallbackTopLeft: NSPoint(x: point.x - radius, y: point.y + radius), atPointer: true)
        radialFocus = MainObservation(NSWorkspace.didActivateApplicationNotification,
                                      center: NSWorkspace.shared.notificationCenter) { [weak self] in
            let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier
            if front != LightroomLifecycle.bundleIdentifier && front != Bundle.main.bundleIdentifier {
                self?.closeRadial()
            }
        }
        radialTimeout = Task { [weak self] in
            do { try await Task.sleep(for: .seconds(15)) } catch { return }
            if !Task.isCancelled { self?.closeRadial() }
        }
    }

    var hasPanelEditor: Bool {
        editor?.isVisible == true || radialEditor?.isVisible == true || precision?.isVisible == true
    }

    func showMIDI(_ owner: CommandStore) {
        if let midiWindow, midiWindow.isVisible {
            NSApp.activate()
            midiWindow.makeKeyAndOrderFront(nil)
            return
        }
        let window = MIDISetupWindow(contentRect: .zero, styleMask: [.titled, .closable],
                                     backing: .buffered, defer: false)
        midiWindow = window
        window.title = "MIDI Controller"
        window.isReleasedWhenClosed = false
        window.dial = owner.midi
        owner.midi.open(owner)
        let host = NSHostingView(rootView: MIDISetupView(dial: owner.midi, map: owner.keymap.keymap) {
            [weak window] in window?.close()
        })
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.center()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func showDiagnostics(_ owner: CommandStore) {
        if let diagnostics, diagnostics.isVisible {
            NSApp.activate()
            diagnostics.makeKeyAndOrderFront(nil)
            return
        }
        let window = DiagnosticsWindow(contentRect: .zero, styleMask: [.titled, .closable, .miniaturizable],
                                       backing: .buffered, defer: false)
        diagnostics = window
        window.title = "Huefletch Diagnostics"
        window.isReleasedWhenClosed = false
        let view = DiagnosticsView(store: owner) { [weak window] in window?.close() }
        let host = NSHostingView(rootView: view)
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.center()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func showProfiles(_ owner: CommandStore) {
        closeRadial()
        if let profiles, profiles.isVisible {
            NSApp.activate()
            profiles.makeKeyAndOrderFront(nil)
            return
        }
        let window = NSWindow(contentRect: .zero, styleMask: [.titled, .closable],
                              backing: .buffered, defer: false)
        profiles = window
        window.title = "Panel Profiles"
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: PanelProfilesView(store: owner) { [weak window] in window?.close() })
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.center()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func editRadial(_ owner: CommandStore, dial: Bool = false) {
        closeRadial()
        if let radialEditor, radialEditor.isVisible {
            NSApp.activate()
            radialEditor.makeKeyAndOrderFront(nil)
            return
        }
        let window = RadialEditorWindow(contentRect: .zero, styleMask: [.titled, .closable],
                                        backing: .buffered, defer: false)
        radialEditor = window
        window.title = "Workspace Shortcuts"
        window.isReleasedWhenClosed = false
        let space = owner.radialWorkspace ?? owner.layouts.workspace
        let view = RadialEditor(store: owner, space: dial && !FocusKey.supports(space) ? .develop : space, dial: dial) {
            [weak window] in window?.close()
        }
        let host = NSHostingView(rootView: view)
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.center()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func editNumber(_ owner: CommandStore, parameter: String? = nil) {
        let session = owner.basic
        let controls = owner.layouts.current.parameters
        guard session.canRunTool, let id = parameter ?? controls.first, controls.contains(id),
              let reading = session.readings[id] else { return }
        if let precision, precision.isVisible, precision.draft?.revision == session.revision {
            NSApp.activate()
            precision.makeKeyAndOrderFront(nil)
            precision.draft?.select(id, in: session)
            return
        }
        precision?.close()
        let window = PrecisionWindow(contentRect: .zero, styleMask: [.titled, .closable],
                                     backing: .buffered, defer: false)
        precision = window
        window.title = "Enter Precise Value"
        window.isReleasedWhenClosed = false
        window.level = .floating
        let draft = PrecisionDraft(id: id, controls: controls, reading: reading, revision: session.revision)
        window.draft = draft
        window.owner = owner
        let host = NSHostingView(rootView: PrecisionEditor(store: owner, draft: draft, sample: false) {
            [weak window] in window?.close()
        })
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.center()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func editLayouts(_ owner: CommandStore) {
        if editor == nil {
            let window = NSWindow(contentRect: .zero, styleMask: [.titled, .closable],
                                  backing: .buffered, defer: false)
            window.title = "Huefletch Layouts"
            window.isReleasedWhenClosed = false
            editor = window
        }
        guard let editor else { return }
        if !editor.isVisible {
            let view = LayoutEditor(layouts: owner.layouts) { [weak editor] in editor?.close() }
            let host = NSHostingView(rootView: view)
            editor.contentView = host
            editor.setContentSize(host.fittingSize)
            editor.center()
        }
        NSApp.activate()
        editor.makeKeyAndOrderFront(nil)
    }

    func showBasic(_ owner: CommandStore) {
        attach(owner)
        if basic == nil {
            basic = PanelHost(positionKey: "org.huefletch.basic-origin", allowsKey: false) {
                AnyView(BasicPanel(store: owner))
            }
            focusObserver = MainObservation(NSWorkspace.didActivateApplicationNotification,
                                             center: NSWorkspace.shared.notificationCenter) { [weak owner] in
                let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier
                if front != LightroomLifecycle.bundleIdentifier && front != Bundle.main.bundleIdentifier {
                    owner?.basic.stop("Focus changed. Relink the photo.")
                }
            }
        }
        let pointer = NSEvent.mouseLocation
        basic?.show(fallbackTopLeft: NSPoint(x: pointer.x + 20, y: pointer.y + 60))
        syncDetached()
    }

    /// Detached views share the owner's link and never start their own timer.
    func syncDetached() {
        guard let store, let basic, basic.panel.isVisible else { return }
        let layout = store.layouts.current
        let prefix = "org.huefletch.row.\(layout.id.uuidString)."
        let desired = Set(layout.detached.map { prefix + $0 })
        for key in Array(detached.keys) where !desired.contains(key) {
            detached.removeValue(forKey: key)?.hide()
        }
        let frame = basic.panel.frame
        let visible = basic.panel.screen?.visibleFrame ?? frame
        let x = frame.maxX + 336 <= visible.maxX ? frame.maxX + 10 : frame.minX - 336
        for (index, row) in layout.rows.filter({ layout.detached.contains($0) }).enumerated() {
            let key = prefix + row
            guard detached[key] == nil else { continue }
            let host = PanelHost(positionKey: key, allowsKey: false) {
                AnyView(BasicPanel(store: store, detachedRow: row, ownerID: layout.id))
            }
            detached[key] = host
            let y = min(visible.maxY, max(frame.maxY, visible.minY + 145 * CGFloat(desired.count)))
            host.show(fallbackTopLeft: NSPoint(x: x, y: y - 140 * CGFloat(index)))
        }
    }

    func closeBasic() {
        precision?.close()
        store?.basic.stop()
        basic?.hide()
        for host in detached.values { host.hide() }
        detached.removeAll()
    }

    func previewPalette() {
        guard store != nil else { return }
        isPreviewingPalette = true
        showPalette()
    }

    func closePalette() {
        isPreviewingPalette = false
        store?.closePalette()
        palette?.hide()
    }

    func resetPalettePosition() {
        palette?.resetPosition()
        if palette?.panel.isVisible == true { showPalette() }
    }

    func resetKeyReferencePosition() {
        keyReference?.resetPosition()
        if keyReference?.panel.isVisible == true { showKeyReference() }
    }

    private func observe() {
        guard let store else { return }
        withObservationTracking {
            _ = store.isPaletteOpen
            _ = store.isKeyReferenceVisible
        } onChange: { [weak self] in
            Task { @MainActor in
                self?.sync()
                self?.observe()
            }
        }
    }

    private func sync() {
        guard let store else { return }
        if store.isPaletteOpen || isPreviewingPalette {
            if palette?.panel.isVisible != true { showPalette() }
        } else {
            palette?.hide()
        }
        if store.isKeyReferenceVisible {
            if keyReference?.panel.isVisible != true { showKeyReference() }
        } else {
            keyReference?.hide()
        }
    }

    private func showPalette() {
        guard let store else { return }
        if palette == nil {
            palette = PanelHost(positionKey: "org.huefletch.palette-origin", allowsKey: false) {
                AnyView(ComboKeyRoot(store: store) { PaletteView(store: store) })
            }
        }
        // At the pointer, slightly offset so the cursor sits over the first tools.
        let pointer = NSEvent.mouseLocation
        palette?.show(fallbackTopLeft: NSPoint(x: pointer.x - 40, y: pointer.y + 30))
    }

    private func showKeyReference() {
        guard let store else { return }
        if keyReference == nil {
            keyReference = PanelHost(positionKey: "org.huefletch.key-reference-origin", allowsKey: true) {
                AnyView(ComboKeyRoot(store: store) { KeyReferenceView(store: store) })
            }
        }
        let visible = (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame ?? .zero
        keyReference?.show(fallbackTopLeft: NSPoint(x: visible.maxX - 360, y: visible.maxY - 40))
    }
}

/// The outermost view of a floating panel. Panels are always dark (they sit
/// over Lightroom's dark interface), so the theme tokens resolve to their dark
/// side: Miami's neon, or Galerist's charcoal greys. A new theme gives the
/// content a new identity, so every view is built again in the new look.
private struct ThemedPanelRoot: View {
    let theme: AppTheme
    let content: AnyView

    var body: some View {
        content
            .id(theme)
            .synthColorSchemeEnvironment()
    }
}

/// The root of a floating panel: hands its views the current Combo Key, so
/// combos read "Tab + K" and follow a change of Combo Key.
private struct ComboKeyRoot<Content: View>: View {
    let store: CommandStore
    @ViewBuilder let content: Content

    var body: some View {
        content.environment(\.comboKey, store.keymap.keymap.systemKeys.comboKey)
    }
}

/// Moves the panel when its title bar is dragged. SwiftUI content does not
/// hand clicks to the window background, so `isMovableByWindowBackground`
/// alone never starts a drag; this view starts it itself.
struct WindowDragArea: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { DragView() }
    func updateNSView(_ nsView: NSView, context: Context) {}

    final class DragView: NSView {
        override var mouseDownCanMoveWindow: Bool { true }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
        override func mouseDown(with event: NSEvent) { window?.performDrag(with: event) }
    }
}

/// A regular material keeps reference panels distinct from the photo.
struct PanelChrome<Content: View>: View {
    let title: String
    var subtitle: String?
    let trailing: AnyView?
    @ViewBuilder var content: Content
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Group {
                    Image(systemName: "line.3.horizontal").foregroundStyle(.secondary).accessibilityHidden(true)
                    Text(title).font(.headline).accessibilityAddTraits(.isHeader)
                    if let subtitle { Text(subtitle).font(.callout).foregroundStyle(.secondary).lineLimit(1) }
                }.allowsHitTesting(false)
                Spacer(minLength: 4)
                trailing
            }
            .padding(.leading, 14)
            .padding(.trailing, 8)
            .frame(height: 40)
            .background(WindowDragArea().help("Drag to move"))
            Divider()
            content
        }
        .background {
            if reduceTransparency { Synth.abyss } else { Rectangle().fill(.regularMaterial) }
        }
        .clipShape(shape)
        .overlay(shape.strokeBorder(Synth.gridLine, lineWidth: 0.75).allowsHitTesting(false))
    }
}

struct PanelCellButtonStyle: ButtonStyle {
    var fill: Color = .clear

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? Synth.teal.opacity(0.18) : fill,
                        in: RoundedRectangle(cornerRadius: 8))
    }
}

extension View {
    func panelCaps(_ size: CGFloat = 10, color: Color = Synth.steel, weight: Font.Weight = .medium,
                   tracking: CGFloat = 0) -> some View {
        font(.system(size: max(11, size), weight: weight)).foregroundStyle(color)
    }
}
