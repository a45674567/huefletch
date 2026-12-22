import Foundation
import Observation
import HuefletchCore

/// One linked selection shared by the Basic window and its Dial Keys.
/// A snapshot contains actual host readings. Keep queued targets separate.
@MainActor @Observable
final class BasicCoordinator {
    struct Reading: Codable, Equatable {
        let value: Double
        let minimum: Double
        let maximum: Double

        var valid: Bool {
            minimum.isFinite && maximum.isFinite && value.isFinite &&
            minimum < maximum && minimum >= -10_000 && maximum <= 10_000 &&
            value >= minimum && value <= maximum
        }
    }

    static let controls = ["Exposure", "Contrast", "Highlights", "Shadows"]
    @ObservationIgnored private var parameters = BasicCoordinator.controls
    @ObservationIgnored private var workspace = PanelWorkspace.develop
    private struct Operation {
        let id: String
        let action: String
        var value: Double
        var wheel = false
        var previous: Double?
    }
    private enum ToolAction {
        case compare(LightroomCommandName)
        case preset(String), amount(String, Double, Double), frame(String, Double, Double)

        var fields: [String: Any] {
            switch self {
            case .compare(let name): return ["command": name.rawValue]
            case .preset(let id): return ["action": "apply", "preset": id]
            case .amount(let id, let previous, let value):
                return ["action": "amount", "preset": id, "previous": previous, "value": value, "confirmed": true]
            case .frame(let handle, let x, let y): return ["action": "frame", "handle": handle, "x": x, "y": y]
            }
        }
    }

    private enum Request {
        case arm, read, reselect, edit(Operation), tool(ToolAction)
    }
    private(set) var readings = [String: Reading]()
    private(set) var targets = [String: Double]()
    private(set) var status = "Select one photo in Develop."
    private(set) var active = false
    private(set) var syncing = false
    private(set) var focus = FocusDial()
    @ObservationIgnored var focusBoundary: (() -> Void)?
    private var loaded = false {
        didSet {
            guard loaded != oldValue else { return }
            focus = FocusDial()
            focusBoundary?()
        }
    }
    var canFocus: Bool { ready && held == nil && !parameters.isEmpty && FocusKey.supports(workspace) }

    func clearFocus() {
        focus = FocusDial()
        focusBoundary?()
    }

    @discardableResult
    func turn(_ key: FocusKey, map: Keymap, revision: UUID) -> Bool {
        guard revision == self.revision, canFocus,
              parameters.allSatisfy({ readings[$0] != nil }) else { return false }
        if let (id, delta) = focus.handle(key, controls: parameters, map: map) {
            step(id, by: delta)
        }
        return focus.parameter != nil
    }
    private(set) var revision = UUID()
    static let comparisonViews: [LightroomCommandName] = [.viewDevelopBefore, .viewDevelopLoupe,
        .viewDevelopBeforeAfterHoriz, .viewDevelopBeforeAfterVert]

    func compare(_ view: LightroomCommandName) {
        guard workspace == .develop, Self.comparisonViews.contains(view) else { return }
        perform(.compare(view))
    }

    /// Reject a stale draft both here and at the SDK write.
    @discardableResult
    func submit(_ id: String, value: Double, original: Reading, revision: UUID) -> Bool {
        guard canRunTool, revision == self.revision, readings[id] == original,
              value.isFinite, value != original.value,
              (original.minimum...original.maximum).contains(value) else { return false }
        toolBusy = true
        enqueue(Operation(id: id, action: "exact", value: value, previous: original.value))
        return active
    }
    private(set) var appliedPreset: String?
    private(set) var amount: Reading?
    private(set) var toolBusy = false
    private(set) var frameResult: String?
    @ObservationIgnored private var panelTool: String?
    @ObservationIgnored private var waitingTool: ToolAction?
    var ready: Bool { active && loaded && !toolBusy }
    var canRunTool: Bool { ready && !syncing && held == nil }

    func applyPreset(_ id: String) {
        guard panelTool == "preset", appliedPreset != id, LightroomCommandName.applyPreset.accepts(argument: id) else { return }
        perform(.preset(id))
    }

    func setAmount(for id: String, previous: Double, value: Double, confirmed: Bool) {
        guard panelTool == "preset", let amount, confirmed, id == appliedPreset,
              previous == amount.value, value.isFinite, value != previous,
              (amount.minimum...amount.maximum).contains(value) else { return }
        perform(.amount(id, previous, value))
    }

    func frame(_ handle: String, x: Double = 0, y: Double = 0) {
        guard panelTool == "compose", x.isFinite, y.isFinite, abs(x) <= 10, abs(y) <= 10 else { return }
        perform(.frame(handle, x, y))
    }

    private func perform(_ action: ToolAction) {
        guard canRunTool else { return }
        toolBusy = true
        syncing = true
        if pending == nil { issue(.tool(action)) }
        else { waitingTool = action }
    }
    @ObservationIgnored private var ticket: String?
    @ObservationIgnored private var sequence = 0
    @ObservationIgnored private var pending: (id: Int, request: Request)?
    @ObservationIgnored private var queue = [Operation]()
    @ObservationIgnored private var timer: Task<Void, Never>?
    @ObservationIgnored private var send: ((LightroomRequest) -> Int?)?
    @ObservationIgnored private var cancelled = Set<Int>()
    private var held: String?
    @ObservationIgnored private var blocked: String?

