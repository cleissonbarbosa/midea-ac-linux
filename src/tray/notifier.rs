//! Wayland StatusNotifierItem and DBusMenu. All GTK objects stay on the GTK
//! thread. The panel only receives presentation data and enqueues user actions.
use super::TrayAction;
use crate::{
    ac::{Caps, FAN, MODES, SPEEDS, Set, State},
    i18n::{self, t},
    theme::Theme,
    worker::View,
};
use ksni::{
    Icon, MenuItem, ToolTip,
    blocking::TrayMethods,
    menu::{CheckmarkItem, StandardItem, SubMenu},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};

#[derive(Default)]
struct Snapshot {
    icons: Vec<Icon>,
    title: String,
    state: Option<State>,
    caps: Caps,
    enabled: bool,
}

pub struct Notifier {
    updates: Sender<Snapshot>,
    actions: Receiver<TrayAction>,
    connected: Arc<AtomicBool>,
}

struct Item {
    demo: bool,
    snapshot: Snapshot,
    actions: Sender<TrayAction>,
    connected: Arc<AtomicBool>,
}

impl Notifier {
    pub fn new(demo: bool) -> Self {
        let (updates, rx) = mpsc::channel::<Snapshot>();
        let (tx, actions) = mpsc::channel();
        let connected = Arc::new(AtomicBool::new(false));
        let online = connected.clone();
        std::thread::spawn(move || {
            let Ok(snapshot) = rx.recv() else { return };
            let item = Item {
                demo,
                snapshot,
                actions: tx,
                connected: online.clone(),
            };
            // ksni reports an initially absent watcher via watcher_offline, and
            // registers again if the desktop starts or replaces its panel later.
            online.store(true, Ordering::Release);
            if let Ok(handle) = item.assume_sni_available(true).spawn() {
                while let Ok(snapshot) = rx.recv() {
                    if handle.update(|item| item.snapshot = snapshot).is_none() {
                        break;
                    }
                }
                handle.shutdown().wait();
            } else {
                eprintln!("StatusNotifierItem: {}", t("Bandeja indisponível."));
            }
            online.store(false, Ordering::Release);
        });
        Self {
            updates,
            actions,
            connected,
        }
    }
    pub fn available(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }
    pub fn next_action(&self) -> Option<TrayAction> {
        self.actions.try_recv().ok()
    }
    pub fn update(&self, theme: &Theme, color: &str, tip: &str, view: &View, busy: bool) {
        let icons = [16, 22, 32, 48]
            .into_iter()
            .map(|size| {
                let pix = theme.icon("snow", color, size);
                let bytes = pix.read_pixel_bytes();
                let mut data = Vec::with_capacity((size * size * 4) as usize);
                for row in bytes.chunks(pix.rowstride() as usize) {
                    for p in row
                        .chunks_exact(pix.n_channels() as usize)
                        .take(size as usize)
                    {
                        data.extend([p.get(3).copied().unwrap_or(255), p[0], p[1], p[2]]);
                    }
                }
                Icon {
                    width: size,
                    height: size,
                    data,
                }
            })
            .collect();
        let title = if view.demo {
            format!("{} · {tip}", t("Demonstração"))
        } else {
            tip.into()
        };
        let _ = self.updates.send(Snapshot {
            icons,
            title,
            state: view.state.clone(),
            caps: view.caps.clone(),
            enabled: view.online() && !busy,
        });
    }
}

fn command(label: &str, cmd: TrayAction, enabled: bool) -> MenuItem<Item> {
    StandardItem {
        label: label.into(),
        enabled,
        activate: Box::new(move |item: &mut Item| {
            if enabled {
                let _ = item.actions.send(cmd);
            }
        }),
        ..Default::default()
    }
    .into()
}
fn toggle(label: &str, cmd: Set, checked: bool, enabled: bool) -> MenuItem<Item> {
    CheckmarkItem {
        label: t(label).into(),
        checked,
        enabled,
        activate: Box::new(move |item: &mut Item| {
            if enabled {
                let _ = item.actions.send(TrayAction::Change(cmd));
            }
        }),
        ..Default::default()
    }
    .into()
}
impl Item {
    fn controls(&self, s: &State) -> Vec<MenuItem<Self>> {
        let c = &self.snapshot.caps;
        let can = |cmd| self.snapshot.enabled && s.allows(cmd, c);
        let change = |label: &str, cmd: Set| command(label, TrayAction::Change(cmd), can(cmd));
        let mut menu = vec![change(
            t(if s.on { "Desligar" } else { "Ligar" }),
            Set::Power(!s.on),
        )];
        if s.mode != FAN {
            let minus = s.temp.saturating_sub(u8::from(!s.half));
            let plus = s.temp.saturating_add(1);
            menu.push(change(
                &format!("− 1 °C   ·   {}", t("Diminuir temperatura")),
                Set::Temperature(minus),
            ));
            menu.push(change(
                &format!("+ 1 °C   ·   {}", t("Aumentar temperatura")),
                Set::Temperature(plus),
            ));
            let (lo, hi) = s.range(c);
            let fractional = if s.half {
                if i18n::portuguese() { ",5" } else { ".5" }
            } else {
                ""
            };
            menu.push(
                SubMenu {
                    label: format!("{} · {}{fractional} °C", t("Temperatura desejada"), s.temp),
                    enabled: can(Set::Temperature(lo)),
                    submenu: (lo..=hi)
                        .map(|v| {
                            let cmd = Set::Temperature(v);
                            toggle(&format!("{v} °C"), cmd, s.matches(cmd), can(cmd))
                        })
                        .collect(),
                    ..Default::default()
                }
                .into(),
            );
        }
        for (name, list, options, make) in [
            ("Modo", MODES, &c.modes, Set::Mode as fn(u8) -> Set),
            ("Velocidade", SPEEDS, &c.speeds, Set::Speed as fn(u8) -> Set),
        ] {
            let submenu: Vec<_> = list
                .iter()
                .filter(|(v, _)| options.contains(v))
                .map(|&(v, title)| {
                    let cmd = make(v);
                    toggle(title, cmd, s.matches(cmd), can(cmd))
                })
                .collect();
            if !submenu.is_empty() {
                menu.push(
                    SubMenu {
                        label: t(name).into(),
                        enabled: options.iter().any(|&v| can(make(v))),
                        submenu,
                        ..Default::default()
                    }
                    .into(),
                )
            }
        }
        menu.push(MenuItem::Separator);
        for (label, active, make) in [
            ("Oscilar", s.swing & 12 != 0, Set::Swing as fn(bool) -> Set),
            (
                "AI Ecomaster",
                s.ai == Some(true),
                Set::Ai as fn(bool) -> Set,
            ),
            ("Turbo", s.turbo, Set::Turbo as fn(bool) -> Set),
        ] {
            let cmd = make(!active);
            menu.push(toggle(label, cmd, s.on && active, can(cmd)));
        }
        menu
    }
}

