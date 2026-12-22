# Huefletch for Mac · Release Candidate 1

## Install and connect

1. Quit Lightroom Classic and any running copies of Huefletch. Open the DMG and drag Huefletch to Applications, then eject the disk image. If using the ZIP, extract it and move the app to Applications. Keep the previous app somewhere separate until you finish testing. RC1 is ad hoc signed and lacks Apple notarization. Keep macOS security protections enabled.
2. Open Huefletch. In General, install or reinstall the bundled Lightroom plug-in while Classic is closed. Restart Classic and check that Plug-in Manager reports Huefletch 0.10.0-rc.1. The Mac app's short version is 0.10.0.
3. Use a disposable catalog with one selected photo and Auto Sync off. For global Dial Keys, enable Shortcuts and grant macOS Accessibility access. The slider controls work independently of the global keyboard monitor.
4. Choose Lightroom → Open Editing Panel from Huefletch or press Option-Command-B while Huefletch is active. You can also use the menu bar icon or Floating panels.

## Upgrade and restore the Lightroom plug-in

- With Classic closed, open **General → Lightroom plug-in**. Automatic plug-in updates are on by default. Huefletch upgrades recognized older builds, including unmodified Preview 19. Custom files, symlinks and unknown versions require a manual install. In Safe Mode automatic updates are suspended.
- Huefletch checks the replacement before exchanging it with the installed copy. The previous copy goes to `~/Library/Application Support/Huefletch/plugin-backups` outside Lightroom’s Modules folder. Replacement requires a volume supporting atomic file exchange, such as APFS, with the backup and plug-in on the same volume.
- To roll back, close Classic. Choose **Manage Backups**, check the version and date, then choose **Restore**. A restore saves the current plug-in and switches off automatic plug-in updates. Reopen Classic and check the loaded version in Diagnostics. An older restored plug-in may show a version difference. If needed, quit both apps and use the corresponding earlier app.
- Only verified builds appear in the restore list. Show in Finder lets you inspect all backups, including custom versions. To return to RC1, quit Classic and click Update in General. Turn automatic plug-in updates back on when ready. Restoring a plug-in does not change your photos, catalog or keyboard profiles.

## Diagnostics and Safe Mode

Open Lightroom → Diagnostics in Huefletch, or choose Diagnostics from the menu bar icon.

- **Overview** compares the plug-in installed on disk with the app and separately checks the version running inside Classic. With a connection, the overview sends a read-only ping every ten seconds. Check Now refreshes the installed status and requests a ping. Wait three seconds before retrying an unanswered check. Older protocol 5 builds may respond without a version. To update, quit Classic, install the bundled plug-in in General, reopen Classic and check again.
- **Timing** measures the interval from sending a request through receiving a matched reply in Huefletch. Median and 95th percentile cover the last 256 accepted replies with a parameter. Lightroom can merge adjustments. These numbers exclude time before dispatch and do not measure image rendering. Reset Statistics clears measurements, pending checks and test counts.
- **Input Test** works offline. Click the test area, tap and hold keys, then scroll inside it. Escape leaves the test. Only counts are kept. Global shortcuts need Accessibility permission and separate testing in Classic. For a MIDI dial, open Practice and select an input. Keep Live off while testing.
- **Report** freezes the JSON shown on screen until you refresh it or leave the tab. Export Report saves it to the file you choose. No upload occurs. The report includes app, system and plug-in versions, connectivity, permissions and counts. It omits paths, key contents, device names, logs and photo details.
- **Safe Mode** opens after an unfinished session, including force quit or power loss. Hold Shift when opening a fully quit Huefletch to request it manually, or use the --safe-mode launch argument. It leaves the bridge, global shortcuts, live MIDI and automatic plug-in updates off. Review diagnostics, then click Resume Normally to start the usual services. Quitting normally clears the recovery flag. Saved mappings are preserved.

## Use a layout

- In Develop, choose Basic, Portrait or Landscape and click Link Selection. Drag a slider, scroll over its track, use Shift for the alternate step or click the reset arrow. Slider changes apply to the linked photo. Unlinking leaves those edits in place.
- Open Masking and select a finished mask. Link again to adjust mask-specific controls. Changes in photo, tool, mask or layout require a fresh link. If the session expires after a minute without edits, check the selected photo and relink.
- In Crop, use the ratio buttons or link the angle slider. The plug-in restricts ratios for rotated crops. In Remove, choose a mode and finish the operation on Lightroom's canvas. Removal features depend on host support.
- In Library, flag, rate and navigate the current selection. These buttons operate directly in Lightroom. Check your selection before using them.
- The pin keeps the current workspace visible. Incompatible controls are disabled until Lightroom returns to that workspace. Unpin to resume following the current tool.

