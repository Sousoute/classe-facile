# Classe Facile

Application de classe en Rust avec interface graphique, conçue pour Linux et Zorin OS. Les données restent sur l'ordinateur dans `~/.classe-facile.json`.

## Démarrer

### AppImage (Zorin OS / Linux x86_64)

L'AppImage prête à l'emploi se trouve dans `Classe-Facile-x86_64.AppImage`. Rendez-la exécutable si besoin (`clic droit → Propriétés → Permissions → Autoriser l'exécution`) puis double-cliquez dessus. L'application s'ouvre dans une fenêtre graphique et conserve ses données dans `~/.classe-facile.json`.

Pour reconstruire l'AppImage, lancez `./scripts/build-appimage.sh`. Cela nécessite Rust/Cargo, `mksquashfs` (paquet `squashfs-tools`) et une connexion Internet au premier lancement du script, qui télécharge `appimagetool`.

### Depuis les sources

Installez Rust depuis [rustup.rs](https://rustup.rs/) si nécessaire, ouvrez un terminal dans le dossier `ClasseFacile`, puis lancez `cargo run --release`.

## Fonctions disponibles

- Interface graphique avec navigation latérale, couleurs et panneaux lisibles
- Plusieurs classes
- Fiches élèves, recherche, photo et suppression
- Carnet de notes avec évaluations, dates, notes maximales et saisie individuelle
- Plan de classe de 24 places avec placement visuel
- Sauvegarde automatique locale au fil des changements

Les photos choisies sont copiées dans `~/.local/share/classe-facile/photos` pour qu'elles restent disponibles même si le fichier original est déplacé.

## Limites de cette première version

Cette première version graphique ne comprend pas encore les QCM en ligne, le partage entre ordinateurs ni l'import/export de fichiers. Pour réaliser les QCM en réseau, il faudra concevoir une interface web pour les postes élèves et décider comment ils rejoignent la session; cela dépend notamment du réseau et de la disponibilité d'un serveur dans l'établissement.

Les données sont enregistrées sans chiffrement dans votre dossier personnel. Gardez une sauvegarde de `~/.classe-facile.json` et n'y stockez pas d'informations sensibles tant que l'application ne dispose pas de protections adaptées.
