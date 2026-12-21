import Foundation
import QuartzCore
import SwiftUI
import Testing
import HuefletchCore
@testable import HuefletchApp

@MainActor
struct ConcurrencyTests {
    @Test(.timeLimit(.minutes(1)))
    func backgroundNotificationsAreOrderedAndCancelable() async {
        let center = NotificationCenter()
        let name = Notification.Name("test.change")
        let (stream, signal) = AsyncStream.makeStream(of: Int.self)
        var received = 0
        var token: MainObservation? = MainObservation(name, center: center) {
            MainActor.preconditionIsolated()
            received += 1
            signal.yield(received)
        }
        await Task.detached {
            for _ in 0..<20 { center.post(name: name, object: nil) }
        }.value
        var iterator = stream.makeAsyncIterator()
        for index in 1...20 {
            let event = await iterator.next()
            #expect(event == index)
        }
        #expect(token != nil)
        center.post(name: name, object: nil)
        token = nil
        center.post(name: name, object: nil)
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async { continuation.resume() }
        }
        signal.finish()
        #expect(received == 20)
    }

    @Test func cancelledGesturesAndMacrosDoNotSend() async throws {
        var sends = 0
        let dispatcher = IntentDispatcher(hooks: .init(
            send: { _ in sends += 1; return sends }, updateRateHz: { 30 },
            notice: { _ in }, openPalette: {}, closePalette: {}, toggleKeyReference: {}, log: { _ in }))
        let step = MacroStep(action: .command(name: "autoTone", argument: nil), delay: 0.05)
        let key = ParameterKey(scope: .develop, id: "Exposure")
        dispatcher.handle([.action(.macro([step, step])), .adjust(key, delta: 0.1)])
        dispatcher.cancelPending()
        try await Task.sleep(for: .milliseconds(120))
        #expect(sends == 0)
        dispatcher.handle([.reset(key)])
        #expect(sends == 1)
    }

    @Test func delayedEditFollowsMovedStepAndIgnoresRemovedStep() {
        let first = ActionDraft.StepDraft(action: ActionDraft())
        let second = ActionDraft.StepDraft(action: ActionDraft())
        var values = [first, second]
        let binding = Binding(get: { values }, set: { values = $0 }).step(second)
        values.swapAt(0, 1)
        binding.wrappedValue.delay = 2
        #expect(values.first?.delay == 2)
        values.removeFirst()
        binding.wrappedValue.delay = 3
        #expect(values == [first])
        #expect(binding.wrappedValue == second)
    }

    @Test func invalidStoredPreferencesCannotOverflowTimersOrLabels() throws {
        let suite = "org.huefletch.test." + UUID().uuidString
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        defaults.set(Double.greatestFiniteMagnitude, forKey: "org.huefletch.quit-delay-seconds")
        defaults.set(-Double.greatestFiniteMagnitude, forKey: "org.huefletch.update-rate-hz")
        let preferences = AppPreferences(defaults: defaults)
        #expect(preferences.quitDelaySeconds == 3)
        #expect(preferences.updateRateHz == IntentCoalescer.defaultRate)
    }

    @Test func staleAnimationCannotRemoveNewHUDMask() async {
        let layer = CALayer(), old = CALayer(), current = CALayer()
        layer.mask = old
        let finish = ValueHUD.wipeCompletion(layer: layer, mask: old)
        layer.mask = current
        await Task.detached { finish() }.value
        await withCheckedContinuation { done in DispatchQueue.main.async { done.resume() } }
        #expect(layer.mask === current)
        let finishCurrent = ValueHUD.wipeCompletion(layer: layer, mask: current)
        await Task.detached { finishCurrent() }.value
        await withCheckedContinuation { done in DispatchQueue.main.async { done.resume() } }
        #expect(layer.mask == nil)
    }

    @Test func extremeSliderRangesStayFinite() throws {
        let huge = Double.greatestFiniteMagnitude
        #expect(OverlayContent.Bar(value: 0, minimum: -huge, maximum: huge) == nil)
        for unit in ["EV", "K", "pt"] {
            for (low, high) in [(0.0, huge), (1e100, Double(1e100).nextUp), (0.0, Double.leastNonzeroMagnitude)] {
                let bar = try #require(OverlayContent.Bar(value: high, minimum: low, maximum: high, unit: unit))
                #expect(bar.fraction.isFinite)
                #expect(bar.ticks.allSatisfy { $0.fraction.isFinite })
            }
        }
        let exposure = try #require(OverlayContent.Bar(value: 0, minimum: -5, maximum: 5, unit: "EV"))
        #expect(exposure.fraction == 0.5)
        #expect(exposure.ticks.count == 21)
    }
}
