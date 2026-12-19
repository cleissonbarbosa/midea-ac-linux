//! Explicit, one-shot pairing with the account entered by the user.
//! The worker never calls this from discovery, reconnect or polling.
//! Request formats adapted from msmart-ng/cloud.py (MIT).
use crate::lan::Keys;
use anyhow::{Context, Result, bail, ensure};
use openssl::{
    hash::{MessageDigest, hash},
    pkey::PKey,
    rand::rand_bytes,
    sha::sha256,
    sign::Signer,
};
use serde_json::{Value, json};
use std::time::Duration;
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq)]
pub enum Service {
    SmartHome,
    NetHome,
    Manual,
}
pub struct Pairing {
    pub method: Service,
    pub login: Zeroizing<String>,
    pub secret: Zeroizing<String>,
}
// Public application protocol identifiers from msmart-ng 2026.11.1, cloud.py.
// These are common to all installations. No account or appliance key is bundled.
const SMART_APP: &str = "ac21b9f9cbfe4ca5a88562ef25e2b768";
const NET_APP: &str = "3742e9e5842d4ad59c2db887e12449f9";
const SMART_SIGNATURE: &[u8] = b"PROD_VnoClJI9aikS8dyy";
fn random(n: usize) -> Result<String> {
    let mut bytes = vec![0; n];
    rand_bytes(&mut bytes)?;
    Ok(hex::encode(bytes))
}

fn stamp() -> Result<String> {
    Ok(gtk::glib::DateTime::now_utc()?
        .format("%Y%m%d%H%M%S")?
        .to_string())
}
fn sha(s: &str) -> String {
    hex::encode(sha256(s.as_bytes()))
}
fn md5(s: &str) -> Result<String> {
    Ok(hex::encode(hash(MessageDigest::md5(), s.as_bytes())?))
}
fn udp_identifier(bytes: &[u8]) -> String {
    let h = sha256(bytes);
    hex::encode(std::array::from_fn::<_, 16, _>(|i| h[i] ^ h[i + 16]))
}
struct Client {
    agent: ureq::Agent,
    smart: bool,
    device: String,
    access: Zeroizing<String>,
}
impl Client {
    fn new(smart: bool) -> Result<Self> {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(12)))
            .build();
        Ok(Self {
            agent: config.into(),
            smart,
            device: random(8)?,
            access: Zeroizing::default(),
        })
    }
    fn body(&self, extra: Value) -> Result<Value> {
        let app = if self.smart { "1010" } else { "1017" };
        let mut d = json!({"appId":app,"src":app,"format":2,"clientType":1,
            "language":"en_US","deviceId":self.device,"stamp":stamp()?});
        if self.smart {
            d["reqId"] = json!(random(16)?);
        } else {
            d["sessionId"] = json!(self.access.as_str());
        }
        if let (Value::Object(dest), Value::Object(fields)) = (&mut d, extra) {
            dest.extend(fields)
        }
        Ok(d)
    }
    fn request(&self, path: &str, mut data: Value) -> Result<Value> {
        let r = if self.smart {
            let json = serde_json::to_string(&data)?;
            let nonce = random(16)?;
            let key = PKey::hmac(SMART_SIGNATURE)?;
            let mut signer = Signer::new(MessageDigest::sha256(), &key)?;
            signer.update(b"meicloud")?;
            signer.update(json.as_bytes())?;
            signer.update(nonce.as_bytes())?;
            let sign = hex::encode(signer.sign_to_vec()?);
            self.agent
                .post(format!(
                    "https://mp-prod.appsmb.com/mas/v5/app/proxy?alias={path}"
                ))
                .header("Content-Type", "application/json")
                .header("secretVersion", "1")
                .header("random", nonce)
                .header("sign", sign)
                .header("accessToken", self.access.as_str())
                .send(json)
        } else {
            let mut fields: Vec<_> = data
                .as_object_mut()
                .context("Formato de consulta inválido.")?
                .iter()
                .map(|(k, v)| {
                    (
                        k.to_owned(),
                        v.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| v.to_string()),
                    )
                })
                .collect();
            fields.sort();
            let query = fields
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("&");
            fields.push(("sign".into(), sha(&format!("{path}{query}{NET_APP}"))));
            self.agent
                .post(format!("https://mapp.appsmb.com{path}"))
                .send_form(fields)
        };
        let mut response = r.map_err(|_| {
            anyhow::anyhow!("A Midea não respondeu. Verifique a internet e tente de novo.")
        })?;
        ensure!(
            response.status().is_success(),
            "O serviço da Midea está indisponível."
        );
        let mut v: Value = response
            .body_mut()
            .with_config()
            .limit(256 * 1024)
            .read_json()
            .context("Resposta inesperada da Midea.")?;
        let (code, field) = if self.smart {
            ("code", "data")
        } else {
            ("errorCode", "result")
        };
        let n = v[code]
            .as_i64()
            .or_else(|| v[code].as_str()?.parse().ok())
            .context("Resposta inesperada da Midea.")?;
        ensure!(
            n == 0,
            "A Midea recusou a solicitação (código {n}). Confira a conta ou use as chaves locais."
        );
        Ok(v[field].take())
    }

    fn login(&mut self, name: &str, password: &str) -> Result<()> {
        let ids = self.request(
            "/v1/user/login/id/get",
            self.body(json!({"loginAccount":name}))?,
        )?;
        let id = ids["loginId"]
            .as_str()
            .context("A Midea não reconheceu a conta.")?;
        let app = if self.smart { SMART_APP } else { NET_APP };
        let digest = sha(&format!("{id}{}{app}", sha(password)));
        let v = if self.smart {
            let iam = sha(&format!("{id}{}{app}", md5(&md5(password)?)?));
            self.request(
                "/mj/user/login",
                json!({
                    "data":{"platform":2,"deviceId":self.device},
                    "iotData":{"appId":"1010","src":"1010","clientType":1,
                        "loginAccount":name,"iampwd":iam,"password":digest,
                        "pushToken":random(80)?,"stamp":stamp()?,"reqId":random(16)?}
                }),
            )?
        } else {
            self.request(
                "/v1/user/login",
                self.body(json!({"loginAccount":name,"password":digest}))?,
            )?
        };
        let token = if self.smart {
            &v["mdata"]["accessToken"]
        } else {
            &v["sessionId"]
        };
        self.access = Zeroizing::new(
            token
                .as_str()
                .filter(|t| !t.is_empty())
                .context("Não foi possível iniciar a sessão na Midea.")?
                .to_owned(),
        );
        Ok(())
    }
    fn fetch(&self, id: u64, udp: &str) -> Result<Keys> {
        let data = self.request(
            "/v1/iot/secure/getToken",
            self.body(json!({"udpid":udp,"applianceCodes":id.to_string()}))?,
        )?;
        let items = data["tokenlist"]
            .as_array()
            .context("A Midea não enviou as credenciais.")?;
        for t in items {
            if t["udpId"]
                .as_str()
                .is_some_and(|u| u.eq_ignore_ascii_case(udp))
            {
                return Keys::parse(
                    t["token"].as_str().unwrap_or_default(),
                    t["key"].as_str().unwrap_or_default(),
                );
            }
        }
        bail!("Não há credencial para este aparelho na conta selecionada.")
    }
}

