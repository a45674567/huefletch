import SwiftUI
import HuefletchCore

/// Which key of a parameter slot is being edited.
enum SlotRole: String {
    case dial
    case nudgeDown
    case nudgeUp

    var title: String {
        switch self {
        case .dial: "Dial Key"
        case .nudgeDown: "Nudge −"
        case .nudgeUp: "Nudge +"
        }
    }

    func chord(in slot: ParameterSlot?) -> KeyChord? {
        switch self {
        case .dial: slot?.dial
        case .nudgeDown: slot?.nudgeDown
        case .nudgeUp: slot?.nudgeUp
        }
    }

    func set(_ chord: KeyChord?, in slot: inout ParameterSlot) {
        switch self {
        case .dial: slot.dial = chord
        case .nudgeDown: slot.nudgeDown = chord
        case .nudgeUp: slot.nudgeUp = chord
        }
    }

    func usage(_ key: ParameterKey) -> KeyUsage {
        switch self {
        case .dial: .dial(key)
        case .nudgeDown: .nudgeDown(key)
        case .nudgeUp: .nudgeUp(key)
        }
    }
}

extension KeyUsage {
    /// "the Dial Key of Exposure", "the Nudge + key of Contrast", "the Command Key “Auto Tone”".
    var label: String {
        switch self {
        case .dial(let key): "the Dial Key of \(Self.parameterLabel(key))"
        case .nudgeDown(let key): "the Nudge − key of \(Self.parameterLabel(key))"
        case .nudgeUp(let key): "the Nudge + key of \(Self.parameterLabel(key))"
        case .action(_, let title): "the Command Key “\(title)”"
        case .system(let role): "the \(role.title)"
        case .importKey(let role): "the \(role.title) key of the Import window"
        }
    }

    static func parameterLabel(_ key: ParameterKey) -> String {
        ParameterCatalog.descriptor(for: key)?.label ?? key.id
    }

    var isSystem: Bool { if case .system = self { true } else { false } }
    var isImportKey: Bool { if case .importKey = self { true } else { false } }

    /// The module of a parameter's key.
    var parameterScope: ParameterScope? {
        switch self {
        case .dial(let key), .nudgeDown(let key), .nudgeUp(let key): key.scope
        default: nil
        }
    }
}

extension ImportKeys.Role {
    var title: String {
        switch self {
        case .include: "Include"
        case .exclude: "Exclude"
        case .toggle: "Toggle"
        }
    }

    var detail: String {
        switch self {
        case .include: "Ticks the photo, so Lightroom imports it."
        case .exclude: "Unticks the photo, so Lightroom leaves it out."
        case .toggle: "Ticks or unticks the photo."
        }
    }
}

extension SystemKeys.Role {
    var title: String {
        switch self {
        case .comboKey: "Combo Key"
        case .paletteKey: "Palette Key"
        case .keyReferenceToggle: "Key Reference toggle"
        case .pauseToggle: "Pause toggle"
        }
    }

    /// The longer explanation; combos are written with the current Combo Key.
    func detail(comboKey: KeyChord?) -> String {
        switch self {
        case .comboKey:
            let combo = KeyChord(40, .combo).displayText(comboKey: comboKey) // "Tab + K"
            return "Gives every key a second job: hold the Combo Key, then press the other key (shown as \(combo)). "
                + "To assign a combo, click a key box and press the two keys together. Tapped alone, it still reaches Lightroom."
        case .paletteKey:
            return "Hold it in Develop to open the Palette under the pointer: pick a Create New Mask tool (Subject, Sky, "
                + "People…) or a favourite preset. Hold it for a quick look; tap it and the Palette stays open until you press the key again. Clear the key to turn the Palette off."
        case .keyReferenceToggle:
            let standard = KeyChord(4, .combo).displayText(comboKey: comboKey) // "Tab + H"
            return "Shows or hides the Key Reference, the floating list of your keys. The standard layout uses the combo \(standard)."
        case .pauseToggle:
            return "Hands every key back to Lightroom until you press it again. Handy when you need to type."
        }
    }

