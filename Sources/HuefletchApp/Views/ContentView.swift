import SwiftUI
import HuefletchCore

struct ContentView: View {
    let store: CommandStore
    /// The last section viewed, remembered between launches (a convenience only).
    @AppStorage(Navigation.sectionKey) private var sectionID = MainSection.develop.rawValue
    private var section: MainSection { MainSection(rawValue: sectionID) ?? .develop }

    var body: some View {
        themed
            // A theme change rebuilds the whole tree, toolbar and window
            // chrome included: layout and fonts are chosen per theme.
            .id(store.preferences.themeKey)
            .keymapEditorAlerts()
            .onAppear(perform: attachFloatingPanels)
    }

    private var themed: some View {
        VStack(spacing: 0) {
            SectionTabs(selection: Binding(
                get: { section },
                set: { sectionID = $0.rawValue }
            ))
            ScrollView {
                screen(for: section)
                    .padding(.horizontal, 24)
                    .padding(.vertical, 20)
                    .frame(maxWidth: 1040, alignment: .leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollContentBackground(.hidden)
        }
        .overlay(alignment: .top) {
            Rectangle().fill(Synth.gridLine).frame(height: 1).accessibilityHidden(true)
        }
        .toolbar { HeaderToolbar(store: store) }
        .toolbarBackground(.automatic, for: .windowToolbar)
        .navigationTitle("")
        .background(SynthBackground())
        .background(SynthWindowChrome(onConfigure: { MainWindow.window = $0 }))
        .synthColorScheme()
        .tint(Synth.teal)
        .frame(minWidth: 860, minHeight: 600)
        // Every key cap reads combos with the current Combo Key ("Tab + K").
        .environment(\.comboKey, store.keymap.keymap.systemKeys.comboKey)
    }

    /// Attaches the floating panels, plus two development aids for visual
    /// checks without clicking:
    /// - `HUEFLETCH_PREVIEW_PANELS=1` opens the Palette preview and the Key Reference;
    /// - `HUEFLETCH_PREVIEW_OVERLAY=ruler|compact` shows the Value HUD preview once.
    private func attachFloatingPanels() {
        FloatingPanels.shared.attach(store)
        let environment = ProcessInfo.processInfo.environment
        if environment["HUEFLETCH_PREVIEW_PANELS"] == "1" {
            FloatingPanels.shared.previewPalette()
            store.setKeyReferenceVisible(true)
        }
        guard let raw = environment["HUEFLETCH_PREVIEW_OVERLAY"],
              let style = OverlaySettings.Style(rawValue: raw) else { return }
        var settings = store.overlaySettings
        settings.style = style
        settings.duration = OverlaySettings.durationRange.upperBound
        store.overlay.preview(settings: settings)
    }

    @ViewBuilder
    private func screen(for section: MainSection) -> some View {
        switch section {
        case .develop: ModulePage(store: store, scope: .develop)
        case .library: ModulePage(store: store, scope: .library)
        case .importWindow: ImportScreen(store: store)
        case .mouseTrackpad: MouseTrackpadScreen(store: store)
        case .floatingPanels: FloatingPanelsScreen(store: store)
        case .general: GeneralScreen(store: store)
        }
    }
}

/// Keep the editing panel and shortcut controls accessible from every section.
private struct HeaderToolbar: ToolbarContent {
    let store: CommandStore

    var body: some ToolbarContent {
        ToolbarItem(placement: .navigation) { Wordmark() }
        ToolbarItem(placement: .primaryAction) { HeaderStatus(store: store) }
    }
}

private struct Wordmark: View {
    var body: some View {
        Text("Huefletch").font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
    }
}

private struct HeaderStatus: View {
    let store: CommandStore

    var body: some View {
        HStack(spacing: 20) {
            LinkState(isLinked: store.isConnected)
            Button {
                store.studio.open(store)
            } label: {
                Label("Studio", systemImage: "circle.hexagongrid")
                    .labelStyle(.titleAndIcon)
            }
            .help("Open the floating Studio panel")
            ShortcutSwitch(store: store)
        }
        .fixedSize()
        .padding(.trailing, 4)
    }
}

private struct LinkState: View {
    let isLinked: Bool

    var body: some View {
        Label(isLinked ? "Lightroom connected" : "Waiting for Lightroom",
              systemImage: isLinked ? "checkmark.circle.fill" : "clock")
            .labelStyle(.titleAndIcon)
            .font(.callout)
            .foregroundStyle(isLinked ? Color.primary : Color.secondary)
            .accessibilityElement(children: .combine)
    }
}

struct ShortcutSwitch: View {
    let store: CommandStore

    var body: some View {
        if store.isWaitingForPermission {
            Button("Cancel Shortcut Setup") { store.toggleShortcuts() }
                .help("Waiting for Accessibility permission")
        } else {
            Toggle("Shortcuts", isOn: Binding(
                get: { store.shortcutsAreEnabled },
                set: { enabled in
                    if store.shortcutsAreEnabled != enabled { store.toggleShortcuts() }
                }
            ))
            .toggleStyle(.switch)
            .tint(Color.accentColor)
            .help("Turn Lightroom keyboard and scroll shortcuts on or off")
        }
    }

}

/// Separate Lightroom modules from app preferences.
private struct SectionTabs: View {
    @Binding var selection: MainSection

    var body: some View {
        HStack(spacing: 6) {
            ForEach(MainSection.allCases.filter(\.isModulePage)) { flatTab($0) }
            Divider().frame(height: 18).padding(.horizontal, 6)
            ForEach(MainSection.allCases.filter { !$0.isModulePage }) { flatTab($0) }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 16)
        .frame(height: 48)
        .background(Color(nsColor: .windowBackgroundColor))
        .overlay(alignment: .bottom) { Divider() }
    }

    private func flatTab(_ section: MainSection) -> some View {
        let selected = section == selection
        return Button {
            selection = section
        } label: {
            HStack(spacing: 6) {
                Image(systemName: section.systemImage).accessibilityHidden(true)
                Text(section.title).lineLimit(1)
            }
            .font(.body.weight(selected ? .semibold : .regular))
            .padding(.horizontal, 10)
            .frame(minHeight: 30)
            .foregroundStyle(selected ? Color.primary : Color.secondary)
            .background {
                if selected {
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(Color.accentColor.opacity(0.14))
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? [.isSelected] : [])
    }

}

/// The main window drawn without the window around it (header row, tabs and
/// one screen at full length), for `OnboardingSnapshots`. The real header
/// lives in the window toolbar, which ImageRenderer cannot draw.
struct MainWindowSnapshot: View {
    let store: CommandStore
    let section: MainSection
    /// Remembers the module tab to show, instead of the user's defaults.
    var defaults: UserDefaults? = nil

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 20) {
                HStack(spacing: 8) {
                    ForEach(0..<3, id: \.self) { _ in
                        Circle().fill(Synth.gridLine).frame(width: 12, height: 12)
                    }
                }
                .padding(.leading, 4)
                Wordmark()
                Spacer()
                HeaderStatus(store: store)
            }
            .padding(.horizontal, 16)
            .frame(height: 52)
            .background(Synth.chrome)
            Rectangle().fill(Synth.gridLine).frame(height: 1)
            SectionTabs(selection: .constant(section))
            Group {
                switch section {
                case .develop: ModulePage(store: store, scope: .develop, defaults: defaults)
                case .library: ModulePage(store: store, scope: .library, defaults: defaults)
                case .importWindow: ImportScreen(store: store)
                case .mouseTrackpad: MouseTrackpadScreen(store: store)
                case .floatingPanels: FloatingPanelsScreen(store: store)
                case .general: GeneralScreen(store: store)
                }
            }
            .padding(.horizontal, 24)
            .padding(.vertical, 20)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(width: 960)
        .background(SynthBackground())
        .tint(Synth.teal)
        .environment(\.comboKey, store.keymap.keymap.systemKeys.comboKey)
    }
}
