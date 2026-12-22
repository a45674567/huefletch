import SwiftUI
import HuefletchCore

@main
struct HuefletchApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    private let store: CommandStore

    init() {
        // The look first (theme and light/dark), before any window or snapshot.
        ThemeController.applyStored()
        // Development aid: render the Value HUD to PNG files and quit.
        if let folder = ProcessInfo.processInfo.environment["HUEFLETCH_RENDER_HUD"] {
            HUDSnapshots.render(to: URL(fileURLWithPath: folder))
            exit(0)
        }
        // Development aid: render the setup guide and support sections, then quit.
        if let folder = ProcessInfo.processInfo.environment["HUEFLETCH_RENDER_SETUP"] {
            OnboardingSnapshots.render(to: URL(fileURLWithPath: folder))
            exit(0)
        }
        let recovery = StartupRecovery.shared
        recovery.begin(requested: CommandLine.arguments.contains("--safe-mode") || NSEvent.modifierFlags.contains(.shift))
        store = CommandStore()
        store.launch(safe: recovery.active)
    }

    var body: some Scene {
        Window("Huefletch", id: MainWindow.id) {
            ContentView(store: store)
                .background(MainWindowOpenerRegistration(startHidden: store.preferences.startHidden, store: store))
        }
        .defaultSize(width: 960, height: 760)
        .commands {
            CommandMenu("Lightroom") {
                Button("Radial Menu") { store.toggleRadial() }
                    .keyboardShortcut("r", modifiers: [.command, .option])
                Button("Open Editing Panel") { FloatingPanels.shared.showBasic(store) }
                    .keyboardShortcut("b", modifiers: [.command, .option])
                Button("Enter Precise Value…") { FloatingPanels.shared.editNumber(store) }
                    .keyboardShortcut("e", modifiers: [.command, .option])
                    .disabled(!store.basic.canRunTool || store.basic.readings.isEmpty)
                Button("Open Studio") { store.studio.open(store) }
                    .keyboardShortcut("s", modifiers: [.command, .option])
                Button(store.isKeyReferenceVisible ? "Hide Key Reference" : "Show Key Reference") {
                    store.toggleKeyReference()
                }
                Divider()
                Button(store.isWaitingForPermission ? "Cancel Shortcut Setup" :
                       store.shortcutsAreEnabled ? "Turn Off Shortcuts" : "Turn On Shortcuts") {
                    store.toggleShortcuts()
                }
                Button("Check Connection") { store.sendConnectionCheck() }.disabled(!store.isConnected)
                Button("Diagnostics…") { FloatingPanels.shared.showDiagnostics(store) }
            }
        }

        Settings {
            PreferencesWindow(store: store)
        }

        // First-run setup guide; reopened from General and the menu bar.
        Window("Setup Guide", id: Onboarding.windowID) {
            OnboardingView(store: store)
        }
        .defaultSize(width: 620, height: 530)
        .windowResizability(.contentMinSize)
        .defaultPosition(.center)

        // Always reachable, even after the window has been closed.
        MenuBarExtra {
            StatusMenu(store: store)
        } label: {
            MenuBarLabel(store: store)
        }
        .menuBarExtraStyle(.window)
    }
}

/// Reopens the single main window from the Dock icon or the menu bar item.
@MainActor
enum MainWindow {
    static let id = "main"
    fileprivate static var open: (() -> Void)?
    fileprivate static var didApplyStartHidden = false
    /// Launched from Lightroom's "Open Huefletch": show the window even
    /// when "Start with the window hidden" is on.
    fileprivate static let launchedToShow = CommandLine.arguments.contains("--show-window")
    /// Started by the plug-in as Lightroom opens: no window over Lightroom.
    fileprivate static let launchedWithLightroom = CommandLine.arguments.contains("--with-lightroom")

    /// The main window once it exists (set by its chrome).
    static weak var window: NSWindow?

    static func show() {
        NSApp.activate()
        open?()
        // Activation is cooperative on macOS 14+: asked from Lightroom's
        // menu, macOS may keep Lightroom active and the window would open
        // behind it. Put the window on top anyway; a click makes it active.
        Task { @MainActor in
            for delay in [50, 250, 600] {
                try? await Task.sleep(for: .milliseconds(delay))
                guard !NSApp.isActive, let window, window.isVisible else { continue }
                window.orderFrontRegardless()
            }
        }
    }
}

