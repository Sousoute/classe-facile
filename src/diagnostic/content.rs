//! Contenu par défaut : textes et questions originaux, calés sur les
//! attendus de fin de CM2. L'enseignant peut tout modifier.
use super::*;

fn item(prompt: &str, choices: [&str; 4], skill: Skill) -> Item {
    // La bonne réponse est écrite en premier ; l'ordre est mélangé à l'affichage.
    Item {
        prompt: prompt.to_owned(),
        choices: choices.iter().map(|c| (*c).to_owned()).collect(),
        correct: 0,
        skill,
        audio: None,
    }
}

fn segment(text: &str, tags: &[(usize, Skill)]) -> Segment {
    Segment {
        text: text.to_owned(),
        tags: tags.iter().copied().collect(),
        audio: None,
    }
}

const ORAL_TEXT: &str = "Le secret de la cabane

Tous les mercredis, Nina rejoignait son grand-père au fond du jardin. Là, sous le vieux noyer, il avait construit une cabane avec des planches récupérées à la scierie. Ce mercredi-là, pourtant, la porte était fermée par un gros cadenas rouillé.
— Grand-père, pourquoi as-tu fermé la cabane ? demanda Nina.
Le vieil homme sourit sans répondre et lui tendit une enveloppe. À l’intérieur, Nina découvrit une carte dessinée à la main et une phrase : « La clé dort là où l’eau ne coule plus. »
Nina réfléchit longtemps. Puis elle courut jusqu’au vieux puits, à côté du potager. Depuis la grande sécheresse de l’été précédent, il était complètement à sec. Elle se pencha, aperçut un seau accroché à une corde et le remonta lentement. Au fond du seau brillait une petite clé.
Le cœur battant, elle revint vers la cabane et ouvrit le cadenas. À l’intérieur, une étagère neuve était fixée au mur. Sur l’étagère, il y avait une dizaine de livres, une lampe de poche et un coussin bleu.
— Tu me dis toujours que tu n’as pas d’endroit calme pour lire, expliqua son grand-père. Maintenant, tu en as un. Joyeux anniversaire, Nina !
Nina se jeta dans ses bras. Ce soir-là, elle ne rentra à la maison qu’à la nuit tombée, la lampe de poche allumée et un livre sous le bras.";

const READING_TEXT: &str = "La grande crue

En janvier 1910, il pleuvait sur Paris depuis des semaines. Léon, douze ans, aidait son oncle Marcel, qui tenait une petite boutique de cordonnier près de la Seine. Chaque matin, le garçon descendait jusqu’au quai pour observer le fleuve. Il le voyait monter, un peu plus haut chaque jour, brun et rapide, charriant des branches et des tonneaux.
Un soir, l’eau envahit les caves du quartier. Le lendemain, elle recouvrait déjà les trottoirs. Les habitants installèrent des passerelles en bois pour circuler d’une maison à l’autre. Marcel, lui, refusait de quitter sa boutique.
— Je ne laisserai pas mes outils se noyer, répétait-il.
Léon eut alors une idée. Avec deux voisins, il construisit un radeau à l’aide de vieilles portes et de tonneaux vides. Pendant trois jours, ils transportèrent les chaussures, les cuirs et les outils de l’atelier jusqu’au grenier d’une boulangerie voisine, restée au sec. Le boulanger les accueillait chaque fois avec du pain chaud.
Quand l’eau redescendit enfin, la boutique était couverte de boue. Il fallut des semaines pour tout nettoyer. Mais rien de ce qui comptait n’avait disparu. Un matin, Marcel accrocha au-dessus de la porte une petite planche peinte sur laquelle on pouvait lire : « Ici, un garçon a sauvé un atelier. »
Léon fit semblant de ne pas la remarquer, mais il passa devant la boutique plusieurs fois ce jour-là.";

