//! GTK4 GUI for the REDRAGON M908WB / M908SE configurator.
use gtk4 as gtk;
use gtk::prelude::*;
use gtk::glib;
use gtk::gio::prelude::{ApplicationExt, ListModelExt};
use clap::Parser;
use std::cell::RefCell;
use std::rc::Rc;
use m908wb::{device::M908wb, keymap, protocol as p};
use m908wb::tray::TrayAction;

thread_local! {
    static TRAY_STATUS: RefCell<Option<gtk::Label>> = const { RefCell::new(None) };
}

/// Command line options for the configurator GUI.
#[derive(Parser, Debug)]
#[command(author, version, about = "M908WB / M908SE mouse configurator", long_about = None)]
struct Cli {
    /// Start minimized to the system tray instead of showing the window.
    #[arg(long = "start-tray")]
    start_tray: bool,
}

fn main() {
    let cli = Cli::parse();

    let app = gtk::Application::builder()
        .application_id("io.github.redragon.m908wb")
        .build();

    // Determine whether we are the primary instance BEFORE creating the tray
    // icon. A secondary launch must activate the existing window and exit;
    // otherwise it creates a duplicate tray item with a broken menu.
    app.register(None::<&gtk::gio::Cancellable>).expect("register application");
    if app.is_remote() {
        let _ = app.activate();
        return;
    }

    let _hold = app.hold(); // keep primary alive when window is hidden to tray

    let (tray_tx, tray_rx) = std::sync::mpsc::channel::<TrayAction>();
    m908wb::tray::spawn(tray_tx);

    let windows: Rc<RefCell<Vec<gtk::ApplicationWindow>>> = Rc::new(RefCell::new(Vec::new()));
    let windows_activate = windows.clone();
    app.connect_activate(move |app| {
        // Re-activation (dock icon / tray / DBusActivatable) must show the
        // existing window, never create a second one.
        if let Some(w) = windows_activate.borrow().first() {
            w.present();
            return;
        }
        if cli.start_tray {
            // Start minimized to tray: do not build or show a window.
            return;
        }
        let window = build_ui(app);
        let w = window.clone();
        window.connect_close_request(move |_| {
            w.hide();
            glib::Propagation::Stop
        });
        windows_activate.borrow_mut().push(window);
    });

    let windows_act = windows.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        while let Ok(action) = tray_rx.try_recv() {
            match action {
                TrayAction::ShowWindow => {
                    let app = gtk::Application::default();
                    if let Some(w) = windows_act.borrow().first() {
                        w.present();
                    } else {
                        // Started with --start-tray: create the window on first show.
                        let window = build_ui(&app);
                        let w = window.clone();
                        window.connect_close_request(move |_| { w.hide(); glib::Propagation::Stop });
                        windows_act.borrow_mut().push(window);
                    }
                }
                TrayAction::Quit => std::process::exit(0),
                other => handle_tray_action(other),
            }
        }
        glib::ControlFlow::Continue
    });

    app.run();
}

fn handle_tray_action(action: TrayAction) {
    let status = match TRAY_STATUS.with(|s| s.borrow().clone()) {
        Some(s) => s,
        None => return,
    };
    match action {
        TrayAction::SetProfile(p) => {
            if let Ok(dev) = M908wb::open() {
                if let Ok(mut mem) = dev.read_memory(0, 0x478) {
                    mem[p::ACTIVE_PROFILE as usize] = p - 1;
                    let _ = dev.write_changes(0, &dev.read_memory(0, 0x478).unwrap_or_default(), &mem);
                    let _ = dev.apply_profile_switch();
                    say(&status, format!("Tray: active profile {}", p));
                }
            }
        }
        TrayAction::SetPollRate(hz) => {
            if let Some(code) = p::POLLING_RATES.iter().find(|(h, _)| *h == hz).map(|(_, c)| *c) {
                if let Ok(dev) = M908wb::open() {
                    if let Ok(mut mem) = dev.read_memory(0, 0x478) {
                        mem[p::POLLING_ADDRS[0] as usize] = code;
                        let _ = dev.write_changes(0, &dev.read_memory(0, 0x478).unwrap_or_default(), &mem);
                        say(&status, format!("Tray: polling {} Hz", hz));
                    }
                }
            }
        }
        TrayAction::SetLedEffect(name) => {
            if let Some((_, m1, m2)) = p::LIGHT_MODES.iter().find(|(n, _, _)| *n == name) {
                if let Ok(dev) = M908wb::open() {
                    if let Ok(mut mem) = dev.read_memory(0, 0x478) {
                        let a = p::LIGHTING_ADDRS[0] as usize;
                        mem[a + 4] = *m1; mem[a + 6] = *m2;
                        let _ = dev.write_changes(0, &dev.read_memory(0, 0x478).unwrap_or_default(), &mem);
                        say(&status, format!("Tray: LED effect {}", name));
                    }
                }
            }
        }
        TrayAction::Backup => {
            if let Ok(dev) = M908wb::open() {
                if let Ok(mem) = dev.read_memory(0, p::MEM_SIZE) {
                    let path = format!("{}/m908wb-backup.bin", glib::home_dir().display());
                    match std::fs::write(&path, &mem) {
                        Ok(_) => say(&status, format!("Tray: backed up to {}", path)),
                        Err(e) => say(&status, format!("Tray: backup failed: {}", e)),
                    }
                }
            }
        }
        TrayAction::Save => {
            if let Ok(dev) = M908wb::open() {
                match dev.save_to_memory() {
                    Ok(_) => say(&status, "Tray: saved to onboard memory"),
                    Err(e) => say(&status, format!("Tray: save failed: {}", e)),
                }
            }
        }
        _ => {}
    }
}