    /// Why the standard layout sets no Palette Key on this keyboard, if it doesn't.
    @MainActor static var noPaletteKeyReason: String? {
        PaletteKeyDefault.reason(shape: KeyboardLayout.physicalShape, layout: KeyboardLayout.characters)
            .map(PaletteKeyDefault.explanation)
    }
}

extension Keymap {
    /// Removes `chord` from every slot and action of `scope`, except the usage
    /// being assigned. A combo and the plain key are different chords.
    mutating func removeChord(_ chord: KeyChord, in scope: ParameterScope, keeping usage: KeyUsage?) {
        for id in slots(for: scope).keys {
            let key = ParameterKey(scope: scope, id: id)
            updateSlot(for: key) { slot in
                if slot.dial == chord, usage != .dial(key) { slot.dial = nil }
                if slot.nudgeDown == chord, usage != .nudgeDown(key) { slot.nudgeDown = nil }
                if slot.nudgeUp == chord, usage != .nudgeUp(key) { slot.nudgeUp = nil }
            }
        }
        commandKeys.removeAll { action in
            guard action.scope.includes(scope), action.chord == chord else { return false }
            if case .action(let id, _) = usage, id == action.id { return false }
            return true
        }
    }

    /// Clears `chord` from every Import key except the one being assigned.
    mutating func removeImportChord(_ chord: KeyChord, keeping usage: KeyUsage?) {
        for role in ImportKeys.Role.allCases where importKeys[role] == chord && usage != .importKey(role) {
            importKeys[role] = nil
        }
    }

    /// The warning about one of Lightroom's own keys that `usage` takes over, if any.
    func lightroomWarning(for usage: KeyUsage) -> String? {
        conflicts().first { $0.lightroomAction != nil && $0.usages.contains(usage) }?.message
    }

    /// Error conflicts that involve `chord` in `scope` (or system keys).
    func blockingConflicts(for chord: KeyChord, in scope: ParameterScope?) -> [KeyConflict] {
        conflicts().filter { $0.severity == .error && $0.chord == chord && ($0.scope == nil || $0.scope == scope) }
    }
}

/// Applies key assignments through the store, asking before moving a key
/// that is already used elsewhere.
@MainActor
@Observable
final class KeymapEditor {
    static let shared = KeymapEditor()

    struct Pending: Identifiable {
        let id = UUID()
        let title: String
        let message: String
        let canMove: Bool
        let apply: () -> Void
    }

    /// A Lightroom key the last assignment took over. It never blocks; the
    /// key's row keeps its own ⚠ while the clash lasts.
    struct Warning: Equatable {
        let usage: KeyUsage
        let message: String
    }

    var pending: Pending?
    var lastError: String?
    var lastWarning: Warning?

    /// Validates `change` on a copy; commits it, or asks to move conflicting
    /// keys. Anything that moving keys can't fix (a combo on a Dial Key, a
    /// combo using the Combo Key…) is refused with its reason.
    func commit(_ store: CommandStore, chord: KeyChord?, scope: ParameterScope?,
                usage: KeyUsage?, change: @escaping (inout Keymap) -> Void) {
        var proposed = store.keymap.keymap
        change(&proposed)
        do {
            try proposed.validate()
            store.editKeymap { change(&$0) }
            lastError = nil
            noteWarning(in: proposed, chord: chord, usage: usage)
        } catch {
            guard let chord, case .conflicts? = error as? KeymapError else { refuse(error); return }
            let blocking = proposed.blockingConflicts(for: chord, in: scope)
            let others = blocking.flatMap(\.usages).filter { $0 != usage }
            guard !others.isEmpty else { refuse(error); return }
            let system = others.contains(where: \.isSystem)
            let names = Array(Set(others.map(\.label))).sorted().joined(separator: ", ")
            let text = proposed.displayText(for: chord)
            // Keys of a module move within it; Import keys move among themselves.
            let movable = !system && (scope != nil || others.allSatisfy(\.isImportKey))
            pending = Pending(
                title: "\(text) is already in use",
                message: system
                    ? "\(text) is \(names). Change that system key first (General → System Keys)."
                    : "\(text) is \(names). Move it here?",
                canMove: movable,
                apply: { [weak self] in
                    guard movable else { return }
                    self?.commitAfterMoving(store, chord: chord, scope: scope, usage: usage, change: change)
                }
            )
        }
    }

