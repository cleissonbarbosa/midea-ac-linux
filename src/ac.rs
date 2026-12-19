//! AC (0xAC) commands. See the wire format in msmart-ng/device/AC, MIT.
use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicU8, Ordering};

pub const AUTO: u8 = 1;
pub const COOL: u8 = 2;
pub const DRY: u8 = 3;
pub const FAN: u8 = 5;
pub const MODES: &[(u8, &str)] = &[
    (COOL, "Frio"),
    (AUTO, "Automático"),
    (DRY, "Desumidificar"),
    (FAN, "Ventilar"),
];
pub const SPEEDS: &[(u8, &str)] = &[
    (102, "Automática"),
    (20, "Silenciosa"),
    (40, "Baixa"),
    (60, "Média"),
    (80, "Alta"),
    (100, "Máxima"),
];
const IECO: u16 = 0xe3;
const SOUND: u16 = 0x22c;

fn crc(data: &[u8]) -> u8 {
    let mut crc = 0;
    for b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0x8c } else { 0 };
        }
    }
    crc
}
fn sum(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |s, n| s.wrapping_sub(*n))
}

pub fn read_frame(f: &[u8]) -> Result<&[u8]> {
    ensure!(
        f.len() >= 13
            && f[0] == 0xaa
            && f[2] == 0xac
            && f[1] as usize + 1 == f.len()
            && sum(&f[1..]) == 0,
        "Quadro do aparelho inválido."
    );
    let data = &f[10..f.len() - 2];
    let check = f[f.len() - 2];
    // Some firmware returns non-standard CRCs on property replies. Frame checksum and LAN integrity still apply.
    ensure!(
        matches!(data[0], 0xb0 | 0xb1) || crc(data) == check || sum(data) == check,
        "Dados do aparelho corrompidos."
    );
    Ok(data)
}
fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    static SEQ: AtomicU8 = AtomicU8::new(1);
    encode(kind, body, SEQ.fetch_add(1, Ordering::Relaxed))
}
fn encode(kind: u8, body: &[u8], seq: u8) -> Vec<u8> {
    let mut f = vec![0xaa, (body.len() + 12) as u8, 0xac, 0, 0, 0, 0, 0, 0, kind];
    f.extend_from_slice(body);
    f.push(seq);
    f.push(crc(&f[10..]));
    f.push(sum(&f[1..]));
    f
}

