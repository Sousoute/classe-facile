"""Source du point 3e-001 (Classes et fonctions grammaticales), d'après la leçon,
les flashcards et les contrôles du Drive. Lancer ce script régénère le JSON."""
import json, pathlib

NATURES = ["groupe nominal", "groupe prépositionnel", "pronom personnel", "pronom relatif",
           "adjectif / groupe adjectival", "adverbe"]
GN, GP, PP, PR, ADJ, ADV = range(6)
FONCTIONS = ["sujet", "COD", "COI", "COS", "attribut du sujet", "attribut du COD",
             "complément circonstanciel", "épithète", "complément du nom", "apposition", "complément d'agent"]
S, COD, COI, COS, ATTS, ATTCOD, CCIRC, EP, CDN, APP, AG = range(11)

def ex(n, phrase, nature, fonction, expl, source=None):
    questions = []
    if nature is not None:
        questions.append({"intitule": "Classe (nature) ?", "options": "natures", "reponse": nature})
    questions.append({"intitule": "Fonction ?", "options": "fonctions", "reponse": fonction})
    item = {"id": f"3e-001-e{n:02d}", "type": "choix", "phrase": phrase, "questions": questions, "explication": expl}
    if source:
        item["source"] = source
    return item

def cameleon(n, phrase, options, rep, expl):
    return {"id": f"3e-001-m{n:02d}", "type": "choix", "phrase": phrase,
            "questions": [{"intitule": "Classe du mot en couleur ?", "options": options, "reponse": rep}],
            "explication": expl}

def chasse(n, consigne, mots, reps, expl, source=None):
    item = {"id": f"3e-001-c{n:02d}", "type": "cible", "consigne": consigne, "mots": mots, "reponses": reps, "explication": expl}
    if source:
        item["source"] = source
    return item

