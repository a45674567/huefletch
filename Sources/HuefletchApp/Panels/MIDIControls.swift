import Foundation

struct MIDIControl: Codable, Hashable {
    enum Kind: String, Codable { case cc = "CC", note = "Note" }
    let kind: Kind
    let group: Int
    let channel: Int
    let number: Int
    var valid: Bool {
        (0..<16).contains(group) && (1...16).contains(channel) &&
            (0..<(kind == .cc ? 120 : 128)).contains(number)
    }
    var label: String {
        let prefix = group == 0 ? "" : "G\(group + 1) · "
        return "\(prefix)Ch \(channel) · \(kind.rawValue) \(number)"
    }
}

struct MIDIMessage {
    let control: MIDIControl
    let value: Int

    init?(_ word: UInt32) {
        guard word >> 28 == 2, word & 0x8080 == 0 else { return nil }
        let status = (word >> 20) & 15
        guard status == 8 || status == 9 || status == 11 else { return nil }
        control = MIDIControl(kind: status == 11 ? .cc : .note, group: Int(word >> 24 & 15),
                              channel: Int(word >> 16 & 15) + 1, number: Int(word >> 8 & 127))
        guard control.valid else { return nil }
        value = status == 8 ? 0 : Int(word & 127)
    }
}

enum RelativeFormat: String, Codable, CaseIterable {
    case twos = "Two’s complement", offset = "Binary offset", sign = "Sign and magnitude"

    var example: String {
        switch self {
        case .twos: "−1 = 127   ·   +1 = 1"
        case .offset: "−1 = 63   ·   +1 = 65"
        case .sign: "−1 = 65   ·   +1 = 1"
        }
    }

    // A large jump is more likely to be an absolute knob or a wrong format.
    func ticks(_ value: Int) -> Int? {
        guard (0...127).contains(value) else { return nil }
        let delta = switch self {
        case .twos: value < 64 ? value : value - 128
        case .offset: value - 64
        case .sign: value < 64 ? value : 64 - value
        }
        return abs(delta) <= 8 ? delta : nil
    }
}

enum MIDIRole: String, CaseIterable, Codable {
    case encoder = "Turn dial", previous = "Previous slider", next = "Next slider", step = "Switch step size"
    var icon: String {
        switch self {
        case .encoder: "dial.medium"
        case .previous: "chevron.up"
        case .next: "chevron.down"
        case .step: "arrow.left.arrow.right"
        }
    }
}

struct MIDIMap: Codable, Equatable {
    var format = RelativeFormat.twos
    var reversed = false
    var bindings = [MIDIRole: MIDIControl]()

    var valid: Bool {
        bindings.values.allSatisfy(\.valid) && Set(bindings.values).count == bindings.count &&
            bindings[.encoder]?.kind != .note
    }

    mutating func learn(_ role: MIDIRole, from message: MIDIMessage) -> Bool {
        guard message.value != 0, (role != .encoder || message.control.kind == .cc),
              !bindings.contains(where: { $0.key != role && $0.value == message.control }) else { return false }
        bindings[role] = message.control
        return true
    }
}

struct MIDIInterpreter {
    private var down = Set<MIDIControl>()

    enum Result: Equatable {
        case ignore, unexpected, move(FocusKey, Int)
    }

    mutating func interpret(_ message: MIDIMessage, map: MIDIMap) -> Result {
        let control = message.control
        guard let role = map.bindings.first(where: { $0.value == control })?.key else { return .ignore }
        if role == .encoder {
            guard let ticks = map.format.ticks(message.value) else { return .unexpected }
            if ticks == 0 { return .ignore }
            return .move((ticks > 0) != map.reversed ? .increase : .decrease, abs(ticks))
        }
        guard message.value > 0 else { down.remove(control); return .ignore }
        guard down.insert(control).inserted else { return .ignore }
        switch role {
        case .previous: return .move(.previous, 1)
        case .next: return .move(.next, 1)
        case .step: return .move(.toggleStep, 1)
        case .encoder: return .ignore
        }
    }
}
