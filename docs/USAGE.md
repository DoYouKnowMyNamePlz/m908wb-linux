# Usage guide

## GUI
Launch with `m908wb-gui` (or the Flatpak's app entry). Four tabs:

- **Profiles** — active profile, polling rate, per-profile LED effect/color/speed/brightness, DPI stages.
- **Buttons** — one preset dropdown per slot; choose **Custom** to reveal the slot box and **Learn** button, then press a physical mouse button or type a combo like `Ctrl+V`.
- **Macros** — 15 slots; text editor with `down KEY`, `up KEY`, `press KEY`, `delay MS`, `mdown/mup left|right|middle|back|forward`; Read/Write/Load file/Save file.
- **Backup** — dump the full onboard memory to a file, restore it, and **Save all settings to mouse onboard memory**.

## CLI reference
```bash
m908wb list                                   # list HID devices
m908wb info                                   # protocol/device info
m908wb status                                 # read settings from the mouse
m908wb dump                                   # dump raw feature reports

m908wb set-profile <1-5>
m908wb set-poll-rate <125|250|500|1000> [profile]
m908wb set-led <effect> <RRGGBB> <speed 1-8> <brightness 1-3> [profile]
m908wb set-led-raw <profile> <mode1> <mode2> <RRGGBB> <speed> <brightness>
m908wb set-dpi <profile> <stage 0-4> <level>
m908wb set-stage <profile> <stage 0-4>

m908wb buttons [profile]                      # list button slots
m908wb set-button <profile> <slot 0-23> <action>
m908wb list-keys                              # all valid keys/actions
m908wb macro <0-14>                           # read a macro
m908wb set-macro <0-14> <file|->              # write a macro (stdin with '-')

m908wb read-mem <addr> [len]                  # debug memory read (0x hex supported)
m908wb raw <hex>                              # send a raw feature report
m908wb backup <file>                          # save onboard memory to file
m908wb restore <file>                         # restore onboard memory from file
m908wb apply                                  # official profile-apply sequence
m908wb save                                   # commit all settings to onboard memory
```

### LED effects
`off`, `static`, `breathing`, `rainbow` / `cycle`, `breathing-rainbow`, `flashing`, `wave`, `reactive-button`, `random`, `alternating`, `reactive`.

### Button actions
Mouse actions: `left`, `right`, `middle`, `back`, `forward`, `dpi-cycle`, `dpi-up`, `dpi-down`, `profile`, `scroll-up`, `scroll-down`, `fire`, `led-mode`, `dpi-led`, media controls.
Keys: `key:A` or `A`, `F1`–`F12`, `Space`, arrows, etc.
Combos: `ctrl+v`, `ctrl+shift+a` (stored as the OEM `8f <mask> <usage> 00` code).
Macros: `macro(0,1)` plays macro 1 once (0-based index).
`disabled` clears a slot.

### Examples
```bash
# Solid red on profile 1, breathing blue on profile 2
m908wb set-led static ff0000 3 2 1
m908wb set-led breathing 0000ff 5 2 2

# Assign Ctrl+V to side button 1 (slot 6 of profile 1)
m908wb set-button 1 6 ctrl+v

# Record a Shift+A macro into slot 1
printf 'down Shift\ndown a\ndelay 100\nup a\nup Shift\n' | m908wb set-macro 0 -

# Commit everything to onboard memory
m908wb save
```

## System tray
The GUI registers a `StatusNotifierItem` in the system tray. Clicking the window's close button **hides the window to the tray**; the app keeps running. Click the tray icon → **Open configurator** to bring it back.

Tray menu quick settings:
- **Active profile** — switch profile 1–5 immediately.
- **Polling** — set 125/250/500/1000 Hz for the active profile.
- **LED effect** — off/static/breathing/rainbow/wave/flashing/reactive.
- **Backup to file** — saves the full onboard memory to `~/m908wb-backup.bin`.
- **Save to onboard memory** — commits all settings so they persist across replug.
- **Quit** — fully exits the app.

Tray support requires a StatusNotifierItem host (KDE Plasma, or GNOME with an AppIndicator extension).

## Backup file chooser
The Backup tab now has a dropdown (All profiles + macros, or Profile 1–5) and file chooser buttons:
- **Choose file and back up...** — opens a save dialog; writes the selected bytes to the chosen path.
- **Choose file and restore...** — opens an open dialog; restores from the chosen file.

Per-profile backups include the profile settings block **and** its lighting bytes, so lighting is preserved.

## Loading current state at startup
The GUI reads the mouse's settings when it launches, so each tab shows the actual current configuration:
- **Profiles** — active profile, that profile's polling rate, LED effect, color (the color button shows the real color, not gray), speed/brightness, and current DPI stage/value.
- **Buttons** — each row's preset dropdown or Custom text reflects the selected profile's current bindings.
- **Macros** — the text shows macro 1 (macro 0) read from the mouse.

Changing the profile dropdown in Profiles or Buttons reloads that tab's values from the device. Click **Read** in Macros to load a different macro slot.

## Performance
- The GUI reads the mouse once at startup and shares that snapshot with all tabs (instead of three separate full reads).
- Reads inside the settings area use 16-byte report-3 transfers (verified byte-identical to the previous 8-byte reads); the settings/macro boundary and macro area still use 8-byte reads for safety.
- Writes verify only the bytes actually changed, instead of re-reading the whole 4144-byte memory image.
- The HID API handle is cached per process, avoiding repeated device enumeration.
- `m908wb status` is roughly 1.5x faster; writes are roughly 2x faster.
