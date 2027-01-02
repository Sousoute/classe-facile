# Classe Facile

[![CI](https://github.com/Sousoute/classe-facile/actions/workflows/ci.yml/badge.svg)](https://github.com/Sousoute/classe-facile/actions/workflows/ci.yml)
[![Release](https://github.com/Sousoute/classe-facile/actions/workflows/release.yml/badge.svg)](https://github.com/Sousoute/classe-facile/releases)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

Application de classe en Rust avec interface graphique, conçue pour Linux et Zorin OS. Les données restent sur l'ordinateur dans `~/.classe-facile.json`.

## Journal des modifications

Les changements de chaque version sont décrits dans le [CHANGELOG.md](CHANGELOG.md).

## Démarrer

### AppImage (Zorin OS / Linux x86_64)

Téléchargez la dernière AppImage depuis la page [Releases GitHub](https://github.com/Sousoute/classe-facile/releases), rendez-la exécutable (`chmod +x Classe-Facile-*.AppImage`), puis lancez-la. L'application s'ouvre dans une fenêtre graphique et conserve ses données localement dans `~/.classe-facile.json`.

Pour construire l'AppImage localement, lancez `./scripts/build-appimage.sh`. Cela nécessite Rust/Cargo, `mksquashfs` (paquet `squashfs-tools`) et une connexion Internet au premier lancement, qui télécharge `appimagetool`. Pour rester compatible avec Zorin OS, construisez sur Ubuntu 22.04 ou une version antérieure (glibc ≤ 2.35) ; le script refuse désormais une AppImage qui requiert une glibc plus récente.

### Windows

Téléchargez `Classe-Facile-Windows.exe` depuis la page [Releases GitHub](https://github.com/Sousoute/classe-facile/releases) et ouvrez-le : il n'y a rien à installer. Le fichier n'est pas signé, Windows affiche donc « Windows a protégé votre ordinateur » : « Informations complémentaires », puis « Exécuter quand même ». Pour mettre à jour, remplacez le fichier. Les données sont dans `C:\Users\<nom>\.classe-facile.json`, photos et sauvegardes dans `%APPDATA%\classe-facile`.

La voix et l'enregistrement au micro n'existent pas sous Windows. Le portail élèves demande l'accord du pare-feu, que l'administrateur du poste peut avoir bloqué.

### Mac

Le DMG n'est plus publié depuis la version 1.34.0 ; les versions précédentes restent sur la page des Releases. Le script `./scripts/build-dmg.sh` permet encore d'en construire un sur un Mac, sans vérification automatique.

### Changer d'ordinateur

Paramètres → Changer d'ordinateur → « Exporter mon profil… » crée un fichier `.classefacile` qui contient toutes les données et les fichiers qu'elles citent (photos, couvertures, PDF, sons), protégé par un mot de passe si vous en donnez un. Sur l'autre ordinateur, Linux ou Mac, « Importer un profil… » (sur l'écran d'accueil d'une installation neuve, ou dans les Paramètres) recopie les fichiers dans le dossier de l'application et réécrit les chemins pour cette machine. Avant de remplacer des données existantes, l'application garde une copie du fichier actuel (`….avant-import-<horodatage>`).

### Depuis les sources

Installez Rust depuis [rustup.rs](https://rustup.rs/) si nécessaire, ouvrez un terminal dans le dossier du dépôt (`classe-facile`), puis lancez `cargo run --release`. Les tests se lancent avec `cargo test`.

### Voix

La voix d'accueil et l'annonce des prénoms utilisent [Piper](https://github.com/rhasspy/piper) et la voix française « siwis » (licences dans `assets/voix/LICENCES.md`), téléchargés et vérifiés par `scripts/fetch-voice.sh` puis livrés dans l'AppImage. En développement (`cargo run`), indiquez leur dossier avec `CLASSE_FACILE_PIPER_DIR` ; sans moteur, l'application reste muette. La CI publie des exemples à écouter (artefact `echantillons-voix`).

### Publier une version

Changez le numéro dans `Cargo.toml` (et ajoutez la version au `CHANGELOG.md` et au fichier metainfo), puis fusionnez dans `main`. Le workflow « Release » voit qu'aucune étiquette `vX.Y.Z` n'existe pour ce numéro : il lance les tests, construit l'AppImage, crée l'étiquette et publie la release avec les notes du CHANGELOG, puis y ajoute la version Windows. Une fusion qui ne change pas le numéro ne publie rien.

## Fonctions disponibles

Les fonctions ci-dessous sont disponibles dans l'application locale. Les champs de saisie utilisent l’IME système pour les accents et la composition de texte sous Wayland. Le minuteur est une limite globale de session. Testez le chiffrement, les QCM mélangés et le réseau local dans votre environnement de classe avant de les utiliser lors d’une évaluation.

- Une seule barre, en haut : la classe à gauche, les pages au centre, les réglages à droite ; thème clair ou sombre, couleur d’accent au choix
- Page d’accueil : fond uni, à motif, ou votre propre image, sans perdre la lisibilité du texte
- « Aujourd’hui » : ce qui attend avec la classe (livre en retard, évaluation à compléter, élèves à faire lire, bulletins à joindre), chaque ligne ouvrant le bon écran
- Pour toutes les matières : le module Français (bibliothèque, rallye lecture, fluence, diagnostic de 6e, évaluations nationales) s'allume dans les Paramètres
- Plusieurs classes
- Fiches élèves : ajout, modification des noms/photos et suppression avec confirmation des notes et places associées
- Carnet de notes : élèves en lignes, évaluations en colonnes, saisie au clavier de case en case, tri par nom, par évaluation ou par moyenne, notes en couleur en option
- Plans de classe libres : bureaux déplaçables, photos élèves à glisser-déposer, plusieurs plans enregistrables
- Roulette aléatoire avec noms et photos, bouton de lancement et retrait temporaire des élèves déjà tirés
- Date et coefficient de chaque évaluation dans l'en-tête de sa colonne, modifiables d'un clic ; la moyenne pondérée se recalcule aussitôt, et le survol d'une moyenne en donne le calcul
- Icônes personnalisables pour distinguer les classes
- Carnet : export CSV, statistiques (moyenne, médiane, écart-type, min/max, histogramme), seuils d’accessibilité, périodes trimestrielles et appréciations par élève
- Rallye lecture : portail QCM permanent pour toutes les classes, codes élèves personnels, notes envoyées automatiquement au carnet
- Bilan de l'élève : la courbe de ses notes sur le trimestre ou l'année face à la moyenne de la classe, son évolution et son appréciation, à l'écran ou en PDF (un élève ou toute la classe)
- Podium de la classe : les trois meilleures moyennes d'un trimestre, ou les trois plus grands progrès depuis le précédent, dévoilés en plein écran (photos, musique, feux d'artifice) et exportés en affiche A3 (PDF)
- QCM : multi-réponses, mélange des questions/réponses, minuteur, statistiques par question, import/export JSON et QR code de session
- Plan de classe : dimensions configurables, plusieurs plans enregistrables
- Paramètres : annuler/rétablir, thème sombre, effacement RGPD par élève et chiffrement optionnel Argon2id/XChaCha20-Poly1305 par mot de passe
- Dossiers de QCM par classe : création, filtrage, renommage, suppression et déplacement des questionnaires entre les dossiers
- Sauvegarde automatique locale au fil des changements

Les photos choisies sont copiées dans `~/.local/share/classe-facile/photos` pour qu'elles restent disponibles même si le fichier original est déplacé.

## Envoyer les notes vers Pronote

Pronote n'offre pas d'accès direct aux enseignants ; Classe Facile passe donc par le presse-papiers. Dans le carnet de notes, cliquez l'en-tête d'une évaluation puis « Pronote… » : la fenêtre copie la colonne d'une évaluation, une valeur par ligne, dans l'ordre alphabétique de Pronote (nom puis prénom, sans tenir compte des accents). ABS → A, DISP → D, NR → W (non rendu compté 0) ; case vide sans note. Dans Pronote, créez le devoir avec le même barème, cliquez la case du premier élève et collez. Vérifiez que les deux listes comptent les mêmes élèves : un élève de plus ou de moins décale la colonne.

## Liste du collège

Menu de la classe → **Liste du collège…**

1. Le référent crée un dossier dans Nextcloud et le partage avec ses collègues (avec le droit de modifier : chacun y enregistre ses classes).
2. Dans Classe Facile, chacun tape l'adresse du Nextcloud, clique **Se connecter**, accepte dans son navigateur, puis choisit le dossier. Il n'y a rien à installer. Un dossier de l'ordinateur, synchronisé ou non, convient aussi.
3. Le référent clique **Importer des listes Pronote (PDF)…** : le PDF « Liste des élèves par classe », avec la colonne « Né(e) le ». Importez toutes les classes ensemble, pour qu'un élève qui change de classe soit reconnu.
4. Chaque collègue écrit son nom et coche ses classes.

Le dossier contient `classe-facile-eleves.json` (année, puis pour chaque élève `id`, `nom`, `prenom`, `classe`, `code`) et `professeurs/`, un petit fichier par professeur avec ses classes. Ces fichiers ne sont **pas chiffrés** : toute personne qui a accès au dossier peut les lire. Les notes, commentaires et photos n'y sont jamais écrits. L'effacement d'un élève dans les Paramètres ne touche pas la liste partagée ; un élève absent des listes en disparaît au bout d'un an, lors d'un import.

La connexion à Nextcloud est gardée dans `nextcloud.json`, dans le dossier de l'application, lisible par votre compte seulement et chiffrée si les données le sont. Elle n'est ni dans les profils exportés ni dans les sauvegardes. C'est un mot de passe d'application : « Se déconnecter » l'annule, et on peut aussi le retirer dans Nextcloud (Paramètres → Sécurité). Sous Windows, le proxy réglé dans le système est utilisé, mais pas un script de configuration automatique.

## Classement des QCM

Dans **QCM en ligne**, utilisez la liste **Dossier** pour filtrer les questionnaires. Créez des dossiers (par exemple `6e`, `Livre X`, `Chapitre 2`), choisissez le dossier courant avant de créer un QCM ou changez le dossier d’un questionnaire avec sa liste déroulante. Vous pouvez aussi renommer un dossier ; les QCM qui y sont classés suivent le nouveau nom. Les dossiers sont indépendants pour chaque classe. La suppression d’un dossier conserve ses questionnaires, qui passent dans **Sans dossier**.

## Rallye lecture : portail QCM permanent

Le portail laisse vos QCM ouverts en permanence, pour toutes vos classes à la fois. Chaque élève y répond quand il a fini son livre, et sa note arrive seule dans le carnet.

1. Dans **QCM & rallye**, basculez l'interrupteur **Ouvert** des livres à proposer. Chaque classe ne voit que ses propres QCM.
2. Cliquez sur **Ouvrir le portail**. L'adresse (par exemple `192.168.1.20:8765`) s'affiche ; **QR code au tableau** l'affiche en grand. Le portail se rouvre tout seul à chaque démarrage de l'application.
3. **Imprimer les cartes** ouvre une page de cartes à découper, avec un code personnel de 5 caractères par élève. **Codes élèves** affiche les codes à l'écran et permet d'en générer un nouveau si une carte est perdue.
4. L'élève ouvre l'adresse, choisit sa classe et son nom, puis tape son code. Il voit ses livres « À lire » et « Lus » avec sa note.
5. Chaque réponse crée ou complète une colonne **Rallye — titre du livre** dans le carnet (barème = nombre de questions, coefficient 1, période sélectionnée dans le carnet). Vous pouvez ensuite modifier le barème, le coefficient ou la période de cette colonne : les notes suivantes s'y adaptent.

Règles :

- **Un seul essai par élève et par QCM.** Cliquer sur le titre d'un livre montre qui a répondu, avec sa note ; **Nouvel essai** efface la réponse et la note de l'élève concerné.
- **Limites de temps** (détail du livre) : temps total et/ou temps par question. Le portail envoie une question à la fois et chronomètre lui-même : une réponse arrivée après la limite (5 s de tolérance) ne compte pas, la réponse cochée part toute seule à la fin du temps, et recharger la page reprend la tentative là où elle en était. Une question non validée à temps compte faux.
- On ne peut pas revenir à une question précédente.
- L'élève voit son score, mais pas la correction, pour que les réponses ne circulent pas d'un élève à l'autre.
- Après 8 codes faux, l'élève (et la machine utilisée) est bloqué 10 minutes.
- Annuler (Ctrl+Z) n'efface jamais une réponse reçue entre-temps.
- Corriger un QCM avec **Remplacer depuis un JSON** conserve les réponses déjà reçues. L'export JSON d'un QCM ne contient aucune donnée d'élève.
- **Plus → Importer un QCM (JSON)** accepte plusieurs fichiers à la fois ; un fichier peut contenir un QCM ou une liste de QCM :

```json
[
  {
    "title": "Matilda",
    "questions": [
      { "prompt": "Pourquoi Matilda se réfugie-t-elle à la bibliothèque ?",
        "choices": ["Ses parents méprisent la lecture", "Elle y est punie", "Son école est fermée"],
        "correct_answers": [0] }
    ]
  }
]
```

Limites :

- **Le poste professeur doit être allumé, l'application ouverte, et les élèves sur le même réseau.** Le portail ne fonctionne pas depuis la maison.
- **Testez le réseau du collège avant de lancer le rallye.** Beaucoup de réseaux Wi-Fi d'établissement empêchent les appareils de communiquer entre eux (« isolation des clients »). Dans ce cas, personne ne peut joindre le portail ; seul l'administrateur réseau peut lever ce blocage.
- L'adresse IP du poste peut changer d'un jour à l'autre : c'est pourquoi les cartes imprimées ne l'indiquent pas. Affichez l'adresse ou le QR code de l'application.
- Le minuteur est contrôlé par le navigateur de l'élève, pas par le serveur.
- Comme pour le QCM en direct, le trafic n'est pas chiffré : réservé au réseau local de la classe.

## QCM en réseau local

Dans l’application prof, ouvrez **QCM** puis cliquez sur **Démarrer la session**. Communiquez aux élèves l’adresse locale et le code affichés. Depuis un navigateur sur le même réseau, ils ouvrent cette adresse, saisissent le code et choisissent leur nom. La correction automatique affiche leur score et envoie les résultats au poste professeur. Celui-ci peut importer les notes au carnet.

Le poste professeur doit rester allumé, l’application ouverte et les postes doivent pouvoir communiquer sur le réseau local. Le minuteur est configuré en secondes par QCM ; un temps de 0 signifie sans limite. Les QCM proposent aussi le mélange de questions et de réponses. Si Zorin OS demande d’autoriser la connexion entrante, autorisez-la pour le réseau privé de la classe. Ce petit serveur de classe n’est pas destiné à être exposé directement sur Internet. Les notes sont importées au carnet par le bouton de la session ; l’import crée une évaluation sur le nombre de questions.

## Protection des données

Le chiffrement optionnel utilise Argon2id et XChaCha20-Poly1305. À l’activation, l’ancien fichier JSON est supprimé après écriture réussie du fichier chiffré. La sauvegarde chiffrée est déverrouillée par une demande de mot de passe via Zenity au démarrage (paquet `zenity` requis sous Zorin/Ubuntu). Le mot de passe n’est pas récupérable : conservez-le soigneusement. La désactivation crée une nouvelle copie JSON en clair.

**Sauvegardes.** À chaque enregistrement, l'écriture passe par un fichier temporaire forcé sur le disque puis renommé : une coupure de courant laisse l'ancien fichier ou le nouveau, jamais un fichier vide. Chaque jour, avant la première modification, le fichier de données est copié tel quel (chiffré s'il l'est) dans le dossier `sauvegardes` de l'application (`~/.local/share/classe-facile` sous Linux, `~/Library/Application Support/classe-facile` sur Mac) ; les 30 derniers jours sont gardés, et Paramètres → Sauvegardes permet d'y revenir (une copie des données du moment est gardée à côté du fichier de données). Si un dossier est choisi (clé USB, dossier synchronisé), un profil complet `.classefacile` y est déposé une fois par jour, chiffré avec le mot de passe des données si le chiffrement est activé ; les 7 derniers sont gardés. Le fichier de données porte le numéro de la version qui l'a écrit : une version plus ancienne l'ouvre sans jamais l'écraser, et refuse d'importer un profil plus récent.

**Limite RGPD connue :** l’effacement par élève enlève sa fiche, sa photo, ses notes, places, appréciations et résultats QCM enregistrés dans les données courantes. Les sauvegardes automatiques antérieures (copies quotidiennes des 30 derniers jours, profils déposés dans le dossier de sauvegarde) ne sont pas purgées ; détruisez également les anciennes copies si une suppression légalement conforme l’exige. L’outil ne peut pas retirer les données déjà exportées en CSV/JSON ni les copies hors de ce poste.

## Limites et confidentialité

Les QCM en réseau fonctionnent en prototype sur le réseau local ; ils ne sont pas prévus pour Internet et ne chiffrent pas le trafic. Les élèves choisissent leur nom dans la liste, sans authentification forte : cette solution convient à une première expérimentation surveillée, pas à un examen certifié. Les résultats et les données restent enregistrés localement.

Par défaut, les données sont enregistrées **en clair** dans `~/.classe-facile.json`. Pour les protéger, activez le chiffrement dans **Paramètres** (voir [Protection des données](#protection-des-données)) : le fichier devient alors `~/.classe-facile.secure`. Dans les deux cas, l'application conserve automatiquement les trois versions précédentes (`.bak`, `.bak.1`, `.bak.2`) à côté du fichier ; gardez en plus une copie sur un autre support.

Si une sauvegarde échoue, si le mot de passe est incorrect ou si le fichier est illisible, une fenêtre d'alerte s'affiche. Un fichier illisible n'est jamais écrasé : il est mis de côté sous un nom `.corrupt-*`.

## Organisation du code

| Fichier | Rôle |
| --- | --- |
| `src/main.rs` | Point d'entrée : verrou d'instance unique et ouverture de la fenêtre |
| `src/model.rs` | Données (classes, élèves, notes, QCM…), migration des anciens fichiers, suppression d'un élève |
| `src/storage.rs` | Lecture/écriture du fichier, sauvegardes tournantes, chiffrement, alertes de stockage |
| `src/stats.rs` | Calculs purs : saisie des notes, moyenne pondérée /20, statistiques, seuils de couleur |
| `src/grading.rs` | Fiche d'une évaluation, moyennes et leur calcul, déplacement de case en case |
| `src/dates.rs` | Lecture et écriture des dates, calendrier d'un mois |
| `src/today.rs` | Ce qui attend sur la page « Aujourd'hui » |
| `src/export.rs` | Export CSV du carnet de notes |
| `src/server.rs` | Serveur HTTP local des sessions QCM en direct |
| `src/portal.rs` | Portail QCM permanent (rallye lecture) : identification, tentatives, correction |
| `src/theme.rs` | Palette « Cahier », style egui et police Inter embarquée |
| `src/term.rs` | Bilan d'un élève : ses notes dans l'ordre du temps, sa moyenne, son évolution |
| `src/backdrop.rs` | Fonds de la page d'accueil : couleurs, motifs, contraste du texte |
| `src/icons.rs` | Icônes vectorielles, interrupteur et barre de progression dessinés au trait |
| `src/app.rs` | État de l'interface et actions communes |
| `eleve/portail.html` | Page élève du rallye (servie par le portail, sans dépendance externe) |
| `src/app/` | Une page par fichier ou par dossier, la barre du haut (`navbar.rs`), les boutons de la fenêtre (`titlebar.rs`) et la mise en page (`layout.rs`) |

La police [Inter](https://github.com/rsms/inter) est embarquée dans l'exécutable sous licence SIL Open Font License 1.1 (`assets/fonts/OFL.txt`).

Toutes les données d'un élève (notes, appréciations, places, résultats QCM) sont rattachées à son **identifiant stable**, jamais à sa position dans la liste : supprimer ou réordonner des élèves ne peut pas décaler les notes. Les anciens champs par position (versions ≤ 1.1) ne sont lus que par la migration au chargement ; ils restent écrits vides pour qu'une version antérieure de l'application puisse encore ouvrir le fichier.