private struct MainWindowOpenerRegistration: View {
    let startHidden: Bool
    let store: CommandStore
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow

    var body: some View {
        Color.clear
            .frame(width: 0, height: 0)
            .onAppear {
                let openWindow = openWindow
                MainWindow.open = { openWindow(id: MainWindow.id) }
                if store.safeMode && !MainWindow.didApplyStartHidden {
                    MainWindow.didApplyStartHidden = true
                    FloatingPanels.shared.showDiagnostics(store)
                    return
                }
                // "Start with the window hidden": close it once, at launch only.
                let hidden = startHidden || MainWindow.launchedWithLightroom
                if hidden && !MainWindow.didApplyStartHidden && !MainWindow.launchedToShow {
                    dismissWindow(id: MainWindow.id)
                }
                // First launch: open the setup guide on top (once, until finished or skipped).
                if !MainWindow.didApplyStartHidden && Onboarding.shouldShowAtLaunch {
                    openWindow(id: Onboarding.windowID)
                }
                MainWindow.didApplyStartHidden = true
            }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationWillFinishLaunching(_ notification: Notification) {
        guard !NSRunningApplication.runningApplications(withBundleIdentifier: "io.github.ziago.lumerist").isEmpty else { return }
        let alert = NSAlert()
        alert.messageText = "Quit Lumerist before starting Huefletch"
        alert.informativeText = "Running both shortcut handlers can apply an adjustment twice."
        alert.runModal()
        NSApp.terminate(nil)
    }

    func applicationWillTerminate(_ notification: Notification) {
        StartupRecovery.shared.finish()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // Download folders an interrupted update left in the temporary folder.
        Task.detached(priority: .utility) {
            let removed = MacUpdate.removeOldDownloads()
            if removed > 0 { DebugLog.write("Removed \(removed) old update download folder(s)") }
        }
    }

    /// A Dock click, or "Open Huefletch" in Lightroom while Huefletch
    /// already runs, brings the main window forward (reopening it if closed).
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        MainWindow.show()
        return true
    }

    /// Closing the window keeps the companion (and its shortcuts) running.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}

@MainActor
@Observable
final class CommandStore {
    let studio = Studio()
    let health = BridgeDiagnostics(version: SupportLinks.appVersion)
    private(set) var safeMode = false

    func launch(safe: Bool) {
        safeMode = safe
        if !safe { start() }
    }

    func resumeFromSafeMode() {
        guard safeMode else { return }
        StartupRecovery.shared.resume()
        safeMode = false
        start()
    }

    var shortcutState: HealthReport.Shortcuts {
        if let monitor { return monitor.paused ? .paused : .on }
        return isWaitingForPermission ? .pending : .off
    }
    let basic = BasicCoordinator()
    let layouts = PanelLayouts()
    let radial = RadialSettings()
    let midi = MIDIDial()
    let panelProfiles = PanelProfiles()
    private(set) var layerRevision: UInt64 = 0
    private var importing = false
    var radialWorkspace: PanelWorkspace? {
        isConnected && !importing ? PanelWorkspace.resolve(context) : nil
    }
    let presetBrowser = PanelPresetBrowser()
    @ObservationIgnored private var lastPanelAction: Int?
    private(set) var presetsTruncated = false
    private(set) var responses: [LightroomAck] = []
    private(set) var acceptedAdjustments = 0
    private(set) var errors: [String] = []
    private(set) var isConnected = false
    /// The active Lightroom module and tool, pushed by the plug-in.
    private(set) var context = LightroomContext(module: "", tool: "")
    private(set) var presets: [PresetItem] = []
    private(set) var unsupportedParameters: [String] = []
    private(set) var isKeyReferenceVisible = false
    private(set) var isPaletteOpen = false
    /// Dial Keys, Nudge Keys, Command Keys, system keys, Palette and input
    /// options (format 3). This is what the gesture engine uses.
    let keymap = KeymapStore()
    let preferences = AppPreferences()
    private var client: LightroomCommandClient?
    @ObservationIgnored private var lifecycle: LightroomLifecycle?
    @ObservationIgnored private var dispatcher: IntentDispatcher?
    @ObservationIgnored let overlay = ValueHUD()
    var overlaySettings = OverlaySettings.load(from: .standard) {
        didSet { overlaySettings.save(to: .standard) }
    }
    @ObservationIgnored private var monitorSession: UUID?
    private var monitor: KeyEngineMonitor?
    /// Watches for Lightroom's Import window while the shortcuts are on.
    @ObservationIgnored private var importWindow: ImportWindowDetector?
    /// Bumped when the input source or Lightroom's language changes, so
    /// screens that name keys, show the keys Huefletch presses or warn about
    /// Lightroom's keys draw them again.
    private(set) var lightroomKeysRevision = 0
    @ObservationIgnored private var layoutObserver: MainObservation?
    private var permissionWait: Task<Void, Never>?

