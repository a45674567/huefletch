import AppKit
import SwiftUI
import HuefletchCore

/// Development aid: renders the setup guide, the General plug-in, updates and
/// support sections (with "Stay in touch" before and after a sign-up) and the
/// menu bar window to PNG files without opening any window, installing the
/// event tap, connecting to Lightroom or sending anything (nothing is
/// installed or saved either). Run the app binary with
/// `HUEFLETCH_RENDER_SETUP=<folder>`.
///
/// `<folder>/themes/{miami,galerist-light,galerist-dark}/` also gets every
/// main-window screen at full length (header and tabs drawn above it), the
/// Develop Commands tab, the setup guide, the menu bar window and the
/// "Stay in touch" sheet (editing, error, success, and as opened from About &
/// Support) and the update window (`update-*`) in each look. The stored theme is not changed. Native AppKit
/// controls (stepper, slider, text field) show as ImageRenderer placeholders.
@MainActor
enum OnboardingSnapshots {
    static func render(to directory: URL) {
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let store = CommandStore()
        if ProcessInfo.processInfo.environment["HUEFLETCH_SETUP_ONLY"] == "1" {
            capture(OnboardingView(store: store), width: 620, name: "setup-light", to: directory, scheme: .light)
            capture(OnboardingView(store: store), width: 620, name: "setup-dark", to: directory, scheme: .dark)
            let tabs = UserDefaults(suiteName: "huefletch.snapshots")!
            for scheme in [ColorScheme.light, .dark] {
                let suffix = scheme == .dark ? "dark" : "light"
                ThemeController.apply(.galerist, appearance: scheme == .dark ? .dark : .light, notify: false)
                for section in MainSection.allCases {
                    tabs.set(ModuleTab.sliders.rawValue, forKey: Navigation.moduleTabKey(.develop))
                    capture(MainWindowSnapshot(store: store, section: section, defaults: tabs),
                            width: 960, name: "\(section.rawValue)-\(suffix)", to: directory, scheme: scheme)
                }
                for tab in [ModuleTab.keyboard, .commands] {
                    tabs.set(tab.rawValue, forKey: Navigation.moduleTabKey(.develop))
                    capture(MainWindowSnapshot(store: store, section: .develop, defaults: tabs),
                            width: 960, name: "\(tab.rawValue)-\(suffix)", to: directory, scheme: scheme)
                }
                let panels = HStack(alignment: .top, spacing: 20) {
                    PaletteView(store: store, preview: .init(masking: true, held: .add))
                    KeyReferenceView(store: store)
                }.padding(20).background(Color(white: 0.35))
                capture(panels, width: 730, name: "panels-\(suffix)", to: directory, scheme: scheme)
                capture(PreferencesWindow(store: store), width: 780, name: "settings-\(suffix)", to: directory, scheme: scheme)
                capture(ProfileTools(store: store), width: 480, name: "profile-\(suffix)", to: directory, scheme: scheme)
                if let exposure = ParameterCatalog.all.first(where: { $0.id == "Exposure" && $0.scope == .develop }) {
                    capture(StepEditor(store: store, descriptor: exposure), width: 340, name: "step-\(suffix)", to: directory, scheme: scheme)
                }
                let basic: [String: BasicCoordinator.Reading] = [
                    "Exposure": .init(value: 0.25, minimum: -5, maximum: 5),
                    "Contrast": .init(value: 18, minimum: -100, maximum: 100),
                    "Highlights": .init(value: -30, minimum: -100, maximum: 100),
                    "Shadows": .init(value: 26, minimum: -100, maximum: 100)
                ]
                capture(BasicPanel(store: store, preview: basic), width: 334, name: "basic-\(suffix)", to: directory, scheme: scheme)
                if let color = store.layouts.choices(for: .develop).first(where: { $0.rows == ["@Mixer", "@Grade"] }) {
                    var example = color
                    example.channel = .blue
                    var values = [String: BasicCoordinator.Reading]()
                    for (id, value) in zip(example.mixer.controls, [-14.0, 23.0, -8.0]) {
                        values[id] = .init(value: value, minimum: -100, maximum: 100)
                    }
                    values[example.grade.controls[0]] = .init(value: 38, minimum: 0, maximum: 360)
                    values[example.grade.controls[1]] = .init(value: 55, minimum: 0, maximum: 100)
                    values[example.grade.controls[2]] = .init(value: 12, minimum: -100, maximum: 100)
                    capture(BasicPanel(store: store, preview: values, sample: example), width: 334,
                            name: "color-\(suffix)", to: directory, scheme: scheme)
                    example.detached = ["@Grade"]
                    capture(BasicPanel(store: store, preview: values, detachedRow: "@Grade",
                                       ownerID: example.id, sample: example), width: 316,
                            name: "grading-\(suffix)", to: directory, scheme: scheme)
                }
                for (space, tool, name) in [(PanelWorkspace.develop, "preset", "presets"), (.crop, "compose", "composition")] {
                    if let layout = store.layouts.choices(for: space).first(where: { $0.panelTool == tool }) {
                        var data = basic
                        data["straightenAngle"] = .init(value: 0, minimum: -45, maximum: 45)
                        capture(BasicPanel(store: store, preview: data, sample: layout), width: 334,
                                name: "\(name)-\(suffix)", to: directory, scheme: scheme)
                    }
                }
                if let curve = store.layouts.choices(for: .develop).first(where: { $0.rows == ["@Curve"] }) {
                    var data = [String: BasicCoordinator.Reading]()
                    for (id, value) in zip(curve.parameters, [-24.0, -53.0, 42.0, 19.0]) {
                        data[id] = .init(value: value, minimum: -100, maximum: 100)
                    }
                    capture(BasicPanel(store: store, preview: data, sample: curve), width: 334,
                            name: "curve-\(suffix)", to: directory, scheme: scheme)
                }
                let precision = PrecisionDraft(id: "Exposure", controls: BasicCoordinator.controls,
                                               reading: .init(value: 0.25, minimum: -5, maximum: 5), revision: UUID())
                precision.text = "0.35"
                capture(PrecisionEditor(store: store, draft: precision, sample: true, close: {}), width: 396,
                        name: "precision-\(suffix)", to: directory, scheme: scheme)
                capture(PanelProfilesView(store: store, close: {}), width: 778,
                        name: "panelProfiles-\(suffix)", to: directory, scheme: scheme)
                let recovery = CommandStore()
                recovery.launch(safe: true)
                capture(PluginBackupsView(), width: 530, name: "backups-\(suffix)", to: directory, scheme: scheme)
                capture(PluginSection().padding().frame(width: 740), width: 740, name: "installer-\(suffix)", to: directory, scheme: scheme)
                capture(DiagnosticsView(store: store, close: {}), width: 696,
                        name: "diagnostics-\(suffix)", to: directory, scheme: scheme)
                capture(DiagnosticsView(store: store, page: .input, close: {}), width: 696,
                        name: "inputTest-\(suffix)", to: directory, scheme: scheme)
                capture(DiagnosticsView(store: recovery, close: {}), width: 696,
                        name: "recovery-\(suffix)", to: directory, scheme: scheme)
                capture(MIDISetupView(dial: MIDIDial.preview(), map: store.keymap.keymap, close: {}),
                        width: 814, name: "midi-\(suffix)", to: directory, scheme: scheme)
                var dial = FocusDial()
                _ = dial.handle(.next, controls: BasicCoordinator.controls, map: store.keymap.keymap)
                capture(BasicPanel(store: store, preview: basic, sampleFocus: dial), width: 334,
                        name: "focusDial-\(suffix)", to: directory, scheme: scheme)
                capture(RadialEditor(store: store, space: .develop, dial: true, close: {}), width: 802,
                        name: "controller-\(suffix)", to: directory, scheme: scheme)
                let layer = RadialLayer(.develop)
                capture(RadialMenu(layer: layer, report: layer.analyze(store.keymap.keymap), selected: 2,
                                   editing: false, choose: { _ in }), width: RadialMenu.size,
                        name: "radial-\(suffix)", to: directory, scheme: scheme)
                capture(RadialEditor(store: store, space: .library, close: {}), width: 802,
                        name: "layers-\(suffix)", to: directory, scheme: scheme)
                let library = store.layouts.selected(for: .library)
                capture(BasicPanel(store: store, preview: [:], sample: library), width: 334,
                        name: "culling-\(suffix)", to: directory, scheme: scheme)
                var single = store.layouts.selected(for: .develop)
                single.detached = ["Exposure"]
                capture(BasicPanel(store: store, preview: basic, detachedRow: "Exposure", ownerID: single.id, sample: single),
                        width: 316, name: "detached-\(suffix)", to: directory, scheme: scheme)
                capture(LayoutEditor(layouts: store.layouts, close: {}), width: 530,
                        name: "layouts-\(suffix)", to: directory, scheme: scheme)
                capture(StatusMenu(store: store), width: 270, name: "status-menu-\(suffix)", to: directory, scheme: scheme)
            }
            HUDSnapshots.renderStills(to: directory, suffix: "")
            return
        }
        save(OnboardingView(store: store), name: "setup-guide", to: directory)
        save(StatusMenu(store: store), name: "status-menu", to: directory)
        let sections = VStack(alignment: .leading, spacing: Synth.Space.xl) {
            PluginSection()
            UpdatesSection()
            AboutSupportSection(stayInTouch: notAsked)
        }
        .padding(Synth.Space.xxl)
        .frame(width: 860)
        .background(SynthBackground())
        save(sections, name: "general-support", to: directory)
        save(aboutSection(StayInTouchPrompter(preview: StayInTouchSchedule(timesShown: 1, lastShown: .now,
                                                                           subscribedAt: .now))),
             name: "general-support-subscribed", to: directory)
        renderThemes(to: directory.appending(path: "themes"), store: store)
    }

