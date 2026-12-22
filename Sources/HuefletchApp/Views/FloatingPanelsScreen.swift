import SwiftUI
import HuefletchCore

/// The panels that float over Lightroom: Basic, Value HUD, Palette and Key
/// Reference. Each section view brings its own rows.
struct FloatingPanelsScreen: View {
    let store: CommandStore
    @AppStorage("org.huefletch.panel-speed") private var fasterScroll = false

    var body: some View {
        VStack(alignment: .leading, spacing: Synth.Space.xl) {
            ScreenHeader(title: "Floating panels", readout: "above Lightroom · never take focus")
            SettingsSection(title: "Editing panel", systemImage: "slider.horizontal.3") {
                SettingRow(title: "Current layout", detail: "Choose a layout for each workspace. Use the arrow beside a control to detach it.") {
                    Button("Edit Layouts…") { FloatingPanels.shared.editLayouts(store) }
                    Button("Open Editing Panel") { FloatingPanels.shared.showBasic(store) }
                }
                SettingRow(title: "Panel profiles", detail: "Save or share layouts, radial menus and scroll speeds for all five workspaces.") {
                    Button("Manage Profiles…") { FloatingPanels.shared.showProfiles(store) }
                }
                SettingRow(title: "Accelerate scrolling", detail: "Quick turns on a panel slider increase its step. Reverse direction or hold Shift for fixed steps.") {
                    Toggle("Accelerate scrolling", isOn: $fasterScroll).labelsHidden().toggleStyle(.switch)
                }
                SettingRow(title: "Follow Lightroom", detail: "Switch controls when the module or tool changes. Link the selection again before adjusting sliders.") {
                    Toggle("Follow Lightroom", isOn: Binding(get: { store.layouts.follows }, set: {
                        store.layouts.pin($0 ? nil : store.layouts.workspace)
                    })).labelsHidden().toggleStyle(.switch)
                }
            }
            SettingsSection(title: "Workspace controls", systemImage: "circle.grid.2x2") {
                SettingRow(title: "Focus Dial", detail: "Use a keyboard or programmable dial to step through linked sliders and adjust the selected value.") {
                    Button("Assign Keys…") { FloatingPanels.shared.editRadial(store, dial: true) }
                }
                SettingRow(title: "MIDI controller", detail: "Learn a relative encoder and buttons for the Focus Dial. Test both directions before enabling live input.") {
                    if store.midi.live { Button("Stop Input") { store.midi.stopLive() } }
                    Button("Set Up MIDI…") { FloatingPanels.shared.showMIDI(store) }
                }
                SettingRow(title: "Radial menu", detail: "Choose eight actions and optional keys for each Lightroom tool. Open the menu with ⌥⌘R in Huefletch.") {
                    Button("Customize…") { FloatingPanels.shared.editRadial(store) }
                    Button("Open Menu") { store.toggleRadial() }.disabled(store.radialWorkspace == nil)
                }
            }
            HUDScreen(store: store)
            KeysPaletteScreen(store: store)
            KeyReferenceScreen(store: store)
        }
    }
}
