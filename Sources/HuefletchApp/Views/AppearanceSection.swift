import SwiftUI

/// Keep the original defaults keys so upgrades preserve the selected appearance.
struct AppearanceSection: View {
    let preferences: AppPreferences

    var body: some View {
        SettingsSection(title: "Appearance", systemImage: "circle.lefthalf.filled") {
            SettingRow(title: "Style", detail: "Mac uses the system accent. Miami uses teal in dark mode.") {
                Picker("Style", selection: Binding(get: { preferences.theme }, set: { preferences.theme = $0 })) {
                    ForEach(AppTheme.allCases) { Text($0.title).tag($0) }
                }
                .labelsHidden().frame(width: 150)
            }
            SettingRow(title: "Appearance", detail: "Automatic follows the appearance of your Mac.") {
                Picker("Appearance", selection: Binding(
                    get: { preferences.theme == .miami ? ThemeAppearance.dark : preferences.themeAppearance },
                    set: { preferences.themeAppearance = $0 }
                )) {
                    ForEach(ThemeAppearance.allCases, id: \.self) { Text($0.title).tag($0) }
                }
                .labelsHidden().pickerStyle(.segmented).fixedSize()
                .disabled(preferences.theme == .miami)
            }
        }
    }
}
