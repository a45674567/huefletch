## Windows and Linux stability fixes in Preview 9

- Windows drops pending macro steps, adjustments and stale replies when reconnecting. The input hook now has a startup timeout and cleans up on its own thread.
- Windows guards against stale edits in the macro and Palette lists, invalid recipe numbers and extreme adjustment values.
- Linux Studio interrupts pending bridge reads on close, handles profiles off the WebKit UI thread and ignores callbacks after windows close. Invalid numbers and deeply nested settings are rejected.
- The universal Mac app includes the Preview 8 stability fixes and is rebuilt from the same revision.

## Choose a download

| Platform | Package |
| --- | --- |
| Windows 10/11, Intel or AMD | **windows-x64-setup.exe** or the portable **windows-x64.zip** |
| Windows 11 on Arm | **windows-arm64-setup.exe** or the portable **windows-arm64.zip** |
| Linux, Ubuntu 24.04 or Debian 13 | **linux-all.deb** |
| Other Linux desktops with GTK 4.12+, Libadwaita 1.5+ and WebKitGTK 4.1 | **linux.tar.gz** |
| macOS 14 or newer, Intel and Apple silicon | **Huefletch-Full-Mac-Universal.zip** |

Download the application package for your system. The source archives are for developers. SHA256SUMS.txt covers all seven packages.

### Windows and Mac

Quit Lightroom Classic and other shortcut handlers first. Windows installers include .NET 10, the app and the Lightroom plug-in. For portable Windows builds, extract the entire folder and launch Huefletch.exe. On Mac, move the extracted Huefletch.app to Applications and grant Accessibility permission. Use the setup guide to install the plug-in if needed. Restart Classic, turn on Shortcuts and hold **Q** while scrolling over a test photo in Develop.

### Linux

Use the XMP editor offline to create Develop presets with 11 keyboard-adjustable controls. The live Studio tabs require an existing Mac or Windows installation of Lightroom Classic and a secure tunnel. Keyboard input stays inside the focused Linux panel. [Linux installation and connection guide](https://github.com/a45674567/huefletch/blob/v0.10.0-preview.9/Linux/README.md).

### Preview limitations

Windows packages are unsigned. The Mac app is ad hoc signed and has no Apple notarization. Operating system security checks can block them. Keep security protections enabled. Automatic updates are disabled. Test with copies in a disposable catalog. Automated checks use generated keyboard input and a simulated Lightroom host. Physical keyboard monitoring, live photo edits and Adobe preset import still need a real-device test. See the [stability review and test steps](https://github.com/a45674567/huefletch/blob/v0.10.0-preview.9/docs/WINDOWS-LINUX-STABILITY.md).

Based on [Lumerist 0.9.3](https://github.com/ziago/Lumerist/tree/35bc0167eb85e31a9334531f6d68c88dd5ea3f04) by ziago and contributors. GPLv3.
