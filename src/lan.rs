//! Midea LAN V2/V3. Wire format based on msmart-ng
//! 2026.11.1 (MIT, see LICENSE-msmart-ng.md). No cloud requests in this module.
use anyhow::{Context, Result, bail, ensure};
use openssl::{
    hash::{MessageDigest, hash},
    memcmp,
    rand::rand_bytes,
    sha::sha256,
    symm::{self, Cipher, Crypter, Mode},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpStream, UdpSocket},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Device {
    pub ip: Ipv4Addr,
    pub port: u16,
    pub id: u64,
    pub name: String,
    pub v3: bool,
}

impl Device {
    pub fn same_unit(&self, other: &Self) -> bool {
        self.id == other.id && self.v3 == other.v3
    }

    pub fn valid(&self) -> bool {
        local(self.ip) && self.port == 6444 && self.id > 0 && self.id < (1 << 48)
    }
    pub fn version(&self) -> &'static str {
        if self.v3 { "V3" } else { "V2" }
    }
}

pub fn local(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local()
}

pub struct Keys {
    pub token: Zeroizing<Vec<u8>>,
    pub key: Zeroizing<Vec<u8>>,
}
impl Keys {
    pub fn parse(token: &str, key: &str) -> Result<Self> {
        let token = Zeroizing::new(hex::decode(token.trim()).context("Token inválido.")?);
        let key = Zeroizing::new(hex::decode(key.trim()).context("Chave inválida.")?);
        ensure!(
            matches!(token.len(), 16 | 32 | 48 | 64 | 80) && key.len() == 32,
            "Confira o tamanho do token e da chave."
        );
        Ok(Self { token, key })
    }
}

// Fixed protocol constants, not account or device credentials.
const DISCOVERY: &[u8; 72] = b"\x5a\x5a\x01\x11\x48\x00\x92\x00\
    \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\
    \x7f\x75\xbd\x6b\x3e\x4f\x8b\x76\x2e\x84\x9c\x6e\x57\x8d\x65\x90\
    \x03\x6e\x9d\x43\x42\xa5\x0f\x1f\x56\x9e\xb8\xec\x91\x8e\x92\xe5";
const LAN_MAGIC: &[u8] = b"xhdiwjnchekd4d512chdjx5d8e4c394D2D7S";
const TIMEOUT: Duration = Duration::from_millis(2600);

pub fn discover(target: Option<Ipv4Addr>) -> Result<Vec<Device>> {
    find(target, None)
}

// A limited broadcast can go down a VPN or a bridge instead of the physical
// network. Include each active LAN's broadcast, without walking address ranges.
fn broadcasts() -> Vec<Ipv4Addr> {
    use nix::{ifaddrs::getifaddrs, net::if_::InterfaceFlags as Flags};
    let mut hosts = vec![Ipv4Addr::BROADCAST];
    if let Ok(addrs) = getifaddrs() {
        for a in addrs {
            if !a
                .flags
                .contains(Flags::IFF_UP | Flags::IFF_RUNNING | Flags::IFF_BROADCAST)
                || a.flags
                    .intersects(Flags::IFF_LOOPBACK | Flags::IFF_POINTOPOINT)
            {
                continue;
            }
            if let Some(b) = a.broadcast.as_ref().and_then(|b| b.as_sockaddr_in())
                && local(b.ip())
                && !hosts.contains(&b.ip())
            {
                hosts.push(b.ip());
            }
        }
    }
    hosts
}

fn destinations(target: Option<Ipv4Addr>, hint: Option<Ipv4Addr>) -> Vec<Ipv4Addr> {
    if let Some(target) = target {
        return vec![target];
    }
    let mut hosts = broadcasts();
    if let Some(ip) = hint.filter(|&ip| local(ip))
        && !hosts.contains(&ip)
    {
        hosts.insert(0, ip);
    }
    hosts
}

