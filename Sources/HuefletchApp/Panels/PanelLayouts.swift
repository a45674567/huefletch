import Foundation
import Observation
import HuefletchCore

enum PanelWorkspace: String, CaseIterable, Codable {
    case develop = "Develop", masking = "Masking", crop = "Crop", library = "Library", remove = "Remove"

    static func resolve(_ context: LightroomContext) -> Self? {
        if context.module == "library" { return .library }
        guard context.module == "develop" else { return nil }
        switch context.tool {
        case "masking": return .masking
        case "crop": return .crop
        case "dust": return .remove
        default: return .develop
        }
    }

    var options: [String] {
        let tone = ["Exposure","Contrast","Highlights","Shadows","Whites","Blacks","Texture","Clarity","Dehaze","Saturation"]
        switch self {
        case .develop: return ["@Curve", "@Presets", "@Mixer", "@Grade", "ColorGradeBlending", "SplitToningBalance"] + tone + ["Vibrance","Tint","ParametricHighlights","ParametricLights","ParametricDarks","ParametricShadows"]
        case .masking: return tone.map { "local_" + $0 }
        case .crop: return ["@Composition","straightenAngle","@Ratios","@Framing"] + tone
        case .library: return ["@Navigation","@Flags","@Rating","@Labels","@Views"]
        case .remove: return ["@Modes","@Assisted","@Zoom"]
        }
    }

    var initial: [String] {
        switch self {
        case .develop: return ["Exposure","Contrast","Highlights","Shadows"]
        case .masking: return ["local_Exposure","local_Contrast","local_Texture","local_Clarity"]
        case .crop: return ["straightenAngle","@Ratios","@Framing"]
        case .library: return ["@Navigation","@Flags","@Rating","@Views"]
        case .remove: return options
        }
    }

    static func label(_ id: String) -> String {
        if id == "@Curve" { return "Tone Curve" }
        if id == "@Mixer" { return "Color Mixer" }
        if id == "@Grade" { return "Color Grading" }
        if id.hasPrefix("@") { return String(id.dropFirst()) }
        return ParameterCatalog.descriptor(scope: .develop, id: id)?.label ?? id
    }
}

struct PanelLayout: Codable, Identifiable, Equatable {
    var id = UUID()
    var name: String
    var workspace: PanelWorkspace
    var rows: [String]
    var detached = Set<String>()

    var channel: MixerChannel?
    var tonalRange: GradeRange?
    var mixer: MixerChannel { channel ?? .red }
    var grade: GradeRange { tonalRange ?? .midtones }

    var parameters: [String] {
        rows.flatMap { id -> [String] in
            if id == "@Curve" { return ToneRegion.allCases.map(\.parameter) }
            if id == "@Mixer" { return mixer.controls }
            if id == "@Grade" { return grade.controls }
            return id.hasPrefix("@") ? [] : [id]
        }
    }

    static let groups: Set<String> = ["@Mixer", "@Grade", "@Presets", "@Composition"]
    static func cost(_ id: String) -> Int { id == "@Curve" ? 4 : (groups.contains(id) ? 3 : 1) }
    var slots: Int { rows.reduce(0) { $0 + Self.cost($1) } }
    var panelTool: String? {
        if rows.contains("@Presets") { return "preset" }
        if rows.contains("@Composition") { return "compose" }
        return nil
    }
    var needsLink: Bool { panelTool != nil || !parameters.isEmpty }

    func canAdd(_ id: String) -> Bool {
        var proposed = self
        proposed.rows.append(id)
        return proposed.slots <= 6 && workspace.options.contains(id) && !rows.contains(id) &&
            Set(proposed.parameters).count == proposed.parameters.count
    }

    var valid: Bool {
        let controls = Set(rows)
        return !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && name.count <= 32 &&
            !name.contains(where: \.isNewline) && (1...6).contains(slots) &&
            Set(parameters).count == parameters.count && rows.count == controls.count && controls.isSubset(of: workspace.options) &&
            detached.isSubset(of: controls)
    }