    /// The user's own opt-in, remembered so shortcuts come back after a relaunch
    /// (only when macOS already grants the permission; never prompted at launch).
    private static let shortcutsWantedKey = "org.huefletch.shortcuts-wanted"
    private var shortcutsWanted: Bool {
        get { UserDefaults.standard.bool(forKey: Self.shortcutsWantedKey) }
        set { UserDefaults.standard.set(newValue, forKey: Self.shortcutsWantedKey) }
    }

    var shortcutsAreEnabled: Bool { monitor != nil }
    var isWaitingForPermission: Bool { permissionWait != nil }

    func start() {
        guard !safeMode, client == nil else { return }
        basic.focusBoundary = { [weak self] in self?.refreshLayer() }
        radial.changed = { [weak self] in self?.refreshLayer() }
        layouts.changed = { [weak self] reset in
            guard let self else { return }
            if reset { self.basic.stop("Layout changed. Link the selection to edit.") }
            else { self.basic.reselect(self.layouts.current) }
            FloatingPanels.shared.syncDetached()
        }

        // General → Profile says so too.
        if let unreadable = keymap.unreadable {
            let copy = unreadable.backup.map { "Copy: \($0.path)." } ?? "Copy under the UserDefaults key \(KeymapStore.storageKey).unreadable."
            DebugLog.write("Stored keymap unreadable (\(unreadable.reason)); standard layout in use, stored data left as it was. \(copy)")
        }
        layoutObserver = MainObservation(KeyboardLayout.didChange) { [weak self] in
            guard let self else { return }
            self.lightroomKeysRevision += 1
            self.monitor?.update(importShortcuts: .forCurrentLayout)
        }

        dispatcher = IntentDispatcher(hooks: IntentDispatcher.Hooks(
            send: { [weak self] request in self?.send(request) },
            updateRateHz: { [weak self] in self?.preferences.updateRateHz ?? 30 },
            notice: { [weak self] text in self?.showNotice(text) },
            openPalette: { [weak self] in self?.openPalette() },
            closePalette: { [weak self] in self?.closePalette() },
            toggleKeyReference: { [weak self] in self?.toggleKeyReference() },
            log: { DebugLog.write($0) },
            contextKey: { [weak self] slot, revision in
                guard let self, self.layerRevision == revision, self.shortcutsAreEnabled,
                      NSWorkspace.shared.frontmostApplication?.bundleIdentifier == LightroomLifecycle.bundleIdentifier else { return }
                if slot == RadialLayer.opener { self.toggleRadial() }
                else if let key = FocusKey(rawValue: slot) {
                    guard let space = self.radialWorkspace, space == self.layouts.workspace,
                          FocusKey.supports(space), self.basic.canFocus else {
                        self.showNotice("Link a layout with sliders and wait for Lightroom.")
                        return
                    }
                    FloatingPanels.shared.closeRadial()
                    if !self.basic.turn(key, map: self.keymap.keymap, revision: self.basic.revision) {
                        self.showNotice("Choose Next slider or Previous slider first.")
                    }
                } else { self.runRadial(slot, revision: revision) }
            }
        ))

        let client = LightroomCommandClient(
            port: 50_650,
            token: bridgeToken(),
            onState: { [weak self] state in
                DispatchQueue.main.async { [weak self] in
                    guard let self else { return }
                    switch state {
                    case .ready:
                        let wasConnected = self.isConnected
                        self.isConnected = true
                        self.health.connected()
                        DebugLog.write("Bridge connected")
                        if !wasConnected {
                            self.send(.query(.context))
                        }
                    case .waiting(let error):
                        guard self.isConnected else { return }
                        DebugLog.write("Bridge lost: \(error)")
                        self.basic.stop("Connection lost. Relink the photo.")
                        self.isConnected = false
                        self.health.disconnect()
                        self.refreshLayer()
                        self.presets = []
                        self.presetsTruncated = false
                        self.presetBrowser.clearSelection()
                        self.dispatcher?.cancelPending()
                    }
                }
            },
            onMessage: { [weak self] message in
                DispatchQueue.main.async { [weak self] in
                    self?.receive(message)
                }
            }
        )
        client.start()
        self.client = client
        lifecycle = LightroomLifecycle(preferences: preferences)
        DebugLog.write("Huefletch started")
        // A newer plug-in came with this version: in place now if Lightroom is
        // closed, otherwise as soon as it quits.
        PluginInstaller.shared.updateIfOutdated()

        if shortcutsWanted && AccessibilityPermission.isGranted {
            startShortcutMonitor()
        }
    }

