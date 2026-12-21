using System.Reflection;
using Huefletch.App.Input;
using Huefletch.Core;

// Isolated Actions desktop only. Send the app's inert, tagged menu mask and
// observe the watchdog timestamp, never the contents of keyboard events.
if (Environment.GetEnvironmentVariable("GITHUB_ACTIONS") != "true")
    throw new InvalidOperationException("This check requires the CI desktop.");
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