fn oral() -> Task {
    use Skill::*;
    Task {
        kind: TaskKind::Oral,
        title: "Le secret de la cabane".to_owned(),
        instructions: "Ton professeur va te lire une histoire. Tu peux l’écouter deux fois ; \
             le texte ne sera pas affiché. Ensuite, réponds aux questions. Si tu ne sais pas, \
             choisis « Je ne sais pas » plutôt que de répondre au hasard."
            .to_owned(),
        text: ORAL_TEXT.to_owned(),
        items: vec![
            item(
                "Où se trouve la cabane ?",
                [
                    "Sous le vieux noyer, au fond du jardin",
                    "À côté du potager",
                    "Près de la scierie",
                    "Devant la maison de Nina",
                ],
                OralExplicit,
            ),
            item(
                "Qu’est-ce que le grand-père donne d’abord à Nina ?",
                ["Une enveloppe", "Une clé", "Une lampe de poche", "Un livre"],
                OralExplicit,
            ),
            item(
                "Où Nina trouve-t-elle la clé ?",
                [
                    "Au fond d’un seau, dans le vieux puits",
                    "Sous le coussin bleu",
                    "Dans l’enveloppe",
                    "Sur l’étagère",
                ],
                OralExplicit,
            ),
            item(
                "Que découvre Nina dans la cabane ?",
                [
                    "Des livres, une lampe de poche et un coussin",
                    "Des outils et des planches",
                    "Un vélo neuf",
                    "Un chat endormi",
                ],
                OralExplicit,
            ),
            item(
                "Que fait Nina juste après avoir lu la phrase mystérieuse ?",
                [
                    "Elle réfléchit longtemps, puis court jusqu’au puits",
                    "Elle ouvre tout de suite le cadenas",
                    "Elle rentre chez elle",
                    "Elle demande la réponse à son grand-père",
                ],
                OralSequence,
            ),
            item(
                "Dans quel ordre les événements se passent-ils ?",
                [
                    "La porte est fermée → Nina trouve la clé → Nina découvre les livres",
                    "Nina découvre les livres → la porte est fermée → Nina trouve la clé",
                    "Nina trouve la clé → la porte est fermée → Nina découvre les livres",
                    "La porte est fermée → Nina découvre les livres → Nina trouve la clé",
                ],
                OralSequence,
            ),
            item(
                "Qu’a fait le grand-père avant le début de l’histoire ?",
                [
                    "Il a fixé une étagère neuve dans la cabane",
                    "Il a vidé l’eau du puits",
                    "Il a perdu la clé du cadenas",
                    "Il a acheté une nouvelle cabane",
                ],
                OralSequence,
            ),
            item(
                "Pourquoi la clé « dort-elle là où l’eau ne coule plus » ?",
                [
                    "Parce que le puits est à sec depuis la sécheresse",
                    "Parce que la rivière est gelée",
                    "Parce que le robinet du jardin est cassé",
                    "Parce qu’il ne pleut jamais dans ce jardin",
                ],
                OralInference,
            ),
            item(
                "Pourquoi le grand-père a-t-il fermé la cabane avec un cadenas ?",
                [
                    "Pour préparer une surprise à Nina",
                    "Pour empêcher les voleurs d’entrer",
                    "Parce qu’il était fâché contre Nina",
                    "Parce que la cabane était dangereuse",
                ],
                OralInference,
            ),
            item(
                "Que ressent Nina à la fin de l’histoire ?",
                [
                    "De la joie et de la reconnaissance",
                    "De la peur",
                    "De la déception",
                    "De la colère",
                ],
                OralInference,
            ),
        ],
        ..empty(TaskKind::Oral)
    }
}

