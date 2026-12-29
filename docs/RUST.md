# Huefletch Rust desktop 0.10.0-alpha.11

One Cargo package builds the native editor, keyboard, controller, local presets, diagnostics, profile storage, installer and Lightroom bridge. The Rust application uses egui and eframe. It runs without Swift, .NET, Python, a browser or a web view. The legacy desktop implementations are preserved in the Alpha 8 tag. Do not run both clients on one Lightroom bridge.

Lightroom Classic loads Lua SDK plug-ins. The separate Huefletch-Lightroom-Adapter.zip supplies the protocol 5 plug-in for Mac and Windows. The installer verifies each file against a versioned SHA-256 manifest before copying it. The desktop builds, runs and tests without these resources. An already installed compatible adapter works with a standalone desktop build. The Rust build omits the original autostart and Open Huefletch menu item to prevent starting a second companion. Lightroom SDK calls, host-side target checks and some edit logic are still Lua. The external bridge identifies itself as 0.10.0-rc.1. The desktop alpha has its own version.

## Get started

Open **Get started** in the header to see your current Exposure key, jump to practice or set up a connection. Opening this page unlinks the selection and stops live controls.

**Keyboard → Classic** searches 242 Lightroom entries across Develop, Library and Import. Choose the operating system running Classic and its interface language, then choose **Save profile**. The 16 language profiles adjust the shortcut defaults. Action names remain in English. Import entries are community reports. Defaults come from the original Huefletch shortcut catalog, including its source links in Shared/lightroom-shortcuts.json.

The reference highlights matching tap assignments first. Command drafts and slider step assignments warn about possible conflicts without blocking a deliberate reassignment. The comparisons assume US key names. Punctuation, held dials and custom combo layers are excluded. Check your actual keyboard layout in Lightroom.

## Try it offline

**Practice pad** is available below the sliders in Light and other ordinary adjustment panels. Press and drag in the center with the mouse or a trackpad. Drag down twice to go from Exposure to Highlights. Release and drag left to reduce Highlights. The right strip only selects. The top strip needs three times as much travel per step as the bottom strip. One drag cannot select and edit. Choose **Show sliders** to see the resulting values. Practice changes can be exported as XMP. Connecting closes the pad. See the [EdgePad roadmap](EDGEPAD.md) for planned physical trackpad support.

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
6. In Settings you can load and save Rust JSON profiles. Profiles and exports live under the Huefletch data directory shown there. The Rust edition leaves legacy profiles alone. The --safe-mode argument starts with default settings in memory. An interrupted live connection also triggers safe startup. Choose **Settings → Resume normally** to reload saved profiles before connecting. A file lock prevents simultaneous local bridge sessions.

## Recover a saved profile

Settings → Profile recovery → Load previous save previews the last distinct saved profile while disconnected. Save to keep it. The backup includes the previous setup history. A broken profile triggers safe mode. In Settings, **Archive current file and restore previous save** preserves the original under a unique name and installs the validated backup. Choose **Resume normally** and reconnect manually. If no backup is available, keep the damaged file and use a known-good export. Explicit safe mode and interrupted sessions also block live connections.

A four-second interruption, sleep or a backwards system clock jump ends an active bridge session. Verify the last edit in Classic before reconnecting. A request already transmitted may have reached the host.

## Work with detached sliders

Click the arrow at the left of a slider to move it to an always-on-top window. Each slider in the current layout can have its own window. Drag the title bar to arrange them. The main editor shows the current value for each detached slider and keeps its dial assignment. Use **Dock** in either window, close the child window or choose **Dock all** for the current layout. **Float panel** still opens a separate copy of the full layout.

- Focus a single-slider window to use Left and Right or scroll in it. Hold Shift to switch step size. Use the numeric field for precise edits. Step mode is shared by all windows.
- Detached rows use the same selection, dial target and set of up to six linked controls. A slider window cannot establish its own link. Link in the main editor. An interrupted or rejected edit needs verification in Classic. If the window loses focus while an adjustment is queued, the queued adjustment is discarded.
- Changing the layout or leaving the editor hides that layout’s detached windows. Returning restores the same rows. Changing a Mixer channel or Grading range updates the corresponding rows. Reordering a custom layout keeps the matching sliders detached. Removing a control docks it.
- **Settings → Save profile** keeps the selected layout, channel, range and detached rows across restart. Window coordinates are assigned on opening. Profiles from older Rust alphas open with all rows docked. Export an older profile before testing if you plan to return to an earlier build.

## Switch between editing setups

