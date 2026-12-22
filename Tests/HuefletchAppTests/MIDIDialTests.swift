import Foundation
import CoreMIDI
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct MIDIDialTests {
    @Test func relativeFormatsAndLimits() {
        for (format, minus, plus) in [(RelativeFormat.twos,127,1), (.offset,63,65), (.sign,65,1)] {
            #expect(format.ticks(minus) == -1)
            #expect(format.ticks(plus) == 1)
            #expect(format.ticks(34) == nil)
            #expect(format.ticks(-1) == nil)
            #expect(format.ticks(128) == nil)
            #expect(format.ticks(format == .offset ? 64 : 0) == 0)
        }
        #expect(RelativeFormat.twos.ticks(120) == -8)
        #expect(RelativeFormat.sign.ticks(72) == -8)
        #expect(RelativeFormat.offset.ticks(72) == 8)
        #expect(MIDIMessage(0x20904080) == nil)
        #expect(MIDIMessage(0x20908001) == nil)
        #expect(MIDIMessage(0x20b07b01) == nil)
        #expect(MIDIMessage(0x40904040) == nil)
    }

    @Test func learnConflictsChannelIsolationReversalAndEdges() throws {
        let cc = try #require(MIDIMessage(0x20b01001))
        let note = try #require(MIDIMessage(0x2090247f))
        let release = try #require(MIDIMessage(0x20802440))
        let zero = try #require(MIDIMessage(0x20902400))
        var map = MIDIMap()
        let wrong = map.learn(.encoder, from: note)
        #expect(!wrong)
        let assigned = map.learn(.encoder, from: cc)
        #expect(assigned)
        let duplicate = map.learn(.next, from: cc)
        #expect(!duplicate)
        let button = map.learn(.next, from: note)
        #expect(button && map.valid)
        let decoded = try JSONDecoder().decode(MIDIMap.self, from: JSONEncoder().encode(map))
        #expect(decoded == map)
        var interpreter = MIDIInterpreter()
        func run(_ event: MIDIMessage) -> MIDIInterpreter.Result {
            interpreter.interpret(event, map: map)
        }
        #expect(run(cc) == .move(.increase, 1))
        map.reversed = true
        #expect(run(cc) == .move(.decrease, 1))
        #expect(run(try #require(MIDIMessage(0x20b11001))) == .ignore)
        #expect(run(try #require(MIDIMessage(0x21b01001))) == .ignore)
        #expect(run(try #require(MIDIMessage(0x20b0107e))) == .move(.increase, 2))
        #expect(run(try #require(MIDIMessage(0x20b01038))) == .unexpected)
        #expect(run(note) == .move(.next, 1))
        #expect(run(note) == .ignore)
        #expect(run(release) == .ignore)
        #expect(run(note) == .move(.next, 1))
        #expect(run(zero) == .ignore)
        #expect(run(note) == .move(.next, 1))
        map.bindings[.previous] = cc.control
        #expect(!map.valid)
    }

    private func withEvents(_ words: [UInt32], _ use: (UnsafePointer<MIDIEventList>) -> Void) throws {
        var list = MIDIEventList()
        try withUnsafeMutablePointer(to: &list) { ptr in
            let first = MIDIEventListInit(ptr, ._1_0)
            _ = words.withUnsafeBufferPointer { data in
                MIDIEventListAdd(ptr, MemoryLayout<MIDIEventList>.size, first, 0, data.count, data.baseAddress!)
            }
            try #require(ptr.pointee.numPackets == 1)
            use(UnsafePointer(ptr))
        }
    }

    @Test func packetBoundariesBurstAndStaleInput() throws {
        let inbox = MIDIInbox()
        let cc: UInt32 = 0x20b01001
        try withEvents([0x30000000, cc, 0x10f80000, cc, 0x20902400]) { inbox.receive($0, now: 1) }
        #expect(inbox.take(now: 1.01) == [cc, 0x20902400])
        try withEvents([cc]) { inbox.receive($0, now: 1.1) }
        #expect(inbox.take(now: 1.5) == nil)
        try withEvents([cc]) { inbox.receive($0, now: 2) }
        inbox.clear(before: 2.01)
        try withEvents([cc]) { inbox.receive($0, now: 2.005) }
        #expect(inbox.take(now: 2.01) == [])
        try withEvents(Array(repeating: cc, count: 33)) { inbox.receive($0, now: 3) }
        #expect(inbox.take(now: 3.01) == nil)
        #expect(inbox.take(now: 3.02) == [])
    }

    @Test func retiredCallbacksCannotReachAReplacement() {
        let first = MIDIInbox()
        let id = first.publish()
        #expect(MIDIInbox.lookup(id) === first)
        MIDIInbox.retire(id)
        let next = MIDIInbox()
        let newID = next.publish()
        defer { MIDIInbox.retire(newID) }
        #expect(MIDIInbox.lookup(id) == nil)
        #expect(MIDIInbox.lookup(newID) === next)
    }

    @Test func sampleValuesStaySeparate() {
        let map = Keymap()
        let sample = FocusPractice(map: map)
        let dial = MIDIDial.preview()
        #expect(!dial.live && dial.canEnable)
        let initial = sample.values
        sample.turn(.next, map: map)
        sample.turn(.increase, map: map)
        #expect(sample.values[1] > initial[1])
        #expect(dial.practice.values == initial)
        sample.turn(.decrease, map: map)
        #expect(sample.values == initial)
    }

    // Only hosted CI creates a virtual endpoint. No physical device is opened.
    @Test(.enabled(if: ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true"))
    func virtualCoreMIDIInput() async throws {
        var client = MIDIClientRef()
        let title = "Huefletch Test \(UUID().uuidString)" as CFString
        let created = MIDIClientCreateWithBlock(title, &client, nil)
        try #require(created == noErr)
        defer { MIDIClientDispose(client) }
        var endpoint = MIDIEndpointRef()
        let result = MIDISourceCreateWithProtocol(client, title, ._1_0, &endpoint)
        try #require(result == noErr)
        defer { MIDIEndpointDispose(endpoint) }
        let reader = MIDIInput()
        defer { reader.close() }
        let sources = try reader.sources()
        let selected = try #require(sources.first { $0.id == endpoint })
        try reader.connect(selected)
        let inbox = reader.inbox
        let expected: [UInt32] = [0x20b01001, 0x20b0107f]
        try withEvents(expected) { ptr in
            let status = MIDIReceivedEventList(endpoint, ptr)
            #expect(status == noErr)
        }
        // Other suites deliberately block MainActor. Do not let that
        // scheduling delay age out the virtual device's first packet.
        let received = try await Task.detached(priority: .userInitiated) {
            var words = [UInt32]()
            for _ in 0..<100 {
                try await Task.sleep(for: .milliseconds(10))
                let batch = try #require(inbox.take(now: ProcessInfo.processInfo.systemUptime))
                words += batch
                if words.count >= expected.count { break }
            }
            return words
        }.value
        #expect(received == expected)
        reader.disconnect()
        #expect(reader.inbox !== inbox)
        #expect(reader.source == nil)
    }
}
