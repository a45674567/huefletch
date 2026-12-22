import SwiftUI
import Observation
import HuefletchCore

/// Selection is local and survives detaching. Only Apply has a write path.
@MainActor @Observable
final class PanelPresetBrowser {
    var favoritesOnly = false
    private(set) var selection: String?
    func clearSelection() { selection = nil }
    func select(_ item: PresetItem) { selection = item.id }

    static func visible(_ items: [PresetItem], favorites: [PaletteEntry], only: Bool) -> [PresetItem] {
        var seen = Set<String>()
        let unique = items.filter { seen.insert($0.id).inserted }
        guard only else { return unique }
        let available = Dictionary(uniqueKeysWithValues: unique.map { ($0.id, $0) })
        seen.removeAll()
        return favorites.compactMap { entry in
            guard entry.kind == .preset, seen.insert(entry.id).inserted else { return nil }
            return available[entry.id]
        }
    }

    static func toggle(_ item: PresetItem, in map: inout Keymap) {
        let before = map.palette.favourites.count
        map.palette.favourites.removeAll { $0.kind == .preset && $0.id == item.id }
        if map.palette.favourites.count == before {
            map.palette.favourites.append(PaletteEntry(kind: .preset, id: item.id, title: item.name))
        }
    }
}

struct PresetPanel: View {
    let store: CommandStore
    let layoutID: UUID
    let matches: Bool
    let sample: Bool
    private var browser: PanelPresetBrowser { store.presetBrowser }
    private var model: BasicCoordinator { store.basic }
    private var current: Bool { !sample && matches && store.layouts.current.id == layoutID }
    private static let examples = [
        PresetItem(id: "1", name: "Morning Light", group: "Portrait"),
        PresetItem(id: "2", name: "Soft Contrast", group: "Portrait"),
        PresetItem(id: "3", name: "Coastal Haze", group: "Landscape")
    ]