exercices = [
    ex(1, "[[Une vieille dame]] était venue lui ouvrir.", GN, S,
       "Groupe nominal ; sujet de « était venue ». Test : C'est une vieille dame qui était venue."),
    ex(2, "Elle était à cette époque aussi [[belle]] qu'inutile.", ADJ, ATTS,
       "Adjectif ; attribut du sujet « Elle » : il suit le verbe d'état « être » et s'accorde avec le sujet."),
    ex(3, "Émile passait [[ses journées]] dehors.", GN, COD,
       "Groupe nominal ; COD de « passait ». Pas de préposition, et on peut dire : Émile les passait dehors."),
    ex(4, "Cette vague [[qui]] semblait sucer toute l'eau du reef…", PR, S,
       "Pronom relatif (il reprend « vague ») ; sujet de « semblait ». Test : c'est la vague qui semblait…", "Astier, Teahupo'o, DNB 2025"),
    ex(5, "D'une voix [[à la douceur tiède]]…", GP, CDN,
       "Groupe prépositionnel ; complément du nom « voix ». Il fait partie du groupe nominal : nom + préposition + GN."),
    ex(6, "Les autres peuvent venir, je [[les]] attends, prêt à tirer…", PP, COD,
       "Pronom personnel ; COD de « attends ». Aucun nom ne le suit : ce n'est pas un déterminant.", "Cendrars, DNB 2026"),
    ex(7, "Les autres peuvent venir, je les attends, [[prêt à tirer]]…", ADJ, APP,
       "Groupe adjectival ; apposé au sujet « je » : détaché par une virgule, on peut le supprimer.", "Cendrars, DNB 2026"),
    ex(8, "Tu frémis [[dans la graisse d'oie]].", GP, CCIRC,
       "Groupe prépositionnel ; complément circonstanciel de lieu. Supprimable et déplaçable : Dans la graisse d'oie, tu frémis.", "Fournel, DNB 2026"),
    ex(9, "Tu frémis dans la graisse [[d'oie]].", GP, CDN,
       "Groupe prépositionnel ; complément du nom « graisse » (nom + de + nom).", "Fournel, DNB 2026"),
    ex(10, "Cette ville insolente qui [[lui]] avait pris sa place…", PP, COS,
       "Pronom personnel ; COS de « avait pris ». Le verbe a déjà un COD : « sa place ».", "Daudet, DNB 2024"),
    ex(11, "Cette douceur est [[redoutable]].", ADJ, ATTS,
       "Adjectif ; attribut du sujet « Cette douceur » : « être » est un verbe d'état.", "Rigo, DNB 2024"),
    ex(12, "Jour et nuit une fumée [[étouffante]] emplit l'épaisseur des fourrés.", ADJ, EP,
       "Adjectif ; épithète du nom « fumée » : aucun verbe entre le nom et l'adjectif.", "Daudet, DNB 2024"),
    ex(13, "La broche en perle [[que]] nous regardons…", PR, COD,
       "Pronom relatif (il reprend « broche ») ; COD de « regardons » : nous regardons la broche.", "DNB 2025, Asie"),
    ex(14, "Cette élégance [[qui]] ignore l'âge…", PR, S,
       "Pronom relatif (il reprend « élégance ») ; sujet de « ignore ».", "Rigo, DNB 2024"),
    ex(15, "[[Jour et nuit]] une fumée étouffante emplit l'épaisseur des fourrés.", None, CCIRC,
       "Complément circonstanciel de temps : on peut le supprimer ET le déplacer (Une fumée étouffante emplit jour et nuit…).", "Daudet, DNB 2024"),
    ex(16, "Jour et nuit une fumée étouffante emplit [[l'épaisseur des fourrés]].", GN, COD,
       "Groupe nominal ; COD de « emplit ». Ni supprimable ni déplaçable ; on peut dire : une fumée l'emplit.", "Daudet, DNB 2024"),
    ex(17, "[[Au décès de ma grand-mère]], vingt ans plus tard, j'ai retrouvé le bijou dans sa chambre.", GP, CCIRC,
       "Groupe prépositionnel ; complément circonstanciel de temps, supprimable et déplaçable.", "DNB 2025, Asie"),
    ex(18, "Au décès de ma grand-mère, vingt ans plus tard, j'ai retrouvé [[le bijou]] dans sa chambre.", GN, COD,
       "Groupe nominal ; COD de « ai retrouvé » : je l'ai retrouvé.", "DNB 2025, Asie"),
    ex(19, "Au décès de ma grand-mère, vingt ans plus tard, j'ai retrouvé le bijou [[dans sa chambre]].", GP, CCIRC,
       "Groupe prépositionnel ; complément circonstanciel de lieu, pas COI : supprimable et déplaçable.", "DNB 2025, Asie"),
    ex(20, "J'avais rendu visite [[à la directrice du lycée]].", GP, COI,
       "Groupe prépositionnel ; COI de « avais rendu visite » : introduit par « à », remplaçable par « lui » (je lui avais rendu visite).", "Beauvoir, DNB 2025"),
    ex(21, "Je te farcis et je [[t']]écrase.", PP, COD,
       "Pronom personnel ; COD de « écrase » : sans préposition (écraser quelqu'un).", "Fournel, DNB 2026"),
    ex(22, "La vie semble [[simple]].", ADJ, ATTS,
       "Adjectif ; attribut du sujet « La vie ». Après un verbe d'état (sembler), jamais de COD."),
    ex(23, "Je trouve ce film [[ennuyeux]].", ADJ, ATTCOD,
       "Adjectif ; attribut du COD « ce film » : je trouve que ce film est ennuyeux."),
    ex(24, "J'étais là, seule, [[les mains vides]], séparée de mon passé.", GN, APP,
       "Groupe nominal ; apposé au sujet « je » : détaché par des virgules, on peut le supprimer.", "Beauvoir, DNB 2025"),
    ex(25, "Il offre un livre [[à sa sœur]].", GP, COS,
       "Groupe prépositionnel ; COS de « offre » : le verbe a déjà un COD (« un livre ») ; il lui offre un livre."),
    ex(26, "Il boit [[du lait]].", GN, COD,
       "Groupe nominal ; COD de « boit ». « du » est ici un déterminant partitif, pas une préposition : il en boit."),
    ex(27, "[[Le soir]], il lit.", GN, CCIRC,
       "Groupe nominal ; complément circonstanciel de temps : supprimable et déplaçable (Il lit le soir)."),
    ex(28, "[[Le soir]] tombe.", GN, S,
       "Groupe nominal ; sujet de « tombe » : c'est le soir qui tombe. Même groupe qu'à la question précédente, autre fonction."),
    ex(29, "Le film [[que]] je vois…", PR, COD,
       "Pronom relatif (il reprend « film ») ; COD de « vois » : je vois le film."),
    ex(30, "La mer reste [[calme]].", ADJ, ATTS,
       "Adjectif ; attribut du sujet « La mer » : « rester » est un verbe d'état."),
    ex(31, "Une mer [[calme]] baigne la ville.", ADJ, EP,
       "Adjectif ; épithète du nom « mer » : aucun verbe entre le nom et l'adjectif."),
    ex(32, "Il a été trahi [[par son frère]].", GP, AG,
       "Groupe prépositionnel ; complément d'agent de « a été trahi » : à la voix active, il devient sujet (Son frère l'a trahi)."),
    cameleon(1, "Je sais [[que]] tu mens.", ["conjonction de subordination", "pronom relatif"], 0,
             "Conjonction de subordination : « que » ne reprend aucun nom ; il ouvre la subordonnée « tu mens »."),
    cameleon(2, "Je [[leur]] parle.", ["pronom personnel", "déterminant possessif"], 0,
             "Pronom personnel (= à eux) : aucun nom ne le suit."),
    cameleon(3, "[[Leurs]] amis arrivent.", ["pronom personnel", "déterminant possessif"], 1,
             "Déterminant possessif : il est devant le nom « amis » et s'accorde avec lui."),
    cameleon(4, "Il vit [[en]] Bretagne.", ["préposition", "pronom personnel"], 0,
             "Préposition : elle introduit le nom « Bretagne »."),
    cameleon(5, "J'[[en]] rêve.", ["préposition", "pronom personnel"], 1,
             "Pronom personnel (= de cela) : il ne précède aucun complément ; il remplace « de cela »."),
    cameleon(6, "[[S']]il pleut, je reste.", ["conjonction de subordination", "adverbe"], 0,
             "Conjonction de subordination : elle ouvre la subordonnée « il pleut » (condition)."),
    cameleon(7, "Il est [[si]] fatigué.", ["conjonction de subordination", "adverbe"], 1,
             "Adverbe d'intensité : il modifie l'adjectif « fatigué » (= très)."),
]
chasses = [
    chasse(1, "Touche tous les compléments circonstanciels.",
           ["Au décès de ma grand-mère", ",", "vingt ans plus tard", ",", "j'", "ai retrouvé", "le bijou", "dans sa chambre", "."], [0, 2, 7],
           "Les trois CC (temps, temps, lieu) se suppriment et se déplacent. « le bijou » est COD : on ne peut pas le supprimer.", "DNB 2025, Asie"),
    chasse(2, "Touche les deux COD.", ["Je", "te", "farcis", "et", "je", "t'", "écrase", "."], [1, 5],
           "« te » et « t' » : pronoms personnels COD de « farcis » et de « écrase ».", "Fournel, DNB 2026"),
    chasse(3, "Touche les pronoms relatifs (pas la conjonction).",
           ["Le livre", "que", "je lis", "parle", "d'une élégance", "qui", "ignore", "l'âge", ";", "je sais", "que", "tu", "l'", "aimeras", "."], [1, 5],
           "« que » (reprend « livre ») et « qui » (reprend « élégance ») sont relatifs. Le second « que » ne reprend rien : conjonction de subordination."),
    chasse(4, "Touche les adjectifs épithètes (pas les attributs).",
           ["Une", "mer", "calme", "borde", "la", "ville", "insolente", ";", "la", "vie", "semble", "simple", "."], [2, 6],
           "« calme » et « insolente » sont collés au nom. « simple » suit le verbe d'état « sembler » : attribut du sujet."),
    chasse(5, "Touche les sujets des verbes conjugués.",
           ["Jour et nuit", ",", "une fumée étouffante", "emplit", "l'épaisseur des fourrés", ";", "les habitants", "fuient", "."], [2, 6],
           "C'est une fumée étouffante qui emplit ; ce sont les habitants qui fuient. « Jour et nuit » est un CC de temps.", "d'après Daudet, DNB 2024"),
]

