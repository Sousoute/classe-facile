#!/bin/sh
# Produit quelques phrases d'exemple pour écouter la voix (utilisé par la CI).
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
"$ROOT/scripts/fetch-voice.sh"
WORK="$ROOT/.tools/voix/essai"
rm -rf "$WORK" && mkdir -p "$WORK" "$ROOT/echantillons-voix"
tar -xzf "$ROOT/.tools/voix/piper.tar.gz" -C "$WORK"
n=0
while IFS= read -r line; do
    n=$((n + 1))
    printf '%s\n' "$line" | LD_LIBRARY_PATH="$WORK/piper" "$WORK/piper/piper" \
        --model "$ROOT/.tools/voix/fr_FR-siwis-medium.onnx" \
        --espeak_data "$WORK/piper/espeak-ng-data" \
        --length_scale 1.18 --sentence_silence 0.25 \
        --output_file "$ROOT/echantillons-voix/$(printf '%02d' "$n").wav"
done <<'PHRASES'
Bienvenue, Madame Dupont.
Bienvenue, Monsieur Martin.
Léa
Inès
Rayan
Maëlys
Kaïs
Nour
Yanis
PHRASES
ls -l "$ROOT/echantillons-voix"
