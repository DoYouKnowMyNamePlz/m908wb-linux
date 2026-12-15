//! System tray (StatusNotifierItem) support via ksni.
//! Runs the tray on its own thread; menu actions are delivered to the GTK
//! thread through a glib channel.

use std::sync::mpsc::Sender as StdSender;
use std::thread;

use ksni::blocking::TrayMethods;
use ksni::menu::*;

/// Actions sent from the tray thread to the GTK main thread.
#[derive(Debug, Clone)]
pub enum TrayAction {
    ShowWindow,
    SetProfile(u8),
    SetPollRate(u16),
    SetLedEffect(String),
    Backup,
    Save,
    Quit,
}

#[derive(Debug)]
pub struct M908Tray {
    tx: StdSender<TrayAction>,
    active_profile: u8,
    poll_rate: u16,
    led_effect: String,
}

impl M908Tray {
    fn act(&self, action: TrayAction) {
        let _ = self.tx.send(action);
    }
}

impl ksni::Tray for M908Tray {
    fn id(&self) -> String { "io.github.redragon.m908wb".into() }
    fn icon_name(&self) -> String { "io.github.redragon.m908wb".into() }
    fn title(&self) -> String { "M908WB Configurator".into() }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "M908WB Configurator".into(),
            description: format!("Profile {} | {} Hz | {}",
                self.active_profile, self.poll_rate, self.led_effect),
            ..Default::default()
        }
    }
    fn status(&self) -> ksni::Status { ksni::Status::Active }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let open_tx = self.tx.clone();
        let quit_tx = self.tx.clone();
        let save_tx = self.tx.clone();
        let backup_tx = self.tx.clone();
        let mut items: Vec<ksni::MenuItem<Self>> = vec![
            StandardItem {
                label: "Open configurator".into(),
                icon_name: "show-table".into(),
                activate: Box::new(move |_| { let _ = open_tx.send(TrayAction::ShowWindow); }),
                ..Default::default()
            }.into(),
            MenuItem::Separator,
        ];

        // Active profile submenu.
        let mut profile_items = Vec::new();
        for p in 1u8..=5 {
            let tx = self.tx.clone();
            profile_items.push(CheckmarkItem {
                label: format!("Profile {}", p),
                checked: self.active_profile == p,
                activate: Box::new(move |_| { let _ = tx.send(TrayAction::SetProfile(p)); }),
                ..Default::default()
            }.into());
        }
        items.push(SubMenu {
            label: format!("Active profile: {}", self.active_profile),
            submenu: profile_items,
            ..Default::default()
        }.into());

        // Polling rate submenu.
        let mut poll_items = Vec::new();
        for hz in [125u16, 250, 500, 1000] {
            let tx = self.tx.clone();
            poll_items.push(CheckmarkItem {
                label: format!("{} Hz", hz),
                checked: self.poll_rate == hz,
                activate: Box::new(move |_| { let _ = tx.send(TrayAction::SetPollRate(hz)); }),
                ..Default::default()
            }.into());
        }
        items.push(SubMenu {
            label: format!("Polling: {} Hz", self.poll_rate),
            submenu: poll_items,
            ..Default::default()
        }.into());

        // LED effect submenu.
        let effects = ["off", "static", "breathing", "rainbow", "wave", "flashing", "reactive"];
        let mut led_items = Vec::new();
        for effect in effects {
            let tx = self.tx.clone();
            let name = effect.to_string();
            led_items.push(CheckmarkItem {
                label: name.clone(),
                checked: self.led_effect == name,
                activate: Box::new(move |_| { let _ = tx.send(TrayAction::SetLedEffect(name.clone())); }),
                ..Default::default()
            }.into());
        }
        items.push(SubMenu {
            label: format!("LED effect: {}", self.led_effect),
            submenu: led_items,
            ..Default::default()
        }.into());

        items.extend(vec![
            MenuItem::Separator,
            StandardItem {
                label: "Backup to file".into(),
                icon_name: "document-save".into(),
                activate: Box::new(move |_| { let _ = backup_tx.send(TrayAction::Backup); }),
                ..Default::default()
            }.into(),
            StandardItem {
                label: "Save to onboard memory".into(),
                icon_name: "document-save-as".into(),
                activate: Box::new(move |_| { let _ = save_tx.send(TrayAction::Save); }),
                ..Default::default()
            }.into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(move |_| { let _ = quit_tx.send(TrayAction::Quit); }),
                ..Default::default()
            }.into(),
        ]);
        items
    }
}

/// Spawn the tray thread with a channel back to GTK.
pub fn spawn(tx: StdSender<TrayAction>) {
    thread::spawn(move || {
        let tray = M908Tray {
            tx,
            active_profile: 1,
            poll_rate: 1000,
            led_effect: "static".into(),
        };
        if let Err(e) = tray.spawn() {
            eprintln!("Tray icon unavailable: {}", e);
        } else {
            // Keep the tray thread alive.
            loop { thread::park(); }
        }
    });
}
