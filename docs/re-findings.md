# REDRAGON M908WB (RDCfg.exe) – reverse engineering notes

## Scope / evidence
- Input (not executed): `/home/derpderpingtonishere/Downloads/REDRAGON M908WB Gaming Mouse.exe`
- SHA-256: `22d1b4af8415fc4b06923023117e41264a4eda2cd8dee2f03e4314d93f3a926e`
- `file`: PE32 executable (GUI) Intel i386; Inno Setup installer (strings: "Inno Setup Setup Data (5.5.7) (u)").
- Extraction (read-only): `innoextract` -> `app/` payload.

## Extracted components (observed)
- `app/RDCfg.exe` (PE32 i386, Qt5Widgets GUI, stripped). Imports hidapi.dll: `hid_init/exit/enumerate/open_path/read/send_feature_report/get_feature_report/close`.
- `app/HIDApi.dll` (hidapi Windows build). 
- `app/HidDevice.dll` (custom wrapper; exports HidDevice_Open/Close/SetMultiFeature/GetMultiFeature/MultiWrite/SetReadCallBack). PDB string: `d:\work\multimouse\actionmail\DSW\Debug\HidDevice.pdb`. Not imported by RDCfg.exe.
- `app/Default.bin` product metadata: `Name=REDRAGON M908WB`, `Mouse1=5077 (0x13D5) Mouse2=55412 (0xD874) Mouse3=10082 (0x2762) Mouse4=10141 (0x279D)`, `Light=3`, `BTTYPE=1`, 6 button slots.
- `app/Config.ini` and `app/REDRAGON Gaming Mouse/REDRAGON M908WB/Config.ini` (profiles/DPI/LED/button/macro schema).
- Skin/lang assets.

## Device identification (observed strings/config)
- RDCfg.exe strings contain HID path regexes:
  - `HID#VID_(?<vid>\w{4})&PID_(?<pid>\w{4})&mi_02&col01`
  - `HID#VID_(?<vid>\w{4})&PID_(?<pid>\w{4})&mi_02&col02`
- `Config.ini [Mouse_List]` entries (VID dec 1241 = 0x04D9, Redragon/Sino Wealth vendor):
  - PID 64585 (0xFC49), usage_page 0x000C/usage 1 and usage_page 0xFF40(65440)/usage 1, ver 768-1023
  - PID 64598 (0xFC56), ver 256-511
  - PID 64575 (0xFC3F), ver 0-0
- UI strings: profiles, DPI, poll rate, macros, LED, angle/lift, "NO MOUSE DETECTED!" etc.

## HID protocol (static RE, inferred from disassembly; not runtime-validated on this machine)
All observed commands use `hid_send_feature_report` with 16-byte buffers (code zeroes 32 bytes then sends 16). Common header pattern: bytes `02 f3 ...` / `02 f1 ...` (little-endian words 0xF302/0xF102 seen).

Observed command builders (RDCfg.exe .text):
- `0x4498D0`: report `[02 F5 <profile/index?> ...]` (len 16) then Sleep(50ms). ("select profile/DPI?" - used by UI profile selection; exact semantic needs confirmation)
- `0x449970`: report `[02 F3 3E 00 02 ...]` (len 16), Sleep(10ms). (mode/keymap init)
- `0x449A20` (large): LED/mode packets. Builds 64-byte blocks containing `0x04 46 F3 03` header-like dword and per-slot color/mode data; sends with `02 F1 02 04` commit (len 64/16 observed in code paths). Contains strings "SendLedState..." / "SendLedStateWithData...".
- `0x44AC00` area: poll rate / params; builds `[02 F3 ... 38 04 ...]` includes bytes from globals (poll rate/index). Strings "SendPollRate Unable..." (3 variants). Followed by commit `02 F1 02 08`.
- `0x44AE..`: scroll speed (`SendScrollSpeed...`).
- `0x44B158` (large): button/key mapping packet builder; maps key codes to device-specific codes, sends feature report then `02 F1 02 02` commit. ("SendButtonRefesh..." strings)
- `0x44B790`: DPI/LED refresh (`02 F3 ... 2A ... 02` then commit `02 F1 02 08`), Sleep(100ms). String "Send dpi led Refesh...".

Commit/ack pattern observed repeatedly:
- data packet via `hid_send_feature_report(handle, buf, 16 or 64)`
- sleep 10-50ms
- commit packet `02 F1 02 04/08/02` (16 bytes)

## Config schema (observed)
- Profiles (5): `PROFILE_n` with `pollrate`, `dpi` (active stage), 5 DPI stages (`DPI_INFO_i_x/y/xy/link/used`), button mappings (`BUTTON_INFO_n_Fun/KeyNumber/LoopNumber/KeyInfo_*`), mouse speed/scroll/double-click.
- LED: `LED_MODE_n_RGB/h/s/v/bright/breath` and `LedMode`.
- Device list: VID/PID/usage/usage_page/version range.

