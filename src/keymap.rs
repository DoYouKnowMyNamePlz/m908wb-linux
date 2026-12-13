//! HID usages and M908WB button/macro encodings.
//! Button codes and macro event format validated on the connected M908WB (36B7:FD16).

use std::collections::HashMap;
use once_cell::sync::Lazy;

pub const KEY_CODE: u8 = 0x90;
pub const MACRO_CODE: u8 = 0x91;
pub const MACRO_COUNT: usize = 15;
pub const MACRO_SIZE: usize = 0xC8; // 200 bytes each

pub const MOUSE_ACTIONS: [(&str, [u8; 4]); 22] = [
    ("left",        [0x81, 0, 0, 0]),
    ("right",       [0x82, 0, 0, 0]),
    ("middle",      [0x83, 0, 0, 0]),
    ("back",        [0x84, 0, 0, 0]),
    ("forward",     [0x85, 0, 0, 0]),
    ("dpi-cycle",   [0x88, 0, 0, 0]),
    ("dpi-down",    [0x89, 0, 0, 0]),
    ("dpi-up",      [0x8a, 0, 0, 0]),
    ("scroll-up",   [0x8b, 0, 0, 0]),
    ("scroll-down", [0x8c, 0, 0, 0]),
    ("profile",     [0x8d, 0, 0, 0]),
    ("profile-up",  [0x94, 0, 0, 0]),
    ("profile-down",[0x95, 0, 0, 0]),
    ("fire",        [0x99, 0x81, 0x03, 0x0a]),
    ("led-mode",    [0x9b, 0x04, 0, 0]),
    ("dpi-led",     [0x9b, 0x01, 0, 0]),
    ("play-pause",  [0x8e, 0x01, 0xcd, 0]),
    ("next-track",  [0x8e, 0x01, 0xb5, 0]),
    ("prev-track",  [0x8e, 0x01, 0xb6, 0]),
    ("volume-up",   [0x8e, 0x01, 0xe9, 0]),
    ("volume-down", [0x8e, 0x01, 0xea, 0]),
    ("mute",        [0x8e, 0x01, 0xe2, 0]),
];

pub const BUTTON_SLOT_NAMES: [&str; 24] = [
    "Left click", "Right click", "Middle click", "Fire", "DPI+", "DPI-",
    "Side 1", "Side 2", "Side 3", "Side 4", "Side 5", "Side 6", "Side 7", "Side 8",
    "Side 9", "Side 10", "Side 11", "Side 12", "Top (profile)", "Unused 19",
    "Unused 20", "Unused 21", "Scroll up", "Scroll down",
];

fn build_hid_keys() -> HashMap<String, u8> {
    let mut k = HashMap::new();
    for i in 0..26 { k.insert(((b'a' + i as u8) as char).to_string(), 0x04 + i as u8); }
    for d in 1..=9 { k.insert(d.to_string(), 0x1e + d as u8 - 1); }
    k.insert("0".into(), 0x27);
    for i in 1..=12 { k.insert(format!("F{}", i), 0x3a + i as u8 - 1); }
    k.insert("Enter".into(), 0x28); k.insert("Esc".into(), 0x29);
    k.insert("Backspace".into(), 0x2a); k.insert("Tab".into(), 0x2b);
    k.insert("Space".into(), 0x2c); k.insert("-".into(), 0x2d);
    k.insert("=".into(), 0x2e); k.insert("[".into(), 0x2f);
    k.insert("]".into(), 0x30); k.insert("\\".into(), 0x31);
    k.insert(";".into(), 0x33); k.insert("'".into(), 0x34);
    k.insert("`".into(), 0x35); k.insert(",".into(), 0x36);
    k.insert(".".into(), 0x37); k.insert("/".into(), 0x38);
    k.insert("CapsLock".into(), 0x39); k.insert("PrtSc".into(), 0x46);
    k.insert("ScrLk".into(), 0x47); k.insert("Pause".into(), 0x48);
    k.insert("Insert".into(), 0x49); k.insert("Home".into(), 0x4a);
    k.insert("PgUp".into(), 0x4b); k.insert("Delete".into(), 0x4c);
    k.insert("End".into(), 0x4d); k.insert("PgDn".into(), 0x4e);
    k.insert("Right".into(), 0x4f); k.insert("Left".into(), 0x50);
    k.insert("Down".into(), 0x51); k.insert("Up".into(), 0x52);
    k.insert("KP/".into(), 0x54); k.insert("KP*".into(), 0x55);
    k.insert("KP-".into(), 0x56); k.insert("KP+".into(), 0x57);
    k.insert("KPEnter".into(), 0x58);
    for d in 1..=9 { k.insert(format!("KP{}", d), 0x59 + d as u8 - 1); }
    k.insert("KP0".into(), 0x62); k.insert("KP.".into(), 0x63);
    for (n, u) in [("Ctrl", 0xe0u8), ("Shift", 0xe1), ("Alt", 0xe2), ("Super", 0xe3)] {
        k.insert(n.into(), u);
        k.insert(format!("R{}", n), u + 4);
    }
    k
}

