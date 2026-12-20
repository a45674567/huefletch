namespace Huefletch.Core;

public static class ProfileSections
{
    public static IReadOnlyList<string> Names { get; } = ["Sliders", "Commands", "Palette", "Input", "System and import", "All"];
    public static Keymap Replace(Keymap target, Keymap source, string section)
    {
        var staged = target.Clone();
        var copy = source.Clone();
        switch(section)
        {
            case "Sliders": staged.Develop = copy.Develop; staged.Library = copy.Library; break;
            case "Commands": staged.CommandKeys = copy.CommandKeys; break;
            case "Palette": staged.Palette = copy.Palette; break;
            case "Input": staged.Input = copy.Input; break;
            case "System and import": staged.SystemKeys = copy.SystemKeys; staged.ImportKeys = copy.ImportKeys; break;
            case "All": staged = copy; break;
            default: throw new ArgumentException("Unknown section");
        }
        return KeymapStore.Decode(KeymapStore.Encode(staged));
    }

    // A name is a suggestion only. Rebinding always requires approval.
    public static Keymap Repair(Keymap current, IReadOnlyList<PresetItem> available, List<string> changes)
    {
        var repaired = current.Clone();
        if(available.Count==0) throw new ArgumentException("Refresh presets first");
        PresetItem? Match(string id, string name)
        {
            if(available.Any(p=>p.Id==id))return null;
            var candidates=available.Where(p=>p.Name==name).ToArray();
            if(candidates.Length!=1)return null;
            var next=candidates[0];
            changes.Add($"{name} ({id}) → {next.Group} / {next.Name} ({next.Id})");
            return next;
        }
        CommandAction Map(CommandAction a) => a switch
        {
            CommandAction.Preset(var id,var name) when Match(id,name) is {} next => new CommandAction.Preset(next.Id,next.Name),
            CommandAction.Macro(var steps) => new CommandAction.Macro(steps.Select(s=>s with {Action=Map(s.Action)}).ToArray()),
            _ => a
        };
        repaired.CommandKeys = current.CommandKeys.Select(k=>k with {Action=Map(k.Action)}).ToList();
        repaired.Palette.Favourites = current.Palette.Favourites.Select(p=>
            p.Kind==PaletteEntryKind.Preset && Match(p.Id,p.Title) is {} next ? p with { Id=next.Id } : p).ToList();
        return KeymapStore.Decode(KeymapStore.Encode(repaired));
    }
}
