import Foundation
import Observation
import HuefletchCore

/// Portable panel preferences only. There is no executable command payload,
/// Studio ticket, preset ID, photo reference, or permission in this format.
struct PanelProfile: Codable, Equatable {
    var format = 1
    var panels: PanelLayouts.State
    var menus: [RadialLayer]
    var panelSpeed: Bool
    var dialSpeed: Bool

    static let limit = 128_000
    static let speedKey = "org.huefletch.panel-speed"

    static func validName(_ name: String) -> Bool {
        !name.isEmpty && name.count <= 32 && name.utf8.count <= 256 &&
        name.trimmingCharacters(in: .whitespacesAndNewlines) == name &&
        !name.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) || $0.properties.isBidiControl }
    }

    var valid: Bool {
        let spaces = PanelWorkspace.allCases
        guard format == 1, panels.valid, panels.selection.count == spaces.count,
              panels.colorInstalled == true, panels.toolsInstalled == true, panels.curveInstalled == true,
              menus.count == spaces.count, Set(menus.map(\.space)) == Set(spaces),
              menus.allSatisfy(\.valid) else { return false }
        for space in spaces {
            var names = Set<String>()
            for item in panels.layouts where item.workspace == space {
                guard Self.validName(item.name), names.insert(item.name.lowercased()).inserted else { return false }
            }
        }
        return true
    }

    var shortcutCount: Int { menus.reduce(0) { $0 + $1.keys.count } }

    func withoutKeys() -> Self {
        var copy = self
        for index in copy.menus.indices { copy.menus[index].keys = [:] }
        return copy
    }

    func encoded() throws -> Data {
        guard valid else { throw ProfileIssue.invalid }
        let data = try JSONEncoder().encode(self)
        guard data.count <= Self.limit else { throw ProfileIssue.oversize }
        return data
    }

    static func decode(_ data: Data) throws -> Self {
        guard data.count <= limit else { throw ProfileIssue.oversize }
        guard let value = try? JSONDecoder().decode(Self.self, from: data), value.valid else {
            throw ProfileIssue.invalid
        }
        return value
    }

    static func read(_ url: URL) throws -> Self {
        guard try url.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else {
            throw ProfileIssue.invalid
        }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        var bytes = Data()
        while bytes.count <= limit, let chunk = try file.read(upToCount: limit + 1 - bytes.count), !chunk.isEmpty {
            bytes.append(chunk)
        }
        return try decode(bytes)
    }
}

enum ProfileIssue: LocalizedError {
    case invalid, oversize, name, full, unreadable, editor

    var errorDescription: String? {
        switch self {
        case .invalid: "Invalid panel profile. Use a supported Huefletch panel JSON file with five complete workspaces."
        case .oversize: "The panel profile exceeds 128 KB."
        case .name: "Choose a unique name of 1 to 32 characters."
        case .full: "The profile library is full. Export and delete a saved profile first."
        case .unreadable: "Saved profiles could not be read. Your library has been left untouched."
        case .editor: "Close the layout, radial menu and precision editors before changing profiles."
        }
    }
}

@MainActor @Observable
final class PanelProfiles {
    struct Entry: Codable, Identifiable {
        var id = UUID()
        let name: String
        let profile: PanelProfile
    }

    private struct Library: Codable {
        var saved: [Entry] = []
        var previous: PanelProfile?
        var valid: Bool {
            saved.count <= 12 && Set(saved.map(\.id)).count == saved.count &&
                Set(saved.map { $0.name.lowercased() }).count == saved.count &&
                saved.allSatisfy { PanelProfile.validName($0.name) && $0.profile.valid } &&
                previous?.valid != false
        }
    }

    private static let key = "org.huefletch.panel-profiles.v1"
    private let defaults: UserDefaults
    private var library = Library()
    private(set) var unreadable = false
    var entries: [Entry] { library.saved }
    var previous: PanelProfile? { library.previous }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if let data = defaults.data(forKey: Self.key) {
            if data.count <= 512_000, let saved = try? JSONDecoder().decode(Library.self, from: data), saved.valid {
                library = saved
            } else { unreadable = true }
        }
    }

    func capture(_ layouts: PanelLayouts, _ radial: RadialSettings) -> PanelProfile {
        PanelProfile(panels: layouts.snapshot, menus: PanelWorkspace.allCases.map { radial.layer(for: $0) },
                     panelSpeed: defaults.bool(forKey: PanelProfile.speedKey), dialSpeed: radial.accelerated)
    }

    func save(_ profile: PanelProfile, name: String) throws -> UUID {
        let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard PanelProfile.validName(title), !entries.contains(where: { $0.name.lowercased() == title.lowercased() })
            else { throw ProfileIssue.name }
        guard entries.count < 12 else { throw ProfileIssue.full }
        _ = try profile.encoded()
        var next = library
        let entry = Entry(name: title, profile: profile)
        next.saved.append(entry)
        try persist(next)
        return entry.id
    }

    func delete(_ id: UUID) throws {
        var next = library
        next.saved.removeAll { $0.id == id }
        try persist(next)
    }

    /// Preflight and save the previous configuration before changing any live
    /// controls. Both notifications run synchronously on the main actor.
    func apply(_ profile: PanelProfile, layouts: PanelLayouts, radial: RadialSettings) throws {
        _ = try profile.encoded()
        var next = library
        next.previous = capture(layouts, radial)
        guard next.previous?.valid == true else { throw ProfileIssue.invalid }
        try persist(next)
        defaults.set(profile.panelSpeed, forKey: PanelProfile.speedKey)
        layouts.restore(profile.panels)
        radial.restore(profile.menus, accelerated: profile.dialSpeed)
    }

    private func persist(_ next: Library) throws {
        guard !unreadable else { throw ProfileIssue.unreadable }
        guard next.valid else { throw ProfileIssue.invalid }
        let bytes = try JSONEncoder().encode(next)
        guard bytes.count <= 512_000 else { throw ProfileIssue.full }
        defaults.set(bytes, forKey: Self.key)
        library = next
    }
}
