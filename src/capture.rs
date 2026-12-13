//! Learn-a-button: listen to the mouse's HID input reports and decode the
//! action of the physical button that was just pressed.

use std::fs::{self, File};
use std::io::Read;
use std::sync::mpsc::{self, Receiver};

use crate::keymap::HID_NAMES;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no M908WB HID input interfaces found")]
    NotFound,
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Iface {
    Mouse,
    Keyboard,
    Vendor,
}

fn interface_kind(hidraw: &str) -> Option<Iface> {
    let desc_path = format!("/sys/class/hidraw/{}/device/report_descriptor", hidraw);
    let d = fs::read(desc_path).ok()?;
    // Generic Desktop Keyboard: 05 01 09 06
    if d.windows(3).any(|w| w == [0x05, 0x01, 0x09]) && d.windows(4).any(|w| w == [0x05, 0x01, 0x09, 0x06]) {
        return Some(Iface::Keyboard);
    }
    // Generic Desktop Mouse: 05 01 09 02
    if d.windows(4).any(|w| w == [0x05, 0x01, 0x09, 0x02]) {
        return Some(Iface::Mouse);
    }
    // Vendor config page FF A0 (e.g. the M908WB config interface)
    if d.windows(3).any(|w| w == [0x06, 0xa0, 0xff]) {
        return Some(Iface::Vendor);
    }
    None
}

/// Decode a raw input report from a specific interface into a button action string.
fn decode(kind: Iface, data: &[u8]) -> Option<String> {
    match kind {
        Iface::Mouse => {
            if data.len() < 7 { return None; }
            // M908WB / simple mice: 7 bytes, buttons at [0], 8-bit wheel at [6].
            // Razer-style mice: 8 bytes with report ID at [0], buttons at [1],
            // 16-bit little-endian wheel at [6..8].
            let (buttons, wheel) = if data.len() >= 8 && data[0] == 0 {
                let w = i16::from_le_bytes([data[6], data[7]]) as i32;
                (data[1], w)
            } else {
                (data[0], data[6] as i8 as i32)
            };
            let names = [(0x01u8, "left"), (0x02, "right"), (0x04, "middle"),
                         (0x08, "back"), (0x10, "forward"), (0x20, "side6"), (0x40, "side7")];
            for (bit, name) in names {
                if buttons & bit != 0 { return Some(name.to_string()); }
            }
            // Wheel/scroll reports are ignored: they fire constantly from normal
            // movement and would flood learn mode ahead of a real button press.
            let _ = wheel;
            None
        }
        Iface::Keyboard => {
            if data.len() < 3 { return None; }
            let mods = data[0];
            let mod_names = [(0x01u8, "ctrl"), (0x02, "shift"), (0x04, "alt"), (0x08, "super"),
                             (0x10, "ctrl_r"), (0x20, "shift_r"), (0x40, "alt_r"), (0x80, "super_r")];
            // Wait for a report that actually contains a key, so Ctrl+V is captured as one combo
            // rather than a bare "ctrl" press when the modifier is pressed first.
            for &u in &data[2..] {
                if u != 0 {
                    let key = HID_NAMES.get(&u).cloned().unwrap_or_else(|| format!("0x{:02x}", u));
                    let mut parts: Vec<String> = Vec::new();
                    for (bit, name) in mod_names {
                        if mods & bit != 0 { parts.push(name.to_string()); }
                    }
                    parts.push(key);
                    return Some(parts.join("+"));
                }
            }
            None
        }
        Iface::Vendor => {
            // Input report 8: [08] <event> ... ; event 01 = profile, 02 = DPI stage
            let d = if data.first() == Some(&8) { &data[1..] } else { data };
            if d.is_empty() { return None; }
            match d[0] {
                0x01 => Some("profile".into()),
                0x02 => Some("dpi-cycle".into()),
                _ => None,
            }
        }
    }
}

/// Spawn background readers on all vendor/mouse/keyboard hidraw nodes.
/// Every recognised button press is sent on the returned channel.
pub fn spawn() -> Result<Receiver<String>, Error> {
    let (tx, rx) = mpsc::channel();
    let mut found = false;
    let entries = fs::read_dir("/sys/class/hidraw").map_err(Error::Io)?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(kind) = interface_kind(&name) else { continue };
        let path = format!("/dev/{}", name);
        let Ok(file) = File::options().read(true).write(true).open(&path) else { continue };
        found = true;
        if std::env::var_os("M908WB_DEBUG_CAPTURE").is_some() {
            eprintln!("CAPTURE listening on {} ({:?})", path, kind);
        }
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut file = file;
            let mut buf = [0u8; 64];
            let debug = std::env::var_os("M908WB_DEBUG_CAPTURE").is_some();
            let mut raw_logged = 0;
            loop {
                match file.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if debug && raw_logged < 200 {
                            eprintln!("RAW {:?} ({}): {}", kind, n,
                                buf[..n].iter().map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(" "));
                            raw_logged += 1;
                        }
                        if let Some(action) = decode(kind, &buf[..n]) {
                            if debug { eprintln!("CAPTURE {:?} -> {}", kind, action); }
                            if tx.send(action).is_err() { break; }
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }
    if !found { return Err(Error::NotFound); }
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_keyboard_report() {
        // 0x1d is HID usage for 'z'
        assert_eq!(decode(Iface::Keyboard, &[0, 0, 0x1d, 0, 0, 0, 0, 0]).unwrap(), "z");
        // Ctrl (0x01 modifier) + V (0x19 usage)
        assert_eq!(decode(Iface::Keyboard, &[0x01, 0, 0x19, 0, 0, 0, 0, 0]).unwrap(), "ctrl+v");
        // modifier-only report is ignored
        assert_eq!(decode(Iface::Keyboard, &[0x01, 0, 0, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn decodes_mouse_buttons() {
        assert_eq!(decode(Iface::Mouse, &[0x01, 0, 0, 0, 0, 0, 0]).unwrap(), "left");
        assert_eq!(decode(Iface::Mouse, &[0x08, 0, 0, 0, 0, 0, 0]).unwrap(), "back");
        assert_eq!(decode(Iface::Mouse, &[0x10, 0, 0, 0, 0, 0, 0]).unwrap(), "forward");
        // Razer-style: report ID 0, buttons at [1], 16-bit wheel at [6..8]
        assert_eq!(decode(Iface::Mouse, &[0, 0x01, 0, 0, 0, 0, 0, 0]).unwrap(), "left");
        assert_eq!(decode(Iface::Mouse, &[0, 0x02, 0, 0, 0, 0, 0, 0]).unwrap(), "right");
    }

    #[test]
    fn decodes_vendor_events_and_ignores_wheel() {
        assert_eq!(decode(Iface::Mouse, &[0, 0, 0, 0, 0, 0, 1]), None);
        assert_eq!(decode(Iface::Mouse, &[0, 0, 0, 0, 0, 0, 0xff, 0xff]), None);
        assert_eq!(decode(Iface::Vendor, &[8, 1, 0, 0, 0, 0, 0]).unwrap(), "profile");
        assert_eq!(decode(Iface::Vendor, &[8, 2, 2, 0, 0, 0, 0]).unwrap(), "dpi-cycle");
    }
}
