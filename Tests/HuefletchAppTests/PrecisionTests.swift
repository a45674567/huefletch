import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct PrecisionTests {
    private let reading = BasicCoordinator.Reading(value: 0.25, minimum: -5, maximum: 5)

    @Test func localeAwareNumbersAndLimits() {
        let de = Locale(identifier: "de_DE"), en = Locale(identifier: "en_US")
        #expect(PrecisionDraft.parse("−0,15", locale: de) == -0.15)
        #expect(PrecisionDraft.parse(" +.25 ", locale: en) == 0.25)
        #expect(PrecisionDraft.parse("1,000", locale: en) == nil)
        for raw in ["nan", "inf", "", "5 EV", "1.4.5", "0xA", "2e2", "-1+2", "1 2"] {
            #expect(PrecisionDraft.parse(raw, locale: en) == nil)
        }
        let draft = PrecisionDraft(id: "Exposure", controls: ["Exposure"], reading: reading,
                                   revision: UUID(), locale: de)
        #expect(draft.value == 0.25 && !draft.changed)
        draft.text = "6"
        #expect(draft.value == nil)
        draft.restore()
        draft.nudge(direction: 1, shift: false, map: Keymap())
        #expect((draft.value ?? 0) > reading.value)
        draft.text = "5"
        draft.nudge(direction: 1, shift: true, map: Keymap())
        #expect(draft.value == 5)
    }

    @Test func curveLimitsAndDuplicateSliders() {
        let layout = PanelLayout(name: "Tone", workspace: .develop, rows: ["@Curve"])
        #expect(layout.valid && layout.slots == 4 && layout.parameters.count == 4)
        #expect(!layout.canAdd("ParametricShadows") && !layout.canAdd("@Mixer"))
        #expect(layout.canAdd("Exposure"))
        var last = 0.0
        for region in ToneRegion.allCases {
            #expect(region.height(-100) > last)
            last = region.height(100)
            #expect(last < 1)
            #expect(region.drag(from: 0, translation: -200, within: reading) == 5)
            #expect(region.drag(from: 0, translation: 200, within: reading) == -5)
            #expect(region.drag(from: 0, translation: .nan, within: reading) == nil)
        }
    }

    @Test func typedValueUsesOriginalAndRejectsRelink() throws {
        var sent: [LightroomRequest] = []
        let model = BasicCoordinator()
        let layout = PanelLayout(name: "Draft", workspace: .develop, rows: ["Exposure"])
        defer { model.stop() }
        func connect() throws {
            model.link(layout: layout) { sent.append($0); return sent.count }
            _ = model.receive(try LightroomAck(id: sent.count, accepted: true, message: "HF5/test"))
            let data = try JSONEncoder().encode(["Exposure": reading])
            _ = model.receive(try LightroomAck(id: sent.count, accepted: true,
                                              message: "HFBasic/" + String(decoding: data, as: UTF8.self)))
        }
        try connect()
        let revision = model.revision
        #expect(!model.submit("Exposure", value: 6, original: reading, revision: revision))
        #expect(!model.submit("Contrast", value: 1, original: reading, revision: revision))
        #expect(model.submit("Exposure", value: 0.4, original: reading, revision: revision))
        #expect(!model.submit("Exposure", value: 0.4, original: reading, revision: revision))
        #expect(sent.count == 3)
        guard case .command(.studio, let raw?) = sent.last?.kind else {
            Issue.record("Missing exact edit")
            return
        }
        let data = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any]
        #expect(data?["action"] as? String == "exact")
        #expect(data?["previous"] as? Double == 0.25)
        model.stop()
        try connect()
        #expect(!model.submit("Exposure", value: 0.5, original: reading, revision: revision))
        #expect(sent.count == 5)
    }

    @Test func comparisonIsAViewRequestAndDoesNotRearm() throws {
        var sent: [LightroomRequest] = []
        let model = BasicCoordinator()
        defer { model.stop() }
        model.link(layout: PanelLayout(name: "One", workspace: .develop, rows: ["Exposure"])) {
            sent.append($0); return sent.count
        }
        _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/linked"))
        let body = "HFBasic/" + String(decoding: try JSONEncoder().encode(["Exposure": reading]), as: UTF8.self)
        _ = model.receive(try LightroomAck(id: 2, accepted: true, message: body))
        model.compare(.resetAll)
        #expect(sent.count == 2)
        for name in BasicCoordinator.comparisonViews {
            model.compare(name)
            guard case .command(.studio, let raw?) = sent.last?.kind else {
                Issue.record("Missing comparison")
                return
            }
            let data = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any]
            #expect(data?["op"] as? String == "panelView")
            #expect(data?["ticket"] as? String == "linked")
            #expect(data?["command"] as? String == name.rawValue)
            _ = model.receive(try LightroomAck(id: sent.count, accepted: true, message: "HFView/" + name.rawValue))
            model.refresh()
            _ = model.receive(try LightroomAck(id: sent.count, accepted: true, message: body))
        }
        #expect(model.ready && sent.count == 10)
    }

    @Test func layoutCommandsCycleOnlyWithinWorkspace() throws {
        let suite = "huefletch.precision.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let layouts = PanelLayouts(defaults: defaults)
        let start = layouts.current
        layouts.cycle(by: -1)
        #expect(layouts.current.rows == ["@Curve"])
        layouts.cycle(by: 1)
        #expect(layouts.current == start)
        layouts.follow(LightroomContext(module: "library", tool: ""))
        layouts.cycle(by: 1)
        #expect(layouts.current.workspace == .library)
        for name in [LightroomCommandName.showEditingPanel, .togglePanelLink, .editPanelValue, .nextPanelLayout, .previousPanelLayout] {
            #expect(name.accepts(argument: nil) && !name.accepts(argument: "unexpected"))
        }
    }
}
