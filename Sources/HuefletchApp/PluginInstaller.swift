import AppKit
import Foundation
import HuefletchCore
import Observation

/// Installs, updates and removes the Lightroom Classic plug-in that ships
/// inside Huefletch.app (Contents/Resources/Huefletch.lrplugin).
///
/// Lightroom keeps plug-in code in memory, so files are only replaced while
/// it is closed. When it is open, "Quit Lightroom & install" asks it to quit
/// normally (exactly like ⌘Q, so its own dialogs still appear), installs, and
/// opens it again. Lightroom is never force-quit.
@MainActor
@Observable
final class PluginInstaller {
    static let shared = PluginInstaller()

    enum Phase: Equatable {
        case idle
        case working(String)
        case finished(String)
        case failed(String)
    }

    private static let pauseKey = "org.huefletch.plugin.pauseAutomatic"
    var automaticUpdates = !UserDefaults.standard.bool(forKey: PluginInstaller.pauseKey) {
        didSet { UserDefaults.standard.set(!automaticUpdates, forKey: Self.pauseKey) }
    }

    private(set) var status: PluginInstallStatus?
    /// Set when this build has no readable bundled plug-in (e.g. `swift run`).
    private(set) var bundleProblem: String?
    private(set) var isLightroomRunning = false
    private(set) var phase: Phase = .idle

    @ObservationIgnored private var observers: [MainObservation] = []
    @ObservationIgnored private let operation: PluginInstallOperation?
    /// One install/remove/restart at a time (double clicks, menu + button).
    private(set) var isBusy = false