fn reading() -> Task {
    use Skill::*;
    Task {
        kind: TaskKind::Reading,
        title: "La grande crue".to_owned(),
        instructions: "Lis le texte. Tu peux le relire autant que tu veux pendant que tu \
             réponds aux questions. Si tu ne sais pas, choisis « Je ne sais pas »."
            .to_owned(),
        text: READING_TEXT.to_owned(),
        items: vec![
            item(
                "Quel est le métier de Marcel ?",
                ["Cordonnier", "Boulanger", "Menuisier", "Marinier"],
                ReadExplicit,
            ),
            item(
                "Avec quoi Léon construit-il le radeau ?",
                [
                    "De vieilles portes et des tonneaux vides",
                    "Des branches et des cordes",
                    "Des passerelles en bois",
                    "Des planches de la boutique",
                ],
                ReadExplicit,
            ),
            item(
                "Où les objets de l’atelier sont-ils mis à l’abri ?",
                [
                    "Dans le grenier d’une boulangerie",
                    "Dans la cave de la boutique",
                    "Chez les parents de Léon",
                    "Sur le quai de la Seine",
                ],
                ReadExplicit,
            ),
            item(
                "Combien de temps faut-il pour nettoyer la boutique ?",
                ["Des semaines", "Trois jours", "Une nuit", "Un an"],
                ReadExplicit,
            ),
            item(
                "Pourquoi les habitants installent-ils des passerelles en bois ?",
                [
                    "Parce que les trottoirs sont sous l’eau",
                    "Pour décorer le quartier",
                    "Pour réparer les maisons",
                    "Pour traverser la Seine",
                ],
                ReadInference,
            ),
            item(
                "Pourquoi Marcel refuse-t-il de quitter sa boutique ?",
                [
                    "Il veut protéger ses outils de travail",
                    "Il n’a pas peur de l’eau",
                    "Il attend le boulanger",
                    "Il ne sait pas nager",
                ],
                ReadInference,
            ),
            item(
                "Que veut dire Marcel avec la planche « Ici, un garçon a sauvé un atelier » ?",
                [
                    "Il remercie Léon et montre qu’il est fier de lui",
                    "Il annonce que la boutique est à vendre",
                    "Il cherche un apprenti",
                    "Il se moque de Léon",
                ],
                ReadInference,
            ),
            item(
                "Pourquoi Léon passe-t-il plusieurs fois devant la boutique ce jour-là ?",
                [
                    "Il est fier et veut revoir la planche",
                    "Il a oublié quelque chose dans l’atelier",
                    "Il surveille encore le fleuve",
                    "Il cherche son oncle",
                ],
                ReadInference,
            ),
            item(
                "Dans « Il le voyait monter », que désigne le mot « le » ?",
                ["Le fleuve", "Le quai", "Le garçon", "L’oncle"],
                ReadReference,
            ),
            item(
                "Dans « elle recouvrait déjà les trottoirs », que désigne « elle » ?",
                ["L’eau", "La cave", "La boutique", "La passerelle"],
                ReadReference,
            ),
            item(
                "Dans le premier paragraphe, qui est désigné par « le garçon » ?",
                ["Léon", "Marcel", "Le boulanger", "Un voisin"],
                ReadReference,
            ),
            item(
                "Dans « Le boulanger les accueillait », que désigne « les » ?",
                [
                    "Léon et les deux voisins",
                    "Les chaussures et les outils",
                    "Les habitants du quartier",
                    "Les tonneaux vides",
                ],
                ReadReference,
            ),
        ],
        ..empty(TaskKind::Reading)
    }
}

fn vocabulary() -> Task {
    use Skill::*;
    Task {
        kind: TaskKind::Vocabulary,
        title: "Le sens des mots".to_owned(),
        instructions: "Lis chaque question et choisis la bonne réponse. \
             Si tu ne sais pas, choisis « Je ne sais pas »."
            .to_owned(),
        items: vec![
            item(
                "« Le pilote a perdu le contrôle de l’avion. » Ici, « contrôle » veut dire :",
                [
                    "la maîtrise",
                    "l’évaluation en classe",
                    "la vérification des billets",
                    "l’interdiction",
                ],
                VocabContext,
            ),
            item(
                "« Ce film m’a vraiment touché. » Ici, « touché » veut dire :",
                [
                    "ému",
                    "frappé",
                    "effleuré avec la main",
                    "atteint par une flèche",
                ],
                VocabContext,
            ),
            item(
                "« Il a une mémoire d’éléphant. » Cette expression veut dire :",
                [
                    "il se souvient de tout",
                    "il oublie tout",
                    "il est très lourd",
                    "il aime les animaux",
                ],
                VocabContext,
            ),
            item(
                "« La glace du salon reflète la lumière. » Ici, « glace » désigne :",
                ["un miroir", "de l’eau gelée", "un dessert", "une fenêtre"],
                VocabContext,
            ),
            item(
                "Quel mot a le même sens que « effrayé » ?",
                ["apeuré", "étonné", "énervé", "épuisé"],
                VocabRelations,
            ),
            item(
                "Quel est le contraire de « généreux » ?",
                ["avare", "gentil", "pauvre", "timide"],
                VocabRelations,
            ),
            item(
                "Quel mot peut désigner à la fois une pomme, une cerise et une poire ?",
                ["un fruit", "un légume", "un arbre", "un dessert"],
                VocabRelations,
            ),
            item(
                "Quel mot n’est PAS de la même famille que « terre » ?",
                ["terrible", "terrain", "atterrir", "enterrer"],
                VocabMorphology,
            ),
            item(
                "Dans « impossible », « inutile » et « malhonnête », le préfixe indique :",
                [
                    "le contraire",
                    "la répétition",
                    "une grande quantité",
                    "ce qui vient avant",
                ],
                VocabMorphology,
            ),
            item(
                "Dans quel mot le suffixe indique-t-il que la chose est petite ?",
                ["maisonnette", "boulangerie", "courageux", "lentement"],
                VocabMorphology,
            ),
        ],
        ..empty(TaskKind::Vocabulary)
    }
}

