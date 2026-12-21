using System.Windows;
using System.Windows.Media;

namespace Huefletch.App.Design;

/// <summary>Windows semantic colors. Legacy names preserve existing XAML resource keys.</summary>
internal sealed record ThemePalette(
    uint Abyss, uint Night, uint Dusk, uint Panel, uint PanelRaised, uint GridLine, uint Outline,
    uint Teal, uint TealLight, uint Magenta, uint MagentaLight, uint OnMagenta, uint Amber,
    uint Ice, uint Body, uint Steel, uint Disabled, uint Error, uint Success, uint Live,
    uint Chrome, uint OnTeal, uint Tint)
{
    private static uint RGB(Color c) => ((uint)c.R << 16) | ((uint)c.G << 8) | c.B;

    // Preserve the user's hue while keeping accent text legible on every surface.
    private static uint Accent(bool dark, bool teal)
    {
        Color c = teal ? Color.FromRgb(0x57, 0xDC, 0xD0)
                       : dark ? SystemColors.AccentColorLight2 : SystemColors.AccentColorDark1;
        static double Linear(byte channel) => channel <= 10 ? channel / 3294.6 : Math.Pow((channel / 255d + .055) / 1.055, 2.4);
        static double Light(Color c) => .2126 * Linear(c.R) + .7152 * Linear(c.G) + .0722 * Linear(c.B);
        byte Shift(byte channel) => (byte)(dark ? 255 - (255 - channel) * .88 : channel * .88);
        while (dark ? Light(c) < .46 : Light(c) > .128)
            c = Color.FromRgb(Shift(c.R), Shift(c.G), Shift(c.B));
        return RGB(c);
    }

    public static ThemePalette Resolve(bool dark, bool teal)
    {
        if (SystemParameters.HighContrast)
        {
            var page = RGB(SystemColors.WindowColor);
            var text = RGB(SystemColors.WindowTextColor);
            var active = RGB(SystemColors.HighlightColor);
            var onActive = RGB(SystemColors.HighlightTextColor);
            return new(page, page, page, page, page, text, text, active, text, active, text, onActive,
                text, text, text, text, RGB(SystemColors.GrayTextColor), text, text, text, page, onActive, page);
        }
        var accent = Accent(dark, teal);
        var onAccent = dark ? 0x101010u : 0xFFFFFFu;
        var canvas = dark ? 0x202020u : 0xF3F3F3u;
        var panel = dark ? 0x2D2D2Du : 0xFFFFFFu;
        var ink = dark ? 0xFFFFFFu : 0x1A1A1Au;
        var tint = Color.Multiply(Theme.FromHex(accent), .10f) + Color.Multiply(Theme.FromHex(panel), .90f);
        return new(Abyss: canvas, Night: canvas, Dusk: canvas, Panel: panel,
            PanelRaised: dark ? 0x383838u : 0xF8F8F8u,
            GridLine: dark ? 0x414141u : 0xE5E5E5u, Outline: dark ? 0x595959u : 0xCFCFCFu,
            Teal: accent, TealLight: accent, Magenta: accent, MagentaLight: accent, OnMagenta: onAccent,
            Amber: dark ? 0xFCE100u : 0x895A00u, Ice: ink, Body: ink,
            Steel: dark ? 0xCECECEu : 0x595959u, Disabled: dark ? 0x999999u : 0x777777u,
            Error: dark ? 0xFF9999u : 0xC42B1Cu, Success: dark ? 0x6CCB5Fu : 0x0F7B0Fu,
            Live: accent, Chrome: canvas, OnTeal: onAccent, Tint: RGB(tint));
    }

    public static ThemePalette GaleristDark => Resolve(true, false);
}
