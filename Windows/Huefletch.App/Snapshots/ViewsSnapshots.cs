using System.Runtime.CompilerServices;
using System.Windows;
using System.Windows.Documents;
using Huefletch.App.Views;

namespace Huefletch.App.Snapshots;

/// <summary>
/// The main window's screens at full length, header and tabs drawn above
/// them (the Mac's OnboardingSnapshots "themes" renders: main-develop,
/// main-library, main-importWindow, main-mouseTrackpad, main-floatingPanels,
/// main-general, main-develop-commands), plus the Develop keyboard. 960 px wide like the
/// Mac's; the heights leave room for the longest theme.
/// </summary>
internal static class ViewsSnapshots
{
    [ModuleInitializer]
    internal static void Register()
    {
        SnapshotRegistry.Add("profile-editor", 450, 605, app => WindowBody(ProfileTools.Build(app)));
        SnapshotRegistry.Add("command-editor", 720, 680, app =>
            WindowBody(new ActionEditor(app, app.Keymap.CommandKeys.First(), false, true)));
        SnapshotRegistry.Add("step-editor", 366, 200, StepEditor.Preview);
        Add("main-develop", MainSection.Develop, ModuleTab.Sliders, 2000);
        Add("main-library", MainSection.Library, ModuleTab.Sliders, 1150);
        Add("main-importWindow", MainSection.Import, null, 900);
        Add("main-mouseTrackpad", MainSection.MouseTrackpad, null, 1050);
        Add("main-floatingPanels", MainSection.FloatingPanels, null, 2050);
        Add("main-general", MainSection.General, null, 4600);
        Add("main-develop-commands", MainSection.Develop, ModuleTab.Commands, 820);
        Add("main-develop-keyboard", MainSection.Develop, ModuleTab.Keyboard, 980);
    }

    // Exercise the same forms as the modal windows without showing a dialog.
    private static FrameworkElement WindowBody(Window window)
    {
        var content = (FrameworkElement)window.Content;
        window.Content = null;
        var body = new System.Windows.Controls.Border
        {
            Background = Design.Controls.Ink.Abyss, Child = content,
        };
        TextElement.SetFontFamily(body, window.FontFamily);
        TextElement.SetFontSize(body, window.FontSize);
        TextElement.SetForeground(body, window.Foreground);
        window.Close();
        return body;
    }

    private static void Add(string name, MainSection section, ModuleTab? tab, double height) =>
        SnapshotRegistry.Add(name, 960, height, controller => Build(controller, section, tab));

    private static FrameworkElement Build(AppController controller, MainSection section, ModuleTab? tab)
    {
        // Nothing navigates in a snapshot, and nothing is saved.
        var context = new ScreenContext(controller, (_, _, _) => { }, isSnapshot: true);
        if (tab is { } moduleTab && section.Scope() is { } scope) context.Module(scope).Tab = moduleTab;
        var screen = MainWindow.CreateScreen(context, section);
        screen.Refresh();
        return MainWindowParts.Compose(controller, section, screen.View);
    }
}
