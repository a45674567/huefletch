import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct PanelToolTests {
    @Test func favoriteOrderAndSelectionUseIDs() {
        let a = PresetItem(id: "a", name: "Soft", group: "Portrait")
        let b = PresetItem(id: "b", name: "Soft", group: "Film")
        var map = Keymap()
        map.palette.favourites = [.init(kind: .tool, id: "mask", title: "Mask")]
        PanelPresetBrowser.toggle(b, in: &map)
        PanelPresetBrowser.toggle(a, in: &map)
        let browser = PanelPresetBrowser()
        browser.select(b)
        let list = PanelPresetBrowser.visible([a,b,a], favorites: map.palette.favourites, only: true)
        #expect(list == [b,a])
        #expect(browser.selection == "b")
        PanelPresetBrowser.toggle(b, in: &map)
        #expect(map.palette.favourites.map(\.id) == ["mask", "a"])
        #expect(PanelPresetBrowser.visible([b], favorites: map.palette.favourites, only: true).isEmpty)
    }

    @Test func presetBrowsingAndAmountGuards() throws {
        let model = BasicCoordinator()
        var sent: [LightroomRequest] = []
        let layout = PanelLayout(name: "Looks", workspace: .develop, rows: ["@Presets"])
        model.link(layout: layout) { sent.append($0); return sent.count }
        defer { model.stop() }
        _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/test"))
        _ = model.receive(try LightroomAck(id: 2, accepted: true, message: "HFBasic/{}"))
        let browser = PanelPresetBrowser()
        for i in 0..<500 { browser.select(PresetItem(id: String(i), name: "Test", group: "A")) }
        model.applyPreset("bad id")
        model.frame("Zoom", y: 1)
        #expect(model.ready && sent.count == 2)
        model.refresh()
        model.applyPreset("preset-1")
        model.applyPreset("preset-1")
        #expect(sent.count == 3 && model.toolBusy)
        _ = model.receive(try LightroomAck(id: 3, accepted: true, message: "HFBasic/{}"))
        #expect(sent.count == 4)
        _ = model.receive(try LightroomAck(id: 4, accepted: true, message: "HFPreset/preset-1"))
        model.refresh()
        let readback = #"HFBasic/{"PresetAmount":{"value":100,"minimum":0,"maximum":200}}"#
        _ = model.receive(try LightroomAck(id: 5, accepted: true, message: readback))
        #expect(model.amount?.value == 100)
        model.applyPreset("preset-1")
        model.setAmount(for: "preset-1", previous: 100, value: 50, confirmed: false)
        model.setAmount(for: "preset-2", previous: 100, value: 50, confirmed: true)
        model.setAmount(for: "preset-1", previous: 90, value: 50, confirmed: true)
        model.setAmount(for: "preset-1", previous: 100, value: 250, confirmed: true)
        #expect(sent.count == 5)
        model.setAmount(for: "preset-1", previous: 100, value: 50, confirmed: true)
        #expect(sent.count == 6)
        _ = model.receive(try LightroomAck(id: 6, accepted: false, message: "Selection changed"))
        #expect(!model.active && model.amount == nil && model.appliedPreset == nil)
    }

    @Test func compositionUsesLinkedTicketAndRejectsLateEdits() throws {
        let model = BasicCoordinator()
        var sent: [LightroomRequest] = []
        let layout = PanelLayout(name: "Crop", workspace: .crop, rows: ["@Composition", "@Ratios"])
        #expect(layout.valid && layout.slots == 4 && layout.needsLink)
        model.link(layout: layout) { sent.append($0); return sent.count }
        _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/crop"))
        _ = model.receive(try LightroomAck(id: 2, accepted: true, message: "HFBasic/{}"))
        model.frame("Zoom", y: 11)
        model.applyPreset("test")
        #expect(sent.count == 2)
        model.frame("Pan", x: 5, y: -1)
        model.frame("Reset")
        #expect(sent.count == 3)
        guard case .command(.studio, let text?) = sent.last?.kind else {
            Issue.record("Missing composition command")
            return
        }
        let obj = try JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any]
        #expect(obj?["handle"] as? String == "Pan")
        #expect(obj?["ticket"] as? String == "crop")
        #expect(obj?["seq"] as? Int == 2)
        model.stop()
        _ = model.receive(try LightroomAck(id: 3, accepted: true, message: "HFFrame/ok"))
        #expect(!model.active && model.frameResult == nil)
    }
}
