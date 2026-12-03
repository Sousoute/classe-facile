# Contribuer

Bienvenue ! Ce guide est destiné aux collègues qui découvrent Rust et GitHub.

## Préparer l’environnement

1. Installez Rust et Cargo avec [rustup](https://rustup.rs/) (Rust 1.85 ou ultérieur).
2. Clonez le dépôt, puis entrez dans le dossier du projet :

   ```sh
   git clone https://github.com/Sousoute/classe-facile.git
   cd classe-facile
   ```

3. Lancez l’application pour vérifier que l’environnement fonctionne :

   ```sh
   cargo run
   ```

## Avant de proposer une modification

Depuis le dossier du projet, vérifiez le formatage, les avertissements et les tests :

```sh
cargo fmt
cargo clippy -- -D warnings
cargo test
```

Créez une branche pour votre modification, puis ouvrez une pull request GitHub en expliquant le changement et comment le relire ou le tester. Merci !
