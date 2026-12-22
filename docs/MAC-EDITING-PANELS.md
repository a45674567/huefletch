# Huefletch for Mac · Preview 12

## Install and connect

1. Quit Lightroom Classic and any running copies of Huefletch. Unzip the universal app and move it to Applications. Preview builds use an ad hoc signature and have no Apple notarization. Keep macOS security protections enabled.
2. Open Huefletch. In General, install or reinstall the bundled Lightroom plug-in while Classic is closed. Restart Classic and check that Plug-in Manager reports Huefletch 0.10.0-preview.12. The Mac app's short version is 0.10.0.
3. Use a disposable catalog with one selected photo and Auto Sync off. For global Dial Keys, enable Shortcuts and grant macOS Accessibility access. The slider controls work independently of the global keyboard monitor.
4. Choose Lightroom → Open Editing Panel from Huefletch or press Option-Command-B while Huefletch is active. You can also use the menu bar icon or Floating panels.

## Use a layout

- In Develop, choose Basic, Portrait or Landscape and click Link Selection. Drag a slider, scroll over its track, use Shift for the alternate step or click the reset arrow. Slider changes apply to the linked photo. Unlinking leaves those edits in place.
- Open Masking and select a finished mask. Link again to adjust mask-specific controls. Changes in photo, tool, mask or layout require a fresh link. If the session expires after a minute without edits, check the selected photo and relink.
- In Crop, use the ratio buttons or link the angle slider. The plug-in restricts ratios for rotated crops. In Remove, choose a mode and finish the operation on Lightroom's canvas. Removal features depend on host support.
- In Library, flag, rate and navigate the current selection. These buttons operate directly in Lightroom. Check your selection before using them.
- The pin keeps the current workspace visible. Incompatible controls are disabled until Lightroom returns to that workspace. Unpin to resume following the current tool.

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