    private func noteWarning(in keymap: Keymap, chord: KeyChord?, usage: KeyUsage?) {
        guard chord != nil, let usage, let message = keymap.lightroomWarning(for: usage) else {
            lastWarning = nil
            return
        }
        lastWarning = Warning(usage: usage, message: message)
    }

    /// The last warning about a Nudge Key of `scope`, while `keymap` still has it.
    func currentWarning(in keymap: Keymap, scope: ParameterScope) -> String? {
        guard let lastWarning, lastWarning.usage.parameterScope == scope,
              keymap.lightroomWarning(for: lastWarning.usage) == lastWarning.message else { return nil }
        return lastWarning.message
    }

    /// Shows why a key can't be used: inline (`lastError`) and in an alert.
    private func refuse(_ error: Error) {
        let message = error.localizedDescription
        lastError = message
        pending = Pending(title: "This key can't go here", message: message, canMove: false, apply: {})
    }

    /// `scope` nil: the chord leaves the other Import keys.
    private func commitAfterMoving(_ store: CommandStore, chord: KeyChord, scope: ParameterScope?,
                                   usage: KeyUsage?, change: @escaping (inout Keymap) -> Void) {
        func move(_ keymap: inout Keymap) {
            if let scope {
                keymap.removeChord(chord, in: scope, keeping: usage)
            } else {
                keymap.removeImportChord(chord, keeping: usage)
            }
            change(&keymap)
        }
        var proposed = store.keymap.keymap
        move(&proposed)
        do {
            try proposed.validate()
            store.editKeymap { move(&$0) }
            lastError = nil
            noteWarning(in: proposed, chord: chord, usage: usage)
        } catch {
            lastError = error.localizedDescription
        }
    }

    /// Assigns `chord` (nil clears) to one key of a parameter slot. A combo
    /// on a Dial Key is refused by validation, with its reason.
    func assign(_ store: CommandStore, chord: KeyChord?, role: SlotRole, key: ParameterKey) {
        commit(store, chord: chord, scope: key.scope, usage: role.usage(key)) { keymap in
            keymap.updateSlot(for: key) { role.set(chord, in: &$0) }
        }
    }

    /// Assigns `chord` (nil clears) to an Import key. A combo is refused by
    /// validation, with its reason; a key used by another Import key can move.
    func setImport(_ store: CommandStore, role: ImportKeys.Role, chord: KeyChord?) {
        commit(store, chord: chord, scope: nil, usage: .importKey(role)) { $0.importKeys[role] = chord }
    }

    func setSystem(_ store: CommandStore, role: SystemKeys.Role, chord: KeyChord?) {
        commit(store, chord: chord, scope: nil, usage: .system(role)) { keymap in
            switch role {
            case .comboKey: keymap.systemKeys.comboKey = chord
            case .paletteKey: keymap.systemKeys.paletteKey = chord
            case .keyReferenceToggle: keymap.systemKeys.keyReferenceToggle = chord
            case .pauseToggle: keymap.systemKeys.pauseToggle = chord
            }
        }
    }
}

/// Alert for a pending move; attach once per screen.
struct KeymapEditorAlerts: ViewModifier {
    @Bindable private var editor = KeymapEditor.shared

    func body(content: Content) -> some View {
        content
            .alert(editor.pending?.title ?? "", isPresented: Binding(
                get: { editor.pending != nil },
                set: { if !$0 { editor.pending = nil } }
            ), presenting: editor.pending) { pending in
                if pending.canMove {
                    Button("Move here") { pending.apply(); editor.pending = nil }
                    Button("Cancel", role: .cancel) { editor.pending = nil }
                } else {
                    Button("OK", role: .cancel) { editor.pending = nil }
                }
            } message: { pending in
                Text(pending.message)
            }
    }
}

extension View {
    func keymapEditorAlerts() -> some View { modifier(KeymapEditorAlerts()) }
}

// MARK: - Commands, tools, presets

