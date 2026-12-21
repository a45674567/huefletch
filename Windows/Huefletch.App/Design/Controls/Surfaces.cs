using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;

namespace Huefletch.App.Design.Controls;

/// <summary>
/// Panels, headers and settings rows (the Mac's NeonPanel, ScreenHeader,
/// SettingsSection, SettingRow, SettingText, SectionTitle, CollapsibleHeader).
/// </summary>
internal static class Surfaces
{
    /// <summary>Left and right inset of a row inside a panel (as in <see cref="SettingRow"/>).</summary>
    public static double RowInset => 16;

    /// <summary>A table or card: panel fill (translucent in Miami) with a 1 px grid-line outline.</summary>
    public static Border Panel(UIElement? content = null, double padding = 0) => new()
    {
        Background = Ink.Panel,
        BorderBrush = Ink.GridLine,
        BorderThickness = new Thickness(1),
        CornerRadius = new CornerRadius(8),
        Padding = new Thickness(padding),
        Child = content,
        SnapsToDevicePixels = true,
    };

    public static FrameworkElement ScreenHeader(string title, string? readout = null)
    {
        var heading = SynthText.Title(title, 28);
        AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level1);
        return Layout.HStack(12, heading, readout == null ? null : SynthText.Body(readout, 14, color: Ink.Steel));
    }

    public static FrameworkElement SectionTitle(string title, string? icon = null, double size = 14)
    {
        var text = SynthText.Body(title, size, FontWeights.SemiBold, Ink.Ice);
        return icon is null ? text : Layout.HStack(10, SynthText.Icon(icon, 16, Ink.Ice), text);
    }

    /// <summary>A titled group of settings rows inside a panel, with an optional footer.</summary>
    public static FrameworkElement SettingsSection(string title, string? icon, string? footer, params UIElement?[] rows)
    {
        var heading = SectionTitle(title, icon);
        AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level2);
        var content = Layout.VStack(0, rows);
        return Layout.VStack(10,
            heading,
            Panel(content),
            footer is null ? null : SynthText.Body(footer, 12, color: Ink.Steel));
    }

    /// <summary>A setting's title and description.</summary>
    public static FrameworkElement SettingText(string title, string? detail = null, bool isEnabled = true) =>
        Layout.VStack(3,
            SynthText.Body(title, 14, FontWeights.Normal, isEnabled ? Ink.Ice : Ink.Disabled),
            detail is null ? null : SynthText.Body(detail, 12.5, color: isEnabled ? Ink.Steel : Ink.Disabled));

    /// <summary>One setting: title and description on the left, the control on the right, a divider below.</summary>
    public static Border SettingRow(string title, string? detail, UIElement? control, bool isEnabled = true)
    {
        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var text = SettingText(title, detail, isEnabled);
        text.VerticalAlignment = VerticalAlignment.Center;
        grid.Children.Add(text);
        if (control is FrameworkElement element)
        {
            element.Margin = new Thickness(Theme.Space.L, 0, 0, 0);
            element.VerticalAlignment = VerticalAlignment.Center;
            element.IsEnabled = element.IsEnabled && isEnabled;
            if (AutomationProperties.GetName(element).Length == 0) AutomationProperties.SetName(element, title);
            Grid.SetColumn(element, 1);
            grid.Children.Add(element);
        }
        return Row(grid, 12);
    }

    /// <summary>A full-width row inside a panel: the row inset and a divider below.</summary>
    public static Border Row(UIElement content, double vertical = 12, double? horizontal = null) => new()
    {
        Child = content,
        Padding = new Thickness(horizontal ?? RowInset, vertical, horizontal ?? RowInset, vertical),
        BorderBrush = Ink.RowDivider,
        BorderThickness = new Thickness(0, 0, 0, 1),
        SnapsToDevicePixels = true,
    };

    /// <summary>
    /// A collapsible section header with a counter. Galerist: chevron and mono
    /// caps title with a square ink badge; a closed section is a white hairline
    /// row (stack closed rows with a −1 top margin to share lines).
    /// </summary>
    public static Button CollapsibleHeader(string title, int count, bool isExpanded, Action toggle)
    {
        var chevron = SynthText.Icon(Icons.ChevronRight, 10, Ink.Ice);
        chevron.RenderTransformOrigin = new Point(0.5, 0.5);
        chevron.RenderTransform = new RotateTransform(isExpanded ? 90 : 0);
        FrameworkElement? badge = null;
        if (count > 0)
        {
            var number = SynthText.Mono($"{count}", 10, FontWeights.Medium, Ink.OnMagenta);
            number.VerticalAlignment = VerticalAlignment.Center;
            badge = new Border
            {
                Child = number,
                Background = Ink.Magenta,
                Padding = new Thickness(6, 0, 6, 0),
                Height = 20,
                CornerRadius = new CornerRadius(10),
            };
            AutomationProperties.SetName(badge, $"{count} assigned");
        }
        var name = SectionTitle(title);
        var row = Layout.HStack(10, chevron, name, badge);
        var face = new Border
        {
            Child = row,
            CornerRadius = new CornerRadius(8),
            SnapsToDevicePixels = true,
        };
        face.Padding = new Thickness(isExpanded ? 0 : 16, 0, isExpanded ? 0 : 16, 0);
        face.Height = isExpanded ? 32 : 44;
        face.Background = isExpanded ? Brushes.Transparent : Ink.Panel;
        face.BorderBrush = isExpanded ? Brushes.Transparent : Ink.GridLine;
        face.BorderThickness = new Thickness(1);
        var button = SynthControls.Plain(face, toggle);
        button.MouseEnter += (_, _) => face.Background = Ink.Tint;
        button.MouseLeave += (_, _) => face.Background = isExpanded ? Brushes.Transparent : Ink.Panel;
        AutomationProperties.SetName(button, title);
        AutomationProperties.SetItemStatus(button, isExpanded ? "Expanded" : "Collapsed");
        return button;
    }

    /// <summary>"Open all · Close all".</summary>
    public static FrameworkElement ExpandCollapseButtons(Action expandAll, Action collapseAll) =>
        Layout.HStack(4,
            SynthControls.Button("Open all", SynthControls.Kind.Quiet, expandAll),
            new TextBlock { Text = "·", Foreground = Ink.Steel, VerticalAlignment = VerticalAlignment.Center },
            SynthControls.Button("Close all", SynthControls.Kind.Quiet, collapseAll));

    /// <summary>A 1 px line in the grid-line colour.</summary>
    public static Border Divider(bool vertical = false, double length = double.NaN) => vertical
        ? new Border { Width = 1, Height = length, Background = Ink.GridLine, SnapsToDevicePixels = true }
        : new Border { Height = 1, Width = length, Background = Ink.GridLine, SnapsToDevicePixels = true };
}

/// <summary>Canvas shared by main pages and modal editors.</summary>
internal sealed class SynthBackground : FrameworkElement
{
    public SynthBackground()
    {
        IsHitTestVisible = false;
    }

    /// <summary>Decoration only: nothing for screen readers.</summary>
    protected override System.Windows.Automation.Peers.AutomationPeer OnCreateAutomationPeer() => null!;

    protected override void OnRender(DrawingContext drawing)
    {
        drawing.DrawRectangle(Ink.Abyss, null, new Rect(RenderSize));
    }
}