pub static HID_KEYS: Lazy<HashMap<String, u8>> = Lazy::new(build_hid_keys);
pub static HID_NAMES: Lazy<HashMap<u8, String>> = Lazy::new(|| {
    HID_KEYS.iter().map(|(k, v)| (*v, k.clone())).collect()
});

/// Case-insensitive HID key lookup.
pub fn lookup_key(name: &str) -> Option<u8> {
    HID_KEYS.get(name)
        .or_else(|| HID_KEYS.get(&name.to_lowercase()))
        .copied()
        .or_else(|| HID_KEYS.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| *v))
}

/// Resolve a button action string into a 4-byte device code.
pub fn button_code(s: &str) -> Result<[u8; 4], String> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("disabled") { return Ok([0, 0, 0, 0]); }
    // combo: ctrl+v, ctrl+shift+a, super+r, ... -> 8f <modifier mask> <usage> 00
    if s.contains('+') {
        let parts: Vec<&str> = s.split('+').collect();
        let key = parts.last().unwrap();
        let usage = lookup_key(key).ok_or_else(|| format!("unknown key '{}' in combo", key))?;
        let mut mask = 0u8;
        for m in &parts[..parts.len() - 1] {
            let bit = match m.trim().to_lowercase().as_str() {
                "ctrl" | "ctrl_l" | "control" => 0x01,
                "shift" | "shift_l" => 0x02,
                "alt" | "alt_l" => 0x04,
                "super" | "super_l" | "win" => 0x08,
                "ctrl_r" => 0x10,
                "shift_r" => 0x20,
                "alt_r" => 0x40,
                "super_r" | "win_r" => 0x80,
                _ => return Err(format!("unknown modifier '{}'", m)),
            };
            mask |= bit;
        }
        if mask != 0 { return Ok([0x8f, mask, usage, 0]); }
    }
    if let Some((_, c)) = MOUSE_ACTIONS.iter().find(|(n, _)| n.eq_ignore_ascii_case(s)) {
        return Ok(*c);
    }
    // macro(N,T) - play macro N (0-based), T times
    if s.to_lowercase().starts_with("macro(") && s.ends_with(')') {
        let inner = &s[6..s.len()-1];
        let mut parts = inner.split(',');
        let n: u8 = parts.next().ok_or("macro index")?.trim().parse().map_err(|_| "bad macro index")?;
        let t: u8 = parts.next().unwrap_or("1").trim().parse().map_err(|_| "bad macro times")?;
        if n as usize >= MACRO_COUNT { return Err(format!("macro must be 0-{}", MACRO_COUNT - 1)); }
        return Ok([MACRO_CODE, n, t.max(1), 0]);
    }
    // key:KEY or just KEY -> 90 00 <usage> 00
    let key = s.strip_prefix("key:").unwrap_or(s);
    if let Some(u) = lookup_key(key) { return Ok([KEY_CODE, 0, u, 0]); }
    Err(format!("unknown action '{}' (try 'left', 'key:A', 'macro(0,1)', 'disabled', or a HID key name)", s))
}