Open **Setups** in the header. Type a name and choose **Save as new**. Up to 12 copies are stored locally. A setup captures the current Rust profile, including unsaved changes to key assignments, increments, menus, appearance and panel configuration. Editing after saving does not change a named copy. Device-specific MIDI mappings stay separate. Setups exclude bridge credentials, active connections and photo adjustments.

Select **Review layouts** to check the six custom layouts. Wait for pending edits to finish, then choose **Apply**. This saves the selected setup and a copy of the previous settings in one atomic file replacement. It closes the full floating panel, disables live input and unlinks the selection. Relink manually after checking the new controls. **Previous setup → Restore** switches back, even after restarting the app. Only the last switch can be reversed. Deleting a named copy requires a second click and leaves the current settings unchanged.

## Experimental Import controls

On macOS and Windows, use a disposable selection in an English Classic session with a US keyboard layout. Under **Keyboard → System keys**, assign single, unmodified Import keys. Connect to Classic, open the Import grid and return to **Keyboard → Play keys → Import practice**. Choose **Arm Import in Classic** and switch back to the grid within 12 seconds. The listener checks the foreground window and focused control. If it cannot recognize the window, use rehearsal. The listener can send Include, Exclude, Toggle and optional Right Arrow after Include or Exclude. Lightroom provides no confirmation for these shortcuts. Verify the result before continuing. Press Escape to stop. Changes of window, clicks and other key presses may also stop the listener. This experimental feature still needs hands-on verification in Classic.

## Import earlier keyboard settings

In Settings, enter the path to an original Huefletch Mac format 3 or Windows format 1 keymap JSON and choose **Import legacy keys**. This replaces the current in-memory keyboard assignments and step sizes. Export your current profile first if you want to keep a copy. The source file stays untouched. Verify the result in Keyboard before saving.

Import reads 46 letter, number and punctuation positions (US ANSI), Shift, custom combos for steps and commands, and older Mac layer flags. It imports Develop, mask and Library slots, increments, wheel direction, coarse mode, drag sensitivity and trackpad travel. Commands can include supported SDK actions, preset IDs and macros. Import skips an entire macro when a step is unsupported. The status counts skipped bindings and commands. Supported system keys, preset and tool favorites, Import assignments and gesture preferences migrate with the map. Unsupported synthesized shortcuts and operating-system modifier chords are skipped. Review custom combo triggers after import. Use **Load profile** to discard unsaved changes.

### System keys and the palette

Open **Keyboard → System keys**. Choose the combo trigger, palette, reference and pause keys. Assign Import practice keys separately. Use **Apply and save**. New profiles use Tab, Grave (the key left of 1), Tab+H and Ctrl+Escape respectively. Some window managers intercept Ctrl+Escape. Pick another pause key if needed. Existing commands take priority over newly introduced default shortcuts.

- In **Play keys**, try Tab+H for a searchable reference, or tap Grave in Develop for the palette. A short tap pins it. Hold to show it temporarily. Build the palette from supported commands and pinned presets. Practice previews a choice. Live mode executes it immediately. The reference stops live playback.
- **Import practice** rehearses Include, Exclude, Toggle and optional advance. Rehearsal sends no keystrokes to Classic. Escape, moving to another tab and losing focus stop focused playback.
- The gesture options control drag activation, middle and double click reset, arrows, inherited mask controls, panel reveal and photo navigation. Mouse back and forward can change photos in Play keys. Reveal runs before the first Develop adjustment in a dial gesture. The readout shows the local or pending slider value for about a second. Check the confirmed result in Classic.
- **Keyboard → Workspaces** assigns F1 through F12 with optional Shift independently in Develop, Masking, Crop, Remove and Library. Save the profile. Matching shortcuts run in the focused editor. Changing layouts clears a linked selection. The workspace controls share the quick menu’s action validation.

### Play keys in Classic on Mac and Windows

In **Play keys**, select Develop or Library. Review all assignments first. **Use keymap in Classic** arms a separate experimental listener. Switch to the matching Classic photo canvas within 12 seconds. It supports letter, digit and punctuation positions, Shift, Tab or custom combos, tap commands, step keys, held wheels and arrows. The palette, reference and Import rehearsal stay in Huefletch. Commands and macros act on the current selection and can change or reset photos. Do not enable this mode for untrusted profiles.

Escape, an unassigned press, mouse click, reserved modifier, stale event, target window change, focus rejection or disconnect stops the session. A delayed step requires acknowledgement and another check of the original foreground window. OS permissions and real hardware need manual verification. Linux uses focused playback with the remote bridge.

## Build and play a keymap

