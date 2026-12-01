#!/bin/sh
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
APPDIR="$ROOT/AppDir"
APPIMAGE="$ROOT/Classe-Facile-x86_64.AppImage"
TOOL="$ROOT/.tools/appimagetool-x86_64.AppImage"

if [ "$(uname -m)" != "x86_64" ]; then
    echo "Erreur : cette configuration de compilation vise Linux x86_64." >&2
    exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "Erreur : Rust/cargo est nécessaire pour construire l'application." >&2
    exit 1
fi

if ! command -v mksquashfs >/dev/null 2>&1; then
    echo "Erreur : mksquashfs n'est pas installé. Sur Zorin/Ubuntu : sudo apt install squashfs-tools" >&2
    exit 1
fi

if [ ! -x "$TOOL" ]; then
    echo "Téléchargement d'appimagetool (AppImage)..."
    mkdir -p "$ROOT/.tools"
    curl -fL --retry 3 \
      https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage \
      -o "$TOOL"
    chmod +x "$TOOL"
fi

cargo build --release --manifest-path "$ROOT/Cargo.toml"
mkdir -p "$APPDIR/usr/bin"
install -m 0755 "$ROOT/target/release/classe-facile" "$APPDIR/usr/bin/classe-facile"
chmod +x "$APPDIR/AppRun"

# Le FUSE n'est pas toujours activé sur les distributions récentes ; extraction permet
# à appimagetool de fonctionner sans exécuter son propre AppImage.
if APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$TOOL" --no-appstream "$APPDIR" "$APPIMAGE"; then
    chmod +x "$APPIMAGE"
    echo "AppImage créée : $APPIMAGE"
else
    echo "La création de l'AppImage a échoué." >&2
    exit 1
fi