    init(environment rawEnvironment: [String: String] = ProcessInfo.processInfo.environment) {
        let home = FileManager.default.homeDirectoryForCurrentUser
        // HUEFLETCH_* overrides exist for tests and development only; a
        // distributed (release) build ignores them.
        #if DEBUG
        let environment = rawEnvironment
        #else
        let environment: [String: String] = [:]
        _ = rawEnvironment
        #endif
        let modules = environment["HUEFLETCH_MODULES_DIR"].map { URL(fileURLWithPath: $0, isDirectory: true) }
            ?? PluginInstallLayout.modulesDirectory(home: home)
        let backups = environment["HUEFLETCH_BACKUP_DIR"].map { URL(fileURLWithPath: $0, isDirectory: true) }
            ?? (environment["HUEFLETCH_MODULES_DIR"] != nil
                ? modules.deletingLastPathComponent().appending(path: "Huefletch-plugin-backups", directoryHint: .isDirectory)
                : PluginInstallLayout.backupDirectory(home: home))
        let source = environment["HUEFLETCH_PLUGIN_SOURCE"].map { URL(fileURLWithPath: $0, isDirectory: true) }
            ?? Bundle.main.resourceURL?.appending(path: PluginInstallLayout.bundleName, directoryHint: .isDirectory)

        if let source, FileManager.default.fileExists(atPath: source.appending(path: "Info.lua").path) {
            operation = PluginInstallOperation(source: source, modulesDirectory: modules, backupDirectory: backups)
        } else {
            operation = nil
            bundleProblem = "This build does not include the Lightroom plug-in. Download Huefletch from GitHub, or build it with Scripts/build-macos-app.sh."
        }

        let center = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.didLaunchApplicationNotification, NSWorkspace.didTerminateApplicationNotification] {
            let quits = name == NSWorkspace.didTerminateApplicationNotification
            observers.append(MainObservation(name, center: center, matching: LightroomLifecycle.isLightroom) { [weak self] in
                self?.refreshLightroomState()
                if quits { self?.updateIfOutdated() }
            })
        }
        refresh()
    }

    var installedLocation: URL? { operation?.destination }

    /// True when the installed plug-in matches (or is newer than) the bundled one.
    var isReady: Bool {
        switch status {
        case .upToDate, .newerInstalled: true
        default: false
        }
    }

    var isWorking: Bool {
        if case .working = phase { return true }
        return false
    }

    func refresh() {
        refreshLightroomState()
        guard let operation else {
            status = nil
            return
        }
        do {
            status = try operation.status()
            bundleProblem = nil
        } catch {
            status = nil
            bundleProblem = error.localizedDescription
        }
    }

    func refreshLightroomState() {
        isLightroomRunning = Self.runningLightroom != nil
    }

    /// A newer plug-in came with this app: it replaces the installed one by
    /// itself whenever Lightroom is closed, at launch or as soon as Lightroom
    /// quits, keeping the old copy in the backup folder. Only an older copy of
    /// Huefletch's own plug-in (`updatesAutomatically`).
    func updateIfOutdated() {
        guard automaticUpdates, !StartupRecovery.shared.active else { return }
        guard !isBusy, !LightroomLifecycle.isRestartingLightroom else { return }
        refresh()
        guard status?.updatesAutomatically == true, !isLightroomRunning, operation?.canUpdateAutomatically == true else { return }
        DebugLog.write("Updating the plug-in by itself")
        performInstall()
    }

    /// Installs or updates. Lightroom must be closed.
    func install() {
        guard !isBusy else { return }
        performInstall()
    }

    private func performInstall() {
        guard let operation, lightroomIsClosed() else { return }
        perform("Installing the plug-in…") {
            let backup = try operation.install()
            return backup == nil
                ? "Plug-in installed. Open Lightroom Classic: Huefletch connects by itself."
                : "Plug-in updated. The previous copy is in Backups."
        }
    }

    /// Moves the installed plug-in to the backup folder. Lightroom must be closed.
    func remove() {
        guard let operation, !isBusy, lightroomIsClosed() else { return }
        perform("Removing the plug-in…") {
            _ = try operation.remove()
            return "Plug-in removed from Lightroom. A copy is kept in Huefletch's backup folder."
        }
    }

    /// Quits Lightroom normally (if it is open), installs, and opens it again
    /// only if it was open. If installing fails after quitting, Lightroom is
    /// reopened anyway so the user is never left without it.
    func quitLightroomAndInstall() async {
        guard operation != nil, !isBusy else { return }
        isBusy = true
        LightroomLifecycle.beginRestart()
        defer {
            isBusy = false
            LightroomLifecycle.endRestart()
        }
        guard let quit = await quitLightroom() else { return }
        performInstall()
        guard quit.wasRunning, let url = quit.appURL else { return }
        await openLightroom(at: url, afterInstall: phase)
    }

    /// Quits and reopens Lightroom so it loads the plug-in (or opens it).
    func restartLightroom() async {
        guard !isBusy else { return }
        isBusy = true
        LightroomLifecycle.beginRestart()
        defer {
            isBusy = false
            LightroomLifecycle.endRestart()
        }
        guard let quit = await quitLightroom() else { return }
        guard let url = quit.appURL else {
            phase = .failed("Lightroom Classic was not found on this Mac.")
            return
        }
        await openLightroom(at: url)
    }

    func openLightroom() async {
        guard !isBusy else { return }
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: LightroomLifecycle.bundleIdentifier) else {
            phase = .failed("Lightroom Classic was not found on this Mac.")
            return
        }
        isBusy = true
        defer { isBusy = false }
        await openLightroom(at: url)
    }

    func verifiedBackups() async throws -> [PluginBackup] {
        guard let operation else { return [] }
        return try await Task.detached(priority: .userInitiated) { try operation.backups() }.value
    }

    func restore(_ backup: PluginBackup) {
        guard let operation, !isBusy, lightroomIsClosed() else { return }
        perform("Restoring the plug-in…") {
            try operation.restore(backup)
            automaticUpdates = false
            return "Restored \(backup.version). Automatic plug-in updates are off. Reopen Lightroom Classic to load this version."
        }
    }

    var hasBackupFolder: Bool {
        guard let operation else { return false }
        return FileManager.default.fileExists(atPath: operation.backupDirectory.path)
    }

    func showBackups() {
        guard let operation else { return }
        if FileManager.default.fileExists(atPath: operation.backupDirectory.path) {
            NSWorkspace.shared.open(operation.backupDirectory)
        } else {
            phase = .finished("Backups appear here after the first update or removal.")
        }
    }

    func revealInFinder() {
        guard let operation else { return }
        if operation.isInstalled {
            NSWorkspace.shared.activateFileViewerSelecting([operation.destination])
        } else {
            NSWorkspace.shared.activateFileViewerSelecting([operation.modulesDirectory])
        }
    }

    // MARK: Private

    /// Files are only replaced while Lightroom is closed: false, with the
    /// reason in `phase`, while it is open.
    private func lightroomIsClosed() -> Bool {
        refreshLightroomState()
        guard isLightroomRunning else { return true }
        phase = .failed(PluginInstallError.lightroomIsRunning.errorDescription ?? "Quit Lightroom Classic first.")
        return false
    }

    private static var runningLightroom: NSRunningApplication? {
        NSRunningApplication.runningApplications(withBundleIdentifier: LightroomLifecycle.bundleIdentifier).first
    }

    private struct QuitResult {
        /// Where Lightroom lives (nil when it is not installed).
        let appURL: URL?
        /// Whether it was open, i.e. whether to reopen it afterwards.
        let wasRunning: Bool
    }

    /// Asks Lightroom to quit like ⌘Q and waits (up to 3 minutes, for its own
    /// catalog-backup dialog). Nil when it refused or is still open.
    private func quitLightroom() async -> QuitResult? {
        guard let lightroom = Self.runningLightroom else {
            refreshLightroomState()
            return QuitResult(
                appURL: NSWorkspace.shared.urlForApplication(withBundleIdentifier: LightroomLifecycle.bundleIdentifier),
                wasRunning: false
            )
        }
        let appURL = lightroom.bundleURL
        phase = .working("Waiting for Lightroom Classic to quit… (answer any dialog it shows)")
        guard lightroom.terminate() else {
            phase = .failed("Lightroom Classic did not accept the request to quit. Quit it yourself, then try again.")
            return nil
        }
        for _ in 0..<360 {
            if lightroom.isTerminated { break }
            try? await Task.sleep(for: .milliseconds(500))
        }
        refreshLightroomState()
        guard lightroom.isTerminated else {
            phase = .failed("Lightroom Classic is still open. Finish any dialog it shows (e.g. catalog backup), then try again.")
            return nil
        }
        return QuitResult(appURL: appURL, wasRunning: true)
    }

    /// Launch Services may complete on a background queue. Await AppKit so
    /// the installer resumes on the main actor before updating the guide.
    func openLightroom(at url: URL, afterInstall result: Phase? = nil) async {
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = true
        phase = .working("Opening Lightroom Classic…")
        do {
            _ = try await NSWorkspace.shared.openApplication(at: url, configuration: configuration)
            switch result {
            case .failed(let reason):
                phase = .failed(reason + " Lightroom Classic was reopened.")
            case .finished(let message):
                phase = .finished(message + " Lightroom Classic was reopened.")
            default:
                phase = .finished("Lightroom Classic opened. Huefletch will connect automatically.")
            }
        } catch {
            let context: String
            switch result {
            case .failed(let message), .finished(let message): context = message + " "
            default: context = ""
            }
            phase = .failed(context + "Could not open Lightroom Classic: \(error.localizedDescription)")
        }
        refreshLightroomState()
    }

    private func perform(_ working: String, _ action: () throws -> String) {
        phase = .working(working)
        do {
            let message = try action()
            phase = .finished(message)
            DebugLog.write("Plug-in: \(message)")
        } catch {
            phase = .failed(error.localizedDescription)
            DebugLog.write("Plug-in operation failed: \(error.localizedDescription)")
        }
        refresh()
    }
}
