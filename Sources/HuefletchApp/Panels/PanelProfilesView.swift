import SwiftUI
import HuefletchCore
import UniformTypeIdentifiers

struct PanelProfilesView: View {
    let store: CommandStore
    let close: () -> Void
    private enum Choice: Hashable { case current, previous, saved(UUID), file }
    @State private var choice = Choice.current
    @State private var imported: PanelProfile?
    @State private var fileName = ""
    @State private var includeKeys = false
    @State private var name = ""
    @State private var saving = false
    @State private var deleting = false
    @State private var message = ""
    @State private var problem = ""
    @AppStorage(PanelProfile.speedKey) private var speed = false
    private var library: PanelProfiles { store.panelProfiles }
    private var entry: PanelProfiles.Entry? {
        guard case .saved(let id) = choice else { return nil }
        return library.entries.first { $0.id == id }
    }

    private var selected: (String, PanelProfile) {
        if let entry { return (entry.name, entry.profile) }
        if choice == .file, let imported { return (fileName, imported) }
        if choice == .previous, let previous = library.previous { return ("Previous setup", previous) }
        var current = library.capture(store.layouts, store.radial)
        current.panelSpeed = speed
        return ("Current setup", current)
    }

    private var effective: PanelProfile {
        choice == .file && !includeKeys ? selected.1.withoutKeys() : selected.1
    }

