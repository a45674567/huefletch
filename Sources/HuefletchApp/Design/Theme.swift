import os
import AppKit
import SwiftUI

/// Shared roles for the app, nonactivating panels and HUD. Resolve AppKit colors
/// at display time so appearance, contrast and the user's accent stay live.
enum Synth {
    private static let selection = OSAllocatedUnfairLock(initialState: AppTheme.galerist)
    static var theme: AppTheme {
        get { selection.withLock { $0 } }
        set { selection.withLock { $0 = newValue } }
    }
    static var abyss: Color { Color(nsColor: .windowBackgroundColor) }
    static var panel: Color { Color(nsColor: .controlBackgroundColor) }
    static var panelRaised: Color { Color(nsColor: .unemphasizedSelectedContentBackgroundColor).opacity(0.44) }
    static var chrome: Color { abyss }
    static var gridLine: Color { Color(nsColor: .separatorColor) }
    static var outline: Color { Color(nsColor: .separatorColor) }
    static var teal: Color { theme == .miami ? Color(nsColor: .systemTeal) : Color(nsColor: .controlAccentColor) }
    static var tealLight: Color { Color(nsColor: .linkColor) }
    static var magenta: Color { teal }
    static var magentaLight: Color { tealLight }
    static var onMagenta: Color { Color(nsColor: .alternateSelectedControlTextColor) }
    static var amber: Color { Color(nsColor: .systemOrange) }
    static var ice: Color { Color(nsColor: .labelColor) }
    static var body: Color { ice }
    static var steel: Color { Color(nsColor: .secondaryLabelColor) }
    static var disabled: Color { Color(nsColor: .disabledControlTextColor) }
    static var error: Color { Color(nsColor: .systemRed) }
    static var success: Color { Color(nsColor: .systemGreen) }
    static var live: Color { teal }
    static var onTeal: Color { onMagenta }
    static var tint: Color { Color(nsColor: .systemPurple).opacity(0.13) }

    enum Space {
        static let xs: CGFloat = 4, s: CGFloat = 8, m: CGFloat = 12
        static let l: CGFloat = 16, xl: CGFloat = 20, xxl: CGFloat = 24
    }

    enum Radius {
        static let control: CGFloat = 7, row: CGFloat = 6, container: CGFloat = 12
    }

    enum Motion {
        static let overlayIn: TimeInterval = 0.12
        static let overlayOut: TimeInterval = 0.25
        static let quick: Animation = .easeOut(duration: 0.12)
    }
}

/// The available looks.
enum AppTheme: String, CaseIterable, Identifiable, Sendable {
    case galerist
    case miami

    var id: String { rawValue }
    var title: String {
        switch self {
        case .galerist: "Mac"
        case .miami: "Miami"
        }
    }
}

/// Light or dark, for themes that have both (Galerist). Miami is always dark.
enum ThemeAppearance: String, CaseIterable, Sendable {
    case system
    case light
    case dark

    var title: String {
        switch self {
        case .system: "Automatic"
        case .light: "Light"
        case .dark: "Dark"
        }
    }
}

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(
            .sRGB,
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255,
            opacity: opacity
        )
    }
}

extension NSColor {
    convenience init(hex: UInt32) {
        self.init(
            srgbRed: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }
}

enum SynthFont {
    enum Role { case display, text, mono }

    static func font(_ role: Role, size: CGFloat, weight: Font.Weight = .regular) -> Font {
        .system(size: max(10, size), weight: weight, design: role == .mono ? .monospaced : .default)
    }

    static func nsFont(_ role: Role, size: CGFloat, weight: Font.Weight = .regular) -> NSFont {
        if role == .mono { return .monospacedSystemFont(ofSize: max(10, size), weight: weight.nsWeight) }
        return .systemFont(ofSize: max(10, size), weight: weight.nsWeight)
    }
}

extension Font.Weight {
    var nsWeight: NSFont.Weight {
        switch self {
        case .ultraLight: .ultraLight
        case .thin: .thin
        case .light: .light
        case .medium: .medium
        case .semibold: .semibold
        case .bold: .bold
        case .heavy: .heavy
        case .black: .black
        default: .regular
        }
    }
}

extension View {
    func synthTitle(_ size: CGFloat = 22) -> some View {
        font(.system(size: size, weight: .semibold)).foregroundStyle(.primary)
    }

    func synthLabel(_ size: CGFloat = 11, color: Color = Synth.steel) -> some View {
        font(.system(size: max(size, 11), weight: .medium)).foregroundStyle(color)
    }

    func synthBody(_ size: CGFloat = 13, weight: Font.Weight = .regular, color: Color = Synth.body) -> some View {
        font(.system(size: max(11, size), weight: weight)).foregroundStyle(color)
    }
}

extension Notification.Name {
    /// Posted on the main thread after `Synth.theme` (or the Galerist light/dark
    /// choice) changes, so windows and floating panels can redraw.
    static let synthThemeDidChange = Notification.Name("org.huefletch.theme-did-change")
}
