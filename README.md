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
- Carnet de notes en matrice visuelle : élèves avec photos en lignes, évaluations en colonnes, notes colorées, moyennes pondérées, et modification des notes/coefficient
- Plan de classe de 24 places avec glisser-déposer ou sélection puis clic
- Coefficients d'évaluation et calcul de la moyenne pondérée par élève
- Icônes personnalisables pour distinguer les classes
- Première version des QCM : création, questions à quatre choix, mode aperçu avec score et marqueur de préparation (pas de connexion réseau élève pour le moment)
- Sauvegarde automatique locale au fil des changements

Les photos choisies sont copiées dans `~/.local/share/classe-facile/photos` pour qu'elles restent disponibles même si le fichier original est déplacé.

## Limites de cette première version

La préparation d'un QCM dans cette version ne le publie pas sur le réseau : les élèves ne peuvent pas encore y répondre depuis leurs ordinateurs. Le partage entre machines et l'import/export ne sont pas non plus intégrés. Pour déployer les QCM, il faudra concevoir une interface web élève et décider comment les postes rejoignent la session, selon le réseau et la disponibilité d'un serveur dans l'établissement.

Les données sont enregistrées sans chiffrement dans votre dossier personnel. Gardez une sauvegarde de `~/.classe-facile.json` et n'y stockez pas d'informations sensibles tant que l'application ne dispose pas de protections adaptées.
