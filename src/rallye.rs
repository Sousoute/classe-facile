//! Règles du rallye lecture (QCM), sans interface : dossiers, filtres,
//! statistiques d'un livre et de la classe, brouillon de question, aperçu
//! côté élève, remplacement d'un QCM depuis un fichier.

use crate::model::{PortalAttempt, Question, Quiz, parse_quiz_file};
use crate::stats::parse_decimal;

/// Choix du filtre « dossier » qui montre tous les QCM.
pub(crate) const ALL_FOLDERS: &str = "Tous les QCM";
/// Choix du dossier d'un QCM qui n'est rangé nulle part.
pub(crate) const NO_FOLDER: &str = "Sans dossier";

#[derive(PartialEq, Clone, Copy, Default, Debug)]
pub(crate) enum Filter {
    #[default]
    All,
    Open,
    Closed,
}

/// Dossiers enregistrés et dossiers cités par les QCM, triés sans doublon.
pub(crate) fn folders(saved: &[String], quizzes: &[Quiz]) -> Vec<String> {
    let mut folders = saved.to_vec();
    folders.extend(
        quizzes
            .iter()
            .filter_map(|quiz| quiz.folder.clone())
            .filter(|name| !name.trim().is_empty()),
    );
    folders.sort_by_key(|name| name.to_lowercase());
    folders.dedup();
    folders
}

/// Rangs des QCM visibles avec ce dossier, ce filtre et cette recherche.
pub(crate) fn shown(quizzes: &[Quiz], folder: &str, filter: Filter, search: &str) -> Vec<usize> {
    let search = search.trim().to_lowercase();
    quizzes
        .iter()
        .enumerate()
        .filter(|(_, quiz)| folder == ALL_FOLDERS || quiz.folder.as_deref() == Some(folder))
        .filter(|(_, quiz)| match filter {
            Filter::All => true,
            Filter::Open => quiz.portal,
            Filter::Closed => !quiz.portal,
        })
        .filter(|(_, quiz)| search.is_empty() || quiz.title.to_lowercase().contains(&search))
        .map(|(i, _)| i)
        .collect()
}

/// Range un QCM : `None` pour « Sans dossier ».
pub(crate) fn folder_choice(name: &str) -> Option<String> {
    (name != NO_FOLDER && name != ALL_FOLDERS).then(|| name.to_owned())
}

/// Crée un dossier, ou renomme `old` (les QCM qui y sont rangés suivent).
pub(crate) fn save_folder(
    folders: &mut Vec<String>,
    quizzes: &mut [Quiz],
    old: Option<&str>,
    name: &str,
) {
    if let Some(old) = old {
        for quiz in quizzes.iter_mut() {
            if quiz.folder.as_deref() == Some(old) {
                quiz.folder = Some(name.to_owned());
            }
        }
        folders.retain(|folder| folder != old);
    }
    if !folders.iter().any(|item| item.eq_ignore_ascii_case(name)) {
        folders.push(name.to_owned());
    }
}

/// Supprime un dossier ; ses QCM sont conservés, sans dossier.
pub(crate) fn delete_folder(folders: &mut Vec<String>, quizzes: &mut [Quiz], old: &str) {
    folders.retain(|name| name != old);
    for quiz in quizzes.iter_mut() {
        if quiz.folder.as_deref() == Some(old) {
            quiz.folder = None;
        }
    }
}

/// Bonnes réponses d'une question, triées (les anciens fichiers n'ont que `correct`).
pub(crate) fn expected_answers(question: &Question) -> Vec<usize> {
    let mut expected = if question.correct_answers.is_empty() {
        vec![question.correct]
    } else {
        question.correct_answers.clone()
    };
    expected.sort_unstable();
    expected.dedup();
    expected
}

/// Juste seulement si l'élève a coché toutes les bonnes réponses, et elles seules.
pub(crate) fn is_right(question: &Question, selected: &[usize]) -> bool {
    let mut selected = selected.to_vec();
    selected.sort_unstable();
    selected.dedup();
    selected == expected_answers(question)
}

