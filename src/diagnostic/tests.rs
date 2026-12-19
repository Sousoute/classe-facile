use super::dictation::{align, words};
use super::*;

fn task(kind: TaskKind) -> Task {
    default_tasks()
        .into_iter()
        .find(|t| t.kind == kind)
        .unwrap()
}

#[test]
fn le_kit_par_defaut_est_coherent() {
    let tasks = default_tasks();
    assert_eq!(
        tasks.iter().map(|t| t.kind).collect::<Vec<_>>(),
        TaskKind::ALL
    );
    for task in &tasks {
        for item in &task.items {
            assert_eq!(item.choices.len(), 4, "{}", item.prompt);
            assert!(item.correct < item.choices.len());
            assert!(task.kind.skills().contains(&item.skill), "{}", item.prompt);
            let mut distinct = item.choices.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), 4, "choix en double : {}", item.prompt);
        }
        for skill in task.kind.skills() {
            let count = if task.kind == TaskKind::Dictation {
                task.segments
                    .iter()
                    .flat_map(|s| s.tags.values())
                    .filter(|s| *s == skill)
                    .count()
            } else {
                task.items.iter().filter(|i| i.skill == *skill).count()
            };
            assert!(count >= MIN_ITEMS, "{:?} : {count} points", skill);
        }
        for segment in &task.segments {
            let len = words(&segment.text).len();
            assert!(segment.tags.keys().all(|&i| i < len), "{}", segment.text);
        }
    }
    let dictation = task(TaskKind::Dictation);
    let words_total: usize = dictation
        .segments
        .iter()
        .map(|s| words(&s.text).len())
        .sum();
    assert!((50..=70).contains(&words_total), "{words_total} mots");
    assert_eq!(task(TaskKind::Writing).criteria.len(), 5);
}

