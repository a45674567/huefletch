# Mac stability review for Preview 8

This review covers the SwiftUI app, its Swift core, the embedded Studio bridge and the standalone Cocoa Studio callbacks. The packaged Mac app uses the SwiftUI implementation. The earlier Lightroom launch fix uses the async NSWorkspace API.

| Area | Failure mode and handling |
| --- | --- |
| App lifecycle, keyboard layout, panels, plug-in installer | NotificationCenter can call an observer from the posting thread. MainObservation filters there, forwards only a signal to the main queue and drops queued work after teardown. Workspace notifications are filtered by Lightroom’s bundle identifier. The import timer checks that polling is still active. |
| Studio and HUD | Color sampling and animation completions explicitly cross to the main queue. An earlier animation cannot clear a replacement mask. New HUD values cancel the previous hide task. Extreme ranges cannot overflow integer labels or generate unbounded ticks. |
| Keyboard, wheel and mouse | The global tap runs on the main run loop. It returns a synchronous event decision, then delivers intents in order for the active monitor session only. The AppKit local shortcut recorder is synchronous because it decides whether to consume the event. Its callback checks the main thread before entering the main actor and passes the event through otherwise. |
| Bridge and macros | Connections start under the same lock used for stop and replacement. Network callbacks have a serial queue, UI delivery preserves ordering, and canceled macro tasks check cancellation before each action. Impossible input totals are discarded before splitting. |
| Shared state and settings | Layout tables, key names, language, theme and logging settings use synchronized storage. Persisted rate and delay values are validated during initialization. Macro bindings resolve a step's ID on every access. Palette actions recheck their target before editing. |
| Updates and diagnostics | URLSession callbacks and cancellation use the serial delegate queue. Late progress cannot restore a canceled download UI. Tool output reads use throwing APIs and a bounded wait. Logging tolerates seek and write failures. |

## Automated checks

The Mac workflow runs the complete Swift suite with actor checks. A separate job runs targeted tests with Thread Sanitizer and checks the standalone Objective-C source against AppKit. The universal build launches in snapshot mode, verifies its signature and both executable slices, then rechecks the extracted archive.

The launch tests use a temporary windowless app and a missing app. Bridge tests use ephemeral loopback ports. These checks do not exercise a live Lightroom catalog, actual Accessibility permission changes or physical input hardware. The signed update disk image and live subscription server tests require separate fixtures.

## Checks on a Mac with Lightroom Classic

1. With a disposable catalog, open Classic from the setup window, restart it, and repeat the plug-in installation with Classic open. Cancel a catalog backup dialog once and check the guide remains responsive.
2. Toggle shortcuts while a key is down and during a delayed macro. Reconnect the bridge, switch input sources and open the Import window. Check for stuck keys and delayed actions.
3. Move and delete macro steps while editing a delay. Reorder the Palette while the floating panel is visible.
4. Sample and cancel a Studio color, switch appearance and drag exposure quickly while the HUD fades. Repeat with Reduce Motion enabled.