## MIDI controllers

Open **Floating panels → MIDI controller → Set Up MIDI** or **MIDI Controller** in the menu bar. This optional input works with a device that appears as a MIDI source in macOS. It requires a relative Control Change (CC) encoder. Absolute knobs, jog wheels that only send scroll events and proprietary controller protocols are unsupported. If the same device also emulates keys or a mouse, disable those outputs for the mapped controls to avoid double edits. MIDI mode itself does not require keyboard Accessibility access.

1. Choose the input. If you plugged it in after opening the window, click Refresh. Only the selected input is monitored.
2. Select the encoder format in the controller software and Huefletch. For a single backward and forward tick, two’s complement sends 127 and 1, binary offset sends 63 and 65, and sign and magnitude sends 65 and 1. Use Reverse if necessary. Keep acceleration below nine ticks per message.
3. Click Learn beside Turn dial. Turn the encoder one tick. Optionally learn Previous slider, Next slider and Switch step size with distinct momentary buttons. Send Note On and Note Off, or a nonzero CC press and a zero CC release. The channel, group and control number identify each assignment.
4. Test both directions in Practice. Check the displayed value moves by the expected amount and returns to its starting point. Practice uses sample values even when Lightroom is connected. Click **Enable Live Input** only after verifying your mappings.
5. Close the setup window, return to Lightroom Classic and link a layout with sliders. Click the dial icon in the editing panel or use a learned Next or Previous button to select a target. Turn the dial while Lightroom Classic is frontmost. The linked slider, step sizes and target checks are shared with Focus Dial.
6. Choose **Stop MIDI Input** in the menu bar to stop. Closing the window in Practice disconnects the input. Closing it after enabling live input keeps listening for this session. Unplugging the controller or quitting Huefletch stops input. To reconnect, select the input and practice again. Assignments are saved locally by MIDI source ID and are separate from exported panel profiles.

If a burst is discarded or the input goes offline, check the last adjustment in Classic before reconnecting. The setup window only reads MIDI and never sends data to a device.

## Focus Dial

Use **Floating panels → Focus Dial → Assign Keys**. In Develop, Masking or Crop, assign Decrease and Increase to the two directions of a programmable dial, then assign Previous slider, Next slider and Switch step size as needed. You can use a keyboard alone. Nothing is assigned by default. The practice panel uses simulated Basic values. Click its buttons to try changing the target and the step without a connection.

For an external controller, use its own software to send one distinct key press and release per tick. Disable repeated keys, acceleration and any simultaneous scroll or Lightroom command for those directions in the controller software. Huefletch reads keyboard events through its existing monitor. It does not connect to the device directly. Enable Shortcuts and grant macOS Accessibility permission for keyboard control. The on-screen buttons work independently.

1. In Lightroom Classic, select a single photo and return to Develop. Open a layout with sliders and choose **Link Selection**. Wait for values to appear.
2. Click the dial symbol beside Unlink or use Next slider to select the first slider. Previous slider starts at the last. The arrows cycle through the layout in order, including the individual axes in color groups and detached rows. Navigation alone sends no edit.
3. Turn the dial or click **−** or **+**. Each tick uses that parameter’s configured step. Click the step size or use Switch step size to alternate between the two configured amounts. The swap setting is respected. Wheel acceleration does not multiply these ticks. Use Enter value for precision on the selected parameter.
4. Click the dial symbol again to clear the target. Unlinking, a layout switch or selecting another color channel also clears it. Wait for edits to settle before switching. After a selection change, relink and select a target again.

Focus Dial keys are shared with the workspace shortcut conflict checker and saved in panel profiles. They do not use radial menu positions. Choose **Clear Dial Keys** to clear just the five Focus Dial assignments in that workspace. Save each workspace before changing to another. Use Preview 17 or later to import profiles containing these keys.

## Panel profiles

Open **Panel Profiles** from the Huefletch menu bar or choose **Floating panels → Manage Profiles**. Select **Current setup → Save As** to keep a named copy. For example, save a Library setup for culling, then arrange your Color and Tone Curve panels for retouching and save a second copy. Each profile is a snapshot. Later changes do not overwrite saved copies. Keep up to 12 profiles on this Mac.

