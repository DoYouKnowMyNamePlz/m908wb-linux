//! Wire protocol for the M908WB / M908SE (connected device: 36b7:fd16 "ARM USB Gaming Mouse").
//! Reverse-engineered from the OEM RDCfg.exe and validated empirically on this device:
//! read -> sensible factory config, write -> read-back -> restore all confirmed.
//! Public protocol references for the same report format: dokutan/mouse_m908,
//! HallowDance/x39tool (GPL-3.0). The M908 is a different product; these are
//! used only as wire-format references, not as a product identification.

pub const REPORT_ID: u8 = 0x02;
pub const REPORT_LEN: usize = 16; // 15 data bytes + report id

// Commands (data bytes after report id 0x02)
pub const CMD_START: u8 = 0xF5;
pub const CMD_START_ARG: u8 = 0x00;
pub const CMD_FINISH_ARG: u8 = 0x01;
pub const CMD_READ: u8 = 0xF2;
pub const CMD_WRITE: u8 = 0xF3;
pub const CMD_APPLY: u8 = 0xF1;

// Memory map
pub const ACTIVE_PROFILE: u16 = 0x2C;
pub const PROFILE_BASES: [u16; 5] = [0x40, 0x100, 0x1B0, 0x260, 0x310];
pub const POLLING_ADDRS: [u16; 5] = [0x32, 0x34, 0x36, 0x38, 0x3A];
pub const LIGHTING_ADDRS: [u16; 5] = [0x448, 0x450, 0x458, 0x460, 0x468];
pub const PROFILE_STAGE_COUNT: u16 = 0x00;
pub const PROFILE_CURRENT_STAGE: u16 = 0x02;
pub const PROFILE_DPI: u16 = 0x04;
pub const PROFILE_BUTTONS: u16 = 0x42;
pub const DPI_STAGE_SIZE: usize = 6;
pub const BUTTON_SIZE: usize = 4;
pub const BUTTON_SLOTS: usize = 24;
pub const MEM_SIZE: usize = 0x478 + 0xC8 * 15;

// Polling rate codes (per profile byte)
pub const POLLING_RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];

// Lighting: (name, mode byte, mode2 byte) - from the original M908 protocol tables.
// Validated against this M908WB's factory configuration: P1 = 01 02 (static),
// P2-P5 = 02 00 (wave). "cycle" is an alias for rainbow.
pub const LIGHT_MODES: [(&str, u8, u8); 12] = [
    ("off",              0x00, 0x00),
    ("static",           0x01, 0x02),
    ("breathing",        0x01, 0x04),
    ("rainbow",          0x01, 0x08),
    ("cycle",            0x01, 0x08),
    ("breathing-rainbow",0x01, 0x01),
    ("flashing",         0x01, 0x10),
    ("wave",             0x02, 0x00),
    ("reactive-button",  0x03, 0x00),
    ("random",           0x04, 0x00),
    ("alternating",      0x06, 0x00),
    ("reactive",         0x07, 0x00),
];

pub fn light_mode_name(mode: u8, mode2: u8) -> &'static str {
    LIGHT_MODES.iter().find(|(_, m1, m2)| *m1 == mode && *m2 == mode2)
        .map(|(n, _, _)| *n)
        .unwrap_or("custom")
}

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("invalid parameter: {0}")]
    Invalid(String),
    #[error("device read failed at 0x{addr:04x}")]
    Read { addr: u16 },
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(" ")
}
