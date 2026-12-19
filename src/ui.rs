use crate::{
    ac::{COOL, Caps, FAN, MODES, SPEEDS, Set, State},
    cloud::{Pairing, Service},
    i18n::{self, Language, t},
    theme::{self, Theme},
    tray::{Tray, TrayAction},
    worker::{self, Action, Stage, View},
};
use gtk::{
    Align, Box as Panel, Button, ComboBoxText, Image, Label,
    Orientation::{Horizontal, Vertical},
    gdk, gio,
    glib::{self, Propagation},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc::Sender,
    time::Duration,
};

mod guide;

pub fn show_guide() -> anyhow::Result<()> {
    gtk::init()?;
    let provider = theme::install();
    Theme::load().apply(&provider);
    guide::show(None, guide::Topic::Account);
    Ok(())
}

fn style(w: &impl IsA<gtk::Widget>, s: &str) {
    for name in s.split_whitespace() {
        w.style_context().add_class(name)
    }
}
fn row(gap: i32) -> Panel {
    Panel::new(Horizontal, gap)
}
fn col(gap: i32) -> Panel {
    Panel::new(Vertical, gap)
}
fn add(b: &Panel, w: &impl IsA<gtk::Widget>) {
    b.pack_start(w, false, false, 0)
}
fn grow(b: &Panel, w: &impl IsA<gtk::Widget>) {
    b.pack_start(w, true, true, 0)
}
fn label(s: &str, cls: &str) -> Label {
    let l = Label::new(Some(t(s)));
    l.set_xalign(0.);
    style(&l, cls);
    l
}
fn note(s: &str, cls: &str, width: i32) -> Label {
    let l = label(s, cls);
    l.set_line_wrap(true);
    l.set_max_width_chars(width);
    l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    l
}
fn center(w: &impl IsA<gtk::Widget>) {
    w.set_halign(Align::Center)
}
fn hline() -> gtk::Separator {
    gtk::Separator::new(Horizontal)
}
fn button(s: &str, cls: &str) -> Button {
    let b = if s.is_empty() {
        Button::new()
    } else {
        Button::with_label(t(s))
    };
    b.set_focus_on_click(false);
    style(&b, cls);
    b
}
fn num(f: f64, n: usize) -> String {
    let value = format!("{f:.n$}");
    if i18n::portuguese() {
        value.replace('.', ",")
    } else {
        value
    }
}
fn temp(t: Option<f32>) -> String {
    t.map(|v| format!("{} °C", num(v as f64, 1)))
        .unwrap_or_else(|| "—".into())
}
fn mode_text(m: u8) -> &'static str {
    MODES
        .iter()
        .find(|(n, _)| *n == m)
        .map(|&(_, v)| v)
        .unwrap_or("Outro")
}
fn clear(b: &Panel) {
    for ch in b.children() {
        b.remove(&ch)
    }
}
fn combo(pairs: &[(u8, &str)], active: u8) -> ComboBoxText {
    let c = ComboBoxText::new();
    for (id, name) in pairs {
        c.append(Some(&id.to_string()), t(name))
    }
    c.set_active_id(Some(&active.to_string()));
    c
}
struct Ui {
    win: gtk::ApplicationWindow,
    pop: gtk::Window,
    main: Panel,
    menu: Panel,
    tray: Tray,
    provider: gtk::CssProvider,
    theme: RefCell<Theme>,
    send: Sender<Action>,
    view: RefCell<View>,
    busy: Cell<bool>,
    settings: Cell<bool>,
    pending: Cell<&'static str>,
    last_read: Label,
}

