using System.Globalization;

namespace Huefletch.Core;

// The Commands tab and the Command Key editor without the drawing
// (Views/CommandsTab.swift and Views/KeymapEditing.swift): command titles and
// groups, mask tools, one-line summaries, the editable draft of an action,
// and the search and grouping of the list.

public static class CommandTitles
{
    public static string Title(this LightroomCommandName command) => command switch
    {
        LightroomCommandName.Undo => "Undo",
        LightroomCommandName.Redo => "Redo",
        LightroomCommandName.AutoTone => "Auto Tone",
        LightroomCommandName.AutoWhiteBalance => "Auto White Balance",
        LightroomCommandName.ResetAll => "Reset all Develop settings",
        LightroomCommandName.NextPhoto => "Next photo",
        LightroomCommandName.PreviousPhoto => "Previous photo",
        LightroomCommandName.FlagPick => "Flag as Pick",
        LightroomCommandName.FlagReject => "Flag as Rejected",
        LightroomCommandName.FlagRemove => "Remove flag",
        LightroomCommandName.Rating => "Set star rating",
        LightroomCommandName.ColorLabel => "Set colour label",
        LightroomCommandName.SwitchModule => "Switch module",
        LightroomCommandName.SelectTool => "Select Develop tool",
        LightroomCommandName.RevealPanel => "Open a slider's panel",
        LightroomCommandName.ZoomToggle => "Toggle zoom",
        LightroomCommandName.ShowClipping => "Show clipping",
        LightroomCommandName.CreateMask => "New mask",
        LightroomCommandName.AddToMask => "Add to mask",
        LightroomCommandName.SubtractFromMask => "Subtract from mask",
        LightroomCommandName.IntersectWithMask => "Intersect mask",
        LightroomCommandName.InvertMask => "Invert mask",
        LightroomCommandName.ToggleMaskOverlay => "Toggle mask overlay",
    // Generated: LightroomCommandName.Studio or LightroomCommandName.ShowStudio => "Open
        LightroomCommandName.FilterPicked => "Library filter · Picked",
        LightroomCommandName.FilterRejected => "Library filter · Rejected",
        LightroomCommandName.FilterUnflagged => "Library filter · Unflagged",
        LightroomCommandName.FilterEdited => "Library filter · Edited",
        LightroomCommandName.FilterUnedited => "Library filter · Unedited",
        LightroomCommandName.Filter1stars => "Library filter · 1 stars",
        LightroomCommandName.Filter2stars => "Library filter · 2 stars",
        LightroomCommandName.Filter3stars => "Library filter · 3 stars",
        LightroomCommandName.Filter4stars => "Library filter · 4 stars",
        LightroomCommandName.Filter5stars => "Library filter · 5 stars",
        LightroomCommandName.FilterRed => "Library filter · Red",
        LightroomCommandName.FilterYellow => "Library filter · Yellow",
        LightroomCommandName.FilterGreen => "Library filter · Green",
        LightroomCommandName.FilterBlue => "Library filter · Blue",
        LightroomCommandName.FilterPurple => "Library filter · Purple",
        LightroomCommandName.FilterMasters => "Library filter · Masters",
        LightroomCommandName.FilterVirtualcopies => "Library filter · Virtual copies",
        LightroomCommandName.FilterVideos => "Library filter · Videos",
        LightroomCommandName.FilterClearattributes => "Library filter · Clear attributes",
        LightroomCommandName.FilterRestore => "Library filter · Restore",
        LightroomCommandName.ViewCompare => "View · compare",
        LightroomCommandName.ViewSurvey => "View · survey",
        LightroomCommandName.ViewGrid => "View · grid",
        LightroomCommandName.ViewPeople => "View · people",
        LightroomCommandName.ViewLoupe => "View · loupe",
        LightroomCommandName.ViewDevelopLoupe => "View · develop loupe",
        LightroomCommandName.ViewDevelopBefore => "View · develop before",
        LightroomCommandName.ViewDevelopBeforeAfterHoriz => "View · develop before after horiz",
        LightroomCommandName.ViewDevelopBeforeAfterVert => "View · develop before after vert",
        LightroomCommandName.ViewDevelopReferenceHoriz => "View · develop reference horiz",
        LightroomCommandName.ViewDevelopReferenceVert => "View · develop reference vert",
        LightroomCommandName.ViewZoomIn => "Zoom in",
        LightroomCommandName.ViewZoomOut => "Zoom out",
        LightroomCommandName.ViewZoomToOneToOne => "Zoom 1:1",
        LightroomCommandName.ViewFullscreenPreview => "Full screen preview",
        LightroomCommandName.ViewFullscreenHidePanels => "Hide panels",
        LightroomCommandName.BalanceAuto => "White balance · Auto",
        LightroomCommandName.BalanceDaylight => "White balance · Daylight",
        LightroomCommandName.BalanceCloudy => "White balance · Cloudy",
        LightroomCommandName.BalanceShade => "White balance · Shade",
        LightroomCommandName.BalanceTungsten => "White balance · Tungsten",
        LightroomCommandName.BalanceFluorescent => "White balance · Fluorescent",
        LightroomCommandName.BalanceFlash => "White balance · Flash",
        LightroomCommandName.CropReset => "Crop · Reset",
        LightroomCommandName.CropOriginal => "Crop · Original",
        LightroomCommandName.Crop1by1 => "Crop · 1:1",
        LightroomCommandName.Crop4by5 => "Crop · 4:5",
        LightroomCommandName.Crop4by3 => "Crop · 4:3",
        LightroomCommandName.Crop5by7 => "Crop · 5:7",
        LightroomCommandName.Crop2by3 => "Crop · 2:3",
        LightroomCommandName.Crop16by9 => "Crop · 16:9",
        LightroomCommandName.RemoveModeHeal => "Removal · Heal",
        LightroomCommandName.RemoveModeClone => "Removal · Clone",
        LightroomCommandName.RemoveModeRemove => "Removal · Remove",
        LightroomCommandName.RemoveModeObjects => "Removal · Objects",
        LightroomCommandName.RemoveModeGenerative => "Removal · Generative",
        LightroomCommandName.ToggleLensCorrection => "Toggle lens profile",
        LightroomCommandName.ToggleCA => "Toggle chromatic aberration correction",
        LightroomCommandName.VirtualCopy => "Create one virtual copy",
    // End generated
        LightroomCommandName.Studio or LightroomCommandName.ShowStudio => "Open Huefletch Studio",
        LightroomCommandName.ApplyPreset => "Apply preset",
        LightroomCommandName.CopySettings => "Copy settings",
        _ => "Paste settings",
    };

