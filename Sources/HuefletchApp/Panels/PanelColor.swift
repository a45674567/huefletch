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