/// Bonnes réponses d'un aperçu (une liste de choix par question).
pub(crate) fn preview_score(quiz: &Quiz, answers: &[Vec<usize>]) -> usize {
    quiz.questions
        .iter()
        .enumerate()
        .filter(|(n, q)| is_right(q, answers.get(*n).map(Vec::as_slice).unwrap_or(&[])))
        .count()
}

/// Question du formulaire de création : énoncé, quatre réponses remplies,
/// au moins une bonne réponse.
pub(crate) fn draft_question(
    prompt: &str,
    choices: &[String; 4],
    correct: [bool; 4],
) -> Option<Question> {
    let prompt = prompt.trim().to_owned();
    let choices = choices
        .iter()
        .map(|s| s.trim().to_owned())
        .collect::<Vec<_>>();
    let correct_answers = (0..4).filter(|&i| correct[i]).collect::<Vec<_>>();
    if prompt.is_empty() || choices.iter().any(String::is_empty) || correct_answers.is_empty() {
        return None;
    }
    Some(Question {
        prompt,
        choices,
        correct: correct_answers[0],
        correct_answers,
        audio: None,
        audio_seconds: 0,
    })
}

/// « 1,5 » minute → 90 secondes ; vide ou illisible → sans limite.
pub(crate) fn minutes_to_seconds(text: &str) -> u32 {
    parse_decimal(text)
        .map(|minutes| (minutes.max(0.0) * 60.0).round() as u32)
        .unwrap_or(0)
}

/// Lit le fichier qui remplace un QCM : un seul QCM, vérifié comme à l'import.
pub(crate) fn replacement(text: &str) -> Result<Quiz, String> {
    let mut quizzes = parse_quiz_file(text)?;
    if quizzes.len() != 1 {
        return Err("le fichier contient plusieurs QCM".into());
    }
    Ok(quizzes.remove(0))
}

/// Même livre, questions corrigées : on garde le rangement et le suivi du portail.
pub(crate) fn keep_tracking(quiz: &mut Quiz, previous: &Quiz) {
    quiz.folder = previous.folder.clone();
    quiz.id = previous.id;
    quiz.portal = previous.portal;
    quiz.attempts = previous.attempts.clone();
    if quiz.cover.is_none() {
        quiz.cover = previous.cover.clone();
    }
}

/// Titre d'un QCM importé, distinct des titres déjà présents.
pub(crate) fn import_title(title: &str, quizzes: &[Quiz]) -> String {
    if quizzes.iter().any(|q| q.title.eq_ignore_ascii_case(title)) {
        format!("{title} (importé)")
    } else {
        title.to_owned()
    }
}

/// « 5 questions · 30 s/question · 10 min · Dossier · session en classe ».
pub(crate) fn meta_line(quiz: &Quiz) -> String {
    let count = quiz.questions.len();
    let mut meta = format!("{count} question{}", if count > 1 { "s" } else { "" });
    if quiz.question_seconds > 0 {
        meta.push_str(&format!(" · {} s/question", quiz.question_seconds));
    }
    if quiz.timer_seconds > 0 {
        meta.push_str(&format!(" · {} min", quiz.timer_seconds.div_ceil(60)));
    }
    if let Some(folder) = &quiz.folder {
        meta.push_str(&format!(" · {folder}"));
    }
    if quiz.sessions.iter().any(|s| s.active) {
        meta.push_str(" · session en classe");
    }
    meta
}

/// Explication des limites de temps choisies pour un livre.
pub(crate) fn timer_hint(minutes: u32, per_question: u32, quiz: &Quiz) -> String {
    let questions = quiz.questions.len() as u32;
    let listening: u32 = quiz.questions.iter().map(|q| q.audio_seconds).sum();
    match (minutes, per_question) {
        (0, 0) => "Aucune limite : l’élève prend le temps qu’il veut.".to_owned(),
        (0, s) => format!(
            "Chaque question se ferme après {s} s (au plus {} min au total{}). Une question non validée à temps compte faux.",
            (s * questions + listening).div_ceil(60),
            if listening > 0 {
                ", écoute comprise"
            } else {
                ""
            }
        ),
        (m, 0) => {
            format!("Le QCM se ferme après {m} min ; les questions sans réponse comptent faux.")
        }
        (m, s) => format!("{s} s par question et {m} min au maximum pour l’ensemble."),
    }
}

