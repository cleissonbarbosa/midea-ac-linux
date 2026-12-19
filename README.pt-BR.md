<p align="center"><img src="assets/ar-midea.svg" width="76" alt=""></p>

# Midea AC Linux

[English](README.md) · [Baixar](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest) · [Guia de conexão](docs/guia.pt-BR.md) · [Como contribuir](CONTRIBUTING.md)

[![CI](https://github.com/cleissonbarbosa/midea-ac-linux/actions/workflows/ci.yml/badge.svg)](https://github.com/cleissonbarbosa/midea-ac-linux/actions/workflows/ci.yml)
[![Versão](https://img.shields.io/github/v/release/cleissonbarbosa/midea-ac-linux)](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest)
[![Licença](https://img.shields.io/badge/licença-AGPL--3.0--or--later-7653A6)](LICENSE)

Controle seu ar-condicionado Midea pelo Linux em **Wayland e X11**. Ajuste a temperatura, o modo e a velocidade do ventilador pela bandeja do sistema sem abrir a janela principal. O aplicativo usa Rust, GTK 3 e a rede local.

A interface está disponível em **português do Brasil e inglês**. No primeiro uso, o app segue o idioma do sistema quando compatível. Clique em **PT** ou **EN** no topo da janela para trocar de idioma. A escolha fica salva.

![Janela em modo de demonstração com controles de climatização e energia](docs/janela-demo.png)

## Controles rápidos

<img align="right" width="255" src="docs/bandeja-demo.png" alt="Controles da bandeja X11">

- Ligue ou desligue o ar, ajuste a temperatura e escolha Frio, Automático, Desumidificar ou Ventilar.
- Ative Oscilar, AI Ecomaster e Turbo nos aparelhos compatíveis.
- Use a janela principal para controlar o modo Dormir, o visor, os avisos sonoros e a direção do vento.
- Acompanhe a potência atual em watts e o consumo do ciclo e total em kWh quando o aparelho fornecer essas leituras.
- Se o IP mudar, o app procura a unidade pela identificação. Comandos pendentes são descartados quando a conexão cai.

As imagens usam valores simulados. Execute `ar-midea --demo` para experimentar sem rede, sem conta e sem acessar o cofre do sistema.

<br clear="right">

## Compatibilidade

| Componente | Suporte |
| --- | --- |
| Ambiente | Wayland nativo com bandeja StatusNotifierItem ou X11 com XEmbed (i3bar). A janela principal funciona mesmo sem bandeja. |
| Pacotes | AppImage para Linux x86-64 com glibc, compilado no Ubuntu 22.04. Também há pacotes Debian e tar para Ubuntu 24.04 x86-64. |
| Ar-condicionado | Midea residencial com protocolo LAN V2 ou V3, tipo `0xAC`. O projeto tem como referência a linha AI Ecomaster Frio. |
| Primeira conexão | Unidades V3 exigem token e chave do aparelho. Autorize a consulta com uma conta compatível ou informe o par existente para conectar sem internet. |
| Limitações | Sem login social direto, pareamento por QR de compartilhamento, acesso remoto ou agendamentos. As funções variam conforme o aparelho. |

**Versão inicial.** A descoberta foi testada com um Midea V3 real. Os testes de protocolo e a demonstração não garantem suporte a todos os modelos, contas e medições. [Conte como funcionou](https://github.com/cleissonbarbosa/midea-ac-linux/issues/new/choose) sem incluir identificadores ou credenciais.

## Instalação

Baixe um pacote e o arquivo `SHA256SUMS` em [Releases](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest). Verifique o pacote na pasta de downloads. Confirme que o arquivo escolhido aparece com o resultado `OK`.

```sh
sha256sum -c --ignore-missing SHA256SUMS
```

**AppImage** · Baixe o arquivo com final `.AppImage` em [Releases](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest). Guarde-o na pasta de aplicativos de sua preferência, dê permissão de execução e abra o arquivo. Não é preciso instalar Rust nem usar sudo.

```sh
chmod +x Midea-AC-Linux-*-x86_64.AppImage
./Midea-AC-Linux-*-x86_64.AppImage
```

O AppImage inclui GTK 3 e as bibliotecas de cliente X11 e Wayland. Requer um Linux compatível com glibc 2.35 ou mais recente, uma sessão D-Bus e um cofre Secret Service para as chaves V3. Se o FUSE estiver indisponível, use `./Midea-AC-Linux-*-x86_64.AppImage --appimage-extract-and-run`. Veja [bandeja e inicialização](docs/guia.pt-BR.md#wayland-e-x11).

**Ubuntu 24.04** · Instale o pacote Debian e procure **Midea AC Linux** no menu de aplicativos.

```sh
sudo apt install ./midea-ac-linux_*_amd64.deb
ar-midea --demo
```

**Instalação no diretório pessoal** · Extraia o arquivo e execute o binário. O instalador opcional cria um atalho e inicia o app na bandeja ao entrar na sessão. Para instalar sem criar a entrada de início automático, use `./instalar.sh --no-autostart`.

```sh
tar -xzf midea-ac-linux-*-linux-x86_64.tar.gz
cd midea-ac-linux-*-linux-x86_64
./ar-midea --demo
./instalar.sh
```

Encerre a demonstração pelo menu da bandeja. Abra `ar-midea` para procurar o ar. Consulte o [guia de conexão e solução de problemas](docs/guia.pt-BR.md).

## Compilação

Instale Rust com Cargo e as dependências nativas. A integração contínua usa Rust 1.99.0.

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libssl-dev libdbus-1-dev librsvg2-common ca-certificates
git clone https://github.com/cleissonbarbosa/midea-ac-linux.git
cd midea-ac-linux
./scripts/build-release.sh
./target/release/ar-midea --lang pt-BR --demo
```

Para instalar em `~/.local/bin`, use `./instalar.sh --sem-compilar`. Para salvar as chaves V3, tenha um serviço de cofre ativo, como o GNOME Keyring.

## Privacidade e licença

A descoberta e os comandos usam a rede local. Somente a autorização explícita com uma conta inicia a consulta à Midea. As credenciais do aparelho ficam no cofre do sistema. A senha da conta não é salva. Veja [como comunicar problemas de segurança](SECURITY.md).

Copyright © 2026 colaboradores do Midea AC Linux. Licença [GNU Affero General Public License, versão 3 ou posterior](LICENSE) (`AGPL-3.0-or-later`). Os trechos adaptados do [msmart-ng](https://github.com/mill1000/midea-msmart/tree/2026.11.1) preservam os [créditos MIT](LICENSE-msmart-ng.md). Projeto independente, sem vínculo oficial com a Midea.
