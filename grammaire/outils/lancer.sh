#!/bin/sh
# Lanceur pour un hébergeur sans terminal (alwaysdata via WebDAV, FTP…).
# Commande du site :  sh /home/COMPTE/grammaire/lancer.sh
#
# Si un paquet grammaire-alwaysdata.tar.gz a été déposé à côté de ce
# script, il est déballé (programme et pages remplacés, données intactes)
# puis supprimé. Le programme est ensuite rendu exécutable et lancé.
set -e
ici=$(cd "$(dirname "$0")" && pwd)
cd "$ici"
if [ -f grammaire-alwaysdata.tar.gz ]; then
    echo "Nouveau paquet trouvé : mise à jour."
    rm -rf web.nouveau && mkdir web.nouveau
    tar -xzf grammaire-alwaysdata.tar.gz -C web.nouveau
    rm -f grammaire-serveur
    mv web.nouveau/grammaire/grammaire-serveur .
    rm -rf web && mv web.nouveau/grammaire/web web
    rm -rf web.nouveau grammaire-alwaysdata.tar.gz
fi
chmod +x grammaire-serveur
exec ./grammaire-serveur