- **Keyboard → Sliders** offers separate Develop and Library assignments. Switch the scope and modifiers below the keys. Hold a key and use the wheel or Left and Right arrows. Shift changes the increment unless an explicit Shift binding takes precedence. The editing panel uses visible sliders. **Play keys** uses the full assignment list for the chosen scope.
- **Keyboard → Commands** lets you add, edit and remove tap actions. Pick a key, scope and command. Use **Add step** for a sequence, **Up** to reorder and **Delay** to wait up to ten seconds before the next step. Choose **Apply** and **Save profile**. A command can share a hold key. A step key needs its own chord. A macro can have up to 50 steps and a profile up to 200 steps. Profiles saved with this version require this build or later.
- **Keyboard → Play keys** starts in practice. Review the actual actions under each shortcut and test the mapping. For example, Tab+A previews Auto Tone in a new Develop profile. Imported preset IDs refer to the current Lightroom installation. Review the ID and selection before using it.
- To send edits, connect, match Library or Develop in Classic, then choose **Enable live keys**. This unlinks other slider controls. Play keys sends requests directly against the current selection. Library adjustments can affect multiple photos. Photo navigation can change the target between macro steps. Test with copies. Keep Huefletch focused. The bridge waits for each acknowledgement and skips additional input while busy.
- Press Escape to stop. Losing focus, leaving Play keys, switching workspace, disconnecting or receiving a rejection also stops further steps. Previously sent requests can still finish. Check Classic History before retrying.

## Connect to Classic

- If you already have a compatible protocol 5 adapter, skip installation. Otherwise, extract Huefletch-Lightroom-Adapter.zip on Mac or Windows. Close Classic and other Huefletch editions. Open Settings and paste the full path of the extracted LightroomAdapter folder, including the folder name. On Mac use Option-Command-C in Finder to copy its path. On Windows use Copy as path in Explorer. Confirm the backup and choose **Install plug-in**. A previous plug-in is moved to a unique backup folder. To restore a trusted previous version on Mac or Windows, disconnect, quit Classic and choose **Find plug-in backups** in Settings. Select the saved copy and confirm the restore. This copies its Lua files, keeps the original backup and saves the displaced plug-in separately. Older plug-ins may restart a legacy companion. The file checks detect changes since selection and do not authenticate the original publisher.
- For manual rollback, quit both programs, move the current Huefletch.lrplugin out of Lightroom's Modules folder and return the saved folder to that location with the original name Huefletch.lrplugin. Never leave two copies inside Modules.
- Open Classic with a disposable catalog and turn off Auto Sync. Check that the plug-in is enabled. Choose Connect to Classic. Only one companion can connect. After first token creation Classic may take a second to recognize it. Check Diagnostics and retry the connection if needed.
- On Linux, use a trusted Mac or Windows host and an authenticated SSH tunnel forwarding both 127.0.0.1 ports 50650 and 50651. Install the bridge on that host, then quit the host companion. Copy the host's private bridge-token through a secure channel into the Linux Huefletch data directory with permissions 0600. Never expose the ports or share the token.
- Select one photo. Choose a matching panel and click Link selection. Slider changes apply immediately. The plug-in checks the catalog, photo, tool, mask and sequence on each write. Changing the tool or layout, a timeout or a rejection requires relinking. Verify the last edit in Classic after any interruption. Library and Remove buttons operate on the current workspace directly.
- Controllers offers optional Control + Alt + arrow shortcuts on Windows and Control + Option + arrows on Mac while linked. They use dedicated system shortcut registration. Release the shortcuts before using these combinations elsewhere. On Mac and Windows, live external editing requires Classic in front. Unlink to stop. Linux uses focused input.
- On Mac and Windows, **Controllers → Enable held keys** attaches the linked panel’s Hold bindings while Classic is in front. This is experimental and starts off. The app lists the assigned slider keys. For example, in a linked Light panel, hold Q in Classic and scroll or press Left or Right to adjust Exposure. Add Shift for alternate increments. Releasing an unused key requests a tap in the same application. This linked-panel mode only handles Hold bindings. Use Play keys for full keymaps.
- Held keys uses a process-specific Quartz event tap on macOS. Check Privacy & Security → Accessibility and Input Monitoring. Windows uses low-level keyboard and mouse hooks while Classic is foreground, with caret, window and UI Automation checks. Taps are posted to the verified target. There is no keystroke log. If focus checks fail, input passes through. Unlink, change panel or turn off held keys to stop. On Windows, a hold expires after two seconds without hardware repeats or a release.
- Before regular use, test in a disposable catalog. Try typing in Search, Keywords, metadata and a numeric field. Test a normal tap, a held adjustment, then switching applications during a hold. Verify History and the active shortcut after each test. Custom controls, keyboard layouts, accessibility permissions and tap delivery still need real-device verification.
- In Controllers, **Enable scroll control** is a separate opt-in for Mac and Windows. Select a slider and bring Classic to the foreground. Hold Control + Option (Mac) or Control + left Alt (Windows) and scroll to adjust it. Shift changes the step. macOS may require Accessibility permission. The scroll listener stops on unlink. It does not listen for typed characters. Test in a disposable catalog before use.
- Diagnostics reports bridge timing and counters. Exported reports omit key contents, paths, logs, tokens, MIDI device names and photo details.

