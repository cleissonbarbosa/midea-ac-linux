//! A single owner for the LAN socket, polling and user actions. No GTK calls here.
use crate::{
    ac::{self, Caps, Energy, Set, State},
    cloud::{self, Pairing},
    lan::{self, Device, Keys, Session},
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    net::Ipv4Addr,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const SERVICE: &str = "br.local.ArMidea";
fn entry(d: &Device) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &d.id.to_string())
        .context("Não foi possível acessar o cofre do Ubuntu.")
}
fn load_keys(d: &Device) -> Result<Option<Keys>> {
    if !d.v3 {
        return Ok(None);
    }
    let s = match entry(d)?.get_password() {
        Ok(s) => Zeroizing::new(s),
        Err(keyring::Error::NoEntry) => return Ok(None),
        Err(_) => anyhow::bail!("Desbloqueie o cofre do Ubuntu e tente novamente."),
    };
    let (t, k) = s.split_once(':').context("Credenciais locais inválidas.")?;
    Ok(Some(Keys::parse(t, k)?))
}
fn save_keys(d: &Device, k: &Keys) -> Result<()> {
    let mut secret = Zeroizing::new(String::with_capacity(256));
    secret.push_str(&hex::encode(&*k.token));
    secret.push(':');
    secret.push_str(&hex::encode(&*k.key));
    entry(d)?
        .set_password(&secret)
        .context("Desbloqueie o cofre do Ubuntu para salvar as credenciais.")
}
const PAIRED: &str = "aparelho.json";
const LAST_SEEN: &str = "descoberta.json";