/// Réponses d'un livre venant d'élèves de la classe, et leur moyenne
/// ramenée au nombre de questions.
pub(crate) struct BookStats {
    pub(crate) answered: usize,
    pub(crate) average: Option<f32>,
}

pub(crate) fn book_stats(quiz: &Quiz, students: &[(u64, String)]) -> BookStats {
    let answered = quiz
        .attempts
        .iter()
        .filter(|a| students.iter().any(|s| s.0 == a.student_id))
        .collect::<Vec<_>>();
    let count = quiz.questions.len() as f32;
    let average = (!answered.is_empty()).then(|| {
        answered
            .iter()
            .map(|a| {
                if a.total > 0 {
                    a.score as f32 / a.total as f32 * count
                } else {
                    0.0
                }
            })
            .sum::<f32>()
            / answered.len() as f32
    });
    BookStats {
        answered: answered.len(),
        average,
    }
}

/// Chiffres du bandeau : réponses reçues, moyenne sur 20, élèves sans lecture.
pub(crate) struct ClassStats {
    pub(crate) answers: usize,
    pub(crate) average: Option<f32>,
    pub(crate) idle: Vec<String>,
}

pub(crate) fn class_stats(quizzes: &[Quiz], students: &[(u64, String)]) -> ClassStats {
    let attempts = quizzes
        .iter()
        .flat_map(|q| &q.attempts)
        .filter(|a| students.iter().any(|s| s.0 == a.student_id))
        .collect::<Vec<_>>();
    let scored = attempts
        .iter()
        .filter(|a| a.total > 0)
        .map(|a| a.score as f32 / a.total as f32 * 20.0)
        .collect::<Vec<_>>();
    let average = (!scored.is_empty()).then(|| scored.iter().sum::<f32>() / scored.len() as f32);
    let idle = students
        .iter()
        .filter(|s| !attempts.iter().any(|a| a.student_id == s.0))
        .map(|s| s.1.clone())
        .collect();
    ClassStats {
        answers: attempts.len(),
        average,
        idle,
    }
}

