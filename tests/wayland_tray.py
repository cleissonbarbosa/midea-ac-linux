"""Exercise the real StatusNotifierItem and DBusMenu against a private panel."""
import os
import subprocess
import sys
import time
from pathlib import Path

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib


class Panel(dbus.service.Object):
    service = None

    @dbus.service.method("org.kde.StatusNotifierWatcher", in_signature="s")
    def RegisterStatusNotifierItem(self, name):
        self.service = str(name)


DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName("org.kde.StatusNotifierWatcher", bus, do_not_queue=True)
panel = Panel(bus, "/StatusNotifierWatcher")
context = GLib.MainContext.default()


def until(callback, description):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        while context.pending():
            context.iteration(False)
        if app.poll() is not None:
            raise RuntimeError(f"Unexpected exit {app.returncode}: {description}")
        found = callback()
        if found:
            return found
        time.sleep(0.08)
    raise RuntimeError(f"Timed out: {description}")


def entries():
    _, root = menu.GetLayout(0, -1, dbus.Array([], signature="s"))
    return {str(props["label"]): (item, props) for item, props, _ in root[2] if "label" in props}


def click(label):
    item, props = until(lambda: entries().get(label), label)
    assert props.get("enabled", True), label
    menu.Event(item, "clicked", dbus.String("", variant_level=1), dbus.UInt32(0))


def title_contains(text):
    return any(text in label for label in entries())


log = Path(os.environ["XDG_RUNTIME_DIR"]) / "panel-client.log"
exe = sys.argv[1]
with log.open("wb") as stderr:
    app = subprocess.Popen([exe, "--demo", "--lang", "en", "--tray"],
                           env=dict(os.environ, WAYLAND_DEBUG="client"), stderr=stderr)
try:
    until(lambda: panel.service, "tray registration")
    item = bus.get_object(panel.service, "/StatusNotifierItem")
    props = dbus.Interface(item, "org.freedesktop.DBus.Properties")
    path = props.Get("org.kde.StatusNotifierItem", "Menu")
    assert props.Get("org.kde.StatusNotifierItem", "IconPixmap")
    menu = dbus.Interface(bus.get_object(panel.service, path), "com.canonical.dbusmenu")
    until(lambda: title_contains("23 °C"), "initial state")
    assert {"Turn off", "Mode", "Fan speed", "Turbo", "AI Ecomaster", "Swing"} <= entries().keys()
    click("+ 1 °C   ·   Raise temperature")
    until(lambda: title_contains("24 °C"), "temperature change")
    click("Turn off")
    until(lambda: "Turn on" in entries(), "power change")
    assert "xdg_toplevel" not in log.read_text(errors="replace"), "tray-only startup opened a window"
    click("Open app")
    until(lambda: "set_title(" in log.read_text(errors="replace"), "open window from menu")
    subprocess.run([exe, "--lang", "pt-BR", "--demo"], check=True, timeout=12)
    until(lambda: "Ligar" in entries(), "Portuguese menu")
    click("Sair")
    assert app.wait(timeout=12) == 0
    print("Wayland SNI registration, temperature, power, window, language and quit passed")
except Exception:
    print(log.read_text(errors="replace")[-2000:], file=sys.stderr)
    raise
finally:
    if app.poll() is None:
        app.terminate()
        app.wait(timeout=5)
