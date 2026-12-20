# Huefletch Classic for Mac

A SwiftUI keyboard and pointer companion for Adobe Lightroom Classic. Use dial keys, nudges, commands and macros with Lightroom in front. The app includes a floating Studio panel, a keymap editor and the Lightroom plug-in.

[Releases](https://github.com/a45674567/huefletch/releases) · [Mac builds](https://github.com/a45674567/huefletch/actions/workflows/full-mac.yml)

## Universal preview

The Mac app targets Apple silicon and Intel on macOS 14 or later. Development builds are ad hoc signed and have no Apple notarization. Test with a disposable catalog and copies of photos before using the preview for real work.

## First launch on macOS 14 or later

1. Quit Lightroom Classic and other shortcut utilities for Lightroom. Install only one Huefletch edition. Move the extracted Huefletch.app to Applications. macOS may block an ad hoc build. Review the source and signature before deciding whether to open it. Keep Gatekeeper enabled.
2. Open Huefletch and install the bundled Lightroom plug-in through the first-run guide or **General → Lightroom plug-in**. Restart Lightroom Classic. Confirm the plug-in is enabled in **File → Plug-in Manager**.
3. Turn on **Shortcuts** in Huefletch and grant the installed app permission in **System Settings → Privacy & Security → Accessibility**. You may need to grant permission again after a rebuild.
4. In a test catalog, select one photo in Develop. Turn off Auto Sync and exit Masking. With Lightroom in front, hold Q and scroll to adjust exposure. Shift or the right mouse button selects the alternate step. Release Q to finish. Confirm Q types normally in a text field and another application. Disable Shortcuts to stop the event monitor.

Huefletch Classic is based on [Lumerist 0.9.3 by ziago and contributors](https://github.com/ziago/Lumerist/tree/35bc0167eb85e31a9334531f6d68c88dd5ea3f04). The source includes the GPLv3 license and bundled font licenses.

## Building from source

Use a Mac with Xcode 16 or later, a Swift 6 toolchain and Python 3. From the project directory run

```sh
HUEFLETCH_SIGN_IDENTITY=- zsh Scripts/build-macos-app.sh --universal --output "$PWD/build/full-mac"
bash Scripts/package-full-mac.sh
```

The packaging script checks the signature and both architectures before and after extraction. The ZIP and SHA-256 checksum are in `build/download`. GitHub Actions also runs the keyboard and bridge tests. Testing the event tap with Accessibility permissions and a real Lightroom session requires an interactive Mac.