    /// A schedule that never asked; nothing is read from or saved to the defaults.
    private static var notAsked: StayInTouchPrompter { StayInTouchPrompter(preview: StayInTouchSchedule()) }

    private static func aboutSection(_ prompter: StayInTouchPrompter) -> some View {
        AboutSupportSection(stayInTouch: prompter)
            .padding(Synth.Space.xxl)
            .frame(width: 860)
            .background(SynthBackground())
    }

    /// The "Stay in touch" sheet in each state, as the main window shows it.
    private static func stayInTouchSheets(to folder: URL, scheme: ColorScheme) {
        let states: [(String, StayInTouchModel)] = [
            ("editing", StayInTouchModel(preview: .editing)),
            ("error", StayInTouchModel(preview: .failed(GaleristSubscriptionOutcome.unreachable.message),
                                       email: "name@example.com", dontAskAgain: true)),
            ("sending", StayInTouchModel(preview: .sending, email: "name@example.com")),
            ("success", StayInTouchModel(preview: .subscribed(.now))),
            ("about", StayInTouchModel(preview: .editing, prompt: .about, email: "name@example.com")),
        ]
        for (name, model) in states {
            save(StayInTouchSheet(model: model), name: "stay-in-touch-\(name)", to: folder, scheme: scheme)
        }
    }