fn status_bar() -> gtk::Label {
    let l = gtk::Label::new(Some("Ready. Always back up before making changes."));
    l.set_xalign(0.0);
    l.set_wrap(true);
    l
}

fn say(status: &gtk::Label, msg: impl AsRef<str>) {
    status.set_text(msg.as_ref());
}

/// Wrap a page in a scrolled window that actually fills the available height.
fn add_page(stack: &gtk::Stack, page: &impl IsA<gtk::Widget>, id: &str, title: &str) {
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_min_content_height(360);
    scroll.set_child(Some(page));
    stack.add_titled(&scroll, Some(id), title);
}

fn with_device<T>(status: &gtk::Label, f: impl FnOnce(&M908wb) -> Result<T, m908wb::device::Error>) -> Option<T> {
    match M908wb::open() {
        Ok(dev) => match f(&dev) {
            Ok(v) => Some(v),
            Err(e) => { say(status, format!("Error: {}", e)); None }
        },
        Err(e) => { say(status, format!("Error: {}", e)); None }
    }
}

/// Read a snapshot of device settings memory (profiles + lighting + buttons).
fn settings_snapshot(status: &gtk::Label) -> Option<Vec<u8>> {
    with_device(status, |d| d.read_memory(0, 0x478))
}

/// Convert lighting bytes at `a` into (effect index, gdk RGBA, speed, brightness).
fn lighting_from_mem(mem: &[u8], a: usize) -> (u32, gtk::gdk::RGBA, f64, f64) {
    let mode = mem[a + 4]; let mode2 = mem[a + 6];
    let idx = p::LIGHT_MODES.iter().position(|(_, m1, m2)| *m1 == mode && *m2 == mode2)
        .unwrap_or(1) as u32;
    let rgba = gtk::gdk::RGBA::new(
        mem[a + 1] as f32 / 255.0, mem[a + 2] as f32 / 255.0, mem[a + 3] as f32 / 255.0, 1.0);
    (idx, rgba, mem[a + 5] as f64, mem[a + 7] as f64)
}

/// Write a decoded action into a slot and update the UI.
fn apply_action(slot: usize, action: &str, profile: u8,
                entries: &std::rc::Rc<Vec<(gtk::Entry, gtk::Label, usize)>>,
                status: &gtk::Label) -> bool {
    match keymap::button_code(action) {
        Ok(code) => {
            if with_device(status, |d| {
                let mut m = d.read_memory(0, 0x478)?;
                let a = p::PROFILE_BASES[profile as usize - 1] as usize
                      + p::PROFILE_BUTTONS as usize + 4 * slot;
                m[a..a + 4].copy_from_slice(&code);
                d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
            }).is_some() {
                let desc = keymap::describe_button(&code);
                if let Some((entry, cur, _)) = entries.iter().find(|(_, _, s)| *s == slot) {
                    entry.set_editable(true);
                    entry.set_text(&desc);
                    cur.set_text(&desc);
                }
                say(status, format!("Learned slot {} = {}", slot, desc));
                true
            } else { false }
        }
        Err(e) => { say(status, e); false }
    }
}

fn combo(items: &[&str]) -> gtk::ComboBoxText {
    let c = gtk::ComboBoxText::new();
    for i in items { c.append_text(i); }
    c.set_active(Some(0));
    c
}

fn section(title: &str) -> (gtk::Box, gtk::Label) {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let l = gtk::Label::new(Some(title));
    l.set_xalign(0.0);
    l.add_css_class("title-4");
    b.append(&l);
    (b, l)
}

fn row(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    l.set_width_request(140);
    b.append(&l);
    b.append(widget);
    b
}

fn build_ui(app: &gtk::Application) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("M908WB / M908SE Configurator")
        .default_width(920)
        .default_height(760)
        .build();

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(true);
    window.set_titlebar(Some(&header));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(12); root.set_margin_bottom(12);
    root.set_margin_start(12); root.set_margin_end(12);

    let switcher = gtk::StackSwitcher::new();
    let stack = gtk::Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    switcher.set_stack(Some(&stack));
    root.append(&switcher);
    root.append(&stack);

    let status = status_bar();
    TRAY_STATUS.with(|s| *s.borrow_mut() = Some(status.clone()));
    root.append(&status);
    window.set_child(Some(&root));

    // One read session shared by every tab instead of three separate full reads.
    let snapshot = settings_snapshot(&status);
    let snap = snapshot.as_deref();
    build_profiles(&stack, &status, snap);
    build_buttons(&stack, &status, &window, snap);
    build_macros(&stack, &status, snap);
    build_backup(&window, &stack, &status);

    window.present();

    // Optional layout diagnostic: M908WB_DEBUG_LAYOUT=1 ./m908wb-gui
    if std::env::var_os("M908WB_DEBUG_LAYOUT").is_some() {
        let w = window.clone();
        glib::timeout_add_seconds_local(2, move || {
            fn dump(widget: &gtk::Widget, depth: usize) {
                let a = widget.allocation();
                eprintln!("{}{} {}x{} @{},{}", " ".repeat(depth), widget.widget_name(),
                         a.width(), a.height(), a.x(), a.y());
                let children = widget.observe_children();
                for i in 0..children.n_items() {
                    if let Some(child) = children.item(i) {
                        if let Ok(c) = child.downcast::<gtk::Widget>() { dump(&c, depth + 1); }
                    }
                }
            }
            eprintln!("--- layout dump ---");
            dump(w.upcast_ref::<gtk::Widget>(), 0);
            glib::ControlFlow::Break
        });
    }

    window
}