pub fn run(demo: bool, tray_only: bool, lang: Option<Language>) -> glib::ExitCode {
    let id = if demo {
        "br.local.ArMidea.Demo"
    } else {
        "br.local.ArMidea"
    };
    glib::set_application_name("Midea AI Ecomaster");
    let app = gtk::Application::new(Some(id), gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    let state: Rc<RefCell<Option<Rc<Ui>>>> = Rc::default();
    app.connect_command_line(move |app, cmd| {
        let args = cmd.arguments();
        let tray = args.iter().any(|s| s == "--tray");
        let mut slot = state.borrow_mut();
        let ui = slot.get_or_insert_with(|| Ui::new(app, demo));
        if let Some(language) = args
            .iter()
            .filter_map(|a| a.to_str()?.strip_prefix("--lang="))
            .find_map(Language::parse)
            && language != i18n::current()
        {
            language.use_now();
            ui.render()
        }
        if !tray {
            ui.present()
        }
        glib::ExitCode::SUCCESS
    });
    let mut args = vec!["ar-midea".to_owned()];
    if tray_only {
        args.push("--tray".to_owned())
    }
    if let Some(l) = lang {
        args.push(format!("--lang={}", l.code()))
    }
    app.run_with_args(&args)
}

impl Ui {
    fn new(app: &gtk::Application, demo: bool) -> Rc<Self> {
        let provider = theme::install();
        let theme = Theme::load();
        theme.apply(&provider);
        let tray = Tray::new(demo);
        let win = gtk::ApplicationWindow::new(app);
        if matches!(tray, Tray::X11(_)) {
            win.set_position(gtk::WindowPosition::Center);
            win.set_type_hint(gdk::WindowTypeHint::Dialog);
        }
        win.set_resizable(false);
        win.set_decorated(false);
        win.set_icon(Some(&theme.icon("snow", "ACCENT", 48)));
        let main = col(16);
        style(&main, "shell");
        main.set_size_request(740, -1);
        win.add(&main);
        let pop = gtk::Window::new(gtk::WindowType::Toplevel);
        pop.set_decorated(false);
        pop.set_resizable(false);
        pop.set_type_hint(gdk::WindowTypeHint::Dialog);
        pop.set_skip_taskbar_hint(true);
        pop.set_skip_pager_hint(true);
        pop.set_keep_above(true);
        let menu = col(10);
        style(&menu, "popup");
        menu.set_size_request(334, -1);
        pop.add(&menu);
        pop.connect_delete_event(|w, _| {
            w.hide();
            Propagation::Stop
        });
        pop.connect_key_press_event(|w, e| {
            if e.keyval() == gdk::keys::constants::Escape {
                w.hide();
                Propagation::Stop
            } else {
                Propagation::Proceed
            }
        });
        pop.connect_focus_out_event(|w, _| {
            let w = w.clone();
            glib::timeout_add_local_once(Duration::from_millis(160), move || {
                if !w.is_active() && gtk::grab_get_current().is_none() {
                    w.hide()
                }
            });
            Propagation::Proceed
        });
        let (send, rx) = worker::spawn(demo);
        let ui = Rc::new(Self {
            win,
            pop,
            main,
            menu,
            tray,
            provider,
            theme: RefCell::new(theme),
            view: RefCell::new(View {
                demo,
                ..View::default()
            }),
            send,
            busy: Cell::new(false),
            settings: Cell::new(false),
            pending: Cell::new(""),
            last_read: label("", "info"),
        });
        let weak = Rc::downgrade(&ui);
        ui.win.connect_delete_event(move |_, _| {
            if let Some(u) = weak.upgrade() {
                u.hide()
            }
            Propagation::Stop
        });
        let weak = Rc::downgrade(&ui);
        ui.win.connect_key_press_event(move |_, e| {
            if e.keyval() == gdk::keys::constants::Escape {
                if let Some(u) = weak.upgrade() {
                    u.hide()
                }
                Propagation::Stop
            } else {
                Propagation::Proceed
            }
        });
        if let Tray::X11(icon) = &ui.tray {
            let u = ui.clone();
            icon.connect(move || {
                if u.pop.is_visible() {
                    u.pop.hide()
                } else {
                    u.pop.show_all();
                    u.tray.place(&u.pop);
                    u.pop.present();
                    let u = u.clone();
                    glib::timeout_add_local_once(Duration::from_millis(65), move || {
                        u.tray.place(&u.pop)
                    });
                }
            });
        }
        // Give the panel time to start at login. A hidden window must remain
        // reachable when a panel is absent, crashes or has no tray extension.
        let u = ui.clone();
        let mut missing = 0;
        glib::timeout_add_local(Duration::from_secs(1), move || {
            if u.tray.embedded() || u.win.is_visible() {
                missing = 0;
            } else {
                missing += 1;
                if missing >= 3 {
                    u.present();
                    missing = 0;
                }
            }
            glib::ControlFlow::Continue
        });
        let u = ui.clone();
        glib::timeout_add_local(Duration::from_millis(80), move || {
            // Do not tear down a combo's popup while the user is selecting a value.
            if gtk::grab_get_current().is_some() {
                return glib::ControlFlow::Continue;
            }
            while let Ok(ev) = rx.try_recv() {
                if ev.reply {
                    u.busy.set(false)
                }
                let was = u.view.borrow().stage;
                if ev.view.stage != was && ev.view.stage != Stage::Offline {
                    u.settings.set(false)
                }
                u.last_read
                    .set_text(&format!("{} {}", t("Última leitura às"), ev.view.last));
                let prev = u.view.replace(ev.view);
                let current = u.view.borrow();
                if ev.reply
                    || prev.stage != current.stage
                    || prev.found != current.found
                    || prev.last_ip != current.last_ip
                    || prev.message != current.message
                    || prev.state != current.state
                    || prev.dev != current.dev
                    || prev.caps != current.caps
                {
                    drop(current);
                    u.render()
                }
            }
            while let Some(action) = u.tray.next_action() {
                match action {
                    TrayAction::Open => u.present(),
                    TrayAction::Quit => {
                        if let Some(app) = u.win.application() {
                            app.quit()
                        }
                    }
                    TrayAction::Change(cmd) => {
                        let allowed = {
                            let v = u.view.borrow();
                            v.online() && v.state.as_ref().is_some_and(|s| s.allows(cmd, &v.caps))
                        };
                        if allowed {
                            u.send(Action::Change(cmd))
                        }
                    }
                }
            }
            glib::ControlFlow::Continue
        });
        let u = ui.clone();
        glib::timeout_add_local(Duration::from_secs(2), move || {
            let t = Theme::load();
            if *u.theme.borrow() != t {
                t.apply(&u.provider);
                u.theme.replace(t);
                u.render();
            }
            glib::ControlFlow::Continue
        });
        ui.render();
        ui
    }
    fn present(&self) {
        self.pop.hide();
        self.win.show_all();
        self.win.present();
    }
    fn hide(&self) {
        if self.tray.embedded() {
            self.win.hide()
        } else if let Some(app) = self.win.application() {
            app.quit()
        }
    }
    fn send(self: &Rc<Self>, a: Action) {
        if self.busy.replace(true) {
            return;
        }
        self.pending.set(match &a {
            Action::Search(_) => "Procurando na rede local…",
            Action::Authorize(_) => "Verificando credenciais…",
            Action::Change(_) => "Confirmando ajuste…",
            Action::Forget => "Removendo…",
            _ => "Atualizando…",
        });
        if self.send.send(a).is_err() {
            self.busy.set(false)
        }
        // GTK must finish dispatching the change event before we replace a combo.
        let ui = self.clone();
        glib::idle_add_local_once(move || {
            if ui.busy.get() {
                ui.render()
            }
        });
    }
    fn click<F: Fn(&Rc<Self>) + 'static>(self: &Rc<Self>, b: &Button, f: F) {
        let weak = Rc::downgrade(self);
        b.connect_clicked(move |_| {
            if let Some(u) = weak.upgrade() {
                f(&u)
            }
        });
    }
    fn icon(&self, n: &str, color: &str, size: i32) -> Image {
        Image::from_pixbuf(Some(&self.theme.borrow().icon(n, color, size)))
    }
    fn icon_btn(&self, name: &str, tint: &str, size: i32, tip: &str, cls: &str) -> Button {
        let b = button("", cls);
        b.set_image(Some(&self.icon(name, tint, size)));
        b.set_always_show_image(true);
        b.set_valign(Align::Center);
        b.set_tooltip_text(Some(t(tip)));
        b.set_widget_name(name);
        if let Some(a) = b.accessible() {
            a.set_name(t(tip))
        }
        b
    }
    fn text_btn(&self, icon: &str, title: &str, cls: &str) -> Button {
        let b = button("", cls);
        let line = row(7);
        center(&line);
        add(&line, &self.icon(icon, "FG", 15));
        add(&line, &label(title, ""));
        b.add(&line);
        b
    }
    fn status(&self, v: &View) -> (&'static str, &'static str) {
        if self.busy.get() {
            return (self.pending.get(), "wait");
        }
        if v.demo {
            return ("Demonstração", "wait");
        }
        match v.stage {
            Stage::Searching => ("Procurando…", "wait"),
            Stage::Choose => ("Rede local", "wait"),
            Stage::Auth => ("Configuração", "wait"),
            Stage::Online => ("Conectado", "active"),
            Stage::Offline => ("Sem conexão", "alert"),
        }
    }
    fn header(self: &Rc<Self>, v: &View) -> Panel {
        let h = row(9);
        add(&h, &self.icon("snow", "ACCENT", 24));
        let title = gtk::EventBox::new();
        let line = row(6);
        add(&line, &label("Midea", "device"));
        add(&line, &label("AI Ecomaster", "text"));
        title.add(&line);
        grow(&h, &title);
        let w = self.win.clone();
        title.connect_button_press_event(move |_, ev| {
            if ev.button() == 1 {
                let (x, y) = ev.root();
                w.begin_move_drag(1, x as i32, y as i32, ev.time());
            }
            Propagation::Proceed
        });
        let (state, cls) = self.status(v);
        add(
            &h,
            &label(&format!("●  {}", t(state)), &format!("state {cls}")),
        );
        let (next, code, tip) = if i18n::portuguese() {
            (Language::English, "EN", "Switch to English")
        } else {
            (Language::Portuguese, "PT", "Mudar para português")
        };
        let lang = button(code, "language");
        lang.set_tooltip_text(Some(tip));
        if let Some(a) = lang.accessible() {
            a.set_name(tip)
        }
        self.click(&lang, move |u| {
            if next.save().is_err() {
                eprintln!("{}", t("Não foi possível salvar o idioma."));
            }
            let ui = u.clone();
            glib::idle_add_local_once(move || ui.render());
        });
        add(&h, &lang);
        let help = self.text_btn("help", "Guia rápido", "bare");
        help.set_tooltip_text(Some(t("Conexão, login social, token e chave")));
        self.click(&help, |u| guide::show(Some(&u.win), guide::Topic::Account));
        add(&h, &help);
        if matches!(v.stage, Stage::Online | Stage::Offline) && !v.demo {
            let conn = self.icon_btn("wifi", "FG", 17, "Conexão e aparelho", "bare");
            self.click(&conn, |u| {
                u.settings.set(!u.settings.get());
                u.render()
            });
            add(&h, &conn);
            let refresh = self.icon_btn("reload", "FG", 16, "Atualizar leituras", "bare");
            refresh.set_sensitive(!self.busy.get());
            self.click(&refresh, |u| u.send(Action::Refresh));
            add(&h, &refresh)
        }
        let close = self.icon_btn("close", "FG", 17, "Fechar janela", "bare");
        self.click(&close, |u| u.hide());
        add(&h, &close);
        h
    }
    fn render(self: &Rc<Self>) {
        let v = self.view.borrow();
        self.win.set_title(if v.demo {
            t("Midea • Demonstração")
        } else {
            "Midea AI Ecomaster"
        });
        self.pop.set_title(t("Midea • Controles rápidos"));
        self.last_read
            .set_text(&format!("{} {}", t("Última leitura às"), v.last));
        let theme = self.theme.borrow();
        let icon_color = if !v.online() {
            "ORANGE"
        } else if v.state.as_ref().is_some_and(|s| s.on) {
            "ACCENT"
        } else {
            "FG"
        };
        let tooltip = match v.state.as_ref().filter(|_| v.online()) {
            Some(s) if s.on => format!(
                "Midea · {}{}",
                t(mode_text(s.mode)),
                if s.mode == FAN {
                    "".to_string()
                } else {
                    format!(" · {} °C", s.temp)
                }
            ),
            Some(_) => t("Midea · Desligado").into(),
            None => format!("Midea · {}", t(self.status(&v).0)),
        };
        self.tray
            .update(&theme, icon_color, &tooltip, &v, self.busy.get());
        drop(theme);
        clear(&self.main);
        clear(&self.menu);
        add(&self.main, &self.header(&v));
        if !v.message.is_empty() && !self.busy.get() {
            add(&self.main, &note(&i18n::message(&v.message), "alert", 82))
        }
        let page = if self.busy.get() && !v.online() {
            self.waiting(self.pending.get())
        } else if self.settings.get() || (v.stage == Stage::Offline && v.state.is_none()) {
            self.settings_page(&v)
        } else {
            match v.stage {
                Stage::Online | Stage::Offline => self.dashboard(&v, v.state.as_ref().unwrap()),
                Stage::Auth => self.authorize(&v),
                Stage::Searching => self.waiting("Procurando o Midea na rede local…"),
                Stage::Choose => self.choose(&v),
            }
        };
        grow(&self.main, &page);
        if matches!(self.tray, Tray::X11(_)) {
            self.tray_menu(&v);
        }
        self.main.show_all();
        self.menu.show_all();
        if self.pop.is_visible() {
            self.tray.place(&self.pop)
        }
    }
    fn waiting(&self, msg: &str) -> Panel {
        let content = col(14);
        content.set_size_request(-1, 365);
        let inside = col(14);
        inside.set_valign(Align::Center);
        let spinner = gtk::Spinner::new();
        spinner.set_size_request(26, 26);
        spinner.start();
        let l = label(msg, "text");
        center(&l);
        add(&inside, &spinner);
        add(&inside, &l);
        grow(&content, &inside);
        content
    }
    fn left(self: &Rc<Self>, v: &View) -> Panel {
        let panel = col(10);
        style(&panel, "hero");
        panel.set_size_request(307, -1);
        let inside = col(11);
        inside.set_valign(Align::Center);
        let air = Image::from_pixbuf(Some(&self.theme.borrow().air("", true)));
        add(&inside, &air);
        let title = label(
            if v.dev.is_some() {
                "Midea AI Ecomaster"
            } else {
                "Encontre seu Midea"
            },
            "device",
        );
        center(&title);
        add(&inside, &title);
        if let Some(dev) = &v.dev {
            let l = label(&format!("{}  ·  {}", dev.name, dev.version()), "info");
            center(&l);
            add(&inside, &l);
            let wi = row(6);
            center(&wi);
            add(&wi, &self.icon("wifi", "CYAN", 16));
            add(&wi, &label(&dev.ip.to_string(), "info"));
            add(&inside, &wi);
        } else {
            let last = v
                .last_ip
                .map(|ip| format!("{}  ·  {ip}", t("Último IP visto")));
            let l = label(last.as_deref().unwrap_or("Wi-Fi  ·  Rede local"), "info");
            center(&l);
            add(&inside, &l);
        }
        let search = button("Procurar novamente", "bare");
        self.click(&search, |u| {
            u.settings.set(false);
            u.send(Action::Search(None))
        });
        center(&search);
        search.set_margin_top(10);
        add(&inside, &search);
        if v.stage == Stage::Auth && !v.message.is_empty() {
            let retry = button("Reverificar cofre", "");
            self.click(&retry, |u| u.send(Action::Refresh));
            center(&retry);
            add(&inside, &retry)
        }
        grow(&panel, &inside);
        panel
    }
    fn two_columns(self: &Rc<Self>, v: &View, right: &Panel) -> Panel {
        let panels = row(16);
        add(&panels, &self.left(v));
        style(right, "panel");
        right.set_size_request(370, 370);
        grow(&panels, right);
        panels
    }
    fn choose(self: &Rc<Self>, v: &View) -> Panel {
        let right = col(13);
        add(&right, &label("Conectar pela rede local", "title"));
        add(
            &right,
            &note(
                "Conecte o PC ao mesmo roteador do ar-condicionado. O PC pode usar Wi-Fi ou cabo de rede.",
                "text",
                42,
            ),
        );
        if !v.found.is_empty() {
            let select = ComboBoxText::new();
            for d in &v.found {
                select.append_text(&format!("{}   ·   {}", d.name, d.ip))
            }
            select.set_active(Some(0));
            add(&right, &select);
            let b = button("Usar este aparelho", "primary");
            self.click(&b, move |u| {
                if let Some(idx) = select.active() {
                    u.send(Action::Choose(idx as usize))
                }
            });
            add(&right, &b);
            add(&right, &hline());
        }
        add(&right, &label("Buscar pelo endereço IP", "head"));
        let ip = gtk::Entry::new();
        ip.set_placeholder_text(Some(t("Ex. 192.168.0.100")));
        if let Some(last) = v.last_ip {
            ip.set_text(&last.to_string());
        }
        add(&right, &ip);
        let submit = self.text_btn("wifi", "Buscar por IP", "");
        let err = label("", "alert");
        let error = err.clone();
        let copy = ip.clone();
        self.click(&submit, move |u| match copy.text().trim().parse() {
            Ok(ip) if crate::lan::local(ip) => u.send(Action::Search(Some(ip))),
            _ => error.set_text(t("Informe um endereço IPv4 da rede local.")),
        });
        let b = submit.clone();
        ip.connect_activate(move |_| b.emit_clicked());
        add(&right, &submit);
        add(&right, &err);
        self.two_columns(v, &right)
    }

    fn authorize(self: &Rc<Self>, v: &View) -> Panel {
        let right = col(11);
        add(&right, &label("Conectar ao ar", "title"));
        let desc = note("", "text", 43);
        add(&right, &desc);
        let methods = combo(
            &[
                (0, "SmartHome"),
                (1, "NetHome Plus"),
                (2, "Token e chave locais"),
            ],
            0,
        );
        add(&right, &methods);
        let help = button("", "bare guide-link");
        help.set_halign(Align::Start);
        let method = methods.downgrade();
        self.click(&help, move |u| {
            let selected = method.upgrade().and_then(|m| m.active());
            guide::show(Some(&u.win), guide::Topic::for_method(selected));
        });
        add(&right, &help);
        let login = gtk::Entry::new();
        login.set_max_length(256);
        let pass = gtk::Entry::new();
        pass.set_max_length(512);
        pass.set_visibility(false);
        pass.set_input_purpose(gtk::InputPurpose::Password);
        pass.set_icon_from_icon_name(
            gtk::EntryIconPosition::Secondary,
            Some("view-reveal-symbolic"),
        );
        pass.set_icon_tooltip_text(
            gtk::EntryIconPosition::Secondary,
            Some(t("Mostrar ou ocultar")),
        );
        pass.connect_icon_press(|e, _, _| e.set_visibility(!gtk::prelude::EntryExt::is_visible(e)));
        login.set_input_purpose(gtk::InputPurpose::Email);
        add(&right, &login);
        add(&right, &pass);
        let privacy = row(7);
        add(&privacy, &self.icon("lock", "ACCENT", 15));
        grow(
            &privacy,
            &note(
                "Só as chaves do aparelho ficam salvas no cofre do Ubuntu.",
                "info",
                40,
            ),
        );
        add(&right, &privacy);
        let submit = button("Autorizar e conectar", "primary");
        let cancel = button("Agora não", "bare");
        self.click(&cancel, |u| u.hide());
        let a = login.clone();
        let p = pass.clone();
        let l = desc.clone();
        let b = submit.clone();
        let update = move |c: &ComboBoxText| {
            let topic = guide::Topic::for_method(c.active());
            let manual = topic == guide::Topic::Keys;
            let net_home = c.active() == Some(1);
            help.set_label(t(topic.prompt()));
            l.set_text(t(if manual {
                "Use esta opção se já tiver o token e a chave deste ar. Para obtê-los pelo app, selecione SmartHome."
            } else {
                "Ao autorizar, o app usa sua conta e o identificador do ar para solicitar o token e a chave à Midea."
            }));
            a.set_text("");
            p.set_text("");
            p.set_visibility(false);
            a.set_visibility(!manual);
            a.set_input_purpose(if manual {
                gtk::InputPurpose::Password
            } else {
                gtk::InputPurpose::Email
            });
            a.set_placeholder_text(Some(t(if manual {
                "Token hexadecimal"
            } else if net_home {
                "E-mail do NetHome Plus"
            } else {
                "E-mail do SmartHome"
            })));
            p.set_placeholder_text(Some(t(if manual {
                "Chave hexadecimal"
            } else if net_home {
                "Senha do NetHome Plus"
            } else {
                "Senha do SmartHome"
            })));
            b.set_label(t(if manual {
                "Conectar pela rede local"
            } else {
                "Autorizar e conectar"
            }));
        };
        update(&methods);
        methods.connect_changed(update);
        submit.set_sensitive(false);
        for e in [&login, &pass] {
            let a = login.downgrade();
            let p = pass.downgrade();
            let button = submit.downgrade();
            e.connect_changed(move |_| {
                if let (Some(a), Some(p), Some(b)) = (a.upgrade(), p.upgrade(), button.upgrade()) {
                    b.set_sensitive(a.text_length() > 0 && p.text_length() > 0)
                }
            });
        }
        let b = submit.downgrade();
        pass.connect_activate(move |_| {
            if let Some(b) = b.upgrade().filter(|b| b.is_sensitive()) {
                b.emit_clicked()
            }
        });
        let w = self.win.downgrade();
        let a = login.downgrade();
        let p = pass.downgrade();
        // Clear credentials when the form is dismissed, including Escape.
        if let Some(win) = w.upgrade() {
            let id = win.connect_hide(move |_| {
                if let Some(a) = a.upgrade() {
                    a.set_text("")
                }
                if let Some(p) = p.upgrade() {
                    p.set_text("")
                }
            });
            let weak = win.downgrade();
            let handler = Cell::new(Some(id));
            right.connect_destroy(move |_| {
                if let (Some(w), Some(id)) = (weak.upgrade(), handler.take()) {
                    w.disconnect(id)
                }
            });
        }
        self.click(&submit, move |u| {
            let method = match methods.active() {
                Some(2) => Service::Manual,
                Some(1) => Service::NetHome,
                _ => Service::SmartHome,
            };
            let input = Pairing {
                method,
                login: login.text().to_string().into(),
                secret: pass.text().to_string().into(),
            };
            pass.set_text("");
            login.set_text("");
            u.send(Action::Authorize(input))
        });
        add(&right, &submit);
        add(&right, &cancel);
        self.two_columns(v, &right)
    }

    fn settings_page(self: &Rc<Self>, v: &View) -> Panel {
        let right = col(13);
        add(&right, &label("Conexão do aparelho", "title"));
        add(
            &right,
            &note(
                if v.online() {
                    "A comunicação é direta pela rede local. As credenciais da unidade ficam no cofre do sistema."
                } else {
                    "Confira se o PC e o aparelho estão na mesma rede. O app tenta reconectar sem acessar a nuvem."
                },
                "text",
                42,
            ),
        );
        let refresh = button(
            if v.online() {
                "Voltar aos controles"
            } else {
                "Tentar novamente"
            },
            "primary",
        );
        self.click(&refresh, |u| {
            u.settings.set(false);
            if u.view.borrow().online() {
                u.render()
            } else {
                u.send(Action::Refresh)
            }
        });
        add(&right, &refresh);
        if v.dev.as_ref().is_some_and(|d| d.v3) {
            let b = button("Configurar credenciais novamente", "");
            self.click(&b, |u| {
                u.settings.set(false);
                u.send(Action::ResetAuth)
            });
            add(&right, &b);
        }
        let forget = button("Esquecer aparelho", "bare");
        self.click(&forget, |u| {
            let d=gtk::MessageDialog::new(Some(&u.win),gtk::DialogFlags::MODAL,gtk::MessageType::Question,gtk::ButtonsType::None,t("Remover os dados deste ar do PC?"));
            d.set_secondary_text(Some(t("O aparelho e o SmartHome continuarão funcionando. Para conectar de novo será preciso configurar o acesso local.")));
            d.add_button(t("Cancelar"),gtk::ResponseType::Cancel);d.add_button(t("Esquecer"),gtk::ResponseType::Accept);
            let yes=d.run()==gtk::ResponseType::Accept;d.close();
            if yes{u.settings.set(false);u.send(Action::Forget)}
        });
        add(&right, &forget);
        self.two_columns(v, &right)
    }
}

