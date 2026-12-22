# Huefletch Rust desktop alpha

Use `cargo run --locked` to start the cross-platform Rust app. See [the Rust guide](docs/RUST.md) for setup, supported workflows and limitations. The following instructions describe the legacy editions.

# Huefletch Classic

A desktop companion for Adobe Lightroom Classic. [Download the desktop preview](https://github.com/a45674567/huefletch/releases) or [check the build results](https://github.com/a45674567/huefletch/actions).

| Desktop | Features | Installation |
| --- | --- | --- |
| Windows 10/11 | WPF, Lightroom-scoped global shortcuts, keymaps, macros, HUD and Studio | Choose x64 or Arm64. Run the per-user installer or extract the entire portable ZIP. |
| Linux | GTK 4 and Libadwaita preset editor, offline XMP export and remote Lightroom controls via a forwarded bridge | [Linux package and connection guide](Linux/README.md) |
| macOS 14+ | SwiftUI, Lightroom-scoped global shortcuts, keymaps, macros, HUD and Studio | Use the universal ZIP for Intel and Apple silicon. |

This development preview uses manual updates. Work with a disposable test catalog. Windows binaries are unsigned and the Mac app is ad hoc signed without notarization.

## Windows setup

1. Quit Lightroom Classic, Lumerist and previous Huefletch versions. Run the installer or open Huefletch.exe from the extracted folder. The .NET runtime is included.
2. Check the plug-in in the setup guide. The installer can add it automatically. Restart Lightroom Classic, verify it in Plug-in Manager and enable Shortcuts.
3. Open one test photo in Develop, disable Auto Sync and exit Masking. Hold Q and scroll for Exposure. Shift selects the alternate step. Change assignments on the Develop and Library pages. Access Studio from General or the tray.

Build Windows packages from a clean checkout with .NET 10 and Inno Setup 6. Run `dotnet test Windows -c Release` and then `./Scripts/build-windows-installer.ps1` in PowerShell. On Linux run `python3 Linux/test_core.py` and `python3 Linux/build.py` with dpkg-deb available.

## First launch on macOS 14 or later

See the [Mac editing panel guide](docs/MAC-EDITING-PANELS.md) for Release Candidate 1 installation, rollback, diagnostics, safe startup, MIDI controller support, Focus Dial, panel profiles, radial menus, workspace shortcuts, accelerated Dial Keys and precision editing.

1. Quit Lightroom Classic and other shortcut utilities for Lightroom. Install only one Huefletch edition. Move the extracted Huefletch.app to Applications. macOS may block an ad hoc build. Review the source and signature before deciding whether to open it. Keep Gatekeeper enabled.
2. Open Huefletch and install the bundled Lightroom plug-in through the first-run guide or **General → Lightroom plug-in**. Restart Lightroom Classic. Confirm the plug-in is enabled in **File → Plug-in Manager**.
3. Turn on **Shortcuts** in Huefletch and grant the installed app permission in **System Settings → Privacy & Security → Accessibility**. You may need to grant permission again after a rebuild.
4. In a test catalog, select one photo in Develop. Turn off Auto Sync and exit Masking. With Lightroom in front, hold Q and scroll to adjust exposure. Shift or the right mouse button selects the alternate step. Release Q to finish. Confirm Q types normally in a text field and another application. Disable Shortcuts to stop the event monitor.

Huefletch Classic is based on [Lumerist 0.9.3 by ziago and contributors](https://github.com/ziago/Lumerist/tree/35bc0167eb85e31a9334531f6d68c88dd5ea3f04). The source includes the GPLv3 license and bundled font licenses.

## Building the Mac app from source

Use a Mac with Xcode 16 or later, a Swift 6 toolchain and Python 3. From the project directory run

```sh
HUEFLETCH_SIGN_IDENTITY=- zsh Scripts/build-macos-app.sh --universal --output "$PWD/build/full-mac"
bash Scripts/package-full-mac.sh
```

The packaging script checks the signature and both architectures before and after extraction. The ZIP and SHA-256 checksum are in `build/download`. GitHub Actions also runs the keyboard and bridge tests. Testing the event tap with Accessibility permissions and a real Lightroom session requires an interactive Mac.