impl ksni::Tray for Item {
    const MENU_ON_ACTIVATE: bool = true;
    fn id(&self) -> String {
        if self.demo {
            "br.local.ArMidea.Demo"
        } else {
            "br.local.ArMidea"
        }
        .into()
    }
    fn title(&self) -> String {
        self.snapshot.title.clone()
    }
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.title(),
            ..Default::default()
        }
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        self.snapshot.icons.clone()
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.actions.send(TrayAction::Open);
    }
    fn secondary_activate(&mut self, x: i32, y: i32) {
        self.activate(x, y)
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items = vec![command(&self.title(), TrayAction::Open, false)];
        if let Some(s) = &self.snapshot.state {
            items.push(MenuItem::Separator);
            items.extend(self.controls(s));
        }
        items.push(MenuItem::Separator);
        let open = if self.snapshot.state.is_some() {
            "Abrir aplicativo"
        } else {
            "Configurar aparelho"
        };
        items.push(command(t(open), TrayAction::Open, true));
        items.push(command(t("Sair"), TrayAction::Quit, true));
        items
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.connected.store(false, Ordering::Release);
        true
    }
    fn watcher_online(&self) {
        self.connected.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksni::Tray;

    fn demo() -> (Item, Receiver<TrayAction>) {
        let (actions, rx) = mpsc::channel();
        let tray = Item {
            demo: true,
            snapshot: Snapshot {
                state: Some(State::demo()),
                caps: Caps {
                    ai: Some(8),
                    turbo: true,
                    swing: true,
                    ..Caps::default()
                },
                enabled: true,
                ..Snapshot::default()
            },
            actions,
            connected: Arc::new(AtomicBool::new(true)),
        };
        (tray, rx)
    }

    #[test]
    fn temperature_submenu_respects_unit_limits() {
        let (mut item, rx) = demo();
        item.snapshot.caps.cool_range = (21, 23);
        let mut seen = false;
        for entry in item.menu() {
            match entry {
                MenuItem::Standard(b) if b.label.starts_with('+') => assert!(!b.enabled),
                MenuItem::SubMenu(m) if m.label.contains("°C") => {
                    assert_eq!(m.submenu.len(), 3);
                    let MenuItem::Checkmark(b) = &m.submenu[0] else {
                        panic!("missing setpoint")
                    };
                    (b.activate)(&mut item);
                    assert_eq!(
                        rx.try_recv().unwrap(),
                        TrayAction::Change(Set::Temperature(21))
                    );
                    seen = true;
                }
                _ => (),
            }
        }
        assert!(seen);
    }

    #[test]
    fn fan_mode_has_no_temperature_or_turbo_control() {
        let (mut item, _) = demo();
        item.snapshot.state.as_mut().unwrap().mode = FAN;
        for entry in item.menu() {
            match entry {
                MenuItem::SubMenu(m) => assert!(!m.label.contains("°C")),
                MenuItem::Standard(b) => assert!(!b.label.contains("°C")),
                MenuItem::Checkmark(c) if c.label == "Turbo" => assert!(!c.enabled),
                _ => (),
            }
        }
    }

    #[test]
    fn offline_and_pending_controls_ignore_activation() {
        let (mut item, rx) = demo();
        item.snapshot.enabled = false;
        for entry in item.menu() {
            match entry {
                MenuItem::Checkmark(b) => {
                    assert!(!b.enabled);
                    (b.activate)(&mut item);
                }
                MenuItem::Standard(b) if !b.enabled => (b.activate)(&mut item),
                MenuItem::SubMenu(m) => assert!(!m.enabled),
                _ => (),
            }
        }
        assert!(rx.try_recv().is_err());
        assert!(item.watcher_offline(ksni::OfflineReason::No));
        assert!(!item.connected.load(Ordering::Acquire));
        item.watcher_online();
        assert!(item.connected.load(Ordering::Acquire));
    }
}