fn build_profiles(stack: &gtk::Stack, status: &gtk::Label, snapshot: Option<&[u8]>) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let (s, _) = section("Profiles & Lighting");
    page.append(&s);

    let profile = combo(&["1", "2", "3", "4", "5"]);
    s.append(&row("Profile", &profile));

    let polling = combo(&["125 Hz", "250 Hz", "500 Hz", "1000 Hz"]);
    polling.set_active(Some(3));
    s.append(&row("Polling rate", &polling));
    let poll_btn = gtk::Button::with_label("Apply polling rate");
    let p_status = status.clone(); let p_profile = profile.clone(); let p_poll = polling.clone();
    poll_btn.connect_clicked(move |_| {
        let hz = [125u16, 250, 500, 1000][p_poll.active().unwrap_or(3) as usize];
        let pr = p_profile.active().unwrap_or(0) as u8 + 1;
        if with_device(&p_status, |d| {
            let mut m = d.read_memory(0, 0x478)?;
            let code = p::POLLING_RATES.iter().find(|(h, _)| *h == hz).unwrap().1;
            m[p::POLLING_ADDRS[pr as usize - 1] as usize] = code;
            d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
        }).is_some() { say(&p_status, format!("Profile {} polling = {} Hz", pr, hz)); }
    });
    s.append(&poll_btn);

    let activate = gtk::Button::with_label("Activate this profile");
    let a_status = status.clone(); let a_profile = profile.clone();
    activate.connect_clicked(move |_| {
        let pr = a_profile.active().unwrap_or(0) as u8 + 1;
        if with_device(&a_status, |d| {
            let mut m = d.read_memory(0, 0x478)?;
            m[p::ACTIVE_PROFILE as usize] = pr - 1;
            d.write_changes(0, &d.read_memory(0, 0x478)?, &m)?;
            d.apply_profile_switch()
        }).is_some() { say(&a_status, format!("Active profile = {}", pr)); }
    });
    s.append(&activate);

    let (ls, _) = section("Lighting (per profile)");
    page.append(&ls);
    let mode = combo(&["off", "static", "breathing", "rainbow", "cycle", "breathing-rainbow",
                       "flashing", "wave", "reactive-button", "random", "alternating", "reactive"]);
    mode.set_active(Some(1)); // static
    ls.append(&row("Effect", &mode));
    let color = gtk::ColorButton::new();
    color.set_title(" LED color ");
    ls.append(&row("Color", &color));
    let speed = gtk::SpinButton::with_range(1.0, 8.0, 1.0);
    speed.set_value(5.0);
    ls.append(&row("Speed (1=fast)", &speed));
    let bright = gtk::SpinButton::with_range(1.0, 3.0, 1.0);
    bright.set_value(3.0);
    ls.append(&row("Brightness", &bright));
    let led_btn = gtk::Button::with_label("Apply lighting");
    let l_status = status.clone(); let l_profile = profile.clone();
    let l_mode = mode.clone(); let l_color = color.clone(); let l_speed = speed.clone(); let l_bright = bright.clone();
    led_btn.connect_clicked(move |_| {
        let pr = l_profile.active().unwrap_or(0) as u8 + 1;
        let (m1, m2) = keymap_light_mode(l_mode.active().unwrap_or(1) as usize);
        let rgba = l_color.rgba();
        let rgb = [(rgba.red() * 255.0) as u8, (rgba.green() * 255.0) as u8, (rgba.blue() * 255.0) as u8];
        let sp = l_speed.value() as u8; let br = l_bright.value() as u8;
        if with_device(&l_status, |d| {
            let mut m = d.read_memory(0, 0x478)?;
            let a = p::LIGHTING_ADDRS[pr as usize - 1] as usize;
            m[a] = 0x80;
            m[a + 1..a + 4].copy_from_slice(&rgb);
            m[a + 4] = m1; m[a + 5] = sp; m[a + 6] = m2; m[a + 7] = br;
            d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
        }).is_some() { say(&l_status, format!("Profile {} lighting applied", pr)); }
    });
    ls.append(&led_btn);

    let (ds, _) = section("DPI stages (per profile)");
    page.append(&ds);
    let stage_combo = combo(&["0", "1", "2", "3", "4"]);
    ds.append(&row("Stage", &stage_combo));
    let dpi_value = gtk::SpinButton::with_range(1.0, 100.0, 1.0);
    dpi_value.set_value(10.0);
    ds.append(&row("Level (5/10/20/30/40)", &dpi_value));
    let dpi_btn = gtk::Button::with_label("Set DPI stage");
    let d_status = status.clone(); let d_profile = profile.clone();
    let d_stage = stage_combo.clone(); let d_value = dpi_value.clone();
    dpi_btn.connect_clicked(move |_| {
        let pr = d_profile.active().unwrap_or(0) as u8 + 1;
        let st = d_stage.active().unwrap_or(0) as usize;
        let v = d_value.value() as u16;
        if with_device(&d_status, |d| {
            let mut m = d.read_memory(0, 0x478)?;
            let a = p::PROFILE_BASES[pr as usize - 1] as usize + p::PROFILE_DPI as usize + p::DPI_STAGE_SIZE * st;
            m[a] = 1;
            m[a + 1..a + 3].copy_from_slice(&v.to_le_bytes());
            m[a + 3..a + 5].copy_from_slice(&v.to_le_bytes());
            m[a + 5] = 0;
            d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
        }).is_some() { say(&d_status, format!("Profile {} stage {} = {}", pr, st, v)); }
    });
    ds.append(&dpi_btn);
    let stage_btn = gtk::Button::with_label("Make this stage current");
    let s_status = status.clone(); let s_profile = profile.clone(); let s_stage = stage_combo.clone();
    stage_btn.connect_clicked(move |_| {
        let pr = s_profile.active().unwrap_or(0) as u8 + 1;
        let st = s_stage.active().unwrap_or(0) as u8;
        if with_device(&s_status, |d| {
            let mut m = d.read_memory(0, 0x478)?;
            m[p::PROFILE_BASES[pr as usize - 1] as usize + p::PROFILE_CURRENT_STAGE as usize] = st;
            d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
        }).is_some() { say(&s_status, format!("Profile {} current stage = {}", pr, st)); }
    });
    ds.append(&stage_btn);

    // Load current device state into the widgets at startup and on profile change.
    let load_profile = {
        let profile = profile.clone(); let polling = polling.clone();
        let mode = mode.clone(); let color = color.clone(); let speed = speed.clone();
        let bright = bright.clone(); let stage_combo = stage_combo.clone();
        let dpi_value = dpi_value.clone(); let st = status.clone();
        move |pr: u8, mem: &[u8]| {
            // Polling rate
            let code = mem[p::POLLING_ADDRS[pr as usize - 1] as usize];
            if let Some(i) = p::POLLING_RATES.iter().position(|(_, c)| *c == code) {
                polling.set_active(Some(i as u32));
            }
            // Lighting: effect, color, speed, brightness
            let a = p::LIGHTING_ADDRS[pr as usize - 1] as usize;
            let (idx, rgba, sp, br) = lighting_from_mem(mem, a);
            mode.set_active(Some(idx));
            color.set_rgba(&rgba);
            speed.set_value(sp);
            bright.set_value(br);
            // DPI: current stage + its value
            let base = p::PROFILE_BASES[pr as usize - 1] as usize;
            let cur = mem[base + p::PROFILE_CURRENT_STAGE as usize];
            stage_combo.set_active(Some(cur as u32));
            let d = base + p::PROFILE_DPI as usize + p::DPI_STAGE_SIZE * cur as usize;
            let val = u16::from_le_bytes([mem[d + 1], mem[d + 2]]);
            dpi_value.set_value(val as f64);
            say(&st, format!("Loaded profile {} from device", pr));
        }
    };

    let owned;
    let mem = match snapshot { Some(m) => m, None => { owned = settings_snapshot(status); owned.as_deref().unwrap_or(&[]) } };
    if !mem.is_empty() {
        let active = mem[p::ACTIVE_PROFILE as usize] + 1;
        profile.set_active(Some(active as u32 - 1));
        load_profile(active, mem);
    }

    // Reload widgets when the user changes the selected profile.
    {
        let pr = profile.clone(); let lp = load_profile.clone(); let st = status.clone();
        profile.connect_changed(move |_| {
            let pnum = pr.active().unwrap_or(0) as u8 + 1;
            if let Some(mem) = settings_snapshot(&st) { lp(pnum, &mem); }
        });
    }

    let refresh = gtk::Button::with_label("Refresh from device (show status in terminal)");
    let r_status = status.clone();
    refresh.connect_clicked(move |_| {
        if let Some(mem) = with_device(&r_status, |d| d.read_memory(0, 0x478)) {
            let active = mem[p::ACTIVE_PROFILE as usize] + 1;
            let mut txt = format!("Active profile: {}\n", active);
            for i in 0..5 {
                let hz = p::POLLING_RATES.iter().find(|(_, c)| *c == mem[p::POLLING_ADDRS[i] as usize]).map(|(h,_)| h.to_string()).unwrap_or_else(|| "?".into());
                let a = p::LIGHTING_ADDRS[i] as usize;
                txt.push_str(&format!("Profile {}: {} Hz, {} #{:02x}{:02x}{:02x} speed={} bri={}\n",
                    i+1, hz, p::light_mode_name(mem[a+4], mem[a+6]), mem[a+1], mem[a+2], mem[a+3], mem[a+5], mem[a+7]));
            }
            say(&r_status, txt);
        }
    });
    page.append(&refresh);

    add_page(stack, &page, "profiles", "Profiles");
}

