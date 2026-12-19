#!/usr/bin/env bash
# Run from a clean checkout. Keep private device files out of public releases.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
sh -n instalar.sh
sh -n packaging/desktop.sh
sh -n packaging/AppRun
for script in scripts/*.sh; do bash -n "$script"; done
if git ls-files | grep -Ei '(^|/)(target|dist|\.env[^/]*|\.config|\.aws|\.ssh|aparelho\.json|descoberta\.json|credentials[^/]*|secrets[^/]*)(/|$)|\.(p12|pem|key|pcap|pcapng)$'; then
    echo 'Private or generated files must not be tracked.' >&2
    exit 1
fi
if git grep -IlE '(/home/|/Users/)[[:alnum:]_.-]+/|([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}' -- '*.rs' '*.md' '*.toml' '*.sh' '*.yml' '*.py'; then
    echo 'Review personal paths or hardware addresses.' >&2
    exit 1
fi
