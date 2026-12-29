# Huefletch · Trackpad editing roadmap

**Recommendation** — Choose an adjustment with a vertical stroke. Lift. Make a horizontal stroke to edit it. The new value stays where the finger stops. Keep one job per stroke and show which control is selected throughout.

For example, start in Light with Exposure selected. Move down two stops to Highlights. Lift and drag left to recover bright detail. Lift again and use the top edge to fine-tune Highlights. An upward stroke returns to Contrast. No pointer positioning over individual sliders is required.

## 1. Interaction model

| Gesture start | Direction | Result | Default |
|---|---|---|---|
| Bottom strip | Left / right | Decrease / increase the selected slider using its normal step | On in the pad |
| Right strip | Up / down | Previous / next visible adjustment, stopping at the ends | On in the pad |
| Top strip | Left / right | Precision editing with three times the travel per step | On in the pad |
| Left strip | Up / down | Optional previous / next saved panel, preview until lift | Off |
| Center of the on-screen pad | Dominant horizontal or vertical | Adjust or select, locked until release | On in the pad |
| Center of a physical trackpad | Any | Ordinary macOS pointer and gestures | Always reserved |
| Corners, taps, second finger, palm, uncertain diagonal | Any | No new command | Always reserved |

The physical feature is opt-in. A left-handed preset mirrors the two vertical edges. Direction follows finger movement independently of natural scrolling. No editing inertia, wrapping, implicit reset, photo navigation or automatic tool activation. Existing arrow keys, mouse, MIDI and slider controls remain available.

**Practice now** — In offline Light, click **Practice pad** under the sliders. Press and drag inside the displayed pad with a mouse or trackpad. The center works in either direction. Lift before changing axes. Choose **Show sliders** to return. Practice uses the existing local adjustments and XMP export. Connecting closes the pad. This prototype does not inspect raw device contacts or require extra permissions.

## 2. Implementation sequence

| Stage | Deliverable | Acceptance gate | Estimated effort |
|---|---|---|---|
| A · Shared prototype | Rust gesture recognizer and offline surface for current slider layouts. Keyboard and pointer alternatives. | Unit traces and a packaged test confirm that vertical movement only selects, precision is slower, and a diagonal cannot move two controls. | Included in this development build |
| B · Mac feasibility | Separate opt-in Mac test build with device selection, a live contact visualizer, calibration and permission diagnostics. Test built-in and external Magic Trackpad devices. | Correctly identify one physical pad, reject auxiliary sensors, survive unplug and sleep. If capture fails, retain the on-screen pad. | 1–2 engineer-weeks |
| C · Shadow mode | Run the classifier over real input with a non-interactive HUD, no Lightroom writes. Record aggregate counts only. Add edge width, handedness, sensitivity, typing delay and an immediate pause control. | No accidental activations in a 30-minute mixed typing, clicking, scrolling and pinch test on each reference device. At least 95 of 100 deliberate strokes classified correctly per axis. | 1–2 weeks |
| D · Linked editing | Enable the on-screen pad first against a linked test photo. Then allow the physical edges only over the verified Classic canvas. Start with Light and Presence. | Confirm selection, value, History and cancellation for every test. Zero wrong-target, duplicate or unintended edits across the release matrix. | 2–3 weeks |
| E · More workspaces | Add custom layouts, HSL, color grading and mask controls independently. Add the optional panel switcher and per-setup gesture preferences. | Exact channel, grading range or mask must be known. Changing context unlinks. Disable unavailable axes. | 2–3 weeks |
| F · Platform rollout | Ship the shared focused pad across platforms. Evaluate supported Windows Precision Touchpad input and Linux compositor APIs separately. | Advertise physical edges only on systems with reliable contact origin, device identity, focus and cancellation. Test X11 and Wayland independently. | 1–2 weeks for evaluation |

The remaining stages total 7–12 engineer-weeks with hardware access. They exclude access delays and new OS driver development. Prioritize stages B–D over adding more gestures. Do not hold the underlying keyboard and slider release for private API support.

## 3. Technical design