pub fn find(target: Option<Ipv4Addr>, hint: Option<Ipv4Addr>) -> Result<Vec<Device>> {
    ensure!(target.is_none_or(local), "Informe um IPv4 da rede local.");
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .context("Não foi possível abrir a busca local.")?;
    sock.set_broadcast(target.is_none())?;
    sock.set_read_timeout(Some(Duration::from_millis(100)))?;
    let mut devices = Vec::new();
    let mut data = [0u8; 2048];
    let hosts = destinations(target, hint);
    for (attempt, wait) in [550, 950, 1600].into_iter().enumerate() {
        let mut sent = false;
        for &host in &hosts {
            for port in [6445, 20086] {
                // A single offline interface must not stop the other attempts.
                sent |= sock.send_to(DISCOVERY, (host, port)).is_ok();
            }
        }
        ensure!(sent, "Rede local indisponível. A busca será repetida.");
        let end = Instant::now() + Duration::from_millis(wait);
        while Instant::now() < end {
            match sock.recv_from(&mut data) {
                Ok((n, std::net::SocketAddr::V4(addr)))
                    if target.is_none_or(|t| t == *addr.ip()) =>
                {
                    if let Ok(dev) = identify(*addr.ip(), &data[..n])
                        && !devices.iter().any(|d: &Device| d.id == dev.id)
                    {
                        devices.push(dev);
                        if target.is_some() {
                            return Ok(devices);
                        }
                    }
                }
                Ok(_) => (),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => return Err(e.into()),
            }
        }
        if !devices.is_empty() && attempt >= 1 {
            break;
        }
    }
    devices.sort_by_key(|d| d.id);
    Ok(devices)
}

fn identify(ip: Ipv4Addr, bytes: &[u8]) -> Result<Device> {
    ensure!(bytes.len() >= 72 && local(ip), "Resposta de busca inválida");
    let v3 = bytes.starts_with(&[0x83, 0x70]);
    let p = if v3 {
        &bytes[8..bytes.len() - 16]
    } else {
        bytes
    };
    ensure!(
        p.len() >= 72 && p.starts_with(&[0x5a, 0x5a]),
        "Resposta desconhecida"
    );
    let mut id = [0; 8];
    id[..6].copy_from_slice(&p[20..26]);
    let d = decrypt_inner(&p[40..p.len() - 16])?;
    ensure!(
        d.len() >= 41 && d.len() >= 41 + d[40] as usize,
        "Resposta incompleta"
    );
    let name = std::str::from_utf8(&d[41..41 + d[40] as usize])?;
    ensure!(
        name.split('_')
            .nth(1)
            .is_some_and(|s| s.eq_ignore_ascii_case("ac")),
        "O aparelho não é um ar-condicionado."
    );
    let dev = Device {
        ip,
        port: u16::from_le_bytes([d[4], d[5]]),
        id: u64::from_le_bytes(id),
        name: name.chars().filter(|c| !c.is_control()).take(32).collect(),
        v3,
    };
    ensure!(dev.valid(), "Endereço Midea inválido.");
    Ok(dev)
}

fn inner_key() -> Result<openssl::hash::DigestBytes> {
    Ok(hash(MessageDigest::md5(), LAN_MAGIC)?)
}
fn decrypt_inner(d: &[u8]) -> Result<Vec<u8>> {
    Ok(symm::decrypt(
        Cipher::aes_128_ecb(),
        &inner_key()?,
        None,
        d,
    )?)
}
fn signature(d: &[u8]) -> Result<openssl::hash::DigestBytes> {
    Ok(hash(MessageDigest::md5(), &[d, LAN_MAGIC].concat())?)
}

