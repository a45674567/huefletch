using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Media;
using Huefletch.App.Design;
using Huefletch.App.Design.Controls;

namespace Huefletch.App.Views;

/// <summary>
/// The header row (wordmark, Lightroom state, shortcut switch) and the
/// section tabs of the main window (ContentView.swift), shared by the
/// window and its snapshots.
/// </summary>
internal static class MainWindowParts
{
    public static Thickness ScreenPadding => new(28, 20, 28, 28);
    public const double MaximumScreenWidth = 1040;

    public static FrameworkElement Header(AppController controller)
    {
        var mark = Layout.HStack(10, SynthText.Icon(Icons.Keyboard, 22, Ink.Teal),
            SynthText.Title("Huefletch", 18));
        var status = Layout.HStack(8,
            SynthText.Icon(controller.IsConnected ? Icons.CircleCheck : Icons.Hourglass, 14,
                controller.IsConnected ? Ink.Success : Ink.Steel),
            SynthText.Body(controller.IsConnected ? "Lightroom connected" : "Waiting for Lightroom", 13, color: Ink.Steel));
        var studio = SynthControls.Button("Studio", SynthControls.Kind.Secondary, controller.OpenStudio,
            "Open Huefletch Studio", Icons.Palette);
        var toggle = SynthControls.Toggle(controller.ShortcutsEnabled, enabled =>
        {
            if (enabled != controller.ShortcutsEnabled) controller.ToggleShortcuts();
        }, "Lightroom shortcuts");
        toggle.ToolTip = "Turn keyboard and scroll shortcuts on or off in Lightroom";
        return new Border
        {
            Padding = new Thickness(24, 12, 24, 8),
            Background = Ink.Chrome,
            Child = Layout.Bar(20, [mark], [status, studio, Layout.HStack(10, SynthText.Body("Shortcuts", 14), toggle)]),
        };
    }

    public static FrameworkElement SectionTabs(MainSection selection, Action<MainSection> select)
    {
        var row = Layout.HStack(4);
        foreach (var section in MainSections.All)
        {
            if (section == MainSection.MouseTrackpad)
                row.Children.Add(new Border { Width = 1, Height = 20, Background = Ink.Outline,
                    Margin = new Thickness(6, 0, 6, 0), VerticalAlignment = VerticalAlignment.Center });
            var selected = section == selection;
            var label = Layout.HStack(8, SynthText.Icon(section.Icon(), 16, Ink.Ice),
                SynthText.Body(section.Title(), 14, selected ? FontWeights.SemiBold : FontWeights.Normal, Ink.Ice));
            var surface = new Border
            {
                Child = label, Padding = new Thickness(10, 0, 10, 0), CornerRadius = new CornerRadius(4),
                Background = selected ? Ink.Panel : Brushes.Transparent,
            };
            var grid = new Grid { Height = 40 };
            grid.Children.Add(surface);
            if (selected) grid.Children.Add(new Border { Width = 22, Height = 3, Background = Ink.Teal,
                CornerRadius = new CornerRadius(2), VerticalAlignment = VerticalAlignment.Bottom });
            var button = SynthControls.Plain(grid, () => select(section));
            button.MouseEnter += (_, _) => surface.Background = selected ? Ink.Tint : Ink.GridLine;
            button.MouseLeave += (_, _) => surface.Background = selected ? Ink.Panel : Brushes.Transparent;
            AutomationProperties.SetName(button, section.Title());
            AutomationProperties.SetItemStatus(button, selected ? "Selected" : "");
            row.Children.Add(button);
        }
        return new Border
        {
            Background = Ink.Chrome, BorderBrush = Ink.GridLine, BorderThickness = new Thickness(0, 0, 0, 1),
            Padding = new Thickness(14, 0, 14, 8), Child = row,
        };
    }

    /// <summary>
    /// The window drawn without the window around it (header, tabs and one
    /// screen at full length), for the snapshots: the Mac's MainWindowSnapshot.
    /// </summary>
    public static FrameworkElement Compose(AppController controller, MainSection section, FrameworkElement screen)
    {
        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        var background = new SynthBackground();
        Grid.SetRowSpan(background, 3);
        root.Children.Add(background);
        var header = Header(controller);
        root.Children.Add(header);
        var tabs = SectionTabs(section, _ => { });
        Grid.SetRow(tabs, 1);
        root.Children.Add(tabs);
        var column = new LeadingColumn
        {
            MaximumWidth = MaximumScreenWidth,
            Margin = ScreenPadding,
            VerticalAlignment = VerticalAlignment.Top,
            Child = screen,
        };
        Grid.SetRow(column, 2);
        root.Children.Add(column);
        root.SetValue(TextElement.FontFamilyProperty, Theme.TextFont);
        return root;
    }
}
