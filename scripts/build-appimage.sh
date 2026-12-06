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

# Reject binaries requiring a newer glibc than Ubuntu 22.04/Zorin compatibility.
cargo build --release --manifest-path "$ROOT/Cargo.toml"
if command -v readelf >/dev/null 2>&1; then
    REQUIRED_GLIBC=$(readelf --version-info "$ROOT/target/release/classe-facile" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1 || true)
    if [ -n "$REQUIRED_GLIBC" ]; then
        REQUIRED_VERSION=${REQUIRED_GLIBC#GLIBC_}
        if [ "$(printf '%s\n' 2.35 "$REQUIRED_VERSION" | sort -V | tail -n 1)" != "2.35" ]; then
            echo "Erreur : l'exécutable requiert glibc $REQUIRED_VERSION. Construisez dans Ubuntu 22.04 ou plus ancien pour compatibilité Zorin." >&2
            exit 1
        fi
    fi
fi
"$ROOT/scripts/fetch-voice.sh"
rm -rf "$APPDIR/usr/lib/piper"
mkdir -p "$APPDIR/usr/lib"
tar -xzf "$ROOT/.tools/voix/piper.tar.gz" -C "$APPDIR/usr/lib"
rm -rf "$APPDIR/usr/lib/piper/pkgconfig"
mkdir -p "$APPDIR/usr/lib/piper/voices"
cp "$ROOT/.tools/voix/fr_FR-siwis-medium.onnx" "$ROOT/.tools/voix/fr_FR-siwis-medium.onnx.json" "$APPDIR/usr/lib/piper/voices/"
install -m 0644 "$ROOT/assets/voix/LICENCES.md" "$APPDIR/usr/lib/piper/LICENCES.md"
# Vérifie que la voix fonctionne vraiment avant de livrer l'AppImage.
if [ "${SKIP_VOICE_CHECK:-0}" != 1 ]; then
    echo "Bienvenue." | LD_LIBRARY_PATH="$APPDIR/usr/lib/piper" "$APPDIR/usr/lib/piper/piper" \
        --model "$APPDIR/usr/lib/piper/voices/fr_FR-siwis-medium.onnx" \
        --espeak_data "$APPDIR/usr/lib/piper/espeak-ng-data" \
        --output_file "$ROOT/.tools/voix/essai.wav" >/dev/null 2>&1
    [ -s "$ROOT/.tools/voix/essai.wav" ] || { echo "Erreur : la synthèse vocale ne fonctionne pas." >&2; exit 1; }
fi

mkdir -p "$APPDIR/usr/bin"
install -m 0755 "$ROOT/target/release/classe-facile" "$APPDIR/usr/bin/classe-facile"
chmod +x "$APPDIR/AppRun"
for size in 32 48 64 128 256 512; do
    install -D -m 0644 "$ROOT/assets/icon/classe-facile-$size.png" \
        "$APPDIR/usr/share/icons/hicolor/${size}x${size}/apps/classe-facile.png"
done
install -D -m 0644 "$ROOT/assets/icon/classe-facile.svg" \
    "$APPDIR/usr/share/icons/hicolor/scalable/apps/classe-facile.svg"
install -m 0644 "$ROOT/assets/icon/classe-facile-256.png" "$APPDIR/classe-facile.png"

# Le FUSE n'est pas toujours activé sur les distributions récentes ; extraction permet
# à appimagetool de fonctionner sans exécuter son propre AppImage.
if APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$TOOL" --no-appstream "$APPDIR" "$APPIMAGE"; then
    chmod +x "$APPIMAGE"
    echo "AppImage créée : $APPIMAGE"
else
    echo "La création de l'AppImage a échoué." >&2
    exit 1
fi