fn v2_encode(id: u64, frame: &[u8]) -> Result<Vec<u8>> {
    let body = symm::encrypt(Cipher::aes_128_ecb(), &inner_key()?, None, frame)?;
    let len = (56 + body.len()) as u16;
    let mut p = vec![0; 40];
    p[..4].copy_from_slice(&[0x5a, 0x5a, 1, 0x11]);
    p[4..6].copy_from_slice(&len.to_le_bytes());
    p[6] = 0x20;
    let t = gtk::glib::DateTime::now_utc()?;
    p[12..20].copy_from_slice(&[
        (t.microsecond() / 10_000) as u8,
        t.second() as u8,
        t.minute() as u8,
        t.hour() as u8,
        t.day_of_month() as u8,
        t.month() as u8,
        (t.year() % 100) as u8,
        (t.year() / 100) as u8,
    ]);
    p[20..28].copy_from_slice(&id.to_le_bytes());
    p.extend(body);
    let sum = signature(&p)?;
    p.extend_from_slice(&sum);
    Ok(p)
}

fn v2_decode(id: u64, p: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        p.len() >= 72
            && p.starts_with(&[0x5a, 0x5a])
            && u16::from_le_bytes([p[4], p[5]]) as usize == p.len(),
        "Pacote V2 inválido."
    );
    ensure!(
        p[20..26] == id.to_le_bytes()[..6],
        "Resposta de outra unidade."
    );
    let split = p.len() - 16;
    ensure!(
        memcmp::eq(&signature(&p[..split])?, &p[split..]),
        "Resposta V2 corrompida."
    );
    decrypt_inner(&p[40..split])
}

fn cbc(mode: Mode, key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        key.len() == 32 && data.len().is_multiple_of(16),
        "Tamanho V3 inválido."
    );
    let mut c = Crypter::new(Cipher::aes_256_cbc(), mode, key, Some(&[0; 16]))?;
    c.pad(false);
    let mut out = vec![0; data.len() + 16];
    let n = c.update(data, &mut out)?;
    let last = c.finalize(&mut out[n..])?;
    out.truncate(n + last);
    Ok(out)
}

fn v3_header(n: usize, kind: u8) -> [u8; 6] {
    let [hi, lo] = (n as u16).to_be_bytes();
    [0x83, 0x70, hi, lo, 0x20, kind]
}
fn wrap(key: &[u8], seq: u16, inner: &[u8], kind: u8) -> Result<Vec<u8>> {
    let pad = (16 - (inner.len() + 2) % 16) % 16;
    let head = v3_header(inner.len() + pad + 32, ((pad as u8) << 4) | kind);
    let mut body = seq.to_be_bytes().to_vec();
    body.extend_from_slice(inner);
    let len = body.len();
    body.resize(len + pad, 0);
    rand_bytes(&mut body[len..])?;
    let mac = sha256(&[head.as_slice(), body.as_slice()].concat());
    Ok([head.as_slice(), &cbc(Mode::Encrypt, key, &body)?, &mac].concat())
}
fn unwrap_packet(key: &[u8], p: &[u8]) -> Result<Vec<u8>> {
    ensure!(p.len() >= 54 && p[5] & 15 == 3, "Resposta V3 inesperada.");
    let split = p.len() - 32;
    let d = cbc(Mode::Decrypt, key, &p[6..split])?;
    let mac = sha256(&[&p[..6], &d].concat());
    ensure!(memcmp::eq(&mac, &p[split..]), "Resposta V3 corrompida.");
    let pad = (p[5] >> 4) as usize;
    ensure!(d.len() >= pad + 2, "Resposta V3 incompleta.");
    Ok(d[2..d.len() - pad].to_vec())
}

fn packet(stream: &mut impl Read, v3: bool) -> Result<Vec<u8>> {
    let mut b = vec![0; 6];
    stream.read_exact(&mut b)?;
    let n = if v3 {
        ensure!(
            b.starts_with(&[0x83, 0x70]) && b[4] == 0x20,
            "Resposta V3 inválida."
        );
        u16::from_be_bytes([b[2], b[3]]) as usize + 8
    } else {
        ensure!(b.starts_with(&[0x5a, 0x5a]), "Resposta V2 inválida.");
        u16::from_le_bytes([b[4], b[5]]) as usize
    };
    ensure!((8..=8192).contains(&n), "Tamanho de resposta inválido.");
    b.resize(n, 0);
    stream.read_exact(&mut b[6..])?;
    Ok(b)
}

