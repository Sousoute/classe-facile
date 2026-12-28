use super::*;
use crate::bulletin::Bulletin;
use crate::diagnostic::TaskResult;
use crate::fluency::{FluencyText, Run};
use crate::library::{Book, Loan};
use crate::model::Grade;
use crate::national::Level;

fn student(id: u64, first: &str, last: &str) -> Student {
    Student {
        id,
        first: first.into(),
        last: last.into(),
        ..Default::default()
    }
}

/// Une 6e de trois élèves, sans rien à faire.
fn quiet() -> (Data, Classroom) {
    let mut class = Classroom::new("6e A".into());
    class.students = vec![
        student(1, "Léa", "Martin"),
        student(2, "Noé", "Petit"),
        student(3, "Inès", "Roux"),
    ];
    let mut data = Data::default();
    data.set_french(true);
    (data, class)
}

#[test]
fn rien_a_faire_liste_vide() {
    let (data, class) = quiet();
    assert!(todos(&data, &class, "2026-12-21").is_empty());
}

#[test]
fn retards_et_copies_d_abord_puis_le_reste() {
    let (mut data, mut class) = quiet();
    data.library.books.push(Book {
        id: 7,
        title: "L’Odyssée".into(),
        ..Default::default()
    });
    data.library.loans.push(Loan {
        id: 1,
        book_id: 7,
        student_id: 2,
        out: "2026-11-01".into(),
        due: "2026-11-22".into(),
        ..Default::default()
    });
    // Une colonne à moitié remplie, une colonne du portail ignorée.
    let mut grade = Grade {
        title: "Dictée 3".into(),
        period: "Trimestre 1".into(),
        ..Default::default()
    };
    grade.scores_by_student_id.insert(1, Some(12.0));
    class.grades.push(grade);
    class.grades.push(Grade {
        title: "QCM".into(),
        quiz_id: Some(4),
        ..Default::default()
    });
    // Une production d'écrit envoyée, pas encore notée ; une autre notée.
    let writing = data
        .diagnostic
        .iter()
        .find(|t| t.kind == TaskKind::Writing)
        .unwrap();
    let criteria = writing.criteria.len();
    class.students[0]
        .diagnostic
        .push(TaskResult::new(TaskKind::Writing, 1));
    let mut graded = TaskResult::new(TaskKind::Writing, 1);
    graded.grid = vec![Some(Level::Fragile); criteria];
    class.students[1].diagnostic.push(graded);

    let list = todos(&data, &class, "2026-12-21");
    let titles: Vec<&str> = list.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Réclamer un livre en retard",
            "Corriger une production d’écrit",
            "Compléter « Dictée 3 »"
        ]
    );
    assert_eq!(list[0].detail, "L’Odyssée (Noé Petit)");
    assert_eq!(list[1].detail, "Diagnostic de 6e : Léa Martin");
    assert_eq!(list[2].detail, "2 élèves sans note, trimestre 1");
    assert_eq!(list[2].target, Target::Grades(Some(0)));
    assert!(list[0].urgent && list[1].urgent && !list[2].urgent);
    // Le diagnostic n'existe qu'en 6e.
    class.name = "5e B".into();
    assert!(
        todos(&data, &class, "2026-12-21")
            .iter()
            .all(|t| t.target != Target::Diagnostic)
    );
}