fn keymap_light_mode(i: usize) -> (u8, u8) {
    p::LIGHT_MODES.get(i).map(|(_, a, b)| (*a, *b)).unwrap_or((1, 1))
}

/// Build a key controller that captures keyboard combos while a slot is armed.
fn make_key_controller(
    selected: &std::rc::Rc<std::cell::RefCell<Option<usize>>>,
    learn_since: &std::rc::Rc<std::cell::RefCell<Option<std::time::Instant>>>,
    entries: &std::rc::Rc<Vec<(gtk::Entry, gtk::Label, usize)>>,
    status: &gtk::Label,
    profile: &gtk::ComboBoxText,
) -> gtk::EventControllerKey {
    let sel = selected.clone(); let since = learn_since.clone();
    let ent = entries.clone(); let st = status.clone(); let pr = profile.clone();
    let ctrl = gtk::EventControllerKey::new();
    ctrl.connect_key_pressed(move |_, keyval, _keycode, state| {
        let Some(slot) = *sel.borrow() else { return glib::Propagation::Proceed; };
        if std::env::var_os("M908WB_DEBUG_CAPTURE").is_some() {
            eprintln!("KEY CTRL capture: slot={} keyval={:?} state={:?}", slot, keyval, state);
        }
        let mut mods = Vec::new();
        if state.contains(gtk::gdk::ModifierType::CONTROL_MASK) { mods.push("ctrl"); }
        if state.contains(gtk::gdk::ModifierType::SHIFT_MASK) { mods.push("shift"); }
        if state.contains(gtk::gdk::ModifierType::ALT_MASK) { mods.push("alt"); }
        if state.contains(gtk::gdk::ModifierType::SUPER_MASK) { mods.push("super"); }
        let name = if let Some(c) = keyval.to_unicode() {
            c.to_string()
        } else {
            keyval.name().map(|n| n.to_lowercase()).unwrap_or_default()
        };
        let lower = name.to_lowercase();
        if lower.contains("control") || lower.contains("shift") || lower.contains("alt")
            || lower.contains("super") || name.is_empty() {
            return glib::Propagation::Proceed;
        }
        let action = if mods.is_empty() { name.clone() } else { format!("{}+{}", mods.join("+"), name) };
        let prn = pr.active().unwrap_or(0) as u8 + 1;
        apply_action(slot, &action, prn, &ent, &st);
        *sel.borrow_mut() = None;
        *since.borrow_mut() = None;
        glib::Propagation::Stop
    });
    ctrl
}

