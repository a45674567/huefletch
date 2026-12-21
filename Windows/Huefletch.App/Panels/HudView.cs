using System.Globalization;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;
using Huefletch.App.Design;
using Huefletch.App.Services;
using Huefletch.Core;

namespace Huefletch.App.Panels;

/// <summary>What the sample does while it is being placed (the Mac's OverlayView.Placing).</summary>
/// <param name="OnDragStart">The read-out was pressed: start following the pointer.</param>
/// <param name="OnDone">The caption's Done button.</param>
internal sealed record HudPlacingHandlers(Action<UIElement> OnDragStart, Action OnDone);

/// <summary>Ruler and compact HUDs with a stable dark photo backdrop.</summary>
internal static class HudView
{
    /// <summary>Height of the strip with the Done button under a sample being placed.</summary>
    public const double PlacingCaptionHeight = 42;

    public static double ReadoutWidth(OverlaySettings.HudStyle style) => style == OverlaySettings.HudStyle.Compact ? 240 : 290;

    /// <summary>The whole HUD: the read-out in its glow margin, and the caption while it is placed.</summary>
    public static FrameworkElement Build(HudReadout content, OverlaySettings.HudStyle style, double backgroundOpacity,
        HudPlacingHandlers? placing = null)
    {
        var opacity = Math.Max(backgroundOpacity, 0.15);
        var readout = style == OverlaySettings.HudStyle.Compact ? FlatCompact(content, opacity) : FlatRuler(content, opacity);
        // Preserve saved placement coordinates across upgrades.
        var padded = new Grid { Margin = new Thickness(HudPlacement.GlowMargin) };
        padded.Children.Add(readout);
        var area = new Grid();
        area.Children.Add(padded);
        var stack = new StackPanel { HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
        stack.Children.Add(area);
        if (placing is not null)
        {
            area.Children.Add(new Rectangle
            {
                Stroke = PanelLook.Brush(Theme.HudPalette.Magenta),
                StrokeThickness = 1.5,
                StrokeDashArray = [5 / 1.5, 4 / 1.5],
                RadiusX = PanelLook.ContainerRadius,
                RadiusY = PanelLook.ContainerRadius,
                Margin = new Thickness(7),
                IsHitTestVisible = false,
            });
            // The drag area: the whole padded read-out follows the pointer.
            var drag = new Border { Background = Brushes.Transparent, Cursor = System.Windows.Input.Cursors.SizeAll };
            AutomationProperties.SetName(drag, "Sample HUD: drag it where you want the HUD");
            drag.MouseLeftButtonDown += (_, e) =>
            {
                e.Handled = true;
                placing.OnDragStart(drag);
            };
            area.Children.Add(drag);
            var caption = PlacingCaption(ReadoutWidth(style), placing.OnDone);
            caption.Height = PlacingCaptionHeight - 10;
            caption.Margin = new Thickness(0, 0, 0, 10);
            caption.HorizontalAlignment = HorizontalAlignment.Center;
            stack.Children.Add(caption);
        }
        return stack;
    }

    // Colours -------------------------------------------------------------------

    private static uint FlatNameColor(HudReadout content) =>
        content.Accent == HudAccent.Error ? Theme.HudPalette.Error : Theme.HudPalette.Ice;

    private static string? NoticeSymbol(HudReadout content) => content.NoticeIcon switch
    {
        HudNoticeIcon.Info => "info.circle",
        HudNoticeIcon.Checkmark => "checkmark",
        HudNoticeIcon.Cross => "xmark",
        _ => null,
    };

    private static Grid RangeRow((string Low, string High) range, double size, Thickness margin)
    {
        var row = new Grid { Margin = margin };
        var steel = PanelLook.Brush(Theme.HudPalette.Steel);
        row.Children.Add(PanelLook.Mono(range.Low, size, FontWeights.Medium, steel));
        var high = PanelLook.Mono(range.High, size, FontWeights.Medium, steel);
        high.HorizontalAlignment = HorizontalAlignment.Right;
        row.Children.Add(high);
        return row;
    }

    /// <summary>
    /// Scale marks (the Mac's ScaleMarks, and ThinBar for Compact): small
    /// ticks, big ticks with numbers, a bright zero, a glowing cursor; Compact
    /// adds a slim track filled from zero to the value.
    /// </summary>
    private static FrameworkElement FlatFrame(HudReadout content, double opacity, FrameworkElement body, double width)
    {
        var grid = new Grid { Width = width, SnapsToDevicePixels = true };
        grid.Children.Add(new Border { CornerRadius = new CornerRadius(8), Background = PanelLook.Brush(Theme.HudPalette.Abyss, SystemParameters.HighContrast ? 1 : opacity) });
        grid.Children.Add(body);
        grid.Children.Add(new Border
        {
            CornerRadius = new CornerRadius(8),
            BorderBrush = PanelLook.Brush(content.Accent == HudAccent.Error ? Theme.HudPalette.Error : Theme.HudPalette.Outline),
            BorderThickness = new Thickness(1),
            IsHitTestVisible = false,
        });
        return grid;
    }

    /// <summary>The value uses tabular figures to avoid shifting during adjustments.</summary>
    private static BaselineRow FlatValue(string value, string? unit, double size)
    {
        var row = new BaselineRow(new TrackedText(value, Theme.TextFont, size, FontWeights.SemiBold, PanelLook.Brush(Theme.HudPalette.Ice),
            -0.02 * size, tabular: true))
        {
            Spacing = size * 0.16,
        };
        if (!string.IsNullOrEmpty(unit)) row.Children.Add(PanelLook.Caps(unit, Math.Max(10, size * 0.3), PanelLook.Brush(Theme.HudPalette.Steel), tracking: 0.1));
        AutomationProperties.SetName(row, unit is null ? value : $"{value} {unit}");
        return row;
    }

    private static FrameworkElement FlatRuler(HudReadout content, double opacity)
    {
        const double width = 290, horizontal = 16;
        var body = new StackPanel { Margin = new Thickness(horizontal, 13, horizontal, 10) };
        var header = new Grid();
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var name = PanelLook.Brush(FlatNameColor(content));
        if (NoticeSymbol(content) is { } symbol)
        {
            var icon = PanelLook.Icon(symbol, 11, name);
            icon.Margin = new Thickness(0, 0, 8, 0);
            header.Children.Add(icon);
        }
        var title = PanelLook.Caps(content.DisplayTitle, 11, name, FontWeights.SemiBold);
        title.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(title, 1);
        header.Children.Add(title);
        if (content.KeyLabel is { } key)
        {
            var keyText = PanelLook.Caps($"[{key}] {content.StepLabel ?? ""}", 10, PanelLook.Brush(Theme.HudPalette.Steel));
            keyText.Margin = new Thickness(24, 0, 0, 0);
            keyText.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(keyText, 2);
            header.Children.Add(keyText);
        }
        body.Children.Add(header);
        if (content.ValueText is { } value)
        {
            var readout = FlatValue(value, content.Unit, 38);
            readout.Margin = new Thickness(0, 6, 0, 0);
            body.Children.Add(readout);
        }
        if (content.Detail is { } detail)
        {
            var text = PanelLook.Body(detail, 12, PanelLook.Brush(content.Accent == HudAccent.Error ? Theme.HudPalette.Error : Theme.HudPalette.Body),
                maxLines: 2);
            text.Margin = new Thickness(0, 6, 0, 0);
            body.Children.Add(text);
        }
        if (content.Bar is { } bar)
        {
            var scale = new FlatScale(bar, ruler: true) { Height = 32, Margin = new Thickness(0, 6 + 4, 0, 0) };
            body.Children.Add(scale);
            if (content.RangeText is { } range && !bar.HasLabels)
                body.Children.Add(RangeRow(range, 9, new Thickness(0, 6, 0, 0)));
        }
        return FlatFrame(content, opacity, body, width);
    }

    private static FrameworkElement FlatCompact(HudReadout content, double opacity)
    {
        const double width = 240, horizontal = 12;
        var body = new StackPanel { Margin = new Thickness(horizontal, 9, horizontal, 8) };
        var header = new BaselineRow(PanelLook.Caps(content.DisplayTitle, 10, PanelLook.Brush(FlatNameColor(content)), FontWeights.SemiBold))
        {
            Spacing = 10,
            MinimumGap = 28,
            TrailingFrom = 1,
        };
        if (content.ValueText is { } value)
            header.Children.Add(FlatValue(value, content.Unit, 20));
        else if (content.Detail is { } detail)
            header.Children.Add(PanelLook.BodyLine(detail, 12, PanelLook.Brush(Theme.HudPalette.Body)));
        body.Children.Add(header);
        if (content.Bar is { } bar)
            body.Children.Add(new FlatScale(bar, ruler: false) { Height = 20, Margin = new Thickness(0, 7, 0, 0) });
        return FlatFrame(content, opacity, body, width);
    }

    /// <summary>
    /// Both scale styles use the accent color for the live value. The ruler
    /// uses a needle and the compact scale fills from zero or the start.
    /// </summary>
    private sealed class FlatScale(HudBar bar, bool ruler) : FrameworkElement
    {
        private const double Inset = 10;

        private double ZeroHeight => ruler ? 13 : 7;
        private double MajorHeight => ruler ? 8 : 5;
        private double MinorHeight => ruler ? 4 : 3;
        private double LabelSize => ruler ? 9 : 8;
        /// <summary>Where the ticks start: under the hairline (ruler) or the track (compact).</summary>
        private double TickTop => ruler ? 1 : 3;

        protected override void OnRender(DrawingContext context)
        {
            var palette = Theme.HudPalette;
            var width = Math.Floor(ActualWidth - Inset * 2);
            double X(double fraction) => Inset + Round(fraction * width);
            var live = PanelLook.Brush(palette.Live);
            if (ruler)
            {
                context.DrawRectangle(PanelLook.Brush(palette.Steel, 0.3), null, new Rect(Inset, 0, width + 1, 1));
            }
            else
            {
                context.DrawRectangle(PanelLook.Brush(palette.Steel, 0.35), null, new Rect(Inset, 0, width + 1, 2));
                var origin = X(bar.Zero ?? 0);
                var end = X(bar.Fraction);
                context.DrawRectangle(live, null, new Rect(Math.Min(origin, end), 0, Math.Max(Math.Abs(end - origin), 2), 2));
            }
            var steel = PanelLook.Brush(palette.Steel);
            var disabled = PanelLook.Brush(palette.Disabled);
            foreach (var tick in bar.Ticks)
            {
                context.DrawRectangle(tick.IsMajor ? steel : disabled, null,
                    new Rect(X(tick.Fraction), TickTop, 1, tick.IsMajor ? MajorHeight : MinorHeight));
            }
            var ice = PanelLook.Brush(palette.Ice);
            if (bar.Zero is { } zero) context.DrawRectangle(ice, null, new Rect(X(zero), TickTop, 1, ZeroHeight));
            var dip = (float)VisualTreeHelper.GetDpi(this).PixelsPerDip;
            var typeface = new Typeface(Theme.MonoFont, FontStyles.Normal, FontWeights.Medium, FontStretches.Normal);
            foreach (var tick in bar.Ticks)
            {
                if (tick.Label is not { } label) continue;
                var text = new FormattedText(label, CultureInfo.InvariantCulture, FlowDirection.LeftToRight, typeface, LabelSize,
                    label == "0" ? ice : steel, dip);
                var centre = new Point(X(tick.Fraction) + 0.5, TickTop + ZeroHeight + 3 + LabelSize * 0.6);
                context.DrawText(text, new Point(centre.X - text.Width / 2, centre.Y - text.Height / 2));
            }
            if (ruler)
            {
                // The needle: what is live.
                var x = Math.Min(Math.Max(X(bar.Fraction) - 0.5, Inset - 0.5), Inset + width - 1.5);
                context.DrawRectangle(live, null, new Rect(x, 0, 2, ZeroHeight + 3));
            }
        }
    }

    // Placing -------------------------------------------------------------------

    /// <summary>Under the sample being placed: what to do, and the way out.</summary>
    private static FrameworkElement PlacingCaption(double width, Action onDone)
    {
        var palette = Theme.HudPalette;
        var row = new Grid { Margin = new Thickness(10, 0, 0, 0) };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var icon = PanelLook.Icon("arrow.up.and.down.and.arrow.left.and.right", 10, PanelLook.Brush(palette.MagentaLight));
        icon.Margin = new Thickness(0, 0, 8, 0);
        row.Children.Add(icon);
        var text = PanelLook.Label("Drag the HUD", 10, PanelLook.Brush(palette.Ice));
        text.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(text, 1);
        row.Children.Add(text);
        var done = PrimaryButton("Done", onDone);
        done.ToolTip = "Keeps the HUD where it is now";
        AutomationProperties.SetHelpText(done, "Keeps the HUD where it is now");
        Grid.SetColumn(done, 2);
        row.Children.Add(done);
        return new Border
        {
            Width = width,
            Background = PanelLook.Brush(palette.Abyss, 0.94),
            BorderBrush = PanelLook.Brush(palette.Magenta),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(PanelLook.ControlRadius),
            Child = row,
        };
    }

    /// <summary>The Mac's neonPrimary button: the main action, filled.</summary>
    private static PanelButton PrimaryButton(string title, Action action)
    {
        var palette = Theme.HudPalette;
        var label = new TrackedText(title, Theme.TextFont, 13, FontWeights.SemiBold, PanelLook.Brush(palette.OnMagenta), 0);
        label.VerticalAlignment = VerticalAlignment.Center;
        var face = new Border
        {
            Background = PanelLook.Brush(palette.Magenta),
            CornerRadius = new CornerRadius(PanelLook.ControlRadius),
            Padding = new Thickness(14, 0, 14, 0),
            MinHeight = 32,
            Child = label,
        };
        return new PanelButton(face, action, label: title) { VerticalAlignment = VerticalAlignment.Center };
    }

    /// <summary>Swift's <c>rounded()</c>: halves away from zero.</summary>
    private static double Round(double value) => Math.Round(value, MidpointRounding.AwayFromZero);
}