    public static string Group(this LightroomCommandName command) => command switch
    {
        LightroomCommandName.Undo or LightroomCommandName.Redo or LightroomCommandName.CopySettings
            or LightroomCommandName.PasteSettings or LightroomCommandName.ResetAll => "Edit",
        LightroomCommandName.AutoTone or LightroomCommandName.AutoWhiteBalance or LightroomCommandName.ShowClipping
            or LightroomCommandName.ZoomToggle or LightroomCommandName.RevealPanel or LightroomCommandName.SelectTool => "Develop",
        LightroomCommandName.NextPhoto or LightroomCommandName.PreviousPhoto or LightroomCommandName.FlagPick
            or LightroomCommandName.FlagReject or LightroomCommandName.FlagRemove or LightroomCommandName.Rating
            or LightroomCommandName.ColorLabel or LightroomCommandName.SwitchModule => "Photos",
    // Generated: LightroomCommandName.Studio or LightroomCommandName.ShowStudio => "Develop
        LightroomCommandName.FilterPicked => "Photos",
        LightroomCommandName.FilterRejected => "Photos",
        LightroomCommandName.FilterUnflagged => "Photos",
        LightroomCommandName.FilterEdited => "Photos",
        LightroomCommandName.FilterUnedited => "Photos",
        LightroomCommandName.Filter1stars => "Photos",
        LightroomCommandName.Filter2stars => "Photos",
        LightroomCommandName.Filter3stars => "Photos",
        LightroomCommandName.Filter4stars => "Photos",
        LightroomCommandName.Filter5stars => "Photos",
        LightroomCommandName.FilterRed => "Photos",
        LightroomCommandName.FilterYellow => "Photos",
        LightroomCommandName.FilterGreen => "Photos",
        LightroomCommandName.FilterBlue => "Photos",
        LightroomCommandName.FilterPurple => "Photos",
        LightroomCommandName.FilterMasters => "Photos",
        LightroomCommandName.FilterVirtualcopies => "Photos",
        LightroomCommandName.FilterVideos => "Photos",
        LightroomCommandName.FilterClearattributes => "Photos",
        LightroomCommandName.FilterRestore => "Photos",
        LightroomCommandName.ViewCompare => "Photos",
        LightroomCommandName.ViewSurvey => "Photos",
        LightroomCommandName.ViewGrid => "Photos",
        LightroomCommandName.ViewPeople => "Photos",
        LightroomCommandName.ViewLoupe => "Photos",
        LightroomCommandName.ViewDevelopLoupe => "Photos",
        LightroomCommandName.ViewDevelopBefore => "Photos",
        LightroomCommandName.ViewDevelopBeforeAfterHoriz => "Photos",
        LightroomCommandName.ViewDevelopBeforeAfterVert => "Photos",
        LightroomCommandName.ViewDevelopReferenceHoriz => "Photos",
        LightroomCommandName.ViewDevelopReferenceVert => "Photos",
        LightroomCommandName.ViewZoomIn => "Photos",
        LightroomCommandName.ViewZoomOut => "Photos",
        LightroomCommandName.ViewZoomToOneToOne => "Photos",
        LightroomCommandName.ViewFullscreenPreview => "Photos",
        LightroomCommandName.ViewFullscreenHidePanels => "Photos",
        LightroomCommandName.BalanceAuto => "Develop",
        LightroomCommandName.BalanceDaylight => "Develop",
        LightroomCommandName.BalanceCloudy => "Develop",
        LightroomCommandName.BalanceShade => "Develop",
        LightroomCommandName.BalanceTungsten => "Develop",
        LightroomCommandName.BalanceFluorescent => "Develop",
        LightroomCommandName.BalanceFlash => "Develop",
        LightroomCommandName.CropReset => "Develop",
        LightroomCommandName.CropOriginal => "Develop",
        LightroomCommandName.Crop1by1 => "Develop",
        LightroomCommandName.Crop4by5 => "Develop",
        LightroomCommandName.Crop4by3 => "Develop",
        LightroomCommandName.Crop5by7 => "Develop",
        LightroomCommandName.Crop2by3 => "Develop",
        LightroomCommandName.Crop16by9 => "Develop",
        LightroomCommandName.RemoveModeHeal => "Develop",
        LightroomCommandName.RemoveModeClone => "Develop",
        LightroomCommandName.RemoveModeRemove => "Develop",
        LightroomCommandName.RemoveModeObjects => "Develop",
        LightroomCommandName.RemoveModeGenerative => "Develop",
        LightroomCommandName.ToggleLensCorrection => "Develop",
        LightroomCommandName.ToggleCA => "Develop",
        LightroomCommandName.VirtualCopy => "Photos",
    // End generated
        LightroomCommandName.Studio or LightroomCommandName.ShowStudio => "Develop",
        LightroomCommandName.ApplyPreset => "Presets",
        _ => "Masking",
    };

