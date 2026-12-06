#!/bin/sh
# Produit des phrases d'exemple pour comparer les voix (utilisé par la CI).
# Toutes les voix sont hors ligne ; seule « siwis » est livrée dans l'AppImage.
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
"$ROOT/scripts/fetch-voice.sh"
VOIX="$ROOT/.tools/voix"
BASE=https://huggingface.co/rhasspy/piper-voices/resolve/v1.0.0/fr/fr_FR
get() { # chemin fichier empreinte
    if [ ! -f "$VOIX/$2" ] || ! echo "$3  $VOIX/$2" | sha256sum -c --status; then
        curl -fL --retry 3 "$BASE/$1/$2" -o "$VOIX/$2"
    fi
    echo "$3  $VOIX/$2" | sha256sum -c --status
}
get upmc/medium fr_FR-upmc-medium.onnx 9abb3800c199148897a9ed64e100d224f3de83579f100044174ad19418f1786f
get upmc/medium fr_FR-upmc-medium.onnx.json e8636ec15dfd5d72db37a02cb5320a20f2b8d339f2a0e4337da64c58a33a5868
get mls/medium fr_FR-mls-medium.onnx 0ed223f78466917f2bae05ee90096ce69ab1fdeb251f55590d0e7422d234e162
get mls/medium fr_FR-mls-medium.onnx.json 252b0b0a6e4cc4949e23eccb956f9c779986c32f934f2f7e2191e5fdc2edca61

WORK="$VOIX/essai"
OUT="$ROOT/echantillons-voix"
rm -rf "$WORK" "$OUT" && mkdir -p "$WORK" "$OUT"
tar -xzf "$VOIX/piper.tar.gz" -C "$WORK"
PIPER="$WORK/piper/piper"
export LD_LIBRARY_PATH="$WORK/piper"

# say modèle locuteur préfixe texte [options piper...]
say() {
    model=$1; speaker=$2; name=$3; text=$4; shift 4
    printf '%s\n' "$text" | "$PIPER" --model "$VOIX/$model.onnx" \
        --espeak_data "$WORK/piper/espeak-ng-data" --speaker "$speaker" \
        --output_file "$OUT/$name.wav" "$@" >/dev/null 2>&1
}

WELCOME="Bienvenue. Madame Dupont."
# Réglages « naturels » : un peu plus de variation de timbre et de rythme.
NATUREL="--noise_scale 0.75 --noise_w 0.9 --length_scale 1.12 --sentence_silence 0.35"
say fr_FR-siwis-medium 0 siwis-actuel "Bienvenue, Madame Dupont." --length_scale 1.18 --sentence_silence 0.25
say fr_FR-siwis-medium 0 siwis-naturel "$WELCOME" $NATUREL
say fr_FR-upmc-medium 0 jessica-naturel "$WELCOME" $NATUREL

# MLS : 125 lecteurs et lectrices de livres audio, voix plus naturelles.
# Une ligne JSON par locuteur, en un seul passage.
i=0
: > "$WORK/mls.jsonl"
while [ $i -lt 125 ]; do
    printf '{"text": "%s", "speaker_id": %d, "output_file": "%s/mls-%03d.wav"}\n' \
        "$WELCOME" "$i" "$OUT" "$i" >> "$WORK/mls.jsonl"
    i=$((i + 1))
done
"$PIPER" --model "$VOIX/fr_FR-mls-medium.onnx" --espeak_data "$WORK/piper/espeak-ng-data" \
    --json-input $NATUREL < "$WORK/mls.jsonl" >/dev/null 2>&1

ls "$OUT" | wc -l
