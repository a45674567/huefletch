import AppKit
import Observation
import HuefletchCore

@MainActor @Observable
final class MIDIDial {
    private(set) var sources = [MIDISource]()
    private(set) var selected: MIDISource?
    private(set) var map = MIDIMap()
    private(set) var learning: MIDIRole?
    private(set) var live = false
    private(set) var message = "Select an input to start practicing."
    private(set) var lastEvent = "Waiting for input"
    private(set) var directions = Set<FocusKey>()
    private(set) var practice = FocusPractice(map: Keymap())
    @ObservationIgnored private var interpreter = MIDIInterpreter()
    @ObservationIgnored private let input = MIDIInput()
    @ObservationIgnored private var poll: Task<Void, Never>?
    @ObservationIgnored private var activation: MainObservation?
    @ObservationIgnored private weak var store: CommandStore?
    @ObservationIgnored private var inSetup = false
    @ObservationIgnored private var frontmost = false
    private let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    /// A disconnected example for rendering the setup screen in CI.
    static func preview() -> MIDIDial {
        let dial = MIDIDial()
        let source = MIDISource(id: 1, uid: 1, name: "Studio Controller")
        dial.sources = [source]
        dial.selected = source
        for (i, role) in MIDIRole.allCases.enumerated() {
            dial.map.bindings[role] = MIDIControl(kind: i == 0 ? .cc : .note, group: 0, channel: 1,
                                                 number: i == 0 ? 16 : 35 + i)
        }
        dial.lastEvent = "Ch 1 · CC 16 · 1"
        dial.directions = [.increase, .decrease]
        dial.message = "Both directions received. Check the values before going live."
        return dial
    }

    var tested: Bool { directions.contains(.increase) && directions.contains(.decrease) }
    var canEnable: Bool { store?.safeMode != true && selected != nil && tested && learning == nil && map.valid && map.bindings[.encoder] != nil }
    private func key(_ source: MIDISource) -> String { "org.huefletch.midi.v1.\(source.uid)" }

    func open(_ owner: CommandStore) {
        store = owner
        inSetup = true
        stopLive()
        practice = FocusPractice(map: owner.keymap.keymap)
        refresh()
    }

    func closeSetup() {
        inSetup = false
        if !live { disconnect() }
    }

    func refresh() {
        do {
            sources = try input.sources()
            if let selected, !sources.contains(selected) { lostSource() }
        } catch {
            disconnect()
            message = "CoreMIDI is unavailable. \(error.localizedDescription)"
        }
    }

    func select(_ source: MIDISource?) {
        disconnect()
        guard let source else { return }
        do {
            guard try input.sources().contains(source) else { lostSource(); return }
            try input.connect(source)
        } catch {
            message = "Could not open the MIDI input. \(error.localizedDescription)"
            return
        }
        selected = source
        if let bytes = defaults.data(forKey: key(source)), bytes.count < 4096,
           let saved = try? JSONDecoder().decode(MIDIMap.self, from: bytes), saved.valid { map = saved }
        message = "Learn the encoder, then turn it in both directions."
        activation = MainObservation(NSWorkspace.didActivateApplicationNotification,
                                     center: NSWorkspace.shared.notificationCenter) { [weak self] in
            self?.invalidate()
        }
        poll = Task { @MainActor [weak self] in
            var tick = 0
            while !Task.isCancelled {
                do { try await Task.sleep(for: .milliseconds(16)) } catch { return }
                guard let self, self.selected == source else { return }
                tick = (tick + 1) % 60
                self.drain(checkSource: tick == 0)
            }
        }
    }

    private func lostSource() {
        disconnect()
        message = "The MIDI input disconnected. Refresh the list and reconnect."
    }

    func disconnect() {
        poll?.cancel()
        poll = nil
        activation = nil
        input.close()
        selected = nil
        live = false
        learning = nil
        interpreter = MIDIInterpreter()
        directions.removeAll()
        map = MIDIMap()
        lastEvent = "Waiting for input"
        message = "Select an input to start practicing."
    }

    func invalidate() {
        input.inbox.clear(before: ProcessInfo.processInfo.systemUptime)
        interpreter = MIDIInterpreter()
        frontmost = NSWorkspace.shared.frontmostApplication?.bundleIdentifier == LightroomLifecycle.bundleIdentifier
    }

    func learn(_ role: MIDIRole) {
        guard !live, selected != nil else { return }
        invalidate()
        learning = learning == role ? nil : role
        message = learning == nil ? "Learning canceled." :
            (role == .encoder ? "Turn the relative encoder one tick." : "Press and release the button.")
    }

    func change(_ update: (inout MIDIMap) -> Void) {
        guard !live, let selected else { return }
        var candidate = map
        update(&candidate)
        guard candidate.valid, let data = try? JSONEncoder().encode(candidate) else { return }
        if candidate.format != map.format || candidate.reversed != map.reversed ||
            candidate.bindings[.encoder] != map.bindings[.encoder] { directions.removeAll() }
        map = candidate
        defaults.set(data, forKey: key(selected))
        learning = nil
        invalidate()
        message = "Saved for this input. Test the controls in Practice."
    }

    func enable() {
        guard canEnable else { return }
        invalidate()
        live = true
        message = "Switch to Lightroom and link a selection. Use Next slider to start."
    }

    func stopLive() {
        live = false
        learning = nil
        invalidate()
        if !inSetup { disconnect() }
        else if selected != nil { message = "Practice is active. Photos are unchanged." }
    }

    private func drain(checkSource: Bool) {
        guard let store, let selected else { return }
        guard let words = input.inbox.take(now: ProcessInfo.processInfo.systemUptime) else {
            stopLive()
            message = "Input paused after a delay or burst. Test the control again."
            return
        }
        guard checkSource || !words.isEmpty else { return }
        guard MIDISource.lookup(selected.id) == selected else { lostSource(); return }
        guard !words.isEmpty else { return }
        let map = store.keymap.keymap
        let revision = store.basic.revision
        let layer = store.layerRevision
        if live {
            guard frontmost, NSWorkspace.shared.frontmostApplication?.bundleIdentifier == LightroomLifecycle.bundleIdentifier,
                  store.radialWorkspace == store.layouts.workspace, store.basic.canFocus else {
                interpreter = MIDIInterpreter()
                return
            }
        }
        for word in words {
            guard let event = MIDIMessage(word) else { continue }
            lastEvent = "\(event.control.label) · \(event.value)"
            if let role = learning {
                guard event.value > 0 else { continue }
                var candidate = self.map
                guard candidate.learn(role, from: event) else {
                    message = "Choose an unused control. The encoder must send CC messages."
                    return
                }
                change { $0 = candidate }
                return
            }
            switch interpreter.interpret(event, map: self.map) {
            case .ignore: continue
            case .unexpected:
                stopLive()
                directions.removeAll()
                message = "Check the encoder format. Use relative values of 1–8 ticks."
                return
            case .move(let action, let count):
                if !live && (action == .increase || action == .decrease) {
                    directions.insert(action)
                    message = tested ? "Both directions received. Check the values before going live." : "Now turn the other way."
                }
                for _ in 0..<count {
                    if live {
                        guard revision == store.basic.revision, layer == store.layerRevision else { return }
                        _ = store.basic.turn(action, map: map, revision: revision)
                    } else {
                        practice.turn(action, map: map)
                    }
                }
            }
        }
    }
}