    /// <summary>The command menu's groups, in order (Apply preset has its own type, Develop preset).</summary>
    public static IReadOnlyList<string> MenuGroups { get; } = ["Develop", "Edit", "Photos", "Masking"];

    /// <summary>Commands whose argument is a mask "type/subtype".</summary>
    public static bool TakesMask(this LightroomCommandName command) => command is LightroomCommandName.CreateMask
        or LightroomCommandName.AddToMask or LightroomCommandName.SubtractFromMask or LightroomCommandName.IntersectWithMask;

    /// <summary>A sensible default argument for a freshly picked command.</summary>
    public static string? DefaultArgument(this LightroomCommandName command) => command switch
    {
        LightroomCommandName.Rating => "5",
        LightroomCommandName.ColorLabel => "red",
        LightroomCommandName.SwitchModule => "develop",
        LightroomCommandName.SelectTool => "crop",
        LightroomCommandName.RevealPanel => "Exposure",
        _ when command.TakesMask() => "aiSelection/subject",
        _ => null,
    };

    /// <summary>
    /// Swift's <c>capitalized</c>: each word starts upper case, the rest lower
    /// case ("develop" → "Develop"). Also used for Lightroom's module names.
    /// </summary>
    public static string Capitalized(string text)
    {
        var characters = text.ToCharArray();
        var startOfWord = true;
        for (var index = 0; index < characters.Length; index++)
        {
            var character = characters[index];
            if (char.IsWhiteSpace(character))
            {
                startOfWord = true;
                continue;
            }
            characters[index] = startOfWord ? char.ToUpperInvariant(character) : char.ToLowerInvariant(character);
            startOfWord = false;
        }
        return new string(characters);
    }

