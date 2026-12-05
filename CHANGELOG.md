# Journal des modifications

Tous les changements notables de Classe Facile sont documentés ici.

Le format s'inspire de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et la numérotation suit [Semver](https://semver.org/lang/fr/).

## [1.2.0] - 2026-12-05

### Amélioré

- Refonte du système visuel egui : palette cohérente, hiérarchie typographique,
  marges harmonisées et états de composants plus soignés.
- Navigation latérale, panneaux, cartes et fenêtres mieux accordés en thèmes
  clair et sombre, sans modifier les données ni les fonctions métier.

## [1.1.6] - 2026-12-04

### Ajouté

- Licence MIT (fichier `LICENSE` et métadonnées du paquet Rust)
- Journal des modifications et métadonnées AppStream dans l'AppImage
- Somme de contrôle SHA256 publiée avec chaque AppImage
- Cache Cargo dans l'intégration continue

### Corrigé

- Notation des QCM, édition et suppression des évaluations, saisie et stockage

## [1.1.5] - 2026-12-04

### Ajouté

- Carnet de notes en matrice visuelle : élèves avec photos, évaluations en
  colonnes, notes colorées, moyennes pondérées par coefficient
- Plans de classe libres et plusieurs plans enregistrables
- Roulette aléatoire avec noms et photos
- QCM multi-réponses avec mélange des questions et réponses, minuteur,
  statistiques par question, dossiers de QCM par classe, import/export JSON
- Session QCM en réseau local avec QR code et import des notes au carnet
- Export CSV, statistiques (moyenne, médiane, écart-type, min/max,
  histogramme), périodes trimestrielles et appréciations par élève
- Thème sombre, annuler/rétablir, effacement RGPD par élève
- Chiffrement optionnel Argon2id / XChaCha20-Poly1305 par mot de passe
- AppImage construite automatiquement pour chaque étiquette `v*`

[1.2.0]: https://github.com/Sousoute/classe-facile/compare/v1.1.6...v1.2.0
[1.1.6]: https://github.com/Sousoute/classe-facile/compare/v1.1.5...v1.1.6
[1.1.5]: https://github.com/Sousoute/classe-facile/releases/tag/v1.1.5