pub struct Session<S = TcpStream> {
    socket: S,
    id: u64,
    session_key: Option<Zeroizing<Vec<u8>>>,
    seq: u16,
}
impl Session {
    pub fn connect(d: &Device, keys: Option<&Keys>) -> Result<Self> {
        ensure!(d.valid(), "Endereço inválido.");
        let address = SocketAddrV4::new(d.ip, d.port);
        let socket = TcpStream::connect_timeout(&address.into(), TIMEOUT)
            .context("O ar não respondeu na rede local.")?;
        socket.set_write_timeout(Some(TIMEOUT))?;
        socket.set_read_timeout(Some(TIMEOUT))?;
        Self::establish(socket, d, keys)
    }
}
impl<S: Read + Write> Session<S> {
    fn establish(mut socket: S, d: &Device, keys: Option<&Keys>) -> Result<Self> {
        let session_key = if d.v3 {
            let keys = keys.context("Esta unidade precisa de uma chave.")?;
            let mut req = Zeroizing::new(v3_header(keys.token.len(), 0).to_vec());
            req.extend([0, 0]);
            req.extend_from_slice(&keys.token);
            socket.write_all(&req)?;
            let r = packet(&mut socket, true)?;
            ensure!(
                r.len() == 72 && r[5] & 15 == 1,
                "A unidade recusou a autenticação."
            );
            let mut s = Zeroizing::new(cbc(Mode::Decrypt, &keys.key, &r[8..40])?);
            ensure!(
                memcmp::eq(&sha256(&s), &r[40..]),
                "A chave não corresponde ao aparelho."
            );
            for (a, b) in s.iter_mut().zip(keys.key.iter()) {
                *a ^= b;
            }
            Some(s)
        } else {
            None
        };
        Ok(Self {
            socket,
            id: d.id,
            session_key,
            seq: 1,
        })
    }