fn build_buttons(stack: &gtk::Stack, status: &gtk::Label, window: &gtk::ApplicationWindow, snapshot: Option<&[u8]>) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let profile = combo(&["1", "2", "3", "4", "5"]);
    page.append(&row("Profile", &profile));

    let hint = gtk::Label::new(Some(
        "Pick a built-in function from a row's dropdown, or choose Custom to reveal the box: click it, then press a mouse button or type Ctrl+V."));
    hint.set_wrap(true); hint.set_xalign(0.0);
    page.append(&hint);

    // Listen to HID input reports for physical mouse-button learning.
    let receiver: Rc<RefCell<Option<std::sync::mpsc::Receiver<String>>>> = Rc::new(RefCell::new(None));
    match m908wb::capture::spawn() {
        Ok(rx) => { *receiver.borrow_mut() = Some(rx); }
        Err(e) => say(status, format!("Button capture unavailable: {}", e)),
    }

    let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let selected: Rc<RefCell<Option<usize>>> = Rc::new(RefCell::new(None));
    let learn_since: Rc<RefCell<Option<std::time::Instant>>> = Rc::new(RefCell::new(None));
    let ignore_until: Rc<RefCell<Option<std::time::Instant>>> = Rc::new(RefCell::new(None));
    let mut entries: Vec<(gtk::Entry, gtk::Label, usize)> = Vec::new();
    let mut combos: Vec<(gtk::ComboBoxText, usize)> = Vec::new();
    let custom_flag = keymap::PRESETS.len() + 1; // 0 = placeholder, 1..=N = presets, N+1 = Custom

    let arm_slot = |slot: usize, entry: &gtk::Entry, st: &gtk::Label,
                    sel: &Rc<RefCell<Option<usize>>>, since: &Rc<RefCell<Option<std::time::Instant>>>,
                    ign: &Rc<RefCell<Option<std::time::Instant>>>, rx: &Rc<RefCell<Option<std::sync::mpsc::Receiver<String>>>>| {
        if let Some(r) = rx.borrow_mut().as_mut() { while r.try_recv().is_ok() {} }
        *ign.borrow_mut() = Some(std::time::Instant::now() + std::time::Duration::from_millis(400));
        *since.borrow_mut() = Some(std::time::Instant::now());
        *sel.borrow_mut() = Some(slot);
        entry.set_editable(false);
        entry.set_text("waiting for key...");
        if std::env::var_os("M908WB_DEBUG_CAPTURE").is_some() { eprintln!("ARMED slot={}", slot); }
        say(st, format!("Slot {} armed. Press a mouse button or type Ctrl+V now.", slot));
    };

    for slot in 0..24usize {
        let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let name = gtk::Label::new(Some(keymap::BUTTON_SLOT_NAMES[slot]));
        name.set_width_request(150); name.set_xalign(0.0);

        let mut options = vec!["- select -".to_string()];
        options.extend(keymap::PRESETS.iter().map(|(n, _)| n.to_string()));
        options.push("Custom".to_string());
        let c = combo(&options.iter().map(|x| x.as_str()).collect::<Vec<_>>());

        let cur = gtk::Label::new(Some(""));
        cur.set_width_request(110); cur.set_xalign(0.0);

        let entry = gtk::Entry::new();
        entry.set_width_request(170);
        entry.set_placeholder_text(Some("click to learn"));
        entry.set_visible(false);
        let learn = gtk::Button::with_label("Learn");
        learn.set_visible(false);
        let apply = gtk::Button::with_label("Apply");
        apply.set_visible(false);

        // Gesture + focus arming on the box.
        let gesture = gtk::GestureClick::new();
        let sel = selected.clone(); let since = learn_since.clone();
        let ign = ignore_until.clone(); let rx = receiver.clone();
        let st = status.clone(); let e = entry.clone();
        gesture.connect_pressed(move |_, _, _, _| {
            arm_slot(slot, &e, &st, &sel, &since, &ign, &rx);
        });
        entry.add_controller(gesture);

        let focus = gtk::EventControllerFocus::new();
        let sel = selected.clone(); let since = learn_since.clone();
        let ign = ignore_until.clone(); let rx = receiver.clone();
        let st = status.clone(); let e = entry.clone();
        focus.connect_enter(move |_| {
            arm_slot(slot, &e, &st, &sel, &since, &ign, &rx);
        });
        entry.add_controller(focus);

        let sel = selected.clone(); let since = learn_since.clone();
        let ign = ignore_until.clone(); let rx = receiver.clone();
        let st = status.clone(); let e = entry.clone();
        learn.connect_clicked(move |_| {
            arm_slot(slot, &e, &st, &sel, &since, &ign, &rx);
        });

        let st = status.clone(); let pr = profile.clone(); let e = entry.clone(); let c_lbl = cur.clone();
        apply.connect_clicked(move |_| {
            let prn = pr.active().unwrap_or(0) as u8 + 1;
            let act = e.text().to_string();
            if let Ok(code) = keymap::button_code(&act) {
                if with_device(&st, |d| {
                    let mut m = d.read_memory(0, 0x478)?;
                    let a = p::PROFILE_BASES[prn as usize - 1] as usize + p::PROFILE_BUTTONS as usize + 4 * slot;
                    m[a..a+4].copy_from_slice(&code);
                    d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
                }).is_some() {
                    let desc = keymap::describe_button(&code);
                    e.set_text(&desc); c_lbl.set_text(&desc);
                    say(&st, format!("Slot {} = {}", slot, desc));
                }
            } else { say(&st, "Invalid action"); }
        });

        // Per-row preset dropdown.
        let st = status.clone(); let pr = profile.clone(); let c_lbl = cur.clone();
        let e = entry.clone(); let l = learn.clone(); let a = apply.clone();
        c.connect_changed(move |cb| {
            let Some(idx) = cb.active() else { return };
            if idx == 0 { return; }
            if idx as usize == custom_flag {
                e.set_visible(true); l.set_visible(true); a.set_visible(true);
                e.set_editable(true); e.set_text("");
                say(&st, format!("Slot {}: click the box or Learn, then press a button / type a combo.", slot));
                return;
            }
            let (name, code) = keymap::PRESETS[idx as usize - 1];
            let prn = pr.active().unwrap_or(0) as u8 + 1;
            if with_device(&st, |d| {
                let mut m = d.read_memory(0, 0x478)?;
                let addr = p::PROFILE_BASES[prn as usize - 1] as usize + p::PROFILE_BUTTONS as usize + 4 * slot;
                m[addr..addr + 4].copy_from_slice(&code);
                d.write_changes(0, &d.read_memory(0, 0x478)?, &m)
            }).is_some() {
                c_lbl.set_text(name);
                e.set_visible(false); l.set_visible(false); a.set_visible(false);
                say(&st, format!("Slot {} = {} (built-in)", slot, name));
            }
        });

        h.append(&name); h.append(&c); h.append(&cur);
        h.append(&entry); h.append(&learn); h.append(&apply);
        list.append(&h);
        entries.push((entry, cur, slot));
        combos.push((c, slot));
    }
    let entries: Rc<Vec<(gtk::Entry, gtk::Label, usize)>> = Rc::new(entries);

    // Keyboard combo capture on window and entries.
    let key_ctrl = make_key_controller(&selected, &learn_since, &entries, status, &profile);
    window.add_controller(key_ctrl);
    for (entry, _, _) in entries.iter() {
        entry.add_controller(make_key_controller(&selected, &learn_since, &entries, status, &profile));
    }

    // Poll captured mouse button presses.
    let rx = receiver.clone(); let sel = selected.clone(); let ent = entries.clone();
    let since = learn_since.clone(); let ign = ignore_until.clone();
    let st = status.clone(); let pr = profile.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        let slot = *sel.borrow();
        if let Some(slot) = slot {
            if since.borrow().map(|t| t.elapsed() > std::time::Duration::from_secs(8)).unwrap_or(false) {
                if let Some((entry, _, _)) = ent.iter().find(|(_, _, s)| *s == slot) { entry.set_editable(true); }
                *sel.borrow_mut() = None; *since.borrow_mut() = None;
                say(&st, "Capture timed out - click the box again.");
                return glib::ControlFlow::Continue;
            }
            if ign.borrow().map(|t| std::time::Instant::now() < t).unwrap_or(false) {
                if let Some(r) = rx.borrow_mut().as_mut() { while r.try_recv().is_ok() {} }
                return glib::ControlFlow::Continue;
            }
            let action = rx.borrow_mut().as_mut().and_then(|r| r.try_recv().ok());
            if let Some(action) = action {
                let prn = pr.active().unwrap_or(0) as u8 + 1;
                if apply_action(slot, &action, prn, &ent, &st) {
                    *sel.borrow_mut() = None; *since.borrow_mut() = None;
                }
            }
        }
        glib::ControlFlow::Continue
    });

    // Load buttons from device + set dropdowns to matching preset or Custom.
    let entries_rc = entries.clone(); let combos_rc = Rc::new(combos);
    let load_buttons = {
        let entries = entries_rc.clone(); let combos = combos_rc.clone();
        let st = status.clone(); let pr_combo = profile.clone();
        move |pr: u8, mem: &[u8]| {
            for (entry, cur, slot) in entries.iter() {
                let a = p::PROFILE_BASES[pr as usize - 1] as usize + p::PROFILE_BUTTONS as usize + 4 * slot;
                let code = [mem[a], mem[a+1], mem[a+2], mem[a+3]];
                let desc = keymap::describe_button(&code);
                cur.set_text(&desc); entry.set_text(&desc);
                if let Some((cb, _)) = combos.iter().find(|(_, s)| *s == *slot) {
                    let idx: u32 = keymap::PRESETS.iter().position(|(_, c)| *c == code)
                        .map(|i| i as u32 + 1).unwrap_or(custom_flag as u32);
                    cb.set_active(Some(idx));
                    if idx == custom_flag as u32 { entry.set_editable(true); entry.set_visible(true); }
                }
            }
            let _ = (&st, &pr_combo);
        }
    };

    // Startup: load the active profile's buttons.
    let owned;
    let mem = match snapshot { Some(m) => m, None => { owned = settings_snapshot(status); owned.as_deref().unwrap_or(&[]) } };
    if !mem.is_empty() {
        let active = mem[p::ACTIVE_PROFILE as usize] + 1;
        profile.set_active(Some(active as u32 - 1));
        load_buttons(active, mem);
    }
    // Reload on profile change.
    {
        let pr = profile.clone(); let lb = load_buttons.clone(); let st = status.clone();
        profile.connect_changed(move |_| {
            let pnum = pr.active().unwrap_or(0) as u8 + 1;
            if let Some(mem) = settings_snapshot(&st) { lb(pnum, &mem); }
        });
    }

    let load = gtk::Button::with_label("Load buttons from device");
    let l_status = status.clone(); let l_profile = profile.clone();
    let lb = load_buttons.clone();
    load.connect_clicked(move |_| {
        let pr = l_profile.active().unwrap_or(0) as u8 + 1;
        if let Some(mem) = settings_snapshot(&l_status) {
            lb(pr, &mem);
            say(&l_status, format!("Loaded profile {} buttons", pr));
        }
    });
    page.append(&load);
    page.append(&list);
    add_page(stack, &page, "buttons", "Buttons");
}

