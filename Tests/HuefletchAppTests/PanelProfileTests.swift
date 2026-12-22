import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct PanelProfileTests {
    private func isolated(_ run: (PanelProfiles, PanelLayouts, RadialSettings, UserDefaults) throws -> Void) throws {
        let suite = "huefletch.panel-profiles.tests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        try run(PanelProfiles(defaults: defaults), PanelLayouts(defaults: defaults),
                RadialSettings(defaults: defaults), defaults)
    }

    @Test func applyAndUndoAfterRelaunch() throws {
        try isolated { profiles, layouts, radial, defaults in
            let initial = profiles.capture(layouts, radial)
            let color = try #require(layouts.choices(for: .develop).first { $0.rows.contains("@Mixer") })
            layouts.select(color.id)
            layouts.detach("@Mixer", in: color.id, enabled: true)
            layouts.chooseColor(in: color.id, channel: .green, range: .highlights)
            layouts.pin(.develop)
            radial.setAcceleration(true)
            defaults.set(true, forKey: PanelProfile.speedKey)
            var layer = radial.layer(for: .crop)
            layer.keys[8] = KeyChord(101, [.control, .option])
            layer.actions.swapAt(0, 1)
            radial.save(layer, map: Keymap())
            let custom = profiles.capture(layouts, radial)
            #expect(custom.shortcutCount == 1)
            let bytes = try custom.encoded()
            let decoded = try PanelProfile.decode(bytes)
            #expect(decoded == custom)
            #expect(decoded.withoutKeys().shortcutCount == 0)
            #expect(decoded.withoutKeys().panels == custom.panels)
            var resets = [Bool]()
            var refresh = 0
            layouts.changed = { resets.append($0) }
            radial.changed = { refresh += 1 }
            try profiles.apply(initial, layouts: layouts, radial: radial)
            #expect(resets == [true])
            #expect(refresh == 1)
            #expect(profiles.capture(layouts, radial) == initial)
            let next = PanelProfiles(defaults: defaults)
            let previous = try #require(next.previous)
            #expect(previous == custom)
            try next.apply(previous, layouts: layouts, radial: radial)
            let restored = next.capture(PanelLayouts(defaults: defaults), RadialSettings(defaults: defaults))
            #expect(restored == custom)
            #expect(next.previous == initial)
        }
    }

    @Test func invalidFilesNeverChangeLiveControlsOrBackup() throws {
        try isolated { profiles, layouts, radial, _ in
            let good = profiles.capture(layouts, radial)
            var invalid = Array(repeating: good, count: 9)
            invalid[0].format = 2
            invalid[1].panels.layouts[0].rows = ["@Unknown"]
            invalid[2].panels.selection[.develop] = UUID()
            invalid[3].menus[0].actions[0] = "untrusted"
            invalid[4].menus[2].keys[8] = KeyChord(999)
            invalid[5].menus.removeLast()
            invalid[6].menus[1] = good.menus[0]
            invalid[7].panels.layouts[0].name = "Layout\nname"
            invalid[8].panels.layouts.append(good.panels.layouts[0])
            for broken in invalid {
                let raw = try JSONEncoder().encode(broken)
                #expect(throws: ProfileIssue.self) { try PanelProfile.decode(raw) }
                #expect(throws: ProfileIssue.self) { try profiles.apply(broken, layouts: layouts, radial: radial) }
            }
            #expect(profiles.previous == nil)
            #expect(profiles.capture(layouts, radial) == good)
        }
    }

    @Test func librarySnapshotsAreIndependentAndBounded() throws {
        try isolated { profiles, layouts, radial, defaults in
            let profile = profiles.capture(layouts, radial)
            let id = try profiles.save(profile, name: " Portrait ")
            #expect(throws: ProfileIssue.self) { try profiles.save(profile, name: "portrait") }
            #expect(throws: ProfileIssue.self) { try profiles.save(profile, name: "\u{202e}test") }
            for i in 1...11 { _ = try profiles.save(profile, name: "Profile \(i)") }
            #expect(throws: ProfileIssue.self) { try profiles.save(profile, name: "Too many") }
            radial.setAcceleration(true)
            let loaded = PanelProfiles(defaults: defaults)
            #expect(loaded.entries.count == 12)
            #expect(loaded.entries.first?.profile == profile)
            try loaded.delete(id)
            #expect(PanelProfiles(defaults: defaults).entries.count == 11)
            #expect(radial.accelerated)
        }
    }

    @Test func boundedFileRoundTrip() throws {
        try isolated { profiles, layouts, radial, _ in
            let profile = profiles.capture(layouts, radial)
            let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".json")
            defer { try? FileManager.default.removeItem(at: url) }
            try profile.encoded().write(to: url)
            let decoded = try PanelProfile.read(url)
            #expect(decoded == profile)
            try Data(repeating: 32, count: PanelProfile.limit + 1).write(to: url)
            #expect(throws: ProfileIssue.self) { try PanelProfile.read(url) }
        }
    }

    @Test func conflictRecheckedAgainstDestinationKeymap() throws {
        try isolated { profiles, layouts, radial, _ in
            var profile = profiles.capture(layouts, radial)
            let chord = KeyChord(12, .shift)
            let index = try #require(profile.menus.firstIndex { $0.space == .develop })
            profile.menus[index].keys[2] = chord
            let map = Keymap(develop: ["Exposure": ParameterSlot(dial: KeyChord(12))])
            try profiles.apply(profile, layouts: layouts, radial: radial)
            let layer = radial.layer(for: .develop)
            #expect(layer.analyze(map).bindings.isEmpty)
            #expect(layer.analyze(Keymap()).bindings[chord] == 2)
        }
    }
}