pub fn pair<T>(
    id: u64,
    input: Pairing,
    mut verify: impl FnMut(&Keys) -> Result<T>,
) -> Result<(Keys, T)> {
    let name = input.login.trim();
    if input.method == Service::Manual {
        let k = Keys::parse(name, &input.secret)?;
        let session = verify(&k)?;
        return Ok((k, session));
    }
    ensure!(
        !name.is_empty() && !input.secret.is_empty(),
        "Preencha o e-mail e a senha."
    );
    let mut client = Client::new(input.method == Service::SmartHome)?;
    client.login(name, &input.secret)?;
    drop(input);
    // Both device-ID byte orders are used by different generations of the module.
    let mut bytes = id.to_le_bytes();
    let mut err = None;
    for _ in 0..2 {
        let udp = udp_identifier(&bytes[..6]);
        match client
            .fetch(id, &udp)
            .and_then(|k| verify(&k).map(|s| (k, s)))
        {
            Ok(pair) => return Ok(pair),
            Err(e) => err = Some(e),
        }
        bytes[..6].reverse();
    }
    Err(err.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_manual_credentials_never_reach_transport() {
        let form = Pairing {
            method: Service::Manual,
            login: "invalido".to_string().into(),
            secret: "secret".to_string().into(),
        };
        let result = pair::<()>(1, form, |_| panic!("invalid keys must be rejected"));
        assert!(result.is_err());
    }
    #[test]
    fn manual_pairing_needs_local_verification() {
        let form = Pairing {
            method: Service::Manual,
            login: "11".repeat(64).into(),
            secret: "22".repeat(32).into(),
        };
        let result = pair(7, form, |keys| {
            assert_eq!(keys.token.len(), 64);
            assert_eq!(keys.key.len(), 32);
            Ok("local")
        })
        .unwrap();
        assert_eq!(result.1, "local");
    }
    #[test]
    fn cloud_requires_explicit_input() {
        for method in [Service::SmartHome, Service::NetHome] {
            let form = Pairing {
                method,
                login: String::new().into(),
                secret: String::new().into(),
            };
            let result = pair::<()>(7, form, |_| panic!("missing authorization"));
            assert!(result.is_err());
        }
    }
}