    /// The secret the plug-in asks for with every request (BridgeToken).
    /// If it cannot be saved, the app still runs, but the plug-in refuses
    /// its requests, and the reason is shown with the errors.
    private func bridgeToken() -> String {
        do {
            return try BridgeToken.loadOrCreate(in: BridgeToken.defaultFolder())
        } catch {
            DebugLog.write("Bridge token unavailable: \(error.localizedDescription)")
            recordError("Huefletch could not save its bridge token, so the plug-in will refuse its requests: \(error.localizedDescription)")
            return BridgeToken.generate()
        }
    }

    func sendTestExposure() {
        send({ try .adjust(.develop, "Exposure", delta: 0.1) })
    }

    func sendConnectionCheck() {
        guard isConnected, health.canCheck(at: ProcessInfo.processInfo.systemUptime) else { return }
        send(.ping)
    }

    /// Asks the plug-in which catalog parameters this Lightroom does not accept.
    func checkParameterCatalog() {
        send(.query(.catalog))
    }

    func refreshPresets() {
        send(.query(.presets))
    }

    @ObservationIgnored private var layerConnected = false

    private func refreshLayer() {
        midi.invalidate()
        layerRevision &+= 1
        layerConnected = isConnected
        FloatingPanels.shared.closeRadial()
        guard let monitor else { return }
        let bindings = radialWorkspace.map { radial.layer(for: $0).analyze(keymap.keymap).bindings } ?? [:]
        monitor.configureLayer(bindings, context: EngineContext(module: context.module, tool: context.tool),
                               revision: layerRevision, accelerate: radial.accelerated)
    }

    func toggleRadial() {
        guard let space = radialWorkspace else {
            showNotice("Open Library or Develop in Lightroom Classic.")
            return
        }
        FloatingPanels.shared.toggleRadial(self, space: space)
    }

    func runRadial(_ slot: Int, revision: UInt64) {
        guard revision == layerRevision, let space = radialWorkspace,
              let action = radial.layer(for: space).action(at: slot) else { return }
        FloatingPanels.shared.closeRadial()
        guard layouts.workspace == space || action.command == .showEditingPanel || action.command == .showStudio else {
            showNotice("Unpin the editing workspace first.")
            return
        }
        switch action.command {
        case .showEditingPanel, .showStudio, .nextPanelLayout, .previousPanelLayout, .editPanelValue, .togglePanelLink:
            if let request = try? LightroomRequest.command(action.command) { send(request) }
        default:
            if basic.active && BasicCoordinator.comparisonViews.contains(action.command) {
                if basic.canRunTool { basic.compare(action.command) } else { showNotice("Wait for Lightroom.") }
            } else if space == .crop, layouts.current.panelTool == "compose",
                      let handle = CompositionPanel.ratio(action.command) {
                if basic.canRunTool { basic.frame(handle) } else { showNotice("Link the photo and wait for Lightroom.") }
            } else {
                performPanelAction(action.command, argument: action.argument)
            }
        }
    }