/// Human-readable description of a 4-byte button code.
pub fn describe_button(c: &[u8; 4]) -> String {
    if c[0] == 0x8f {
        let mut mods = Vec::new();
        for (bit, name) in [(0x01u8, "ctrl"), (0x02, "shift"), (0x04, "alt"), (0x08, "super"),
                            (0x10, "ctrl_r"), (0x20, "shift_r"), (0x40, "alt_r"), (0x80, "super_r")] {
            if c[1] & bit != 0 { mods.push(name); }
        }
        let key = HID_NAMES.get(&c[2]).cloned().unwrap_or_else(|| format!("0x{:02x}", c[2]));
        return format!("{}+{}", mods.join("+"), key);
    }
    if c[0] == KEY_CODE { return format!("key:{}", HID_NAMES.get(&c[2]).cloned().unwrap_or_else(|| format!("0x{:02x}", c[2]))); }
    if c[0] == MACRO_CODE && (c[1] as usize) < MACRO_COUNT { return format!("macro({},{})", c[1], c[2].max(1)); }
    for (n, a) in MOUSE_ACTIONS.iter() { if a == c { return (*n).to_string(); } }
    if c == &[0, 0, 0, 0] { return "disabled".into(); }
    format!("raw({})", c.iter().map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(" "))
}

/// Parse macro text: lines of "down KEY", "up KEY", "press KEY", "delay MS",
/// "mdown left", "mup left". Returns 200-byte padded macro.
pub fn encode_macro(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() != 2 { return Err(format!("line {}: expected '<action> <key or ms>'", i + 1)); }
        let action = parts[0].to_lowercase();
        let arg = parts[1];
        match action.as_str() {
            "down" | "up" => {
                let u = lookup_key(arg).ok_or_else(|| format!("line {}: unknown key '{}'", i + 1, arg))?;
                out.push(if action == "down" { 0x84 } else { 0x04 });
                out.extend_from_slice(&[u, 0]);
            }
            "press" => {
                let u = lookup_key(arg).ok_or_else(|| format!("line {}: unknown key '{}'", i + 1, arg))?;
                out.extend_from_slice(&[0x84, u, 0, 0x04, u, 0]);
            }
            "mdown" | "mup" => {
                let mask = match arg.to_lowercase().as_str() {
                    "left" => 0x01, "right" => 0x02, "middle" => 0x04, "back" => 0x08, "forward" => 0x10,
                    _ => return Err(format!("line {}: unknown mouse button '{}'", i + 1, arg)),
                };
                out.push(if action == "mdown" { 0x81 } else { 0x01 });
                out.extend_from_slice(&[mask, 0]);
            }
            "delay" => {
                let ms: u16 = arg.parse().map_err(|_| format!("line {}: bad delay", i + 1))?;
                if !(10..=60000).contains(&ms) { return Err(format!("line {}: delay must be 10-60000 ms", i + 1)); }
                let mut rem = (ms / 10) as u16;
                while rem > 0 { out.extend_from_slice(&[0x06, rem.min(255) as u8, 0]); rem -= rem.min(255); }
            }
            _ => return Err(format!("line {}: unknown action '{}'", i + 1, action)),
        }
    }
    if out.len() > MACRO_SIZE { return Err(format!("macro too long: {} bytes (max {})", out.len(), MACRO_SIZE)); }
    out.resize(MACRO_SIZE, 0); // pad with 00, never ff
    Ok(out)
}

