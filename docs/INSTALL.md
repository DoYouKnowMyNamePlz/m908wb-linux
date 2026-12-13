# Installation guide

Three ways to install the M908WB / M908SE Configurator.

## 1. Flatpak (recommended)

### From the prebuilt installer
```bash
flatpak install --user "~/Desktop/Install M908WB Configurator.flatpak"
flatpak run io.github.redragon.m908wb
```
If you received the `.flatpak` file from someone else, point `flatpak install --user` at its path.

### Build the Flatpak yourself
Requires `flatpak-builder`, `git`, `rust`/`cargo` and the GNOME 51 SDK:
```bash
flatpak install -y flathub org.gnome.Platform//51 org.gnome.Sdk//51
cargo build --release                     # produces the binaries the manifest installs
flatpak-builder --user --force-clean --repo=flatpak-repo \
  flatpak-build-dir flatpak/io.github.redragon.m908wb.yml
flatpak --user install --noninteractive ./flatpak-repo io.github.redragon.m908wb
flatpak run io.github.redragon.m908wb
```

## 2. Build from source (native)

### Dependencies
- Rust / Cargo
- GTK4 development files (`gtk4`, `libadwaita` not required)
- `hidapi` system library (Linux: `libudev` + `libhidapi-hidraw`, or hidapi's bundled build)
- pkg-config

Arch Linux:
```bash
sudo pacman -S rust cargo gtk4 libudev pkgconf hidapi
```

Debian / Ubuntu:
```bash
sudo apt install cargo libgtk-4-dev libudev-dev pkg-config libhidapi-dev
```

Fedora:
```bash
sudo dnf install rust cargo gtk4-devel systemd-devel pkgconf-pkg-config hidapi-devel
```

### Build and run
```bash
git clone <this-repo-url>
cd m908wb-linux
cargo build --release
./target/release/m908wb-gui      # GUI
./target/release/m908wb status   # CLI
```

## 3. udev permission rule (required for all methods)

The mouse's HID feature-report interface is a `/dev/hidraw*` node. Without a rule, only root can write to it.

```bash
sudo cp udev/99-redragon-m908wb.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```
Then **unplug and replug the mouse** (or reboot). The rule grants the `input` group and `uaccess` for VID `04D9` (FC49/FC56/FC3F) and `36B7` (FD16/FD13).

## First-run checklist
1. `m908wb list` — confirm the mouse is detected (`36b7:fd16` or a `04d9:*` ID).
2. `m908wb backup ~/m908wb-factory.bin` — save the original configuration.
3. Make changes with the GUI or CLI.
4. `m908wb save` — commit everything to onboard memory so settings survive replug.
5. `m908wb restore ~/m908wb-factory.bin` — if you ever need to revert.

See [USAGE.md](USAGE.md) for command examples and [TROUBLESHOOTING.md](TROUBLESHOOTING.md) if something fails.
