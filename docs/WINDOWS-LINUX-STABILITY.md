# Windows and Linux stability review for Preview 9

## Areas reviewed

| Area | Risk and mitigation |
| --- | --- |
| Windows hooks and WPF | A stopped hook could leave queued edits on the UI thread. Each batch carries the hook session and a generation that changes on reset, keymap replacement or disconnect. Hook installation has a timeout and teardown releases held input on the owning thread. |
| Windows bridge, Studio and macros | Retry and stop synchronize connection ownership. WPF delivery checks which connection posted the callback. Disconnect clears pending Studio work, coalesced adjustments and delayed macro steps. A request already sent to Lightroom might still take effect. |
| Windows settings, panels and lifecycle | Invalid HUD preferences are normalized before saving. Limits bound scale ticks and split adjustments. Macro and Palette editors recheck the selected item. Process lookup failures defer plug-in replacement. Log buffering is bounded. |
| Linux Studio | One worker owns the sockets and profile operations. Closing the window interrupts socket I/O, queues cleanup and prevents late GTK deliveries from using a destroyed window. Unconfirmed edits are never retried automatically. |
| Linux preset editor and file import | Closing or cancelling a dialog prevents stale callbacks. Focus changes clear held keys. The JSON reader rejects nonfinite numbers and excessive nesting. Studio checks acknowledgement and preset types before passing replies to WebKit. |

## Automated coverage

The Windows workflow tests the core library, starts and stops the low-level hooks three times with generated input, and round-trips damaged HUD settings. Native x64 and Arm64 jobs also install the app, compare the installed executable with the portable build and render WPF screens. The input check observes callback activity and verifies that the app's tagged event produces no edit.

The Linux workflow runs Python tests and launches the packaged GTK and WebKit windows under Xvfb. It sends a generated Q press and release, exercises preset export, and uses a loopback test host to link a selection, acknowledge an adjustment and close during an outstanding reply.

## Verification with real devices and Lightroom Classic

Use copies in a disposable catalog. Select one photo in Develop, disable Auto Sync and clear any selected mask. Record the starting Exposure. Restore it between tests. A lost reply leaves the outcome uncertain, so inspect the photo before repeating any edit.

1. **Windows** — Enable Shortcuts with the default keymap and the matching plug-in. Focus Classic, hold physical Q, scroll one notch, release Q and scroll again. Confirm only the held gesture adjusts Exposure. Check the HUD against Classic. In a text editor, verify ordinary typing and scrolling still work.
2. **Windows reset** — Switch away while holding Q, release it outside Classic, then return. Toggle Shortcuts off and on and repeat after locking and unlocking Windows. Check for stuck modifiers, duplicate edits and delayed macro steps following a reconnect.
3. **Linux keyboard** — Focus the preset panel outside a text field. Hold Q and scroll, then try Shift for larger steps. Release Q, change focus and type in another window. Confirm the preset stays unchanged outside the panel. Export and import the XMP on the host, then compare the selected fields.
4. **Linux live Studio** — Follow the [host and tunnel instructions](../Linux/README.md). Quit the host companion so only Studio uses the bridge. Link the selection in Sliders, make a small adjustment and compare the acknowledged value with Classic. Close and reopen Studio during a read, then reconnect and verify that a previous edit is never repeated.
5. **Shutdown** — Quit each app with a panel open. Check that its process exits, shortcuts stop and a clean relaunch works. Record the app version, CPU, OS, Classic version and reproduction steps for any failure. Keep bridge tokens and catalog contents private.
