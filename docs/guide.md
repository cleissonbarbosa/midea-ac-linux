# Connecting a Midea AC

[Home](../README.md) · [Português](guia.pt-BR.md)

## First connection

1. Connect the PC and the AC to the same home network. Ethernet and Wi-Fi can work together if the router allows communication between clients.
2. Start **Midea AC Linux** from your menu. If the app starts in the tray, click the snowflake and choose **Set up device**. Check the unit name before continuing.
3. A V3 unit needs a device token and key. Select **SmartHome**, enter the credentials for the account that controls the AC and choose **Authorize and connect**. The app contacts Midea with the account login and device identifier, then checks the returned keys against the AC. Use **NetHome Plus** only for a device registered there.
4. Wait for **Connected** and compare the displayed temperature with the mobile app. A change made from the tray appears in both views once the AC confirms it.

If you already have a matching pair, choose **Local token and key**, enter both hexadecimal values and click **Connect locally**. No internet is needed for that route. A SmartHome sharing QR code grants an invitation to another mobile user. It cannot replace the two local credentials.

### Social sign-in

The Linux app does not support direct social sign-in. Never enter an Apple, Google, Facebook or X password. Check which email is linked to the AC in SmartHome. If you use Hide My Email, follow [Apple’s instructions](https://support.apple.com/en-us/105078) to find the address.

If SmartHome offers a password option, you can use a separate SmartHome password. Password recovery may not be available to all social accounts. Keep your AC linked and consult the mobile app’s help center if the account is not recognized.

![Social sign-in help](guide-social-sign-in.png)

### Credentials and reconnection

Device credentials are saved through Secret Service. If the keyring is locked, unlock it in your desktop session and choose **Check keyring again**. To remove stored device credentials, open the network settings and choose **Forget device**.

The app keeps discovery and pairing metadata in `descoberta.json` and `aparelho.json` under `$XDG_CONFIG_HOME/ar-midea` (normally `~/.config/ar-midea`). These files contain private network identifiers. Do not publish them.

If discovery fails, the app waits 12 seconds before trying the last IP and active LANs again. A remembered IP is not a confirmed connection. The app identifies the unit by its device ID and protocol version. Check client isolation, guest Wi-Fi and VPN settings. Discovery uses UDP 6445 and 20086 and local control uses TCP 6444. Do not forward these ports to the internet. Some units permit only [one local connection at a time](https://www.home-assistant.io/integrations/midea/#troubleshooting). Try closing the mobile app temporarily.

### Daily use

**EN** and **PT** switch languages and save the selection in the app’s `language` file. Use `--lang en` or `--lang pt-BR` to override it for a session. The theme defaults to Catppuccin Mocha and follows supported hexadecimal color values in `~/.config/rice-theme/colors.sh` when present. The app reads the file as data.

The AC state is refreshed roughly every eight seconds. Energy and humidity readings refresh less frequently. A dash means a reading is unavailable. Total energy is the cumulative reading reported by the unit, not necessarily the current month. Compare it with SmartHome to confirm the scale.

When a tray is present, closing the window leaves the app in the tray. **Quit** stops it without turning off the AC. Exit before upgrading, then open the new version.

### Wayland and X11

GTK selects the display backend. On Wayland the app publishes a StatusNotifierItem and DBusMenu. Click or right-click the snowflake, depending on your panel. Use the temperature submenu, power, mode, fan speed, swing, AI Ecomaster and Turbo controls. The panel draws its own menu. On X11 the app uses the XEmbed popup shown in the screenshots.

KDE Plasma and panels with an enabled SNI tray can display the indicator. On GNOME, you may need [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/). On Sway or Hyprland, enable a tray such as the Waybar tray module. With no tray available, even `--tray` opens the main window after a short delay. Closing the window then exits the app.

To test native Wayland, exit the running instance and launch `GDK_BACKEND=wayland ar-midea --demo`. For AppImage, substitute its executable path for `ar-midea`. Keep the file in a stable location and add its absolute path with `--tray` to your desktop's startup applications if desired.

### Autostart

The per-user installer adds an XDG autostart file unless called with `--no-autostart`. The Debian package lets each user opt in with these commands.

```sh
mkdir -p ~/.config/autostart
cp /usr/share/doc/midea-ac-linux/autostart.desktop ~/.config/autostart/br.local.ArMidea.desktop
```

Your desktop must process XDG autostart entries. On i3 you can use `dex --autostart --environment i3`. Remove only the Midea entry to disable autostart.

| Command | Behavior |
| --- | --- |
| `ar-midea --tray` | Start in the tray |
| `ar-midea --guide` | Open help offline |
| `ar-midea --discover` | List LAN devices without authentication |
| `ar-midea --discover IP` | Check one local IPv4 address |
| `ar-midea --demo` | Simulate controls and readings |
