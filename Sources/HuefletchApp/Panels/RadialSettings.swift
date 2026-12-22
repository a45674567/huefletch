import Foundation
import Observation
import HuefletchCore

/// A small, workspace-specific allowlist. Preferences contain identifiers,
/// never executable commands, arbitrary arguments or preset paths.
struct RadialAction: Identifiable {
    let title: String
    let icon: String
    let command: LightroomCommandName
    let argument: String?
    var id: String { command.rawValue + (argument ?? "") }

    init(_ title: String, _ icon: String, _ command: LightroomCommandName, _ argument: String? = nil) {
        self.title = title
        self.icon = icon
        self.command = command
        self.argument = argument
    }

    static func choices(_ space: PanelWorkspace) -> [Self] {
        let common: [Self] = [
            .init("Editing", "slider.horizontal.3", .showEditingPanel),
            .init("Next layout", "rectangle.stack", .nextPanelLayout),
            .init("Previous", "rectangle.stack.badge.minus", .previousPanelLayout),
            .init("Studio", "square.grid.2x2", .showStudio)
        ]
        let link: [Self] = [.init("Link / unlink", "link", .togglePanelLink),
                            .init("Enter value", "number", .editPanelValue)]
        let zoom: [Self] = [.init("Zoom in", "plus.magnifyingglass", .viewZoomIn),
                            .init("Zoom out", "minus.magnifyingglass", .viewZoomOut),
                            .init("1:1 view", "viewfinder", .viewZoomToOneToOne)]
        switch space {
        case .develop:
            return [.init("Before", "clock.arrow.circlepath", .viewDevelopBefore),
                    .init("After", "photo", .viewDevelopLoupe),
                    .init("Compare", "rectangle.split.2x1", .viewDevelopBeforeAfterHoriz),
                    .init("Stacked", "rectangle.split.1x2", .viewDevelopBeforeAfterVert)] + link + common + zoom
        case .masking:
            return [.init("Overlay", "circle.dotted", .toggleMaskOverlay)] + link + zoom + common
        case .crop:
            return [.init("Original", "aspectratio", .cropOriginal), .init("1:1", "square", .crop1by1),
                    .init("4:5", "rectangle.portrait", .crop4by5), .init("4:3", "rectangle", .crop4by3),
                    .init("5:7", "rectangle.portrait", .crop5by7), .init("2:3", "rectangle.portrait", .crop2by3),
                    .init("16:9", "rectangle", .crop16by9)] + common + link
        case .remove:
            return [.init("Heal", "bandage", .removeModeHeal), .init("Clone", "square.on.square", .removeModeClone),
                    .init("Remove", "eraser", .removeModeRemove), .init("Objects", "viewfinder", .removeModeObjects),
                    .init("Generative", "sparkles", .removeModeGenerative)] + zoom + common
        case .library:
            let ratings = (0...5).map { Self($0 == 0 ? "Unrate" : "\($0) stars", "star", .rating, String($0)) }
            return [.init("Pick", "flag.fill", .flagPick), .init("Unflag", "flag", .flagRemove),
                    .init("Next photo", "arrow.right", .nextPhoto), .init("Loupe", "magnifyingglass", .viewLoupe),
                    .init("Reject", "flag.slash", .flagReject), .init("Grid", "square.grid.3x3", .viewGrid),
                    .init("Prev photo", "arrow.left", .previousPhoto), .init("Compare", "rectangle.split.2x1", .viewCompare)]
                + ratings + common
        }
    }
}

struct RadialLayer: Codable, Equatable {
    static let opener = 8
    let space: PanelWorkspace
    var actions: [String]
    var keys: [Int: KeyChord] = [:]

    init(_ space: PanelWorkspace) {
        self.space = space
        actions = RadialAction.choices(space).prefix(8).map(\.id)
    }

    var valid: Bool {
        let allowed = Set(RadialAction.choices(space).map(\.id))
        return actions.count == 8 && actions.allSatisfy(allowed.contains) &&
            keys.allSatisfy { ((0...Self.opener).contains($0.key) ||
                (FocusKey.supports(space) && FocusKey(rawValue: $0.key) != nil)) && (0...127).contains($0.value.keyCode)
                && (0...15).contains($0.value.modifiers.rawValue) }
    }

    func action(at slot: Int) -> RadialAction? {
        guard actions.indices.contains(slot) else { return nil }
        return RadialAction.choices(space).first { $0.id == actions[slot] }
    }

    struct Report {
        var errors = [Int: String]()
        var warnings = [Int: String]()
        var bindings = [KeyChord: Int]()
    }

    func analyze(_ map: Keymap) -> Report {
        var result = Report()
        guard !keys.isEmpty else { return result }
        let scope: ParameterScope = space == .library ? .library : .develop
        var probe = map
        for (slot, chord) in keys {
            probe.commandKeys.append(CommandKey(scope: scope == .library ? .library : .develop,
                chord: chord, title: "Radial menu", action: .command(name: "showEditingPanel", argument: nil)))
            if keys.values.filter({ $0 == chord }).count > 1 {
                result.errors[slot] = "Already assigned in this workspace."
            }
            for (id, target) in map.slots(for: scope) {
                let shifted = chord.modifiers == .shift ? KeyChord(chord.keyCode) : chord
                if [target.dial, target.nudgeUp, target.nudgeDown].contains(where: { $0 == chord || $0 == shifted }) {
                    result.errors[slot] = "Used by \(ParameterCatalog.descriptor(scope: scope, id: id)?.label ?? id)."
                }
            }
        }
        let conflicts = probe.conflicts()
        for (slot, chord) in keys {
            for conflict in conflicts where conflict.chord == chord && conflict.scope == scope {
                if conflict.severity == .error {
                    if result.errors[slot] == nil { result.errors[slot] = conflict.message }
                } else { result.warnings[slot] = conflict.message }
            }
            if result.errors[slot] == nil { result.bindings[chord] = slot }
        }
        return result
    }
}

@MainActor @Observable
final class RadialSettings {
    private static let storageKey = "org.huefletch.radial.v1"
    private let defaults: UserDefaults
    private var layers: [PanelWorkspace: RadialLayer] = [:]
    private(set) var accelerated: Bool
    @ObservationIgnored var changed: (() -> Void)?

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        accelerated = defaults.bool(forKey: Self.storageKey + ".speed")
        if let data = defaults.data(forKey: Self.storageKey), data.count < 64000,
           let stored = try? JSONDecoder().decode([RadialLayer].self, from: data) {
            for layer in stored where layer.valid { layers[layer.space] = layer }
        }
    }
    func layer(for space: PanelWorkspace) -> RadialLayer { layers[space] ?? RadialLayer(space) }

    func save(_ layer: RadialLayer, map: Keymap) {
        guard layer.valid, layer.analyze(map).errors.isEmpty else { return }
        layers[layer.space] = layer
        if let data = try? JSONEncoder().encode(Array(layers.values)) { defaults.set(data, forKey: Self.storageKey) }
        changed?()
    }

    func restore(_ values: [RadialLayer], accelerated: Bool) {
        guard values.count == PanelWorkspace.allCases.count, values.allSatisfy(\.valid),
              Set(values.map(\.space)).count == values.count,
              let data = try? JSONEncoder().encode(values) else { return }
        layers = Dictionary(uniqueKeysWithValues: values.map { ($0.space, $0) })
        defaults.set(data, forKey: Self.storageKey)
        setAcceleration(accelerated)
    }

    func setAcceleration(_ value: Bool) {
        accelerated = value
        defaults.set(value, forKey: Self.storageKey + ".speed")
        changed?()
    }
}
