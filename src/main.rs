mod ac;
mod cloud;
mod i18n;
mod lan;
mod theme;
mod tray;
mod ui;
mod worker;

use i18n::{Language, t};
fn main() {
    i18n::init();
    if let Err(error) = run() {
        eprintln!("{}", i18n::message(&error.to_string()));
        std::process::exit(1)
    }
}
fn run() -> anyhow::Result<()> {
    let mut demo = false;
    let mut tray = false;
    let mut lang = None;
    let mut options = std::env::args().skip(1);
    let mut filtered = Vec::new();
    while let Some(arg) = options.next() {
        if arg == "--lang" {
            let choice = options
                .next()
                .and_then(|s| Language::parse(&s))
                .ok_or_else(|| anyhow::anyhow!("Idioma inválido. Use en ou pt-BR."))?;
            choice.use_now();
            lang = Some(choice);
        } else {
            filtered.push(arg)
        }
    }
    let mut args = filtered.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" | "-V" => {
                println!(
                    "Midea AC Linux {} (AGPL-3.0-or-later)",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(());
            }
            "--discover" | "--descobrir" => {
                let target = args
                    .next()
                    .map(|v| v.parse())
                    .transpose()
                    .map_err(|_| anyhow::anyhow!("Informe um endereço IPv4 local."))?;
                let items = lan::discover(target)?;
                println!(
                    "{} {}",
                    items.len(),
                    if i18n::portuguese() {
                        "aparelho(s) encontrado(s) na rede local."
                    } else {
                        "device(s) found on the local network."
                    }
                );
                for d in items {
                    println!("{} • {} • {}", d.name, d.ip, d.version());
                }
                return Ok(());
            }
            "--demo" => demo = true,
            "--tray" => tray = true,
            "--guide" | "--guia" => return ui::show_guide(),
            "--help" | "-h" => {
                println!(
                    "{}",
                    if i18n::portuguese() {
                        "ar-midea [--lang pt-BR|en] [--tray] [--demo] | --descobrir [IP] | --guia | --version\n  --tray       Abrir apenas na bandeja\n  --demo       Usar uma simulação sem rede e sem cofre\n  --descobrir  Buscar na rede local ou em um IPv4 específico e sair\n  --guia       Abrir o guia de conexão sem acessar a rede\n  --version    Mostrar versão e licença"
                    } else {
                        "ar-midea [--lang en|pt-BR] [--tray] [--demo] | --discover [IP] | --guide | --version\n  --tray       Start in the system tray\n  --demo       Simulate a device without network or keyring access\n  --discover   Find devices locally or at a specific IPv4 address and exit\n  --guide      Open the connection guide offline\n  --version    Show version and license"
                    }
                );
                return Ok(());
            }
            _ => anyhow::bail!(t("Opção desconhecida. Use --help.")),
        }
    }
    let code = ui::run(demo, tray, lang);
    std::process::exit(i32::from(code))
}
