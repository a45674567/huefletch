import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct PanelColorTests {
    @Test func colorLayoutsAreBoundedAndCatalogBacked() {
        var layout = PanelLayout(name: "Color", workspace: .develop, rows: ["@Mixer", "@Grade"])
        for channel in MixerChannel.allCases {
            for range in GradeRange.allCases {
                layout.channel = channel
                layout.tonalRange = range
                #expect(layout.valid && layout.slots == 6)
                #expect(Set(layout.parameters).count == 6)
                for id in layout.parameters {
                    #expect(ParameterCatalog.descriptor(scope: .develop, id: id) != nil)
                }
            }
        }
        #expect(!layout.canAdd("Exposure"))
        layout.rows.append("Exposure")
        #expect(!layout.valid)
        layout.rows = ["@Grade"]
        layout.workspace = .masking
        #expect(!layout.valid)
    }

    @Test func channelAndDetachedGroupPersistAfterEditing() throws {
        let suite = "huefletch.color.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let model = PanelLayouts(defaults: defaults)
        var color = try #require(model.choices(for: .develop).first { $0.name == "Color" })
        model.select(color.id)
        model.chooseColor(in: color.id, channel: .blue, range: .highlights)
        model.detach("@Grade", in: color.id, enabled: true)
        color.name = "Sky"
        model.save(color)
        let restored = PanelLayouts(defaults: defaults)
        #expect(restored.current.mixer == .blue && restored.current.grade == .highlights)
        #expect(restored.current.detached == ["@Grade"])
        restored.delete(color.id)
        let again = PanelLayouts(defaults: defaults)
        #expect(!again.choices(for: .develop).contains { $0.rows == color.rows })
    }

    @Test func wheelGeometryAndBoundaries() {
        #expect(GradePoint.read(x: 0, y: -1, previousHue: 0)?.hue == 90)
        #expect(GradePoint.read(x: 0, y: 0, previousHue: 123)?.hue == 123)
        #expect(GradePoint.read(x: 7, y: 1, previousHue: 10)?.saturation == 100)
        #expect(GradePoint.read(x: .nan, y: 0, previousHue: 0) == nil)
        for hue in 0..<360 {
            let p = GradePoint(hue: Double(hue), saturation: 64)
            let roundTrip = GradePoint.read(x: p.x, y: p.y, previousHue: 0)
            #expect(roundTrip?.hue == p.hue && roundTrip?.saturation == p.saturation)
        }
    }

    @Test func accelerationIsOptInAndResetsImmediately() {
        var speed = PanelScrollSpeed()
        let sequence = (1...6).map { speed.scale(1, at: Double($0) / 20, enabled: true, shift: false) }
        #expect(sequence == [1, 1, 2, 2, 2, 3])
        #expect(speed.scale(-1, at: 0.32, enabled: true, shift: false) == -1)
        #expect(speed.scale(-1, at: 0.33, enabled: true, shift: false) == -1)
        #expect(speed.scale(-1, at: 0.34, enabled: true, shift: true) == -1)
        #expect(speed.scale(-1, at: 0.35, enabled: false, shift: false) == -1)
        #expect(speed.scale(-1, at: 2, enabled: true, shift: false) == -1)
    }

    @Test func sameTicketSwitchAndLatestWheelTarget() throws {
        var layout = PanelLayout(name: "Color", workspace: .develop, rows: ["@Grade"])
        var sent: [LightroomRequest] = []
        let model = BasicCoordinator()
        defer { model.stop() }
        model.link(layout: layout) { sent.append($0); return sent.count }
        func snapshot(_ id: Int, _ group: GradeRange) throws -> LightroomAck {
            let values = Dictionary(uniqueKeysWithValues: group.controls.map {
                ($0, BasicCoordinator.Reading(value: 0, minimum: 0, maximum: 360))
            })
            let body = String(decoding: try JSONEncoder().encode(values), as: UTF8.self)
            return try LightroomAck(id: id, accepted: true, message: "HFBasic/" + body)
        }
        _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/original"))
        _ = model.receive(try snapshot(2, .midtones))
        model.refresh()
        layout.tonalRange = .global
        model.reselect(layout)
        #expect(!model.ready && sent.count == 3)
        _ = model.receive(try snapshot(3, .midtones))
        #expect(!model.ready && sent.count == 4)
        guard case .command(.studio, let raw?) = sent.last?.kind else {
            Issue.record("Missing color request")
            return
        }
        let data = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any]
        #expect(data?["ticket"] as? String == "original")
        #expect(data?["op"] as? String == "reselect")
        _ = model.receive(try snapshot(4, .global))
        model.moveWheel(.midtones, to: GradePoint(hue: 1, saturation: 1))
        #expect(sent.count == 4)
        for n in 1...100 {
            model.moveWheel(.global, to: GradePoint(hue: Double(n), saturation: 40))
        }
        #expect(model.active && !model.canChooseColor && sent.count == 5)
        #expect(model.targets["ColorGradeGlobalHue"] == 100)
        _ = model.receive(try LightroomAck(id: 5, accepted: true, parameter: "ColorGradeGlobalHue", scope: .develop, value: 1))
        #expect(sent.count == 6)
        _ = model.receive(try LightroomAck(id: 6, accepted: false, message: "Photo selection changed"))
        #expect(!model.active && sent.count == 6 && model.targets.isEmpty)
    }
}
