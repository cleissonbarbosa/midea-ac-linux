"""Stage the native GTK runtime from the build distribution, not the user's profile."""
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys

app = Path(sys.argv[1]).resolve()
lib = app / "usr/lib"
lib.mkdir(parents=True, exist_ok=True)
(lib / "gio/modules").mkdir(parents=True)
doc = app / "usr/share/doc/midea-ac-linux"
system = re.compile(r"^lib(c|m|dl|rt|pthread|resolv|util|anl|gcc_s|stdc\+\+)\.so\.")
clean = dict(os.environ, LC_ALL="C")
clean.pop("LD_LIBRARY_PATH", None)
clean.pop("LD_PRELOAD", None)


def output(*args):
    return subprocess.check_output(args, env=clean, text=True)


def pc(variable, package):
    return Path(output("pkg-config", f"--variable={variable}", package).strip())


multiarch = pc("libdir", "gtk+-3.0")
pix = pc("gdk_pixbuf_moduledir", "gdk-pixbuf-2.0")
im = multiarch / "gtk-3.0" / pc("gtk_binary_version", "gtk+-3.0") / "immodules"
query_im = next(multiarch.glob("libgtk-3-0*/gtk-query-immodules-3.0"))
query_pix = multiarch / "gdk-pixbuf-2.0/gdk-pixbuf-query-loaders"
loaders = [pix / "libpixbufloader-svg.so"]
methods = [im / f"im-{name}.so" for name in ("wayland", "xim", "ibus") if (im / f"im-{name}.so").exists()]
if not methods:
    raise SystemExit("Missing GTK input methods")
for tool, modules, cache in [(query_im, methods, "immodules.cache"), (query_pix, loaders, "loaders.cache")]:
    text = output(tool, *modules)
    for module in modules:
        if str(module) not in text:
            raise SystemExit(f"Unable to register {module.name}")
        # GTK and GDK resolve these SONAMEs via the private AppRun library path.
        text = text.replace(str(module), module.name)
    (lib / cache).write_text(text)

# Include the transitive dependencies of our executable and selected plugins.
# The host supplies glibc, the ELF loader, graphics drivers and C++ runtime.
libraries = {f.name: f for f in loaders + methods}
for elf in [app / "usr/bin/ar-midea", *loaders, *methods]:
    for line in output("ldd", elf).splitlines():
        if "not found" in line:
            raise SystemExit(line)
        parts = line.split()
        if len(parts) < 3 or parts[1] != "=>" or system.match(parts[0]):
            continue
        source = Path(parts[2])
        if not source.is_absolute() or not source.resolve().is_relative_to("/usr/lib"):
            raise SystemExit(f"Unexpected dependency outside the system library tree: {source}")
        libraries[parts[0]] = source

# Ubuntu packages can register either /lib or /usr/lib on merged-usr installs.
owners = {}
for paths in Path("/var/lib/dpkg/info").glob("*.list"):
    for entry in paths.read_text(errors="replace").splitlines():
        if entry.rsplit("/", 1)[-1] in libraries:
            owners[str(Path(entry).resolve())] = paths.stem.split(":")[0]

packages = set()
for soname, source in sorted(libraries.items()):
    shutil.copyfile(source, lib / soname)
    owner = owners.get(str(source.resolve()))
    if not owner:
        raise SystemExit(f"Cannot identify Debian package owning {source}")
    packages.add(owner)

schemas = app / "usr/share/glib-2.0/schemas"
schemas.mkdir(parents=True)
for pattern in ("org.gtk.Settings.*.gschema.xml", "org.gnome.desktop.enums.xml",
                "org.gnome.desktop.interface.gschema.xml", "org.gnome.desktop.a11y.interface.gschema.xml"):
    for path in Path("/usr/share/glib-2.0/schemas").glob(pattern):
        shutil.copyfile(path, schemas / path.name)
subprocess.run(["glib-compile-schemas", "--strict", schemas], check=True)
packages.update(["libgtk-3-common", "gsettings-desktop-schemas"])
with (doc / "NATIVE-NOTICES.txt").open("w") as notices:
    for pkg in sorted(packages):
        copyright_file = Path("/usr/share/doc") / pkg / "copyright"
        notices.write("\n" + output("dpkg-query", "-W", pkg))
        notices.write(copyright_file.read_text(errors="replace") + "\n")
    for license_file in sorted(Path("/usr/share/common-licenses").iterdir()):
        if not license_file.is_symlink() and license_file.is_file():
            notices.write(license_file.read_text(errors="replace") + "\n")
print(f"Bundled {len(libraries)} native libraries and plugins.")