    func link(layout: PanelLayout? = nil, send: @escaping (LightroomRequest) -> Int?) {
        guard !active else { return }
        if let layout, !layout.valid || !layout.needsLink { return }
        panelTool = layout?.panelTool
        parameters = layout?.parameters ?? Self.controls
        workspace = layout?.workspace ?? .develop
        active = true
        status = "Checking selection…"
        self.send = send
        issue(.arm)
    }

    func stop(_ message: String = "Select one photo in Develop.") {
        timer?.cancel()
        timer = nil
        if let id = pending?.id {
            if cancelled.count > 64 { cancelled.removeAll() }
            cancelled.insert(id)
        }
        if let held { blocked = held }
        pending = nil
        queue.removeAll()
        awaitingSelection = false
        targets.removeAll()
        readings.removeAll()
        active = false
        revision = UUID()
        loaded = false
        waitingTool = nil
        toolBusy = false
        appliedPreset = nil
        amount = nil
        frameResult = nil
        syncing = false
        ticket = nil
        send = nil
        sequence = 0
        status = message
    }

    var canChooseColor: Bool { !active || (ready && !syncing && held == nil) }

    // A reselect is a read on the same ticket. If a refresh is already
    // in flight, let it finish but discard its old channel values.
    @ObservationIgnored private var awaitingSelection = false

    func reselect(_ layout: PanelLayout) {
        guard active, layout.parameters != parameters else { return }
        guard canChooseColor, workspace == .develop, layout.workspace == workspace,
              layout.valid, !layout.parameters.isEmpty else {
            stop("Layout changed. Relink the photo.")
            return
        }
        parameters = layout.parameters
        revision = UUID()
        readings.removeAll()
        targets.removeAll()
        loaded = false
        status = "Reading color…"
        if pending != nil { awaitingSelection = true }
        else { issue(.reselect) }
    }

    func moveWheel(_ range: GradeRange, to point: GradePoint) {
        let hue = range.controls[0], sat = range.controls[1]
        guard ready, let h = readings[hue], let s = readings[sat],
              point.hue.isFinite, point.saturation.isFinite else { return }
        // Replace only the unsent tail of this drag. Each write still gets
        // its own target check, sequence number and acknowledgement.
        while queue.last?.wheel == true { queue.removeLast() }
        for (id, reading, value) in [(hue, h, point.hue), (sat, s, point.saturation)] {
            if !active { return }
            enqueue(Operation(id: id, action: "set",
                              value: min(reading.maximum, max(reading.minimum, value)), wheel: true))
        }
    }

    func set(_ id: String, _ target: Double) {
        guard ready, let reading = readings[id], target.isFinite else { return }
        let value = min(reading.maximum, max(reading.minimum, target))
        enqueue(Operation(id: id, action: "set", value: value))
    }

    func step(_ id: String, by delta: Double) {
        guard ready, let descriptor = ParameterCatalog.descriptor(scope: .develop, id: id),
              readings[id] != nil, delta.isFinite, delta != 0, abs(delta) <= descriptor.maximumDelta else { return }
        enqueue(Operation(id: id, action: "step", value: delta))
    }

    func reset(_ id: String) {
        guard ready, readings[id] != nil else { return }
        enqueue(Operation(id: id, action: "reset", value: 0))
    }

    /// Preserve native begin/end tracking. A gesture that lost its target must
    /// never fall through to a regular adjustment on a newly selected photo.
    func route(_ kind: LightroomRequest.Kind) -> Bool {
        switch kind {
        case .gesture(.begin, let id):
            blocked = nil
            held = active && parameters.contains(id ?? "") ? id : nil
        case .gesture(.end, _):
            held = nil
            blocked = nil
        case .adjust(.develop, let id, let delta):
            if blocked == id { return true }
            if active && parameters.contains(id) { step(id, by: delta); return true }
        case .reset(.develop, let id):
            if blocked == id { return true }
            if active && parameters.contains(id) { reset(id); return true }
        default: break
        }
        return false
    }

    private func enqueue(_ op: Operation) {
        if let last = queue.last, last.id == op.id, last.action == op.action,
           last.wheel == op.wheel, op.action == "set" || op.action == "reset" {
            queue.removeLast()
        } else if let last = queue.last, last.id == op.id, last.action == "step", op.action == "step",
                  let descriptor = ParameterCatalog.descriptor(scope: .develop, id: op.id),
                  last.value.sign == op.value.sign, abs(last.value + op.value) <= descriptor.maximumDelta {
            queue.removeLast()
            var total = op
            total.value += last.value
            queue.append(total)
            return
        }
        guard queue.count < 24 else {
            stop("Lightroom is busy. Check the photo and relink.")
            return
        }
        if op.action == "set" { targets[op.id] = op.value }
        queue.append(op)
        syncing = true
        if pending == nil { flush() }
    }