    var body: some View {
        let (title, profile) = selected
        HStack(spacing: 0) {
            sidebar
            Divider()
            VStack(alignment: .leading, spacing: 12) {
                Text(title).font(.title2.bold()).lineLimit(1).help(title)
                summary(profile)
                if choice == .file && profile.shortcutCount > 0 {
                    Toggle("Include \(profile.shortcutCount) imported shortcuts when saving or applying", isOn: $includeKeys)
                }
                ScrollView {
                    VStack(spacing: 8) {
                        ForEach(PanelWorkspace.allCases, id: \.self) { space in
                            workspace(space, profile: profile)
                        }
                    }.padding(.trailing, 6)
                }.id(choice)
                Divider()
                if library.unreadable {
                    Text(ProfileIssue.unreadable.localizedDescription).foregroundStyle(.red)
                } else {
                    Text(message.isEmpty ? "Applying a profile unlinks the photo and replaces panel settings and workspace keys. The main keymap stays the same." : message)
                        .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                HStack {
                    Button("Export…") { export() }
                    Button("Save As…") { name = choice == .file ? fileName : ""; saving = true }
                        .disabled(library.unreadable)
                    Spacer()
                    Button("Done", action: close).keyboardShortcut(.cancelAction)
                    Button("Apply Profile") { apply() }
                        .buttonStyle(.borderedProminent)
                        .disabled(choice == .current || library.unreadable)
                }
            }.padding(20).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .frame(width: 778, height: 555)
        .background(Color(nsColor: .windowBackgroundColor))
        .alert("Save Panel Profile", isPresented: $saving) {
            TextField("Name", text: $name)
            Button("Cancel", role: .cancel) {}
            Button("Save") { save() }
        } message: { Text("Choose a unique name of up to 32 characters.") }
        .alert("Delete “\(title)”?", isPresented: $deleting) {
            Button("Cancel", role: .cancel) {}
            Button("Delete", role: .destructive) { delete() }
        } message: { Text("Your current setup will stay in place.") }
        .alert("Panel Profiles", isPresented: Binding(get: { !problem.isEmpty }, set: { if !$0 { problem = "" } })) {
            Button("OK") {}
        } message: { Text(problem) }
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Panel Profiles").font(.headline).padding(.horizontal, 8)
            row("Current setup", "slider.horizontal.3", .current)
            if library.previous != nil { row("Previous setup", "arrow.uturn.backward", .previous) }
            if imported != nil { row(fileName, "doc", .file) }
            Divider()
            Text("Saved on this Mac").font(.subheadline.weight(.medium))
                .foregroundStyle(.secondary).padding(.horizontal, 8)
            ScrollView {
                VStack(alignment: .leading, spacing: 4) {
                    if library.entries.isEmpty {
                        Text("Choose Save As to keep a copy of your current setup.")
                            .font(.callout).foregroundStyle(.secondary).padding(8)
                    }
                    ForEach(library.entries) { item in row(item.name, "square.stack", .saved(item.id)) }
                }
            }
            Divider()
            HStack {
                Button("Import…") { open() }
                Spacer()
                Button { deleting = true } label: { Image(systemName: "trash") }
                    .accessibilityLabel("Delete saved profile").disabled(entry == nil)
            }.padding(.horizontal, 6)
        }
        .padding(.horizontal, 10).padding(.vertical, 20)
        .frame(width: 206).background(.thinMaterial)
    }

    private func row(_ title: String, _ icon: String, _ value: Choice) -> some View {
        Button {
            choice = value
            message = ""
        } label: {
            Label(title, systemImage: icon).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                .padding(8).background(choice == value ? Color.accentColor.opacity(0.2) : Color.clear,
                                       in: RoundedRectangle(cornerRadius: 7))
        }.buttonStyle(.plain).help(title).accessibilityAddTraits(choice == value ? .isSelected : [])
    }

    private func summary(_ profile: PanelProfile) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Label("\(profile.panels.layouts.count) layouts", systemImage: "rectangle.stack")
                Label("\(profile.shortcutCount) shortcuts", systemImage: "keyboard")
                if let pinned = profile.panels.pinned { Label(pinned.rawValue, systemImage: "pin") }
                else { Label("Follow Lightroom", systemImage: "arrow.triangle.2.circlepath") }
            }
            Text("Panel scrolling \(profile.panelSpeed ? "accelerated" : "fixed")  ·  Dial Keys \(profile.dialSpeed ? "accelerated" : "fixed")")
                .foregroundStyle(.secondary)
        }.font(.callout)
    }

    @ViewBuilder private func workspace(_ space: PanelWorkspace, profile: PanelProfile) -> some View {
        let layouts = profile.panels.layouts.filter { $0.workspace == space }
        let selectedID = profile.panels.selection[space]
        if let layer = profile.menus.first(where: { $0.space == space }) {
            let report = layer.analyze(store.keymap.keymap)
            DisclosureGroup {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(layouts) { item in
                        Text(item.name).font(.callout.bold())
                        Text(item.rows.map { PanelWorkspace.label($0) + (item.detached.contains($0) ? " ↗" : "") }
                            .joined(separator: " · ")).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                    Divider()
                    ForEach([8] + Array(0..<8) + layer.keys.keys.filter { $0 > 8 }.sorted(), id: \.self) { slot in
                        HStack {
                            Text(FocusKey(rawValue: slot).map { "Focus Dial · " + $0.title } ?? layer.action(at: slot)?.title ?? "Open or close menu")
                            Spacer()
                            Text(layer.keys[slot]?.displayText ?? "—").monospaced()
                        }
                        if let issue = report.errors[slot] {
                            Text("Suspended. \(issue)").foregroundStyle(.red)
                        } else if let issue = report.warnings[slot] {
                            Label(issue, systemImage: "exclamationmark.triangle").foregroundStyle(.secondary)
                        }
                    }
                }.font(.callout).padding(.top, 8)
            } label: {
                HStack {
                    Text(space.rawValue).fontWeight(.medium)
                    Spacer()
                    if !report.errors.isEmpty || !report.warnings.isEmpty {
                        Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
                            .accessibilityLabel("Review shortcuts")
                    }
                    Text(layouts.first(where: { $0.id == selectedID })?.name ?? "").lineLimit(1)
                        .foregroundStyle(.secondary)
                }
            }.padding(12).background(.background, in: RoundedRectangle(cornerRadius: 9))
        }
    }

    private func apply() {
        do {
            guard !FloatingPanels.shared.hasPanelEditor else { throw ProfileIssue.editor }
            let title = selected.0
            try library.apply(effective, layouts: store.layouts, radial: store.radial)
            choice = .current
            message = "Applied \(title). Relink the photo to edit. Choose Previous setup to switch back."
        } catch { problem = error.localizedDescription }
    }

    private func save() {
        do {
            let id = try library.save(effective, name: name)
            choice = .saved(id)
            message = "Saved a copy. Your current setup is unchanged."
        } catch { problem = error.localizedDescription }
    }

    private func delete() {
        guard let entry else { return }
        do {
            try library.delete(entry.id)
            choice = .current
            message = ""
        } catch { problem = error.localizedDescription }
    }

    private func open() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            imported = try PanelProfile.read(url)
            let proposed = url.deletingPathExtension().lastPathComponent
            fileName = PanelProfile.validName(proposed) ? proposed : "Imported profile"
            includeKeys = false
            choice = .file
            message = "Review each workspace before applying. Unchecked shortcuts are cleared. Save As keeps a local copy."
        } catch { problem = error.localizedDescription }
    }

    private func export() {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.json]
        panel.nameFieldStringValue = "Huefletch-Panels.json"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try effective.encoded().write(to: url, options: .atomic)
            message = "Exported \(url.lastPathComponent)."
        } catch { problem = error.localizedDescription }
    }
}