    mutating func move(_ id: String, by offset: Int) {
        guard let i = rows.firstIndex(of: id), rows.indices.contains(i + offset) else { return }
        rows.swapAt(i, i + offset)
    }

    mutating func remove(_ id: String) {
        guard rows.count > 1 else { return }
        rows.removeAll { $0 == id }
        detached.remove(id)
    }
}

/// Preferences contain only layout choices. Tickets, host readings and photo
/// identities never survive a switch or relaunch.
@MainActor @Observable
final class PanelLayouts {
    struct State: Codable, Equatable {
        var layouts: [PanelLayout]
        var selection: [PanelWorkspace: UUID]
        var pinned: PanelWorkspace?
        var colorInstalled: Bool?
        var toolsInstalled: Bool?
        var curveInstalled: Bool?

        mutating func installCurve() {
            guard curveInstalled != true else { return }
            curveInstalled = true
            install([PanelLayout(name: "Tone Curve", workspace: .develop, rows: ["@Curve"])])
        }

        mutating func installTools() {
            guard toolsInstalled != true else { return }
            toolsInstalled = true
            install([
                PanelLayout(name: "Presets", workspace: .develop, rows: ["@Presets", "Exposure", "Contrast"]),
                PanelLayout(name: "Composition", workspace: .crop, rows: ["@Composition", "straightenAngle", "@Ratios", "@Framing"])
            ])
        }

        private mutating func install(_ templates: [PanelLayout]) {
            for template in templates where layouts.count < 40 {
                var layout = template
                var suffix = 2
                while layouts.contains(where: { $0.workspace == layout.workspace &&
                    $0.name.localizedCaseInsensitiveCompare(layout.name) == .orderedSame }) {
                    layout.name = template.name + " " + String(suffix)
                    suffix += 1
                }
                layouts.append(layout)
            }
        }

        mutating func installColor() {
            guard colorInstalled != true else { return }
            colorInstalled = true
            guard layouts.count < 40 else { return }
            let names = layouts.filter { $0.workspace == .develop }.map { $0.name.lowercased() }
            var name = "Color"
            var number = 2
            while names.contains(name.lowercased()) {
                name = "Color \(number)"
                number += 1
            }
            layouts.append(PanelLayout(name: name, workspace: .develop, rows: ["@Mixer", "@Grade"]))
        }

        static func initial() -> Self {
            let defaults = PanelWorkspace.allCases.map {
                PanelLayout(name: $0 == .develop ? "Basic" : $0.rawValue, workspace: $0, rows: $0.initial)
            }
            let extras = [
                PanelLayout(name: "Portrait", workspace: .develop, rows: ["Exposure","Highlights","Texture","Clarity","Vibrance"]),
                PanelLayout(name: "Landscape", workspace: .develop, rows: ["Exposure","Shadows","Whites","Blacks","Dehaze","Vibrance"])
            ]
            return State(layouts: defaults + extras, selection: Dictionary(uniqueKeysWithValues: defaults.map { ($0.workspace, $0.id) }))
        }

        var valid: Bool {
            layouts.count <= 40 && Set(layouts.map(\.id)).count == layouts.count &&
                layouts.allSatisfy(\.valid) && PanelWorkspace.allCases.allSatisfy { space in
                    layouts.contains { $0.workspace == space && $0.id == selection[space] }
                }
        }
    }

