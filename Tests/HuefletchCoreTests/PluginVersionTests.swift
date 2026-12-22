import Foundation
import Testing
@testable import HuefletchCore

struct PluginVersionTests {
    @Test func pingVersionIsAnOptionalProtocolFiveExtension() throws {
        let legacy = Data(#"{"version":5,"kind":"ack","id":7,"accepted":true}"#.utf8)
        let legacyAck = try LightroomAck(id: 7, accepted: true)
        let decoded = try MessageCodec.decodeLine(legacy)
        #expect(decoded == .ack(legacyAck))
        let current = try LightroomAck(id: 8, accepted: true, pluginVersion: "0.10.0-preview.19")
        let wire = try MessageCodec.encodeLine(.ack(current))
        let result = try MessageCodec.decodeLine(wire)
        #expect(result == .ack(current))
    }
}
