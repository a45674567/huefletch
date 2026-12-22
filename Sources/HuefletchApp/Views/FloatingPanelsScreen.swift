import SwiftUI
import HuefletchCore

/// The panels that float over Lightroom: Basic, Value HUD, Palette and Key
/// Reference. Each section view brings its own rows.
struct FloatingPanelsScreen: View {
    let store: CommandStore

    var body: some View {
        VStack(alignment: .leading, spacing: Synth.Space.xl) {
            ScreenHeader(title: "Floating panels", readout: "above Lightroom · never take focus")
            SettingsSection(title: "Basic", systemImage: "slider.horizontal.3") {
                SettingRow(title: "Floating adjustments", detail: "Link one photo in Develop to adjust exposure, contrast, highlights and shadows. Drag the title bar to move the panel.") {
                    Button("Open Basic Panel") { FloatingPanels.shared.showBasic(store) }
                }
            }
            HUDScreen(store: store)
            KeysPaletteScreen(store: store)
            KeyReferenceScreen(store: store)
        }
    }
}
