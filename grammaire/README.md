# Grammaire au collège

Application web pour apprendre, comprendre et réviser la grammaire, de la 6e à la 3e. Elle fonctionne sur téléphone, tablette et ordinateur, s'installe comme une application et marche hors connexion. Les résultats de chaque élève remontent dans un tableau de bord enseignant.

- **Élèves** : `https://votre-domaine/`, avec un code personnel de 6 caractères (sans compte ni adresse e-mail).
- **Enseignant** : `https://votre-domaine/prof`, avec un mot de passe.

Le contenu vient des points de grammaire du Drive (leçons, flashcards, contrôles). Deux points sont complets pour l'instant : **6e-001** (les classes grammaticales) et **3e-001** (classes et fonctions grammaticales). Les 28 autres sont déjà au catalogue, signalés « contenu à venir ».

## Ce que fait l'élève

| Activité | Ce qu'elle fait | Pourquoi |
| --- | --- | --- |
| **Leçon** | La leçon du point, avec le même code couleur que les supports papier : rond = classe, carré = fonction. Chaque notion a son test, un exemple et un piège. Elle se termine par « Vérifie-toi » : 5 questions sans regarder la leçon. | Se tester fait davantage retenir que relire (effet de test). La forme double la couleur pour séparer classe et fonction (double codage). |
| **Cartes** | Les flashcards du Drive. L'élève répond dans sa tête, retourne la carte, puis s'évalue : « Je savais », « J'ai hésité » ou « Je ne savais pas ». Trois boîtes de Leitner, revues chaque jour, tous les 3 jours, puis chaque semaine. | C'est la récupération espacée. Revoir une carte qui n'est pas encore due ne la fait pas avancer : on ne gagne pas une boîte en répétant le même jour. |
| **Exercices** | Des séries de 10 questions corrigées tout de suite, avec une explication qui donne le test. Une erreur revient une fois en fin de série. Seul le premier essai compte. | Le retour immédiat et expliqué corrige l'erreur avant qu'elle se consolide. La bonne réponse est toujours montrée. |
| **Chasse aux mots** | Toucher tous les mots ou groupes demandés dans une phrase. | Repérer en contexte, au lieu de réciter une définition. |
| **Contre la montre** | 60 secondes, record personnel, sans classement. Ce jeu ne s'ouvre qu'à 70 % de réussite sur 10 réponses. | D'abord la justesse, ensuite la vitesse : une automatisation précoce fixe les erreurs. Pas de classement : se comparer aux autres démotive les élèves fragiles. |
| **Révision du jour** | Les cartes dues, les exercices ratés et des exercices déjà réussis, tous points ouverts mélangés. | Mélanger les notions (pratique entrelacée) oblige à choisir la bonne procédure, comme au contrôle et au DNB. |

## Ce que voit l'enseignant

- **Suivi** : un tableau élèves × points, avec un statut, la réussite récente, le nombre de jours actifs sur 7, les cartes en retard et la dernière activité. Export CSV.
- **Statut « Maîtrisé »** : il demande au moins 10 réponses, 85 % de réussite sur les 20 dernières, et 80 % de réussite sur au moins 5 réponses *différées*. Une réponse est différée quand elle arrive 2 jours ou plus après la première rencontre de l'exercice. Réussir juste après la leçon mesure la performance du moment ; seule la réussite différée mesure l'apprentissage.
- **Statut « À consolider »** : moins de 60 % sur les 20 dernières réponses.
- **Erreurs fréquentes** : les exercices les moins réussis de la classe, avec les mauvaises réponses les plus données. Si 12 élèves répondent « nom » pour « honteux », il faut reprendre une conception en classe : ce n'est pas un oubli.
- **Élèves et codes** : ajout par liste, impression des cartes de connexion, nouveau code en cas de perte (la progression est conservée), suppression.
- **Points ouverts** : on ouvre un point quand il a été vu en classe. Les élèves ne voient que les points ouverts.

## Lancer sur son ordinateur (pour essayer)

