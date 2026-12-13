# Discord / community quick start

Paste-ready text for Discord or other community channels.

---

**REDRAGON M908WB / M908SE Linux configurator**

GitHub: https://github.com/DoYouKnowMyNamePlz/m908wb-linux
Flatpak installer + portable AppImage: https://github.com/DoYouKnowMyNamePlz/m908wb-linux/releases/tag/v0.1.0

**Easiest option — AppImage (any glibc x86_64 distro)**
```bash
curl -L -o M908WB.AppImage https://github.com/DoYouKnowMyNamePlz/m908wb-linux/releases/download/v0.1.0/M908WB_Configurator-x86_64.AppImage
chmod +x M908WB.AppImage
./M908WB.AppImage
```


**Quick start (Flatpak — any Linux distro)**
```bash
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user "~/Downloads/Install.M908WB.Configurator.flatpak"
flatpak run io.github.redragon.m908wb
```
The Flatpak includes the GUI and CLI. To use the CLI inside it:
```bash
flatpak run --command=m908wb io.github.redragon.m908wb status
```

**Native build dependencies**
- Arch / Manjaro / CachyOS: `sudo pacman -S rust cargo gtk4 libudev pkgconf hidapi`
- Debian / Ubuntu / Mint / Pop!_OS: `sudo apt install cargo libgtk-4-dev libudev-dev pkg-config libhidapi-dev`
- Fedora / Nobara: `sudo dnf install rust cargo gtk4-devel systemd-devel pkgconf-pkg-config hidapi-devel`
- openSUSE: `sudo zypper install rust cargo gtk4-devel libudev-devel pkgconfig libhidapi-devel`
- Then: `git clone https://github.com/DoYouKnowMyNamePlz/m908wb-linux.git && cd m908wb-linux && cargo build --release && ./target/release/m908wb-gui`

**Permissions (required once, all distros)**
```bash
sudo cp udev/99-redragon-m908wb.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```
Then unplug and replug the mouse.

**What it does:** LED colors and 11 effects, per-button presets, press-to-learn bindings (including Ctrl+V), 15 macros, DPI/polling, and onboard-memory backup/restore/save. Native Wayland GTK4 GUI + CLI.

Full docs: https://github.com/DoYouKnowMyNamePlz/m908wb-linux/tree/master/docs