fn build_macros(stack: &gtk::Stack, status: &gtk::Label, snapshot: Option<&[u8]>) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let which = combo(&["0","1","2","3","4","5","6","7","8","9","10","11","12","13","14"]);
    page.append(&row("Macro", &which));
    let hint = gtk::Label::new(Some("Syntax (one event per line): down KEY / up KEY / press KEY / delay MS / mdown left / mup left. Keys: a-z, 0-9, F1-F12, Shift, Ctrl, Alt, Enter, Esc, arrows, etc."));
    hint.set_wrap(true); hint.set_xalign(0.0);
    page.append(&hint);

    let view = gtk::TextView::new();
    view.set_monospace(true);
    view.set_size_request(-1, 320);
    page.append(&view);

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let read = gtk::Button::with_label("Read");
    let write = gtk::Button::with_label("Write");
    let load = gtk::Button::with_label("Load file");
    let save = gtk::Button::with_label("Save file");
    let path = gtk::Entry::new(); path.set_placeholder_text(Some("path.txt"));
    bar.append(&read); bar.append(&write); bar.append(&load); bar.append(&save); bar.append(&path);
    page.append(&bar);

    let get_text = |v: &gtk::TextView| -> String {
        let b = v.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    };
    let set_text = |v: &gtk::TextView, t: &str| v.buffer().set_text(t);

    // Load macro 0 from the device at startup.
    if let Some(mem) = with_device(status, |d| d.read_memory(0x478, 0x478 + keymap::MACRO_SIZE)) {
        set_text(&view, &keymap::decode_macro(&mem));
    }

    // Reload the text whenever a different macro is selected.
    {
        let w = which.clone(); let v = view.clone(); let st = status.clone();
        which.connect_changed(move |_| {
            let n = w.active().unwrap_or(0) as usize;
            if let Some(mem) = with_device(&st, |d| {
                let a = 0x478 + keymap::MACRO_SIZE * n;
                d.read_memory(a, a + keymap::MACRO_SIZE)
            }) {
                v.buffer().set_text(&keymap::decode_macro(&mem));
            }
        });
    }

    let r_status = status.clone(); let r_which = which.clone(); let r_view = view.clone();
    read.connect_clicked(move |_| {
        let n = r_which.active().unwrap_or(0) as usize;
        if let Some(mem) = with_device(&r_status, |d| {
            let a = 0x478 + keymap::MACRO_SIZE * n;
            d.read_memory(a, a + keymap::MACRO_SIZE)
        }) { set_text(&r_view, &keymap::decode_macro(&mem)); say(&r_status, format!("Read macro {}", n)); }
    });

    let w_status = status.clone(); let w_which = which.clone(); let w_view = view.clone();
    write.connect_clicked(move |_| {
        let n = w_which.active().unwrap_or(0) as usize;
        match keymap::encode_macro(&get_text(&w_view)) {
            Ok(data) => {
                let a = 0x478 + keymap::MACRO_SIZE * n;
                if with_device(&w_status, |d| {
                    let cur = d.read_memory(a, a + keymap::MACRO_SIZE)?;
                    d.write_changes(a, &cur, &data)
                }).is_some() { say(&w_status, format!("Wrote macro {}", n)); }
            }
            Err(e) => say(&w_status, e),
        }
    });

    let l_status = status.clone(); let l_path = path.clone(); let l_view = view.clone();
    load.connect_clicked(move |_| {
        match std::fs::read_to_string(l_path.text().as_str()) {
            Ok(t) => { set_text(&l_view, &t); say(&l_status, "Loaded file"); }
            Err(e) => say(&l_status, format!("Load error: {}", e)),
        }
    });
    let s_status = status.clone(); let s_path = path.clone(); let s_view = view.clone();
    save.connect_clicked(move |_| {
        match std::fs::write(s_path.text().as_str(), get_text(&s_view)) {
            Ok(_) => say(&s_status, "Saved file"),
            Err(e) => say(&s_status, format!("Save error: {}", e)),
        }
    });

    add_page(stack, &page, "macros", "Macros");
}

