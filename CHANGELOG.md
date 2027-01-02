# Journal des modifications

Tous les changements notables de Classe Facile sont documentés ici.

Le format s'inspire de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et la numérotation suit [Semver](https://semver.org/lang/fr/).

## [Non publié]

## [1.42.0] - 2027-01-02

### Ajouté

- Bilan de l'élève : la courbe de ses notes sur le trimestre ou l'année, avec sa moyenne, son évolution depuis le trimestre précédent et votre appréciation. Dans le carnet, cliquez sur la moyenne d'un élève ; dans Réunion parents, onglet « Mon carnet ».
- La moyenne de la classe à chaque évaluation est tracée en pointillés : on distingue une baisse de l'élève d'un devoir difficile pour tous. Un interrupteur la masque, à l'écran et sur le PDF.
- Le bilan s'enregistre en PDF, pour un élève ou pour toute la classe, une page par élève (une suite s'ajoute s'il y a beaucoup d'évaluations). Chaque page ne montre que les notes de l'élève ; votre note privée n'y figure jamais.

## [1.41.0] - 2027-01-02

### Ajouté

- Fond de la page d'accueil (Paramètres → Apparence) : trois unis (Sable, Sauge, Ciel), trois motifs (Vagues, Cahier, Confettis), ou votre propre image. Chaque fond a sa version claire et sa version sombre. « Sable » remplace le blanc et le noir ; « Sans fond » les rend.
- Le texte reste lisible partout : les motifs s'effacent derrière lui, une image passe derrière un panneau presque opaque, et les couleurs s'ajustent pour garder un contraste d'au moins 4,5.
- L'image est recopiée dans le dossier de l'application et suit le profil d'un ordinateur à l'autre. Formats lus : JPEG, PNG, WebP, GIF, BMP.

## [1.40.0] - 2026-12-28

### Ajouté

- Liste du collège : connexion directe à Nextcloud, sous Linux comme sous Windows, sans rien installer. On tape l'adresse, on accepte dans son navigateur, on choisit le dossier partagé. L'application reçoit un mot de passe rien que pour elle, à retirer quand on veut dans les réglages du compte. Un dossier de l'ordinateur reste possible.
- Deux personnes qui importent en même temps ne s'écrasent plus : la seconde est prévenue et recommence.

- Version Windows : un seul fichier, `Classe-Facile-Windows.exe`, à ouvrir sans rien installer. Mêmes données, même liste du collège et mêmes profils que sous Linux. La voix et l'enregistrement au micro restent propres à Linux.

## [1.39.0] - 2026-12-28

### Ajouté

- Liste du collège (menu de la classe) : le référent importe les PDF « Liste des élèves par classe » de Pronote, une ou plusieurs classes à la fois, et la liste se partage par un dossier synchronisé (Nextcloud). Chaque collègue donne son nom, coche ses classes : elles arrivent avec leurs élèves. Un nouvel élève rejoint tout seul les classes reliées ; un élève parti est signalé, jamais retiré.
- Chaque élève de la liste a un identifiant qui ne change pas d'une année à l'autre, et un code affiché, comme « 3A001 ».
- Une classe déjà dans le carnet se relie à la liste après un rapprochement à valider : notes, photos et commentaires ne bougent pas.
- La liste partagée ne contient que l'identifiant, le nom, le prénom, la classe et le code. Le reste du PDF (date de naissance, adresse, tuteur, projet) n'est pas gardé.

## [1.38.0] - 2026-12-28

### Ajouté

- Module Français (Paramètres → Matière) : bibliothèque, rallye lecture, fluence, diagnostic de 6e et évaluations nationales s'allument ou s'éteignent d'un seul interrupteur. Éteint, ces outils disparaissent aussi de « Aujourd'hui », de la réunion parents et du bulletin souvenir ; la page des élèves parle de QCM et non de livres. Rien n'est effacé.
- Une installation neuve démarre sans ce module, pour convenir à toutes les matières ; la page de bienvenue demande « J'enseigne le français ». Sur un ordinateur déjà utilisé, le module reste allumé : rien ne change.
- Grille d'évaluation « Exposé oral », proposée à toutes les matières sur une installation neuve.

## [1.37.0] - 2026-12-27

### Ajouté

- Podium des progrès : à côté de « Moyennes », « Progrès » classe les élèves selon les points de moyenne gagnés depuis le trimestre précédent, coefficients compris. Seuls ceux dont la moyenne a monté y figurent. Même cérémonie, même affiche A3 ; les points gagnés s'écrivent sur les marches, sans la moyenne, et peuvent se masquer.
- Une remarque sous le podium signale un progrès mesuré sur une seule note.

## [1.36.0] - 2026-12-25

### Ajouté

- Podium (menu Suivi, ou menu « ··· » du carnet) : les trois meilleures moyennes de la classe, pour un trimestre ou pour l'année, coefficients compris. Les ex æquo partagent la même marche. Les noms restent cachés à l'ouverture, au cas où l'écran serait déjà projeté.
- « Lancer la cérémonie » : en plein écran, la troisième place, la deuxième puis la première se dévoilent d'un clic ou d'un appui sur la barre d'espace, chacune après un roulement de tambour. La fanfare et les feux d'artifice accompagnent le premier. On peut choisir sa propre musique, régler le volume ou couper le son. Avec « Réduire les animations », pas de feux d'artifice.
- « Affiche A3 » : le podium en PDF, avec les photos, dans le même décor de nuit que la cérémonie, à imprimer au format A3.
- Les moyennes ne s'écrivent sur le podium que si on le demande. Un clic sur un élève permet de choisir sa photo, ou de ne pas la montrer : ses initiales la remplacent.

### Corrigé

- Ouvrir une nouvelle version pendant que l'ancienne est encore ouverte ne faisait rien, sans le dire. La nouvelle s'installe maintenant et demande de fermer puis de rouvrir l'application.

## [1.35.0] - 2026-12-24

### Ajouté

- Carnet de notes : la date de chaque évaluation s'affiche dans l'en-tête de sa colonne, au-dessus de son coefficient. Un clic sur l'en-tête ouvre une fiche à côté de la colonne : nom, date (tapée ou choisie dans un calendrier), coefficient (0,5 à 4 d'un clic, ou une valeur libre), barème, période. La colonne « Moyenne » se recalcule à mesure ; dessous, le total des coefficients.
- Le survol d'une moyenne montre son calcul, note par note.

### Modifié

- Le menu de gauche disparaît au profit d'une seule barre en haut : la classe à gauche, les pages au centre (Classe, En classe, Suivi), les réglages et les boutons de la fenêtre à droite. « Annuler » et « Rétablir » sont dans le menu de la classe. Fond blanc, filets fins au lieu des cadres.
- « Aujourd'hui » : la date en grand, une phrase qui dit ce qui attend, et une ligne par chose à faire, cliquable en entier. « Compléter » ouvre directement la première case vide de l'évaluation. Une évaluation datée d'un jour à venir ne réclame plus de notes.
- Carnet : il s'ouvre sur le trimestre en cours ; l'en-tête et la moyenne de la classe restent visibles en descendant ; les notes en couleur deviennent une option du menu « ··· », où passent aussi la vue par évaluation, les grilles et l'export CSV.
- Vue par évaluation : les élèves se rangent en colonnes, à la lecture comme à la saisie.
- Appréciations : elles s'enregistrent au fil de la frappe, sans bouton.
- Minuteur : l'anneau et les chiffres occupent la page, les réglages s'effacent pendant le décompte. Avant le départ, « −1 min » et « +1 min » changent la durée. « Projeter » garde l'anneau seul en plein écran.
- Première ouverture : la page de bienvenue demande juste le nom de la première classe.
- Suppression d'une évaluation, d'un élève ou d'une classe : la même demande de confirmation, qui dit ce qui sera perdu.
- Champs de saisie plus hauts, cartes d'une même page de même largeur.

