using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using Microsoft.Win32;

namespace Huefletch.App.Design;

// Persisted values. Galerist is now Windows, Miami is the teal dark variant.
internal enum AppTheme
{
    Galerist,
    Miami,
}

/// <summary>Light or dark, for themes that have both (Galerist). Miami is always dark.</summary>
internal enum ThemeAppearance
{
    /// <summary>"Like Windows": the apps light/dark choice in Windows settings.</summary>
    System,
    Light,
    Dark,
}

internal static partial class Theme
{
    public static AppTheme Current { get; private set; } = AppTheme.Galerist;

    public static ThemeAppearance Appearance { get; private set; } = ThemeAppearance.System;

    // Both saved styles use the same Fluent geometry.
    public static bool IsFlat => true;

    /// <summary>Whether the theme in effect is dark (always in Miami).</summary>
    public static bool IsDark => Current == AppTheme.Miami || Appearance switch
    {
        ThemeAppearance.Light => false,
        ThemeAppearance.Dark => true,
        _ => SystemUsesDarkApps(),
    };

    public static ThemePalette Palette { get; private set; } = ThemePalette.Resolve(false, false);

    // A consistent backdrop for exposure and color judgments over a photo.
    public static ThemePalette HudPalette { get; private set; } = ThemePalette.GaleristDark;

    /// <summary>Raised on the UI thread after the theme or the light/dark choice changed.</summary>
    public static event Action? Changed;

    /// <summary>4 px grid (the Mac's Synth.Space).</summary>
    public static class Space
    {
        public const double XS = 4, S = 8, M = 12, L = 16, XL = 20, XXL = 24;
    }

    /// <summary>The Value HUD's entrance and exit (the Mac's Synth.Motion).</summary>
    public static readonly TimeSpan OverlayIn = TimeSpan.FromMilliseconds(120);
    public static readonly TimeSpan OverlayOut = TimeSpan.FromMilliseconds(250);

    public static FontFamily DisplayFont { get; } = new("Segoe UI Variable Display, Segoe UI");
    public static FontFamily TextFont { get; } = new("Segoe UI Variable Text, Segoe UI");
    public static FontFamily MonoFont { get; } = new("Cascadia Mono, Consolas");

    private static bool listensToSystem;

    /// <summary>Puts a theme into effect: resources, then <see cref="Changed"/> (unless <paramref name="notify"/> is false).</summary>
    public static void Apply(AppTheme theme, ThemeAppearance appearance, bool notify = true)
    {
        Current = theme;
        Appearance = appearance;
        if (!listensToSystem)
        {
            listensToSystem = true;
            SystemEvents.UserPreferenceChanged += OnSystemPreferenceChanged;
        }
        Palette = ThemePalette.Resolve(IsDark, theme == AppTheme.Miami);
        HudPalette = ThemePalette.Resolve(true, theme == AppTheme.Miami);
        // Use the built-in WPF Fluent templates for standard controls and dialogs.
#pragma warning disable WPF0001
        if (Application.Current is { } app)
            app.ThemeMode = IsDark ? ThemeMode.Dark : ThemeMode.Light;
#pragma warning restore WPF0001
        WriteResources(Application.Current?.Resources);
        if (Application.Current is { } application)
            foreach (Window window in application.Windows) ApplyTitleBar(window);
        if (notify) Changed?.Invoke();
    }

    /// <summary>The brush of a token for code-built UI, e.g. <c>Theme.Brush(nameof(ThemePalette.Teal))</c>.</summary>
    public static SolidColorBrush Brush(string token) => Frozen(ColorOf(token));

    public static Color ColorOf(string token) =>
        typeof(ThemePalette).GetProperty(token)?.GetValue(Palette) is uint hex
            ? FromHex(hex)
            : throw new ArgumentException($"Unknown theme token {token}", nameof(token));

    public static Color FromHex(uint hex, byte alpha = 0xFF) =>
        Color.FromArgb(alpha, (byte)(hex >> 16), (byte)(hex >> 8), (byte)hex);

    public static string TitleText(string text) => text;

    /// <summary>Writes every token into <paramref name="resources"/> (the application's, or a render's own).</summary>
    public static void WriteResources(ResourceDictionary? resources)
    {
        if (resources is null) return;
        foreach (var property in typeof(ThemePalette).GetProperties())
        {
            if (property.GetValue(Palette) is not uint hex) continue;
            var color = FromHex(hex);
            resources[$"Synth.{property.Name}"] = Frozen(color);
            resources[$"Synth.{property.Name}.Color"] = color;
        }
        resources["Synth.Font.Display"] = DisplayFont;
        resources["Synth.Font.Text"] = TextFont;
        resources["Synth.Font.Mono"] = MonoFont;
        resources["Synth.Radius.Control"] = new CornerRadius(4);
        resources["Synth.Radius.Row"] = new CornerRadius(4);
        resources["Synth.Radius.Container"] = new CornerRadius(8);
        resources["Synth.IsFlat"] = IsFlat;
        resources["Synth.ToolTip.Background"] = Frozen(ColorOf(nameof(ThemePalette.Panel)));
        resources["Synth.ToolTip.Border"] = Frozen(ColorOf(nameof(ThemePalette.Outline)));
        resources["Synth.ToolTip.Glow"] = null;
        resources["Synth.ToolTip.Margin"] = new Thickness(0);
    }

    /// <summary>A dark or light title bar to match the theme. Call once the window has a handle (SourceInitialized).</summary>
    public static void ApplyTitleBar(Window window)
    {
        var handle = new WindowInteropHelper(window).Handle;
        if (handle == 0) return;
        var dark = IsDark ? 1 : 0;
        // DWMWA_USE_IMMERSIVE_DARK_MODE (Windows 10 2004 and later); ignored where unsupported.
        _ = DwmSetWindowAttribute(handle, 20, ref dark, sizeof(int));
    }

    private static SolidColorBrush Frozen(Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }

    /// <summary>Windows' "Choose your default app mode": AppsUseLightTheme = 0 means dark.</summary>
    private static bool SystemUsesDarkApps()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
            return key?.GetValue("AppsUseLightTheme") is int light && light == 0;
        }
        catch (Exception error) when (error is System.Security.SecurityException or UnauthorizedAccessException or IOException)
        {
            return false;
        }
    }

    private static void OnSystemPreferenceChanged(object? sender, UserPreferenceChangedEventArgs e)
    {
        if (e.Category is not (UserPreferenceCategory.General or UserPreferenceCategory.Color or UserPreferenceCategory.Accessibility or UserPreferenceCategory.VisualStyle)) return;
        Application.Current?.Dispatcher.BeginInvoke(() => Apply(Current, Appearance));
    }

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmSetWindowAttribute(nint window, int attribute, ref int value, int size);
}