Choose a profile and expand a workspace to review its layouts, detached controls (↗), eight radial actions, menu key and individual shortcuts. The summary also shows which layout is selected per workspace, whether a workspace is pinned and the acceleration settings for panel scrolling and Dial Keys. A warning triangle indicates a shortcut to review. Conflicting assignments stay suspended while a main keymap binding takes priority.

Close the layout, radial menu and precision editors before choosing **Apply Profile**. Applying replaces these settings including Focus Dial keys, closes the wheel and unlinks the current selection. Wait for any pending Lightroom edits to finish first. To undo, select **Previous setup → Apply Profile**. This backup survives restarting the app and is replaced on each switch. Deleting a saved profile leaves the live setup unchanged.

**Export** writes a panel JSON file. **Import** opens one for review without applying it. Imported shortcuts start unchecked. Check the box to include them when saving, exporting or applying. Leaving it unchecked clears all radial and Focus Dial shortcuts in the resulting setup. Main keymaps, macros, preset favorites, display coordinates, photos, live connections and macOS permissions are separate. Use General for the main keymap.

## Radial menu and workspace keys

Open **Floating panels → Radial menu → Customize**. The five workspaces are Develop, Masking, Crop, Remove and Library. Select a position on the wheel to find its row, then choose an action in the menu beside it. The first row is at the top and the others run clockwise. The editor shows a preview. Clicking it never edits a photo.

Click **+** next to Open or close menu to record a shortcut for that workspace. Record keys beside individual actions to run them directly, even when the wheel is closed. Use a single key with optional Shift, Control, Option or Command. Escape cancels recording and Delete clears a shortcut. Keys are optional and start unassigned. Save each workspace before switching. These preferences are local to this Mac and separate from exported keymaps.

Huefletch blocks conflicts with other radial assignments, Dial Keys, Nudge Keys, Command Keys and system keys in the same scope. A Lightroom or macOS warning is advisory. Shortcut detection cannot cover every operating system or third-party shortcut. If a later keymap change introduces a conflict, the main keymap wins and the affected workspace shortcut is suspended. Reopen Customize to see and resolve it.

With Lightroom connected, use **Option-Command-R** in Huefletch or choose Radial Menu from the menu bar. For direct use inside Lightroom, enable Shortcuts, grant Accessibility permission and press your assigned workspace key. Click a sector to run its action. Click the center to dismiss. A tool change or a 15-second timeout also closes the menu. Unpin a different editing workspace before running actions. Library ratings and flags affect the current selection. Use a test catalog and inspect the selection first.

## Accelerate Dial Keys

Under **Mouse & Trackpad → Wheel**, enable Accelerate Dial Keys to double the step after three rapid ticks and triple it after six. The first two ticks, a direction reversal, or a pause use the base step. Hold Shift or the right mouse button for fixed alternate steps. This setting starts off and is independent of acceleration on the floating sliders. Arrow keys and dragging keep their existing behavior.

## Tone Curve and comparison

In Develop, choose **Tone Curve** and link one photo. Drag up or down inside a region or use the sliders for Shadows, Darks, Lights and Highlights. The region under the start of a drag stays active. Click a reset arrow to reset just that region. The graph illustrates the four parametric values. Use Lightroom to judge the image and to edit individual RGB points or region boundaries. The curve takes four control slots and can be detached or added to a custom Develop layout. Remove individual Curve sliders before adding the group.

