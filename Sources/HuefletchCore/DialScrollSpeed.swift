import Foundation

/// Optional dial and panel wheel scaling. Accelerate a sustained run, never the
/// first two ticks after a pause, reversal or modifier change.
public struct DialScrollSpeed: Sendable {
    public init() {}
    private var previous: TimeInterval?
    private var positive = false
    private var streak = 0

    public mutating func scale(_ steps: Int, at time: TimeInterval, enabled: Bool, shift: Bool) -> Int {
        guard enabled, !shift, time.isFinite else { self = Self(); return steps }
        guard steps != 0 else { return 0 }
        if let previous, time > previous, time - previous <= 0.095, positive == (steps > 0) {
            streak = min(streak + 1, 6)
        } else { streak = 1 }
        positive = steps > 0
        previous = time
        let factor = streak >= 6 ? 3 : (streak >= 3 ? 2 : 1)
        return min(10, max(-10, min(10, max(-10, steps)) * factor))
    }
}