    /// <summary>One line describing the action: "Auto Tone", "Set star rating: 5 ★", "Preset: Matte", "Macro · 2 steps".</summary>
    public static string Summary(this CommandAction action)
    {
        switch (action)
        {
            case CommandAction.Command(var name, var argument):
                var command = LightroomCommandNames.FromWireName(name);
                var title = command?.Title() ?? (argument is null ? AppCommands.Title(name) : null) ?? name;
                if (argument is null) return title;
                if (command?.TakesMask() == true) return $"{title}: {MaskTool.TitleFor(argument)}";
                if (command == LightroomCommandName.Rating) return $"{title}: {argument} ★";
                if (command == LightroomCommandName.RevealPanel)
                    return $"{title}: {ParameterCatalog.Descriptor(ParameterScope.Develop, argument)?.Label ?? argument}";
                return $"{title}: {Capitalized(argument)}";
            case CommandAction.Preset(_, var presetName):
                return $"Preset: {presetName}";
            case CommandAction.Shortcut(var chord):
                return $"Lightroom shortcut {chord.DisplayText}"; // never a combo
            case CommandAction.Macro(var steps):
                return $"Macro · {steps.Count} step{(steps.Count == 1 ? "" : "s")}";
            default:
                return "";
        }
    }

    /// <summary>"Develop", "Library", "All modules".</summary>
    public static string Title(this CommandScope scope) => scope switch
    {
        CommandScope.Develop => "Develop",
        CommandScope.Library => "Library",
        _ => "All modules",
    };

    /// <summary>The Commands tab's explanation, with how to record a combo with the current Combo Key.</summary>
    public static string Hint(KeyChord? comboKey)
    {
        const string intro = "One press runs a Lightroom command, a preset, a Lightroom shortcut or a macro.";
        if (comboKey is not { } combo) return intro;
        var example = new KeyChord(0x25, KeyModifiers.Combo).DisplayTextWith(combo); // the Mac's key code 40, K
        return intro + $" For a combo, hold {combo.DisplayText} while you press the key: {example}.";
    }

    /// <summary>The editor's Key row: how to record, and a combo with the current Combo Key.</summary>
    public static string KeyDetail(KeyChord? comboKey)
    {
        const string text = "Click, then press the key (modifiers allowed). Esc cancels.";
        return comboKey is { } combo ? text + $" For a combo, hold {combo.DisplayText} and press the key." : text;
    }