    var body: some View {
        let all = sample ? Self.examples : store.presets
        let favorites = store.keymap.keymap.palette.favourites
        let starred = sample ? Set(["2","3"]) : Set(favorites.filter { $0.kind == .preset }.map(\.id))
        let items = PanelPresetBrowser.visible(all, favorites: favorites, only: browser.favoritesOnly)
        let selected = sample ? "2" : browser.selection
        let index = items.firstIndex { $0.id == selected }
        let choice = index.map { items[$0] }
        let applied = sample ? "2" : model.appliedPreset

        VStack(spacing: 7) {
            HStack {
                Picker("Show presets", selection: Binding(get: { browser.favoritesOnly }, set: { browser.favoritesOnly = $0 })) {
                    Text("All").tag(false)
                    Text("Favorites").tag(true)
                }.labelsHidden().pickerStyle(.segmented)
                Menu {
                    let groups = Dictionary(grouping: items, by: \.group)
                    ForEach(groups.keys.sorted(), id: \.self) { group in
                        Button(group.isEmpty ? "Ungrouped" : group) {
                            if let first = groups[group]?.first { browser.select(first) }
                        }
                    }
                } label: { Image(systemName: "folder") }
                .fixedSize().disabled(items.isEmpty).help("Jump to folder").accessibilityLabel("Jump to preset folder")
                Button { store.refreshPresets() } label: { Image(systemName: "arrow.clockwise") }
                    .help("Refresh Lightroom presets").accessibilityLabel("Refresh presets").disabled(!matches)
            }
            if items.isEmpty {
                Text(browser.favoritesOnly ? "Star a preset in All to add it here." : "Refresh to load Lightroom presets.")
                    .foregroundStyle(.secondary).font(.callout).frame(height: 60)
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 2) {
                            ForEach(items) { item in
                                row(item, selected: selected == item.id, starred: starred.contains(item.id))
                                    .id(item.id)
                            }
                        }.padding(3)
                    }
                    .frame(height: 124)
                    .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 7))
                    .onChange(of: selected, initial: true) { _, id in
                        if let id { proxy.scrollTo(id) }
                    }
                    .onChange(of: browser.favoritesOnly) { _, _ in
                        if let selected { proxy.scrollTo(selected) }
                    }
                }
            }
            if store.presetsTruncated {
                Text("Lightroom returned a partial list.").font(.caption).foregroundStyle(.secondary)
            }
            HStack(spacing: 6) {
                Button {
                    if let index, index > 0 { browser.select(items[index - 1]) }
                } label: { Image(systemName: "chevron.up") }
                .disabled((index ?? 0) == 0).accessibilityLabel("Previous preset")
                Button {
                    let next = (index ?? -1) + 1
                    if items.indices.contains(next) { browser.select(items[next]) }
                } label: { Image(systemName: "chevron.down") }
                .disabled((index ?? -1) + 1 >= items.count).accessibilityLabel("Next preset")
                Text(choice?.name ?? "Choose a preset").lineLimit(1).font(.callout).foregroundStyle(.secondary)
                Spacer()
                let already = choice != nil && applied == choice?.id
                Button(already ? "Applied" : "Apply") {
                    guard current, let choice, choice.id == browser.selection,
                          store.presets.contains(choice) else { return }
                    model.applyPreset(choice.id)
                }.disabled(!matches || !model.canRunTool || choice == nil || already)
                    .help(choice.map { "Apply \($0.name) to the linked photo" } ?? "Select a preset")
            }
            if let choice, choice.id == applied {
                if let reading = sample ? BasicCoordinator.Reading(value: 100, minimum: 0, maximum: 200) : model.amount {
                    PresetAmountControl(store: store, preset: choice, reading: reading, enabled: current && model.canRunTool,
                                        sample: sample)
                        .id(choice.id)
                } else if !model.toolBusy {
                    Text("Amount unavailable or expired.").font(.caption).foregroundStyle(.secondary)
                }
            }
        }
        .onChange(of: matches, initial: true) { _, connected in
            if connected && current && store.presets.isEmpty { store.refreshPresets() }
        }
    }

    private func row(_ item: PresetItem, selected: Bool, starred: Bool) -> some View {
        HStack(spacing: 4) {
            Button { browser.select(item) } label: {
                HStack(spacing: 6) {
                    Image(systemName: "checkmark").opacity(selected ? 1 : 0)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(item.name).font(.body.weight(.medium))
                        Text(item.group).font(.caption).foregroundStyle(.secondary)
                    }.lineLimit(1)
                    Spacer(minLength: 0)
                }.contentShape(Rectangle())
            }.accessibilityAddTraits(selected ? .isSelected : []).help("\(item.group) · \(item.name)")
            Button {
                store.editKeymap { PanelPresetBrowser.toggle(item, in: &$0) }
            } label: {
                Image(systemName: starred ? "star.fill" : "star")
                    .foregroundStyle(starred ? Color.accentColor : Color.secondary).frame(width: 28, height: 28)
            }.accessibilityLabel(starred ? "Remove \(item.name) from favorites" : "Favorite \(item.name)")
        }
        .buttonStyle(.plain).padding(.horizontal, 6).frame(height: 38)
        .background(Color.accentColor.opacity(selected ? 0.17 : 0), in: RoundedRectangle(cornerRadius: 5))
    }
}

private struct PresetAmountControl: View {
    let store: CommandStore
    let preset: PresetItem
    let reading: BasicCoordinator.Reading
    let enabled: Bool
    let sample: Bool
    @State private var verified = false
    @State private var draft: Double?

    var body: some View {
        let value = draft ?? reading.value
        VStack(spacing: 5) {
            Divider()
            Toggle("I checked this preset and Amount in Lightroom", isOn: $verified)
                .font(.caption).toggleStyle(.checkbox).disabled(!enabled && !sample)
            HStack {
                Text("Amount")
                Text(String(format: "%g", value)).monospacedDigit().foregroundStyle(.secondary)
                Spacer()
                Button("Set Amount") {
                    guard enabled, store.presetBrowser.selection == preset.id else { return }
                    store.basic.setAmount(for: preset.id, previous: reading.value, value: value, confirmed: verified)
                }.disabled(!enabled || !verified || value == reading.value)
            }
            Slider(value: Binding(get: { value }, set: { draft = ($0 * 100).rounded() / 100 }),
                   in: reading.minimum...reading.maximum)
                .accessibilityLabel("Preset amount").disabled(!verified || !enabled)
        }
        .onChange(of: reading) { _, _ in verified = false; draft = nil }
    }
}
