import Foundation
import HuefletchCore

/// The flag means the previous session didn't exit normally, which may also
/// happen after a force quit or power loss. It never proves there was a crash.
@MainActor
final class StartupRecovery {
    static let shared = StartupRecovery(defaults: .standard)
    private let defaults: UserDefaults
    private let key = "org.huefletch.session.unfinished"
    private(set) var active = false

    init(defaults: UserDefaults) { self.defaults = defaults }

    func begin(requested: Bool) {
        active = requested || defaults.bool(forKey: key)
        defaults.set(true, forKey: key)
    }

    func resume() { active = false }
    func finish() { defaults.removeObject(forKey: key) }
}

/// Keep only request timestamps, counters and validated version numbers.
/// The UI samples this on a timer so editing never renders a chart per tick.
@MainActor
final class BridgeDiagnostics {
    enum Probe: String, Codable {
        case offline = "Disconnected", idle = "Not checked", waiting = "Checking"
        case current = "Matches app", different = "Different version", unknown = "Version unavailable"
        case refused = "Check rejected", timeout = "No reply"
    }

    struct Stats: Codable, Equatable {
        let probe: Probe
        let loadedVersion: String?
        let pingMS: Int?
        let editSamples: Int
        let medianMS: Int?
        let p95MS: Int?
        let replies: Int
        let rejected: Int
        let interruptions: Int
        let checkTimeouts: Int
        let writeFailures: Int
    }

    static let sampleLimit = 256
    static let capacity = 512
    private struct Start {
        let id: Int
        let time: TimeInterval
    }
    private var pending = [Start?](repeating: nil, count: capacity)
    private var samples = [Int]()
    private var cursor = 0
    private var ping: Start?
    private var loaded: String?
    private var lastPing: Int?
    private var probe: Probe = .offline
    private var replies = 0
    private var rejected = 0
    private var interruptions = 0
    private var checkTimeouts = 0
    private var failures = 0
    private let expected: String

    init(version: String) { expected = version }

    func connected() {
        if probe == .offline { probe = .idle }
    }

    func disconnect() {
        if probe != .offline { interruptions += 1 }
        probe = .offline
        clearPending()
    }

    func reset() {
        samples.removeAll(keepingCapacity: true)
        cursor = 0
        replies = 0
        rejected = 0
        interruptions = 0
        checkTimeouts = 0
        failures = 0
        if probe != .offline { probe = .idle }
        clearPending()
    }

    private func clearPending() {
        pending = Array(repeating: nil, count: Self.capacity)
        ping = nil
        loaded = nil
        lastPing = nil
    }

    private func expire(at now: TimeInterval) {
        if let ping, now - ping.time >= 3 {
            self.ping = nil
            probe = .timeout
            checkTimeouts += 1
        }
    }

    func canCheck(at now: TimeInterval) -> Bool {
        expire(at: now)
        return probe != .offline && ping == nil
    }

    func sent(id: Int, isPing: Bool, at now: TimeInterval) {
        guard probe != .offline, id > 0, now.isFinite else { return }
        let entry = Start(id: id, time: now)
        if isPing {
            ping = entry
            probe = .waiting
            lastPing = nil
            loaded = nil
        } else {
            // Adjacent adjustments may be merged. The bridge answers with
            // the final ID only. An overwritten start is never a timeout.
            pending[id % Self.capacity] = entry
        }
    }

    func writeFailed() { failures += 1 }

    func received(_ ack: LightroomAck, at now: TimeInterval) {
        guard let id = ack.id, id > 0, now.isFinite, probe != .offline else { return }
        expire(at: now)
        if let ping, ping.id == id {
            self.ping = nil
            if !ack.accepted {
                probe = .refused
                rejected += 1
                return
            }
            lastPing = Self.elapsed(ping.time, now)
            loaded = Self.checkedVersion(ack.pluginVersion)
            probe = loaded == nil ? .unknown : (loaded == expected ? .current : .different)
            return
        }
        guard let start = pending[id % Self.capacity], start.id == id else { return }
        pending[id % Self.capacity] = nil
        replies += 1
        guard ack.accepted else { rejected += 1; return }
        guard ack.parameter != nil, let elapsed = Self.elapsed(start.time, now) else { return }
        if samples.count < Self.sampleLimit { samples.append(elapsed) }
        else { samples[cursor] = elapsed }
        cursor = (cursor + 1) % Self.sampleLimit
    }

