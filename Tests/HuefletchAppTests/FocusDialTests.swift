import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct FocusDialTests {
    @Test func selectionAndStepAreExplicit() {
        var dial = FocusDial()
        let items = BasicCoordinator.controls
        var map = Keymap(develop: ["Exposure": ParameterSlot(normalStep: 0.05, coarseStep: 0.25)])
        #expect(dial.handle(.increase, controls: items, map: map) == nil)
        #expect(dial.handle(.previous, controls: items, map: map) == nil)
        #expect(dial.parameter == "Shadows")
        _ = dial.handle(.next, controls: items, map: map)
        #expect(dial.parameter == "Exposure")
        let small = dial.handle(.decrease, controls: items, map: map)
        #expect(small?.1 == -0.05)
        _ = dial.handle(.toggleStep, controls: items, map: map)
        #expect(dial.step(in: map) == 0.25)
        map.input.swapNormalAndCoarse = true
        #expect(dial.step(in: map) == 0.05)
        #expect(dial.handle(.increase, controls: ["Contrast"], map: map) == nil)
        #expect(dial.handle(.next, controls: [], map: map) == nil)
    }

    @Test func bindingsAreScopedAndProfilesCanStripThem() throws {
        let suite = "huefletch.focus.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let radial = RadialSettings(defaults: defaults)
        let chord = KeyChord(101, [.control, .option])
        let index = FocusKey.increase.id
        for space in PanelWorkspace.allCases {
            var layer = RadialLayer(space)
            layer.keys[index] = chord
            #expect(layer.valid == (space != .library && space != .remove))
            radial.save(layer, map: Keymap())
            if !layer.valid { continue }
            layer.keys[0] = chord
            let report = layer.analyze(Keymap())
            #expect(report.bindings.isEmpty && report.errors.count == 2)
            layer.keys = [index: KeyChord(12, .shift)]
            let map = Keymap(develop: ["Exposure": ParameterSlot(dial: KeyChord(12))])
            #expect(layer.analyze(map).bindings.isEmpty)
        }
        let stored = RadialSettings(defaults: defaults)
        let profile = PanelProfiles(defaults: defaults).capture(PanelLayouts(defaults: defaults), stored)
        let copy = try PanelProfile.decode(profile.encoded())
        #expect(copy.shortcutCount == 3)
        #expect(copy.withoutKeys().shortcutCount == 0)
        #expect(stored.layer(for: .crop).keys[index] == chord)
    }

    @Test func oneTickPerPressInMatchingWorkspace() {
        let key = KeyChord(101, [.control, .option])
        let ctx = EngineContext(tool: "masking")
        var engine = KeyGestureEngine<String>(keymap: Keymap())
        engine.configureLayer([key: FocusKey.decrease.id], context: ctx, revision: 42, accelerate: true)
        func down(_ context: EngineContext, repeatKey: Bool = false, text: Bool = false) -> [KeyIntent] {
            engine.keyDown(chord: key, event: "key", isAutoRepeat: repeatKey, timestamp: 0,
                           context: context, isTextInputFocused: { text }).intents
        }
        #expect(down(ctx, text: true).isEmpty)
        #expect(down(EngineContext(tool: "crop")).isEmpty)
        for _ in 0..<20 {
            #expect(down(ctx) == [.contextKey(slot: FocusKey.decrease.id, revision: 42)])
            #expect(down(ctx, repeatKey: true).isEmpty)
            _ = engine.keyUp(keyCode: key.keyCode, event: "up", timestamp: 1, context: ctx)
        }
    }

    @Test func queuedTicksKeepTheirTargetsAndStaleInputCannotFollowRelink() throws {
        let session = BasicCoordinator()
        defer { session.stop() }
        var sent = [LightroomRequest]()
        var boundaries = 0
        session.focusBoundary = { boundaries += 1 }
        let map = Keymap(develop: ["Contrast": ParameterSlot(normalStep: 2)])
        let values = Dictionary(uniqueKeysWithValues: BasicCoordinator.controls.map {
            ($0, BasicCoordinator.Reading(value: 0, minimum: -5, maximum: 5))
        })
        let snapshot = "HFBasic/" + String(decoding: try JSONEncoder().encode(values), as: UTF8.self)
        func link() throws {
            session.link { sent.append($0); return sent.count }
            #expect(!session.turn(.next, map: map, revision: session.revision))
            _ = session.receive(try LightroomAck(id: sent.count, accepted: true, message: "HF5/token"))
            _ = session.receive(try LightroomAck(id: sent.count, accepted: true, message: snapshot))
        }
        try link()
        let revision = session.revision
        #expect(!session.turn(.increase, map: map, revision: revision))
        #expect(session.turn(.next, map: map, revision: revision))
        #expect(sent.count == 2)
        _ = session.turn(.increase, map: map, revision: revision)
        _ = session.turn(.next, map: map, revision: revision)
        _ = session.turn(.decrease, map: map, revision: revision)
        _ = session.turn(.decrease, map: map, revision: revision)
        _ = session.turn(.previous, map: map, revision: revision)
        #expect(sent.count == 3)
        _ = session.receive(try LightroomAck(id: 3, accepted: true, parameter: "Exposure", scope: .develop, value: 0.1))
        #expect(sent.count == 4)
        guard case .command(.studio, let json?) = sent.last?.kind else {
            Issue.record("Expected a guarded Studio edit")
            return
        }
        let payload = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]
        #expect(payload?["ticket"] as? String == "token")
        #expect(payload?["choice"] as? String == "Contrast")
        #expect(payload?["action"] as? String == "step")
        #expect(payload?["value"] as? Double == -4)
        session.stop()
        try link()
        #expect(boundaries == 3)
        #expect(session.focus.parameter == nil)
        #expect(!session.turn(.next, map: map, revision: revision))
        #expect(!session.turn(.decrease, map: map, revision: session.revision))
        #expect(sent.count == 6)
    }

    @Test func changingColorChannelsClearsTheDial() throws {
        let session = BasicCoordinator()
        defer { session.stop() }
        var layout = PanelLayout(name: "Color", workspace: .develop, rows: ["@Mixer"])
        var count = 0
        session.link(layout: layout) { _ in count += 1; return count }
        let values = Dictionary(uniqueKeysWithValues: layout.parameters.map {
            ($0, BasicCoordinator.Reading(value: 0, minimum: -100, maximum: 100))
        })
        let snapshot = "HFBasic/" + String(decoding: try JSONEncoder().encode(values), as: UTF8.self)
        _ = session.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/token"))
        _ = session.receive(try LightroomAck(id: 2, accepted: true, message: snapshot))
        #expect(session.turn(.next, map: Keymap(), revision: session.revision))
        #expect(session.focus.parameter == layout.parameters.first)
        layout.channel = .blue
        session.reselect(layout)
        #expect(session.focus.parameter == nil)
        #expect(!session.turn(.increase, map: Keymap(), revision: session.revision))
        #expect(count == 3)
    }
}