extension LightroomCommandName {
    var title: String {
        switch self {
        case .undo: "Undo"
        case .redo: "Redo"
        case .autoTone: "Auto Tone"
        case .autoWhiteBalance: "Auto White Balance"
        case .resetAll: "Reset all Develop settings"
        case .nextPhoto: "Next photo"
        case .previousPhoto: "Previous photo"
        case .flagPick: "Flag as Pick"
        case .flagReject: "Flag as Rejected"
        case .flagRemove: "Remove flag"
        case .rating: "Set star rating"
        case .colorLabel: "Set colour label"
        case .switchModule: "Switch module"
        case .selectTool: "Select Develop tool"
        case .revealPanel: "Open a slider's panel"
        case .zoomToggle: "Toggle zoom"
        case .showClipping: "Show clipping"
        case .createMask: "New mask"
        case .addToMask: "Add to mask"
        case .subtractFromMask: "Subtract from mask"
        case .intersectWithMask: "Intersect mask"
        case .invertMask: "Invert mask"
        case .toggleMaskOverlay: "Toggle mask overlay"
    // Generated: case .studio, .showStudio: "Open
        case .filterPicked: "Library filter · Picked"
        case .filterRejected: "Library filter · Rejected"
        case .filterUnflagged: "Library filter · Unflagged"
        case .filterEdited: "Library filter · Edited"
        case .filterUnedited: "Library filter · Unedited"
        case .filter1stars: "Library filter · 1 stars"
        case .filter2stars: "Library filter · 2 stars"
        case .filter3stars: "Library filter · 3 stars"
        case .filter4stars: "Library filter · 4 stars"
        case .filter5stars: "Library filter · 5 stars"
        case .filterRed: "Library filter · Red"
        case .filterYellow: "Library filter · Yellow"
        case .filterGreen: "Library filter · Green"
        case .filterBlue: "Library filter · Blue"
        case .filterPurple: "Library filter · Purple"
        case .filterMasters: "Library filter · Masters"
        case .filterVirtualcopies: "Library filter · Virtual copies"
        case .filterVideos: "Library filter · Videos"
        case .filterClearattributes: "Library filter · Clear attributes"
        case .filterRestore: "Library filter · Restore"
        case .viewCompare: "View · compare"
        case .viewSurvey: "View · survey"
        case .viewGrid: "View · grid"
        case .viewPeople: "View · people"
        case .viewLoupe: "View · loupe"
        case .viewDevelopLoupe: "View · develop loupe"
        case .viewDevelopBefore: "View · develop before"
        case .viewDevelopBeforeAfterHoriz: "View · develop before after horiz"
        case .viewDevelopBeforeAfterVert: "View · develop before after vert"
        case .viewDevelopReferenceHoriz: "View · develop reference horiz"
        case .viewDevelopReferenceVert: "View · develop reference vert"
        case .viewZoomIn: "Zoom in"
        case .viewZoomOut: "Zoom out"
        case .viewZoomToOneToOne: "Zoom 1:1"
        case .viewFullscreenPreview: "Full screen preview"
        case .viewFullscreenHidePanels: "Hide panels"
        case .balanceAuto: "White balance · Auto"
        case .balanceDaylight: "White balance · Daylight"
        case .balanceCloudy: "White balance · Cloudy"
        case .balanceShade: "White balance · Shade"
        case .balanceTungsten: "White balance · Tungsten"
        case .balanceFluorescent: "White balance · Fluorescent"
        case .balanceFlash: "White balance · Flash"
        case .cropReset: "Crop · Reset"
        case .cropOriginal: "Crop · Original"
        case .crop1by1: "Crop · 1:1"
        case .crop4by5: "Crop · 4:5"
        case .crop4by3: "Crop · 4:3"
        case .crop5by7: "Crop · 5:7"
        case .crop2by3: "Crop · 2:3"
        case .crop16by9: "Crop · 16:9"
        case .removeModeHeal: "Removal · Heal"
        case .removeModeClone: "Removal · Clone"
        case .removeModeRemove: "Removal · Remove"
        case .removeModeObjects: "Removal · Objects"
        case .removeModeGenerative: "Removal · Generative"
        case .toggleLensCorrection: "Toggle lens profile"
        case .toggleCA: "Toggle chromatic aberration correction"
        case .virtualCopy: "Create one virtual copy"
    // End generated
        case .showEditingPanel: "Open Editing Panel"
        case .togglePanelLink: "Link or unlink selection"
        case .editPanelValue: "Enter precise value…"
        case .nextPanelLayout: "Next editing layout"
        case .previousPanelLayout: "Previous editing layout"
        case .studio, .showStudio: "Open Huefletch Studio"
        case .applyPreset: "Apply preset"
        case .copySettings: "Copy settings"
        case .pasteSettings: "Paste settings"
        }
    }