    static let storageKey = "org.huefletch.panel-layouts.v1"
    private let defaults: UserDefaults
    private var state: State
    private var detected: PanelWorkspace = .develop
    @ObservationIgnored var changed: ((Bool) -> Void)?

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if let data = defaults.data(forKey: Self.storageKey), data.count < 200_000,
           let decoded = try? JSONDecoder().decode(State.self, from: data), decoded.valid {
            state = decoded
        } else {
            state = .initial()
        }
        state.installColor()
        state.installTools()
        state.installCurve()
    }

    var snapshot: State { state }

    func restore(_ snapshot: State) {
        guard snapshot.valid else { return }
        state = snapshot
        persist(reset: true)
    }

    var follows: Bool { state.pinned == nil }
    var workspace: PanelWorkspace { state.pinned ?? detected }
    var current: PanelLayout { selected(for: workspace) }
    var canCreate: Bool { state.layouts.count < 40 }
    func choices(for space: PanelWorkspace) -> [PanelLayout] { state.layouts.filter { $0.workspace == space } }
    func selected(for space: PanelWorkspace) -> PanelLayout {
        state.layouts.first { $0.id == state.selection[space] } ??
            PanelLayout(name: space.rawValue, workspace: space, rows: space.initial)
    }

    func follow(_ context: LightroomContext) {
        guard let space = PanelWorkspace.resolve(context), space != detected else { return }
        detected = space
        if follows { changed?(true) }
    }

    func pin(_ space: PanelWorkspace?) {
        let old = current
        state.pinned = space
        persist(reset: current.id != old.id)
    }

    func cycle(by offset: Int) {
        let choices = choices(for: workspace)
        guard choices.count > 1, let i = choices.firstIndex(where: { $0.id == current.id }) else { return }
        select(choices[(i + offset.signum() + choices.count) % choices.count].id)
    }

    func select(_ id: UUID) {
        guard let layout = state.layouts.first(where: { $0.id == id }),
              state.selection[layout.workspace] != id else { return }
        state.selection[layout.workspace] = id
        persist(reset: workspace == layout.workspace)
    }

    func allowed(_ draft: PanelLayout) -> Bool {
        guard draft.valid, draft.name == draft.name.trimmingCharacters(in: .whitespacesAndNewlines) else { return false }
        if let old = state.layouts.first(where: { $0.id == draft.id }) {
            guard old.workspace == draft.workspace else { return false }
        } else if !canCreate { return false }
        return !choices(for: draft.workspace).contains {
            $0.id != draft.id && $0.name.localizedCaseInsensitiveCompare(draft.name) == .orderedSame
        }
    }

    func save(_ draft: PanelLayout) {
        var layout = draft
        layout.name = draft.name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard allowed(layout) else { return }
        if let i = state.layouts.firstIndex(where: { $0.id == layout.id }) {
            // Changing a channel or docking a control can happen with the editor open.
            layout.channel = state.layouts[i].channel
            layout.tonalRange = state.layouts[i].tonalRange
            layout.detached = state.layouts[i].detached.intersection(layout.rows)
            state.layouts[i] = layout
        } else { state.layouts.append(layout) }
        state.selection[layout.workspace] = layout.id
        persist(reset: layout.workspace == workspace)
    }

    func delete(_ id: UUID) {
        guard let layout = state.layouts.first(where: { $0.id == id }),
              let next = choices(for: layout.workspace).first(where: { $0.id != id }) else { return }
        let replacing = state.selection[layout.workspace] == id
        if replacing { state.selection[layout.workspace] = next.id }
        state.layouts.removeAll { $0.id == id }
        persist(reset: replacing && workspace == layout.workspace)
    }

    func detach(_ row: String, in id: UUID, enabled: Bool) {
        guard current.id == id, let i = state.layouts.firstIndex(where: { $0.id == id }),
              state.layouts[i].rows.contains(row) else { return }
        if enabled { state.layouts[i].detached.insert(row) }
        else { state.layouts[i].detached.remove(row) }
        persist(reset: false)
    }

    func chooseColor(in id: UUID, channel: MixerChannel? = nil, range: GradeRange? = nil) {
        guard current.id == id, let i = state.layouts.firstIndex(where: { $0.id == id }) else { return }
        if let channel, current.rows.contains("@Mixer") { state.layouts[i].channel = channel }
        if let range, current.rows.contains("@Grade") { state.layouts[i].tonalRange = range }
        persist(reset: false)
    }

    func dockAll() {
        guard let i = state.layouts.firstIndex(where: { $0.id == current.id }) else { return }
        state.layouts[i].detached.removeAll()
        persist(reset: false)
    }

    private func persist(reset: Bool) {
        if let data = try? JSONEncoder().encode(state) {
            defaults.set(data, forKey: Self.storageKey)
        }
        changed?(reset)
    }
}
