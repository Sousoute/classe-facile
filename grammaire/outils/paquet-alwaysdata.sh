#!/usr/bin/env bash
# Fabrique dist/grammaire-alwaysdata.tar.gz : le serveur (binaire Linux
# autonome, sans dépendance) et le dossier web/. Les données ne sont jamais
# dans le paquet : une mise à jour ne les touche pas.
#
# Usage, depuis le dossier grammaire/ :  ./outils/paquet-alwaysdata.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cible=x86_64-unknown-linux-musl
rustup target add "$cible" >/dev/null 2>&1 || true
cargo build --release --target "$cible"
binaire="target/$cible/release/grammaire-serveur"
"$binaire" --verifier >/dev/null   # refuse un contenu incohérent

travail=$(mktemp -d)
trap 'rm -rf "$travail"' EXIT
mkdir -p "$travail/grammaire" dist
cp "$binaire" "$travail/grammaire/"
cp -r web "$travail/grammaire/"
cp outils/lancer.sh "$travail/grammaire/"
tar -czf dist/grammaire-alwaysdata.tar.gz -C "$travail" grammaire
echo "Paquet prêt : dist/grammaire-alwaysdata.tar.gz ($(du -h dist/grammaire-alwaysdata.tar.gz | cut -f1))"
