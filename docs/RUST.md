# Huefletch Rust desktop alpha

One Cargo package builds the native editor, keyboard, controller, local presets, diagnostics, profile storage, installer and Lightroom bridge. The Rust application uses egui and eframe. It runs without Swift, .NET, Python, a browser or a web view. The original apps remain available as references while features are ported. Do not run both clients on one Lightroom bridge.

Lightroom Classic loads Lua SDK plug-ins. The Rust executable includes the protocol 5 plug-in and unpacks it on explicit install. The Rust build omits the original autostart and Open Huefletch menu item to prevent starting a second companion. Lightroom SDK calls, host-side target checks and some edit logic are still Lua. The bundled bridge identifies itself as 0.10.0-rc.1. The desktop alpha has its own version.

## Try it offline

1. Open the extracted executable or move Huefletch Rust.app to Applications. The Mac build is ad hoc signed and has no Apple notarization. Windows builds are unsigned. Keep operating system security protections enabled.
2. All sessions start in local practice. Select Light. Hold Q and scroll in the focused panel to change Exposure. Use Up and Down to select a slider and Left and Right to adjust it. Shift switches step size. Click a numeric value for precision edits.
3. From a Develop panel, choose one of six slots under **Custom layout**. Select **Edit layout** to name it and arrange one to six sliders. Earlier Rust profiles keep their custom layout in slot one. Saving a layout or a menu saves the whole Rust profile.
   - Use **Float panel** to open an always-on-top slider window. It mirrors the current panel and linked selection. Select **Dock** to close it. Both windows use the same keyboard assignments.
   - In the main editor, choose **Edit menu** to customize eight shortcuts for the current workspace. Choosing an occupied action swaps the two positions. Press Space to open the quick menu. Click an action or press its number. Escape cancels.
4. Choose Keyboard and select a slider before assigning a key. Occupied keys move to the new slider. Tune trackpad travel under Keyboard. Enable Paired wheel events only when a single notch consistently produces two steps, as with some X11 drivers. Use Save profile to persist changes.
5. XMP presets exports selected local settings. Enable a checkbox to include a zero value. Import the resulting XMP with Lightroom's Import Presets command. Live edits and practice values stay separate.
6. In Settings you can load and save Rust JSON profiles. Profiles and exports live under the Huefletch data directory shown there. The Rust edition leaves legacy profiles alone. The --safe-mode argument starts with default settings in memory.

## Connect to Classic

- Mac and Windows users should close Lightroom and other Huefletch editions, open Settings and explicitly install the bundled plug-in. A previous plug-in is moved to a unique backup folder. To restore a trusted previous version on Mac or Windows, disconnect, quit Classic and choose **Find plug-in backups** in Settings. Select the saved copy and confirm the restore. This copies its Lua files, keeps the original backup and saves the displaced plug-in separately. Older plug-ins may restart a legacy companion. The file checks detect changes since selection and do not authenticate the original publisher.
- For manual rollback, quit both programs, move the current Huefletch.lrplugin out of Lightroom's Modules folder and return the saved folder to that location with the original name Huefletch.lrplugin. Never leave two copies inside Modules.
- Open Classic with a disposable catalog and turn off Auto Sync. Check that the plug-in is enabled. Choose Connect to Classic. Only one companion can connect. After first token creation Classic may take a second to recognize it. Check Diagnostics and retry the connection if needed.
- On Linux, use a trusted Mac or Windows host and an authenticated SSH tunnel forwarding both 127.0.0.1 ports 50650 and 50651. Install the bridge on that host, then quit the host companion. Copy the host's private bridge-token through a secure channel into the Linux Huefletch data directory with permissions 0600. Never expose the ports or share the token.
- Select one photo. Choose a matching panel and click Link selection. Slider changes apply immediately. The plug-in checks the catalog, photo, tool, mask and sequence on each write. Changing the tool or layout, a timeout or a rejection requires relinking. Verify the last edit in Classic after any interruption. Library and Remove buttons operate on the current workspace directly.
- Controllers offers optional Control + Alt + arrow shortcuts on Windows and Control + Option + arrows on Mac while linked. They use dedicated system shortcut registration. Release the shortcuts before using these combinations elsewhere. Relative MIDI CC encoders require both directions in practice. Live external editing requires Classic in front. Unlink to stop. Linux uses focused input.
- Diagnostics reports bridge timing and counters. Exported reports omit key contents, paths, logs, tokens, MIDI device names and photo details.

## Build and verify

Use a current stable Rust toolchain. Run these commands in the repository root.

    cargo build --locked --release
    cargo test --locked --all-targets
    cargo test --locked plugin_roundtrip -- --ignored

The last test requires lua5.1 or an interpreter path in HUEFLETCH_LUA. It exercises 500 edits and readbacks with the repository's Lightroom SDK test double. The --review FOLDER option renders offline screenshots and quits. See .github/workflows/rust.yml for platform packaging.

## Port status

This alpha covers Light, Presence, Portrait, Landscape, Curve, Mixer, Grading, Presets, Mask, Mask detail, Crop, Remove and Library, with local XMP export and explicit bridge connections. Some host commands need newer Classic SDKs. Preset application changes the linked photo. Verify results in the History panel.

Remaining work includes full legacy keymap migration, system-wide hold-and-scroll gestures, independent floating layouts, all Studio actions and filters, MIDI button learning, automatic updates, platform accessibility checks, production signing and testing in real Classic sessions. The alpha uses a shared Rust interface. Native legacy settings and themes remain in the original editions.

Based on Huefletch Classic and Lumerist. Distributed under GPLv3. The bundled Inter font uses the SIL Open Font License.
