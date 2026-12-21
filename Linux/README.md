# Huefletch Studio for Linux

Use the XMP tab offline on Linux, including GNOME and KDE desktops. The live Studio tabs require a Mac or Windows host running Lightroom Classic with the Huefletch protocol 5 plug-in. Adobe does not distribute Lightroom Classic for Linux.

## Install

On Ubuntu 24.04 or Debian 13, install the downloaded package with `sudo apt install ./Huefletch-0.10.0-preview.4-linux-all.deb`. Start Huefletch Studio from the applications menu or run `huefletch`.

For the portable archive, install Python 3.10 or newer, PyGObject, GTK 3 and WebKitGTK 4.1 (WebKit 2.40 or newer). On Debian or Ubuntu use `sudo apt install python3-gi gir1.2-gtk-3.0 gir1.2-webkit2-4.1`. Extract the archive and run `./Huefletch/huefletch`. The shell launcher uses /usr/bin/python3. On another distribution, launch huefletch.py with the system Python that has these modules. Both packages contain architecture-independent code.

## Create a preset locally

Choose a name in XMP and drag sliders. Select the checkbox to include a zero value or clear it to omit a field. With the panel focused and the cursor outside a text field, hold Q and scroll for Exposure or W for Contrast. Shift selects larger steps. The keys are printed beside the controls. Export XMP creates a new Camera Raw Develop preset. It refuses to overwrite any existing file. Import the preset on a host using Lightroom Classic’s Develop → Presets → Import Presets. Keep your test catalog separate until you have reviewed the results.

## Control a Lightroom Classic host

1. Use a trusted host you control. Install the Mac or Windows build, launch the app once and install its bundled plug-in. Disable automatic companion startup, quit the host companion and keep the Lightroom plug-in enabled. Start Classic with a test catalog. Only one client can use this bridge.
2. On Linux use an authenticated SSH connection to that computer with both local ports forwarded. Replace user@host with your login. Keep the SSH connection open. Never expose the plug-in ports on the network.

       ssh -N -o ExitOnForwardFailure=yes -L 127.0.0.1:50650:127.0.0.1:50650 -L 127.0.0.1:50651:127.0.0.1:50651 user@host

3. Transfer a private copy of your host’s bridge-token file over a secure channel. On Mac it is under `~/Library/Application Support/Huefletch/`. On Windows it is under `%APPDATA%\Huefletch\`. Restrict this local copy to your account with `chmod 600 bridge-token`. Never paste it into a command or share it with others. Only use trusted computers.
4. Use Setup → Choose token and run Check capabilities. The app reads the token into memory for the current session. Remove your local copy when finished. Quit the Linux app and close SSH to end the connection.
5. With one photo in Develop, Auto Sync off and no selected mask, choose Grade, Mixer, Crop or Sliders and click Link selection. On Sliders use the key and scroll controls or drag the pad. Tools and Actions provide additional controls where supported by the host. Wait for confirmation before changing the photo or module. If a response is lost, check the host before repeating an edit.

Shortcuts are scoped to the focused panel. Linux does not intercept system-wide keys. Studio preferences and shortcuts are stored in `~/.config/huefletch/studio.json` or under XDG_CONFIG_HOME. Export the profile in Setup before clearing application settings. The GTK color chooser lets you select a mixer color. The Linux app does not capture other windows.