/// Dernières réponses d'élèves de la classe, la plus récente d'abord.
pub(crate) fn recent<'a>(
    quizzes: &'a [Quiz],
    students: &'a [(u64, String)],
    limit: usize,
) -> Vec<(&'a Quiz, &'a PortalAttempt, &'a str)> {
    let mut recent = quizzes
        .iter()
        .flat_map(|q| q.attempts.iter().map(move |a| (q, a)))
        .filter_map(|(q, a)| {
            students
                .iter()
                .find(|s| s.0 == a.student_id)
                .map(|s| (q, a, s.1.as_str()))
        })
        .collect::<Vec<_>>();
    recent.sort_by_key(|(_, a, _)| std::cmp::Reverse(a.submitted_at));
    recent.truncate(limit);
    recent
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(correct: &[usize]) -> Question {
        Question {
            prompt: "?".into(),
            choices: vec!["a".into(), "b".into(), "c".into(), "d".into()],
            correct: correct.first().copied().unwrap_or(0),
            correct_answers: correct.to_vec(),
            audio: None,
            audio_seconds: 0,
        }
    }

    fn quiz(title: &str, folder: Option<&str>, portal: bool) -> Quiz {
        Quiz {
            title: title.into(),
            questions: vec![question(&[0])],
            folder: folder.map(Into::into),
            portal,
            ..Default::default()
        }
    }

    fn attempt(student_id: u64, score: usize, total: usize, at: u64) -> PortalAttempt {
        PortalAttempt {
            student_id,
            score,
            total,
            answers: vec![],
            submitted_at: at,
        }
    }

    #[test]
    fn dossiers_reunis_tries_sans_doublon() {
        let quizzes = [
            quiz("A", Some("Zola"), false),
            quiz("B", Some("albums"), false),
            quiz("C", Some("  "), false),
            quiz("D", None, false),
        ];
        let saved = ["Zola".to_owned(), "Contes".to_owned()];
        assert_eq!(folders(&saved, &quizzes), ["albums", "Contes", "Zola"]);
    }

    #[test]
    fn filtres_dossier_ouverture_et_recherche() {
        let quizzes = [
            quiz("Le Petit Prince", Some("6e"), true),
            quiz("L'Odyssée", Some("6e"), false),
            quiz("Petit Nicolas", None, false),
        ];
        assert_eq!(shown(&quizzes, ALL_FOLDERS, Filter::All, ""), [0, 1, 2]);
        assert_eq!(shown(&quizzes, "6e", Filter::All, ""), [0, 1]);
        assert_eq!(shown(&quizzes, ALL_FOLDERS, Filter::Open, ""), [0]);
        assert_eq!(shown(&quizzes, ALL_FOLDERS, Filter::Closed, " petit "), [2]);
    }

    #[test]
    fn renommer_un_dossier_deplace_ses_qcm() {
        let mut saved = vec!["6e".to_owned()];
        let mut quizzes = vec![quiz("A", Some("6e"), false), quiz("B", None, false)];
        save_folder(&mut saved, &mut quizzes, Some("6e"), "Sixième");
        assert_eq!(saved, ["Sixième"]);
        assert_eq!(quizzes[0].folder.as_deref(), Some("Sixième"));
        assert_eq!(quizzes[1].folder, None);
        save_folder(&mut saved, &mut quizzes, None, "sixième");
        assert_eq!(saved, ["Sixième"], "pas de doublon à la casse près");
    }

    #[test]
    fn supprimer_un_dossier_garde_les_qcm() {
        let mut saved = vec!["6e".to_owned(), "5e".to_owned()];
        let mut quizzes = vec![quiz("A", Some("6e"), false), quiz("B", Some("5e"), false)];
        delete_folder(&mut saved, &mut quizzes, "6e");
        assert_eq!(saved, ["5e"]);
        assert_eq!(quizzes.len(), 2);
        assert_eq!(quizzes[0].folder, None);
        assert_eq!(folder_choice(NO_FOLDER), None);
        assert_eq!(folder_choice("5e").as_deref(), Some("5e"));
    }

    #[test]
    fn reponse_juste_seulement_si_toutes_les_bonnes_et_elles_seules() {
        let multiple = question(&[2, 0]);
        assert!(is_right(&multiple, &[0, 2]));
        assert!(is_right(&multiple, &[2, 0, 2]));
        assert!(!is_right(&multiple, &[0]));
        assert!(!is_right(&multiple, &[0, 1, 2]));
        let ancienne = Question {
            correct: 3,
            correct_answers: vec![],
            ..question(&[])
        };
        assert!(is_right(&ancienne, &[3]));
        let mut qcm = quiz("A", None, false);
        qcm.questions = vec![question(&[1]), multiple, ancienne];
        assert_eq!(preview_score(&qcm, &[vec![1], vec![0], vec![3]]), 2);
        assert_eq!(preview_score(&qcm, &[vec![1]]), 1, "questions sans réponse");
    }

    #[test]
    fn brouillon_de_question_complet_et_a_plusieurs_bonnes_reponses() {
        let choices = ["a".into(), " b ".into(), "c".into(), "d".into()];
        let q = draft_question(" Qui ? ", &choices, [true, false, true, false]).unwrap();
        assert_eq!(q.prompt, "Qui ?");
        assert_eq!(q.choices[1], "b");
        assert_eq!(q.correct_answers, [0, 2]);
        assert_eq!(q.correct, 0);
        assert!(draft_question("Qui ?", &choices, [false; 4]).is_none());
        assert!(draft_question("  ", &choices, [true; 4]).is_none());
        let incomplete = ["a".into(), "".into(), "c".into(), "d".into()];
        assert!(draft_question("Qui ?", &incomplete, [true; 4]).is_none());
    }

    #[test]
    fn minutes_avec_virgule() {
        assert_eq!(minutes_to_seconds("1,5"), 90);
        assert_eq!(minutes_to_seconds("10"), 600);
        assert_eq!(minutes_to_seconds("-3"), 0);
        assert_eq!(minutes_to_seconds("abc"), 0);
    }

    #[test]
    fn remplacement_repare_chaque_question_separement() {
        let text = r#"{"title":"Lion","questions":[
            {"prompt":"Un ?","choices":["a","b","c"],"correct_answers":[0,2]},
            {"prompt":"Deux ?","choices":["a","b"],"correct":1}]}"#;
        let quiz = replacement(text).unwrap();
        assert_eq!(quiz.questions[0].correct_answers, [0, 2]);
        assert_eq!(quiz.questions[1].correct_answers, [1]);
        let two = format!("[{text},{text}]");
        assert!(replacement(&two).is_err());
        let invalid = r#"{"title":"X","questions":[{"prompt":"?","choices":["a","b"],"correct_answers":[5]}]}"#;
        assert!(replacement(invalid).is_err());
    }

    #[test]
    fn remplacement_garde_le_suivi_du_portail() {
        let mut previous = quiz("Ancien", Some("6e"), true);
        previous.id = 42;
        previous.cover = Some("couverture.png".into());
        previous.attempts = vec![attempt(1, 3, 4, 10)];
        let mut new = quiz("Nouveau", None, false);
        keep_tracking(&mut new, &previous);
        assert_eq!(new.title, "Nouveau");
        assert_eq!((new.id, new.portal), (42, true));
        assert_eq!(new.folder.as_deref(), Some("6e"));
        assert_eq!(new.attempts.len(), 1);
        assert_eq!(new.cover.as_deref(), Some("couverture.png"));
    }

    #[test]
    fn titre_importe_distinct() {
        let quizzes = [quiz("Le Lion", None, false)];
        assert_eq!(import_title("le lion", &quizzes), "le lion (importé)");
        assert_eq!(import_title("Zadig", &quizzes), "Zadig");
    }

    #[test]
    fn ligne_de_details() {
        let mut q = quiz("A", Some("6e"), false);
        assert_eq!(meta_line(&q), "1 question · 6e");
        q.questions.push(question(&[0]));
        q.question_seconds = 30;
        q.timer_seconds = 90;
        assert_eq!(meta_line(&q), "2 questions · 30 s/question · 2 min · 6e");
    }

    #[test]
    fn statistiques_limitees_aux_eleves_de_la_classe() {
        let students = [(1, "Ana".to_owned()), (2, "Bob".to_owned())];
        let mut a = quiz("A", None, false);
        a.questions = vec![question(&[0]); 4];
        a.attempts = vec![attempt(1, 2, 4, 5), attempt(99, 4, 4, 9)];
        let book = book_stats(&a, &students);
        assert_eq!(book.answered, 1);
        assert_eq!(book.average, Some(2.0));
        let class = class_stats(std::slice::from_ref(&a), &students);
        assert_eq!(class.answers, 1);
        assert_eq!(class.average, Some(10.0));
        assert_eq!(class.idle, ["Bob"]);
        assert!(
            book_stats(&quiz("B", None, false), &students)
                .average
                .is_none()
        );
    }

    #[test]
    fn dernieres_reponses_les_plus_recentes_d_abord() {
        let students = [(1, "Ana".to_owned()), (2, "Bob".to_owned())];
        let mut a = quiz("A", None, false);
        a.attempts = vec![attempt(1, 1, 1, 5), attempt(99, 1, 1, 50)];
        let mut b = quiz("B", None, false);
        b.attempts = vec![attempt(2, 0, 1, 20)];
        let quizzes = [a, b];
        let list = recent(&quizzes, &students, 8);
        let names = list
            .iter()
            .map(|r| (r.0.title.as_str(), r.2))
            .collect::<Vec<_>>();
        assert_eq!(names, [("B", "Bob"), ("A", "Ana")]);
        assert_eq!(recent(&quizzes, &students, 1).len(), 1);
    }
}