## Set up a MIDI controller

1. In **Controllers**, try the built-in test controller first. Click **Learn** beside Next slider, then click **Note 36**. Learn **CC 38** for Switch step size. Press those two buttons again and click **Turn +**. The practice display should show Contrast +5. Practice values are separate from your editor and photos. The test controller cannot enable live editing.
2. Click **Find inputs** and choose a physical MIDI input. This starts a separate practice session. If the device also emulates a keyboard or mouse, disable duplicate outputs on the device. Select the same relative CC format as the controller. One tick down and up should send 127 and 1 for two’s complement, 63 and 65 for binary offset, or 65 and 1 for sign and magnitude. Absolute encoders and proprietary protocols are unsupported.
3. Click **Learn** beside Turn dial, then turn one tick. Optionally teach the three button actions with different controls. A button should send Note On and Off, Note On with zero velocity on release, or a nonzero CC followed by zero on release. Only MIDI 1.0 Note and CC messages are processed. The program sends nothing to your controller.
4. **Save for this input** stores a local mapping under the device identifier, separate from exported keyboard profiles. Drivers may change identifiers after reconnecting a device. Verify the mapping and both dial directions before enabling live input. Only the selected input is monitored. Disconnect it before switching devices.
5. With a disposable catalog, link an editor panel and return to Controllers. Turn the dial in both directions in practice. After checking the values, click **Enable live MIDI**. On Mac and Windows bring Classic to the foreground. On Linux keep the Huefletch main editor in focus with a linked Classic host. Live input is off by default and unavailable in safe mode.
6. Select a slider with Previous or Next, toggle step size and turn the dial. Unlinking or disconnecting stops live control. Oversized turns, ambiguous multi-slider bursts and delayed input can stop a session. Use one to eight ticks per message. Check the last edit in Lightroom before enabling live input again.

## Diagnostics and desktop shortcuts

Diagnostics offers an offline input test and displays the latest event without storing keystrokes in reports. It pings an idle connected host every ten seconds while visible. On Mac and Windows you can verify the adapter in the default Modules directory. Linux supports a session-only private token path under Settings. Alt+1 opens XMP presets and Alt+2 opens Studio. Ctrl+Shift+E exports from the XMP page (Command+Shift+E on Mac).

## Studio

- **Mixer** links Hue, Saturation or Luminance. Choose a channel directly or sample a color in the color picker. An achromatic sample leaves the previous channel selected. Changing axes requires a fresh link.
- Use horizontal drag or wheel steps on the Sliders, B&W and Mixer pads. On Crop drag to pan and scroll to zoom. The app sends one bounded drag adjustment on release. Shift accelerates gestures. Adjust speed, contrast, scroll direction and right-button acceleration under **Files**.

Use **Studio** in the header to switch out of the regular slider panel. This clears the current selection link and stops external editing. **Check support** asks the connected plug-in which SDK features it can detect. The result depends on the Lightroom version, module, tool, selected photo and catalog.

- **Sliders** searches 110 Develop controls. Select one photo, close Masking and choose **Link selection**. The four buttons use the configured coarse and normal increments, bounded by the selected control’s maximum delta. Reset applies immediately. A control in the catalog can still be unavailable on a particular photo.
- **B&W** adjusts the eight grayscale channels on a photo already converted to black and white. The host checks that conversion again on each edit.
- **Color** links Shadows, Midtones, Highlights or Global. Drag horizontally for hue and vertically for saturation. Releasing the pointer sends one relative adjustment, limited to 20 units per axis. Scroll over the pad for luminance. Hold Shift for a larger step. The ring shows the gesture area. Use the three numbers returned by Lightroom to check hue, saturation and luminance. Switching ranges requires a fresh link.
- **Crop** requires the Crop tool. Resize from an edge or corner, pan, zoom, adjust rotation or apply a ratio. Edges are written sequentially. External changes to the frame can require a fresh link. Use Classic for rotated rectangles and unsupported photo orientations.
- **Filters** requires Library. Choose **Link source**, select a condition and apply it. Conditions cover flags, edit status, minimum star rating, color, master images, virtual copies and videos. Type the exact name for a saved filter preset. **Restore previous filter** requires the same catalog, source and unchanged applied filter. Clear attributes disables filtering.
- **Actions** offers 59 commands, including white balance, views, filters and lens corrections. Choose a letter or digit to assign a shortcut. These shortcuts are local to this page and are suspended while typing. Every action requires confirmation and uses the active Lightroom selection. Check it immediately before confirming. Escape cancels.

