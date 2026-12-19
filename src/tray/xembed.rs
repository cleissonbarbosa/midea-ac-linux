//! GtkStatusIcon implements XEmbed (i3bar). gtk-rs exposes this GTK 3 API
//! through gtk-sys only. Keep the owned GObject on the GTK main thread.
use gtk::{
    ffi, gdk,
    gdk_pixbuf::Pixbuf,
    glib::{self, translate::*},
    prelude::*,
};
use std::{ffi::CString, ptr};

pub struct XEmbed(glib::Object);
impl XEmbed {
    pub fn new() -> Self {
        assert!(gtk::is_initialized_main_thread());
        // SAFETY: GTK hands us one full reference, owned by glib::Object.
        unsafe {
            let ptr = ffi::gtk_status_icon_new();
            assert!(!ptr.is_null());
            ffi::gtk_status_icon_set_title(ptr, c"Midea AI Ecomaster".as_ptr());
            ffi::gtk_status_icon_set_visible(ptr, 1);
            Self(from_glib_full(ptr.cast::<glib::gobject_ffi::GObject>()))
        }
    }
    fn ptr(&self) -> *mut ffi::GtkStatusIcon {
        self.0.as_ptr().cast()
    }
    pub fn connect(&self, cb: impl Fn() + 'static) {
        let cb = std::rc::Rc::new(cb);
        for name in ["activate", "popup-menu"] {
            let call = cb.clone();
            self.0.connect_local(name, false, move |_| {
                call();
                None
            });
        }
    }
    pub fn update(&self, pix: &Pixbuf, tip: &str) {
        let tip = CString::new(tip.replace('\0', "")).unwrap();
        // SAFETY: the icon owns a reference to pix after this call. Tooltip is copied.
        unsafe {
            ffi::gtk_status_icon_set_from_pixbuf(self.ptr(), pix.to_glib_none().0);
            ffi::gtk_status_icon_set_tooltip_text(self.ptr(), tip.as_ptr());
        }
    }
    pub fn embedded(&self) -> bool {
        // SAFETY: ptr remains live while self is borrowed.
        unsafe { ffi::gtk_status_icon_is_embedded(self.ptr()) != 0 }
    }
    pub fn place(&self, pop: &gtk::Window) {
        let mut area = gdk::ffi::GdkRectangle {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        // SAFETY: area is valid for writing. The optional out parameters are unused.
        let ok = unsafe {
            ffi::gtk_status_icon_get_geometry(
                self.ptr(),
                ptr::null_mut(),
                &mut area,
                ptr::null_mut(),
            )
        };
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let mon = if ok != 0 {
            display.monitor_at_point(area.x, area.y)
        } else {
            display.primary_monitor()
        };
        if let Some(mon) = mon {
            let work = mon.workarea();
            let (_, size) = pop.preferred_size();
            let x = if ok != 0 {
                area.x + area.width + 8
            } else {
                work.x() + work.width() - 8
            };
            let y = if area.y > work.y() + work.height() / 2 {
                area.y - size.height - 8
            } else {
                (area.y + area.height).max(work.y()) + 6
            };
            let right = work.x() + work.width() - size.width - 6;
            let bottom = work.y() + work.height() - size.height - 6;
            pop.move_(
                (x - size.width).min(right).max(work.x()),
                y.min(bottom).max(work.y()),
            );
        }
    }
}