    private static func elapsed(_ start: TimeInterval, _ end: TimeInterval) -> Int? {
        let milliseconds = (end - start) * 1000
        guard (0...86_400_000).contains(milliseconds) else { return nil }
        return Int(milliseconds.rounded())
    }

    nonisolated static func checkedVersion(_ value: String?) -> String? {
        guard let value, value.utf8.count <= 48,
              value.range(of: #"^[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}(-(preview|beta|rc)\.[0-9]{1,6})?\z"#,
                          options: .regularExpression) != nil else { return nil }
        return value
    }

    func stats(at now: TimeInterval) -> Stats {
        expire(at: now)
        let sorted = samples.sorted()
        func percentile(_ percent: Int) -> Int? {
            sorted.isEmpty ? nil : sorted[(sorted.count * percent - 1) / 100]
        }
        return Stats(probe: probe, loadedVersion: loaded, pingMS: lastPing,
                     editSamples: sorted.count, medianMS: percentile(50), p95MS: percentile(95),
                     replies: replies, rejected: rejected, interruptions: interruptions,
                     checkTimeouts: checkTimeouts, writeFailures: failures)
    }
}

struct InputTotals: Codable, Equatable {
    var presses = 0
    var releases = 0
    var repeats = 0
    var scrollEvents = 0
    var clicks = 0
}

/// A closed export schema. No URLs, logs, arbitrary SDK strings or input
/// details can be added to the report by a controller, keymap or plug-in.
struct HealthReport: Encodable {
    enum Plugin: String, Codable {
        case unavailable = "Unavailable", missing = "Not installed", older = "Update available"
        case newer = "Newer than app", modified = "Modified", matching = "Matches app"

        init(_ status: PluginInstallStatus?) {
            switch status {
            case nil: self = .unavailable
            case .notInstalled: self = .missing
            case .outdated: self = .older
            case .newerInstalled: self = .newer
            case .modified: self = .modified
            case .upToDate: self = .matching
            }
        }
    }
    enum Shortcuts: String, Codable { case on = "On", off = "Off", paused = "Paused", pending = "Awaiting permission" }
    enum MIDI: String, Codable { case live = "Live", practice = "Practice", off = "Off" }

    let schema = 1
    let appVersion: String?
    let build: Int?
    let macOS: String
    let architecture: String
    let bridgeProtocol = LightroomRequest.protocolVersion
    let safeMode: Bool
    let lightroomRunning: Bool
    let installedPlugin: Plugin
    let accessibility: Bool
    let shortcuts: Shortcuts
    let midi: MIDI
    let bridge: BridgeDiagnostics.Stats
    let inputTest: InputTotals

    @MainActor
    init(store: CommandStore, totals: InputTotals) {
        appVersion = BridgeDiagnostics.checkedVersion(SupportLinks.appVersion)
        build = (Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String).flatMap(Int.init)
        let os = ProcessInfo.processInfo.operatingSystemVersion
        macOS = "\(os.majorVersion).\(os.minorVersion).\(os.patchVersion)"
        #if arch(arm64)
        architecture = "arm64"
        #else
        architecture = "x86_64"
        #endif
        safeMode = store.safeMode
        lightroomRunning = LightroomLifecycle.isLightroomRunning
        installedPlugin = Plugin(PluginInstaller.shared.status)
        accessibility = AccessibilityPermission.isGranted
        shortcuts = store.shortcutState
        midi = store.midi.live ? .live : (store.midi.selected == nil ? .off : .practice)
        bridge = store.health.stats(at: ProcessInfo.processInfo.systemUptime)
        inputTest = totals
    }

    func encoded() throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try encoder.encode(self)
    }
}
