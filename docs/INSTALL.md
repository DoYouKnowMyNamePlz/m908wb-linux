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

### Dependencies by distribution

GTK4 dev files, Rust, pkg-config and `libudev`/`hidapi` are needed. Pick your distro:

| Distribution | Install build dependencies |
|---|---|
| Arch / Manjaro / CachyOS | `sudo pacman -S rust cargo gtk4 libudev pkgconf hidapi` |
| Debian / Ubuntu / Linux Mint / Pop!_OS / Zorin | `sudo apt install cargo libgtk-4-dev libudev-dev pkg-config libhidapi-dev` |
| Fedora / Nobara | `sudo dnf install rust cargo gtk4-devel systemd-devel pkgconf-pkg-config hidapi-devel` |
| openSUSE Tumbleweed / Leap | `sudo zypper install rust cargo gtk4-devel libudev-devel pkgconfig libhidapi-devel` |
| Rocky / Alma / CentOS Stream | `sudo dnf install epel-release && sudo dnf install rust cargo gtk4-devel systemd-devel pkgconf-pkg-config hidapi-devel` |
| Gentoo | `sudo emerge dev-lang/rust dev-util/cargo x11-libs/gtk4 virtual/pkgconfig sys-apps/systemd` |
| Void | `sudo xbps-install rust cargo gtk4-devel libudev-devel pkg-config hidapi-devel` |
| Alpine | `sudo apk add rust cargo gtk4-dev udev-dev pkgconf hidapi-dev` |
| NixOS | `nix-shell -p rustc cargo gtk4 pkg-config systemd` (then build from the shell) |
| Solus | `sudo eopkg install rustc cargo gtk4-devel libudev-devel pkg-config hidapi-devel` |

> On Debian/Ubuntu-based systems, `libgtk-4-dev` is in `main` on Ubuntu 22.04+ and Debian 12+. On older releases (Ubuntu 20.04 / Debian 11) Flatpak is recommended instead.

### Build and run (any distro)
```bash
git clone https://github.com/DoYouKnowMyNamePlz/m908wb-linux.git
cd m908wb-linux
cargo build --release
./target/release/m908wb-gui      # GUI
./target/release/m908wb status   # CLI
```

### Flatpak on any distro (no dev packages needed)
Flatpak works the same on every supported distribution:
```bash
# 1. Install Flatpak itself (if needed)
# Arch:      sudo pacman -S flatpak
# Debian/Ubuntu: sudo apt install flatpak flatpak-builder
# Fedora:    sudo dnf install flatpak flatpak-builder
# openSUSE:  sudo zypper install flatpak flatpak-builder

flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user "~/Desktop/Install M908WB Configurator.flatpak"
flatpak run io.github.redragon.m908wb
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

## 4. AppImage (portable, no install)

Download `m908wb-linux-AppImage-x86_64.AppImage` from the [Releases page](https://github.com/DoYouKnowMyNamePlz/m908wb-linux/releases), then:
```bash
chmod +x m908wb-linux-AppImage-x86_64.AppImage
./m908wb-linux-AppImage-x86_64.AppImage          # GUI
./m908wb-linux-AppImage-x86_64.AppImage status   # CLI
```
No root access or package installation is needed. The udev rule is still required for non-root HID access (see section 3). The AppImage bundles GTK4 and its libraries; it is built for x86_64 glibc systems.

To build it yourself, see `appimage/` and the `bundle_appimage.sh` workflow described in the repository.

## 5. Arch Linux / Manjaro / CachyOS (pacman)

### Install the prebuilt package
Download `m908wb-linux-0.2.0-2-x86_64.pkg.tar.zst` from the [Releases page](https://github.com/DoYouKnowMyNamePlz/m908wb-linux/releases/tag/v0.2.0), then:
```bash
sudo pacman -U ./m908wb-linux-0.2.0-2-x86_64.pkg.tar.zst
m908wb-gui
```
Dependencies (`gtk4`, `hidapi`, `hicolor-icon-theme`, `systemd-libs`) are declared in the package and installed automatically.

### Build it yourself with makepkg
The `packaging/PKGBUILD` fetches the prebuilt binaries from the release:
```bash
cd packaging
makepkg -si
```

### AUR-style package
The same `PKGBUILD` can be submitted to the AUR as `m908wb-linux`.
