import AppKit
import SwiftUI
import HuefletchCore

/// Appearance, the macOS permission, startup, System Keys, the Lightroom
/// link and options, the profile file, diagnostics, updates and support.
struct GeneralScreen: View {
    let store: CommandStore
    @State private var loginError: String?
    @State private var profileTools = false
    @State private var confirmsRestore = false
    @State private var opensAtLogin = false

    var body: some View {
        VStack(alignment: .leading, spacing: Synth.Space.xl) {
            ScreenHeader(title: "General")

            AppearanceSection(preferences: store.preferences)

            PermissionSection(store: store)

            startupSection

            SystemKeysSection(store: store)

            LightroomSection(store: store)

            PluginSection()

            profileSection

            diagnosticsSection


            SettingsSection(title: "Editing tools", systemImage: "slider.horizontal.3") {
                SettingRow(title: "Studio", detail: "Keep the grading, crop and mixer controls above Lightroom.") {
                    Button("Open Studio") { store.studio.open(store) }
                }
                SettingRow(title: "Keyboard profile", detail: "Export sections, restore a backup or repair preset links.") {
                    Button("Manage Profile…") { profileTools = true }
                        .sheet(isPresented: $profileTools) { ProfileTools(store: store) }
                }
                SettingRow(title: "Huefletch Classic", detail: "Check for updates manually. Based on Lumerist 0.9.3.") {
                    Link("View Releases", destination: SupportLinks.releases)
                }
            }
        }
        .onAppear { opensAtLogin = store.preferences.opensAtLogin }
        .confirmationDialog("Restore the standard layout?", isPresented: $confirmsRestore) {
            Button("Restore", role: .destructive) {
                store.withKeymapStore { try $0.restoreStandardLayout() }
            }
        } message: {
            Text("Dial Keys, Nudge Keys, Command Keys, System Keys and steps return to the layout Huefletch ships with, and the Import keys are cleared. Your mouse, trackpad, Import and Lightroom options and the Palette are kept. To keep the current keys, export the profile first.")
        }
    }

    // MARK: Startup

