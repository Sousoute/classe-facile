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
- Fiches élèves : ajout, modification des noms/photos et suppression avec confirmation des notes et places associées
- Carnet de notes en matrice visuelle : élèves avec photos en lignes, évaluations en colonnes, notes colorées, moyennes pondérées, et modification des notes/coefficient
- Plan de classe de 24 places avec glisser-déposer ou sélection puis clic
- Coefficients d'évaluation et calcul de la moyenne pondérée par élève
- Icônes personnalisables pour distinguer les classes
- Dossiers de QCM par classe : création, filtrage, renommage, suppression et déplacement des questionnaires entre les dossiers
- Sauvegarde automatique locale au fil des changements

Les photos choisies sont copiées dans `~/.local/share/classe-facile/photos` pour qu'elles restent disponibles même si le fichier original est déplacé.

## Classement des QCM

Dans **QCM en ligne**, utilisez la liste **Dossier** pour filtrer les questionnaires. Créez des dossiers (par exemple `6e`, `Livre X`, `Chapitre 2`), choisissez le dossier courant avant de créer un QCM ou changez le dossier d’un questionnaire avec sa liste déroulante. Vous pouvez aussi renommer un dossier ; les QCM qui y sont classés suivent le nouveau nom. Les dossiers sont indépendants pour chaque classe. La suppression d’un dossier conserve ses questionnaires, qui passent dans **Sans dossier**.

## QCM en réseau local

Dans l’application prof, ouvrez **QCM** puis cliquez sur **Démarrer la session**. Communiquez aux élèves l’adresse locale et le code affichés. Depuis un navigateur sur le même réseau, ils ouvrent cette adresse, saisissent le code et choisissent leur nom. La correction automatique affiche leur score et envoie les résultats au poste professeur. Celui-ci peut importer les notes au carnet.

Le poste professeur doit rester allumé, l’application ouverte et les postes doivent pouvoir communiquer sur le réseau local. Si Zorin OS demande d’autoriser la connexion entrante, autorisez-la pour le réseau privé de la classe. Ce petit serveur de classe n’est pas destiné à être exposé directement sur Internet. Les notes sont importées au carnet par le bouton de la session ; l’import crée une évaluation sur le nombre de questions.

## Limites et confidentialité

Les QCM en réseau fonctionnent en prototype sur le réseau local ; ils ne sont pas prévus pour Internet et ne chiffrent pas le trafic. Les élèves choisissent leur nom dans la liste, sans authentification forte : cette solution convient à une première expérimentation surveillée, pas à un examen certifié. Les résultats et les données restent enregistrés localement.

Les données sont enregistrées sans chiffrement dans votre dossier personnel. Gardez une sauvegarde de `~/.classe-facile.json` et n'y stockez pas d'informations sensibles tant que l'application ne dispose pas de protections adaptées.