cartes = [
    ("Classe ou fonction : quelle différence ?", "La classe = ce que le mot est (elle ne dépend pas de la phrase). La fonction = ce qu'il fait, par rapport à un autre mot."),
    ("Cite les 5 classes de mots variables.", "nom · déterminant · adjectif · pronom · verbe"),
    ("Cite les 4 classes de mots invariables.", "adverbe · préposition · conjonction de coordination · conjonction de subordination"),
    ("Quelles fonctions se rattachent au verbe ?", "sujet · COD · COI · COS · attribut du sujet · attribut du COD · complément d'agent"),
    ("Quelles fonctions trouve-t-on dans le groupe nominal ?", "épithète · complément du nom · apposition"),
    ("Cite 5 verbes d'état.", "être · paraître · sembler · devenir · demeurer · rester · avoir l'air"),
    ("Quel test prouve qu'un mot est un verbe ?", "Je change le temps (hier / demain) : il change. Je peux l'encadrer par ne… pas."),
    ("« que » : conjonction ou pronom relatif ? Comment trancher ?", "Pronom relatif : il reprend un nom placé avant (le livre que je lis). Conjonction : il ne reprend rien (je sais que…)."),
    ("Quel test prouve qu'un groupe est sujet ?", "« C'est… qui » + verbe. Le verbe s'accorde avec lui."),
    ("Quel test prouve qu'un groupe est COD ?", "Pas de préposition ; je le remplace par le, la, les (ou en)."),
    ("Qu'est-ce qui distingue le COI du COD ?", "Le COI est introduit par une préposition (à, de). Il se remplace par lui, leur, y, en."),
    ("Qu'est-ce qu'un COS ?", "Un second complément d'objet, quand le verbe a déjà un COD : Il offre un livre à sa sœur."),
    ("Quel test prouve qu'un groupe est complément circonstanciel ?", "On peut le supprimer ET le déplacer."),
    ("Comment reconnaître un attribut du sujet ?", "Il suit un verbe d'état ; on peut remplacer le verbe par être ; il s'accorde avec le sujet."),
    ("Épithète ou attribut : comment trancher ?", "Épithète : à côté du nom, sans verbe. Attribut : relié au sujet par un verbe d'état."),
    ("Comment reconnaître une apposition ?", "Détachée par une virgule, elle désigne la même réalité que le nom ; on peut la supprimer."),
    ("« Les autres peuvent venir, je les attends » (Cendrars, DNB 2026). Classe et fonction de « les » ?", "Pronom personnel ; COD de « attends ». Aucun nom après lui : ce n'est pas un déterminant."),
    ("« cette ville insolente qui lui avait pris sa place » (Daudet, DNB 2024). Classe et fonction de « lui » ?", "Pronom personnel ; COS de « avait pris ». Le COD est déjà « sa place »."),
    ("« Cette douceur est redoutable. » (Rigo, DNB 2024). Fonction de « redoutable » ?", "Attribut du sujet « Cette douceur ». « être » est un verbe d'état."),
    ("« une fumée étouffante » (Daudet, DNB 2024). Fonction de « étouffante » ?", "Épithète du nom « fumée ». Aucun verbe entre le nom et l'adjectif."),
    ("« la broche en perle que nous regardons » (DNB 2025, Asie). Classe et fonction de « que » ?", "Pronom relatif (reprend « broche ») ; COD de « regardons »."),
    ("« cette élégance qui ignore l'âge » (Rigo, DNB 2024). Classe et fonction de « qui » ?", "Pronom relatif (reprend « élégance ») ; sujet de « ignore »."),
    ("« Jour et nuit une fumée étouffante emplit l'épaisseur des fourrés. » Fonction de « l'épaisseur des fourrés » ?", "COD de « emplit ». Ni supprimable ni déplaçable ; on peut dire : une fumée l'emplit."),
    ("« Jour et nuit une fumée étouffante emplit l'épaisseur des fourrés. » Fonction de « Jour et nuit » ?", "Complément circonstanciel de temps. Supprimable et déplaçable."),
]