    /// <summary>Command Keys whose title, group, key or summary contains <paramref name="search"/>.</summary>
    public static IReadOnlyList<CommandKey> Filter(IEnumerable<CommandKey> keys, string search, Keymap keymap)
    {
        var query = search.Trim();
        if (query.Length == 0) return keys.ToList();
        return keys.Where(key => Contains(key.Title, query) || Contains(key.Group, query)
            || Contains(keymap.DisplayText(key.Chord), query) || Contains(key.Action.Summary(), query)).ToList();
    }

    /// <summary>Groups in the order they first appear, each with its keys in list order.</summary>
    public static IReadOnlyList<(string Group, IReadOnlyList<CommandKey> Keys)> OrderedGroups(IEnumerable<CommandKey> keys) =>
        keys.GroupBy(key => key.Group, StringComparer.Ordinal)
            .Select(group => (group.Key, (IReadOnlyList<CommandKey>)group.ToList()))
            .ToList();

    /// <summary>A copy without a key, for the editor: the user picks a free one.</summary>
    public static CommandKey Duplicate(CommandKey original)
    {
        var title = original.Title + " copy";
        var info = new StringInfo(title);
        if (info.LengthInTextElements > CommandKey.MaximumTitleLength) title = info.SubstringByTextElements(0, CommandKey.MaximumTitleLength);
        return original with { Id = Guid.NewGuid(), Title = title };
    }

    /// <summary>The title as saved: trimmed, at most <see cref="CommandKey.MaximumTitleLength"/> characters.</summary>
    public static string SavedTitle(string title)
    {
        var trimmed = title.Trim();
        var info = new StringInfo(trimmed);
        return info.LengthInTextElements > CommandKey.MaximumTitleLength
            ? info.SubstringByTextElements(0, CommandKey.MaximumTitleLength)
            : trimmed;
    }

    /// <summary>The group as saved: "Lightroom" when left empty.</summary>
    public static string SavedGroup(string group) => group.Trim().Length == 0 ? "Lightroom" : group;

    /// <summary>Adds the Command Key, or replaces the one with the same id.</summary>
    public static void Upsert(this Keymap keymap, CommandKey commandKey)
    {
        var index = keymap.CommandKeys.FindIndex(existing => existing.Id == commandKey.Id);
        if (index >= 0) keymap.CommandKeys[index] = commandKey;
        else keymap.CommandKeys.Add(commandKey);
    }

    internal static bool Contains(string text, string query) => text.Contains(query, StringComparison.CurrentCultureIgnoreCase);
}

/// <summary>A mask tool offered by the Palette and the Command Key editor.</summary>
/// <param name="Id">The mask argument: "aiSelection/subject", "brush"…</param>
public sealed record MaskTool(string Id, string Title)
{
    /// <summary>The Palette's tools (<see cref="PaletteMenu.MaskTools"/>), in the same order, without their symbols.</summary>
    public static IReadOnlyList<MaskTool> All { get; } = [.. PaletteMenu.MaskTools.Select(tool => new MaskTool(tool.Id, tool.Title))];

    public static string TitleFor(string? argument) =>
        argument is null ? "" : All.FirstOrDefault(tool => tool.Id == argument)?.Title ?? argument;
}

/// <summary>The editable form of a Command Key's action, and of one macro step.</summary>
public sealed class ActionDraft
{
    public enum Kind
    {
        Command,
        Preset,
        Shortcut,
        Macro,
    }

    /// <summary>One macro step and the pause after it.</summary>
    public sealed class StepDraft(ActionDraft action, double delay = 0)
    {
        /// <summary>Stable identity, so the step's key box records on its own.</summary>
        public Guid Id { get; } = Guid.NewGuid();

        public ActionDraft Action { get; set; } = action;

        public double Delay { get; set; } = delay;
    }