fn build_backup(window: &gtk::ApplicationWindow, stack: &gtk::Stack, status: &gtk::Label) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);

    // Choose what to back up: whole memory, or a single profile (incl. its lighting).
    let what = combo(&["All profiles + macros", "Profile 1", "Profile 2", "Profile 3", "Profile 4", "Profile 5"]);
    page.append(&row("Backup", &what));

    let hint = gtk::Label::new(Some("Choose a destination file with the buttons below. Profile backups include that profile's settings and lighting."));
    hint.set_wrap(true); hint.set_xalign(0.0);
    page.append(&hint);

    let backup_btn = gtk::Button::with_label("Choose file and back up...");
    let restore_btn = gtk::Button::with_label("Choose file and restore...");

    let w = window.clone(); let st = status.clone(); let what_c = what.clone();
    backup_btn.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::builder()
            .title("Save configuration backup")
            .initial_name("m908wb-backup.bin")
            .modal(true)
            .build();
        let st = st.clone(); let what = what_c.clone(); let win = w.clone();
        dialog.save(Some(&win), None::<&gtk::gio::Cancellable>, move |result| {
            let file = match result { Ok(f) => f, Err(e) => { say(&st, format!("Backup cancelled: {}", e)); return; } };
            let choice = what.active().unwrap_or(0) as usize;
            let (start, end) = if choice == 0 { (0usize, p::MEM_SIZE) } else {
                let pidx = choice - 1;
                // Profile settings block + its lighting byte range.
                let base = p::PROFILE_BASES[pidx] as usize;
                let light = p::LIGHTING_ADDRS[pidx] as usize;
                let s = base.min(light);
                let e = (base + 0xC0).max(light + 8);
                (s, e)
            };
            if let Some(mem) = with_device(&st, |d| d.read_memory(start, end)) {
                let path = match file.path() { Some(p) => p, None => { say(&st, "No path selected"); return; } };
                match std::fs::write(&path, &mem) {
                    Ok(_) => say(&st, format!("Backed up {} bytes (0x{:x}-0x{:x}) to {}", mem.len(), start, end, path.display())),
                    Err(e) => say(&st, format!("Write error: {}", e)),
                }
            }
        });
    });

    let w = window.clone(); let st = status.clone();
    restore_btn.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::builder().title("Open configuration backup").modal(true).build();
        let st = st.clone(); let win = w.clone();
        dialog.open(Some(&win), None::<&gtk::gio::Cancellable>, move |result| {
            let file = match result { Ok(f) => f, Err(e) => { say(&st, format!("Restore cancelled: {}", e)); return; } };
            let path = match file.path() { Some(p) => p, None => { say(&st, "No path selected"); return; } };
            match std::fs::read(&path) {
                Ok(mem) => {
                    if mem.is_empty() { say(&st, "Empty backup file"); return; }
                    if let Some(n) = with_device(&st, |d| {
                        let cur = d.read_memory(0, mem.len())?;
                        d.write_changes(0, &cur, &mem)
                    }) { say(&st, format!("Restored {} byte runs from {} (re-save to persist)", n, path.display())); }
                }
                Err(e) => say(&st, format!("Read error: {}", e)),
            }
        });
    });

    page.append(&backup_btn); page.append(&restore_btn);

    let save_mem = gtk::Button::with_label("Save all settings to mouse onboard memory");
    let sm_status = status.clone();
    save_mem.connect_clicked(move |_| {
        if with_device(&sm_status, |d| d.save_to_memory()).is_some() {
            say(&sm_status, "Saved full configuration to mouse onboard memory (verified).");
        }
    });
    page.append(&save_mem);

    let note = gtk::Label::new(Some("Back up first. Restoring writes the selected bytes; use 'Save all settings to mouse onboard memory' to commit them to onboard flash."));
    note.set_wrap(true); note.set_xalign(0.0);
    page.append(&note);
    add_page(stack, &page, "backup", "Backup");
}