Il faut [Rust](https://rustup.rs/).

```sh
cd grammaire
cargo run --release
```

Au premier démarrage, le terminal affiche le **mot de passe enseignant** : notez-le, puis changez-le dans le tableau de bord. Ouvrez ensuite `http://localhost:8080/prof`.

## Mettre en ligne

Il faut un petit serveur (VPS) hébergé en France ou dans l'Union européenne, par exemple Scaleway, OVHcloud ou Infomaniak, à partir de 4 à 6 € par mois. Il faut aussi un nom de domaine qui pointe vers ce serveur, et Docker installé dessus.

```sh
git clone https://github.com/Sousoute/classe-facile.git
cd classe-facile/grammaire
echo "DOMAINE=grammaire.mon-domaine.fr" > .env
mkdir donnees && sudo chown 10001 donnees
docker compose up -d --build
docker compose logs grammaire        # affiche le mot de passe enseignant initial
```

Caddy obtient et renouvelle seul le certificat HTTPS. Pour mettre à jour : `git pull && docker compose up -d --build`.

**Sauvegardes.** Tout tient dans `donnees/` : `etat.json` (classes, élèves, codes) et `reponses.jsonl` (le journal des réponses). Copiez ce dossier ailleurs chaque nuit, par exemple avec `rsync` dans une tâche cron.

## Données personnelles (RGPD) : à faire avant d'ouvrir aux élèves

L'application traite des données d'élèves mineurs. **Le responsable du traitement est le chef d'établissement**, pas l'enseignant :

1. Présentez l'outil au chef d'établissement et au délégué à la protection des données (DPO) de l'académie, pour l'inscrire au registre des traitements.
2. Informez les familles : quelles données, quelle finalité, combien de temps.
3. Hébergez dans l'Union européenne, et toujours en HTTPS.

Ce qui est déjà prévu dans l'application :

- **Minimisation.** Un nom d'affichage seulement (« Léa M. » suffit). Pas d'e-mail, pas de date de naissance, pas de traceur, aucune ressource externe. Les adresses IP ne sont pas enregistrées : elles ne servent qu'en mémoire, à bloquer 10 minutes après 8 codes faux.
- **Effacement.** Supprimer un élève, ou sa classe, efface toutes ses réponses du journal.
- **Durée.** En fin d'année, supprimez les classes. La copie `etat.json.bak` disparaît à l'écriture suivante ; vos propres sauvegardes, elles, sont à purger vous-même.

## Ajouter un point de grammaire

Chaque point est un fichier `web/contenu/<niveau>-<numéro>.json`, produit par un script `outils/point_<niveau>_<numéro>.py`. Le script est plus lisible et se corrige plus facilement que le JSON.

1. Copiez `outils/point_6e_001.py`, puis remplacez la leçon, les cartes et les exercices.
2. Lancez `python3 outils/point_6e_002.py`.
3. Dans `web/contenu/catalogue.json`, passez `"disponible": true` pour ce point.
4. Lancez `cargo run -- --verifier` : chaque incohérence est listée (réponse hors des options, identifiant en double, explication manquante…). Le serveur refuse aussi de démarrer si le contenu est incohérent.

Il existe deux types d'exercices :

- `choix` : une phrase avec le mot ciblé entre `[[ ]]`, puis une ou plusieurs questions. Pour le DNB, ce sont classe puis fonction, et les deux doivent être justes. Une liste d'options partagée (les 9 classes) garde son ordre ; une liste propre à la question est mélangée.
- `cible` : une phrase découpée en mots ou en groupes ; l'élève touche ceux que la consigne demande.

Chaque exercice doit avoir une **explication qui donne le test**, pas seulement la réponse.

## Code couleur

Les couleurs des classes et des fonctions se règlent au début de `web/style.css` (`--N`, `--D`, `--S`, `--COD`…). **Alignez-les sur celles de vos leçons et de vos flashcards papier** : la même couleur partout sert d'indice de récupération.

## Limites connues

- Les élèves notent eux-mêmes les cartes (« Je savais »). Les cartes ne comptent donc pas dans le statut de maîtrise : seuls les exercices, corrigés par le serveur, y entrent.
- Un enseignant unique par serveur. Un collègue qui veut l'outil installe son propre serveur, ou on ajoutera plusieurs comptes plus tard.
- Pas encore de lien avec le carnet de notes de Classe Facile : l'export CSV fait la passerelle.

## Organisation du code

| Fichier | Rôle |
| --- | --- |
| `src/main.rs` | Démarrage, configuration par variables d'environnement, `--verifier` |
| `src/contenu.rs` | Lecture, vérification et correction du contenu |
| `src/donnees.rs` | Classes, élèves, codes, journal des réponses, boîtes de Leitner, calcul de la maîtrise |
| `src/http.rs` | Routes HTTP, en-têtes de sécurité, tableau de suivi |
| `web/eleve.js` | Espace élève (file d'envoi hors connexion) |
| `web/prof.js` | Tableau de bord |
| `web/commun.js` | Leçons et moteur d'exercices, communs aux deux |
| `web/sw.js` | Fonctionnement hors connexion |