### Corrigé

- Carnet : après une note et Entrée, Ctrl+Z pouvait mettre l'ancienne note de l'élève dans la case du suivant. Il annule maintenant la note, et rien d'autre.
- Fermer la fenêtre pendant une saisie ne perd plus ce qui vient d'être tapé.
- Dans un texte en cours d'écriture, Ctrl+Z défait la frappe et non la dernière action faite ailleurs. Ctrl+Maj+Z rétablit, comme Ctrl+Y.
- Supprimer une classe alors que deux portent le même nom retire bien celle qu'on a choisie.

## [1.34.1] - 2026-12-23

### Corrigé

- L'icône et l'épingle du dash tiennent d'une mise à jour à l'autre. L'application se copie dans `~/.local/share/classe-facile/app` et le raccourci vise toujours cette copie : on peut supprimer les fichiers téléchargés. Pour mettre à jour, il suffit d'ouvrir une fois la nouvelle AppImage.

## [1.34.0] - 2026-12-22

### Modifié

- Sous Linux, la fenêtre a sa propre barre de titre, avec les boutons réduire, agrandir et fermer à la manière de Windows : traits fins, fond gris au survol, rouge pour fermer. Elle est la même partout, y compris sous Wayland, où le système laissait une barre de secours rudimentaire. On déplace la fenêtre par la barre, un double-clic l'agrandit, les bords la redimensionnent. Le Mac garde ses boutons.
- Seule l'AppImage est publiée désormais : plus de DMG pour Mac.

### Corrigé

- Minuteur : le fond gris de l'anneau débordait à l'extérieur et était rogné.

## [1.33.0] - 2026-12-21

### Modifié

- Minuteur : un anneau qui se vide, à la couleur de l'application, au lieu du disque rouge plein ; il passe à l'orange dans la dernière minute seulement. Les chiffres sont au centre de l'anneau ; les durées se choisissent dans un sélecteur.
- Roulette : six nuances de la couleur d'accent, claires et foncées en alternance, au lieu des quatre couleurs primaires ; flèche et étoile assorties.
- Élèves : une liste compacte dans une seule carte ; « Supprimer » passe dans le menu « ··· » de chaque ligne, loin de « Modifier » ; le tri se choisit dans un sélecteur.
- Plan de classe : « Placer les élèves / Déplacer les bureaux » devient le sélecteur principal ; « + Bureau » n'apparaît qu'en déplaçant les bureaux, « Élèves… » qu'en plaçant les élèves ; le mode d'emploi passe en infobulle (« Comment faire ? »).
- Onglets uniformes, soulignés, sur la Banque, la Bibliothèque, les Évaluations nationales et le Diagnostic 6e ; sélecteurs pour le trimestre de fluence et le thème des Paramètres.
- Fluence : « Faire lire » pour qui n'a pas lu ; « Refaire lire » en simple lien ; les deux cartes ont la même largeur.
- Bibliothèque : étiquettes neutres marquées d'un point de couleur, en accent quand elles sont choisies ; titres de rayon neutres.
- Rallye : les tuiles de chiffres se ressemblent toutes ; seul le nombre d'élèves sans livre lu passe en orange.
- Diagnostic 6e : le « Déroulement conseillé » se replie dès que les premières copies arrivent.
- Pages élèves (portail, diagnostic, QCM) : mêmes couleurs que l'application, vert et gris, au lieu du vert sapin et or ou du bleu.

## [1.32.0] - 2026-12-21

### Modifié

