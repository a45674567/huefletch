# Huefletch Rust desktop

Huefletch is a keyboard, pointer and MIDI companion for Adobe Lightroom Classic. This branch contains the Rust desktop, native input adapters, SDK resource verifier, packaging tool and Rust tests. The desktop has no Swift, C#, Python or Lua runtime dependency. The separate QA harness uses Python to drive the packaged Linux application and a simulated Lightroom host. The original applications and Lightroom adapter remain available in [Alpha 8](https://github.com/a45674567/huefletch/tree/9f93b10f6f94e887c454f03d4504dc68505608e2).

Try the **Practice pad** under the Light sliders while offline. Drag vertically to select, lift and drag horizontally to adjust. Read the [EdgePad integration roadmap](docs/EDGEPAD.md) for physical trackpad support and the Lightroom safety checks.

**[Read the user guide](docs/RUST.md)** for practice mode, keyboard assignments, profiles, Studio, live controls and rollback. This is an alpha build. Test with a disposable catalog before editing original work.

## Build the desktop independently

Use stable Rust with a desktop toolchain. On Ubuntu install pkg-config, libasound2-dev and the X11 or Wayland runtime libraries.

    cargo test --locked --all-targets
    cargo build --locked --release --bin huefletch
    cargo run --locked --bin huefletch -- --safe-mode

The desktop has no external interpreter or helper process requirement. Standard tests use an in-process Rust protocol peer. Practice mode, settings, keymaps, MIDI rehearsal and local XMP export work without Lightroom. Platform APIs and linked libraries such as AppKit, Win32 and ALSA remain necessary.

## Live Lightroom integration

Adobe exposes the Classic plug-in SDK to Lua. A compatible protocol 5 adapter must run inside Lightroom for live edits. This component still owns SDK access, selection checks and host-side editing logic. It is separate from the Rust executable. Download the separate Huefletch-Lightroom-Adapter.zip for Mac or Windows if you need to install it. An independent desktop build can connect to an existing compatible installation.

For packaging, obtain the Lightroom/Huefletch.lrplugin directory from the linked Alpha 8 revision. Run the following from the source root, with the original directory under sdk/Lightroom. Use a fresh output directory.

    cargo run --locked --bin prepare-adapter -- sdk/Lightroom/Huefletch.lrplugin LightroomAdapter
    cargo run --locked --bin prepare-adapter -- LightroomAdapter

The Rust tool normalizes line endings, excludes the old automatic launcher and menu, and verifies all required files against Shared/adapter.json. It never launches the plug-in. Paste the absolute path to the extracted LightroomAdapter directory in Settings. The Rust client can also find that folder beside the Windows executable or alongside the Mac app. The installer checks the bytes again before changing the user's Modules folder. Extra files never enter the installation.

For the optional interoperability run, see [.github/workflows/rust.yml](.github/workflows/rust.yml). It runs the same panel tests against the separate SDK fixture in a separate job. The optional external fixture needs Lua 5.1. Linux has no local Classic installation and connects to a separate host.

## License

Based on Huefletch Classic and Lumerist. GPLv3. Inter is distributed under its included SIL Open Font License.