fn language() -> Task {
    use Skill::*;
    Task {
        kind: TaskKind::Language,
        title: "Les mots, la phrase, les verbes".to_owned(),
        instructions: "Lis chaque phrase avec attention et choisis la bonne réponse. \
             Si tu ne sais pas, choisis « Je ne sais pas »."
            .to_owned(),
        items: vec![
            item(
                "« Le chat noir dort sur le canapé. » Quelle est la classe du mot « noir » ?",
                ["adjectif", "nom", "verbe", "adverbe"],
                WordClasses,
            ),
            item(
                "« Elles partent demain. » Quelle est la classe du mot « Elles » ?",
                ["pronom", "déterminant", "nom", "adjectif"],
                WordClasses,
            ),
            item(
                "« Il range ses livres dans son cartable. » Quelle est la classe du mot « dans » ?",
                ["préposition", "déterminant", "adverbe", "pronom"],
                WordClasses,
            ),
            item(
                "« Mes amis arrivent. » Quelle est la classe du mot « Mes » ?",
                ["déterminant", "pronom", "adjectif", "nom"],
                WordClasses,
            ),
            item(
                "« Le vent souffle fort ce soir. » Quel mot est un verbe ?",
                ["souffle", "vent", "fort", "soir"],
                WordClasses,
            ),
            item(
                "« Au fond de la classe dorment deux élèves. » Quel est le sujet du verbe « dorment » ?",
                [
                    "deux élèves",
                    "la classe",
                    "au fond de la classe",
                    "il n’y a pas de sujet",
                ],
                Functions,
            ),
            item(
                "« Lucas mange une pomme. » Quelle est la fonction de « une pomme » ?",
                [
                    "complément d’objet direct",
                    "sujet",
                    "complément circonstanciel",
                    "attribut du sujet",
                ],
                Functions,
            ),
            item(
                "« Ma sœur parle à son professeur. » Quelle est la fonction de « à son professeur » ?",
                [
                    "complément d’objet indirect",
                    "complément d’objet direct",
                    "sujet",
                    "complément circonstanciel de lieu",
                ],
                Functions,
            ),
            item(
                "« Ce gâteau semble délicieux. » Quelle est la fonction de « délicieux » ?",
                [
                    "attribut du sujet",
                    "complément d’objet direct",
                    "épithète",
                    "sujet",
                ],
                Functions,
            ),
            item(
                "« Hier, nous sommes allés au cinéma. » Quel groupe indique le moment de l’action ?",
                ["Hier", "nous", "au cinéma", "sommes allés"],
                Functions,
            ),
            item(
                "Complète avec le verbe « aller » au futur : « Demain, nous … au musée. »",
                ["irons", "irions", "allions", "allerons"],
                Conjugation,
            ),
            item(
                "« Il marchait lentement. » À quel temps est le verbe ?",
                ["imparfait", "passé simple", "présent", "futur"],
                Conjugation,
            ),
            item(
                "Quelle forme est au passé simple ?",
                [
                    "ils chantèrent",
                    "ils chantaient",
                    "ils ont chanté",
                    "ils chanteront",
                ],
                Conjugation,
            ),
            item(
                "Complète avec « faire » au présent : « Vous … vos devoirs. »",
                ["faites", "faisez", "faitent", "ferez"],
                Conjugation,
            ),
            item(
                "Complète avec « partir » au passé composé : « Elles … très tôt. »",
                ["sont parties", "ont parti", "sont parti", "ont parties"],
                Conjugation,
            ),
            item(
                "« Quand je suis arrivé, le film avait commencé. » À quel temps est « avait commencé » ?",
                [
                    "plus-que-parfait",
                    "passé composé",
                    "imparfait",
                    "passé simple",
                ],
                Conjugation,
            ),
        ],
        ..empty(TaskKind::Language)
    }
}

