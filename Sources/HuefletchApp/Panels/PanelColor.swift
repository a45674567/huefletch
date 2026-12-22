import Foundation

enum MixerChannel: String, Codable, CaseIterable {
    case red = "Red", orange = "Orange", yellow = "Yellow", green = "Green"
    case aqua = "Aqua", blue = "Blue", purple = "Purple", magenta = "Magenta"

    var controls: [String] {
        ["Hue", "Saturation", "Luminance"].map { $0 + "Adjustment" + rawValue }
    }

    var degrees: Double {
        switch self {
        case .red: 0
        case .orange: 30
        case .yellow: 55
        case .green: 125
        case .aqua: 180
        case .blue: 218
        case .purple: 273
        case .magenta: 320
        }
    }
}

enum GradeRange: String, Codable, CaseIterable {
    case shadows = "Shadows", midtones = "Midtones", highlights = "Highlights", global = "Global"

    var controls: [String] {
        switch self {
        case .shadows: ["SplitToningShadowHue", "SplitToningShadowSaturation", "ColorGradeShadowLum"]
        case .midtones: ["ColorGradeMidtoneHue", "ColorGradeMidtoneSat", "ColorGradeMidtoneLum"]
        case .highlights: ["SplitToningHighlightHue", "SplitToningHighlightSaturation", "ColorGradeHighlightLum"]
        case .global: ["ColorGradeGlobalHue", "ColorGradeGlobalSat", "ColorGradeGlobalLum"]
        }
    }
}

struct GradePoint {
    let hue: Double
    let saturation: Double

    // Normalized coordinates. Zero degrees is at the right, positive angles turn up.
    static func read(x: Double, y: Double, previousHue: Double) -> Self? {
        guard x.isFinite, y.isFinite, previousHue.isFinite else { return nil }
        let radius = hypot(x, y)
        let angle = (atan2(-y, x) * 180 / .pi + 360).rounded().truncatingRemainder(dividingBy: 360)
        return Self(hue: radius < 0.01 ? previousHue : angle, saturation: (min(1, radius) * 100).rounded())
    }

    var x: Double { cos(hue * .pi / 180) * saturation / 100 }
    var y: Double { -sin(hue * .pi / 180) * saturation / 100 }
}

/// Optional panel-only wheel scaling. Accelerate a sustained run, never the
/// first two ticks after a pause, reversal or modifier change.
struct PanelScrollSpeed {
    private var previous: TimeInterval?
    private var positive = false
    private var streak = 0

    mutating func scale(_ steps: Int, at time: TimeInterval, enabled: Bool, shift: Bool) -> Int {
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