    func performPanelAction(_ command: LightroomCommandName, argument: String?) {
        guard isConnected, PanelWorkspace.resolve(context) == layouts.workspace,
              command.accepts(argument: argument) else { return }
        var fields = ["op": "panelAction", "workspace": layouts.workspace.rawValue, "command": command.rawValue]
        fields["argument"] = argument
        guard let bytes = try? JSONEncoder().encode(fields),
              let request = try? LightroomRequest.command(.studio, String(decoding: bytes, as: UTF8.self)) else { return }
        guard studio.yieldToBasic() else { showNotice("Wait for Studio to finish."); return }
        lastPanelAction = send(request)
        if lastPanelAction == nil { showNotice("Check the connection to Lightroom.") }
    }

    func linkBasic() {
        guard isConnected, !basic.active, PanelWorkspace.resolve(context) == layouts.workspace,
              layouts.current.needsLink else { return }
        guard studio.yieldToBasic() else {
            basic.stop("Wait for Studio to finish, then link again.")
            return
        }
        basic.link(layout: layouts.current) { [weak self] request in
            guard let self, self.isConnected else { return nil }
            return self.transmit(request)
        }
    }

    func reconnect() {
        guard !safeMode else { return }
        health.disconnect()
        basic.stop()
        isConnected = false
        refreshLayer()
        dispatcher?.cancelPending()
        client?.reconnect()
    }

    func toggleShortcuts() {
        guard !safeMode else { FloatingPanels.shared.showDiagnostics(self); return }
        if let monitor {
            monitorSession = nil
            monitor.stop()
            dispatcher?.cancelPending()
            self.monitor = nil
            importing = false
            refreshLayer()
            importWindow?.stop()
            importWindow = nil
            shortcutsWanted = false
            return
        }
        if let permissionWait {
            permissionWait.cancel()
            self.permissionWait = nil
            shortcutsWanted = false
            return
        }
        shortcutsWanted = true
        guard AccessibilityPermission.isGranted else {
            // macOS lists the app in Privacy & Security → Accessibility and
            // shows its prompt; the shortcuts start by themselves once allowed.
            AccessibilityPermission.request()
            permissionWait = Task { [weak self] in
                for _ in 0..<300 {
                    try? await Task.sleep(for: .seconds(1))
                    if Task.isCancelled { return }
                    if AccessibilityPermission.isGranted {
                        self?.permissionWait = nil
                        self?.startShortcutMonitor()
                        return
                    }
                }
                self?.permissionWait = nil
            }
            return
        }
        startShortcutMonitor()
    }

    private func startShortcutMonitor() {
        let session = UUID()
        let monitor = KeyEngineMonitor(keymap: keymap.keymap) { [weak self] intents in
            // Finish the synchronous event tap before updating SwiftUI or
            // calling the bridge. Drop work from a stopped/replaced monitor.
            DispatchQueue.main.async { [weak self] in
                guard let self, self.monitorSession == session else { return }
                if intents.contains(.togglePause(isPaused: true)) { self.midi.stopLive() }
                self.dispatcher?.handle(intents)
            }
        }
        monitor.update(module: context.module.isEmpty ? "develop" : context.module, tool: context.tool)
        monitor.update(importShortcuts: .forCurrentLayout)
        do {
            try monitor.start()
            monitorSession = session
            self.monitor = monitor
            refreshLayer()
        } catch {
            recordError(error.localizedDescription)
            return
        }
        let detector = ImportWindowDetector { [weak self] open in self?.importWindowDidChange(open) }
        importWindow = detector
        detector.start()
    }

    /// The Import keys work, and the Develop and Library keys pause, while
    /// Lightroom's Import window is in front.
    private func importWindowDidChange(_ open: Bool) {
        if open { monitor?.update(importShortcuts: .forCurrentLayout) }
        monitor?.update(isImportWindowOpen: open)
        importing = open
        refreshLayer()
        if open && isPaletteOpen { closePalette() }
    }

