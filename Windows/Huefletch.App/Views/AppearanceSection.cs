using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Media;
using Huefletch.App.Design;
using Huefletch.App.Design.Controls;

namespace Huefletch.App.Views;

internal static class AppearanceSection
{
    public static FrameworkElement Build(AppController controller)
    {
        var settings = controller.Settings;
        bool teal = Theme.Current == AppTheme.Miami;
        var style = SynthControls.Segmented([AppTheme.Galerist, AppTheme.Miami], Theme.Current,
            value => value == AppTheme.Miami ? "Miami" : "Windows", value =>
            {
                settings.Theme = value;
                controller.SaveSettings();
                Theme.Apply(value, settings.ThemeAppearance);
            }, name: "Style");
        var appearance = SynthControls.Segmented([ThemeAppearance.System, ThemeAppearance.Light, ThemeAppearance.Dark],
            teal ? ThemeAppearance.Dark : Theme.Appearance, value => value == ThemeAppearance.System ? "Use system" : value.ToString(), value =>
            {
                settings.ThemeAppearance = value;
                controller.SaveSettings();
                Theme.Apply(settings.Theme, value);
            }, isEnabled: !teal, name: "App theme");
        return Surfaces.SettingsSection("Appearance", Icons.Palette, null,
            Surfaces.SettingRow("Style", "Use your Windows accent color or choose Miami for a teal accent in dark mode.", style),
            Surfaces.SettingRow("App theme", teal ? "Choose Windows above to change the app theme." :
                "Use the same light or dark theme as Windows, or choose one for Huefletch.", appearance));
    }
}