#[test]
fn fluence_du_trimestre_et_bulletins_du_dernier_trimestre() {
    let (mut data, mut class) = quiet();
    // Sans texte prêt, la fluence ne réclame rien.
    assert!(todos(&data, &class, "2026-12-21").is_empty());
    let text = FluencyText {
        id: 1,
        title: "Le phare".into(),
        text: "un deux trois quatre".into(),
    };
    data.fluency_texts.push(text.clone());
    let run = Run::new(
        "Trimestre 1",
        "2026-11-10",
        &text,
        3,
        &Default::default(),
        60,
    );
    class.students[0].fluency.push(run);
    class.students[1].bulletins.push(Bulletin {
        period: "Trimestre 1".into(),
        ..Default::default()
    });
    let list = todos(&data, &class, "2026-12-21");
    assert_eq!(list[0].title, "Faire lire Noé Petit et Inès Roux");
    assert_eq!(list[0].detail, "Pas encore de fluence au trimestre 1");
    assert_eq!(list[1].title, "Joindre deux bulletins");
    assert_eq!(
        list[1].detail,
        "Réunion parents, trimestre 1 : 1 élève prêt sur 3"
    );
    // En janvier, c'est le trimestre 2 qu'on attend.
    let list = todos(&data, &class, "2027-01-12");
    assert_eq!(list[0].title, "Faire lire la classe");
    assert_eq!(list[0].detail, "Pas encore de fluence au trimestre 2");
    // Au-delà de deux élèves, leur nombre ; leurs noms passent en dessous.
    class.students.push(student(4, "Paul", "Arnaud"));
    class.students.push(student(5, "Lou", "Henry"));
    let list = todos(&data, &class, "2026-12-21");
    assert_eq!(list[0].title, "Faire lire quatre élèves");
    assert_eq!(
        list[0].detail,
        "Pas encore de fluence au trimestre 1 : Noé Petit, Inès Roux et 2 autres"
    );
}

fn grade(title: &str, date: &str) -> Grade {
    Grade {
        title: title.into(),
        date: date.into(),
        period: "Trimestre 1".into(),
        ..Default::default()
    }
}

#[test]
fn une_evaluation_prevue_plus_tard_ne_reclame_pas_ses_notes() {
    let (data, mut class) = quiet();
    class.grades.push(grade("Récit", "22/12/2026"));
    assert!(todos(&data, &class, "2026-12-21").is_empty());
    // Le jour venu, elle attend.
    let list = todos(&data, &class, "2026-12-22");
    assert_eq!(list[0].title, "Noter « Récit »");
    assert_eq!(list[0].detail, "Aucune note, trimestre 1");
    assert_eq!(list[0].action, "Noter");
    // Sans date, on ne sait pas : elle attend aussi.
    class.grades[0].date.clear();
    assert_eq!(todos(&data, &class, "2026-12-21").len(), 1);
}

#[test]
fn trois_evaluations_a_completer_tiennent_en_une_ligne() {
    let (data, mut class) = quiet();
    class.grades = vec![grade("Dictée", ""), grade("Récit", "")];
    let list = todos(&data, &class, "2026-12-21");
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].target, Target::Grades(Some(1)));
    class.grades.push(grade("Grammaire", ""));
    let list = todos(&data, &class, "2026-12-21");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].title, "Compléter trois évaluations");
    assert_eq!(list[0].detail, "Dictée, Récit, Grammaire");
    assert_eq!(list[0].target, Target::Grades(None));
}

#[test]
fn une_classe_vide_attend_ses_eleves() {
    let class = Classroom::new("6e A".into());
    let list = todos(&Data::default(), &class, "2026-12-21");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].target, Target::Students);
}

#[test]
fn la_phrase_sous_la_date() {
    assert_eq!(summary("6e A", 0), "Rien n’attend avec la 6e A.");
    assert_eq!(summary("6e A", 1), "Une chose attend avec la 6e A.");
    assert_eq!(summary("6e A", 3), "Trois choses attendent avec la 6e A.");
    assert_eq!(
        summary("Groupe 2", 2),
        "Deux choses attendent pour Groupe 2."
    );
    assert_eq!(summary("6e A", 12), "12 choses attendent avec la 6e A.");
}

#[test]
fn longues_listes_de_noms_raccourcies() {
    let list: Vec<String> = ["A", "B", "C", "D", "E"].map(String::from).to_vec();
    assert_eq!(names(&list[..3]), "A, B, C");
    assert_eq!(names(&list), "A, B et 3 autres");
}

#[test]
fn sans_module_francais_ni_livre_ni_fluence_ni_diagnostic() {
    let (mut data, mut class) = quiet();
    data.library.loans.push(Loan {
        id: 1,
        book_id: 7,
        student_id: 2,
        due: "2026-11-22".into(),
        ..Default::default()
    });
    class.students[0]
        .diagnostic
        .push(TaskResult::new(TaskKind::Writing, 1));
    data.fluency_texts.push(FluencyText::default());
    assert_eq!(todos(&data, &class, "2026-12-21").len(), 3);
    data.set_french(false);
    assert!(todos(&data, &class, "2026-12-21").is_empty());
}