fn dictation() -> Task {
    use Skill::*;
    Task {
        kind: TaskKind::Dictation,
        title: "L’orage".to_owned(),
        instructions: "Écoute d’abord tout le texte sans écrire. Ensuite, chaque morceau de \
             phrase est lu : écris-le dans sa case (tu peux le réécouter une fois). À la fin, le \
             texte est relu en entier : relis-toi et corrige. La ponctuation et les majuscules \
             ne sont pas notées."
            .to_owned(),
        segments: vec![
            segment(
                "Le soir tombait sur le village.",
                &[(2, VerbForms), (5, Lexical)],
            ),
            segment(
                "Les enfants rentraient des champs",
                &[(1, NounAgreement), (2, VerbAgreement), (4, NounAgreement)],
            ),
            segment(
                "où ils avaient travaillé toute la journée.",
                &[
                    (0, Homophones),
                    (2, VerbAgreement),
                    (3, VerbForms),
                    (4, NounAgreement),
                    (6, Lexical),
                ],
            ),
            segment(
                "Devant les portes, leurs mères préparaient une soupe chaude.",
                &[
                    (2, NounAgreement),
                    (3, NounAgreement),
                    (4, NounAgreement),
                    (5, VerbAgreement),
                    (8, NounAgreement),
                ],
            ),
            segment(
                "Soudain, un orage éclata",
                &[(0, Lexical), (2, Lexical), (3, VerbForms)],
            ),
            segment(
                "et une pluie glacée se mit à tomber.",
                &[
                    (0, Homophones),
                    (3, NounAgreement),
                    (6, Homophones),
                    (7, VerbForms),
                ],
            ),
            segment(
                "Les petites filles coururent s’abriter dans la grange,",
                &[
                    (1, NounAgreement),
                    (2, NounAgreement),
                    (3, VerbAgreement),
                    (4, VerbForms),
                    (7, Lexical),
                ],
            ),
            segment(
                "mais elles étaient déjà trempées.",
                &[(2, VerbAgreement), (3, Lexical), (4, NounAgreement)],
            ),
            segment(
                "On les sécha près du feu.",
                &[(0, Homophones), (2, VerbForms), (3, Lexical)],
            ),
        ],
        ..empty(TaskKind::Dictation)
    }
}

fn writing() -> Task {
    let criterion = |name: &str, detail: &str| Criterion {
        name: name.to_owned(),
        detail: detail.to_owned(),
    };
    Task {
        kind: TaskKind::Writing,
        title: "Le carton".to_owned(),
        instructions: "Lis le sujet, prends le temps de réfléchir à ton histoire, puis \
             écris-la. Relis-toi avant d’envoyer : ton texte est enregistré au fur et à mesure."
            .to_owned(),
        text: "Continue cette histoire : « En rentrant de l’école, j’ai trouvé un petit carton \
               posé devant ma porte. Quelque chose bougeait à l’intérieur… »\n\
               Raconte ce qui se passe ensuite, jusqu’à la fin de l’histoire. Écris au passé, \
               en une dizaine de lignes au moins."
            .to_owned(),
        criteria: vec![
            criterion(
                "Respect de la consigne",
                "Reprend la situation de départ, raconte au passé, longueur suffisante.",
            ),
            criterion(
                "Cohérence du récit",
                "Suite logique des événements, personnages identifiables, une fin.",
            ),
            criterion(
                "Phrases et ponctuation",
                "Phrases construites et délimitées (majuscule, point), dialogue éventuel ponctué.",
            ),
            criterion(
                "Vocabulaire",
                "Mots précis et variés, peu de répétitions, substituts pour les personnages.",
            ),
            criterion(
                "Orthographe et accords",
                "Mots fréquents bien écrits, accords sujet-verbe et dans le groupe nominal.",
            ),
        ],
        min_words: 100,
        ..empty(TaskKind::Writing)
    }
}

fn empty(kind: TaskKind) -> Task {
    Task {
        kind,
        title: String::new(),
        instructions: String::new(),
        text: String::new(),
        audio: None,
        items: Vec::new(),
        segments: Vec::new(),
        criteria: Vec::new(),
        min_words: 0,
    }
}

/// Le kit par défaut, dans l'ordre de passation.
pub(crate) fn default_tasks() -> Vec<Task> {
    vec![
        oral(),
        reading(),
        vocabulary(),
        language(),
        dictation(),
        writing(),
    ]
}
