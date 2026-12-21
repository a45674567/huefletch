using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Huefletch.App.Design.Controls;

/// <summary>A key box's state.</summary>
internal enum KeyCapState
{
    Assigned,
    Empty,
    Recording,
    Conflict,
}

/// <summary>A shortcut recording slot with explicit empty, active and conflict states.</summary>
internal static class KeyCap
{
    public static FrameworkElement Create(string text, KeyCapState state = KeyCapState.Assigned, double minWidth = 36)
    {
        var foreground = state switch
        {
            KeyCapState.Assigned => Ink.Teal,
            KeyCapState.Conflict => Ink.Ice,
            KeyCapState.Empty => Ink.Steel,
            _ => Ink.OnMagenta,
        };
        var border = state switch
        {
            KeyCapState.Assigned => Ink.Teal,
            KeyCapState.Empty => Ink.Outline,
            KeyCapState.Recording => Ink.Magenta,
            _ => Ink.Amber,
        };
        var row = Layout.HStack(5);
        if (state == KeyCapState.Conflict) row.Children.Add(SynthText.Icon(Icons.Warning, 9, Ink.Amber));
        if (state == KeyCapState.Recording)
            row.Children.Add(new Ellipse { Width = 6, Height = 6, Fill = Ink.OnMagenta, VerticalAlignment = VerticalAlignment.Center });
        row.Children.Add(Label(state == KeyCapState.Empty ? "+" : text,
            state == KeyCapState.Recording ? 11 : state == KeyCapState.Empty ? 14 : 13,
            state == KeyCapState.Empty ? FontWeights.Normal : FontWeights.Medium,
            state == KeyCapState.Recording ? 1 : 0, foreground));
        row.HorizontalAlignment = HorizontalAlignment.Center;
        return new Border
        {
            MinWidth = minWidth,
            MinHeight = 28,
            CornerRadius = new CornerRadius(4),
            Padding = new Thickness(8, 0, 8, 0),
            Background = state == KeyCapState.Recording ? Ink.Magenta : state == KeyCapState.Empty ? Ink.PanelRaised : Ink.Tint,
            BorderBrush = border,
            BorderThickness = new Thickness(1),
            Child = row,
            SnapsToDevicePixels = true,
        };
    }

    private static SpacedText Label(string text, double size, FontWeight weight, double tracking, Brush color) => new()
    {
        Text = text,
        FontFamily = Theme.MonoFont,
        FontSize = size,
        FontWeight = weight,
        Tracking = tracking,
        Foreground = color,
        MinimumScale = 0.7,
        VerticalAlignment = VerticalAlignment.Center,
    };
}