    var group: String {
        switch self {
        case .undo, .redo, .copySettings, .pasteSettings, .resetAll: "Edit"
        case .autoTone, .autoWhiteBalance, .showClipping, .zoomToggle, .revealPanel, .selectTool: "Develop"
        case .nextPhoto, .previousPhoto, .flagPick, .flagReject, .flagRemove, .rating, .colorLabel, .switchModule: "Photos"
        case .createMask, .addToMask, .subtractFromMask, .intersectWithMask, .invertMask, .toggleMaskOverlay: "Masking"
    // Generated: case .studio, .showStudio: "Develop
        case .filterPicked: "Photos"
        case .filterRejected: "Photos"
        case .filterUnflagged: "Photos"
        case .filterEdited: "Photos"
        case .filterUnedited: "Photos"
        case .filter1stars: "Photos"
        case .filter2stars: "Photos"
        case .filter3stars: "Photos"
        case .filter4stars: "Photos"
        case .filter5stars: "Photos"
        case .filterRed: "Photos"
        case .filterYellow: "Photos"
        case .filterGreen: "Photos"
        case .filterBlue: "Photos"
        case .filterPurple: "Photos"
        case .filterMasters: "Photos"
        case .filterVirtualcopies: "Photos"
        case .filterVideos: "Photos"
        case .filterClearattributes: "Photos"
        case .filterRestore: "Photos"
        case .viewCompare: "Photos"
        case .viewSurvey: "Photos"
        case .viewGrid: "Photos"
        case .viewPeople: "Photos"
        case .viewLoupe: "Photos"
        case .viewDevelopLoupe: "Photos"
        case .viewDevelopBefore: "Photos"
        case .viewDevelopBeforeAfterHoriz: "Photos"
        case .viewDevelopBeforeAfterVert: "Photos"
        case .viewDevelopReferenceHoriz: "Photos"
        case .viewDevelopReferenceVert: "Photos"
        case .viewZoomIn: "Photos"
        case .viewZoomOut: "Photos"
        case .viewZoomToOneToOne: "Photos"
        case .viewFullscreenPreview: "Photos"
        case .viewFullscreenHidePanels: "Photos"
        case .balanceAuto: "Develop"
        case .balanceDaylight: "Develop"
        case .balanceCloudy: "Develop"
        case .balanceShade: "Develop"
        case .balanceTungsten: "Develop"
        case .balanceFluorescent: "Develop"
        case .balanceFlash: "Develop"
        case .cropReset: "Develop"
        case .cropOriginal: "Develop"
        case .crop1by1: "Develop"
        case .crop4by5: "Develop"
        case .crop4by3: "Develop"
        case .crop5by7: "Develop"
        case .crop2by3: "Develop"
        case .crop16by9: "Develop"
        case .removeModeHeal: "Develop"
        case .removeModeClone: "Develop"
        case .removeModeRemove: "Develop"
        case .removeModeObjects: "Develop"
        case .removeModeGenerative: "Develop"
        case .toggleLensCorrection: "Develop"
        case .toggleCA: "Develop"
        case .virtualCopy: "Photos"
    // End generated
        case .showEditingPanel, .togglePanelLink, .editPanelValue, .nextPanelLayout, .previousPanelLayout: "Develop"
        case .studio, .showStudio: "Develop"
        case .applyPreset: "Presets"
        }
    }

    /// Commands whose argument is a mask "type/subtype".
    var takesMask: Bool { [.createMask, .addToMask, .subtractFromMask, .intersectWithMask].contains(self) }

    /// A sensible default argument for a freshly picked command.
    var defaultArgument: String? {
        switch self {
        case .rating: "5"
        case .colorLabel: "red"
        case .switchModule: "develop"
        case .selectTool: "crop"
        case .revealPanel: "Exposure"
        case .createMask, .addToMask, .subtractFromMask, .intersectWithMask: "aiSelection/subject"
        default: nil
        }
    }
}

