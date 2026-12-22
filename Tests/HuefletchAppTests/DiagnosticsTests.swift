import Foundation
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct DiagnosticsTests {
    let version = "0.10.0-preview.19"

    @Test func unfinishedSessionOrExplicitRequestEntersRecovery() throws {
        let suite = UUID().uuidString
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        defaults.set("keep", forKey: "profile")
        let first = StartupRecovery(defaults: defaults)
        first.begin(requested: false)
        #expect(!first.active)
        let next = StartupRecovery(defaults: defaults)
        next.begin(requested: false)
        #expect(next.active)
        next.resume()
        #expect(!next.active)
        next.begin(requested: false)
        #expect(next.active)
        next.finish()
        next.begin(requested: false)
        #expect(!next.active)
        next.finish()
        next.begin(requested: true)
        #expect(next.active)
        #expect(defaults.string(forKey: "profile") == "keep")
    }

    @Test func matchedChecksSupportLegacyPluginsAndIgnoreStaleAcks() throws {
        let tracker = BridgeDiagnostics(version: version)
        #expect(!tracker.canCheck(at: 0))
        tracker.connected()
        tracker.sent(id: 1, isPing: true, at: 0)
        #expect(!tracker.canCheck(at: 2.99))
        #expect(tracker.canCheck(at: 3))
        #expect(tracker.stats(at: 3).probe == .timeout)
        tracker.sent(id: 2, isPing: true, at: 4)
        tracker.received(try LightroomAck(id: 1, accepted: true, pluginVersion: version), at: 4.012)
        #expect(tracker.stats(at: 4.013).probe == .waiting)
        tracker.received(try LightroomAck(id: 2, accepted: true), at: 4.075)
        #expect(tracker.stats(at: 5).probe == .unknown)
        #expect(tracker.stats(at: 5).pingMS == 75)
        tracker.sent(id: 3, isPing: true, at: 6)
        tracker.received(try LightroomAck(id: 3, accepted: true, pluginVersion: "0.9.0"), at: 6.02)
        #expect(tracker.stats(at: 7).probe == .different)
        tracker.sent(id: 4, isPing: true, at: 8)
        tracker.received(try LightroomAck(id: 4, accepted: true, pluginVersion: version), at: 8.02)
        let snapshot = tracker.stats(at: 9)
        #expect(snapshot.probe == .current)
        #expect(snapshot.loadedVersion == version)
        #expect(snapshot.checkTimeouts == 1)
        #expect(snapshot.editSamples == 0)
        tracker.sent(id: 5, isPing: true, at: 10)
        tracker.received(try LightroomAck(id: 5, accepted: false), at: 10.01)
        #expect(tracker.stats(at: 11).probe == .refused)
        #expect(tracker.stats(at: 11).loadedVersion == nil)
    }

    @Test func tenSimulatedMinutesAtSixtyHzWithMergedEdits() throws {
        let tracker = BridgeDiagnostics(version: version)
        tracker.connected()
        for id in 1...36_000 {
            let time = Double(id) / 60
            tracker.sent(id: id, isPing: false, at: time)
            if id.isMultiple(of: 3) {
                let ack = try LightroomAck(id: id, accepted: true, parameter: "Exposure", value: 0)
                tracker.received(ack, at: time + (id > 35_952 ? 0.015 : 0.008))
                tracker.received(ack, at: time + 0.016)
            }
        }
        let stats = tracker.stats(at: 601)
        #expect(stats.replies == 12_000)
        #expect(stats.editSamples == 256)
        #expect(stats.medianMS == 8)
        #expect(stats.p95MS == 15)
        #expect(stats.checkTimeouts == 0)
        #expect(stats.rejected == 0)
    }

    @Test func reconnectEvictionAndResetDiscardLateResponses() throws {
        let tracker = BridgeDiagnostics(version: version)
        tracker.connected()
        let stale = try LightroomAck(id: 1, accepted: true, parameter: "Exposure")
        tracker.sent(id: 1, isPing: false, at: 1)
        tracker.sent(id: 513, isPing: false, at: 2)
        tracker.received(stale, at: 3)
        tracker.received(try LightroomAck(id: 513, accepted: false), at: 3)
        tracker.sent(id: 1, isPing: false, at: 4)
        tracker.disconnect()
        tracker.disconnect()
        tracker.connected()
        tracker.received(stale, at: 5)
        tracker.writeFailed()
        let stats = tracker.stats(at: 5)
        #expect(stats.replies == 1)
        #expect(stats.interruptions == 1)
        #expect(stats.rejected == 1)
        #expect(stats.writeFailures == 1)
        #expect(stats.editSamples == 0)
        tracker.sent(id: 1, isPing: false, at: 6)
        tracker.reset()
        tracker.received(stale, at: 7)
        #expect(tracker.stats(at: 7).replies == 0)
        #expect(tracker.stats(at: 7).probe == .idle)
    }

    @Test func safeModeReportOmitsUntrustedFields() throws {
        let store = CommandStore()
        store.launch(safe: true)
        store.reconnect()
        store.start()
        #expect(!store.isConnected)
        #expect(store.shortcutState == .off)
        #expect(!store.midi.live)
        store.health.connected()
        store.health.sent(id: 1, isPing: true, at: 1)
        let privateText = "/Users/Private/Photos/Sensitive.dng"
        let ack = try LightroomAck(id: 1, accepted: true, message: privateText, pluginVersion: privateText)
        store.health.received(ack, at: 1.01)
        let report = HealthReport(store: store, totals: InputTotals(presses: 3))
        #expect(report.safeMode)
        #expect(report.bridge.loadedVersion == nil)
        #expect(report.inputTest.presses == 3)
        let text = String(decoding: try report.encoded(), as: UTF8.self)
        #expect(!text.contains("Sensitive"))
        #expect(!text.contains("message"))
        #expect(BridgeDiagnostics.checkedVersion(version + "\n") == nil)
        #expect(BridgeDiagnostics.checkedVersion("1.2.3-beta.4") == "1.2.3-beta.4")
    }
}
