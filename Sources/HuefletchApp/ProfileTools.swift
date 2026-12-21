import SwiftUI
import UniformTypeIdentifiers
import HuefletchCore

@MainActor
struct ProfileTools: View {
    let store: CommandStore
    @Environment(\.dismiss) var dismiss
    @State private var section = "Sliders"
    @State private var note = ""
    private let sections = ["Sliders", "Commands", "Palette", "Input", "System and import", "All"]
    private let backup = "profile.beforeStudioChange"
    private var current: Keymap { store.keymap.keymap }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("Profile Tools").font(.title2.bold())
            SettingsSection(title: "Profile", systemImage: "person.crop.circle",
                            footer: "Partial exports use defaults for other sections. Restoring changes only the selected section.") {
                SettingRow(title: "Section") {
                    Picker("Section", selection: $section) {
                        ForEach(sections, id: \.self) { Text($0).tag($0) }
                    }.labelsHidden()
                }
                Divider()
                HStack {
                    Spacer()
                    Button("Export…", action: exportSection)
                    Button("Restore…", action: restoreSection)
                }.padding(12)
            }
            SettingsSection(title: "Lightroom Presets", systemImage: "slider.horizontal.3") {
                SettingRow(title: "Preset list") {
                    Button("Refresh") { store.refreshPresets() }
                }
                Divider()
                SettingRow(title: "Missing preset links") {
                    Button("Review…") { repair() }
                }
            }
            if !note.isEmpty { Text(note).foregroundStyle(.secondary).textSelection(.enabled) }
            HStack {
                Button("Restore Previous Full Profile…", action: recover)
                Spacer()
                Button("Done") { dismiss() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(20).frame(width: 480)
        .background(SynthBackground())
        .synthColorScheme()
        .onExitCommand { dismiss() }
    }

    private func exportSection() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "Huefletch-" + section + ".json"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do { try replace(Keymap(),current).encoded().write(to:url,options:.atomic) }
        catch { note = error.localizedDescription }
    }

    private func restoreSection() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            let bytes = try Data(contentsOf:url, options:.mappedIfSafe)
            guard bytes.count < 2_000_000 else { note = "Profile too large"; return }
            let text = String(decoding:bytes,as:UTF8.self).replacingOccurrences(of:"lumerist.cropZoom",with:"huefletch.cropZoom")
            let source = try Keymap.decodeStored(Data(text.utf8))
            try commit(replace(current,source), "Replace " + section + " from " + url.lastPathComponent + "? Review shortcuts before running macros.")
        } catch { note = error.localizedDescription }
    }

    private func recover() {
        guard let bytes = UserDefaults.standard.data(forKey:backup) else { note = "No backup yet"; return }
        do { try commit(Keymap.decodeStored(bytes),"Restore the last full backup?") }
        catch { note = error.localizedDescription }
    }

    private func replace(_ target: Keymap,_ source: Keymap) -> Keymap {
        var map = target
        switch section {
        case "Sliders": map.develop = source.develop; map.library = source.library
        case "Commands": map.commandKeys = source.commandKeys
        case "Palette": map.palette = source.palette
        case "Input": map.input = source.input
        case "System and import": map.systemKeys = source.systemKeys; map.importKeys = source.importKeys
        default: map = source
        }
        return map
    }

    private func commit(_ map: Keymap,_ info: String) throws {
        try map.validate()
        let alert = NSAlert()
        alert.messageText = "Back up profile and continue?"
        alert.informativeText = info
        alert.addButton(withTitle:"Cancel")
        alert.addButton(withTitle:"Apply")
        guard alert.runModal() == .alertSecondButtonReturn else { return }
        UserDefaults.standard.set(try current.encoded(),forKey:backup)
        store.editKeymap { $0 = map }
        note = current == map ? "Profile saved" : "Save failed. See the connection log."
    }

    private func repair() {
        guard !store.presets.isEmpty, !store.presetsTruncated else { note = "Refresh a complete preset list first"; return }
        var map = current
        var changes: Set<String> = []
        let items = store.presets
        var uses: [String:Set<String>] = [:]
        func collect(_ action: CommandKey.Action, caller: String) {
            switch action {
            case .preset(let id, _): uses[id,default:[]].insert(caller)
            case .macro(let steps):
                for step in steps { collect(step.action, caller: caller + " (macro)") }
            default: break
            }
        }
        for key in map.commandKeys { collect(key.action, caller: key.title) }
        for pin in map.palette.favourites where pin.kind == .preset {
            uses[pin.id, default:[]].insert("Palette · " + pin.title)
        }
        var selected: [String:PresetItem] = [:]
        var skipped = Set<String>()
        var cancelled = false
        func match(_ id:String,_ name:String) -> PresetItem? {
            guard !cancelled, !skipped.contains(id) else { return nil }
            if let existing = selected[id] { return existing }
            let item: PresetItem
            if let same = items.first(where: { $0.id == id }) {
                guard same.name != name else { return nil }
                item = same
            } else {
                let choices = items.filter { $0.name == name } + items.filter { $0.name != name }
                let menu = NSPopUpButton(frame:NSRect(x:0,y:0,width:370,height:28),pullsDown:false)
                menu.addItem(withTitle:"Choose a replacement…")
                for p in choices { menu.addItem(withTitle:p.group + " / " + p.name + " (" + p.id + ")") }
                if choices.filter({ $0.name == name }).count == 1 { menu.selectItem(at:1) }
                let prompt = NSAlert()
                prompt.messageText = "Missing preset · " + name
                prompt.informativeText = "Used by " + (uses[id] ?? []).sorted().joined(separator:", ")
                prompt.accessoryView = menu
                prompt.addButton(withTitle:"Skip")
                prompt.addButton(withTitle:"Use selection")
                prompt.addButton(withTitle:"Cancel review")
                let answer = prompt.runModal()
                if answer == .alertThirdButtonReturn { cancelled = true; return nil }
                guard answer == .alertSecondButtonReturn, choices.indices.contains(menu.indexOfSelectedItem-1)
                    else { skipped.insert(id); return nil }
                item = choices[menu.indexOfSelectedItem-1]
                selected[id] = item
            }
            changes.insert(name+" ("+id+") → "+item.group+" / "+item.name+" ("+item.id+")")
            return item
        }
        func fixed(_ action:CommandKey.Action) -> CommandKey.Action {
            switch action {
            case .preset(let id,let name):
                if let item = match(id,name) { return .preset(uuid:item.id,name:item.name) }
            case .macro(let steps):
                return .macro(steps.map { MacroStep(action:fixed($0.action),delay:$0.delay) })
            default: break
            }
            return action
        }
        for i in map.commandKeys.indices {
            map.commandKeys[i].action = fixed(map.commandKeys[i].action)
        }
        for i in map.palette.favourites.indices {
            let entry = map.palette.favourites[i]
            if entry.kind == .preset, let item = match(entry.id,entry.title) {
                map.palette.favourites[i].id = item.id
                map.palette.favourites[i].title = item.name
            }
        }
        guard !cancelled, items == store.presets, !store.presetsTruncated else { note = "Review cancelled or preset list changed"; return }
        guard !changes.isEmpty else { note = "No preset changes selected."; return }
        do { try commit(map,changes.sorted().joined(separator:"\n")) }
        catch { note = error.localizedDescription }
    }
}
