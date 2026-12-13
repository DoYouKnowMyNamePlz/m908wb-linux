use clap::{Parser, Subcommand};
use m908wb::{device::M908wb, keymap, protocol as p};

#[derive(Parser, Debug)]
#[command(name = "m908wb", about = "REDRAGON M908WB / M908SE Linux configurator (validated protocol)")]
struct Cli {
    #[arg(long)]
    verbose: bool,
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// List matching vendor HID interfaces
    List,
    /// Device / protocol information
    Info,
    /// Read current configuration from device memory
    Status,
    /// Dump the raw feature reports (IDs 1-8)
    Dump,
    /// Read N bytes of device memory (debug)
    ReadMem { addr: String, #[arg(default_value = "8")] len: usize },
    /// Save device configuration memory to a binary file
    Backup { path: String },
    /// Restore configuration memory from a backup file
    Restore { path: String },
    /// Set active profile (1-5)
    SetProfile { profile: u8 },
    /// Set polling rate for a profile (125/250/500/1000 Hz)
    SetPollRate { hz: u16, #[arg(default_value = "1")] profile: u8 },
    /// Set lighting for a profile: mode name or index, RRGGBB, speed 1-8, brightness 0-3
    SetLed {
        mode: String,
        #[arg(default_value = "a000a0")] color: String,
        #[arg(default_value = "5")] speed: u8,
        #[arg(default_value = "3")] brightness: u8,
        #[arg(default_value = "1")] profile: u8,
    },
    /// Set lighting with raw mode bytes (profile, mode1, mode2, RRGGBB, speed 1-8, brightness 1-3)
    SetLedRaw { profile: u8, mode1: u8, mode2: u8, color: String, speed: u8, brightness: u8 },
    /// Set a DPI stage value (profile 1-5, stage 0-4, value = level like 5/10/20/30/40)
    SetDpi { profile: u8, stage: u8, value: u16 },
    /// Set current DPI stage (profile 1-5, stage 0-4)
    SetStage { profile: u8, stage: u8 },
    /// List button slots and their current actions for a profile
    Buttons { #[arg(default_value = "1")] profile: u8 },
    /// Set a button action: slot 0-23, action (left/key:A/macro(0,1)/...)
    SetButton { profile: u8, slot: u8, action: String },
    /// Show a macro (0-14) as text
    Macro { macro_id: u8 },
    /// Set a macro (0-14) from a text file, or stdin with '-'
    SetMacro { macro_id: u8, file: String },
    /// List valid HID key names and mouse actions
    ListKeys,
    /// Send a raw SET_FEATURE report (hex, any length up to 15 bytes)
    Raw { hex: String },
    /// Send the profile-apply sequence the official software uses
    Apply,
    /// Save the full configuration to the mouse's onboard memory (commit + verify + apply)
    Save,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    if cli.verbose { std::env::set_var("RUST_LOG", "debug"); }
    env_logger::init();

    match cli.cmd {
        Command::List => {
            let api = hidapi::HidApi::new()?;
            for d in M908wb::list(&api) {
                println!("vid={:04x} pid={:04x} usage_page={:04x} usage={:04x} iface={} path={}",
                    d.vendor_id(), d.product_id(), d.usage_page(), d.usage(),
                    d.interface_number(), d.path().to_string_lossy());
            }
        }
        Command::Info => {
            println!("REDRAGON M908WB / M908SE Linux configurator");
            println!("Validated on the connected M908WB (USB 36B7:FD16, 'ARM USB Gaming Mouse').");
            println!("Vendor config interface: usage page 0xFFA0, report ID 2 (15-byte SET/GET_FEATURE).");
            println!("Protocol: start f5 00 | read f2 <lo> <hi> <len> | write f3 <lo> <hi> <len> 00 00 00 <data> | finish f5 01");
            println!("Wire-format references: dokutan/mouse_m908, HallowDance/x39tool (GPL-3.0). M908 is a different product.");
            println!("See docs/re-findings.md for evidence and validation.");
        }
        Command::Dump => {
            let dev = M908wb::open()?;
            for id in 1u8..=8 {
                match dev.get() {
                    Ok(r) => println!("report {}: {}", id, p::hex(&r)),
                    Err(e) => println!("report {}: ERROR {}", id, e),
                }
            }
        }
        Command::ReadMem { addr, len } => {
            let addr = parse_u16(&addr)?;
            let dev = M908wb::open()?;
            let r = dev.read8(addr, len)?;
            println!("0x{:04x}: {}", addr, p::hex(&r));
        }
        Command::Status => {
            let dev = M908wb::open()?;
            let mem = dev.read_memory(0, 0x478)?;
            let active = mem[p::ACTIVE_PROFILE as usize] as usize + 1;
            println!("Active profile: {}", active);
            for (i, &a) in p::POLLING_ADDRS.iter().enumerate() {
                let hz = p::POLLING_RATES.iter().find(|(_, c)| *c == mem[a as usize]).map(|(h, _)| *h);
                println!("Profile {}: polling={} Hz, DPI stages={}, current stage={}, lighting={}",
                    i + 1, hz.map(|h| h.to_string()).unwrap_or_else(|| format!("raw 0x{:02x}", mem[a as usize])),
                    mem[p::PROFILE_BASES[i] as usize + p::PROFILE_STAGE_COUNT as usize],
                    mem[p::PROFILE_BASES[i] as usize + p::PROFILE_CURRENT_STAGE as usize],
                    light_str(&mem[p::LIGHTING_ADDRS[i] as usize..p::LIGHTING_ADDRS[i] as usize + 8]));
            }
            println!("(Full memory image saved with: m908wb backup <file>)");
        }
        Command::Backup { path } => {
            let dev = M908wb::open()?;
            let mem = dev.read_memory(0, p::MEM_SIZE)?;
            std::fs::write(&path, &mem)?;
            println!("Saved {} bytes to {}", mem.len(), path);
        }
        Command::Restore { path } => {
            let mem = std::fs::read(&path)?;
            if mem.len() < 0x478 { return Err("backup too short".into()); }
            let dev = M908wb::open()?;
            let cur = dev.read_memory(0, mem.len())?;
            let n = dev.write_changes(0, &cur, &mem)?;
            println!("Applied {} changed byte runs from {}", n, path);
        }
        Command::SetProfile { profile } => {
            check_profile(profile)?;
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            mem[p::ACTIVE_PROFILE as usize] = profile - 1;
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            dev.apply_profile_switch()?;
            println!("Active profile set to {}", profile);
        }
        Command::SetPollRate { hz, profile } => {
            check_profile(profile)?;
            let code = p::POLLING_RATES.iter().find(|(h, _)| *h == hz).map(|(_, c)| *c)
                .ok_or("poll rate must be 125/250/500/1000")?;
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            mem[p::POLLING_ADDRS[profile as usize - 1] as usize] = code;
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            println!("Profile {} polling set to {} Hz", profile, hz);
        }
        Command::SetLed { mode, color, speed, brightness, profile } => {
            check_profile(profile)?;
            if speed < 1 || speed > 8 { return Err("speed must be 1-8 (1 fastest)".into()); }
            if !(1..=3).contains(&brightness) { return Err("brightness must be 1-3".into()); }
            let (m1, m2) = light_mode(&mode)?;
            let rgb = parse_rgb(&color)?;
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            let a = p::LIGHTING_ADDRS[profile as usize - 1] as usize;
            mem[a] = 0x80;
            mem[a + 1..a + 4].copy_from_slice(&rgb);
            mem[a + 4] = m1;
            mem[a + 5] = speed;
            mem[a + 6] = m2;
            mem[a + 7] = brightness;
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            println!("Profile {} lighting: mode={} color=#{:02x}{:02x}{:02x} speed={} brightness={}",
                profile, mode, rgb[0], rgb[1], rgb[2], speed, brightness);
        }
        Command::SetLedRaw { profile, mode1, mode2, color, speed, brightness } => {
            check_profile(profile)?;
            if speed < 1 || speed > 8 { return Err("speed must be 1-8".into()); }
            if brightness < 1 || brightness > 3 { return Err("brightness must be 1-3".into()); }
            let rgb = parse_rgb(&color)?;
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            let a = p::LIGHTING_ADDRS[profile as usize - 1] as usize;
            mem[a] = 0x80;
            mem[a + 1..a + 4].copy_from_slice(&rgb);
            mem[a + 4] = mode1; mem[a + 5] = speed; mem[a + 6] = mode2; mem[a + 7] = brightness;
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            println!("Profile {} lighting raw: mode={:02x} {:02x} ({}) color=#{:02x}{:02x}{:02x} speed={} brightness={}",
                profile, mode1, mode2, p::light_mode_name(mode1, mode2), rgb[0], rgb[1], rgb[2], speed, brightness);
        }
        Command::SetDpi { profile, stage, value } => {
            check_profile(profile)?;
            if stage > 4 { return Err("stage must be 0-4".into()); }
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            let a = p::PROFILE_BASES[profile as usize - 1] as usize + p::PROFILE_DPI as usize + p::DPI_STAGE_SIZE * stage as usize;
            mem[a] = 1;
            mem[a + 1..a + 3].copy_from_slice(&value.to_le_bytes());
            mem[a + 3..a + 5].copy_from_slice(&value.to_le_bytes());
            mem[a + 5] = 0;
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            println!("Profile {} DPI stage {} set to level {}", profile, stage, value);
        }
        Command::SetStage { profile, stage } => {
            check_profile(profile)?;
            if stage > 4 { return Err("stage must be 0-4".into()); }
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            let a = p::PROFILE_BASES[profile as usize - 1] as usize + p::PROFILE_CURRENT_STAGE as usize;
            mem[a] = stage;
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            println!("Profile {} current DPI stage set to {}", profile, stage);
        }
        Command::Buttons { profile } => {
            check_profile(profile)?;
            let dev = M908wb::open()?;
            let mem = dev.read_memory(0, 0x478)?;
            println!("Profile {} buttons:", profile);
            for slot in 0..24usize {
                let a = p::PROFILE_BASES[profile as usize - 1] as usize + p::PROFILE_BUTTONS as usize + 4 * slot;
                let code = [mem[a], mem[a + 1], mem[a + 2], mem[a + 3]];
                println!("  {:2} {:16} {}", slot, keymap::BUTTON_SLOT_NAMES[slot], keymap::describe_button(&code));
            }
        }
        Command::SetButton { profile, slot, action } => {
            check_profile(profile)?;
            if slot > 23 { return Err("slot must be 0-23".into()); }
            let code = keymap::button_code(&action)?;
            let dev = M908wb::open()?;
            let mut mem = dev.read_memory(0, 0x478)?;
            let a = p::PROFILE_BASES[profile as usize - 1] as usize + p::PROFILE_BUTTONS as usize + 4 * slot as usize;
            mem[a..a + 4].copy_from_slice(&code);
            dev.write_changes(0, &dev.read_memory(0, 0x478)?, &mem)?;
            println!("Profile {} slot {} ({}) = {}", profile, slot, keymap::BUTTON_SLOT_NAMES[slot as usize], keymap::describe_button(&code));
        }
        Command::Macro { macro_id } => {
            if macro_id as usize >= keymap::MACRO_COUNT { return Err("macro must be 0-14".into()); }
            let dev = M908wb::open()?;
            let a = 0x478 + keymap::MACRO_SIZE * macro_id as usize;
            let mem = dev.read_memory(a, a + keymap::MACRO_SIZE)?;
            println!("{}", keymap::decode_macro(&mem));
        }
        Command::SetMacro { macro_id, file } => {
            if macro_id as usize >= keymap::MACRO_COUNT { return Err("macro must be 0-14".into()); }
            let text = if file == "-" {
                let mut t = String::new(); std::io::Read::read_to_string(&mut std::io::stdin(), &mut t)?; t
            } else { std::fs::read_to_string(&file)? };
            let data = keymap::encode_macro(&text)?;
            let dev = M908wb::open()?;
            let a = 0x478 + keymap::MACRO_SIZE * macro_id as usize;
            let cur = dev.read_memory(a, a + keymap::MACRO_SIZE)?;
            dev.write_changes(a, &cur, &data)?;
            println!("Macro {} written ({} bytes)", macro_id, data.len());
        }
        Command::ListKeys => {
            println!("Mouse actions:");
            for (n, c) in keymap::MOUSE_ACTIONS.iter() { println!("  {:14} ({} )", n, p::hex(c)); }
            println!("Special: disabled, macro(N,T), key:NAME or NAME (HID key)");
            let mut keys: Vec<_> = keymap::HID_KEYS.keys().collect(); keys.sort();
            println!("HID keys: {}", keys.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "));
        }
        Command::Raw { hex } => {
            let bytes = parse_hex(&hex)?;
            let dev = M908wb::open()?;
            dev.send(&bytes)?;
            println!("Sent SET_FEATURE: {}", p::hex(&bytes));
        }
        Command::Apply => {
            let dev = M908wb::open()?;
            dev.apply_profile_switch()?;
            println!("Sent profile-apply sequence");
        }
        Command::Save => {
            let dev = M908wb::open()?;
            dev.save_to_memory()?;
            println!("Saved full configuration to mouse onboard memory (verified).");
        }
    }
    Ok(())
}

fn check_profile(p: u8) -> Result<(), Box<dyn std::error::Error>> {
    if !(1..=5).contains(&p) { Err("profile must be 1-5".into()) } else { Ok(()) }
}

fn light_mode(s: &str) -> Result<(u8, u8), Box<dyn std::error::Error>> {
    let s = s.to_lowercase();
    if let Ok(i) = s.parse::<usize>() {
        p::LIGHT_MODES.get(i).map(|(_, a, b)| (*a, *b)).ok_or_else(|| "mode index out of range".into())
    } else {
        p::LIGHT_MODES.iter().find(|(n, _, _)| *n == s || (*n == "rainbow" && s == "cycle"))
            .map(|(_, a, b)| (*a, *b)).ok_or_else(|| "unknown mode (off/static/breathing/rainbow/cycle/breathing-rainbow/flashing/wave/reactive-button/random/alternating/reactive)".into())
    }
}

fn light_str(b: &[u8]) -> String {
    format!("#{:02x}{:02x}{:02x} {} ({:02x} {:02x}) speed={} bri={}",
        b[1], b[2], b[3], p::light_mode_name(b[4], b[6]), b[4], b[6], b[5], b[7])
}

fn parse_u16(s: &str) -> Result<u16, Box<dyn std::error::Error>> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Ok(u16::from_str_radix(h, 16)?)
    } else { Ok(s.parse()?) }
}

fn parse_hex(s: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let s = s.trim().replace(' ', "");
    if s.len() % 2 != 0 { return Err("hex length must be even".into()); }
    (0..s.len()).step_by(2).map(|i| Ok(u8::from_str_radix(&s[i..i + 2], 16)?)).collect()
}

fn parse_rgb(s: &str) -> Result<[u8; 3], Box<dyn std::error::Error>> {
    let b = parse_hex(s)?;
    if b.len() != 3 { return Err("color must be RRGGBB hex".into()); }
    Ok([b[0], b[1], b[2]])
}
