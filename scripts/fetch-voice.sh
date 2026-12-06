#!/bin/sh
# Télécharge (une fois) le moteur Piper et la voix française dans .tools/voix.
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
# Voix hors ligne : moteur Piper (MIT) et voix française « siwis » (CC BY 4.0).
# Versions figées et vérifiées par empreinte SHA-256.
PIPER_URL=https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz
PIPER_SHA=a50cb45f355b7af1f6d758c1b360717877ba0a398cc8cbe6d2a7a3a26e225992
VOICE_URL=https://huggingface.co/rhasspy/piper-voices/resolve/v1.0.0/fr/fr_FR/siwis/medium
VOICE_SHA=641d1ab097da2b81128c076810edb052b385decc8be3381814802a64a73baf99
VOICE_JSON_SHA=39479916c2db192b5ac9764daddd0c744d83e023ad890c6976c0633ae4df8959
fetch() { # url fichier empreinte
    if [ ! -f "$2" ] || ! echo "$3  $2" | sha256sum -c --status; then
        echo "Téléchargement de $(basename "$2")..."
        curl -fL --retry 3 "$1" -o "$2"
    fi
    echo "$3  $2" | sha256sum -c --status || { echo "Erreur : empreinte invalide pour $2" >&2; exit 1; }
}
mkdir -p "$ROOT/.tools/voix"
fetch "$PIPER_URL" "$ROOT/.tools/voix/piper.tar.gz" "$PIPER_SHA"
fetch "$VOICE_URL/fr_FR-siwis-medium.onnx" "$ROOT/.tools/voix/fr_FR-siwis-medium.onnx" "$VOICE_SHA"
fetch "$VOICE_URL/fr_FR-siwis-medium.onnx.json" "$ROOT/.tools/voix/fr_FR-siwis-medium.onnx.json" "$VOICE_JSON_SHA"
