import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct BasicCoordinatorTests {
    private func snapshot(_ exposure: Double = 0) throws -> String {
        var values: [String: BasicCoordinator.Reading] = [:]
        for name in BasicCoordinator.controls {
            values[name] = .init(value: name == "Exposure" ? exposure : 0, minimum: -5, maximum: 5)
        }
        return "HFBasic/" + String(decoding: try JSONEncoder().encode(values), as: UTF8.self)
    }

    @Test func readBeforeWriteAndCoalesceDrag() throws {
        let model = BasicCoordinator()
        var sent: [LightroomRequest] = []
        model.link { sent.append($0); return sent.count }
        defer { model.stop() }
        model.set("Exposure", 1)
        #expect(sent.count == 1)
        #expect(model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/test")))
        #expect(sent.count == 2)
        #expect(!model.ready)
        #expect(model.receive(try LightroomAck(id: 2, accepted: true, message: snapshot())))
        #expect(model.ready)
        model.set("Exposure", 0.2)
        model.set("Exposure", 0.5)
        model.set("Exposure", 0.8)
        #expect(sent.count == 3)
        #expect(model.readings["Exposure"]?.value == 0)
        #expect(model.targets["Exposure"] == 0.8)
        let ack = try LightroomAck(id: 3, accepted: true, parameter: "Exposure", scope: .develop, value: 0.2)
        #expect(model.receive(ack))
        #expect(sent.count == 4)
        guard case .command(.studio, let raw?) = sent.last?.kind else {
            Issue.record("Missing serialized Studio edit")
            return
        }
        let data = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any]
        #expect(data?["value"] as? Double == 0.8)
        #expect(data?["seq"] as? Int == 3)
        #expect(data?["ticket"] as? String == "test")
        #expect(model.receive(try LightroomAck(id: 4, accepted: true, parameter: "Exposure", scope: .develop, value: 0.8)))
        model.refresh()
        #expect(model.receive(try LightroomAck(id: 5, accepted: true, message: snapshot(0.79))))
        #expect(model.targets.isEmpty)
        #expect(model.readings["Exposure"]?.value == 0.79)
    }

    @Test func stoppingDropsQueuedInputAndLateReply() throws {
        let model = BasicCoordinator()
        var count = 0
        model.link { _ in count += 1; return count }
        _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/test"))
        _ = model.receive(try LightroomAck(id: 2, accepted: true, message: snapshot()))
        _ = model.route(.gesture(phase: .begin, parameter: "Exposure"))
        let step = LightroomRequest.Kind.adjust(scope: .develop, parameter: "Exposure", delta: 0.05)
        #expect(model.route(step))
        model.reset("Highlights")
        model.stop()
        #expect(model.route(step))
        #expect(model.receive(try LightroomAck(id: 3, accepted: true)))
        #expect(!model.active && model.readings.isEmpty)
        #expect(count == 3)
        _ = model.route(.gesture(phase: .end, parameter: "Exposure"))
        #expect(!model.route(step))
    }

    @Test func badSnapshotsRequireExplicitRelinking() throws {
        let model = BasicCoordinator()
        for bad in ["HFBasic/{}", "wrong", try snapshot(9)] {
            var count = 0
            model.link { _ in count += 1; return count }
            _ = model.receive(try LightroomAck(id: 1, accepted: true, message: "HF5/test"))
            _ = model.receive(try LightroomAck(id: 2, accepted: true, message: bad))
            model.step("Exposure", by: 0.05)
            #expect(!model.active && count == 2)
        }
    }
}
