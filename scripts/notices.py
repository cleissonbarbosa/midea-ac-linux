"""Collect the license notices of the locked Rust dependencies for the binary archive."""
import json
from pathlib import Path
import subprocess

target = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--offline", "--locked", "--format-version", "1",
    "--filter-platform", target
]))
print("Midea AC Linux — third-party notices")
print("See LICENSE and LICENSE-msmart-ng.md for the application and protocol credits.")
for package in sorted(metadata["packages"], key=lambda item: (item["name"], item["version"])):
    if package["source"] is None:
        continue
    root = Path(package["manifest_path"]).parent
    notices = [f for f in sorted(root.iterdir()) if f.is_file() and
               f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "UNLICENSE", "NOTICE"))]
    if not notices:
        raise SystemExit(f"Missing license text for {package['name']}")
    print("\n" + "=" * 72)
    print(package["name"], package["version"], package["license"] or "")
    print("https://crates.io/crates/{name}/{version}".format(**package))
    for file in notices:
        print("\n" + file.name + "\n")
        print(file.read_text(encoding="utf-8", errors="replace"))