#[test]
fn les_points_de_la_dictee_tombent_sur_les_bons_mots() {
    let dictation = task(TaskKind::Dictation);
    let tagged = |skill: Skill| {
        dictation
            .segments
            .iter()
            .flat_map(|s| {
                let w = words(&s.text);
                s.tags
                    .iter()
                    .filter(move |(_, t)| **t == skill)
                    .map(move |(i, _)| w[*i].clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(tagged(Skill::Homophones), ["où", "et", "à", "On"]);
    assert_eq!(
        tagged(Skill::VerbAgreement),
        [
            "rentraient",
            "avaient",
            "préparaient",
            "coururent",
            "étaient"
        ]
    );
    assert_eq!(
        tagged(Skill::VerbForms),
        [
            "tombait",
            "travaillé",
            "éclata",
            "tomber",
            "s'abriter",
            "sécha"
        ]
    );
}

#[test]
fn seules_les_epreuves_completes_peuvent_etre_ouvertes() {
    let mut oral = task(TaskKind::Oral);
    assert!(!oral.ready());
    oral.audio = Some("texte.wav".into());
    assert!(oral.ready());
    let mut dictation = task(TaskKind::Dictation);
    dictation.audio = Some("tout.wav".into());
    assert_eq!(dictation.missing(), ["9 segments à enregistrer"]);
    for segment in &mut dictation.segments {
        segment.audio = Some("s.wav".into());
    }
    assert!(dictation.ready());
    assert!(task(TaskKind::Reading).ready());
    assert!(task(TaskKind::Writing).ready());
}

#[test]
fn l_ordre_des_choix_est_stable_et_change_d_un_eleve_a_l_autre() {
    let order = choice_order(7, TaskKind::Reading, 3, 4);
    assert_eq!(order, choice_order(7, TaskKind::Reading, 3, 4));
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, [0, 1, 2, 3]);
    let distinct = (1..40)
        .map(|student| choice_order(student, TaskKind::Reading, 3, 4))
        .collect::<std::collections::HashSet<_>>();
    assert!(distinct.len() > 8);
    // Bonne réponse pas toujours à la même place.
    let firsts = (1..40)
        .map(|student| choice_order(student, TaskKind::Oral, 0, 4)[0])
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(firsts.len(), 4);
}

#[test]
fn un_qcm_est_corrige_par_competence() {
    let vocabulary = task(TaskKind::Vocabulary);
    let mut result = TaskResult::new(TaskKind::Vocabulary, 1);
    // Sens en contexte : 4 sur 4 ; relations : 1 sur 3 dont un « Je ne sais
    // pas » ; morphologie : rien répondu (réponses manquantes = fausses).
    result.choices = vec![Some(0), Some(0), Some(0), Some(0), Some(0), None, Some(2)];
    let out = outcome(&vocabulary, &result);
    assert_eq!(out.unknown, 1);
    assert_eq!(out.ratio, Some(0.5));
    let level = |skill| {
        out.skills
            .iter()
            .find(|s| s.skill == skill)
            .and_then(SkillScore::level)
    };
    assert_eq!(level(Skill::VocabContext), Some(Level::Satisfaisant));
    assert_eq!(level(Skill::VocabRelations), Some(Level::ABesoins));
    assert_eq!(level(Skill::VocabMorphology), Some(Level::ABesoins));
    assert_eq!(out.level(), Some(Level::Fragile));
}

#[test]
fn niveaux_a_50_et_80_pour_cent() {
    assert_eq!(level_of(0.49), Level::ABesoins);
    assert_eq!(level_of(0.5), Level::Fragile);
    assert_eq!(level_of(0.79), Level::Fragile);
    assert_eq!(level_of(0.8), Level::Satisfaisant);
    let few = SkillScore {
        skill: Skill::Lexical,
        right: 2,
        total: 2,
    };
    assert_eq!(few.level(), None);
}

fn w(text: &str) -> Vec<String> {
    words(text)
}

#[test]
fn les_mots_sont_lus_sans_ponctuation_ni_espace_apres_l_apostrophe() {
    assert_eq!(
        w("« Soudain, un orage éclata : »"),
        ["Soudain", "un", "orage", "éclata"]
    );
    assert_eq!(
        w("s’abriter dans l' arbre."),
        ["s'abriter", "dans", "l'arbre"]
    );
}

#[test]
fn l_alignement_retrouve_les_mots_oublies_et_mal_ecrits() {
    let expected = w("Les petites filles coururent s'abriter");
    assert_eq!(
        align(&expected, &w("les filles courure s'abrité")),
        [
            Some("les".to_owned()),
            None,
            Some("filles".to_owned()),
            Some("courure".to_owned()),
            Some("s'abrité".to_owned()),
        ]
    );
    // Mot ajouté : ignoré.
    assert_eq!(
        align(&w("le chat dort"), &w("le gros chat dort")),
        [
            Some("le".to_owned()),
            Some("chat".to_owned()),
            Some("dort".to_owned())
        ]
    );
    assert_eq!(align(&w("le chat"), &[]), [None, None]);
}

#[test]
fn la_dictee_compte_les_points_evalues_et_les_corrections_de_l_enseignant() {
    let dictation = task(TaskKind::Dictation);
    let mut result = TaskResult::new(TaskKind::Dictation, 1);
    result.segments = dictation.segments.iter().map(|s| s.text.clone()).collect();
    // Majuscules et ponctuation ne comptent pas.
    result.segments[0] = "le soir tombait sur le village".into();
    let out = outcome(&dictation, &result);
    assert_eq!(out.ratio, Some(1.0));

    // Deux erreurs d'accord dans le GN, une confusion et/est.
    result.segments[3] = "Devant les porte, leurs mère préparaient une soupe chaude.".into();
    result.segments[5] = "est une pluie glacée se mit à tomber.".into();
    let out = outcome(&dictation, &result);
    let score = |skill| *out.skills.iter().find(|s| s.skill == skill).unwrap();
    assert_eq!(score(Skill::NounAgreement).right, 9);
    assert_eq!(score(Skill::NounAgreement).total, 11);
    assert_eq!(score(Skill::Homophones).right, 3);
    assert_eq!(score(Skill::Lexical).ratio(), 1.0);

    // L'enseignant juge « porte » acceptable : la correction l'emporte.
    let marks = dictation_marks(&dictation, &result);
    let porte = marks[3][2].clone();
    assert_eq!(porte.typed.as_deref(), Some("porte"));
    assert!(!porte.right);
    result.corrections.insert(porte.index, true);
    let marks = dictation_marks(&dictation, &result);
    assert!(marks[3][2].right && marks[3][2].overridden);
    let out = outcome(&dictation, &result);
    assert_eq!(
        out.skills
            .iter()
            .find(|s| s.skill == Skill::NounAgreement)
            .unwrap()
            .right,
        10
    );
}

#[test]
fn l_ecrit_reste_a_evaluer_tant_que_la_grille_est_incomplete() {
    let writing = task(TaskKind::Writing);
    let mut result = TaskResult::new(TaskKind::Writing, 1);
    result.text = "Il était une fois un carton.".into();
    assert_eq!(outcome(&writing, &result).ratio, None);
    result.grid = vec![
        Some(Level::Satisfaisant),
        Some(Level::Fragile),
        Some(Level::Fragile),
        Some(Level::Satisfaisant),
        None,
    ];
    assert_eq!(outcome(&writing, &result).ratio, None);
    result.grid[4] = Some(Level::ABesoins);
    assert_eq!(outcome(&writing, &result).ratio, Some(0.6));
    assert_eq!(outcome(&writing, &result).level(), Some(Level::Fragile));
    assert_eq!(word_count("Il était… une fois — un carton !"), 6);
}

#[test]
fn le_profil_de_lecteur_croise_fluence_et_comprehension_orale() {
    assert_eq!(ReaderProfile::of(125, 0.8), ReaderProfile::Fluent);
    assert_eq!(ReaderProfile::of(85, 0.8), ReaderProfile::Decoding);
    assert_eq!(ReaderProfile::of(130, 0.3), ReaderProfile::Comprehension);
    assert_eq!(ReaderProfile::of(90, 0.4), ReaderProfile::Both);
    assert_eq!(ReaderProfile::of(110, 0.5), ReaderProfile::Fluent);
}

#[test]
fn le_kit_est_complete_et_remis_dans_l_ordre() {
    let mut tasks = vec![
        task(TaskKind::Writing),
        task(TaskKind::Oral),
        task(TaskKind::Oral),
    ];
    tasks[0].title = "Mon sujet".into();
    ensure_tasks(&mut tasks);
    assert_eq!(
        tasks.iter().map(|t| t.kind).collect::<Vec<_>>(),
        TaskKind::ALL
    );
    assert_eq!(tasks[5].title, "Mon sujet");
}

#[test]
fn une_copie_recue_est_rangee_une_fois_et_survit_a_l_annulation() {
    use crate::model::{Classroom, Data, Student};
    let mut data = Data::default();
    let mut class = Classroom::new("6e A".into());
    class.students.push(Student {
        id: 4,
        first: "Ada".into(),
        ..Default::default()
    });
    data.classes.push(class);
    let before = data.clone();
    let mut copy = TaskResult::new(TaskKind::Reading, 100);
    copy.choices = vec![Some(0); 12];
    assert!(record_result(&mut data, 4, copy.clone()));
    assert!(!record_result(
        &mut data,
        4,
        TaskResult::new(TaskKind::Reading, 200)
    ));
    assert!(!record_result(&mut data, 99, copy.clone()));
    // Ctrl+Z vers un état antérieur : la copie reste.
    let mut restored = before.clone();
    carry_results(&data, &mut restored);
    assert_eq!(restored.classes[0].students[0].diagnostic, [copy.clone()]);
    // Une copie plus récente remplace l'ancienne (épreuve rouverte).
    let mut newer = data.clone();
    newer.classes[0].students[0].diagnostic[0].submitted_at = 300;
    carry_results(&newer, &mut data);
    assert_eq!(data.classes[0].students[0].diagnostic[0].submitted_at, 300);
}