- L'accueil devient « Aujourd'hui » : la date, puis la liste de ce qui attend, le plus pressé en tête (livres en retard, productions d'écrit du diagnostic à corriger, notes à saisir, élèves sans fluence ce trimestre, bulletins manquants avant la réunion). Chaque ligne mène à l'écran où l'on règle la chose. À droite : l'état du portail avec un bouton pour l'ouvrir ou le fermer, la médiane de fluence de la classe face au repère de fin de 6e, les livres prêtés.
- Barre latérale plus calme : l'écran actif est signalé par un fond pâle et un libellé en couleur, sans aplat plein. En bas, une seule ligne regroupe Paramètres, Annuler et Rétablir. Le numéro de version est désormais en bas des Paramètres.
- Boutons secondaires blancs avec un filet, cartes bordées d'un filet et d'une ombre à peine visible, titres un peu moins gros : une même règle sur tous les écrans.
- Réunion parents redessinée pour se lire d'un coup d'œil, parents assis en face :
  - en tête, l'élève, le choix du trimestre, « Joindre un bulletin » et « Bulletin souvenir » ;
  - quatre chiffres clés : moyenne générale et celle de la classe, avis du conseil de classe, fluence et ses progrès depuis le T1, profil de lecteur ;
  - l'araignée et les matières côte à côte ; chaque matière a sa barre, le trait de la moyenne de la classe et son évolution depuis le T1 ; un clic sur une matière déplie l'appréciation du professeur ; la synthèse est dessous ;
  - le reste en onglets (Fluence, Diagnostic 6e, Évaluations nationales, Mon carnet, Note privée) : un seul sujet à l'écran à la fois. La note privée se referme en passant à l'élève suivant.
- Carnet de notes : onglets de trimestre neutres, soulignés quand ils sont choisis, au lieu des aplats de couleur ; « Tableau / Par évaluation » en sélecteur ; le mode d'emploi de la saisie passe en infobulle (« Raccourcis de saisie ») ; les appréciations de période prennent toute la largeur. Dans l'onglet « Tout », chaque colonne rappelle son trimestre.

## [1.31.0] - 2026-12-19

### Ajouté

- Bulletin souvenir en PDF (Réunion parents, bouton « Bulletin souvenir (PDF)… ») : pour un élève ou pour toute la classe, au trimestre choisi. Une page A4 soignée à garder : bandeau à son nom, chiffres clés (moyenne générale et moyenne de la classe, fluence, mention, assiduité), chaque matière avec sa moyenne, une barre, le trait de la moyenne de la classe et l'appréciation du professeur, le graphique araignée (élève et classe), la courbe de fluence sur l'année avec les repères du programme, et la synthèse du conseil de classe. De longues appréciations font passer la suite sur une deuxième page, sans couper une matière.
- Paramètres : nom du collège, affiché en tête du bulletin souvenir.

### Modifié

- La lecture du bulletin PDF (Pronote) récupère aussi l'appréciation de chaque professeur, sans les éléments de programme ni le nom de l'enseignant ; une matière sans note mais avec une appréciation (Technologie…) est gardée. Les appréciations se corrigent dans « Corriger », sous chaque matière.

## [1.30.0] - 2026-12-19

### Ajouté

- Évaluation diagnostique de 6e (menu « Suivi », visible seulement pour une classe dont le nom commence par 6) : six épreuves sur les attendus de fin de CM2, passées par les élèves sur les PC de la salle avec leur code personnel, comme les QCM du rallye.
  - Épreuves : compréhension de l'oral (texte entendu deux fois, enregistré avec votre voix, puis questions sans le texte), compréhension de l'écrit (texte affiché à côté des questions), vocabulaire, grammaire et conjugaison, dictée (lue en entier, puis morceau par morceau avec deux écoutes, puis relue ; l'élève tape sa copie, avec une barre d'accents) et production d'écrit (suite de récit, compteur de mots). Un contenu original est fourni pour chaque épreuve ; tout se modifie (textes, questions, bonne réponse, compétence visée).
  - Préparation : vous enregistrez votre voix depuis l'application (ou importez un fichier son) pour le texte de l'oral, ses questions et chaque morceau de la dictée. Une épreuve ne s'ouvre qu'une fois complète ; un interrupteur l'ouvre ou la ferme aux élèves.
  - Côté élève : une question par écran, choix mélangés différemment d'un élève à l'autre, « Je ne sais pas » toujours proposé (et compté à part), vérification avant envoi, brouillon conservé si la page se recharge. Aucun score n'est montré à l'élève.
  - Correction : automatique pour les QCM et la dictée (alignement mot à mot, compétence par compétence : orthographe lexicale, accords dans le groupe nominal, accord sujet-verbe, terminaisons verbales, homophones). Un clic sur un mot de la dictée corrige la correction automatique. La production d'écrit se note avec une grille de cinq critères sur trois niveaux.
  - Résultats : un pourcentage par épreuve, en niveaux (à besoins sous 50 %, fragile jusqu'à 79 %, satisfaisant à partir de 80 %), la copie de chaque élève, et des groupes de besoin par compétence avec une piste de travail.
  - Profil de lecteur : la première fluence de l'année croisée avec la compréhension de l'oral distingue un problème de décodage (sous 110 mots/min, repère de fin de CM1) d'un problème de compréhension.
  - Réunion parents : sous la fluence, le niveau de l'élève à chaque épreuve, les points à travailler et son profil de lecteur. L'évaluation ne compte pas dans la moyenne.

## [1.29.0] - 2026-12-18

### Ajouté

- Fluence de lecture (menu « Suivi ») : un score de mots correctement lus en une minute, une passation par trimestre.
  - Textes : importez un PDF (le texte est extrait, les mots coupés en fin de ligne sont recollés, le titre est proposé) ou collez le texte, puis relisez-le. Les textes servent à toutes vos classes ; par défaut, la classe reprend le texte qu'elle a déjà lu ce trimestre, et un avertissement signale les élèves qui en ont lu un autre.
  - Passation : chronomètre d'une minute (arrêt seul, sonnerie si le son du minuteur est activé, ou « Arrêter : texte fini »). Vous touchez les mots mal lus pendant la lecture, puis le dernier mot lu. Le score s'affiche aussitôt : mots lus, erreurs, mots correctement lus par minute et précision. Un score invraisemblable (plus de 250 mots/min) est signalé. Enfin, « Élève suivant » passe au premier élève sans score pour ce trimestre.
  - Tableau de la classe : T1, T2, T3 et médiane par trimestre ; le détail et les mots mal lus s'affichent au survol.
  - Réunion parents : sous le graphique araignée, les scores de l'élève par trimestre face à la médiane de la classe, avec la progression depuis le premier score et les mots mal lus à la dernière passation.
  - Repères du programme (cycle 3) : 120 mots/min en fin de CM2, 130 en fin de 6e. Dans le tableau, les scores sous le repère sont en couleur (en 6e : sous 120 ; dans les autres classes : sous 130) ; en réunion, l'objectif de fin de 6e est tracé sur les barres et une phrase situe le dernier score. Le niveau de la classe se lit dans son nom (« 6e A », « 6ème B », « 601 »).

### Modifié

- Barre latérale : sur un écran bas (portable de 768 px), les entrées se resserrent pour que « Réunion parents » ne passe plus sous « Paramètres ».

## [1.28.2] - 2026-12-18

### Corrigé

- Élèves : une fiche ouverte avec « Modifier » restait ouverte quand « Annuler » ramenait dans une autre classe ; « Enregistrer l'élève » écrasait alors l'élève de même rang dans cette classe (nom, photo, commentaire, LSU et bulletins d'un autre élève). De même, une suppression en attente de confirmation (« Supprimer définitivement ») visait, après ce même « Annuler », l'élève de même rang de l'autre classe ; l'effacement des données personnelles (Paramètres) reposait sur le même rang. La fiche et les confirmations désignent maintenant l'élève par son identifiant et se ferment au changement de classe ; une fiche dont l'élève a été supprimé entre-temps refuse de s'enregistrer.
- Grilles d'évaluation : en modifiant une grille, « Dupliquer » ou « Supprimer » sur une autre grille placée au-dessus décalait la liste ; « Enregistrer la grille » écrasait alors une autre grille (la copie qu'on venait de faire disparaissait). La grille modifiée est désormais retrouvée par son contenu ; supprimer une autre grille ne ferme plus l'éditeur, et une grille disparue entre-temps (Annuler) est enregistrée comme nouvelle au lieu d'un faux « Grille enregistrée ».
- Grilles d'évaluation : « Modifier la grille » ouvert sur une évaluation puis un changement de classe laissait l'éditeur en attente ; il réapparaissait sur une évaluation de l'autre classe, avec la grille de la première, et « Enregistrer » remplaçait la grille de cette évaluation. L'éditeur se ferme au changement de classe et ne s'affiche que sur son évaluation.

### Modifié

- Élèves : la confirmation de suppression nomme l'élève supprimé.
- Réorganisation interne de l'écran Élèves (liste, fiche, pièces jointes séparées ; enregistrement d'une fiche testé à part).
- Réorganisation interne des grilles d'évaluation (écran d'évaluation, dessin de la grille, modèles et éditeur séparés).

## [1.28.1] - 2026-12-18

### Modifié

- Carnet de notes : le champ du nom d'onglet (« + » ou clic droit, « Renommer l'onglet ») prend le curseur dès qu'il s'ouvre ; on tape le nom sans cliquer dedans. En renommage, l'ancien nom est sélectionné et la frappe le remplace. Après un nom refusé, le curseur reste en fin de texte pour le corriger. Échap ferme le champ.

## [1.28.0] - 2026-12-18

### Corrigé