    /// Release notes as a CHANGELOG section makes them (the 0.9.2 Highlights).
    private static let sampleNotes = """
        ### Highlights
        - Culling keys for Lightroom's Import window: include, exclude and toggle
          photos with keys you pick.
        - A note when a key you assign is one Lightroom already uses.
        - The same behaviour on every keyboard layout, following Lightroom's own
          language.
        - A private connection to Lightroom: the plug-in answers only Huefletch.
        - From now on, a new version installs with one click.

        ### Added
        - More.
        """

    /// The update window in each state: offered (with and without Highlights,
    /// not installable, not writable), downloading, installing, failed, and
    /// in the new version (with Lightroom still on the old plug-in or not).
    private static func updateWindows(to folder: URL, scheme: ColorScheme) {
        let notes = UpdateHighlights.parse(sampleNotes)
        let notWritable = "Huefletch can't replace itself in “/Applications”: this account may not change it. Download the new version instead."
        let states: [(String, UpdatePromptModel)] = [
            ("offer", UpdatePromptModel(preview: .offer, highlights: notes)),
            ("offer-no-highlights", UpdatePromptModel(preview: .offer, highlights: [])),
            ("offer-not-automatic", UpdatePromptModel(preview: .offer, highlights: notes, blocker: UpdateCopy.notAutomatic)),
            ("offer-not-writable", UpdatePromptModel(preview: .offer, highlights: notes, blocker: notWritable)),
            ("downloading", UpdatePromptModel(preview: .working(.downloading(received: 3_145_728, total: 7_002_867)), highlights: notes)),
            ("installing", UpdatePromptModel(preview: .working(.installing), highlights: notes)),
            ("failed-check", UpdatePromptModel(preview: .failed(UpdateFailure(
                kind: .cantInstall, detail: "The download doesn't match the checksums signed for this release.")), highlights: notes)),
            ("failed-network", UpdatePromptModel(preview: .failed(UpdateFailure(
                kind: .stopped, detail: "The Internet connection appears to be offline.")), highlights: notes)),
            ("installed", UpdatePromptModel(preview: .installed, current: nil, highlights: [])),
            ("installed-plugin-waits", UpdatePromptModel(preview: .installed, current: nil, highlights: [], pluginWaits: true)),
        ]
        for (name, model) in states {
            save(UpdatePromptView(model: model), name: "update-\(name)", to: folder, scheme: scheme)
        }
    }

