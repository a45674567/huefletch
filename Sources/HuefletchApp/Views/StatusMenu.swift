import SwiftUI
import HuefletchCore

/// The menu bar item's window: link state, shortcuts switch, Key Reference,
/// window, a quiet Galerist link, quit.
struct StatusMenu: View {
    let store: CommandStore
    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings
    @Environment(\.isSnapshotRendering) private var isSnapshotRendering
    @State private var updates = UpdateChecker.shared

    var body: some View {
        content
            // Rebuilt in the new look when the theme changes.
            .id(store.preferences.themeKey)
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    Label(store.isConnected ? "Lightroom linked" : "Waiting for Lightroom",
                          systemImage: store.isConnected ? "checkmark" : "hourglass")
                        .synthLabel(12, color: linkColor)
                    Text(contextLine).synthLabel(11)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)

            ShortcutSwitch(store: store)
                .padding(.horizontal, 12).padding(.vertical, 6)

            // A newer version: announced here and in the update window; this
            // line only opens its release page.
            if case .available(let update) = updates.state {
                divider
                item("Download Huefletch \(update.version)…") { updates.openReleasePage() }
            }

            divider
            item(store.isKeyReferenceVisible ? "Hide Key Reference" : "Show Key Reference") { store.toggleKeyReference() }
            item("Radial Menu") { store.toggleRadial() }
            item("Open Editing Panel") { FloatingPanels.shared.showBasic(store) }
            if store.midi.live {
                item("Stop MIDI Input") { store.midi.stopLive() }
            } else {
                item("MIDI Controller…") { FloatingPanels.shared.showMIDI(store) }
            }
            item("Panel Profiles…") { FloatingPanels.shared.showProfiles(store) }
            item("Open Studio") { store.studio.open(store) }
            item("Open Huefletch…") {
                NSApp.activate()
                openWindow(id: MainWindow.id)
            }
            item("Diagnostics…") { FloatingPanels.shared.showDiagnostics(store) }
            if store.isConnected { item("Check Connection") { store.sendConnectionCheck() } }
            item("Setup Guide…") {
                NSApp.activate()
                openWindow(id: Onboarding.windowID)
            }
            item("Settings…", trailing: "⌘,") {
                NSApp.activate()
                openSettings()
            }
            divider
            item("Quit Huefletch", trailing: "⌘Q") { NSApp.terminate(nil) }
                .keyboardShortcut("q")
        }
        .padding(.vertical, 6)
        .frame(width: 270)
        .background(Synth.panel)
        .overlay(RoundedRectangle(cornerRadius: Synth.Radius.control)
            .strokeBorder(Synth.gridLine, lineWidth: 1))
        .synthColorSchemeEnvironment()
        .onAppear { if !isSnapshotRendering { FloatingPanels.shared.attach(store) } }
    }

    private var linkColor: Color { store.isConnected ? Synth.ice : Synth.steel }

    private var contextLine: String {
        guard store.isConnected else { return "Plug-in not connected" }
        let module = store.context.module.isEmpty ? "—" : store.context.module.capitalized
        return store.context.isMasking ? "\(module) · mask selected" : module
    }

    private var divider: some View {
        Rectangle().fill(Synth.gridLine).frame(height: 1).padding(.horizontal, 8).padding(.vertical, 6)
    }

    private func item(_ title: String, trailing: String? = nil, quiet: Bool = false,
                      action: @escaping () -> Void) -> some View {
        Button {
            let panel = NSApp.keyWindow
            action()
            panel?.orderOut(nil)
        } label: {
            HStack {
                Text(title)
                    .font(quiet ? SynthFont.font(.text, size: 12)
                          : .body)
                    .foregroundStyle(quiet ? Synth.steel : Synth.ice)
                    .lineLimit(1)
                Spacer()
                if let trailing { Text(trailing).synthLabel(10) }
            }
            .padding(.horizontal, 12)
            .frame(height: 28)
            .contentShape(Rectangle())
        }
        .buttonStyle(MenuRowStyle())
    }
}

private struct MenuRowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(RoundedRectangle(cornerRadius: Synth.Radius.row)
                .fill(configuration.isPressed ? (Synth.gridLine) : .clear))
            .padding(.horizontal, 6)
    }
}

/// The menu bar icon. Rendered at launch, so it also starts the floating
/// panels (Palette, Key Reference) even when the window is never opened.
struct MenuBarLabel: View {
    let store: CommandStore

    var body: some View {
        Image(systemName: "keyboard")
            .task {
                FloatingPanels.shared.attach(store)
                // The daily update check at launch, unless the user turned it off.
                UpdateChecker.shared.checkIfDue()
                // Started by "Update now": say the new version is in place.
                UpdatePrompter.shared.showInstalledIfRelaunched()
            }
    }
}
