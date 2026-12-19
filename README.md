<p align="center"><img src="assets/ar-midea.svg" width="76" alt=""></p>

# Midea AC Linux

[Português do Brasil](README.pt-BR.md) · [Download](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest) · [Setup guide](docs/guide.md) · [Contributing](CONTRIBUTING.md)

[![CI](https://github.com/cleissonbarbosa/midea-ac-linux/actions/workflows/ci.yml/badge.svg)](https://github.com/cleissonbarbosa/midea-ac-linux/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/cleissonbarbosa/midea-ac-linux)](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest)
[![License](https://img.shields.io/badge/license-AGPL--3.0--or--later-7653A6)](LICENSE)

Control a Midea air conditioner from the Linux desktop or system tray on **Wayland and X11**. Change the temperature, fan speed or operating mode without leaving your workspace. The app is written in Rust with GTK 3 and talks to the AC over your local network.

**English and Brazilian Portuguese** are built in. The app starts in the system language when supported. Use **PT** or **EN** in the title bar to switch and remember your choice.

![Midea AC Linux demo showing cooling controls, temperature and energy readings](docs/window-demo.png)

## Quick controls

<img align="right" width="255" src="docs/tray-demo.png" alt="Quick controls in the X11 tray">

- Turn the AC on or off, change the setpoint, and select Cool, Auto, Dry or Fan only.
- Toggle vertical swing, AI Ecomaster and Turbo on supported units.
- Open the main panel for Sleep, LED display, sound, louver position and sensor readings.
- View current power in watts and cycle and total energy in kWh when reported by the unit.
- Rediscover a unit after an IP change. The app checks its identity and discards unconfirmed commands when it loses the connection.

Screenshots show simulated values. Run `ar-midea --demo` to try the controls without an account, a device, network traffic or access to the keyring.

<br clear="right">

## Compatibility

| Component | Support |
| --- | --- |
| Desktop | Native Wayland with a StatusNotifierItem tray, or X11 with XEmbed (i3bar). The main window works without a tray. |
| Downloads | AppImage for glibc-based x86-64 Linux (built on Ubuntu 22.04), plus Ubuntu 24.04 x86-64 Debian and tar packages. |
| AC | Residential Midea LAN V2/V3, device type `0xAC`. Designed for the AI Ecomaster cooling-only line. |
| Setup | V3 needs a device token and key. Obtain them through a supported Midea account with explicit consent, or supply an existing pair offline. |
| Limitations | No direct social sign-in, sharing-QR pairing, remote access or schedules. Available commands and sensors depend on firmware. |

**Early release.** Automatic discovery has been exercised with a physical V3 unit. Protocol tests and the demo do not certify every model, cloud account or energy reading. Please [report compatibility](https://github.com/cleissonbarbosa/midea-ac-linux/issues/new/choose) without device identifiers or credentials.

## Install

Download a package and `SHA256SUMS` from [GitHub Releases](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest). In the download directory, verify the file before installing. Check that your package appears with an `OK` result.

```sh
sha256sum -c --ignore-missing SHA256SUMS
```

**AppImage** · Download the file ending in `.AppImage` from [Releases](https://github.com/cleissonbarbosa/midea-ac-linux/releases/latest). Make it executable and run it from a directory where you keep applications. No Rust toolchain or system installation is needed.

```sh
chmod +x Midea-AC-Linux-*-x86_64.AppImage
./Midea-AC-Linux-*-x86_64.AppImage
```

The AppImage bundles GTK 3 and the X11 and Wayland client libraries. It requires a compatible Linux system with glibc 2.35 or later, a desktop D-Bus session and a Secret Service provider for V3 keys. If FUSE is unavailable, use `./Midea-AC-Linux-*-x86_64.AppImage --appimage-extract-and-run`. See [tray support and startup](docs/guide.md#wayland-and-x11).

**Ubuntu 24.04** · Install the Debian package, then launch **Midea AC Linux** from your applications menu.

```sh
sudo apt install ./midea-ac-linux_*_amd64.deb
ar-midea --demo
```

**Per-user archive** · Extract the archive. You can run the binary directly. The optional installer adds a launcher and a tray autostart entry for your account. Use `./instalar.sh --no-autostart` to skip the autostart entry.

```sh
tar -xzf midea-ac-linux-*-linux-x86_64.tar.gz
cd midea-ac-linux-*-linux-x86_64
./ar-midea --demo
./instalar.sh
```

Exit the demo from its tray menu. Start `ar-midea` to discover the AC. See [first connection, key storage and troubleshooting](docs/guide.md).

## Build from source

Install Rust with Cargo, then install the native development packages. The CI build uses Rust 1.99.0.

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libssl-dev libdbus-1-dev librsvg2-common ca-certificates
git clone https://github.com/cleissonbarbosa/midea-ac-linux.git
cd midea-ac-linux
./scripts/build-release.sh
./target/release/ar-midea --lang en --demo
```

To install in your home directory, run `./instalar.sh --no-build`. The executable is installed in `~/.local/bin`. A running Secret Service provider such as GNOME Keyring is required to save V3 credentials.

## Privacy and license

Discovery and normal control are local. Only an explicit account authorization requests device credentials from Midea. The app stores them in the system keyring and does not persist the account password. See [privacy and security reporting](SECURITY.md).

Copyright © 2026 Midea AC Linux contributors. Licensed under the [GNU Affero General Public License, version 3 or any later version](LICENSE) (`AGPL-3.0-or-later`). Portions adapted from [msmart-ng](https://github.com/mill1000/midea-msmart/tree/2026.11.1) retain their [MIT notices](LICENSE-msmart-ng.md). This independent project is not affiliated with or endorsed by Midea.