    pub fn exchange(&mut self, frame: &[u8], response: u8) -> Result<Vec<u8>> {
        let mut p = v2_encode(self.id, frame)?;
        if let Some(k) = &self.session_key {
            p = wrap(k, self.seq, &p, 6)?;
            self.seq = (self.seq + 1) & 0xfff;
        }
        self.socket.write_all(&p)?;
        // Unsolicited reports and replies to a previous query are not acknowledgments.
        for _ in 0..5 {
            let mut p = packet(&mut self.socket, self.session_key.is_some())?;
            if let Some(k) = &self.session_key {
                p = unwrap_packet(k, &p)?;
            }
            let r = v2_decode(self.id, &p)?;
            if r.get(10) == Some(&response) && matches!(r.get(9), Some(2 | 3)) {
                let body = crate::ac::read_frame(&r)?;
                if response == 0xc1 && body.get(3).map(|v| v & 15) != Some(frame[13] & 15) {
                    continue;
                }
                return Ok(body.to_vec());
            }
        }
        bail!("O aparelho não confirmou o comando.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ac;
    use std::io::Cursor;
    // Synthetic devices, see tests/fixtures/README.md.
    const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 42, 10);
    const V2: u64 = 0x22;
    const V3: u64 = 0x33;
    #[test]
    fn search_targets_are_local_and_direct_search_is_exclusive() {
        let another = Ipv4Addr::new(192, 168, 42, 11);
        assert_eq!(destinations(Some(IP), Some(another)), vec![IP]);
        let fallback = destinations(None, Some(another));
        assert_eq!(fallback.first(), Some(&another));
        assert!(fallback.contains(&Ipv4Addr::BROADCAST));
        assert!(
            destinations(None, Some(Ipv4Addr::LOCALHOST))
                .iter()
                .all(|ip| ip.is_broadcast() || local(*ip))
        );
    }
    const V3_TEST_KEY: [u8; 32] = [0x7b; 32];
    fn data(s: &str) -> Vec<u8> {
        hex::decode(s.trim()).unwrap()
    }
    #[test]
    fn reference_discovery() {
        let d = identify(IP, &data(include_str!("../tests/fixtures/discover2.hex"))).unwrap();
        assert_eq!(
            (d.id, d.v3, d.port, d.name.as_str()),
            (V2, false, 6444, "net_ac_TEST_V2")
        );
        let d = identify(IP, &data(include_str!("../tests/fixtures/discover3.hex"))).unwrap();
        assert_eq!(
            (d.id, d.v3, d.port, d.name.as_str()),
            (V3, true, 6444, "net_ac_TEST_V3")
        );
    }
    #[test]
    fn rejects_invalid_and_non_lan_addresses() {
        let fixture = data(include_str!("../tests/fixtures/discover3.hex"));
        assert!(identify(Ipv4Addr::new(8, 8, 8, 8), &fixture).is_err());
        for i in 0..fixture.len() {
            let _ = identify(IP, &fixture[..i]);
        }
        assert!(discover(Some(Ipv4Addr::LOCALHOST)).is_err());
        assert!(Keys::parse("bad", "00").is_err());
    }
    #[test]
    fn reference_v2_packet() {
        let mut p = data(include_str!("../tests/fixtures/answer2.hex"));
        let frame = v2_decode(V2, &p).unwrap();
        assert_eq!(
            hex::encode(&frame),
            "aa22ac00000000000303c0014566000000300010045cff2070000000000000008bed19"
        );
        assert_eq!(
            ac::State::parse(ac::read_frame(&frame).unwrap())
                .unwrap()
                .room,
            Some(21.0)
        );
        assert!(v2_decode(V3, &p).is_err());
        p[48] ^= 1;
        assert!(v2_decode(V2, &p).is_err());
    }
    #[test]
    fn reference_v3_packet() {
        let key = V3_TEST_KEY;
        let mut p = data(include_str!("../tests/fixtures/answer3.hex"));
        let inner = unwrap_packet(&key, &p).unwrap();
        let frame = v2_decode(V3, &inner).unwrap();
        assert_eq!(
            hex::encode(&frame),
            "aa23ac00000000000303c00145660000003c0010045c6800000000000000000000018426"
        );
        assert_eq!(
            ac::State::parse(ac::read_frame(&frame).unwrap())
                .unwrap()
                .outside,
            Some(27.0)
        );
        p[26] ^= 1;
        assert!(unwrap_packet(&key, &p).is_err());
    }
    struct Replay {
        input: Cursor<Vec<u8>>,
        sent: Vec<u8>,
    }
    impl Read for Replay {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            let n = b.len().min(7);
            self.input.read(&mut b[..n])
        }
    }
    impl Write for Replay {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.sent.extend(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn v3_session_handles_fragmented_replies() {
        let dev = identify(IP, &data(include_str!("../tests/fixtures/discover3.hex"))).unwrap();
        let test_key = V3_TEST_KEY;
        let keys = Keys::parse(&"33".repeat(64), &"22".repeat(32)).unwrap();
        let plain: Vec<_> = test_key.iter().map(|b| b ^ 0x22).collect();
        let mut wire = v3_header(64, 1).to_vec();
        wire.extend([0, 0]);
        wire.extend(cbc(Mode::Encrypt, &keys.key, &plain).unwrap());
        wire.extend(sha256(&plain));
        wire.extend(data(include_str!("../tests/fixtures/answer3.hex")));
        let mut session = Session::establish(
            Replay {
                input: Cursor::new(wire),
                sent: vec![],
            },
            &dev,
            Some(&keys),
        )
        .unwrap();
        let response = session.exchange(&ac::query(), 0xc0).unwrap();
        let state = ac::State::parse(&response).unwrap();
        assert!(state.on);
        assert_eq!(state.temp, 21);
        assert_eq!(session.socket.sent[5], 0);
        assert_eq!(session.socket.sent[72 + 5] & 15, 6);
    }
    #[test]
    fn malformed_length_does_not_allocate_arbitrary_packets() {
        let mut c = Cursor::new(vec![0x83, 0x70, 0xff, 0xff, 0x20, 3]);
        assert!(packet(&mut c, true).is_err());
    }
}
