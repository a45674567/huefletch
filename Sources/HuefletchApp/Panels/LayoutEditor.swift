import SwiftUI

/// Draft changes are local. Only Save changes the selected layout in a workspace.
struct LayoutEditor: View {
    let layouts: PanelLayouts
    let close: () -> Void
    @State private var draft: PanelLayout
    @State private var original: PanelLayout
    @State private var confirmDeletion = false

    init(layouts: PanelLayouts, close: @escaping () -> Void) {
        self.layouts = layouts
        self.close = close
        _draft = State(initialValue: layouts.current)
        _original = State(initialValue: layouts.current)
    }

    private var changed: Bool { draft != original }
    private var choices: [PanelLayout] { layouts.choices(for: draft.workspace) }
    private var existing: Bool { choices.contains { $0.id == draft.id } }
    private var name: String { draft.name.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func load(_ layout: PanelLayout) {
        original = layout
        draft = layout
    }

    private func duplicate() {
        var number = 1
        var candidate: String
        repeat {
            candidate = "My \(draft.workspace.rawValue) \(number)"
            number += 1
        } while choices.contains { $0.name.localizedCaseInsensitiveCompare(candidate) == .orderedSame }
        draft.id = UUID()
        draft.name = candidate
        draft.detached.removeAll()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text("Editing layouts").font(.title2.bold())
                Spacer()
                Button("Duplicate", systemImage: "plus.square.on.square", action: duplicate)
                    .disabled(changed || !layouts.canCreate)
            }
            HStack {
                Picker("Workspace", selection: Binding(get: { draft.workspace }, set: { load(layouts.selected(for: $0)) })) {
                    ForEach(PanelWorkspace.allCases, id: \.self) { space in
                        Text(space.rawValue).tag(space)
                    }
                }
                Picker("Layout", selection: Binding(get: { draft.id }, set: { id in
                    if let choice = choices.first(where: { $0.id == id }) { load(choice) }
                })) {
                    ForEach(choices) { layout in Text(layout.name).tag(layout.id) }
                    if !existing { Text("New layout").tag(draft.id) }
                }
            }.disabled(changed)
            HStack {
                TextField("Name", text: $draft.name).textFieldStyle(.roundedBorder)
                if name.isEmpty || name.count > 32 || !layouts.allowed(draft) {
                    Text("Use a unique name, 1–32 characters.").font(.caption).foregroundStyle(.secondary)
                }
            }
            HStack {
                Text("Controls").font(.headline)
                Text("\(draft.slots) of 6").font(.callout).foregroundStyle(.secondary)
                Spacer()
                Menu("Add Control") {
                    ForEach(draft.workspace.options, id: \.self) { id in
                        Button(PanelWorkspace.label(id)) {
                            if draft.canAdd(id) { draft.rows.append(id) }
                        }.disabled(!draft.canAdd(id))
                    }
                }.fixedSize().disabled(draft.slots >= 6 || draft.rows.count == draft.workspace.options.count)
            }
            VStack(spacing: 0) {
                ForEach(draft.rows, id: \.self) { id in
                    if id != draft.rows.first { Divider() }
                    HStack(spacing: 14) {
                        Text(PanelWorkspace.label(id))
                        if PanelLayout.cost(id) > 1 {
                            Text("\(PanelLayout.cost(id)) controls").font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button { draft.move(id, by: -1) } label: { Image(systemName: "chevron.up") }
                            .disabled(draft.rows.first == id).accessibilityLabel("Move \(PanelWorkspace.label(id)) up")
                        Button { draft.move(id, by: 1) } label: { Image(systemName: "chevron.down") }
                            .disabled(draft.rows.last == id).accessibilityLabel("Move \(PanelWorkspace.label(id)) down")
                        Button { draft.remove(id) } label: { Image(systemName: "minus.circle") }
                            .disabled(draft.rows.count == 1).accessibilityLabel("Remove \(PanelWorkspace.label(id))")
                    }
                    .buttonStyle(.borderless).padding(.horizontal, 12).frame(height: 38)
                }
            }
            .background(.background, in: RoundedRectangle(cornerRadius: 10))
            Text("Save to use this layout whenever Lightroom returns to \(draft.workspace.rawValue). Duplicate to keep the current layout as well.")
                .foregroundStyle(.secondary).font(.callout).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            Divider()
            HStack {
                Button("Delete Layout…", role: .destructive) { confirmDeletion = true }
                    .disabled(changed || choices.count <= 1)
                    .alert("Delete “\(draft.name)”?", isPresented: $confirmDeletion) {
                        Button("Cancel", role: .cancel) {}
                        Button("Delete", role: .destructive) {
                            layouts.delete(draft.id)
                            load(layouts.selected(for: draft.workspace))
                        }
                    }
                Spacer()
                if changed { Button("Revert") { draft = original } }
                Button("Cancel", action: close).keyboardShortcut(.cancelAction)
                Button("Save") {
                    layouts.save(draft)
                    close()
                }.keyboardShortcut(.defaultAction).disabled(!layouts.allowed(draft))
            }
        }
        .padding(22)
        .frame(width: 530, height: 574, alignment: .top)
        .background(Color(nsColor: .windowBackgroundColor))
    }
}