On any linked Develop layout, **Before**, **After** and the two split buttons switch [Lightroom’s native view](https://archive.stecman.co.nz/files/docs/lightroom-sdk/API-Reference/modules/LrApplicationView.html). After returns to the edited loupe view. Before uses the comparison state stored by Lightroom. These controls neither undo edits nor save a snapshot at link time.

## Precise values and keyboard control

Click a numeric readout on a linked slider, color axis or curve region. You can also press **Option-Command-E** with Huefletch active. A separate window takes focus for typing. Enter a number within the displayed range. Up and Down nudge the draft using your configured steps. Hold Shift for the alternate step. Command-[ and Command-] move to the previous or next control when the draft is unchanged. Revert discards the draft. Return applies the value once. Escape cancels. The plug-in checks the original value and photo link before writing. If either changes, reopen the editor. Lightroom can round a value to the nearest supported increment.

In Develop → Commands you can assign **Open Editing Panel**, **Link or unlink selection**, **Enter precise value**, **Next editing layout** and **Previous editing layout**. These Mac actions have no default global bindings. The two layout commands cycle within the current workspace and clear the old link. Existing Before and After view commands use the guarded link when a Develop panel is active. Global Command Keys require Shortcuts and macOS Accessibility permission. Typing in the value window uses local controls.

## Presets and favorites

In Develop, choose **Presets** and click **Link Selection**. Refresh the list after adding presets to Lightroom. Scroll the list, jump to a folder, or use the up and down buttons. Selecting a row leaves the photo alone. The star adds or removes that preset in the existing Palette favorites. The Favorites filter uses the Palette order and skips unavailable presets. If Lightroom returns a partial list, some favorites may be missing.

Check the selected name, then click **Apply** once. Applying edits the linked photo. The panel prevents a second application of the same preset until you apply another or relink. Lightroom may apply a preset without exposing its Amount slider. If available, check that Lightroom still shows the same active preset and Amount, tick the confirmation box, adjust the slider and click **Set Amount**. Slider movement alone does not write to Lightroom.

Amount uses Lightroom’s reported range and is available for 12 seconds after application or a successful Amount change. Other linked slider edits end that window. The SDK cannot reliably identify the active preset after outside edits. If the preset changes in Lightroom, leave Amount alone. After an interrupted operation, inspect the result before repeating it.

## Composition

Open Crop in Lightroom, choose **Composition** and link the photo. Start with Zoom in to make room around a full-frame crop. Use the eight arrows to move the crop rectangle. The center button recenters it without changing its size. Choose 1%, 5% or 10% for the step. Pan uses a fraction of the original frame, while zoom uses a fraction of the current crop. Movement stops at the image edges.

Ratio and framing buttons in this layout use the same selection link. The angle slider can straighten the photo, but moving or resizing a rotated rectangle requires Lightroom. Some orientations cannot use ratio controls. If you change the crop directly in Lightroom, relink before moving it again. Crop edge writes are sequential and Lightroom may apply only some of them if interrupted.

Both new groups can be detached. Each takes three of the six available slots. Existing layouts are preserved. At the 40-layout limit, use Edit Layouts to add a group to an existing layout with sufficient room.

## Color Mixer and Color Grading

In Develop, choose **Color** and click **Link Selection**. The eight swatches select the red, orange, yellow, green, aqua, blue, purple or magenta channel. The checkmark and name identify the active channel. Adjust hue, saturation and luminance independently. Select Shadows, Midtones, Highlights or Global to grade the image. Drag around the wheel to change hue and outward for stronger saturation. The center removes saturation. Use the three sliders for precise changes, including luminance. Each reset arrow affects one axis.

Switching a channel or tonal range reads the current selection without applying an edit. Wait for edits to settle before switching. Hue and saturation writes run in sequence. If interrupted, inspect the photo before relinking because the first change may already have taken effect. For unavailable controls, confirm you are in Develop with a supported color photo and the current plug-in.

Detach either group to keep it beside the image. Color Mixer and Color Grading each use three of a layout’s six slots. Add Blending or Balance to a custom layout with spare slots. Your last channel and range are saved per layout. If all 40 layouts are in use, make space in an existing Develop layout and add a color group manually.

**Floating panels → Accelerate scrolling** is off by default. When enabled, quick repeated wheel or trackpad steps over a panel slider increase up to threefold. Pausing, reversing direction or holding Shift returns to fixed steps. Global Dial Keys keep their own settings.

## Customize

Choose Edit Layouts in Floating panels or use the sliders icon at the top of the panel. Choose a workspace and a layout. Duplicate to start a new layout, rename it, change its controls and use the arrows to set their order. Save selects it for that workspace. Each layout holds one to six control slots. The last layout for each workspace is kept.

The arrow beside a row opens it in a separate floating window. Drag its title bar to move it or put it on another display. Click the inward arrows to return it, or Dock All in the main panel. Closing the main panel hides the detached windows. Opening it again restores the arrangement. Layouts are local to this Mac.

## Real-device checks

Verify that switching tools alone never alters the image. Test the wheel over a detached slider, then compare a change made in Lightroom with the panel readout. Switch photos or masks mid-gesture and confirm no further edits reach the new selection. After an interrupted edit, inspect the photo before repeating it. The automated tests use simulated Lightroom responses.