    private func flush() {
        guard active, pending == nil else { return }
        if !queue.isEmpty { issue(.edit(queue.removeFirst())); return }
        // Let asynchronous Lightroom writes settle before requesting readback.
        timer?.cancel()
        let delay = syncing ? 180 : 650
        timer = Task { [weak self] in
            do { try await Task.sleep(for: .milliseconds(delay)) } catch { return }
            guard !Task.isCancelled else { return }
            self?.refresh()
        }
    }

    func refresh() {
        guard active, pending == nil, ticket != nil else { return }
        issue(.read)
    }

    private func issue(_ request: Request) {
        timer?.cancel()
        var payload: [String: Any] = ["op": "arm", "group": "Panel",
                                      "workspace": workspace.rawValue, "controls": parameters]
        if let panelTool { payload["panelTool"] = panelTool }
        if let ticket {
            sequence += 1
            payload = ["op": "read", "ticket": ticket, "seq": sequence]
            if case .reselect = request {
                payload["op"] = "reselect"
                payload["workspace"] = workspace.rawValue
                payload["controls"] = parameters
            }
            if case .tool(let action) = request {
                if case .compare = action { payload["op"] = "panelView" }
                else { payload["op"] = "panelTool" }
                payload.merge(action.fields) { _, new in new }
            }
            if case .edit(let op) = request {
                payload["op"] = "edit"
                payload["choice"] = op.id
                payload["action"] = op.action
                payload["value"] = op.value
                if let previous = op.previous { payload["previous"] = previous }
            }
        }
        guard let bytes = try? JSONSerialization.data(withJSONObject: payload),
              let command = try? LightroomRequest.command(.studio, String(decoding: bytes, as: UTF8.self)),
              let id = send?(command) else { stop("Connect to Lightroom and relink."); return }
        pending = (id, request)
        timer = Task { [weak self] in
            do { try await Task.sleep(for: .seconds(4)) } catch { return }
            guard !Task.isCancelled, self?.pending?.id == id else { return }
            self?.stop("No reply. Check the photo before relinking.")
        }
    }

    /// Returns true for panel traffic. Acknowledged writes also feed the shared HUD.
    func receive(_ ack: LightroomAck, onEdit: (LightroomAck) -> Void = { _ in }) -> Bool {
        guard let id = ack.id else { return false }
        if cancelled.remove(id) != nil { return true }
        guard let current = pending, current.id == id else { return false }
        timer?.cancel()
        pending = nil
        let text = ack.message ?? ""
        guard ack.accepted else {
            if text.contains("Unknown control") || text.contains("Slider outside workspace") || text.contains("Unknown operation") {
                stop("Install the bundled plug-in and restart Lightroom.")
            } else if text.contains("Reconnect Studio") {
                stop("Link expired or selection changed. Relink to edit.")
            } else {
                stop(text.isEmpty ? "Lightroom refused the request." : String(text.suffix(120)))
            }
            return true
        }
        switch current.request {
        case .arm:
            guard text.hasPrefix("HF5/"), (5...100).contains(text.utf8.count) else {
                stop("Unexpected link reply. Check the plug-in."); return true
            }
            ticket = String(text.dropFirst(4))
            issue(.read)
            return true
        case .read, .reselect:
            if awaitingSelection {
                awaitingSelection = false
                issue(.reselect)
                return true
            }
            guard text.hasPrefix("HFBasic/"),
                  var values = try? JSONDecoder().decode([String: Reading].self, from: Data(text.dropFirst(8).utf8)),
                  values.values.allSatisfy(\.valid) else {
                stop("Invalid slider data. Check the plug-in."); return true
            }
            if panelTool == "preset", appliedPreset != nil {
                amount = values.removeValue(forKey: "PresetAmount")
            }
            guard Set(values.keys) == Set(parameters) else {
                stop("Invalid slider data. Check the plug-in."); return true
            }
            if let action = waitingTool {
                waitingTool = nil
                issue(.tool(action))
                return true
            }
            readings = values
            loaded = true
            toolBusy = false
            if queue.isEmpty {
                targets.removeAll()
                syncing = false
            }
            status = "Linked to selection"
        case .tool(let action):
            switch action {
            case .compare(let view) where text == "HFView/" + view.rawValue:
                break
            case .preset(let key) where text == "HFPreset/" + key:
                appliedPreset = key
                amount = nil
            case .amount(let key, _, _) where text == "HFAmount/" + key:
                amount = nil
            case .frame where text.hasPrefix("HFFrame/"):
                frameResult = String(text.dropFirst(8))
            default:
                stop("Unconfirmed change. Check Lightroom before relinking.")
                return true
            }
        case .edit(let op):
            guard ack.parameter == op.id, ack.scope == .develop else {
                stop("Unconfirmed edit. Check the photo and relink."); return true
            }
            if let value = ack.value, !queue.contains(where: { $0.id == op.id }) {
                targets[op.id] = value
            }
            onEdit(ack)
        }
        flush()
        return true
    }
}