    /// Applies a keymap change and hands it to the running monitor.
    func editKeymap(_ change: (inout Keymap) throws -> Void) {
        do {
            try keymap.mutate(change)
            monitor?.update(keymap: keymap.keymap)
            refreshLayer()
        } catch {
            recordError(error.localizedDescription)
        }
    }

    /// Runs a keymap-store operation (restore, import…) and refreshes the monitor.
    func withKeymapStore(_ operation: (KeymapStore) throws -> Void) {
        do {
            try operation(keymap)
            monitor?.update(keymap: keymap.keymap)
            refreshLayer()
        } catch {
            recordError(error.localizedDescription)
        }
    }

    // MARK: Palette and Key Reference

    private func openPalette() {
        isPaletteOpen = true
    }

    func closePalette() {
        guard isPaletteOpen else { return }
        isPaletteOpen = false
        monitor?.paletteDidClose()
    }

    func toggleKeyReference() {
        setKeyReferenceVisible(!isKeyReferenceVisible)
    }

    func setKeyReferenceVisible(_ visible: Bool) {
        isKeyReferenceVisible = visible
    }

    /// Runs a Command Key action (command, preset, shortcut or macro), e.g.
    /// from the Palette or a Run button in the Commands tab.
    func perform(_ action: CommandKey.Action) {
        dispatcher?.handle([.action(action)])
    }

    private func showNotice(_ text: String) {
        overlay.showNotice(text, settings: overlaySettings)
    }

    // MARK: Bridge

    private func send(_ make: () throws -> LightroomRequest) {
        do {
            send(try make())
        } catch {
            recordError(error.localizedDescription)
        }
    }

    @discardableResult
    func send(_ request: LightroomRequest) -> Int? {
        if case .command(let name, _) = request.kind {
            switch name {
            case .showStudio: studio.open(self); return nil
            case .showEditingPanel: FloatingPanels.shared.showBasic(self); return nil
            case .togglePanelLink:
                if basic.active { basic.stop() }
                else { FloatingPanels.shared.showBasic(self); linkBasic() }
                return nil
            case .editPanelValue:
                if basic.canRunTool && !basic.readings.isEmpty { FloatingPanels.shared.editNumber(self, parameter: basic.focus.parameter) }
                else { showNotice("Link a layout with sliders first.") }
                return nil
            case .nextPanelLayout, .previousPanelLayout:
                layouts.cycle(by: name == .nextPanelLayout ? 1 : -1)
                FloatingPanels.shared.showBasic(self)
                return nil
            default:
                if basic.active, layouts.workspace == .develop, BasicCoordinator.comparisonViews.contains(name) {
                    if basic.canRunTool { basic.compare(name) }
                    else { showNotice("Wait for the linked edit to finish.") }
                    return nil
                }
            }
        }
        if basic.route(request.kind) { return nil }
        if basic.active {
            switch request.kind {
            case .query, .ping, .gesture, .command(.revealPanel, _): break
            default: basic.stop("Another control took over. Relink the photo.")
            }
        }
        return transmit(request)
    }

    private func transmit(_ request: LightroomRequest) -> Int? {
        DebugLog.write("Send \(RequestRecord(request).summary)")
        guard let client else {
            recordError("The local command client is not available.")
            return nil
        }
        let timestamp = ProcessInfo.processInfo.systemUptime
        let id = client.send(request) { [weak self] result in
            if case .failure(let error) = result {
                Task { @MainActor in
                    self?.health.writeFailed()
                    self?.recordError(error.localizedDescription)
                }
            }
        }
        if let id { health.sent(id: id, isPing: request.kind == .ping, at: timestamp) }
        return id
    }

    private func recordError(_ message: String) {
        Self.prepend(message, to: &errors)
    }

    private func receive(_ message: LightroomMessage) {
        switch message {
        case .ack(let ack):
            health.received(ack, at: ProcessInfo.processInfo.systemUptime)
            if let id = lastPanelAction, id == ack.id {
                lastPanelAction = nil
                if !ack.accepted { showNotice(ack.message ?? "Lightroom refused the action.") }
            }
            if basic.receive(ack, onEdit: { record($0) }) { return }
            if !studio.receive(ack) { record(ack) }
        case .context(let newContext):
            apply(newContext)
        case .result(let result):
            switch result {
            case .context(_, let newContext):
                apply(newContext)
            case .presets(let id, let items, let truncated):
                studio.presets(id: id, items: items, truncated: truncated)
                presetsTruncated = truncated
                presets = items
            case .catalog(_, let unsupported, let skipped):
                unsupportedParameters = unsupported
                DebugLog.write("Catalog check: unsupported \(unsupported), skipped \(skipped)")
            }
        }
    }

