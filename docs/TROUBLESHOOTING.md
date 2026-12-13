# Troubleshooting

**`Error: NotFound` / "no matching vendor HID interface found"**
- Is the mouse plugged in? Check `lsusb` for `36b7:fd16` (M908WB/M908SE) or `04d9:fc49/fc56/fc3f`.
- Check `/dev/hidraw*` permissions: you need read/write access. Run `ls -l /dev/hidraw*`. Install the udev rule from `udev/` and replug.

**"Permission denied" opening `/dev/hidrawN`**
- udev rule not applied: `sudo cp udev/99-redragon-m908wb.rules /etc/udev/rules.d/ && sudo udevadm control --reload-rules && sudo udevadm trigger`, then replug.
- In a Flatpak, `--device=all` is required (the supplied manifest includes it).

**Settings don't survive replug**
- Run `m908wb save` (or the GUI's Backup → Save button) to commit all settings to onboard memory.

**Button learning picks the wrong action / nothing happens**
- Wheel events are intentionally ignored during learning (they fire constantly). Assign scroll actions from the preset dropdown.
- Capture listens on all mouse and keyboard HID devices. Set `M908WB_DEBUG_CAPTURE=1` when launching the GUI and watch the log for `CAPTURE` / `RAW` lines.
- Supported report layouts: 7-byte (M908WB) and 8-byte report-ID-prefixed (Razer-style) mouse reports.

**`Could not find the program 'm908wb-gui'` from the app menu**
- A stale `.desktop` entry without the Flatpak `Exec=flatpak run ...` wrapper is shadowing the correct one. Remove `~/.local/share/applications/io.github.redragon.m908wb.desktop` and log out/in.

**Flatpak build fails: "Package gtk4 was not found"**
- The Freedesktop SDK has no GTK4 dev files. The manifest uses `org.gnome.Sdk//51`; install it with `flatpak install flathub org.gnome.Sdk//51 org.gnome.Platform//51`.

**GUI renders clipped/tiny**
- The stack uses expand + scrolled windows with a minimum height; if you still see clipping, resize the window and restart the app.
