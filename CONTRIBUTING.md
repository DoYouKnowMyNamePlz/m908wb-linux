# Contributing

Contributions are welcome. Please:

1. Open an issue first for larger changes (new device support, GUI redesign).
2. Keep protocol changes evidence-based: include read-back dumps or captures, and update `docs/re-findings.md`.
3. Run `cargo test --lib` and `cargo build --release` before submitting.
4. Never commit personal backups, captured configuration files, or the `target/` / `vendor/` / Flatpak build directories (see `.gitignore`).

### Adding a device
Identify the USB VID/PID and the vendor HID interface (usage page `0xFFA0`), then check whether the standard feature-report commands (`f5 00`, `f2`, `f3`, `f5 01`) work. Add the IDs to `src/device.rs` and validate with `m908wb status`.

### Style
Rust code follows `cargo fmt` conventions. Keep CLI output concise and include the device address in debug logs.
