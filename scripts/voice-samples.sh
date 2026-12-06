#!/bin/sh
# Produit des phrases d'exemple avec la voix livrée, aux réglages de l'application
# (src/voice.rs), pour l'écouter sans installer l'AppImage. Utilisé par la CI.
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
"$ROOT/scripts/fetch-voice.sh"
VOIX="$ROOT/.tools/voix"
WORK="$VOIX/essai"
OUT="$ROOT/echantillons-voix"
rm -rf "$WORK" "$OUT" && mkdir -p "$WORK" "$OUT"
tar -xzf "$VOIX/piper.tar.gz" -C "$WORK"
export LD_LIBRARY_PATH="$WORK/piper"
n=0
while IFS= read -r line; do
    n=$((n + 1))
    printf '%s\n' "$line" | "$WORK/piper/piper" \
        --model "$VOIX/fr_FR-siwis-medium.onnx" \
        --espeak_data "$WORK/piper/espeak-ng-data" \
        --length_scale 1.12 --noise_scale 0.75 --noise_w 0.9 --sentence_silence 0.35 \
        --output_file "$OUT/$(printf '%02d' "$n").wav" >/dev/null 2>&1
done <<'PHRASES'
Bienvenue. Madame Dupont.
Léa
Inès
Rayan
Maëlys
Kaïs
Nour
PHRASES
ls -l "$OUT"
