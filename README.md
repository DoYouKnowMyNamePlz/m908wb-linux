# M908WB / M908SE Configurator

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

Native Linux configuration tool for the **REDRAGON M908WB** gaming mouse (also sold as **M908SE**), reverse engineered from the bundled Windows configurator and validated on real hardware.

> This project is not affiliated with Redragon. All protocol knowledge comes from static reverse engineering and read back validation. Use at your own risk! Always back up your configuration first.

## Features

- Read live configuration (5 profiles, polling rates, DPI stages, lighting, button mappings, macros).
- Change LED **colors** and all 11 built in **effects** (static, breathing, rainbow/cycle, wave, reactive, etc.).
- Per button presets from the OEM configurator, plus custom bindings and **learn by pressing** (mouse buttons and keyboard combos like `Ctrl+V`).
- 15 onboard macros with a text based editor.
- Full onboard memory and per profile **backup / restore / save** with read back verification and a file chooser for backup locations.
- CLI for scripting and a GTK4 GUI that runs natively on Wayland.
- GUI loads current device state at launch (lighting color/effect, buttons, macros) and on profile change.
- Fast reads/writes: shared startup snapshot, 16-byte settings reads, changed-range verification.
- System tray icon with close-to-tray behaviour and quick settings (profile, polling, LED effect, backup, save to onboard memory).
- Flatpak installer, portable AppImage, and pacman package provided.

## Quick start

```bash
# Native build
sudo pacman -S rust cargo gtk4 libudev-dev pkgconf hidapi   # Arch example; see docs/INSTALL.md
cargo build --release
./target/release/m908wb-gui

# Or Flatpak
flatpak install --user "~/Desktop/Install M908WB Configurator.flatpak"
flatpak run io.github.redragon.m908wb
```

Before changing anything:
```bash
./target/release/m908wb backup ~/m908wb-factory.bin
```
After changing things:
```bash
./target/release/m908wb save
```

## Documentation

- [Install guide](docs/INSTALL.md) — Flatpak, source build, udev permissions, first-run checklist.
- [Usage guide](docs/USAGE.md) — every CLI command, GUI walkthrough, LED effects, button actions, examples.
- [Troubleshooting](docs/TROUBLESHOOTING.md) — common device/permission/Flatpak issues.


Wire format was cross checked against [dokutan/mouse_m908](https://github.com/dokutan/mouse_m908) and [HallowDance/x39tool](https://github.com/HallowDance/x39tool) (GPL-3.0). The M908 is a **different product** — those projects were used only as protocol format references, not as product identification.



## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