fn config(name: &str) -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("Diretório de configurações indisponível.")?
        .join("ar-midea")
        .join(name))
}
fn load(name: &str) -> Option<Device> {
    let dev: Device = serde_json::from_slice(&fs::read(config(name).ok()?).ok()?).ok()?;
    dev.valid().then_some(dev)
}
// An address provided before pairing is only a discovery hint.
fn previous_ip() -> Option<Ipv4Addr> {
    parse_hint(&fs::read(config(LAST_SEEN).ok()?).ok()?)
}
fn parse_hint(bytes: &[u8]) -> Option<Ipv4Addr> {
    #[derive(serde::Deserialize)]
    struct Hint {
        ip: Ipv4Addr,
    }
    let hint: Hint = serde_json::from_slice(bytes).ok()?;
    lan::local(hint.ip).then_some(hint.ip)
}
fn save(name: &str, d: &Device) -> Result<()> {
    if load(name).as_ref() == Some(d) {
        return Ok(());
    }
    let path = config(name)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.new", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    f.write_all(&serde_json::to_vec(d)?)?;
    f.sync_all()?;
    fs::rename(tmp, path)?;
    Ok(())
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Stage {
    #[default]
    Searching,
    Choose,
    Auth,
    Online,
    Offline,
}
#[derive(Clone, Default)]
pub struct View {
    pub stage: Stage,
    pub dev: Option<Device>,
    pub found: Vec<Device>,
    pub last_ip: Option<Ipv4Addr>,
    pub retry_search: bool,
    pub caps: Caps,
    pub state: Option<State>,
    pub message: String,
    pub last: String,
    pub demo: bool,
}
impl View {
    pub fn online(&self) -> bool {
        self.stage == Stage::Online && self.state.is_some()
    }
    fn next_poll(&self) -> Option<Duration> {
        if self.demo {
            return None;
        }
        let seconds = match self.stage {
            Stage::Online => 8,
            Stage::Offline => 18,
            Stage::Choose if self.retry_search => 12,
            _ => return None,
        };
        Some(Duration::from_secs(seconds))
    }
}
pub enum Action {
    Search(Option<Ipv4Addr>),
    Choose(usize),
    Authorize(Pairing),
    Change(Set),
    Refresh,
    ResetAuth,
    Forget,
}
pub struct Event {
    pub view: View,
    pub reply: bool,
}
pub fn spawn(demo: bool) -> (Sender<Action>, Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    let (send, events) = mpsc::channel();
    std::thread::spawn(move || {
        let mut w = Worker::default();
        if demo {
            w.view = View {
                demo: true,
                stage: Stage::Online,
                state: Some(State::demo()),
                last: now(),
                caps: Caps {
                    turbo: true,
                    swing: true,
                    sound: true,
                    led: true,
                    ai: Some(8),
                    angle: true,
                    humidity: true,
                    fine: true,
                    speeds: ac::SPEEDS.iter().map(|e| e.0).collect(),
                    ..Caps::default()
                },
                ..View::default()
            };
        } else {
            let init = w.search(None, true);
            w.report(init);
        }
        if send
            .send(Event {
                view: w.view.clone(),
                reply: false,
            })
            .is_err()
        {
            return;
        }
        loop {
            let next = match w.view.next_poll() {
                Some(delay) => rx.recv_timeout(delay),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let (res, reply) = match next {
                Ok(a) => (w.handle(a), true),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if w.view.retry_search => {
                    (w.search(None, true), false)
                }
                Err(RecvTimeoutError::Timeout) => (w.refresh(), false),
            };
            w.report(res);
            if send
                .send(Event {
                    view: w.view.clone(),
                    reply,
                })
                .is_err()
            {
                break;
            }
        }
    });
    (tx, events)
}
fn now() -> String {
    gtk::glib::DateTime::now_local()
        .and_then(|t| t.format("%H:%M:%S"))
        .map(|t| t.to_string())
        .unwrap_or_else(|_| "—".into())
}

#[derive(Default)]
struct Worker {
    view: View,
    session: Option<Session>,
    keys: Option<Keys>,
    last_extra: Option<Instant>,
    connected: Option<Instant>,
}
impl Worker {
    fn report(&mut self, r: Result<()>) {
        if let Err(e) = r {
            self.view.message = e.to_string();
            self.session = None;
            if !matches!(self.view.stage, Stage::Auth | Stage::Choose) {
                self.view.stage = Stage::Offline
            }
        }
    }
    fn search(&mut self, target: Option<Ipv4Addr>, automatic: bool) -> Result<()> {
        let remembered = self
            .view
            .dev
            .clone()
            .or_else(|| load(PAIRED))
            .or_else(|| load(LAST_SEEN));
        *self = Self::default();
        self.view.stage = Stage::Choose;
        self.view.retry_search = true;
        let previous = remembered.as_ref();
        self.view.last_ip = previous.map(|d| d.ip).or_else(previous_ip);
        self.view.found = lan::find(target, self.view.last_ip)?;
        // A cached address is a search hint, never proof of identity. If the
        // router reassigns the address, require a choice before switching units.
        if let Some(d) = preferred(&self.view.found, previous, automatic) {
            return self.select(d.clone());
        }
        match self.view.found.as_slice() {
            [] => {
                self.view.message = if target.is_some() {
                    "O IP informado não respondeu. Vou repetir a busca na rede local."
                } else {
                    "O ar ainda não respondeu. Nova busca automática em 12 segundos."
                }
                .into()
            }
            _ => {
                self.view.retry_search = false;
                if previous.is_some_and(|p| !self.view.found.iter().any(|d| p.same_unit(d))) {
                    self.view.message =
                        "O ar anterior não respondeu. Confirme se deseja escolher outra unidade."
                            .into()
                }
            }
        }
        Ok(())
    }
    fn select(&mut self, d: Device) -> Result<()> {
        self.view = View {
            stage: Stage::Auth,
            dev: Some(d.clone()),
            ..View::default()
        };
        self.session = None;
        // Remember the discovery even before any V3 account authorization.
        if save(LAST_SEEN, &d).is_err() {
            self.view.message = "Aparelho encontrado. Não consegui guardar o IP no PC.".into();
        }
        self.keys = load_keys(&d)?;
        if d.v3 && self.keys.is_none() {
            return Ok(());
        }
        self.view.stage = Stage::Offline;
        self.open()
    }
    fn handle(&mut self, a: Action) -> Result<()> {
        self.view.message.clear();
        if self.view.demo {
            if let Action::Change(cmd) = a {
                let s = self
                    .view
                    .state
                    .as_ref()
                    .unwrap()
                    .changed(cmd, &self.view.caps)?;
                self.view.state = Some(s)
            }
            self.view.last = now();
            return Ok(());
        }
        match a {
            Action::Search(ip) => self.search(ip, false),
            Action::Choose(i) => self.select(
                self.view
                    .found
                    .get(i)
                    .context("Escolha um aparelho.")?
                    .clone(),
            ),
            Action::Authorize(input) => {
                ensure!(
                    self.view.stage == Stage::Auth,
                    "Inicie a configuração novamente."
                );
                let d = self
                    .view
                    .dev
                    .clone()
                    .context("Primeiro procure o aparelho.")?;
                ensure!(d.v3, "Este aparelho não precisa da nuvem.");
                let (keys, session) =
                    cloud::pair(d.id, input, |keys| Session::connect(&d, Some(keys)))?;
                save_keys(&d, &keys)?;
                self.keys = Some(keys);
                self.initialize(session)
            }
            Action::ResetAuth => {
                self.session = None;
                self.keys = None;
                self.view.stage = Stage::Auth;
                Ok(())
            }
            Action::Forget => {
                if let Some(d) = self.view.dev.as_ref().filter(|d| d.v3) {
                    match entry(d)?.delete_credential() {
                        Ok(()) | Err(keyring::Error::NoEntry) => (),
                        Err(_) => anyhow::bail!("Desbloqueie o cofre para remover as credenciais."),
                    }
                }
                for name in [PAIRED, LAST_SEEN] {
                    let cfg = config(name)?;
                    if cfg.exists() {
                        fs::remove_file(cfg)?;
                    }
                }
                *self = Self::default();
                self.view.stage = Stage::Choose;
                self.view.message = "Aparelho removido deste PC.".into();
                Ok(())
            }
            Action::Refresh if self.view.stage == Stage::Auth => {
                let d = self.view.dev.clone().context("Escolha um aparelho.")?;
                self.select(d)
            }
            Action::Refresh => self.refresh(),
            Action::Change(cmd) => self.change(cmd),
        }
    }

    fn open(&mut self) -> Result<()> {
        let d = self.view.dev.as_ref().context("Escolha um aparelho.")?;
        let session = Session::connect(d, self.keys.as_ref())?;
        self.initialize(session)
    }
    fn initialize(&mut self, mut s: Session) -> Result<()> {
        self.view.stage = Stage::Offline;
        self.last_extra = None;
        self.view.caps = Caps::default();
        // A state response establishes a working connection independently of optional queries.
        let mut state = read_state(&mut s)?;
        if let Ok(bytes) = s.exchange(&ac::capabilities(false), 0xb5) {
            let mut c = Caps::default();
            if let Ok(more) = c.parse(&bytes) {
                if more && let Ok(bytes) = s.exchange(&ac::capabilities(true), 0xb5) {
                    let mut more = c.clone();
                    if more.parse(&bytes).is_ok() {
                        c = more;
                    }
                }
                self.view.caps = c;
            }
        }
        if state.swing & 12 != 0 {
            self.view.caps.swing = true
        }
        if state.turbo {
            self.view.caps.turbo = true
        }
        self.session = Some(s);
        self.connected = Some(Instant::now());
        self.read_extras(&mut state);
        self.confirm(state);
        let dev = self.view.dev.as_ref().unwrap();
        if save(PAIRED, dev).is_err() || save(LAST_SEEN, dev).is_err() {
            self.view.message = "Conectado. Não foi possível salvar o endereço no PC.".into();
        }
        Ok(())
    }
    fn confirm(&mut self, s: State) {
        self.view.state = Some(s);
        self.view.last = now();
        self.view.stage = Stage::Online;
    }
    fn read_extras(&mut self, state: &mut State) {
        let session = self.session.as_mut().unwrap();
        if let Some(q) = ac::properties(&self.view.caps)
            && let Ok(props) = session.exchange(&q, 0xb1)
        {
            state.parse_props(&props)
        }
        if self.last_extra.is_none_or(|t| t.elapsed().as_secs() >= 25) {
            state.energy = session
                .exchange(&ac::group(4), 0xc1)
                .ok()
                .and_then(|d| Energy::decode(&d, self.view.caps.format));
            if self.view.caps.humidity
                && let Ok(d) = session.exchange(&ac::group(5), 0xc1)
            {
                state.humidity = d.get(4).copied().filter(|v| (1..=100).contains(v));
            }
            self.last_extra = Some(Instant::now());
        } else if let Some(prev) = &self.view.state {
            state.energy = prev.energy;
            state.humidity = prev.humidity;
        }
    }
    fn refresh(&mut self) -> Result<()> {
        self.view.message.clear();
        if self.session.is_none() {
            let Some(d) = self.view.dev.clone() else {
                return self.search(None, true);
            };
            if d.v3 && self.keys.is_none() {
                return self.select(d);
            }
            // DHCP may change the address. Never switch devices on reconnection.
            let found = lan::find(None, Some(d.ip))?;
            let dev = preferred(&found, Some(&d), true)
                .context("A unidade não respondeu. Aguardando a reconexão na rede local.")?;
            self.view.dev = Some(dev.clone());
            return self.open();
        }
        if self.connected.is_some_and(|t| t.elapsed().as_secs() > 3600) {
            self.session = None;
            return self.open();
        }
        let mut state = read_state(self.session.as_mut().unwrap())?;
        self.read_extras(&mut state);
        self.confirm(state);
        Ok(())
    }
    fn change(&mut self, cmd: Set) -> Result<()> {
        ensure!(self.view.online(), "Sem conexão. Comando descartado.");
        // Read before writing: the remote may have changed a different setting.
        let socket = self.session.as_mut().context("A conexão foi encerrada.")?;
        let mut fresh = read_state(socket)?;
        if let Some(query) = ac::properties(&self.view.caps)
            && let Ok(props) = socket.exchange(&query, 0xb1)
        {
            fresh.parse_props(&props)
        }
        if !fresh.matches(cmd) {
            if !fresh.allows(cmd, &self.view.caps) {
                self.read_extras(&mut fresh);
                self.confirm(fresh);
                self.view.message = "O modo mudou. Confira os controles disponíveis.".into();
                return Ok(());
            }
            let (q, expected) = fresh.request(cmd, &self.view.caps)?;
            // Never replay a write after a timeout. This is important for the display toggle.
            let _ack = socket.exchange(&q, expected);
            std::thread::sleep(Duration::from_millis(350));
            fresh = read_state(socket)?;
        }
        self.read_extras(&mut fresh);
        if !fresh.matches(cmd) {
            self.view.message =
                "O aparelho não confirmou o ajuste. Exibindo a leitura atual.".into();
        }
        self.confirm(fresh);
        Ok(())
    }
}
fn preferred<'a>(
    found: &'a [Device],
    previous: Option<&Device>,
    automatic: bool,
) -> Option<&'a Device> {
    match previous {
        Some(d) if automatic || found.len() == 1 => found.iter().find(|other| d.same_unit(other)),
        None if found.len() == 1 => found.first(),
        _ => None,
    }
}
fn read_state(s: &mut Session) -> Result<State> {
    let d = s
        .exchange(&ac::query(), 0xc0)
        .context("Sem resposta do ar. Tentando reconectar pela rede local.")?;
    State::parse(&d)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn appliance(id: u64, host: u8) -> Device {
        Device {
            ip: Ipv4Addr::new(192, 168, 5, host),
            id,
            port: 6444,
            v3: true,
            name: "net_ac_TEST".into(),
        }
    }
    #[test]
    fn same_device_moves_to_a_new_ip_without_selecting_the_new_occupant() {
        let previous = appliance(42, 10);
        let found = [appliance(21, 10), appliance(42, 13)];
        assert_eq!(preferred(&found, Some(&previous), true), Some(&found[1]));
        assert!(preferred(&found[..1], Some(&previous), true).is_none());
        assert!(preferred(&found, Some(&previous), false).is_none());
        assert!(preferred(&found, None, true).is_none());
        assert_eq!(preferred(&found[..1], None, true), Some(&found[0]));
        let mut other_version = previous.clone();
        other_version.v3 = false;
        assert!(preferred(&[other_version], Some(&previous), true).is_none());
    }
    #[test]
    fn a_previous_address_alone_is_not_a_pairing() {
        let bytes = br#"{"ip":"192.168.5.10"}"#;
        assert_eq!(parse_hint(bytes), Some(appliance(42, 10).ip));
        assert!(serde_json::from_slice::<Device>(bytes).is_err());
        assert!(parse_hint(br#"{"ip":"8.8.8.8"}"#).is_none());
        assert!(parse_hint(br#"{}"#).is_none());
    }
    #[test]
    fn repeat_only_unsuccessful_discovery_not_login_or_forget() {
        let mut v = View {
            stage: Stage::Choose,
            retry_search: true,
            ..View::default()
        };
        assert_eq!(v.next_poll(), Some(Duration::from_secs(12)));
        v.retry_search = false;
        assert_eq!(v.next_poll(), None);
        v.stage = Stage::Auth;
        assert_eq!(v.next_poll(), None);
        v.stage = Stage::Offline;
        assert!(v.next_poll().is_some());
        v.demo = true;
        assert_eq!(v.next_poll(), None);
    }
    #[test]
    fn disconnected_worker_discards_controls() {
        let mut w = Worker::default();
        w.view.state = Some(State::demo());
        w.view.stage = Stage::Offline;
        assert!(w.handle(Action::Change(Set::Power(false))).is_err());
        assert!(w.view.state.as_ref().unwrap().on);
        assert!(w.session.is_none());
    }
    #[test]
    fn demo_shares_one_state_without_network_or_keyring() {
        let (tx, rx) = spawn(true);
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(first.view.demo && first.view.online());
        tx.send(Action::Change(Set::Temperature(24))).unwrap();
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(r.reply);
        assert_eq!(r.view.state.unwrap().temp, 24);
        tx.send(Action::Change(Set::Power(false))).unwrap();
        let off = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(!off.view.state.unwrap().on);
        assert!(off.view.dev.is_none());
    }
}