    private var startupSection: some View {
        let quits = store.preferences.quitWithLightroom
        return SettingsSection(title: "Startup", systemImage: "power") {
            SettingRow(title: "Open at Login",
                       detail: loginError ?? "Starts Huefletch each time you log in to this Mac.") {
                Toggle("Open at Login", isOn: Binding(
                    get: { opensAtLogin },
                    set: { value in
                        do {
                            try store.preferences.setOpensAtLogin(value)
                            loginError = nil
                        } catch {
                            loginError = error.localizedDescription
                        }
                        opensAtLogin = store.preferences.opensAtLogin
                    }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
            }
            SettingRow(title: "Start with the window hidden",
                       detail: "Huefletch opens straight to the menu bar. Click its icon there, or in the Dock, when you want this window.") {
                Toggle("Start with the window hidden", isOn: Binding(
                    get: { store.preferences.startHidden },
                    set: { store.preferences.startHidden = $0 }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
            }
            SettingRow(title: "Open Huefletch when Lightroom starts",
                       detail: "The plug-in launches Huefletch quietly, with no window. Applies from Lightroom's next start.") {
                Toggle("Open Huefletch when Lightroom starts", isOn: Binding(
                    get: { store.preferences.openWithLightroom },
                    set: { store.preferences.openWithLightroom = $0 }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
            }
            SettingRow(title: "When Lightroom quits",
                       detail: quits
                           ? "Huefletch has nothing to do without Lightroom Classic, so it closes too, a moment later."
                           : "Huefletch stays in the menu bar until you quit it.") {
                SynthSegmented(items: QuitChoice.allCases,
                               selection: Binding(get: { quits ? .quitAfterPause : .keepRunning },
                                                  set: { store.preferences.quitWithLightroom = $0 == .quitAfterPause }),
                               title: \.title)
                    .fixedSize()
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel("When Lightroom quits")
            }
            if quits {
                SettingRow(title: "Pause length", detail: "Seconds between Lightroom closing and Huefletch closing.") {
                    Stepper(value: Binding(
                        get: { store.preferences.quitDelaySeconds },
                        set: { store.preferences.quitDelaySeconds = $0 }
                    ), in: AppPreferences.quitDelayRange, step: 1) {
                        Text("\(Int(store.preferences.quitDelaySeconds)) s")
                            .font(SynthFont.font(.mono, size: 13, weight: .semibold))
                            .monospacedDigit()
                            .foregroundStyle(Synth.ice)
                            .frame(minWidth: 44, alignment: .trailing)
                    }
                    .accessibilityLabel("Pause length in seconds")
                    .accessibilityValue("\(Int(store.preferences.quitDelaySeconds)) seconds")
                }
            }
        }
    }

    // MARK: Profile

    private var profileSection: some View {
        SettingsSection(title: "Profile", systemImage: "doc.text",
                        footer: "A profile holds Dial, Nudge and Command Keys, System Keys, steps, the Palette, and the mouse, trackpad and Lightroom options.") {
            SettingRow(title: "Profile file",
                       detail: "Save everything to a JSON file, or load one.") {
                HStack(spacing: Synth.Space.s) {
                    Button("Export…") { exportProfile() }.buttonStyle(.bordered)
                    Button("Import…") { importProfile() }.buttonStyle(.bordered)
                }
            }
            SettingRow(title: "Standard layout", detail: "Brings back the keys Huefletch ships with. Your options stay as they are.") {
                Button("Restore…") { confirmsRestore = true }.buttonStyle(.bordered).tint(.red)
            }
            // The stored keymap was written by another version (or damaged):
            // it was copied, not written over (KeymapStore).
            if let unreadable = store.keymap.unreadable {
                SettingRow(title: "Earlier keys",
                           detail: "This version of Huefletch can't read the keys saved earlier, perhaps by a newer version, so it started from the standard layout. They are not written over until you change a key, and a copy is kept.") {
                    if let backup = unreadable.backup {
                        Button("Show copy") { NSWorkspace.shared.activateFileViewerSelecting([backup]) }
                            .buttonStyle(.borderless)
                            .accessibilityHint("Shows the copy of the earlier keys in Finder")
                    } else {
                        Text("Copy kept in Huefletch's settings").synthBody(12, color: Synth.steel)
                    }
                }
            }
        }
    }

    // MARK: Diagnostics

    private var diagnosticsSection: some View {
        SettingsSection(title: "Diagnostics", systemImage: "stethoscope",
                        footer: "The log notes link changes, the commands sent and Lightroom's answers. Never photos or catalog contents.") {
            SettingRow(title: "System health", detail: "Check the loaded plug-in, response times and input. Save a local report without log contents.") {
                Button("Diagnostics…") { FloatingPanels.shared.showDiagnostics(store) }
            }
            SettingRow(title: "Debug log", detail: DebugLog.fileURL.path(percentEncoded: false)) {
                HStack(spacing: Synth.Space.m) {
                    Button("Show in Finder") {
                        NSWorkspace.shared.activateFileViewerSelecting([DebugLog.fileURL])
                    }
                    .buttonStyle(.borderless)
                    .disabled(!FileManager.default.fileExists(atPath: DebugLog.fileURL.path))
                    Toggle("Write a debug log", isOn: Binding(
                        get: { store.preferences.debugLogEnabled },
                        set: { store.preferences.debugLogEnabled = $0 }
                    ))
                    .labelsHidden()
                    .toggleStyle(.switch)
                }
            }
        }
    }

    private func exportProfile() {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.json]
        panel.nameFieldStringValue = "Huefletch Profile.json"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        store.withKeymapStore { try $0.export(to: url) }
    }

    private func importProfile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        store.withKeymapStore { try $0.importFile(from: url) }
    }
}

private enum QuitChoice: CaseIterable, Hashable {
    case keepRunning
    case quitAfterPause

    var title: String {
        switch self {
        case .keepRunning: "Keep running"
        case .quitAfterPause: "Quit after a pause"
        }
    }
}

/// General → macOS permission: whether macOS allows Huefletch to read the
/// keyboard, mouse and trackpad (Accessibility), and the shortcuts switch.
private struct PermissionSection: View {
    let store: CommandStore
    /// `AXIsProcessTrusted()` is not observable, so it is read again every
    /// second while the screen is visible.
    @State private var allowed = AccessibilityPermission.isGranted

    var body: some View {
        SettingsSection(title: "macOS permission", systemImage: "lock.shield") {
            SettingRow(title: "Accessibility", detail: allowed
                       ? "macOS lets Huefletch read the keyboard, mouse and trackpad while Lightroom Classic is in front."
                       : "Switch Huefletch on in System Settings → Privacy & Security → Accessibility. On macOS 27 the list is called “Device control and data access”.") {
                HStack(spacing: Synth.Space.s) {
                    if allowed {
                        StatusPill(text: "Allowed", systemImage: "checkmark", tone: .good)
                    } else {
                        StatusPill(text: "Not allowed yet", systemImage: "lock", tone: .waiting)
                    }
                    Button("Open Privacy & Security…") { AccessibilityPermission.openSettings() }
                        .buttonStyle(.borderless)
                }
            }
            SettingRow(title: "Shortcuts", detail: shortcutsDetail) {
                Toggle("Shortcuts", isOn: Binding(
                    get: { store.shortcutsAreEnabled || store.isWaitingForPermission },
                    set: { wanted in
                        if wanted != (store.shortcutsAreEnabled || store.isWaitingForPermission) {
                            store.toggleShortcuts()
                        }
                    }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
                .accessibilityValue(store.shortcutsAreEnabled ? "On" : store.isWaitingForPermission ? "Waiting for permission" : "Off")
            }
        }
        .task {
            while !Task.isCancelled {
                allowed = AccessibilityPermission.isGranted
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }

    private var shortcutsDetail: String {
        if store.shortcutsAreEnabled {
            return "Your keys, mouse and trackpad drive Lightroom's sliders whenever Lightroom Classic is in front."
        }
        if store.isWaitingForPermission {
            return "Waiting for macOS: shortcuts start by themselves once Accessibility is allowed."
        }
        return "Every key goes straight to Lightroom, as if Huefletch were not there."
    }
}

/// Command-comma opens preferences without leaving the active Lightroom module.
struct PreferencesWindow: View {
    let store: CommandStore
    @Environment(\.isSnapshotRendering) private var isSnapshotRendering
    @AppStorage("org.huefletch.settings-pane") private var pane = "general"

    var body: some View {
        TabView(selection: $pane) {
            page { GeneralScreen(store: store) }
                .tabItem { Label("General", systemImage: "gearshape") }.tag("general")
            page { MouseTrackpadScreen(store: store) }
                .tabItem { Label("Mouse & Trackpad", systemImage: "computermouse") }.tag("input")
            page { FloatingPanelsScreen(store: store) }
                .tabItem { Label("Floating Panels", systemImage: "rectangle.on.rectangle") }.tag("panels")
        }
        .frame(width: 780, height: 550)
        .environment(\.comboKey, store.keymap.keymap.systemKeys.comboKey)
        .id(store.preferences.themeKey)
        .tint(Synth.teal)
        .keymapEditorAlerts()
        .onAppear { if !isSnapshotRendering { FloatingPanels.shared.attach(store) } }
    }

    private func page(@ViewBuilder content: () -> some View) -> some View {
        ScrollView { content().padding(20) }
    }
}
