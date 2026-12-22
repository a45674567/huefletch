# Huefletch Rust desktop 0.10.0-alpha.3

One Cargo package builds the native editor, keyboard, controller, local presets, diagnostics, profile storage, installer and Lightroom bridge. The Rust application uses egui and eframe. It runs without Swift, .NET, Python, a browser or a web view. The original apps remain available as references while features are ported. Do not run both clients on one Lightroom bridge.

Lightroom Classic loads Lua SDK plug-ins. The Rust executable includes the protocol 5 plug-in and unpacks it on explicit install. The Rust build omits the original autostart and Open Huefletch menu item to prevent starting a second companion. Lightroom SDK calls, host-side target checks and some edit logic are still Lua. The bundled bridge identifies itself as 0.10.0-rc.1. The desktop alpha has its own version.

## Try it offline

1. Open the extracted executable or move Huefletch Rust.app to Applications. The Mac build is ad hoc signed and has no Apple notarization. Windows builds are unsigned. Keep operating system security protections enabled.
2. All sessions start in local practice. Select Light. Hold Q and scroll in the focused panel to change Exposure. Use Up and Down to select a slider and Left and Right to adjust it. Shift switches step size. Click a numeric value for precision edits.
3. From a Develop panel, choose one of six slots under **Custom layout**. Select **Edit layout** to name it and arrange one to six sliders. Earlier Rust profiles keep their custom layout in slot one. Saving a layout or a menu saves the whole Rust profile.
   - Use **Float panel** to open an always-on-top slider window. It mirrors the current panel and linked selection. Select **Dock** to close it. Both windows use the same keyboard assignments.
   - In the main editor, choose **Edit menu** to customize eight shortcuts for the current workspace. Choosing an occupied action swaps the two positions. Press Space to open the quick menu. Click an action or press its number. Escape cancels.
4. Choose Keyboard and select a slider. Assign a key in **Hold**, **Step −** or **Step +** mode. Each assignment moves the key from its previous binding. Mask controls inherit matching Develop keys until reassigned. Only visible sliders respond.
   - In the main editor, hold a dial key and drag horizontally. Double-click or middle-click while holding the key to reset. Hold the right mouse button to switch step size while scrolling. The floating window supports keyboard and wheel input.
   - Set the selected slider's normal and coarse increments under Keyboard. The global multiplier in Settings applies to both. Optional acceleration doubles the wheel step after three rapid ticks and triples it after six. A reversal, a pause or holding Shift resets acceleration.
   - Tune trackpad travel under Keyboard. Enable Paired wheel events only when a single notch consistently produces two steps, as with some X11 drivers. Use Save profile to persist changes.
5. XMP presets exports selected local settings. Enable a checkbox to include a zero value. Import the resulting XMP with Lightroom's Import Presets command. Live edits and practice values stay separate.
6. In Settings you can load and save Rust JSON profiles. Profiles and exports live under the Huefletch data directory shown there. The Rust edition leaves legacy profiles alone. The --safe-mode argument starts with default settings in memory.

## Import earlier keyboard settings

In Settings, enter the path to an original Huefletch Mac format 3 or Windows format 1 keymap JSON and choose **Import legacy keys**. This replaces the current in-memory keyboard assignments and step sizes. Export your current profile first if you want to keep a copy. The source file stays untouched. Verify the result in Keyboard before saving.

Import supports unmodified A–Z, number row and bracket positions (US ANSI), Develop and mask dial and nudge assignments for supported controls, normal and coarse steps, direction, drag sensitivity and trackpad travel. Check key labels on other keyboard layouts. The status message counts incompatible Develop assignments. Commands, macros, modified chords, Library and Import shortcuts are excluded. Restore your saved Rust profile with **Load profile** to discard unsaved changes.

## Connect to Classic

- Mac and Windows users should close Lightroom and other Huefletch editions, open Settings and explicitly install the bundled plug-in. A previous plug-in is moved to a unique backup folder. To restore a trusted previous version on Mac or Windows, disconnect, quit Classic and choose **Find plug-in backups** in Settings. Select the saved copy and confirm the restore. This copies its Lua files, keeps the original backup and saves the displaced plug-in separately. Older plug-ins may restart a legacy companion. The file checks detect changes since selection and do not authenticate the original publisher.
- For manual rollback, quit both programs, move the current Huefletch.lrplugin out of Lightroom's Modules folder and return the saved folder to that location with the original name Huefletch.lrplugin. Never leave two copies inside Modules.
- Open Classic with a disposable catalog and turn off Auto Sync. Check that the plug-in is enabled. Choose Connect to Classic. Only one companion can connect. After first token creation Classic may take a second to recognize it. Check Diagnostics and retry the connection if needed.
- On Linux, use a trusted Mac or Windows host and an authenticated SSH tunnel forwarding both 127.0.0.1 ports 50650 and 50651. Install the bridge on that host, then quit the host companion. Copy the host's private bridge-token through a secure channel into the Linux Huefletch data directory with permissions 0600. Never expose the ports or share the token.
- Select one photo. Choose a matching panel and click Link selection. Slider changes apply immediately. The plug-in checks the catalog, photo, tool, mask and sequence on each write. Changing the tool or layout, a timeout or a rejection requires relinking. Verify the last edit in Classic after any interruption. Library and Remove buttons operate on the current workspace directly.
- Controllers offers optional Control + Alt + arrow shortcuts on Windows and Control + Option + arrows on Mac while linked. They use dedicated system shortcut registration. Release the shortcuts before using these combinations elsewhere. Relative MIDI CC encoders require both directions in practice. Live external editing requires Classic in front. Unlink to stop. Linux uses focused input.
- In Controllers, **Enable scroll control** is a separate opt-in for Mac and Windows. Select a slider and bring Classic to the foreground. Hold Control + Option (Mac) or Control + left Alt (Windows) and scroll to adjust it. Shift changes the step. macOS may require Accessibility permission. The scroll listener stops on unlink. It does not listen for typed characters. Test in a disposable catalog before use.
- Diagnostics reports bridge timing and counters. Exported reports omit key contents, paths, logs, tokens, MIDI device names and photo details.

## Build and verify

Use a current stable Rust toolchain. Run these commands in the repository root.

    cargo build --locked --release
    cargo test --locked --all-targets
    cargo test --locked plugin_roundtrip -- --ignored

The last test requires lua5.1 or an interpreter path in HUEFLETCH_LUA. It exercises 500 edits and readbacks with the repository's Lightroom SDK test double. The --review FOLDER option renders offline screenshots and quits. See .github/workflows/rust.yml for platform packaging.

## Port status

This alpha covers Light, Presence, Portrait, Landscape, Curve, Mixer, Grading, Presets, Mask, Mask detail, Crop, Remove and Library, with local XMP export and explicit bridge connections. Some host commands need newer Classic SDKs. Preset application changes the linked photo. Verify results in the History panel.

The Rust gesture engine runs the 75 shared gesture cases. Decisions about tap replay, command combos, import keys and palette access are covered by engine tests. Dispatching these decisions inside Classic is still pending.

Remaining work includes the rest of legacy keymap migration, plain letter hold-and-scroll inside Classic, independent floating layouts, all Studio actions and filters, MIDI button learning, automatic updates, platform accessibility checks, production signing and testing in real Classic sessions. The alpha uses a shared Rust interface. Native legacy settings and themes remain in the original editions.

Based on Huefletch Classic and Lumerist. Distributed under GPLv3. The bundled Inter font uses the SIL Open Font License.