def fonction(code, titre, rattache, texte, detail, test, exemple, piege, source=None):
    s = {"badge": code, "genre": "fonction", "titre": titre, "etiquette": rattache, "texte": texte,
         "detail": detail, "test": test, "exemple": exemple, "piege": piege}
    if source:
        s["source"] = source
    return s

lecon = {
    "accroche": "Ce qu'est le mot, ce qu'il fait : la base de toute réponse de grammaire au DNB.",
    "objectifs": ["Donner la classe ET la fonction d'un mot ou d'un groupe, comme au DNB.",
                  "Prouver chaque réponse par une manipulation : remplacer, supprimer, déplacer.",
                  "Rédiger une réponse complète : « X est un…, il est … du verbe … »."],
    "sections": [
        {"titre": "Classe ou fonction ?",
         "colonnes": [{"titre": "La classe", "texte": "Ce que le mot **EST**. Elle ne dépend pas de la phrase (le dictionnaire l'indique). Elle concerne un mot."},
                      {"titre": "La fonction", "texte": "Ce que le mot **FAIT** dans la phrase. Elle dépend de sa relation avec un autre mot : verbe, nom, adjectif. Elle concerne souvent un **groupe entier**."}],
         "exemple": "« Jour et nuit **une fumée étouffante** emplit **l'épaisseur des fourrés**. » La fonction porte sur le groupe entier : sujet et COD, pas seulement « fumée » ou « épaisseur ».",
         "source": "Daudet, Wood'stown, DNB 2024"},
        {"titre": "Rappel : 9 classes, 9 tests",
         "tableau": [["N", "Le nom", "un / le ___ devant"], ["D", "Le déterminant", "impossible à supprimer"],
                     ["Adj", "L'adjectif", "s'accorde ; « très » devant"], ["Pro", "Le pronom", "remplace un GN ou désigne qui parle"],
                     ["V", "Le verbe", "change avec hier / demain"], ["Adv", "L'adverbe", "invariable, souvent supprimable"],
                     ["Prép", "La préposition", "toujours suivie d'un complément"], ["CC", "La conjonction de coordination", "mais, ou, et, or, ni, car"],
                     ["CS", "La conjonction de subordination", "ouvre une subordonnée (que, quand, si…)"]],
         "texte": "En 3e, une classe se prouve, elle ne se devine pas."},
        {"titre": "Les mots caméléons : pièges du DNB",
         "texte": "Leur classe ne se lit qu'en contexte.",
         "paires": [{"mot": "que", "cas": [["Je sais que tu mens.", "conjonction de subordination"], ["Le livre que je lis.", "pronom relatif (reprend « livre »)"]]},
                    {"mot": "leur", "cas": [["Je leur parle.", "pronom (= à eux)"], ["Leurs amis arrivent.", "déterminant possessif"]]},
                    {"mot": "en", "cas": [["Il vit en Bretagne.", "préposition"], ["J'en rêve.", "pronom (= de cela)"]]},
                    {"mot": "si", "cas": [["S'il pleut, je reste.", "conjonction de subordination"], ["Il est si fatigué.", "adverbe d'intensité"]]}]},
        {"titre": "À quoi le groupe se rattache-t-il ?",
         "texte": "Une fonction est toujours une **relation**. Avant de nommer une fonction, je dis à quoi le groupe se rattache.",
         "groupes": [{"titre": "Au verbe", "texte": "Il complète le verbe ou s'accorde avec lui : sujet, COD, COI, COS, attribut du sujet / du COD, complément d'agent.", "badges": ["S", "COD", "COI", "COS", "Att", "Ag"], "genre": "fonction"},
                     {"titre": "À la phrase", "texte": "Il ajoute une circonstance ; on peut l'enlever : complément circonstanciel (complément de phrase).", "badges": ["CCirc"], "genre": "fonction"},
                     {"titre": "Au nom ou à l'adjectif", "texte": "Il fait partie d'un groupe nominal ou adjectival : épithète, complément du nom, apposition, complément de l'adjectif.", "badges": ["Ép", "CdN", "App"], "genre": "fonction"}]},
        fonction("S", "Le sujet", "au verbe", "Il dit de qui ou de quoi l'on parle ; il commande l'accord du verbe.",
                 "Ce peut être un GN, un pronom, un infinitif (Mentir est inutile) ou une proposition. Il est souvent avant le verbe, mais pas toujours.",
                 "« C'est… qui » + verbe : C'est une fumée étouffante qui emplit l'épaisseur des fourrés.",
                 "Jour et nuit **une fumée étouffante** emplit l'épaisseur des fourrés. → tout le GN est sujet.",
                 "Le sujet peut être un pronom relatif : « cette élégance **qui** ignore l'âge » → qui est sujet de « ignore ».", "Daudet, DNB 2024 ; Rigo, DNB 2024"),
        fonction("COD", "Le COD", "au verbe", "Complément d'objet direct : il complète le verbe sans préposition.",
                 "COI : complément d'objet indirect, avec une préposition (à, de) ; remplaçable par lui, leur, y, en. COS : deuxième complément quand le verbe a déjà un COD ; remplaçable par lui, leur.",
                 "Remplaçable par le, la, les, en.",
                 "« Je te farcis et je **t'**écrase » (COD) · « j'avais rendu visite **à la directrice du lycée** » (COI) · « qui **lui** avait pris sa place » (COS)",
                 "« j'ai retrouvé le bijou **dans sa chambre** » : ce n'est pas un COI, c'est un CC de lieu. Et « Il boit **du** lait » : « du » est un déterminant, « du lait » est COD.",
                 "Fournel, DNB 2026 ; Beauvoir, DNB 2025 ; Daudet, DNB 2024"),
        fonction("Att", "Les attributs", "au verbe", "L'attribut du sujet donne une qualité au sujet, par l'intermédiaire d'un verbe d'état. L'attribut du COD donne une qualité au COD (trouver, juger, rendre, élire, nommer).",
                 "Verbes d'état : être, paraître, sembler, devenir, demeurer, rester, avoir l'air.",
                 "Je remplace le verbe par « être » ; l'attribut s'accorde avec le sujet. Pour l'attribut du COD : « … que [COD] est [attribut] ».",
                 "« Cette douceur est **redoutable**. » · Je trouve ce film **ennuyeux**. → je trouve que ce film est ennuyeux.",
                 "« la vie semble **simple** » : après un verbe d'état, jamais de COD : « simple » est attribut du sujet.", "Rigo, DNB 2024"),
        fonction("CCirc", "Le complément circonstanciel", "à la phrase", "Il précise une circonstance : temps, lieu, manière, cause, but, conséquence…",
                 "On l'appelle aussi complément de phrase. Ce peut être un GN, un groupe prépositionnel, un adverbe, une subordonnée ou un gérondif.",
                 "Supprimable ET déplaçable : Une fumée étouffante emplit **jour et nuit** l'épaisseur des fourrés.",
                 "**Au décès de ma grand-mère, vingt ans plus tard**, j'ai retrouvé le bijou **dans sa chambre**.",
                 "« Il habite à Lyon. » On ne peut pas supprimer (*Il habite) : ce n'est pas un CC, c'est un complément du verbe.", "DNB 2025, Asie"),
        fonction("CdN", "Les fonctions dans le groupe nominal", "au nom", "Épithète : adjectif à côté du nom, sans verbe. Complément du nom : groupe qui précise le nom, le plus souvent avec une préposition. Apposition : détachée par une virgule, elle désigne la même réalité que le nom.",
                 "À connaître aussi : le complément de l'adjectif (fier de son fils) et le complément d'agent (trahi par son frère).",
                 "Épithète : aucun verbe entre le nom et l'adjectif. CdN : nom + préposition + GN. Apposition : on peut la supprimer ou ajouter « qui est ».",
                 "une fumée **étouffante** · la broche **en perle** · « J'étais là, **seule**, **les mains vides** »",
                 "Ne pas confondre l'épithète (une mer **calme**) et l'attribut (la mer reste **calme**).", "Daudet, DNB 2024 ; DNB 2025, Asie ; Beauvoir, DNB 2025"),
        {"titre": "Même mot, fonctions différentes",
         "texte": "Ici la classe reste la même, c'est la fonction qui change.",
         "paires": [{"mot": "calme", "cas": [["Une mer calme.", "épithète"], ["La mer reste calme.", "attribut du sujet"]]},
                    {"mot": "le soir", "cas": [["Le soir tombe.", "sujet de « tombe »"], ["Le soir, il lit.", "CC de temps"]]},
                    {"mot": "la mer", "cas": [["La mer monte.", "sujet de « monte »"], ["Il contemple la mer.", "COD de « contemple »"]]},
                    {"mot": "qui / que", "cas": [["Le film qui passe.", "qui : sujet de « passe »"], ["Le film que je vois.", "que : COD de « vois »"]]}]},
        {"titre": "Ma méthode DNB en 4 étapes",
         "etapes": [{"titre": "Je repère le verbe conjugué.", "texte": "Hier / demain : ce qui change, c'est lui. Puis je trouve son sujet."},
                    {"titre": "Je trouve la classe.", "texte": "J'applique un test : déterminant devant ? accord ? suppression ?"},
                    {"titre": "Je trouve le support.", "texte": "À quoi le groupe se rattache-t-il : verbe, phrase, nom, adjectif ?"},
                    {"titre": "Je rédige deux réponses.", "texte": "« le bijou » : groupe nominal ; COD du verbe « ai retrouvé »."}]},
    ],
    "retenir": ["La classe dit ce qu'est le mot ; la fonction dit ce qu'il fait, par rapport à un autre mot.",
                "Pour trouver une fonction, je cherche d'abord le support : le verbe, la phrase, le nom ou l'adjectif.",
                "Au DNB, je donne la classe ET la fonction, et je prouve par une manipulation."],
}

point = {
    "id": "3e-001", "niveau": "3e", "numero": "001", "titre": "Les classes et fonctions grammaticales",
    "source": "Leçon, flashcards et contrôles n°1 à 3 (Drive : 3ème / Grammaire / 001) ; phrases tirées des sujets du DNB 2024-2026",
    "listes": {"natures": NATURES, "fonctions": FONCTIONS},
    "lecon": lecon,
    "cartes": [{"id": f"3e-001-f{n:02d}", "recto": r, "verso": v} for n, (r, v) in enumerate(cartes, 1)],
    "exercices": exercices + chasses,
}
sortie = pathlib.Path(__file__).resolve().parent.parent / "web" / "contenu" / "3e-001.json"
sortie.write_text(json.dumps(point, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(sortie, len(exercices) + len(chasses), "exercices,", len(cartes), "cartes")
