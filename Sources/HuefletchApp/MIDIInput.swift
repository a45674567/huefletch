import Foundation
import CoreMIDI
import MIDIWords
import os

/// Each connection owns its own inbox. CoreMIDI can finish a callback after
/// closing the port, but the retired inbox has no route to the new source.
final class MIDIInbox: Sendable {
    private struct Buffer: Sendable {
        var words = [UInt32](repeating: 0, count: 32)
        var count = 0
        var first: TimeInterval = 0
        var overflow = false
        var cutoff: TimeInterval = 0
    }
    private let buffer = OSAllocatedUnfairLock(initialState: Buffer())

    // CoreMIDI can deliver on a pre-existing high-priority thread. Publish
    // under a shared lock before connecting the port, then retire its token
    // before disconnecting. Never use a raw Swift object as a refCon.
    private static let receivers = OSAllocatedUnfairLock(initialState: [UUID: MIDIInbox]())

    func publish() -> UUID {
        let token = UUID()
        Self.receivers.withLock { $0[token] = self }
        return token
    }

    static func lookup(_ token: UUID) -> MIDIInbox? {
        receivers.withLockIfAvailable { $0[token] } ?? nil
    }

    static func retire(_ token: UUID) {
        receivers.withLock { $0[token] = nil }
    }

    // Called on CoreMIDI's high-priority thread. Never wait for the UI or
    // retain the event list outside the callback.
    func receive(_ events: UnsafePointer<MIDIEventList>, now: TimeInterval) {
        var packet = SIMD32<UInt32>(repeating: 0)
        let count = withUnsafeMutableBytes(of: &packet) { bytes in
            HFCopyMIDIWords(events, bytes.bindMemory(to: UInt32.self).baseAddress, 32)
        }
        guard count > 0 else { return }
        let copy = packet
        _ = buffer.withLockIfAvailable { state in
            guard !state.overflow, now >= state.cutoff else { return }
            if count > state.words.count - state.count { state.overflow = true; return }
            if state.count == 0 { state.first = now }
            for i in 0..<count { state.words[state.count + i] = copy[i] }
            state.count += count
        }
    }

    /// Never replay a burst after sleep or a blocked main thread.
    func take(now: TimeInterval) -> [UInt32]? {
        buffer.withLock { state in
            defer { state.count = 0; state.overflow = false }
            guard !state.overflow, state.count == 0 || (0...0.15).contains(now - state.first) else { return nil }
            return Array(state.words.prefix(state.count))
        }
    }

    func clear(before cutoff: TimeInterval) {
        buffer.withLock { $0.count = 0; $0.overflow = false; $0.cutoff = cutoff }
    }
}

struct MIDISource: Identifiable, Equatable {
    let id: MIDIEndpointRef
    let uid: MIDIUniqueID
    let name: String

    static func lookup(_ ref: MIDIEndpointRef) -> Self? {
        var uid: Int32 = 0
        var offline: Int32 = 0
        var label: Unmanaged<CFString>?
        guard ref != 0, MIDIObjectGetIntegerProperty(ref, kMIDIPropertyUniqueID, &uid) == noErr,
              uid != 0, MIDIObjectGetStringProperty(ref, kMIDIPropertyDisplayName, &label) == noErr,
              let name = label?.takeRetainedValue() else { return nil }
        if MIDIObjectGetIntegerProperty(ref, kMIDIPropertyOffline, &offline) == noErr, offline != 0 { return nil }
        return Self(id: ref, uid: uid, name: name as String)
    }
}

@MainActor
final class MIDIInput {
    private var client = MIDIClientRef()
    private var port = MIDIPortRef()
    private var token: UUID?
    private(set) var inbox = MIDIInbox()
    private(set) var source: MIDISource?

    func sources() throws -> [MIDISource] {
        if client == 0 {
            let status = MIDIClientCreateWithBlock("Huefletch" as CFString, &client, nil)
            guard status == noErr else { throw NSError(domain: NSOSStatusErrorDomain, code: Int(status)) }
        }
        return (0..<MIDIGetNumberOfSources()).compactMap { MIDISource.lookup(MIDIGetSource($0)) }
    }

    func connect(_ input: MIDISource) throws {
        disconnect()
        let target = MIDIInbox()
        let registration = target.publish()
        token = registration
        let status = MIDIInputPortCreateWithProtocol(client, "Focus Dial" as CFString, ._1_0, &port) {
            @Sendable events, _ in
            MIDIInbox.lookup(registration)?.receive(events, now: ProcessInfo.processInfo.systemUptime)
        }
        let result = status == noErr ? MIDIPortConnectSource(port, input.id, nil) : status
        guard result == noErr else {
            disconnect()
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(result))
        }
        source = input
        inbox = target
    }

    func disconnect() {
        if let token { MIDIInbox.retire(token); self.token = nil }
        if port != 0 {
            if let source { MIDIPortDisconnectSource(port, source.id) }
            MIDIPortDispose(port)
        }
        port = 0
        source = nil
        inbox = MIDIInbox()
    }

    func close() {
        disconnect()
        if client != 0 { MIDIClientDispose(client); client = 0 }
    }
}