### Mask recipes

Under **Studio → Masks**, start with Dodge, Burn, Soft skin, Sky detail or Custom. Add up to 18 local sliders. **Add** offsets the current values. **Replace** writes exact values. Enter a unique name to save a copy. Recipes are available offline.

1. With one photo selected in Develop, open Masking and select a finished mask. Choose **Link selected mask**. Alternatively, choose a tool and confirm **Create mask in Lightroom**. Finish the mask in Classic. The plug-in must observe a new mask identifier before it can accept the selection. If the tool cannot identify it, link the finished mask manually.
2. Review the selected mask and check the confirmation box. **Read listed values** captures only the listed controls, switches to Replace and unlinks for review. Save the capture or link again to apply it.
3. Confirm the mask and click **Apply to mask**. Local writes are sequential. If Classic reports a partial change, inspect the mask and History before trying again.

### Presets and Studio files

Under **Develop → Presets**, load the catalog, search by group or preset name and choose a preset. Pin frequently used entries locally. To repair a missing pin, load a complete list, choose the old pin and a replacement, then confirm the change. Applying a preset requires a linked selection. If Lightroom reports Amount, verify the current preset in Classic, check the box and apply the adjustment within the short window shown by the app. The client allows up to 11 seconds to stay within the host’s 12-second limit. The plug-in checks the ID and prior amount.

Use **Studio → Files** to export or review a schema 1 Studio profile from the Mac or Rust edition. Choose All, Recipes, Pins, Shortcuts or Preferences. Only the selected section is replaced when importing a section. Review the counts before confirming. One previous library is available in memory until a subsequent change or restart. Up to 100 saved recipes and 100 preset links are supported. Lightroom preset files, photos and credentials are excluded. Studio saves separately from the main profile in rust-studio.json. Legacy Studio preferences are retained. The color pad uses speed, right-button acceleration and reverse scroll from that profile.

## Updates

Open **Settings → Updates → Check now** to compare recent public GitHub releases with this build. Choose Stable for final releases, Beta for those plus betas and release candidates, or Alpha for all three channels. The default follows the build. This choice is local and does not downgrade the installed app. Turn on **Check GitHub at startup** to check automatically outside safe mode. This local preference stays out of exported profiles. The app checks for a matching platform asset with a GitHub SHA-256 digest. When an update is available, follow the download link, enter the path to the saved archive and choose **Verify download** before extracting it. Installation remains manual. The checksum confirms the bytes match the release. It cannot establish publisher identity.

## Build and verify

Use a current stable Rust toolchain. Linux builds need pkg-config and ALSA development files (libasound2-dev on Debian and Ubuntu). The packaged Linux app requires libasound.so.2 and glibc 2.39 or newer. MIDI device discovery needs an accessible ALSA sequencer. Run these commands in the repository root.

    cargo build --locked --release
    cargo test --locked --all-targets
    cargo build --locked --release --bin huefletch

The test suite exercises 500 edits and readbacks plus Studio operations with a Rust protocol peer. CI repeats these cases against an external Adobe SDK simulator in a separate job. See README.md for packaging instructions. The --review FOLDER option renders offline screenshots and quits. See .github/workflows/rust.yml for platform packaging.

## Port status

This alpha covers Light, Presence, Portrait, Landscape, Curve, Mixer, Grading, Presets, Mask, Mask detail, Crop, Remove and Library, with local XMP export and explicit bridge connections. Some host commands need newer Classic SDKs. Preset application changes the linked photo. Verify results in the History panel.

The Rust gesture engine runs the 75 shared gesture cases. It also exercises held keys against a simulated foreground window on every runner. Native packaging compiles the actual adapters. The automated tests do not drive a real copy of Lightroom Classic.

Remaining gaps include verification of Import window detection, arbitrary keystroke synthesis, pointer restoration, complete native shortcut and legacy profile coverage, automatic installation of updates, production signing, platform accessibility checks and real Classic verification. The shared Rust interface does not reproduce the native menu bar, tray or all platform-specific onboarding. The shared Get started guide is available on every platform.

Based on Huefletch Classic and Lumerist. Distributed under GPLv3. The bundled Inter font uses the SIL Open Font License.
