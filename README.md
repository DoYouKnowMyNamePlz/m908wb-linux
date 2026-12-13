# M908WB / M908SE Configurator

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

Native Linux configuration tool for the **REDRAGON M908WB** gaming mouse (also sold as **M908SE**), reverse-engineered from the bundled Windows configurator and validated on real hardware.

> This project is not affiliated with Redragon. All protocol knowledge comes from static reverse engineering and read-back validation. Use at your own risk; always back up your configuration first.

## Features

- Read live configuration (5 profiles, polling rates, DPI stages, lighting, button mappings, macros).
- Change LED **colors** and all 11 built-in **effects** (static, breathing, rainbow/cycle, wave, reactive, etc.).
- Per-button presets from the OEM configurator, plus custom bindings and **learn-by-pressing** (mouse buttons and keyboard combos like `Ctrl+V`).
- 15 onboard macros with a text-based editor.
- Full onboard-memory **backup / restore / save** with read-back verification.
- CLI for scripting and a GTK4 GUI that runs natively on Wayland.
- Flatpak installer and portable AppImage provided.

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
- [Community / Discord post](docs/DISCORD_POST.md) — paste-ready quick start with per-distro commands.
- [Reverse-engineering findings](docs/re-findings.md) — hashes, extracted components, protocol/memory map, validation evidence.

## Protocol summary

The M908WB exposes a vendor HID interface (usage page `0xFFA0`) with 15-byte feature reports on report ID 2:

| Command | Bytes |
|---|---|
| Start session | `f5 00` |
| Read `len` bytes at `addr` | `f2 <lo> <hi> <len>` |
| Write `len` bytes at `addr` | `f3 <lo> <hi> <len> 00 00 00 <data>` |
| Commit / save | `f5 01` |
| Apply profile | `f1 02 <mask>` |

Onboard memory: `0x000-0x477` holds 5 profiles (DPI, polling, LEDs, buttons); `0x478+0xC8*n` holds macro *n* (0–14). Full details in `docs/re-findings.md`.

Wire format was cross-checked against [dokutan/mouse_m908](https://github.com/dokutan/mouse_m908) and [HallowDance/x39tool](https://github.com/HallowDance/x39tool) (GPL-3.0). The M908 is a **different product** — those projects were used only as protocol-format references, not as product identification.

## Project layout

```
src/                 Rust library + CLI + GTK4 GUI
  main.rs            CLI
  bin/m908wb-gui.rs  GTK4 GUI
  device.rs          HID feature-report transport, memory read/write, save
  protocol.rs        command constants, memory map, LED effect table
  keymap.rs          HID keys, button codes, combos, macros
  capture.rs         learn-by-pressing HID input report decoder
docs/                documentation
flatpak/             Flatpak manifest, .desktop entry, icon
udev/                hidraw udev rule
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