impl Ui {
    fn action(self: &Rc<Self>, b: &Button, s: &State, c: &Caps, cmd: Set) {
        b.set_sensitive(s.allows(cmd, c));
        self.click(b, move |u| u.send(Action::Change(cmd)));
    }
    fn power(self: &Rc<Self>, s: &State, c: &Caps, tray: bool) -> Panel {
        let h = row(10);
        let text = col(3);
        let name = if tray {
            "Midea AI Ecomaster"
        } else {
            mode_text(s.mode)
        };
        add(&text, &label(name, if tray { "head" } else { "device" }));
        let status = if !s.on {
            "Desligado"
        } else if s.ai == Some(true) {
            "Ligado   ·   AI Ecomaster"
        } else if s.turbo {
            "Ligado   ·   Turbo"
        } else if s.sleep {
            "Ligado   ·   Dormir"
        } else {
            "Ligado"
        };
        add(
            &text,
            &label(
                &format!("●  {}", t(status)),
                if s.on { "active info" } else { "off info" },
            ),
        );
        grow(&h, &text);
        let power = self.icon_btn(
            "power",
            if s.on { "BG" } else { "FG" },
            20,
            if s.on { "Desligar" } else { "Ligar" },
            if s.on { "round power" } else { "round" },
        );
        self.action(&power, s, c, Set::Power(!s.on));
        add(&h, &power);
        h
    }
    fn target(self: &Rc<Self>, s: &State, c: &Caps) -> Panel {
        let line = row(4);
        line.set_height_request(58);
        let minus = self.icon_btn("minus", "FG", 18, "Diminuir temperatura", "round");
        self.action(
            &minus,
            s,
            c,
            Set::Temperature(s.temp.saturating_sub(u8::from(!s.half))),
        );
        let plus = self.icon_btn("plus", "FG", 18, "Aumentar temperatura", "round");
        self.action(&plus, s, c, Set::Temperature(s.temp.saturating_add(1)));
        add(&line, &minus);
        let reading = row(5);
        center(&reading);
        if s.mode == FAN {
            add(&reading, &label("Só ventilação", "text"));
        } else {
            let value = if s.half {
                num(s.temp as f64 + 0.5, 1)
            } else {
                s.temp.to_string()
            };
            add(&reading, &label(&value, "largetemp"));
            add(&reading, &label("°C", "unit"));
            reading.set_tooltip_text(Some(t("Temperatura desejada")));
        }
        grow(&line, &reading);
        add(&line, &plus);
        line
    }
    fn selector(
        self: &Rc<Self>,
        icon: &str,
        name: &str,
        options: &[(u8, &str)],
        value: u8,
        cmd: fn(u8) -> Set,
        enabled: bool,
    ) -> Panel {
        let line = row(8);
        add(&line, &self.icon(icon, "ACCENT", 16));
        grow(&line, &label(name, ""));
        let select = combo(options, value);
        if select.active().is_none() {
            let name = if icon == "fan" {
                format!("{value}%")
            } else {
                "Atual".into()
            };
            select.append(Some(&value.to_string()), t(&name));
            select.set_active_id(Some(&value.to_string()));
        }
        select.set_size_request(153, -1);
        select.set_sensitive(enabled);
        let weak = Rc::downgrade(self);
        select.connect_changed(move |w| {
            if let (Some(u), Some(n)) = (weak.upgrade(), w.active_id().and_then(|s| s.parse().ok()))
            {
                u.send(Action::Change(cmd(n)))
            }
        });
        add(&line, &select);
        line
    }
    fn modes(self: &Rc<Self>, s: &State, c: &Caps) -> Panel {
        let fields = col(8);
        let modes: Vec<_> = MODES
            .iter()
            .copied()
            .filter(|(id, _)| c.modes.contains(id) || *id == s.mode)
            .collect();
        let speeds: Vec<_> = SPEEDS
            .iter()
            .copied()
            .filter(|(id, _)| c.speeds.contains(id) || *id == s.speed)
            .collect();
        add(
            &fields,
            &self.selector("mode", "Modo", &modes, s.mode, Set::Mode, s.on),
        );
        add(
            &fields,
            &self.selector(
                "fan",
                "Velocidade",
                &speeds,
                s.speed,
                Set::Speed,
                c.speeds.iter().any(|v| s.allows(Set::Speed(*v), c)),
            ),
        );
        fields
    }
    fn choices(self: &Rc<Self>, s: &State, c: &Caps, extra: bool) -> Panel {
        let line = row(7);
        let choices = if extra {
            [
                (
                    "sleep",
                    "Dormir",
                    "ACCENT",
                    "lilac",
                    Set::Sleep(!s.sleep),
                    true,
                ),
                ("led", "Visor LED", "CYAN", "cyan", Set::Led(!s.led), c.led),
                (
                    "sound",
                    "Som",
                    "GREEN",
                    "mint",
                    Set::Sound(s.sound != Some(true)),
                    s.sound.is_some() && c.sound,
                ),
            ]
        } else {
            [
                (
                    "swing",
                    "Oscilar",
                    "CYAN",
                    "cyan",
                    Set::Swing(s.swing & 12 == 0),
                    c.swing,
                ),
                (
                    "leaf",
                    "AI Ecomaster",
                    "GREEN",
                    "mint",
                    Set::Ai(s.ai != Some(true)),
                    s.ai.is_some() && c.ai.is_some(),
                ),
                (
                    "bolt",
                    "Turbo",
                    "ORANGE",
                    "orange",
                    Set::Turbo(!s.turbo),
                    c.turbo,
                ),
            ]
        };
        for (icon, title, color, tint, cmd, supported) in choices {
            let active = s.on
                && match cmd {
                    Set::Swing(v)
                    | Set::Ai(v)
                    | Set::Turbo(v)
                    | Set::Sleep(v)
                    | Set::Led(v)
                    | Set::Sound(v) => !v,
                    _ => false,
                };
            let b = button(
                "",
                &format!("option {tint} {}", if active { "selected" } else { "" }),
            );
            let inner = col(4);
            center(&inner);
            add(
                &inner,
                &self.icon(icon, if active { "BG" } else { color }, 18),
            );
            let l = label(title, "");
            center(&l);
            add(&inner, &l);
            b.add(&inner);
            let hint = if !supported {
                "Indisponível nesta unidade"
            } else if !s.on {
                "Ligue o ar para usar"
            } else if !s.allows(cmd, c) {
                "Indisponível neste modo"
            } else if active {
                "Desativar"
            } else {
                "Ativar"
            };
            let (hint, title) = (t(hint), t(title));
            b.set_tooltip_text(Some(&format!("{hint} · {title}")));
            if let Some(a) = b.accessible() {
                a.set_name(&format!("{title} · {hint}"))
            }
            self.action(&b, s, c, cmd);
            grow(&line, &b);
        }
        line
    }
    fn dashboard(self: &Rc<Self>, v: &View, s: &State) -> Panel {
        let c = &v.caps;
        let root = col(14);
        let body = row(14);
        let hero = col(9);
        style(&hero, "hero");
        hero.set_size_request(319, -1);
        add(&hero, &self.power(s, c, false));
        let led = if s.on && s.led && s.mode != FAN {
            s.temp.to_string()
        } else {
            String::new()
        };
        let art = Image::from_pixbuf(Some(&self.theme.borrow().air(&led, s.on)));
        grow(&hero, &art);
        let caption = label(
            if s.mode != FAN {
                "TEMPERATURA DESEJADA"
            } else {
                "VENTILAÇÃO"
            },
            "kicker",
        );
        center(&caption);
        add(&hero, &caption);
        add(&hero, &self.target(s, c));
        add(&hero, &hline());
        let sensors = row(12);
        sensors.set_homogeneous(true);
        for (title, value) in [
            ("Ambiente", temp(s.room)),
            ("Externa", temp(s.outside)),
            (
                "Umidade",
                s.humidity.map(|h| format!("{h}%")).unwrap_or("—".into()),
            ),
        ] {
            let item = col(4);
            center(&item);
            let l = label(title, "info");
            center(&l);
            add(&item, &l);
            let value = label(&value, "head");
            center(&value);
            add(&item, &value);
            grow(&sensors, &item);
        }
        add(&hero, &sensors);
        add(&body, &hero);
        let control = col(12);
        style(&control, "panel");
        add(&control, &label("Climatização", "head"));
        add(&control, &self.modes(s, c));
        if c.angle
            && let Some(pos) = s.angle
        {
            let positions = &[
                (0, "Automática"),
                (1, "Posição 1"),
                (25, "Posição 2"),
                (50, "Posição 3"),
                (75, "Posição 4"),
                (100, "Posição 5"),
            ];
            let list: Vec<_> = positions
                .iter()
                .copied()
                .filter(|(n, _)| *n == pos || *n != 0 && (s.mode != COOL || *n <= 50))
                .collect();
            add(
                &control,
                &self.selector("swing", "Direção", &list, pos, Set::Angle, s.on),
            )
        }
        add(&control, &hline());
        grow(&control, &self.choices(s, c, false));
        grow(&control, &self.choices(s, c, true));
        grow(&body, &control);
        body.set_sensitive(v.online() && !self.busy.get());
        add(&root, &body);
        let energy = col(12);
        style(&energy, "energy");
        let head = row(7);
        add(&head, &self.icon("wave", "GREEN", 18));
        grow(&head, &label("Energia", "head"));
        let hint = if !v.online() {
            "Última leitura"
        } else if s.energy.is_none() {
            "Leitura indisponível"
        } else if v.demo {
            "Valores simulados"
        } else {
            "Dados do aparelho"
        };
        add(&head, &label(hint, "info"));
        add(&energy, &head);
        let stats = row(12);
        stats.set_homogeneous(true);
        for (name, value, unit, n) in [
            ("Potência agora", s.energy.map(|e| e.watts), "W", 1),
            ("Ciclo atual", s.energy.map(|e| e.cycle), "kWh", 2),
            ("Consumo acumulado", s.energy.map(|e| e.total), "kWh", 2),
        ] {
            let field = col(3);
            add(&field, &label(name, "info"));
            let line = row(5);
            add(
                &line,
                &label(&value.map(|v| num(v, n)).unwrap_or("—".into()), "metric"),
            );
            add(&line, &label(unit, "text"));
            add(&field, &line);
            grow(&stats, &field)
        }
        add(&energy, &stats);
        add(&root, &energy);
        let footer = row(6);
        let notice = if v.demo {
            "Simulação local · Nenhum comando será enviado".into()
        } else if s.error > 0 {
            format!("{} · {}", t("Código do aparelho"), s.error)
        } else if s.filter {
            "Confira o filtro do aparelho".into()
        } else {
            v.dev
                .as_ref()
                .map(|d| format!("{}   ·   {}", d.name, d.ip))
                .unwrap_or_default()
        };
        grow(&footer, &label(&notice, "info"));
        add(&footer, &self.last_read);
        add(&root, &footer);
        root
    }
    fn tray_menu(self: &Rc<Self>, v: &View) {
        let m = &self.menu;
        if let Some(s) = &v.state {
            let controls = col(10);
            let c = &v.caps;
            add(&controls, &self.power(s, c, true));
            add(&controls, &hline());
            add(&controls, &self.target(s, c));
            add(&controls, &hline());
            add(&controls, &self.modes(s, c));
            add(&controls, &self.choices(s, c, false));
            controls.set_sensitive(v.online() && !self.busy.get());
            add(m, &controls);
            if !v.message.is_empty() {
                add(m, &note(&i18n::message(&v.message), "alert", 38))
            }
            if self.busy.get() || v.demo || !v.online() {
                let (title, cls) = self.status(v);
                add(m, &label(title, cls))
            }
        } else {
            let h = row(9);
            add(&h, &self.icon("snow", "ACCENT", 20));
            add(&h, &label("Midea AI Ecomaster", "head"));
            add(m, &h);
            let msg = if self.busy.get() {
                self.pending.get()
            } else {
                match v.stage {
                    Stage::Auth => "Conecte o aparelho para usar os controles rápidos.",
                    Stage::Choose if v.retry_search => "Procurando o ar na rede local…",
                    Stage::Choose => "Escolha um aparelho na rede local.",
                    Stage::Offline => "Sem conexão com o aparelho.",
                    _ => "Procurando o ar na rede local…",
                }
            };
            add(m, &note(msg, "text", 37));
            if let Some(dev) = &v.dev {
                add(m, &label(&format!("{}  ·  {}", dev.name, dev.ip), "info"));
            } else if let Some(last) = v.last_ip {
                add(
                    m,
                    &label(&format!("{}  ·  {last}", t("Último IP visto")), "info"),
                );
            }
        }
        add(m, &hline());
        let end = row(10);
        let open = self.text_btn(
            "open",
            if v.state.is_some() {
                "Abrir aplicativo"
            } else {
                "Configurar aparelho"
            },
            "bare",
        );
        self.click(&open, |u| u.present());
        add(&end, &open);
        grow(&end, &row(0));
        let exit = self.text_btn("logout", "Sair", "bare exit");
        self.click(&exit, |u| {
            if let Some(app) = u.win.application() {
                app.quit()
            }
        });
        add(&end, &exit);
        add(m, &end);
    }
}
