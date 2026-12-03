# Classe Facile

Classe Facile est une application de bureau pour les enseignantes et enseignants sous Linux : un carnet de notes et des outils pratiques pour organiser la classe et créer des QCM, avec des données conservées localement.

## Captures d’écran

Les captures d’écran pourront être ajoutées dans `docs/captures/` :

<!-- Ajouter ici des images enregistrées dans docs/captures/, par exemple ![Carnet de notes](docs/captures/carnet.png) -->

## Fonctionnalités

### Carnet de notes

- Gérez plusieurs classes et leurs fiches élèves : noms et photos modifiables, suppression avec confirmation des notes et places associées.
- Consultez le carnet en matrice visuelle (élèves avec photos en lignes, évaluations en colonnes), modifiez les notes et coefficients, et suivez les moyennes pondérées par élève.
- Exportez le carnet en CSV et consultez les statistiques (moyenne, médiane, écart-type, minimum, maximum et histogramme), les seuils d’accessibilité, les périodes trimestrielles et les appréciations par élève.
- Organisez les QCM en dossiers propres à chaque classe : création, filtrage, renommage, suppression et déplacement de questionnaires. La suppression d’un dossier conserve ses QCM dans « Sans dossier ».
- Les classes peuvent être distinguées par des icônes personnalisables.

### Organisation de la classe

- Créez plusieurs plans de classe enregistrables, configurez leurs dimensions et déplacez librement les bureaux.
- Faites glisser les photos des élèves vers les places.
- Utilisez la roue aléatoire avec noms et photos, puis retirez temporairement les élèves déjà tirés.

### QCM

- Créez des questionnaires à réponses multiples, avec minuteur (limite globale de session), statistiques par question, import/export JSON et QR code de session.
- En réseau local, démarrez une session depuis l’application professeur, puis communiquez aux élèves l’adresse locale et le code. Les élèves rejoignent depuis un navigateur sur le même réseau, choisissent leur nom et obtiennent une correction automatique. Les résultats sont transmis au poste professeur et peuvent être importés au carnet. L’import crée une évaluation sur le nombre de questions.
- Le poste professeur doit rester allumé avec l’application ouverte, et les appareils doivent pouvoir communiquer sur le réseau local. Le minuteur se règle en secondes par QCM ; 0 signifie sans limite. Autorisez, si nécessaire, la connexion entrante pour le réseau privé de la classe.

### Paramètres et données

- L’interface propose la navigation latérale, des couleurs, des panneaux lisibles, un thème sombre, l’annulation et le rétablissement. Les champs de saisie utilisent l’IME système pour les accents et la composition de texte sous Wayland.
- La sauvegarde se fait automatiquement au fil des changements. Les données sont stockées sur l’ordinateur dans `~/.classe-facile.json`.
- Les photos choisies sont copiées dans `~/.local/share/classe-facile/photos`.
- Un chiffrement optionnel par mot de passe est disponible dans les Paramètres : Argon2id et XChaCha20-Poly1305. À l’activation, l’ancien fichier JSON est supprimé après l’écriture réussie du fichier chiffré. Le déverrouillage au démarrage demande le mot de passe via Zenity (paquet `zenity` requis sous Zorin/Ubuntu). Le mot de passe n’est pas récupérable ; conservez-le soigneusement. La désactivation crée une nouvelle copie JSON en clair.
- L’effacement RGPD par élève enlève sa fiche, sa photo, ses notes, places, appréciations et résultats QCM enregistrés dans les données courantes. Les sauvegardes automatiques antérieures ne sont pas purgées ; détruisez aussi les anciennes copies si une suppression légalement conforme l’exige. L’application ne peut pas retirer les données déjà exportées en CSV/JSON ni les copies hors de ce poste.

## Limites connues

- Les données ne sont **pas chiffrées par défaut**. Le chiffrement doit être activé dans les Paramètres. Gardez une sauvegarde de `~/.classe-facile.json` et n’y stockez pas d’informations sensibles sans protections adaptées.
- Le serveur de QCM est un prototype destiné au réseau local, pas à Internet ; le trafic réseau n’est pas chiffré. Il n’y a pas d’authentification forte : un élève peut choisir le nom d’un camarade absent. Utilisez ce mode sous surveillance ; il ne convient pas à un examen certifié.
- Pour une session QCM, l’ordre des questions est unique pour tous les élèves et les réponses ne sont pas mélangées.

## Installation et démarrage

### AppImage (Linux x86_64, notamment Zorin OS)

Téléchargez la dernière AppImage depuis la page [Releases GitHub](https://github.com/Sousoute/classe-facile/releases), rendez-la exécutable puis lancez-la :

```sh
chmod +x Classe-Facile-*.AppImage
./Classe-Facile-*.AppImage
```

Pour fabriquer une AppImage localement, lancez `./scripts/build-appimage.sh`. Il faut Rust/Cargo et `mksquashfs` (paquet `squashfs-tools`) ; une connexion Internet est nécessaire au premier lancement pour télécharger `appimagetool`. Pour rester compatible avec Zorin OS, construisez sur Ubuntu 22.04 ou une version antérieure (glibc ≤ 2.35). Le script refuse une AppImage qui requiert une version plus récente de glibc.

### Depuis les sources

Installez Rust et Cargo (Rust **1.85 ou ultérieur**, édition 2024) depuis [rustup.rs](https://rustup.rs/), puis clonez le dépôt et démarrez l’application :

```sh
git clone https://github.com/Sousoute/classe-facile.git
cd classe-facile
cargo run --release
```

Le script `./lancer.sh` démarre également l’application en mode release.

## Structure du projet

- `src/` : code source Rust de l’application.
- `eleve/index.html` : page web utilisée par les élèves lors des QCM en réseau local ; elle est intégrée à la compilation Rust.
- `scripts/build-appimage.sh` : construction de l’AppImage.
- `.github/workflows/ci.yml` : vérifications CI (formatage, Clippy et tests).
- `.github/workflows/release.yml` : construction et publication des AppImages de release.

## Contribuer

Les contributions et retours sont les bienvenus. Consultez [CONTRIBUTING.md](CONTRIBUTING.md) pour les étapes de démarrage, les vérifications à lancer et l’ouverture d’une pull request.

## Licence

Ce projet est distribué sous licence MIT. Voir [LICENSE](LICENSE).
