#!/bin/sh
# Construit « Classe Facile.app » (binaire universel Apple Silicon + Intel) et
# l'emballe dans Classe-Facile-macOS.dmg. À lancer sur macOS (Xcode Command Line Tools).
#
# Sans compte Apple Developer, l'application est signée « ad hoc » et non notarisée :
# au premier lancement, macOS demande une autorisation (voir « Première ouverture.txt »).
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT"

APP_NAME="Classe Facile"
BIN=classe-facile
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n1)
WORK="$ROOT/target/dmg"
APP="$WORK/root/$APP_NAME.app"
DMG="$ROOT/Classe-Facile-macOS.dmg"

export MACOSX_DEPLOYMENT_TARGET=11.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --target "$target"
done

rm -rf "$WORK" "$DMG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create \
    "target/aarch64-apple-darwin/release/$BIN" \
    "target/x86_64-apple-darwin/release/$BIN" \
    -output "$APP/Contents/MacOS/$BIN"
lipo -info "$APP/Contents/MacOS/$BIN"

# Icône : un jeu de PNG converti en .icns.
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
src="assets/icon/classe-facile-512.png"
for size in 16 32 64 128 256 512 1024; do
    sips -z "$size" "$size" "$src" --out "$WORK/icon-$size.png" >/dev/null
done
cp "$WORK/icon-16.png" "$ICONSET/icon_16x16.png"
cp "$WORK/icon-32.png" "$ICONSET/icon_16x16@2x.png"
cp "$WORK/icon-32.png" "$ICONSET/icon_32x32.png"
cp "$WORK/icon-64.png" "$ICONSET/icon_32x32@2x.png"
cp "$WORK/icon-128.png" "$ICONSET/icon_128x128.png"
cp "$WORK/icon-256.png" "$ICONSET/icon_128x128@2x.png"
cp "$WORK/icon-256.png" "$ICONSET/icon_256x256.png"
cp "$WORK/icon-512.png" "$ICONSET/icon_256x256@2x.png"
cp "$WORK/icon-512.png" "$ICONSET/icon_512x512.png"
cp "$WORK/icon-1024.png" "$ICONSET/icon_512x512@2x.png"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$APP_NAME</string>
    <key>CFBundleDisplayName</key><string>$APP_NAME</string>
    <key>CFBundleIdentifier</key><string>fr.classefacile.app</string>
    <key>CFBundleExecutable</key><string>$BIN</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleDevelopmentRegion</key><string>fr</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.education</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSLocalNetworkUsageDescription</key>
    <string>Le portail élèves est servi sur le réseau de la classe : les téléphones et tablettes s’y connectent.</string>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist"

codesign --force --deep --sign - "$APP"
codesign --verify --verbose "$APP"

ln -s /Applications "$WORK/root/Applications"
cat > "$WORK/root/Première ouverture.txt" <<'TXT'
Installer Classe Facile

1. Glissez « Classe Facile » sur le dossier « Applications ».
2. Ouvrez-le une première fois depuis le dossier Applications.
   macOS affiche « Apple ne peut pas vérifier… » : cliquez sur « OK ».
3. Ouvrez Réglages Système → Confidentialité et sécurité, descendez jusqu’à
   « Classe Facile a été bloqué » et cliquez sur « Ouvrir quand même ».
   Confirmez avec votre mot de passe. Ce n’est à faire qu’une fois.
4. Au premier lancement du portail élèves, autorisez les connexions entrantes
   et l’accès au réseau local : sans cela, les téléphones ne le trouvent pas.

Pour une voix plus belle (accent de France) : Réglages Système → Accessibilité
→ Contenu énoncé → Voix du système → Gérer les voix… → Français → téléchargez
« Audrey » (version Premium si proposée), puis relancez Classe Facile.
Sans cela, l’application utilise Amélie (accent québécois).

Vous venez d’un autre ordinateur ? Sur l’ancien : Paramètres → Changer
d’ordinateur → « Exporter mon profil… ». Sur ce Mac, au premier lancement :
« Importer un profil… » sur l’écran d’accueil. Classes, notes, photos, PDF,
sons et réglages reviennent tels quels.

Vos données sont dans le fichier caché ~/.classe-facile.json.
TXT

hdiutil create -volname "$APP_NAME" -srcfolder "$WORK/root" -fs HFS+ \
    -format UDZO -imagekey zlib-level=9 -ov "$DMG"
hdiutil verify "$DMG"
ls -l "$DMG"