/// Decode a 200-byte macro into text lines.
pub fn decode_macro(data: &[u8]) -> String {
    let mut lines = Vec::new();
    for chunk in data.chunks_exact(3) {
        let (op, arg) = (chunk[0], chunk[1]);
        if op == 0x00 || op == 0xff { break; }
        match op {
            0x84 => lines.push(format!("down {}", HID_NAMES.get(&arg).cloned().unwrap_or_else(|| format!("0x{:02x}", arg)))),
            0x04 => lines.push(format!("up {}", HID_NAMES.get(&arg).cloned().unwrap_or_else(|| format!("0x{:02x}", arg)))),
            0x06 => lines.push(format!("delay {}", arg as u16 * 10)),
            0x81 | 0x01 => {
                let name = match arg { 1 => "left", 2 => "right", 4 => "middle", 8 => "back", 16 => "forward", _ => "?" };
                lines.push(format!("{} {}", if op == 0x81 { "mdown" } else { "mup" }, name));
            }
            _ => lines.push(format!("raw {:02x} {:02x} 00", op, arg)),
        }
    }
    lines.join("\n")
}

/// Built-in button functions from the OEM M908WB configurator (with device codes).
pub const PRESETS: [(&str, [u8; 4]); 30] = [
    ("Button Off",        [0x00, 0, 0, 0]),
    ("Left Button",       [0x81, 0, 0, 0]),
    ("Right Button",      [0x82, 0, 0, 0]),
    ("Middle Button",     [0x83, 0, 0, 0]),
    ("Backward",          [0x84, 0, 0, 0]),
    ("Forward",           [0x85, 0, 0, 0]),
    ("DPI Switch",        [0x88, 0, 0, 0]),
    ("DPI +",             [0x8a, 0, 0, 0]),
    ("DPI -",             [0x89, 0, 0, 0]),
    ("Profile Switch",    [0x8d, 0, 0, 0]),
    ("Scroll Up",         [0x8b, 0, 0, 0]),
    ("Scroll Down",       [0x8c, 0, 0, 0]),
    ("Fire Key",          [0x99, 0x81, 0x03, 0x0a]),
    ("Play/Pause",        [0x8e, 0x01, 0xcd, 0]),
    ("Stop",              [0x8e, 0x01, 0xb7, 0]),
    ("Previous Track",    [0x8e, 0x01, 0xb6, 0]),
    ("Next Track",        [0x8e, 0x01, 0xb5, 0]),
    ("Volume Up",         [0x8e, 0x01, 0xe9, 0]),
    ("Volume Down",       [0x8e, 0x01, 0xea, 0]),
    ("Mute",              [0x8e, 0x01, 0xe2, 0]),
    ("Browser Home",      [0x8e, 0x01, 0xff, 0x1f]),
    ("Browser Backward",  [0x8e, 0x01, 0xff, 0x20]),
    ("Browser Forward",   [0x8e, 0x01, 0xff, 0x21]),
    ("Browser Stop",      [0x8e, 0x01, 0xff, 0x22]),
    ("Browser Refresh",   [0x8e, 0x01, 0xff, 0x23]),
    ("Browser Search",    [0x8e, 0x01, 0xff, 0x24]),
    ("Browser Favorite",  [0x8e, 0x01, 0xff, 0x25]),
    ("My Computer",       [0x8e, 0x01, 0xff, 0x1b]),
    ("DPI LED Toggle",    [0x9b, 0x01, 0, 0]),
    ("LED Mode Switch",   [0x9b, 0x04, 0, 0]),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combo_encoding() {
        assert_eq!(button_code("ctrl+v").unwrap(), [0x8f, 0x01, 0x19, 0]);
        assert_eq!(button_code("Ctrl+Shift+a").unwrap(), [0x8f, 0x03, 0x04, 0]);
        assert_eq!(describe_button(&[0x8f, 0x01, 0x19, 0]), "ctrl+v");
    }
}