    /// Every main-window screen, the setup guide and the menu bar window in
    /// each theme. Restores the theme in effect afterwards (nothing is saved).
    private static func renderThemes(to root: URL, store: CommandStore) {
        let saved = (theme: Synth.theme, appearance: ThemeController.appearance)
        defer { ThemeController.apply(saved.theme, appearance: saved.appearance, notify: false) }
        // The module tab to draw lives here, not in the user's defaults.
        let tabs = UserDefaults(suiteName: "huefletch.snapshots") ?? .standard
        let looks: [(name: String, theme: AppTheme, scheme: ColorScheme)] = [
            ("miami", .miami, .dark), ("galerist-light", .galerist, .light), ("galerist-dark", .galerist, .dark),
        ]
        for look in looks {
            ThemeController.apply(look.theme, appearance: look.scheme == .dark ? .dark : .light, notify: false)
            let folder = root.appending(path: look.name)
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            tabs.set(ModuleTab.sliders.rawValue, forKey: Navigation.moduleTabKey(.develop))
            tabs.set(ModuleTab.sliders.rawValue, forKey: Navigation.moduleTabKey(.library))
            for section in MainSection.allCases {
                save(MainWindowSnapshot(store: store, section: section, defaults: tabs),
                     name: "main-\(section.rawValue)", to: folder, scheme: look.scheme)
            }
            tabs.set(ModuleTab.commands.rawValue, forKey: Navigation.moduleTabKey(.develop))
            save(MainWindowSnapshot(store: store, section: .develop, defaults: tabs),
                 name: "main-develop-commands", to: folder, scheme: look.scheme)
            save(OnboardingView(store: store), name: "setup-guide", to: folder, scheme: look.scheme)
            save(StatusMenu(store: store), name: "status-menu", to: folder, scheme: look.scheme)
            stayInTouchSheets(to: folder, scheme: look.scheme)
            updateWindows(to: folder, scheme: look.scheme)
            save(aboutSection(notAsked), name: "general-support-stay-in-touch", to: folder, scheme: look.scheme)
        }
    }

    /// The colour scheme the current theme draws in (Galerist "Like the Mac": this Mac's).
    private static var currentScheme: ColorScheme {
        if let forced = ThemeController.preferredColorScheme { return forced }
        return NSApplication.shared.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? .dark : .light
    }

    // ImageRenderer replaces native AppKit buttons with warning glyphs.
    // Render the hosting view in a real, offscreen window for the setup check.
    private static func capture(_ view: some View, width: CGFloat, name: String, to directory: URL, scheme: ColorScheme) {
        let root = view
            .environment(\.colorScheme, scheme)
            .environment(\.isSnapshotRendering, true)
            .frame(width: width)
            .fixedSize(horizontal: false, vertical: true)
        let host = NSHostingView(rootView: root)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: width, height: 530),
                              styleMask: .borderless, backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        window.contentView = host
        window.setContentSize(host.fittingSize)
        host.layoutSubtreeIfNeeded()
        host.displayIfNeeded()
        guard let bitmap = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return }
        host.cacheDisplay(in: host.bounds, to: bitmap)
        let png = bitmap.representation(using: .png, properties: [:])
        try? png?.write(to: directory.appending(path: name + ".png"))
    }

    private static func save(_ view: some View, name: String, to directory: URL, scheme: ColorScheme? = nil) {
        let scheme = scheme ?? currentScheme
        let renderer = ImageRenderer(content: view
            .environment(\.colorScheme, scheme)
            .environment(\.isSnapshotRendering, true))
        renderer.scale = 2
        // Theme colours are dynamic NSColors: resolve them in the matching appearance.
        var rendered: NSImage?
        NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)?.performAsCurrentDrawingAppearance {
            rendered = renderer.nsImage
        }
        guard let png = rendered?.pngData else { return }
        try? png.write(to: directory.appending(path: "\(name).png"))
    }
}
