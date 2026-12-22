use hidapi::{HidApi, HidDevice, DeviceInfo};
use std::sync::Mutex;
use crate::protocol::{self, CommandError};

/// Cached HID API handle. Enumerating all HID devices is relatively slow; the
/// handle is process-wide and only ever used to open our exact VID/PID devices.
static HID_API: Mutex<Option<HidApi>> = Mutex::new(None);

pub const KNOWN: [(u16, u16); 5] = [
    (0x36B7, 0xFD16), // M908WB as connected (Puya clone)
    (0x36B7, 0xFD13), // E-YOOSO X-39 Pro / M908 clone
    (0x04D9, 0xFC49),
    (0x04D9, 0xFC56),
    (0x04D9, 0xFC3F),
];

pub struct M908wb {
    dev: HidDevice,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("hidapi: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("no matching vendor HID interface found (tried M908WB 36b7:fd16 and M908 04d9:fc49/fc56/fc3f)")]
    NotFound,
    #[error("protocol: {0}")]
    Protocol(#[from] CommandError),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

impl M908wb {
    pub fn list<'a>(api: &'a HidApi) -> Vec<&'a DeviceInfo> {
        api.device_list()
            .filter(|d| KNOWN.iter().any(|(v, p)| d.vendor_id() == *v && d.product_id() == *p))
            .collect()
    }

    pub fn open() -> Result<Self, Error> {
        // Cache the HID API handle; only refresh the device list, never write.
        let mut guard = HID_API.lock().map_err(|e| Error::Protocol(
            CommandError::Invalid(format!("HID API lock: {}", e))))?;
        if guard.is_none() { *guard = Some(HidApi::new()?); }
        let api = guard.as_mut().unwrap();
        api.refresh_devices()?;
        // Prefer the vendor config interface (usage page 0xFFA0)
        for d in api.device_list() {
            if !KNOWN.iter().any(|(v, p)| d.vendor_id() == *v && d.product_id() == *p) { continue; }
            if d.usage_page() != 0xFFA0 { continue; }
            log::info!("opening {:04x}:{:04x} usage_page={:04x} iface={} path={:?}",
                d.vendor_id(), d.product_id(), d.usage_page(), d.interface_number(), d.path());
            if let Ok(dev) = d.open_device(&api) { return Ok(Self { dev }); }
        }
        for d in api.device_list() {
            if !KNOWN.iter().any(|(v, p)| d.vendor_id() == *v && d.product_id() == *p) { continue; }
            log::warn!("fallback {:04x}:{:04x} usage_page={:04x} path={:?}",
                d.vendor_id(), d.product_id(), d.usage_page(), d.path());
            if let Ok(dev) = d.open_device(&api) { return Ok(Self { dev }); }
        }
        Err(Error::NotFound)
    }

    /// SET_FEATURE report 2 with 15 data bytes (report id 0x02 in byte 0).
    pub fn send(&self, payload: &[u8]) -> Result<(), Error> {
        let mut buf = [0u8; protocol::REPORT_LEN];
        buf[0] = protocol::REPORT_ID;
        let n = payload.len().min(15);
        buf[1..1 + n].copy_from_slice(&payload[..n]);
        log::debug!("SET_FEATURE: {}", protocol::hex(&buf));
        self.dev.send_feature_report(&buf)?;
        Ok(())
    }

    /// GET_FEATURE report 2 -> 15 data bytes.
    pub fn get(&self) -> Result<[u8; 15], Error> {
        let mut buf = [0u8; protocol::REPORT_LEN];
        buf[0] = protocol::REPORT_ID;
        let n = self.dev.get_feature_report(&mut buf)?;
        let mut out = [0u8; 15];
        if n > 1 { out.copy_from_slice(&buf[1..n.min(16)]); }
        log::debug!("GET_FEATURE ({} data): {}", n.saturating_sub(1), protocol::hex(&out));
        Ok(out)
    }

    pub fn start_session(&self) -> Result<(), Error> {
        self.send(&[protocol::CMD_START, protocol::CMD_START_ARG])
    }
    pub fn finish_session(&self) -> Result<(), Error> {
        self.send(&[protocol::CMD_START, protocol::CMD_FINISH_ARG])
    }

    /// Read up to 8 bytes at addr; retries once by restarting the session.
    pub fn read8(&self, addr: u16, len: usize) -> Result<Vec<u8>, Error> {
        let len = len.min(8);
        for _ in 0..3 {
            self.send(&[protocol::CMD_READ, (addr & 0xff) as u8, (addr >> 8) as u8, len as u8])?;
            let r = self.get()?;
            if r[1] as u16 | ((r[2] as u16) << 8) == addr && r[3] as usize == len {
                return Ok(r[7..7 + len].to_vec());
            }
            self.start_session()?;
        }
        Err(CommandError::Read { addr }.into())
    }

    /// Read up to 16 bytes in one round-trip via 63-byte report 3.
    /// Only valid below 0x478 (the settings area); larger/stale reads were
    /// observed across the settings/macro boundary, so callers must avoid it.
    pub fn read16(&self, addr: u16, len: usize) -> Result<Vec<u8>, Error> {
        let len = len.min(16);
        for _ in 0..2 {
            self.send(&[protocol::CMD_READ, (addr & 0xff) as u8, (addr >> 8) as u8, len as u8])?;
            let mut buf = [0u8; 65];
            buf[0] = 3;
            let n = self.dev.get_feature_report(&mut buf)?;
            // buf: [0]=requested id, [1]=reply id(08), [2..4]=addr, [4]=len, [8..]=data
            if n > 8 && buf[2] as u16 | ((buf[3] as u16) << 8) == addr && buf[4] as usize == len {
                return Ok(buf[8..8 + len].to_vec());
            }
            self.start_session()?;
        }
        Err(CommandError::Read { addr }.into())
    }

    pub fn read_memory(&self, start: usize, end: usize) -> Result<Vec<u8>, Error> {
        self.start_session()?;
        let mut mem = Vec::with_capacity(end - start);
        let mut addr = start;
        while addr < end {
            // Fast path: 16-byte report-3 reads inside the settings area only.
            if addr + 16 <= 0x478 && addr + 16 <= end {
                match self.read16(addr as u16, 16) {
                    Ok(d) => { mem.extend(d); addr += 16; continue; }
                    Err(_) => { /* fall through to 8-byte read */ }
                }
            }
            let n = (8).min(end - addr);
            mem.extend(self.read8(addr as u16, n)?);
            addr += n;
        }
        self.finish_session()?;
        Ok(mem)
    }

    /// Write only changed bytes as <=8-byte runs, then verify by reading back.
    /// `base` is the absolute device address corresponding to `old[0]`.
    pub fn write_changes(&self, base: usize, old: &[u8], new: &[u8]) -> Result<usize, Error> {
        let mut runs: Vec<(usize, Vec<u8>)> = Vec::new();
        let mut i = 0;
        while i < new.len() {
            if old[i] != new[i] {
                let mut j = i;
                while j < new.len() && j - i < 8 && old[j] != new[j] { j += 1; }
                runs.push((i, new[i..j].to_vec()));
                i = j;
            } else { i += 1; }
        }
        if runs.is_empty() { return Ok(0); }
        self.start_session()?;
        for (offset, data) in &runs {
            let addr = base + offset;
            let mut payload = vec![protocol::CMD_WRITE, (addr & 0xff) as u8, (addr >> 8) as u8, data.len() as u8, 0, 0, 0];
            payload.extend(data);
            self.send(&payload)?;
        }
        self.finish_session()?;
        std::thread::sleep(std::time::Duration::from_millis(50));
        // Verify only the ranges actually written. This is the same protocol
        // operation as before, just far fewer round-trips.
        let mut bad: Vec<usize> = Vec::new();
        for (offset, data) in &runs {
            let got = self.read8((base + offset) as u16, data.len())?;
            if got != data[..] { bad.push(*offset); }
        }
        if !bad.is_empty() {
            return Err(CommandError::Invalid(format!("verify failed at {}", bad.iter().map(|a| format!("0x{:x}", base + a)).collect::<Vec<_>>().join(", "))).into());
        }
        Ok(runs.len())
    }

    /// Write every byte (not just changed bytes) to the device, in <=8-byte runs.
    pub fn write_all(&self, base: usize, data: &[u8]) -> Result<(), Error> {
        self.start_session()?;
        for (offset, chunk) in data.chunks(8).enumerate() {
            let addr = base + offset * 8;
            let mut payload = vec![protocol::CMD_WRITE, (addr & 0xff) as u8, (addr >> 8) as u8,
                                   chunk.len() as u8, 0, 0, 0];
            payload.extend(chunk);
            self.send(&payload)?;
        }
        self.finish_session()?;
        std::thread::sleep(std::time::Duration::from_millis(80));
        Ok(())
    }

    /// Save the current full configuration to the mouse's onboard memory:
    /// write all bytes, commit (f5 01), then send the official apply sequence.
    pub fn save_to_memory(&self) -> Result<(), Error> {
        let mem = self.read_memory(0, protocol::MEM_SIZE)?;
        self.write_all(0, &mem)?;
        let check = self.read_memory(0, protocol::MEM_SIZE)?;
        if check != mem {
            return Err(CommandError::Invalid("onboard memory verification failed".into()).into());
        }
        // Do NOT send the profile-apply sequence here: it is for switching the
        // active profile and can make the device reload cached lighting, which
        // looked like settings not persisting. Plain write + f5 01 commits them.
        Ok(())
    }

    /// Sequence the official software sends after changing the active profile.
    pub fn apply_profile_switch(&self) -> Result<(), Error> {
        self.start_session()?;
        for mask in [0x01u8, 0x08, 0x04, 0x02, 0x08] {
            self.send(&[protocol::CMD_APPLY, 0x02, mask])?;
        }
        self.finish_session()?;
        Ok(())
    }
}