- Création d'un QCM : après une question à plusieurs bonnes réponses, ces réponses restaient cochées de force dans toutes les questions suivantes, qui enregistraient donc de mauvaises bonnes réponses. Chaque nouvelle question repart désormais de zéro.
- QCM créés ou importés avant la première ouverture du portail : ils partageaient le même identifiant ; ouvrir la fiche de l'un ouvrait celle des autres, et renommer l'un pouvait renommer un autre. Chaque QCM reçoit maintenant son identifiant dès sa création.
- Bibliothèque : un prêt, une suppression de livre ou un dédoublement en deux jeux refusés (« plus aucun exemplaire », « encore prêté », « déjà leurs deux jeux ») effaçaient l'historique « Rétablir » : une modification qu'on venait d'annuler ne pouvait plus être rétablie. Une action refusée ne touche plus à l'historique.
- « Remplacer depuis un JSON » : un fichier dont une seule question n'indiquait pas ses bonnes réponses ramenait toutes les questions à une bonne réponse unique. Le fichier est désormais vérifié comme à l'import (question par question, plusieurs QCM refusés), et la couverture du livre est conservée si le fichier n'en a pas.
- Banque : des élèves choisis avec « Choisir des élèves » restaient choisis après un changement de classe ; « Gain pour 2 élève(s) » créditait alors, dans la banque de la nouvelle classe, des élèves de l'ancienne. La sélection, la fiche ouverte, le donateur, l'élève mystère et la case « Je confirme » de la remise à zéro sont désormais oubliés en changeant de classe, et un gain ne va qu'aux élèves de la classe affichée.
- Banque : un don refusé (« Le porte-monnaie ne contient que 0 € ») ou un achat refusé effaçait l'historique « Rétablir ». Une action refusée ne touche plus à l'historique.
- Banque : une frappe dans un champ (objectif, récompense, motif) moins de deux secondes après « Annuler » se fondait dans l'étape précédente ; le « Annuler » suivant défaisait aussi l'action d'avant (par exemple un euro collectif). Chaque champ forme maintenant sa propre étape, et une annulation en ouvre une nouvelle.
- Réunion parents : une correction de bulletin ouverte restait affichée après un changement de classe, sous un autre élève ; « Enregistrer » annonçait « Bulletin enregistré » sans rien enregistrer. La saisie ne s'affiche plus que sous son propre élève, elle se ferme si son bulletin est retiré, et un bulletin disparu est signalé au lieu d'un faux succès.
- Réunion parents : sur l'araignée, les noms de matières longs (« Arts plast. ») étaient rognés par le bord du graphique. Le graphique leur laisse la place.
- Réunion parents : la fiche des évaluations nationales débordait à droite de la carte (barres coupées) et « À besoins » chevauchait « Fragile ». La fiche se resserre dans la place disponible, avec les noms courts des domaines (« Oral », « Écrit »…, nom complet au survol).
- Portail élèves : quand la réponse du portail se perdait sur le wifi du collège, l'élève qui touchait « Réessayer l'envoi » lisait « Temps écoulé : ta réponse précédente n'a pas été comptée », alors qu'elle l'avait été. Seule une réponse vraiment arrivée trop tard est annoncée hors délai. Si c'était la dernière question, l'élève retrouve sa note au lieu d'un message « tentative plus valable » ; la note n'est jamais envoyée deux fois au carnet.
- Rallye lecture : chaque réponse reçue du portail réécrivait toute la colonne du livre dans le carnet. Une note saisie à la main (QCM fait sur papier, note corrigée par l'enseignant) était effacée ou remise à la note du portail, et un « NR » disparaissait de la moyenne, dès qu'un autre élève envoyait son rallye. Seule la note de l'élève qui vient de répondre est désormais écrite.

### Modifié

- QCM & rallye : en changeant de classe, le dossier affiché revient à « Tous les QCM » et la fiche dépliée, l'aperçu ou le renommage en cours sont abandonnés ; le brouillon de QCM est conservé.
- QCM & rallye : renommer un livre, changer son mélange ou remplacer ses questions met aussitôt à jour le portail élèves s'il est ouvert.
- Bibliothèque : après un changement, un ajout ou une suppression de classe, le prêt propose de nouveau la classe active (les rangs des classes ont pu changer).
- Réunion parents : « Afficher mon commentaire privé » vaut pour l'élève affiché seulement, comme « Afficher aussi les retraits » : en passant à l'élève suivant, devant ses parents, son commentaire est de nouveau masqué.
- Réunion parents : un bulletin joint dont le nom de fichier indique un autre trimestre (« …_T3.pdf » rangé au Trimestre 1) est signalé.
- Évaluations nationales : en changeant de classe, le groupe affiché, la fiche ouverte et un import en cours de vérification sont abandonnés (les élèves de l'import ont été reconnus dans l'autre classe) ; la matière choisie reste. Choisir dans une fiche le niveau qu'elle a déjà ne crée plus d'étape « Annuler » vide.
- Réorganisation interne des données (classes, notes, plans, QCM, portail et migration des anciens fichiers séparés).
- Réorganisation interne du portail élèves (état, tentative chronométrée, transport HTTP et tests séparés).
- Réorganisation interne de l'écran Évaluations nationales (code découpé en parties courtes ; groupes, corrections de fiche et vérification de l'import testés à part).
- Réorganisation interne de l'écran Réunion parents (code découpé en parties courtes, saisie d'un bulletin, évolutions et moyennes du carnet testées à part).
- Réorganisation interne de la banque (code découpé en parties courtes, motifs, semaine et messages testés à part).
- Réorganisation interne de la bibliothèque (code découpé en parties courtes, recherche, tri des prêts et enregistrement d'une fiche testés à part).
- Réorganisation interne de l'écran QCM & rallye (code découpé en parties courtes, règles testées à part).
- Carnet de notes, vue « Tableau » : en changeant de classe, un onglet qui n'existe pas dans la nouvelle classe laisse place à « Tout » au lieu d'un tableau vide ; une case en cours de saisie est abandonnée.
- Réorganisation interne du tableau de notes (code découpé en parties courtes, tri et déplacement au clavier testés à part), sans changement visible.

## [1.27.2] - 2026-12-18

### Corrigé

- Carnet de notes : en passant d'une classe à une autre de même effectif, l'appréciation en cours de l'ancienne classe restait affichée et « Enregistrer » l'attribuait à un élève de la nouvelle classe. Même risque pour une évaluation en cours de modification. Ces brouillons sont désormais abandonnés au changement de classe.

### Modifié

- Vue « Par évaluation » : ABS, DISP et NR se saisissent aussi dans la création et la modification d'une évaluation (ils étaient refusés) et s'affichent tels quels ; les notes s'écrivent avec une virgule.
- Réorganisation interne du carnet de notes (code découpé en parties courtes, règles testées à part).

## [1.27.1] - 2026-12-18

### Modifié

- Réorganisation interne du plan de classe (code découpé en parties courtes, règles de placement testées à part), sans changement visible.

## [1.27.0] - 2026-12-17

### Ajouté

- Sauvegardes quotidiennes : chaque jour, avant la première modification, une copie des données est gardée (30 jours). Paramètres → Sauvegardes permet de revenir à un jour précédent ; une copie des données du moment est conservée.
- Copie quotidienne vers un dossier choisi (clé USB, dossier synchronisé) : un profil complet `.classefacile`, photos et PDF compris, chiffré si le chiffrement des données est activé ; les 7 derniers sont gardés. Bouton « Sauvegarder maintenant ».

### Modifié

- Enregistrement forcé sur le disque avant remplacement du fichier : une coupure de courant ne peut plus laisser un fichier de données vide.
- Le fichier de données porte le numéro de version qui l'a écrit. Une version plus ancienne de Classe Facile l'ouvre sans l'écraser (rien n'est enregistré tant qu'elle n'est pas mise à jour) et refuse d'importer un profil plus récent : plus de perte silencieuse entre deux ordinateurs qui n'ont pas la même version.
- Importer un profil conserve le dossier de sauvegarde choisi sur cet ordinateur.

## [1.26.0] - 2026-12-13

### Ajouté

- Copier pour Pronote : depuis une évaluation (bouton dans « Modifier l'évaluation » ou clic droit sur l'en-tête de colonne), la colonne de notes est copiée dans l'ordre alphabétique des élèves de Pronote, prête à coller dans un devoir. ABS, DISP et NR deviennent les codes Pronote A, D et W ; les notes peuvent être ramenées sur 20. Un aperçu numéroté permet de vérifier l'ordre avant de coller.

## [1.25.0] - 2026-12-13

### Ajouté