## Linux implementation notes
- Mouse is standard HID for normal use; only configuration needs vendor HID feature reports.
- Linux access requires hidraw permission for VID 0x04D9 PID 0xFC49/FC56/FC3F (udev rule).
- The M908WB **is connected** and appears as `36B7:FD16` "ARM USB Gaming Mouse" (not the 04D9 PID the Windows config expects). The user confirmed this is the M908WB.
- Runtime confirmation: the vendor config interface `/dev/hidraw3` (usage page `0xFFA0`, usage 1, iface 2) declares feature reports ID 2 = 15 bytes and ID 3 = 63 bytes, exactly matching the 16-byte and 64-byte command buffers found statically in `RDCfg.exe`. This confirms the device speaks the reverse-engineered protocol.

## Product naming (corrected)
- The connected device is the **M908WB, also known as M908SE**. It is **not** the M908 (a different product).
- Public projects documenting a compatible wire format (`dokutan/mouse_m908`, `HallowDance/x39tool`) are used as **wire-format references only**, not as product identification.

## Validated wire protocol (on the connected M908WB)
Confirmed empirically by reading memory from `36B7:FD16`:
- `SET_FEATURE` report 2, 15 data bytes (report id `0x02` in byte 0). `GET_FEATURE` report 2 returns replies.
- Commands: `f5 00` start session; `f2 <lo> <hi> <len>` read (len<=8, reply data at [7:]); `f3 <lo> <hi> <len> 00 00 00 <data>` write; `f5 01` finish/commit; `f1 02 <mask>` apply.
- Memory map confirmed: active profile `0x2C` (0-based); polling per profile `0x32+2p` (1=1000,2=500,4=250,8=125 Hz); profile bases `0x40,0x100,0x1b0,0x260,0x310`; stage count at base+0, current stage base+2, DPI stages base+4 (6 bytes each); lighting `0x448+8p` = `80,R,G,B,mode,speed,mode2,brightness`.
- Observed factory defaults: profile 1 purple `#a000a0` solid, P2 blue `#0000ff`, P3 green `#00ff00`, P4 magenta `#ff00ff`, P5 yellow `#ffff00`, all 1000 Hz, 5 DPI stages.
- Write validation: set P1 lighting to solid red -> read back `#ff0000 mode=1 speed=1 bri=3` -> restored from backup -> read back original `#a000a0 mode=1 speed=0 bri=3`. All read-backs matched.
- Existing open-source M908 tools (different PID) confirm same family protocol shape; this build targets M908WB PIDs from config.

## Buttons and macros (validated on M908WB)
- Button slots: `PROFILE_BASE + 0x42 + 4*slot`, 24 slots. Factory defaults decoded correctly (left/right/middle/fire/DPI±/side keys/profile/scroll).
- Button code: 4 bytes. `81/82/83` left/right/middle, `88` DPI cycle, `89/8a` DPI±, `8b/8c` scroll, `8d` profile, `94/95` profile±, `99 81 03 0a` fire, `9b 04` LED mode, `9b 01` DPI LED, `8e 01 <usage>` media, `90 00 <HID usage> 00` keyboard key, `91 <macro> <times> 00` macro, `00` disabled.
- Macros: `0x478 + 0xC8*n`, n=0..14, 200 bytes each, pad with `00` (erased = `ff`).
- Macro events: `84 <usage> 00` down, `04 <usage> 00` up, `06 <t> 00` delay (t*10 ms), `81/01 <mask> 00` mouse down/up, `00` end.
- Write validation: side button set to `key:a` and read back correctly; macro 0 written with Shift+a sequence and decoded back exactly; both restored from backup with all settings intact.
- Fixed a critical bug found during this work: `write_changes` now takes an absolute `base` address; previously macro writes targeted address 0 (device restored from backup immediately after discovery).

## LED effects (validated on M908WB)
Effect table from the original M908 protocol constants (`dokutan/mouse_m908/include/data.cpp`), confirmed by write/read-back on the connected M908WB:
`00 00` off · `01 01` breathing-rainbow · `01 02` static · `01 04` breathing · `01 08` rainbow/cycle · `01 10` flashing · `02 00` wave · `03 00` reactive-button · `04 00` random · `06 00` alternating · `07 00` reactive.
Factory defaults decoded: P1 `01 02` (static purple), P2-P5 `02 00` (wave). All 12 effects written and read back with correct names/bytes; original config restored.
An earlier generic 5-effect list (from x39 firmware) was incorrect for this device and was replaced.

## Onboard memory save
Individual writes commit with `f5 01`. `save_to_memory()` reads the full 4144-byte config (0x000-0x102F), writes every byte back in <=8-byte runs with a session commit, verifies by full read-back, then sends the official apply sequence (`f5 00`, `f1 02` masks 01/08/04/02/08, `f5 01`). Validated via CLI `save` and GUI "Save all settings to mouse onboard memory" button; read-back verification passed and all settings remained intact.
