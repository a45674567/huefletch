import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct PanelLayoutTests {
    private func isolated(_ test: (PanelLayouts, UserDefaults) throws -> Void) throws {
        let suite = "huefletch.layouts.tests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        try test(PanelLayouts(defaults: defaults), defaults)
    }

    @Test func savedSelectionAndDetachedRowsAreScopedToLayout() throws {
        try isolated { layouts, defaults in
            var custom = PanelLayout(name: "Portrait detail", workspace: .develop, rows: ["Exposure", "Texture", "Whites"])
            custom.move("Whites", by: -1)
            custom.remove("Texture")
            layouts.save(custom)
            layouts.detach("Whites", in: custom.id, enabled: true)
            // Saving a draft must not undo a detach made while editing.
            custom.name = "Portrait finish"
            layouts.save(custom)
            let restored = PanelLayouts(defaults: defaults)
            #expect(restored.current.rows == ["Exposure", "Whites"])
            #expect(restored.current.detached == ["Whites"])
            restored.follow(LightroomContext(module: "library", tool: ""))
            #expect(restored.current.workspace == .library)
            #expect(restored.current.detached.isEmpty)
            restored.delete(restored.current.id)
            #expect(restored.choices(for: .library).count == 1)
            restored.follow(LightroomContext(module: "develop", tool: "loupe"))
            #expect(restored.current.id == custom.id)
            restored.dockAll()
            #expect(restored.current.detached.isEmpty)
            restored.delete(custom.id)
            #expect(restored.current.id != custom.id)
            restored.detach("Exposure", in: custom.id, enabled: true)
            #expect(restored.current.detached.isEmpty)
        }
    }

    @Test func invalidLayoutsAndDamagedPreferences() throws {
        try isolated { layouts, defaults in
            let first = layouts.current
            for rows in [[], ["Exposure", "Exposure"], ["local_Contrast"], ["@Navigation"],
                         ["Exposure","Contrast","Highlights","Shadows","Clarity","Vibrance","Tint"]] {
                layouts.save(PanelLayout(name: "Bad", workspace: .develop, rows: rows))
                #expect(layouts.current == first)
            }
            layouts.save(PanelLayout(name: " BASIC ", workspace: .develop, rows: ["Texture"]))
            #expect(layouts.current == first)
            defaults.set(Data("broken".utf8), forKey: PanelLayouts.storageKey)
            let fallback = PanelLayouts(defaults: defaults)
            for space in PanelWorkspace.allCases { #expect(fallback.selected(for: space).valid) }
        }
    }

    @Test func pinPreservesWorkspaceAndFollowingRestoresLatestTool() throws {
        try isolated { layouts, defaults in
            var changes: [Bool] = []
            layouts.changed = { changes.append($0) }
            layouts.follow(LightroomContext(module: "develop", tool: "masking"))
            #expect(layouts.current.workspace == .masking)
            layouts.pin(.masking)
            layouts.follow(LightroomContext(module: "develop", tool: "dust"))
            #expect(PanelLayouts(defaults: defaults).workspace == .masking)
            layouts.pin(nil)
            #expect(layouts.current.workspace == .remove)
            layouts.follow(LightroomContext(module: "develop", tool: "crop"))
            #expect(layouts.current.workspace == .crop)
            #expect(changes == [true, false, true, true])
        }
    }

    @Test func linkUsesExactlyTheVisibleAndDetachedParameters() throws {
        let model = BasicCoordinator()
        var sent: [LightroomRequest] = []
        let layout = PanelLayout(name: "Fine detail", workspace: .masking, rows: ["local_Exposure","local_Texture"],
                                 detached: ["local_Texture"])
        model.link(layout: layout) { sent.append($0); return sent.count }
        defer { model.stop() }
        guard case .command(.studio, let raw?) = sent.first?.kind else {
            Issue.record("Missing panel link")
            return
        }
        let payload = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any]
        #expect(payload?["workspace"] as? String == "Masking")
        #expect(payload?["controls"] as? [String] == layout.rows)
        _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/local"))
        let readings = Dictionary(uniqueKeysWithValues: layout.rows.map {
            ($0, BasicCoordinator.Reading(value: 0, minimum: -10, maximum: 10))
        })
        let message = "HFBasic/" + String(decoding: try JSONEncoder().encode(readings), as: UTF8.self)
        _ = model.receive(try LightroomAck(id: 2, accepted: true, message: message))
        #expect(model.ready)
        model.set("Exposure", 0.3)
        #expect(sent.count == 2)
        model.set("local_Texture", 4)
        #expect(sent.count == 3)
    }
}