Use the [EdgePad detector](https://github.com/forkiron/EdgePad/blob/8e392c6f4a08afabe3fda4946270abf724bdd3a0/Sources/EdgeDetector.swift) as the reference for contact recognition. Its [Mac capture layer](https://github.com/forkiron/EdgePad/blob/8e392c6f4a08afabe3fda4946270abf724bdd3a0/Sources/MultitouchCapture.swift) relies on Apple's undocumented MultitouchSupport framework. EdgePad is an executable Swift app. Keep Huefletch in Rust. If adapting any implementation, retain [Thomas Lenh’s MIT copyright and license](https://github.com/forkiron/EdgePad/blob/8e392c6f4a08afabe3fda4946270abf724bdd3a0/LICENSE) in source and distributions. No EdgePad code, installer, media controls or tracking of other application content is needed for the current prototype.

**Data flow**

1. Start with the on-screen pointer adapter. A later native sampler accepts one explicitly selected device. Convert to normalized coordinates with the origin at top left. Preserve touch identity, phase, monotonic time and available palm indicators. Deliver immutable samples through a bounded buffer to the UI thread. Cancel on overflow, dropped contact, stale frame or device replacement. Do not store a contact history.
2. Use the shared Rust recognizer in `src/pad.rs`. For physical input, only accept a single contact that began in an enabled strip. Start at 10% edge width, allow drift up to 18%, suppress post-typing starts for 300 ms and ignore movement below 1.5% of the relevant dimension. Require at least a 1.5:1 dominant axis in physical units. Correct for aspect ratio before comparing directions, then use normalized travel to determine step counts. Discard ambiguous starts, never reclassify an active gesture. Tune with actual hardware before freezing these defaults.
3. Emit only **Select** or **Adjust**. Accumulate relative distance, consuming 12% of height per selection, 3% of width per normal step and 9% per precision step. Drop fractional travel on reversal. Clamp to actual parameter limits. Never let a precision modifier increase an increment. Keep a value unchanged if the SDK cannot resolve a smaller increment.
4. Surface the active panel, parameter, current value, step and pending status in the existing readout. Provide a high-contrast mode, labelled controls and screen-reader announcements on selection and confirmed value changes. Cancel on Escape, pointer loss or loss of focus. Keep taps and multitouch gestures native.
5. Before live edits, bind the gesture to its original device, foreground window, panel, control and selection ticket. Require explicit arming, an idle linked panel and an eligible foreground context. Stop on a change of workspace, photo, mask, focus, editing source or permission. No silent relinking. Leave Library, Import, Remove, modal windows, text fields, menus and unsupported crop geometry inactive.
6. Use the existing protocol 5 panel edit path. Allow one request outstanding and one coalesced value for the same target. On a normal lift, flush a valid final value only once. On cancellation, discard unsent values. Never retry an uncertain write. Confirm the final value from Classic before starting a new target. Show the last confirmed value if the host rejects an edit.
7. Keep the raw Mac backend isolated from the normal build. Verify ordinary pointer motion and conflicting OS gestures on real hardware. If input cannot coexist safely, leave physical control disabled and offer the focused surface. If EdgePad itself is running, advise users to disable overlapping edges. Avoid OS-wide scroll or key simulation, broad input permissions, and hidden global capture.

## 4. Usability and release tests

- Ask photographers to set Exposure, reduce Highlights, raise Shadows and return to Exposure without looking down. Compare task time, unintended selections and corrections with the same keyboard sequence. Target at least 20% lower median completion time with no increase in errors.
- Replay slow, fast, reversed, short, diagonal, corner and palm traces. Test one edge at a time, natural scrolling in both settings, high display scaling, cursor crossing monitors and two connected trackpads.
- Check an actual disposable catalog with Auto Sync off. Change photo or mask mid-stroke, open a text field, disconnect, suspend and wake. A local mask movement must never become a global adjustment.
- Measure local p95 feedback below 32 ms and ordinary slider acknowledgements below 120 ms on named test devices. Measure remote Linux separately. Run a 60-minute active stress test with bounded memory and matching final readback.
- Roll out first to internal practice, then an opt-in Mac preview, then linked editing on verified systems. Provide independent controls to disable physical capture and live writes. Retain settings and keyboard behavior when the feature is disabled.

## 5. Later experiments

Try a dedicated color-grading mode with a separate two-axis disc only after deliberate activation. Compare a left-edge panel switcher with a favorites list. Evaluate haptic selection ticks where supported. Avoid binding deletion, preset application, reset, ratings or photo switching to unconfirmed edge gestures.
