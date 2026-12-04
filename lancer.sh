#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null 2>&1; then
    echo "Erreur : Rust/cargo est nécessaire. Installez-le depuis https://rustup.rs/" >&2
    exit 1
fi
exec cargo run --release "$@"
