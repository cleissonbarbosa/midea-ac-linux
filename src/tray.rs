//! Select the tray by the actual GDK backend, not by DISPLAY. A Wayland
//! session can export both DISPLAY (XWayland) and WAYLAND_DISPLAY.
mod notifier;
mod xembed;

use crate::{ac::Set, theme::Theme, worker::View};
use gtk::{gdk, prelude::*};
use notifier::Notifier;
use xembed::XEmbed;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayAction {
    Open,
    Quit,
    Change(Set),
}

pub enum Tray {
    X11(XEmbed),
    Wayland(Notifier),
}

impl Tray {
    pub fn new(demo: bool) -> Self {
        if gdk::Display::default().is_some_and(|d| d.type_().name() == "GdkWaylandDisplay") {
            Self::Wayland(Notifier::new(demo))
        } else {
            Self::X11(XEmbed::new())
        }
    }
    pub fn embedded(&self) -> bool {
        match self {
            Self::X11(tray) => tray.embedded(),
            Self::Wayland(tray) => tray.available(),
        }
    }
    pub fn next_action(&self) -> Option<TrayAction> {
        match self {
            Self::X11(_) => None,
            Self::Wayland(tray) => tray.next_action(),
        }
    }
    pub fn update(&self, theme: &Theme, color: &str, tip: &str, view: &View, busy: bool) {
        match self {
            Self::X11(tray) => tray.update(&theme.icon("snow", color, 16), tip),
            Self::Wayland(tray) => tray.update(theme, color, tip, view, busy),
        }
    }
    pub fn place(&self, popup: &gtk::Window) {
        if let Self::X11(tray) = self {
            tray.place(popup)
        }
    }
}
