import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct RadialTests {
    @Test func layerPersistenceAndWorkspaceIsolation() throws {
        let suite = "huefletch.radial.tests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let settings = RadialSettings(defaults: defaults)
        let chord = KeyChord(101, [.control, .option])
        for space in PanelWorkspace.allCases {
            var layer = settings.layer(for: space)
            #expect(layer.valid && layer.actions.count == 8 && layer.keys.isEmpty)
            let options = RadialAction.choices(space)
            #expect(options.count == Set(options.map(\.id)).count)
            for entry in options { #expect(entry.command.accepts(argument: entry.argument)) }
            layer.actions[1] = try #require(options.last?.id)
            layer.keys[1] = chord
            settings.save(layer, map: Keymap())
            #expect(RadialSettings(defaults: defaults).layer(for: space) == layer)
        }
        settings.setAcceleration(true)
        #expect(RadialSettings(defaults: defaults).accelerated)
        var invalid = RadialLayer(.crop)
        invalid.actions[0] = "unknown"
        #expect(!invalid.valid)
        settings.save(invalid, map: Keymap())
        #expect(settings.layer(for: .crop).keys[1] == chord)
    }

    @Test func conflictsDisableOnlyAffectedChords() {
        var layer = RadialLayer(.masking)
        let safe = KeyChord(101, [.control, .option])
        layer.keys = [0: KeyChord(12), 1: KeyChord(12, .shift), 2: .tab, 3: KeyChord(4),
                      4: KeyChord(104), 5: KeyChord(104), 6: KeyChord(13), 8: safe]
        var map = Keymap(develop: ["Exposure": ParameterSlot(dial: KeyChord(12), nudgeUp: KeyChord(4))])
        map.commandKeys = [CommandKey(scope: .develop, chord: KeyChord(13), title: "Test",
                                      action: .command(name: "showStudio", argument: nil))]
        let analysis = layer.analyze(map)
        #expect(analysis.errors.count == 7)
        #expect(analysis.bindings == [safe: 8])
        var other = RadialLayer(.library)
        other.keys[0] = KeyChord(12)
        #expect(other.analyze(map).errors.isEmpty)
        map.library = ["Exposure": ParameterSlot(dial: KeyChord(12))]
        #expect(other.analyze(map).bindings.isEmpty)
    }

    @Test func contextualKeysRequireMatchingToolAndFreshPress() {
        var engine = KeyGestureEngine<String>(keymap: Keymap())
        let crop = EngineContext(tool: "crop")
        let key = KeyChord(12, .option)
        engine.configureLayer([key: 2], context: crop, revision: 9, accelerate: false)
        func down(_ context: EngineContext, text: Bool = false, repeated: Bool = false) -> [KeyIntent] {
            engine.keyDown(chord: key, event: "key", isAutoRepeat: repeated, timestamp: 0,
                           context: context, isTextInputFocused: { text }).intents
        }
        #expect(down(crop, text: true).isEmpty)
        #expect(down(EngineContext(tool: "masking")).isEmpty)
        #expect(down(EngineContext(isLightroomFrontmost: false)).isEmpty)
        #expect(down(EngineContext(module: EngineContext.importModule)).isEmpty)
        #expect(down(crop) == [.contextKey(slot: 2, revision: 9)])
        engine.configureLayer([key: 3], context: crop, revision: 10, accelerate: false)
        #expect(down(crop, repeated: true).isEmpty)
        _ = engine.keyUp(keyCode: 12, event: "up", timestamp: 1, context: crop)
        #expect(down(crop) == [.contextKey(slot: 3, revision: 10)])
    }

    @Test func wheelIsBoundedAndShiftAndReversalsReset() {
        let map = Keymap(develop: ["Contrast": ParameterSlot(dial: KeyChord(12), normalStep: 1, coarseStep: 5)])
        var engine = KeyGestureEngine<String>(keymap: map)
        let ctx = EngineContext()
        func press() {
            _ = engine.keyDown(chord: KeyChord(12), event: "down", isAutoRepeat: false, timestamp: 0,
                               context: ctx, isTextInputFocused: { false })
        }
        func wheel(_ t: Int, _ direction: Double = 1, shift: Bool = false, momentum: Bool = false) -> Double {
            let outcome = engine.scroll(lineDelta: direction, pointDelta: direction, isContinuous: false,
                                        isMomentum: momentum, modifiers: shift ? .shift : [],
                                        context: ctx, timestamp: Double(t) * 0.04)
            for intent in outcome.intents {
                if case .adjust(_, let delta) = intent { return delta }
            }
            return 0
        }
        press()
        #expect((1...6).map { wheel($0) } == [1,1,1,1,1,1])
        engine.configureLayer([:], context: ctx, revision: 1, accelerate: true)
        #expect((7...12).map { wheel($0) } == [1,1,2,2,2,3])
        #expect(wheel(13, -1) == -1)
        #expect(wheel(14, shift: true) == 5)
        #expect(wheel(15, momentum: true) == 0)
        #expect(wheel(16) == 1)
        #expect(wheel(17) == 1)
        #expect(wheel(18) == 2)
        _ = engine.keyUp(keyCode: 12, event: "up", timestamp: 1, context: ctx)
        press()
        #expect(wheel(19) == 1)
    }

    @Test func geometryCoversEightActionsAndDismissal() {
        for slot in 0..<8 {
            let angle = Double(slot) * .pi / 4
            #expect(RadialMenu.hit(x: 126 * sin(angle), y: -126 * cos(angle)) == slot)
        }
        #expect(RadialMenu.hit(x: 0, y: 0) == RadialLayer.opener)
        #expect(RadialMenu.hit(x: 200, y: 0) == nil)
    }
}