    public Kind Type { get; set; } = Kind.Command;

    public LightroomCommandName Command { get; set; } = LightroomCommandName.AutoTone;

    /// <summary>An app command (<see cref="AppCommands"/>) picked instead of <see cref="Command"/>; null otherwise.</summary>
    public string? AppCommand { get; set; }

    public string? Argument { get; set; }

    public string? PresetId { get; set; }

    public string PresetName { get; set; } = "";

    public KeyChord? Shortcut { get; set; }

    public List<StepDraft> Steps { get; } = [];

    public ActionDraft() { }

    public ActionDraft(CommandAction action)
    {
        switch (action)
        {
            case CommandAction.Command(var name, null) when AppCommands.IsAppCommand(name):
                Type = Kind.Command;
                AppCommand = name;
                break;
            case CommandAction.Command(var name, var argument):
                Type = Kind.Command;
                Command = LightroomCommandNames.FromWireName(name) ?? LightroomCommandName.AutoTone;
                Argument = argument;
                break;
            case CommandAction.Preset(var uuid, var name):
                Type = Kind.Preset;
                PresetId = uuid;
                PresetName = name;
                break;
            case CommandAction.Shortcut(var chord):
                Type = Kind.Shortcut;
                Shortcut = chord;
                break;
            case CommandAction.Macro(var steps):
                Type = Kind.Macro;
                Steps.AddRange(steps.Select(step => new StepDraft(new ActionDraft(step.Action), step.Delay)));
                break;
        }
    }

    /// <summary>"Command", "Develop preset", "LR shortcut", "Macro".</summary>
    public static string Title(Kind kind) => kind switch
    {
        Kind.Command => "Command",
        Kind.Preset => "Develop preset",
        Kind.Shortcut => "LR shortcut",
        _ => "Macro",
    };

    /// <summary>Picks a command and its default argument.</summary>
    public void Choose(LightroomCommandName command)
    {
        AppCommand = null;
        Command = command;
        Argument = command.DefaultArgument();
    }

    /// <summary>Picks an app command (it takes no argument).</summary>
    public void ChooseAppCommand(string name)
    {
        AppCommand = name;
        Argument = null;
    }

    /// <summary>The picked command's wire name: the app command's, or the Lightroom command's.</summary>
    public string CommandName => AppCommand ?? Command.WireName();

    /// <summary>The action, or null while incomplete.</summary>
    public CommandAction? Action
    {
        get
        {
            switch (Type)
            {
                case Kind.Command:
                    if (AppCommand is { } app) return new CommandAction.Command(app);
                    return Command.Accepts(Argument) ? new CommandAction.Command(Command.WireName(), Argument) : null;
                case Kind.Preset:
                    return PresetId is null ? null : new CommandAction.Preset(PresetId, PresetName.Length == 0 ? PresetId : PresetName);
                case Kind.Shortcut:
                    return Shortcut is { } chord ? new CommandAction.Shortcut(chord) : null;
                default:
                    var actions = Steps.Select(step => step.Action.Action is { } stepAction ? new MacroStep(stepAction, step.Delay) : null)
                        .OfType<MacroStep>().ToList();
                    return actions.Count == 0 || actions.Count != Steps.Count ? null : new CommandAction.Macro(actions);
            }
        }
    }

    /// <summary>A macro step's pause, clamped to 0–10 s.</summary>
    public static double ClampDelay(double seconds) =>
        double.IsFinite(seconds) ? Math.Clamp(seconds, 0, MacroStep.MaximumDelay) : 0;

    /// <summary>Swaps a step with its neighbour (offset −1 or +1); nothing at the ends.</summary>
    public void MoveStep(int index, int offset)
    {
        var target = index + offset;
        if (index < 0 || index >= Steps.Count || target < 0 || target >= Steps.Count) return;
        (Steps[index], Steps[target]) = (Steps[target], Steps[index]);
    }
}