fn state_query() -> [u8; 21] {
    let mut d = [0; 21];
    d[..8].copy_from_slice(&[0x41, 0x81, 0, 0xff, 3, 0xff, 0, 2]);
    d[20] = 3;
    d
}
pub fn query() -> Vec<u8> {
    frame(3, &state_query())
}
pub fn capabilities(extra: bool) -> Vec<u8> {
    frame(
        3,
        if extra {
            &[0xb5, 1, 1, 1]
        } else {
            &[0xb5, 1, 0]
        },
    )
}
pub fn group(g: u8) -> Vec<u8> {
    let mut d = [0; 20];
    d[..4].copy_from_slice(&[0x41, 0x21, 1, 0x40 | g]);
    frame(3, &d)
}
pub fn properties(caps: &Caps) -> Option<Vec<u8>> {
    let mut d = vec![0xb1, 0];
    for (enabled, id) in [
        (caps.ai.is_some(), IECO),
        (caps.sound, SOUND),
        (caps.angle, 9),
    ] {
        if enabled {
            d[1] += 1;
            d.extend(id.to_le_bytes())
        }
    }
    (d[1] > 0).then(|| frame(3, &d))
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Format {
    #[default]
    Auto,
    Bcd,
    Binary,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Caps {
    pub ai: Option<u8>,
    pub sound: bool,
    pub swing: bool,
    pub turbo: bool,
    pub led: bool,
    pub angle: bool,
    pub humidity: bool,
    pub format: Format,
    pub modes: Vec<u8>,
    pub speeds: Vec<u8>,
    pub cool_range: (u8, u8),
    pub auto_range: (u8, u8),
    pub fine: bool,
}
impl Default for Caps {
    fn default() -> Self {
        Self {
            ai: None,
            sound: false,
            swing: false,
            turbo: false,
            led: false,
            angle: false,
            humidity: false,
            format: Format::Auto,
            modes: vec![COOL, AUTO, DRY, FAN],
            speeds: vec![102, 40, 60, 80],
            cool_range: (16, 30),
            auto_range: (16, 30),
            fine: false,
        }
    }
}
impl Caps {
    pub fn parse(&mut self, p: &[u8]) -> Result<bool> {
        ensure!(p.len() >= 2 && p[0] == 0xb5, "Recursos não informados");
        let mut rest = &p[2..];
        for _ in 0..p[1] {
            ensure!(rest.len() >= 3, "Recursos incompletos");
            let id = u16::from_le_bytes([rest[0], rest[1]]);
            let size = rest[2] as usize;
            let data = rest.get(3..3 + size).context("Recurso truncado")?;
            rest = &rest[3 + size..];
            let Some(&v) = data.first() else { continue };
            match id {
                IECO => {
                    let end = data.get(1).copied().unwrap_or(0);
                    self.ai = if end == 8 {
                        Some(8)
                    } else if matches!(end, 1 | 2) {
                        Some(3)
                    } else if matches!(v, 1 | 3 | 8) {
                        Some(1)
                    } else {
                        None
                    };
                }
                SOUND => self.sound = v == 1,
                9 => self.angle = v == 1,
                0x0215 => self.swing = v <= 1,
                0x021a => self.turbo = v <= 1,
                0x0224 => self.led = matches!(v, 1 | 2 | 100),
                0x021f => self.humidity = matches!(v, 1..=3),
                0x0216 => {
                    self.format = match v {
                        2 | 3 => Format::Bcd,
                        4 | 5 => Format::Binary,
                        _ => Format::Auto,
                    }
                }
                0x0214 => {
                    self.modes = vec![COOL, FAN];
                    if matches!(v, 0 | 1 | 2 | 7 | 8 | 9 | 13 | 14) {
                        self.modes.push(AUTO)
                    }
                    if matches!(v, 0 | 1 | 5 | 6 | 9 | 11 | 13 | 14 | 15) {
                        self.modes.push(DRY)
                    }
                }
                0x0210 => {
                    self.fine = v == 1;
                    self.speeds = SPEEDS
                        .iter()
                        .filter_map(|&(n, _)| {
                            let ok = match n {
                                102 => matches!(v, 4 | 5 | 6 | 9),
                                20 => matches!(v, 6 | 9),
                                40 | 80 => matches!(v, 3..=7 | 9),
                                60 => matches!(v, 5..=7),
                                _ => false,
                            };
                            (self.fine || ok).then_some(n)
                        })
                        .collect();
                }
                0x0225 if data.len() >= 4 => {
                    let range = |lo: u8, hi: u8| {
                        let a = lo.div_ceil(2).max(16);
                        let b = (hi / 2).min(30);
                        if a <= b { (a, b) } else { (16, 30) }
                    };
                    self.cool_range = range(data[0], data[1]);
                    self.auto_range = range(data[2], data[3]);
                }
                _ => (),
            }
        }
        Ok(rest.len() >= 2 && rest[rest.len() - 2] != 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Energy {
    pub watts: f64,
    pub cycle: f64,
    pub total: f64,
    pub format: Format,
}
impl Energy {
    pub fn decode(p: &[u8], format: Format) -> Option<Self> {
        if p.len() < 19 || p[0] != 0xc1 || p[3] & 15 != 4 {
            return None;
        }
        let fields = [&p[4..8], &p[12..16], &p[16..19]];
        if fields.iter().any(|b| b.iter().all(|n| *n == 255))
            || fields.iter().all(|b| b.iter().all(|&v| v == 0))
        {
            return None;
        }
        let bcd = fields
            .iter()
            .all(|b| b.iter().all(|n| n >> 4 < 10 && n & 15 < 10));
        let fmt = match format {
            Format::Auto if bcd => Format::Bcd,
            Format::Auto => Format::Binary,
            other => other,
        };
        if fmt == Format::Bcd && !bcd {
            return None;
        }
        let number = |b: &[u8]| {
            b.iter().fold(0f64, |acc, &n| {
                if fmt == Format::Bcd {
                    acc * 100. + ((n >> 4) * 10 + (n & 15)) as f64
                } else {
                    acc * 256. + n as f64
                }
            })
        };
        let divisor = if fmt == Format::Bcd { 100. } else { 10. };
        let e = Self {
            watts: number(fields[2]) / 10.,
            cycle: number(fields[1]) / divisor,
            total: number(fields[0]) / divisor,
            format: fmt,
        };
        (e.watts <= 5000. && e.total < 1_000_000. && e.cycle <= e.total).then_some(e)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub on: bool,
    pub temp: u8,
    pub half: bool,
    pub mode: u8,
    pub speed: u8,
    pub swing: u8,
    pub turbo: bool,
    pub sleep: bool,
    pub led: bool,
    pub sound: Option<bool>,
    pub ai: Option<bool>,
    pub angle: Option<u8>,
    pub room: Option<f32>,
    pub outside: Option<f32>,
    pub humidity: Option<u8>,
    pub energy: Option<Energy>,
    pub filter: bool,
    pub error: u8,
    follow: bool,
    eco: bool,
    purifier: bool,
    fahrenheit: bool,
    target_humidity: u8,
}

fn temp(v: u8, d: u8, f: bool) -> Option<f32> {
    if v == 255 {
        return None;
    }
    let t = (v as f32 - 50.) / 2.;
    if d > 0 && d <= 9 && !f {
        Some(t.trunc() + if t < 0. { -1. } else { 1. } * d as f32 / 10.)
    } else {
        Some(t)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Power(bool),
    Temperature(u8),
    Mode(u8),
    Speed(u8),
    Swing(bool),
    Turbo(bool),
    Ai(bool),
    Sleep(bool),
    Led(bool),
    Sound(bool),
    Angle(u8),
}

impl State {
    pub fn parse(d: &[u8]) -> Result<Self> {
        ensure!(d.len() >= 17 && d[0] == 0xc0, "Estado do ar incompleto.");
        let alt = d[13] & 31;
        let fahrenheit = d[10] & 4 != 0;
        let t = if alt != 0 { alt + 12 } else { (d[2] & 15) + 16 };
        Ok(Self {
            on: d[1] & 1 != 0,
            temp: t,
            half: d[2] & 16 != 0,
            mode: d[2] >> 5,
            speed: d[3] & 127,
            swing: d[7] & 15,
            turbo: (d[8] & 32 != 0) || (d[10] & 2 != 0),
            follow: d[8] & 128 != 0,
            eco: d[9] & 16 != 0,
            purifier: d[9] & 32 != 0,
            sleep: d[10] & 1 != 0,
            fahrenheit,
            led: d[14] != 0x70,
            filter: d[13] & 32 != 0,
            error: d[16],
            room: temp(d[11], d[15] & 15, fahrenheit),
            outside: temp(d[12], d[15] >> 4, fahrenheit),
            target_humidity: d.get(19).copied().unwrap_or(40) & 127,
            ..Self::default()
        })
    }
    pub fn parse_props(&mut self, p: &[u8]) {
        if p.len() < 2 || !matches!(p[0], 0xb0 | 0xb1) {
            return;
        }
        let mut rem = &p[2..];
        for _ in 0..p[1] {
            if rem.len() < 4 {
                return;
            }
            let (a, b, res, n) = (rem[0], rem[1], rem[2], rem[3] as usize);
            let Some(val) = rem.get(4..4 + n) else { return };
            rem = &rem[4 + n..];
            if n == 0 || res & 16 != 0 {
                continue;
            }
            match u16::from_le_bytes([a, b]) {
                IECO if n >= 2 => self.ai = Some(val[1] != 0),
                SOUND => self.sound = Some(val[0] != 0),
                9 => self.angle = Some(val[0]),
                _ => (),
            }
        }
    }
    pub fn range(&self, c: &Caps) -> (u8, u8) {
        if self.mode == AUTO {
            c.auto_range
        } else {
            c.cool_range
        }
    }
    pub fn matches(&self, change: Set) -> bool {
        match change {
            Set::Power(v) => self.on == v,
            Set::Temperature(v) => self.temp == v && !self.half,
            Set::Mode(v) => self.mode == v,
            Set::Speed(v) => self.speed == v,
            Set::Swing(v) => (self.swing & 12 != 0) == v,
            Set::Turbo(v) => self.turbo == v,
            Set::Sleep(v) => self.sleep == v,
            Set::Led(v) => self.led == v,
            Set::Ai(v) => self.ai == Some(v),
            Set::Sound(v) => self.sound == Some(v),
            Set::Angle(v) => self.angle == Some(v),
        }
    }
    pub fn allows(&self, cmd: Set, c: &Caps) -> bool {
        if matches!(cmd, Set::Power(_)) {
            return true;
        }
        if !self.on {
            return false;
        }
        let (lo, hi) = self.range(c);
        match cmd {
            Set::Temperature(v) => self.mode != FAN && (lo..=hi).contains(&v),
            Set::Mode(v) => c.modes.contains(&v),
            Set::Speed(v) => {
                matches!(self.mode, FAN | COOL)
                    && !self.turbo
                    && self.ai != Some(true)
                    && (c.speeds.contains(&v) || c.fine && (1..=100).contains(&v))
            }
            Set::Swing(_) => c.swing,
            Set::Turbo(_) => c.turbo && self.mode == COOL,
            Set::Ai(_) => self.mode == COOL && c.ai.is_some() && self.ai.is_some(),
            Set::Sleep(_) => matches!(self.mode, AUTO | COOL),
            Set::Led(_) => c.led,
            Set::Sound(_) => c.sound && self.sound.is_some(),
            Set::Angle(v) => {
                c.angle
                    && self.angle.is_some()
                    && matches!(v, 1 | 25 | 50 | 75 | 100)
                    && (self.mode != COOL || v <= 50)
            }
            Set::Power(_) => true,
        }
    }

    pub fn changed(&self, cmd: Set, c: &Caps) -> Result<Self> {
        ensure!(self.allows(cmd, c), "Função indisponível no modo atual.");
        let mut s = self.clone();
        match cmd {
            Set::Power(b) => s.on = b,
            Set::Temperature(n) => {
                s.temp = n;
                s.half = false;
            }
            Set::Mode(n) => {
                s.mode = n;
                if n != COOL {
                    s.turbo = false;
                    s.ai = s.ai.map(|_| false);
                }
                if matches!(n, AUTO | DRY) {
                    s.speed = 102;
                }
                if matches!(n, FAN | DRY) {
                    s.sleep = false;
                }
                let (lo, hi) = s.range(c);
                s.temp = s.temp.clamp(lo, hi);
            }
            Set::Speed(n) => s.speed = n,
            Set::Swing(v) => s.swing = (s.swing & 3) | if v { 12 } else { 0 },
            Set::Turbo(v) => {
                s.turbo = v;
                if v {
                    s.ai = s.ai.map(|_| false);
                    s.sleep = false;
                }
            }
            Set::Sleep(v) => {
                s.sleep = v;
                if v {
                    s.turbo = false;
                }
            }
            Set::Led(v) => s.led = v,
            Set::Sound(v) => s.sound = Some(v),
            Set::Ai(v) => {
                s.ai = Some(v);
                if v {
                    s.turbo = false;
                    s.speed = 102;
                }
            }
            Set::Angle(v) => {
                s.angle = Some(v);
                s.swing &= 3;
            }
        }
        Ok(s)
    }
    pub fn request(&self, cmd: Set, c: &Caps) -> Result<(Vec<u8>, u8)> {
        let s = self.changed(cmd, c)?;
        let beep = s.sound.unwrap_or(true) as u8;
        let prop = |id: u16, val: &[u8]| {
            let mut b = vec![0xb0, 2];
            b.extend(id.to_le_bytes());
            b.push(val.len() as u8);
            b.extend(val);
            b.extend([0x1a, 0, 1, beep]);
            (frame(2, &b), 0xb0)
        };
        match cmd {
            Set::Ai(v) => {
                let mut d = [0; 13];
                d[1] = c.ai.context("AI Ecomaster indisponível.")?;
                d[2] = v as u8;
                return Ok(prop(IECO, &d));
            }
            Set::Angle(v) => return Ok(prop(9, &[v])),
            Set::Sound(v) => return Ok(prop(SOUND, &[v as u8])),
            Set::Led(_) => {
                let mut d = [0; 21];
                d[..7].copy_from_slice(&[0x41, 2 | beep << 6, 0, 255, 2, 0, 2]);
                return Ok((frame(3, &d), 0xc0));
            }
            _ => (),
        }
        if !matches!(s.mode, AUTO | COOL | FAN | DRY) || !(16..=30).contains(&s.temp) {
            bail!("O aparelho informou um modo ou uma temperatura incompatível. Atualize os dados.")
        }
        let mut d = [0; 24];
        d[0] = 0x40;
        d[1] = 2 | beep << 6 | s.on as u8;
        d[2] = (s.mode << 5) | ((s.half as u8) << 4) | (s.temp - 16);
        d[3] = s.speed;
        d[4] = 127;
        d[5] = 127;
        d[7] = 0x30 | s.swing;
        d[8] = (s.follow as u8) << 7 | (s.turbo as u8) << 5;
        d[9] = (s.eco as u8) << 7 | (s.purifier as u8) << 5;
        d[10] = s.sleep as u8 | (s.turbo as u8) << 1 | (s.fahrenheit as u8) << 2;
        if s.temp == 16 {
            d[18] = 4;
        }
        d[19] = s.target_humidity;
        Ok((frame(2, &d), 0xc0))
    }

    pub fn demo() -> Self {
        Self {
            on: true,
            temp: 23,
            mode: COOL,
            speed: 102,
            led: true,
            ai: Some(false),
            sound: Some(true),
            angle: Some(25),
            room: Some(25.4),
            outside: Some(31.0),
            humidity: Some(57),
            energy: Some(Energy {
                watts: 482.,
                cycle: 1.27,
                total: 128.45,
                format: Format::Bcd,
            }),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn payload(hex_str: &str) -> Vec<u8> {
        read_frame(&hex::decode(hex_str).unwrap()).unwrap().to_vec()
    }
    #[test]
    fn query_matches_product_protocol() {
        let q = encode(3, &state_query(), 0x11);
        assert_eq!(
            hex::encode(&q[10..q.len() - 1]),
            "418100ff03ff00020000000000000000000000000311f4"
        );
        assert_eq!(q[1] as usize + 1, q.len());
        assert_eq!(sum(&q[1..]), 0);
    }
    #[test]
    fn capabilities_for_ecomaster() {
        let p = payload(
            "aa52ac00000000000803b50f120201001402010015020101160201041a02010110020101250207203c203c203c002402010151000101e3000208086700010495000101980001017c000100cd0001000100bd47",
        );
        let mut c = Caps::default();
        c.parse(&p).unwrap();
        assert_eq!(c.ai, Some(8));
        assert!(c.swing && c.turbo && c.led && c.fine);
        assert_eq!(c.format, Format::Binary);
        assert_eq!(c.cool_range, (16, 30));
        assert!(!c.modes.contains(&4));
        let s = State::demo();
        let (bytes, ack) = s.request(Set::Ai(true), &c).unwrap();
        assert_eq!(ack, 0xb0);
        assert_eq!(&bytes[10..18], &[0xb0, 2, 0xe3, 0, 13, 0, 8, 1]);
        assert_eq!(&bytes[28..32], &[0x1a, 0, 1, 1]);
        assert!(read_frame(&bytes).is_ok());
    }
    #[test]
    fn supported_modes_and_conflicts() {
        let c = Caps {
            turbo: true,
            ai: Some(8),
            ..Default::default()
        };
        let s = State::demo();
        let ai = s
            .changed(Set::Speed(60), &c)
            .unwrap()
            .changed(Set::Turbo(true), &c)
            .unwrap()
            .changed(Set::Ai(true), &c)
            .unwrap();
        assert_eq!(ai.ai, Some(true));
        assert!(!ai.turbo);
        assert_eq!(ai.speed, 102);
        assert_eq!(ai.temp, s.temp);
        let dry = s.changed(Set::Mode(DRY), &c).unwrap();
        assert!(!dry.allows(Set::Speed(80), &c));
        assert!(!dry.allows(Set::Sleep(true), &c));
        assert!(
            s.changed(Set::Mode(FAN), &c)
                .unwrap()
                .request(Set::Temperature(22), &c)
                .is_err()
        );
        assert!(s.request(Set::Mode(4), &c).is_err());
        assert!(s.request(Set::Temperature(15), &c).is_err());
        assert!(s.request(Set::Temperature(31), &c).is_err());
        assert!(s.request(Set::Ai(true), &Caps::default()).is_err());
        assert!(
            s.changed(Set::Power(false), &c)
                .unwrap()
                .request(Set::Speed(60), &c)
                .is_err()
        );
    }
    #[test]
    fn control_preserves_other_state() {
        let mut s = State::demo();
        s.swing = 12;
        s.speed = 40;
        s.sleep = true;
        s.sound = Some(false);
        let c = Caps::default();
        let (q, _) = s.request(Set::Temperature(16), &c).unwrap();
        let d = read_frame(&q).unwrap();
        assert_eq!(&d[..8], &[0x40, 0x03, 0x40, 40, 127, 127, 0, 0x3c]);
        assert_eq!(d[10], 1);
        assert_eq!(d[18], 4);
        assert_eq!(s.temp, 23);
    }
    #[test]
    fn parses_sensor_values_and_missing_sensor() {
        let s = State::parse(&payload(
            "aa22ac00000000000303c0014566000000300010045eff00000000000000000069fdb9",
        ))
        .unwrap();
        assert_eq!(s.room, Some(22.0));
        assert_eq!(s.outside, None);
        let s =
            State::parse(&hex::decode("c00191667f7f003c00000060560400440000000000000049").unwrap())
                .unwrap();
        assert_eq!(s.temp, 16);
        assert!(s.half);
        assert_eq!(s.room, Some(23.4));
        assert_eq!(s.outside, Some(18.4));
    }
    #[test]
    fn decodes_power_and_energy_without_faking_missing_values() {
        let binary =
            payload("aa22ac00000000000803c1210144000005e00000000000000006000aeb000000487a5e");
        let e = Energy::decode(&binary, Format::Binary).unwrap();
        assert_eq!((e.watts, e.cycle, e.total), (279.5, 0.6, 150.4));
        let bcd = payload("aa1fac00000000000303c121014400067920000000000000000000000000aabf");
        assert_eq!(Energy::decode(&bcd, Format::Bcd).unwrap().total, 679.2);
        let absent = payload("aa20ac00000000000303c1210144000000000000000000000000000000000843bc");
        assert_eq!(Energy::decode(&absent, Format::Auto), None);
    }
    #[test]
    fn skips_failed_property_replies_and_truncated_frames() {
        let mut s = State::default();
        s.parse_props(&[0xb1, 2, 0xe3, 0, 0, 2, 8, 1, 0x2c, 2, 0x10, 1, 1]);
        assert_eq!(s.ai, Some(true));
        assert_eq!(s.sound, None);
        let mut f = query();
        for n in 0..f.len() {
            assert!(read_frame(&f[..n]).is_err());
        }
        f[14] ^= 0x1;
        assert!(read_frame(&f).is_err());
        assert!(Caps::default().parse(&[0xb5, 2, 0xe3, 0, 20]).is_err());
    }
}
