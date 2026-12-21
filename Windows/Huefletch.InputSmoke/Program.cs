using System.Reflection;
using Huefletch.App.Input;
using Huefletch.Core;
using Huefletch.App.Services;

// Isolated Actions desktop only. Send the app's inert, tagged menu mask and
// observe the watchdog timestamp, never the contents of keyboard events.
if (Environment.GetEnvironmentVariable("GITHUB_ACTIONS") != "true")
    throw new InvalidOperationException("This check requires the CI desktop.");
var path = Path.GetTempFileName();
try
{
    File.WriteAllText(path, """
        {"overlay":{"duration":1e999,"verticalOffset":1e999,"horizontalOffset":-1e999,"backgroundOpacity":1e999,"style":99}}
        """);
    var settings = AppSettings.Load(path);
    settings.Save(path);
    if (settings.Overlay.Style != OverlaySettings.HudStyle.Ruler || settings.Overlay.HorizontalOffset != 0)
        throw new InvalidOperationException("Invalid overlay values survived normalization.");
}
finally
{
    File.Delete(path);
}
Console.WriteLine("HUD settings recovery and save passed.");
var stamp = typeof(InputHook).GetField("lastCallbackTick", BindingFlags.Instance | BindingFlags.NonPublic)!;
int intents = 0;
for (int i = 0; i < 3; i++)
{
    using var hook = new InputHook(Keymap.StandardLayout(), _ => Interlocked.Increment(ref intents), Console.WriteLine);
    hook.Start();
    var before = (long)stamp.GetValue(hook)!;
    Thread.Sleep(60);
    if (!InputSender.SendMenuMask() ||
        !SpinWait.SpinUntil(() => (long)stamp.GetValue(hook)! > before, TimeSpan.FromSeconds(3)))
        throw new InvalidOperationException("The generated keyboard event did not reach the hook.");
    hook.ResetInputState();
    hook.Stop();
}
if (intents != 0) throw new InvalidOperationException("Generated events must not trigger edits.");
Console.WriteLine("Three hook start, generated input, reset and stop cycles passed.");