extension AppCommand {
    var title: String {
        switch self {
        case .pasteSettingsFromPrevious: "Paste settings from previous"
        }
    }

    var group: String {
        switch self {
        case .pasteSettingsFromPrevious: "Edit"
        }
    }
}

/// A command the Command Key editor offers: one the plug-in runs, or one
/// Huefletch runs itself by pressing Lightroom's own shortcut (`AppCommand`).
enum CommandChoice: Hashable {
    case lightroom(LightroomCommandName)
    case app(AppCommand)

    /// What the editor lists (presets have their own picker).
    static let all: [CommandChoice] = LightroomCommandName.allCases.filter { $0 != .applyPreset && $0 != .studio }.map(CommandChoice.lightroom)
        + AppCommand.allCases.map(CommandChoice.app)

    init?(name: String) {
        if let command = LightroomCommandName(rawValue: name) {
            self = .lightroom(command)
        } else if let command = AppCommand(rawValue: name) {
            self = .app(command)
        } else {
            return nil
        }
    }

    /// The name stored in the keymap.
    var name: String {
        switch self {
        case .lightroom(let command): command.rawValue
        case .app(let command): command.rawValue
        }
    }

    var title: String {
        switch self {
        case .lightroom(let command): command.title
        case .app(let command): command.title
        }
    }

    var group: String {
        switch self {
        case .lightroom(let command): command.group
        case .app(let command): command.group
        }
    }

    func accepts(argument: String?) -> Bool {
        switch self {
        case .lightroom(let command): command.accepts(argument: argument)
        case .app: argument == nil
        }
    }

    var defaultArgument: String? {
        if case .lightroom(let command) = self { return command.defaultArgument }
        return nil
    }
}

/// Mask tools offered by the Palette and the Command Key editor.
struct MaskTool: Identifiable, Hashable {
    let id: String          // "aiSelection/subject"
    let title: String
    let systemImage: String

    static let all: [MaskTool] = [
        MaskTool(id: "aiSelection/subject", title: "Subject", systemImage: "person.crop.rectangle"),
        MaskTool(id: "aiSelection/sky", title: "Sky", systemImage: "cloud.sun"),
        MaskTool(id: "aiSelection/background", title: "Background", systemImage: "rectangle.dashed"),
        MaskTool(id: "aiSelection/people", title: "People", systemImage: "person.2"),
        MaskTool(id: "aiSelection/objects", title: "Objects", systemImage: "cube"),
        MaskTool(id: "aiSelection/landscape", title: "Landscape", systemImage: "mountain.2"),
        MaskTool(id: "brush", title: "Brush", systemImage: "paintbrush.pointed"),
        MaskTool(id: "gradient", title: "Linear", systemImage: "square.bottomhalf.filled"),
        MaskTool(id: "radialGradient", title: "Radial", systemImage: "circle.dotted"),
        MaskTool(id: "rangeMask/color", title: "Color range", systemImage: "eyedropper"),
        MaskTool(id: "rangeMask/luminance", title: "Luminance range", systemImage: "sun.max"),
        MaskTool(id: "rangeMask/depth", title: "Depth range", systemImage: "cube.transparent"),
    ]

    static func title(for argument: String?) -> String {
        guard let argument else { return "" }
        return all.first { $0.id == argument }?.title ?? argument
    }
}

extension CommandKey.Action {
    /// One line describing the action.
    var summary: String {
        switch self {
        case .command(let name, let argument):
            let command = LightroomCommandName(rawValue: name)
            let title = CommandChoice(name: name)?.title ?? name
            guard let argument else { return title }
            if command?.takesMask == true { return "\(title): \(MaskTool.title(for: argument))" }
            if command == .rating { return "\(title): \(argument) ★" }
            if command == .revealPanel { return "\(title): \(ParameterCatalog.descriptor(scope: .develop, id: argument)?.label ?? argument)" }
            return "\(title): \(argument.capitalized)"
        case .preset(_, let name): return "Preset: \(name)"
        case .shortcut(let chord): return "Lightroom shortcut \(chord.displayText)" // never a combo
        case .macro(let steps): return "Macro · \(steps.count) step\(steps.count == 1 ? "" : "s")"
        }
    }
}
