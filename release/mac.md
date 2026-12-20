## Huefletch Classic 0.10.0 Preview 2

Download **Huefletch-Full-Mac-Universal.zip** below for Apple silicon and Intel Macs running macOS 14 or later. The app includes the Lightroom Classic plug-in.

- Use dial keys, nudges and macros while Lightroom Classic is in front. The global event monitor requires macOS Accessibility permission.
- Open Studio from the Lightroom menu or the menu bar extra to work with grading, mixer, crop and slider controls.
- Follow the native Setup Guide to check the plug-in, connection, permission and first adjustment.

### First launch

1. Quit Lightroom Classic and any earlier installation of Huefletch or Lumerist. Unzip the download and move Huefletch.app to Applications.
2. Open Huefletch. Install the plug-in through the Setup Guide and start Lightroom Classic. Ensure only one copy of the plug-in is enabled.
3. In System Settings → Privacy & Security → Accessibility, allow Huefletch. Turn on Shortcuts.
4. Try a copy of a test photo in Develop with Auto Sync off. Hold **Q** and scroll to change Exposure. Add Shift for a larger step.

### Verification and limitations

This development preview is **ad hoc signed**. It has no Apple Developer ID signature or notarization. Gatekeeper may block it. Check the source and checksum before opening. Do not disable Gatekeeper. Updating an ad hoc build may require granting Accessibility access again.

The build checks both architectures, the packaged signature, the SwiftUI and input APIs, and the bundled plug-in. The interactive Accessibility prompt and editing of a live Lightroom catalog have not been tested. Use a test catalog and back up profiles before import. Updates are manual.

Run `shasum -a 256 -c SHA256SUMS.txt` with both downloads in the same directory to verify the ZIP.

Based on [Lumerist 0.9.3](https://github.com/ziago/Lumerist/tree/35bc0167eb85e31a9334531f6d68c88dd5ea3f04) by ziago and contributors. Licensed under GPLv3.

[GitHub Actions build 3](https://github.com/a45674567/huefletch/actions/runs/50696690267) used Xcode 16.4 on macOS 15. Both CPU slices were verified again after ZIP extraction.

**SHA-256**
`d5e189fbb5286c344779608cd678116166016a0a76b26ff9c87d91ae1e6a232f`