    private func apply(_ newContext: LightroomContext) {
        guard newContext != context else { if isConnected && !layerConnected { refreshLayer() }; return }
        let languageChanged = newContext.language != context.language
        if basic.active && (context.module != newContext.module || context.tool != newContext.tool) {
            basic.stop("The tool or module changed. Relink the photo.")
        }
        context = newContext
        layouts.follow(newContext)
        // Lightroom's shortcuts follow its interface language: the warnings
        // and the keys Huefletch presses follow it too (English when unknown).
        if languageChanged {
            LightroomShortcuts.activeLanguage = newContext.language
            lightroomKeysRevision += 1
            monitor?.update(importShortcuts: .forCurrentLayout)
        }
        monitor?.update(module: newContext.module, tool: newContext.tool)
        refreshLayer()
        DebugLog.write("Lightroom context: \(newContext.module) \(newContext.tool) (language \(newContext.language ?? "unknown"))")
        if !newContext.isMasking && isPaletteOpen { closePalette() }
    }

    /// Keeps the response and error lists short: a scroll gesture sends many requests per second.
    private static let historyLimit = 100

    private static func prepend<Element>(_ element: Element, to list: inout [Element]) {
        list.insert(element, at: 0)
        if list.count > historyLimit {
            list.removeLast(list.count - historyLimit)
        }
    }

    private func record(_ ack: LightroomAck) {
        DebugLog.write("Lightroom \(ack.accepted ? "accepted" : "rejected") #\(ack.id.map(String.init) ?? "-") \(ack.parameter ?? ""): \(ack.message ?? "")")
        Self.prepend(ack, to: &responses)
        if dispatcher?.didReceive(ack) == true { return }
        if ack.parameter != nil {
            if ack.accepted {
                acceptedAdjustments += 1
                overlay.show(ack: ack, settings: overlaySettings)
            } else {
                overlay.showNotice(ack.message ?? "Lightroom rejected the change", settings: overlaySettings)
            }
        }
        if !ack.accepted {
            recordError(ack.message ?? "The plug-in rejected the request.")
        }
    }
}

/// One sent request in a few words, for the debug log.
private struct RequestRecord {
    let title: String
    let detail: String?

    init(_ request: LightroomRequest) {
        switch request.kind {
        case .ping:
            title = "Connection check"; detail = nil
        case .adjust(let scope, let parameter, let delta):
            title = ParameterCatalog.descriptor(scope: scope, id: parameter)?.label ?? parameter
            detail = delta.formatted(.number.sign(strategy: .always()).precision(.fractionLength(0...3)))
        case .reset(let scope, let parameter):
            title = "Reset " + (ParameterCatalog.descriptor(scope: scope, id: parameter)?.label ?? parameter); detail = nil
        case .gesture(let phase, let parameter):
            title = "Gesture \(phase.rawValue)"; detail = parameter
        case .command(let name, let argument):
            title = name.rawValue; detail = name == .studio ? nil : argument
        case .query(let query):
            title = "Query \(query.rawValue)"; detail = nil
        }
    }

    var summary: String { detail.map { "\(title) \($0)" } ?? title }
}

/// The Accessibility permission the keyboard + scroll monitor needs.
@MainActor
enum AccessibilityPermission {
    static var isGranted: Bool { AXIsProcessTrusted() }

    /// Shows macOS's own prompt (which also adds Huefletch to the list) and
    /// opens the Accessibility pane, where the user switches it on.
    static func request() {
        let options = ["AXTrustedCheckOptionPrompt": true] as CFDictionary
        _ = AXIsProcessTrustedWithOptions(options)
        openSettings()
    }

    /// Opens System Settings → Privacy & Security → Accessibility.
    static func openSettings() {
        if let pane = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(pane)
        }
    }
}