- Changer d'ordinateur : Paramètres → « Exporter mon profil… » crée un seul fichier `.classefacile` avec toutes les données et tous les fichiers qu'elles citent (photos, couvertures, PDF de bulletins et d'évaluations, sons), protégé par mot de passe si on le souhaite. « Importer un profil… » le reprend sur une autre machine, Linux ou Mac : les fichiers sont recopiés et les chemins réécrits pour la nouvelle machine. Le bouton d'import apparaît aussi sur l'écran d'accueil d'une installation neuve. Avant de remplacer des données existantes, une copie du fichier actuel est gardée.
- Retour de la version Mac : un DMG universel (Apple Silicon et Intel) est de nouveau publié avec chaque version, à côté de l'AppImage.

## [1.24.1] - 2026-12-12

### Corrigé

- Plan de classe : un élève sorti de son bureau et lâché à côté d'un autre bureau créait un bureau supplémentaire et laissait l'ancien vide. Il s'assoit désormais au bureau le plus proche, et s'il est lâché loin de tout bureau, il retourne à sa place.

### Ajouté

- Plan de classe : une croix apparaît au survol d'un bureau pour le supprimer (tous les bureaux en mode « Déplacer les bureaux », les bureaux vides sinon). Le clic droit reste possible ; « Annuler » remet le bureau.

## [1.24.0] - 2026-12-11

### Modifié

- Nouvelle apparence inspirée de macOS : barre latérale grise organisée en sections (Classe, En classe, Suivi), cartes blanches sans bordure avec ombre douce, boutons neutres et bouton principal coloré, champs de saisie gris, titres plus grands, fenêtres arrondies. Le thème sombre suit la même logique.
- Accueil repensé : date du jour, tuiles de chiffres clés avec pastilles colorées, six raccourcis (Élèves, Carnet de notes, Plan de classe, QCM, Minuteur, Roulette) qui se soulèvent au survol.
- Paramètres réorganisés en sections : Apparence, Voix, Chiffrement, effacement des données d'un élève.

### Ajouté

- Animations : apparition en fondu des pages, pastille de sélection qui glisse dans la barre latérale, interrupteurs animés à la place des cases à cocher, chiffres de l'accueil qui défilent, notifications qui montent du bas puis disparaissent d'elles-mêmes.
- Choix de la couleur d'accent (huit couleurs) dans les paramètres.
- Option « Réduire les animations » pour les postes lents ou les personnes que le mouvement gêne.

## [1.23.0] - 2026-12-11

### Modifié

- Cartes de connexion du portail QCM : un PDF à imprimer recto verso remplace la page web. Recto : photo (ou initiales), nom et prénom ; verso : le code en gros caractères. Le verso est disposé en miroir pour tomber au dos de la bonne carte avec une impression « retournement sur le bord long ». Dix cartes par feuille A4, traits de coupe pointillés ; les noms longs passent sur deux lignes.

## [1.22.0] - 2026-12-10

### Ajouté

- Évaluations nationales (nouvel onglet) : résultats de début de 6e en français et en mathématiques, domaine par domaine. Import des fiches individuelles scannées en PDF (un fichier par élève ou toute la classe dans un seul fichier) : les barres sont mesurées sur l'image, la matière, l'année et l'élève sont reconnus dans le texte du scan, et tout se vérifie avant d'enregistrer (les barres posées sur une limite sont signalées). Saisie et correction à la main en cliquant dans la barre.
- Vue de la classe : une barre par domaine répartit les élèves en « À besoins », « Fragile », « Satisfaisant » ; un clic sur une couleur donne la liste des élèves, prête pour des groupes de besoin. Tableau élève par élève avec une mini-barre par domaine.
- Réunion parents : la fiche de l'élève s'affiche, dessinée comme celle du ministère.

### Modifié

- Barre de gauche un peu plus serrée pour accueillir le nouvel onglet.

## [1.21.0] - 2026-12-09

### Ajouté

- Minuteur projetable (nouvel onglet) : un disque rouge qui se vide comme un minuteur de classe, durées toutes prêtes (1 à 30 min) ou au choix, ±1 min en cours de route, chiffres masquables, carillon de fin. « Projeter » passe en plein écran sans la barre de gauche (Échap pour revenir) ; Espace lance ou met en pause. Le temps restant reste visible dans la barre de gauche quand on change d'onglet.
- Réunion parents : la Banque de la classe s'affiche sous le bulletin (ou à sa place s'il n'y en a pas) : euros gagnés, solde, récompenses et motifs de gain. Les retraits sont masqués par défaut ; une case les montre pour l'élève en cours seulement.

### Modifié

- Seule la version Linux (AppImage) est désormais publiée : la version Mac (DMG) n'est plus construite.

## [1.20.0] - 2026-12-09

### Ajouté

- QCM : renommer un QCM (double-clic sur son titre, ou « ⋯ » → « Renommer »). Entrée valide, Échap annule.

### Modifié

- QCM : le bouton « Importer un QCM (JSON) » est visible directement dans la liste, au lieu d'être caché dans « Plus » ; ce menu s'appelle désormais « Dossiers ».

## [1.19.0] - 2026-12-09

### Ajouté

- Banque de la classe (nouvel onglet « Banque ») : un porte-monnaie par élève, crédité ou débité avec un motif (Participation, Entraide, Bavardage…), jamais en dessous de zéro.
- Gain pour toute la classe ou pour des élèves choisis ; absents du jour mis de côté (la liste se vide le lendemain).
- Magasin de récompenses modifiable : « Acheter » ne propose que les élèves présents qui ont assez.
- Coffre-fort collectif avec objectif, euro collectif, dons des élèves, élève mystère et historique.
- Fiche de chaque élève : solde, bilan de la semaine, motifs les plus fréquents, derniers mouvements.
- Motifs modifiables, retraits désactivables, remise à zéro ; tout s'annule avec « Annuler ».
- Musique de la banque : un morceau choisi sur l'ordinateur (MP3, M4A, OGG, WAV, FLAC) joue en boucle tant que l'onglet Banque est ouvert, avec volume réglable et case « Musique » pour couper.

## [1.18.1] - 2026-12-08

### Corrigé

- Thème sombre : les noms des élèves, les chiffres de l'accueil et les textes secondaires restent lisibles sur fond sombre (Élèves, Accueil, Notes, QCM, Roulette, Réunion, portail).
- Thème sombre : les boutons d'accès rapide de l'accueil prennent une teinte sombre.

### Modifié

- Le choix du thème sombre est mémorisé d'une ouverture à l'autre.

## [1.18.0] - 2026-12-08

### Ajouté

- **Trier les élèves par nom ou par prénom** (page Élèves, « Trier par » :
  Nom, Prénom, Ordre d'ajout). L'ordre vaut pour toutes les classes et tous
  les écrans : carnet de notes, réunion parents, grilles d'évaluation, prêts
  de la bibliothèque. Par nom, les élèves s'affichent « MARTIN Léa », comme
  dans Pronote. Accents et majuscules sont ignorés dans le tri ; un élève
  ajouté ou renommé prend sa place. Les notes restent attachées à chaque
  élève ; « Ordre d'ajout » retrouve l'ordre initial.

## [1.17.1] - 2026-12-08

### Corrigé

- **Images refusées à tort (« image illisible »).** Le format était déduit du
  nom du fichier : une couverture téléchargée nommée « .jpg » mais qui est en
  réalité un WebP ou un PNG (fréquent sur les sites de libraires) était
  refusée. L'image est maintenant reconnue d'après son contenu.
- Les photos d'élèves prises au téléphone ne sont plus de travers : la
  rotation enregistrée par l'appareil (EXIF) est appliquée. Elles sont
  recopiées réduites, comme les couvertures.
- Formats non lus, avec une explication et la marche à suivre au lieu de
  « image illisible » : HEIC (photos d'iPhone), AVIF, TIFF, PDF, SVG, page
  web enregistrée à la place de l'image. Une photo HEIC d'élève n'est plus
  acceptée en silence pour s'afficher ensuite en silhouette.
- La fenêtre de choix montre aussi les fichiers en majuscules (« .JPG »).

## [1.17.0] - 2026-12-08

### Ajouté

- **Bibliothèque : deux jeux d'un même livre.** En mode « Sélectionner »,
  « Créer un second jeu… » dédouble les livres cochés : chaque fiche devient
  « Titre — Jeu A » (avec ses prêts en cours), une fiche « Titre — Jeu B » est
  créée avec la même couverture, le même auteur et le même nombre
  d'exemplaires. Étiquettes « Jeu A » et « Jeu B » posées ; les étiquettes de
  classe ne passent pas sur le second jeu, dont les fiches restent cochées
  pour recevoir leurs classes. L'import du rallye reconnaît les deux jeux.
- **Prêt : la classe du jeu d'abord.** Sur la fiche d'un livre étiqueté
  d'une classe (« 6e C »), « Prêter ce livre » propose d'emblée cette classe.
  Choisir un élève d'une autre classe reste possible, avec un avertissement :
  « Ce livre est du jeu de la 6e C ».

### Corrigé

- Bibliothèque : les fiches passent à la ligne au lieu de déborder à droite
  quand la liste est longue.

## [1.16.0] - 2026-12-08

### Ajouté

- **Synthèse du trimestre** sous le graphique en araignée (Réunion parents) :
  l'appréciation globale du conseil de classe, la mention (Compliments,
  Encouragements…) et l'assiduité, lues dans le bulletin PDF. Le trimestre
  le plus récent en entier, les précédents repliés. Modifiable avec
  « Corriger » ; « Relire le PDF » pour les bulletins déjà joints.
- **Étiquettes dans la bibliothèque** : classez les livres par classe (6e A,
  5e B…) ou par thème. Un clic sur une étiquette filtre ; « Ranger par
  étiquette » affiche un rayon par classe ; « Sélectionner » pose ou retire
  une étiquette sur plusieurs livres d'un coup ; clic droit pour renommer
  (à la rentrée, 6e A devient 5e A) ou supprimer. Les noms de vos classes
  sont proposés. La recherche trouve aussi les étiquettes.

## [1.15.1] - 2026-12-08

### Corrigé

- **Lecture des bulletins Pronote** : l'EPS écrite « ED.PHYSIQUE & SPORT. »
  est reconnue ; « Moyennes générales » au pluriel aussi. Une matière sans
  note (ex. Technologie) ne prend plus, à tort, les moyennes générales.

## [1.15.0] - 2026-12-08

### Ajouté

- **Réunion parents** (nouvelle page) : pour chaque élève, un **graphique
  en araignée** des moyennes de ses bulletins, une branche par matière, de
  0 au centre à 20 ; un tracé par trimestre (bleu, orange, vert) et la
  **moyenne de la classe** en pointillés. À côté : le tableau matière par
  matière avec l'évolution (▲ ▼), la moyenne générale, ce que dit le carnet
  de notes de Classe Facile dans votre matière, le LSU en un clic.
  Le commentaire privé reste masqué tant qu'on ne demande pas à le voir.
- **Bulletins de l'année** dans la fiche élève : un PDF par trimestre.
  Les moyennes (élève et classe) sont **lues automatiquement** dans le PDF
  (bulletins de type Pronote) ; « Corriger » permet de vérifier, compléter
  ou tout saisir à la main pour un bulletin scanné.

## [1.14.0] - 2026-12-08

### Modifié

- **Carnet de notes en tableau**, sur le modèle d'un tableur :
  - **onglets colorés** (Trimestre 1, 2, 3 et onglets à vous : Grammaire T1,
    Fluence, Écriture…) ; « + » pour en créer un, clic droit pour le
    renommer ou le supprimer ;
  - **colonne Moyenne** figée à gauche (pondérée par les coefficients),
    élèves numérotés avec photo, en-têtes « Coef. » et « Note /20 »,
    **moyennes de la classe** en bas de chaque colonne ;
  - **cases colorées** selon la note ramenée sur 20 : rouge sous 5, orange
    sous 10, vert clair sous 14, vert au-delà ;
  - **saisie directe** : on clique une case et on tape ; Entrée descend à
    l'élève suivant, Tab passe à la colonne suivante, Échap annule ;
    « 7/10 » est converti dans le barème ;
  - tri par nom, par moyenne ou par une évaluation.
- Statistiques repliées sous le tableau ; la carte « Moyenne pondérée »
  disparaît (la colonne Moyenne la remplace).
- **LSU** : ce n'est plus un PDF par trimestre mais le livret scolaire de
  l'élève (tous ses bilans depuis le CP), un seul PDF par fiche ; bouton
  « LSU » dans la liste. Les PDF déjà joints par trimestre restent
  accessibles. Taille maximale portée à 60 Mo pour les livrets numérisés.

### Ajouté

- **ABS** (absent) et **DISP** (dispensé), qui ne comptent pas dans la
  moyenne, et **NR** (non rendu), qui compte 0. Repris dans l'export CSV.

### Corrigé

- Modifier l'en-tête d'une évaluation ne peut plus écraser des notes
  saisies entre-temps dans le tableau.

## [1.13.0] - 2026-12-07

### Ajouté

- **Grilles d'évaluation** (carnet de notes, « Grilles d'évaluation… ») :
  des critères pondérés (en %) et des niveaux (Validé, En cours
  d'acquisition, À retravailler… jusqu'à 5, chacun valant une part des
  points). Deux grilles fournies : Récitation, Lecture à voix haute.
- **Évaluer en touchant la grille** : nouvelle évaluation, notation
  « Grille », puis une case par critère ; la note se calcule aussitôt
  (ex. 15,50/20) et part dans le carnet. Recliquer décoche ; flèches ou
  « Élève suivant » pour enchaîner. Une case du carnet ouvre la grille de
  l'élève. Les critères non encore cochés ne comptent ni pour ni contre.

### Corrigé

- Le tableau du carnet de notes s'affichait dans une zone de quelques
  lignes de haut : il prend désormais toute sa hauteur.
- Formulaire « Créer une évaluation » : le libellé « Coefficient »
  s'affichait lettre par lettre à la verticale.

## [1.12.0] - 2026-12-06

### Ajouté

- **Bibliothèque** (menu « Bibliothèque ») pour gérer les livres prêtés,
  ceux du rallye lecture compris : fiche par livre (couverture, titre,
  auteur, ISBN, nombre d'exemplaires, note), recherche par livre ou par
  élève, import en un clic des livres et couvertures du rallye.
- **Prêts nominatifs** : on choisit la classe puis l'élève ; la date de
  retour est calculée (durée réglable de 1 à 8 semaines). L'onglet « Prêts
  en cours » liste qui a quoi, retards en rouge ; « Rendu » enregistre le
  retour. L'historique garde la trace de chaque lecture (« Déjà lu par… »).
- La liste des élèves indique le nombre de livres empruntés par chacun.

### Corrigé

- L'accueil affichait une statistique figée « 24 places » : elle est
  remplacée par le nombre de livres prêtés à la classe et les retards.

## [1.11.0] - 2026-12-06

### Ajouté

- **Commentaire par élève** dans sa fiche (points d'appui, besoins,
  échanges avec la famille…). La première ligne apparaît dans la liste des
  élèves ; le texte entier au survol. Jamais montré sur le portail.
- **LSU en PDF** joint à la fiche, un par période (Trimestre 1, 2, 3…) :
  le PDF est recopié dans le dossier de l'application, et s'ouvre d'un clic
  depuis la liste (« LSU T1 ») ou la fiche. Remplacer ou retirer à tout moment.

### Corrigé

- Élève sans photo : l'icône n'était pas centrée et débordait de la carte.
  Elle est remplacée par une silhouette dessinée, à la taille d'une photo.
- Les photos en portrait ou en paysage sont recadrées au carré au lieu de
  décaler la carte.

## [1.10.2] - 2026-12-06

### Corrigé

- **Plans de classe** : le menu « Plans… » se fermait dès qu'on cliquait dans
  le champ de nom, ce qui empêchait d'enregistrer ou de renommer un plan. Même
  défaut sur les réglages « colonnes × rangs » de « Disposition… ».
- Une copie de plan pouvait se remplir toute seule au démarrage suivant.

### Modifié

- Menu « Plans… » : renommer le plan affiché, enregistrer une copie avec les
  élèves (pour garder un placement avant de le changer), ou créer un plan dans
  la même salle avec les élèves à placer. Le plan affiché s'enregistre tout
  seul à chaque modification.
- Colonnes et rangs se règlent avec des boutons − et +.

## [1.10.1] - 2026-12-06

### Corrigé

- **Plan de classe** : le glisser-déposer ne faisait rien (les nouvelles
  positions étaient aussitôt écrasées par les anciennes), et au-delà de
  20 élèves des bureaux étaient posés hors de la salle. Les plans existants
  sont remis en rangées à l'ouverture, chaque élève gardant son bureau.

### Modifié

- Plan de classe entièrement refait : salle aux proportions fixes avec le
  tableau, bureaux déplaçables librement (ils s'alignent sur leurs voisins),
  élèves glissés de la liste « À placer » vers un bureau, d'un bureau à
  l'autre (échange) ou remis dans la liste. Placement aussi au clic (élève
  puis bureau). Disposition « salle en colonnes de tables doubles », réglable
  (par défaut 3 colonnes × 5 rangs = 30 places, places libres comprises), et
  dispositions pour toute la classe : îlots de 4, U (deux U emboîtés pour 28).
  Placement alphabétique ou au hasard, taille des bureaux réglable, clic droit
  pour libérer ou supprimer un bureau, nouveau plan à partir de la même salle.

## [1.10.0] - 2026-12-06

### Ajouté

- **Version Mac** (`Classe-Facile-macOS.dmg`), pour les Mac Apple Silicon et
  Intel (macOS 11 ou plus récent), publiée avec chaque version à côté de
  l'AppImage. Sur Mac, la voix est celle du système (Audrey ou Aurélie si
  elles ont été téléchargées dans Réglages Système, sinon Amélie, voix
  québécoise installée d'office) et le mot de passe
  du stockage chiffré est demandé dans une fenêtre macOS. L'enregistrement au
  micro intégré n'existe pas sur Mac : enregistrez avec Dictaphone ou
  QuickTime, puis importez le fichier.

## [1.9.0] - 2026-12-06

### Ajouté

- **Couverture du livre** pour chaque QCM du rallye : affichée aux élèves sur
  leurs vignettes et avant de commencer (image réduite et recopiée par
  l'application).
- **Questions lues par l'enseignant** : pour chaque question, enregistrement au
  micro directement dans l'application, ou import d'un fichier (MP3, M4A, WAV,
  OGG) enregistré sur téléphone. Sur le portail, l'enregistrement démarre avec
  la question, se réécoute à volonté, et sa durée s'ajoute au temps accordé à la
  question. Seul l'enregistrement de la question affichée est servi : pas
  d'écoute à l'avance.

## [1.8.0] - 2026-12-06

### Modifié

- **Nouvelle icône** : livre ouvert et coche dorée sur fond sarcelle, nette
  de 16 à 512 px ; elle apparaît aussi dans la barre latérale et sur la fenêtre.

### Corrigé

- **Épinglage dans le Dash (Zorin, GNOME)** : lancée depuis l'AppImage,
  l'application installe son lanceur et son icône dans le dossier de
  l'utilisateur, et sa fenêtre porte le même identifiant. Elle apparaît donc
  dans le menu des applications et peut être épinglée. Si l'AppImage est
  déplacée, le lanceur suit au lancement suivant.

## [1.7.0] - 2026-12-06

### Ajouté

- **Voix** : une voix féminine posée et chaleureuse prononce un message d'accueil à
  l'ouverture, avec une courte pause après la salutation (texte réglable dans Paramètres → Voix, ex. « Bienvenue,
  Madame Dupont ») et annonce le prénom de l'élève tiré par la roulette.
  Synthèse entièrement hors ligne (Piper, voix française « siwis ») livrée
  dans l'AppImage : aucun nom ne quitte l'ordinateur.
- Fiche élève : champ facultatif « Prononciation du prénom », avec un bouton
  Écouter, pour corriger un prénom que la voix écorche.

## [1.6.0] - 2026-12-06

### Modifié

- **Roulette redessinée** : quartiers de couleurs vives, nom écrit le long du
  rayon, médaillon rond avec la photo (ou les initiales), étoile au centre.
  Elle s'agrandit avec la fenêtre et garde tous les noms lisibles même à 30
  élèves. On lance d'un clic sur la roue, avec le bouton ou la touche Espace ;
  l'élève tiré s'affiche en grand, reste en surbrillance sur la roue jusqu'au
  tirage suivant, et peut être remis dans la roue individuellement.
- Publication automatique : une fusion dans `main` qui change le numéro de
  version crée l'étiquette, construit l'AppImage et publie la release.

## [1.5.0] - 2026-12-06

### Ajouté

- **Limites de temps fiables pour le rallye** : temps total du QCM et temps par
  question, réglables dans le détail de chaque livre (et à la création). C'est le
  portail qui chronomètre : l'élève reçoit une question à la fois, une réponse
  arrivée hors délai (au-delà de 5 s de tolérance) ne compte pas, et la réponse
  cochée part toute seule quand le temps est écoulé.
- Recharger la page reprend la tentative en cours au lieu de la recommencer
  (on ne peut plus lire les questions puis revenir plus tard).
- Import de plusieurs fichiers JSON à la fois ; un fichier peut contenir un QCM
  ou une liste de QCM. Chaque question est vérifiée avant import.

## [1.4.0] - 2026-12-06

### Modifié

- **Nouvelle interface enseignant « Cahier »** : fond papier, encre sombre et un
  seul accent sarcelle ; police Inter embarquée (vrai gras, au lieu d'un simple
  changement de couleur) ; barre latérale avec sélecteur de classe et icônes
  dessinées par l'application (fini les carrés vides à la place des symboles).
- **Page « Rallye lecture »** repensée en tableau de bord : état du portail,
  quatre indicateurs (livres ouverts, réponses reçues, moyenne /20, élèves sans
  livre lu), tableau des livres avec recherche, filtres, progression des
  réponses, moyenne et interrupteur « ouvert », actions rangées dans un menu
  « ··· », détail dépliable par livre et panneau « Dernières réponses ».
- **Page élève « Tableau noir »** : en-tête vert sombre avec la progression du
  rallye, livres en tuiles « À lire / Lus », fenêtre de confirmation intégrée
  (fini la boîte d'alerte du navigateur), réponses à grandes zones tactiles,
  écran de résultat. Aucune police distante : la page reste rapide sans
  Internet.
- Thème sombre accordé à la nouvelle palette.

## [1.3.0] - 2026-12-05

### Ajouté

- **Portail QCM permanent (rallye lecture)** : les QCM cochés « Disponible en
  permanence » restent ouverts à toutes les classes sur une adresse fixe du
  réseau local (port 8765), rouverte automatiquement au démarrage.
- Codes personnels par élève (5 caractères sans ambiguïté), cartes imprimables
  et régénération d'un code perdu ; blocage temporaire après 8 codes faux.
- Un essai par élève et par QCM ; la note crée ou complète une colonne
  « Rallye — titre » du carnet ; l'enseignant peut autoriser un nouvel essai.
- Page élève adaptée au téléphone : liste « à faire / fait » avec la note,
  recherche par titre au-delà de 6 QCM.

### Corrigé

- L'export JSON d'un QCM contenait les noms et résultats des élèves.
- La liste des QCM était coincée dans une petite zone de défilement et les
  boutons des cartes débordaient de l'écran.

## [1.2.1] - 2026-12-05

### Corrigé

- Les alertes de stockage (sauvegarde impossible, mot de passe incorrect,
  fichier illisible mis de côté) étaient enregistrées mais jamais affichées :
  elles s'ouvrent désormais dans une fenêtre dédiée.
- La création d'une évaluation acceptait des notes hors barème, négatives ou
  `NaN`, et effaçait sans prévenir une saisie mal tapée : elle valide
  maintenant chaque note comme la modification et nomme l'élève concerné.
- L'export CSV annonçait un succès même en cas d'échec d'écriture.
- Les titres de page restaient en couleur claire en thème sombre.
- L'intégration continue échouait sur une constante de thème inutilisée.

### Modifié

- Code réparti en modules (`model`, `storage`, `stats`, `export`, une page
  d'interface par fichier) au lieu d'un fichier unique de 4 700 lignes.
- Les notes, appréciations et plans ne s'appuient plus que sur l'identifiant
  stable des élèves ; les anciens champs par position ne servent qu'à la
  migration et restent lisibles par les versions antérieures.
- Un seul calcul de moyenne pondérée /20, partagé par le carnet, la synthèse
  et l'export CSV (trois variantes divergentes auparavant).
- L'enregistrement d'une appréciation peut être annulé (Ctrl+Z).
- 22 tests automatisés au lieu de 9 : migration, moyennes, saisie, export CSV,
  sauvegardes tournantes, chiffrement.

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

[1.37.0]: https://github.com/Sousoute/classe-facile/compare/v1.36.0...v1.37.0
[1.36.0]: https://github.com/Sousoute/classe-facile/compare/v1.35.0...v1.36.0
[1.35.0]: https://github.com/Sousoute/classe-facile/compare/v1.34.1...v1.35.0
[1.34.1]: https://github.com/Sousoute/classe-facile/compare/v1.34.0...v1.34.1
[1.34.0]: https://github.com/Sousoute/classe-facile/compare/v1.33.0...v1.34.0
[1.33.0]: https://github.com/Sousoute/classe-facile/compare/v1.32.0...v1.33.0
[1.32.0]: https://github.com/Sousoute/classe-facile/compare/v1.31.0...v1.32.0
[1.31.0]: https://github.com/Sousoute/classe-facile/compare/v1.30.0...v1.31.0
[1.30.0]: https://github.com/Sousoute/classe-facile/compare/v1.29.0...v1.30.0
[1.29.0]: https://github.com/Sousoute/classe-facile/compare/v1.28.2...v1.29.0
[1.28.2]: https://github.com/Sousoute/classe-facile/compare/v1.28.1...v1.28.2
[1.28.1]: https://github.com/Sousoute/classe-facile/compare/v1.28.0...v1.28.1
[1.28.0]: https://github.com/Sousoute/classe-facile/compare/v1.27.2...v1.28.0
[1.27.2]: https://github.com/Sousoute/classe-facile/compare/v1.27.1...v1.27.2
[1.27.1]: https://github.com/Sousoute/classe-facile/compare/v1.27.0...v1.27.1
[1.27.0]: https://github.com/Sousoute/classe-facile/compare/v1.26.0...v1.27.0
[1.26.0]: https://github.com/Sousoute/classe-facile/compare/v1.25.0...v1.26.0
[1.25.0]: https://github.com/Sousoute/classe-facile/compare/v1.24.1...v1.25.0
[1.24.1]: https://github.com/Sousoute/classe-facile/compare/v1.24.0...v1.24.1
[1.24.0]: https://github.com/Sousoute/classe-facile/compare/v1.23.0...v1.24.0
[1.23.0]: https://github.com/Sousoute/classe-facile/compare/v1.22.0...v1.23.0
[1.22.0]: https://github.com/Sousoute/classe-facile/compare/v1.21.0...v1.22.0
[1.21.0]: https://github.com/Sousoute/classe-facile/compare/v1.20.0...v1.21.0
[1.20.0]: https://github.com/Sousoute/classe-facile/compare/v1.19.0...v1.20.0
[1.19.0]: https://github.com/Sousoute/classe-facile/compare/v1.18.1...v1.19.0
[1.18.1]: https://github.com/Sousoute/classe-facile/compare/v1.18.0...v1.18.1
[1.18.0]: https://github.com/Sousoute/classe-facile/compare/v1.17.1...v1.18.0
[1.17.1]: https://github.com/Sousoute/classe-facile/compare/v1.17.0...v1.17.1
[1.17.0]: https://github.com/Sousoute/classe-facile/compare/v1.16.0...v1.17.0
[1.16.0]: https://github.com/Sousoute/classe-facile/compare/v1.15.1...v1.16.0
[1.15.1]: https://github.com/Sousoute/classe-facile/compare/v1.15.0...v1.15.1
[1.15.0]: https://github.com/Sousoute/classe-facile/compare/v1.14.0...v1.15.0
[1.14.0]: https://github.com/Sousoute/classe-facile/compare/v1.13.0...v1.14.0
[1.13.0]: https://github.com/Sousoute/classe-facile/compare/v1.12.0...v1.13.0
[1.12.0]: https://github.com/Sousoute/classe-facile/compare/v1.11.0...v1.12.0
[1.11.0]: https://github.com/Sousoute/classe-facile/compare/v1.10.2...v1.11.0
[1.10.2]: https://github.com/Sousoute/classe-facile/compare/v1.10.1...v1.10.2
[1.10.1]: https://github.com/Sousoute/classe-facile/compare/v1.10.0...v1.10.1
[1.10.0]: https://github.com/Sousoute/classe-facile/compare/v1.9.0...v1.10.0
[1.9.0]: https://github.com/Sousoute/classe-facile/compare/v1.8.0...v1.9.0
[1.8.0]: https://github.com/Sousoute/classe-facile/compare/v1.7.0...v1.8.0
[1.7.0]: https://github.com/Sousoute/classe-facile/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/Sousoute/classe-facile/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/Sousoute/classe-facile/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/Sousoute/classe-facile/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/Sousoute/classe-facile/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/Sousoute/classe-facile/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/Sousoute/classe-facile/compare/v1.1.6...v1.2.0
[1.1.6]: https://github.com/Sousoute/classe-facile/compare/v1.1.5...v1.1.6
[1.1.5]: https://github.com/Sousoute/classe-facile/releases/tag/v1.1.5
