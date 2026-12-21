## Windows Fluent update in Preview 6

- Find assignments on the keyboard map by icon and label. Select an assigned key to reach its editor or hover to read its full assignment.
- Press **Ctrl+F** in Sliders or Commands to search. Select a step in Develop or Library. Adjust the two increments with sliders, type exact values, or restore the defaults.
- Choose General → Appearance to follow Windows, select light or dark, or keep the dark Miami style with a teal accent. The new layout keeps your existing shortcuts and profiles.
- Open Studio from the main toolbar or manage profiles in General. The setup guide, commands, settings, profile tools, Palette, and Key Reference share the new Windows styling. The value HUD keeps a dark backdrop over photos.

The Mac and Linux packages are rebuilt from the same source revision.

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

Use the XMP editor offline to create Develop presets with 11 keyboard-adjustable controls. The live Studio tabs require an existing Mac or Windows installation of Lightroom Classic and a secure tunnel. Keyboard input stays inside the focused Linux panel. [Linux installation and connection guide](https://github.com/a45674567/huefletch/blob/v0.10.0-preview.6/Linux/README.md).

### Preview limitations

Windows packages are unsigned. The Mac app is ad hoc signed and has no Apple notarization. Operating system security checks can block them. Keep security protections enabled. Automatic updates are disabled. Test with copies in a disposable catalog. Live Adobe Lightroom editing and preset import have not been verified with an Adobe installation.

Based on [Lumerist 0.9.3](https://github.com/ziago/Lumerist/tree/35bc0167eb85e31a9334531f6d68c88dd5ea3f04) by ziago and contributors. GPLv3.
