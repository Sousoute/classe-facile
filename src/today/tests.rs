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
    (Data::default(), class)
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
            "1 livre en retard",
            "1 production d’écrit à corriger",
            "Notes à saisir : Dictée 3"
        ]
    );
    assert_eq!(list[0].detail, "L’Odyssée (Noé Petit)");
    assert_eq!(list[1].detail, "Diagnostic 6e · Léa Martin");
    assert_eq!(list[2].detail, "2 élèves sans note · Trimestre 1");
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
    assert_eq!(list[0].title, "2 élèves sans fluence au trimestre 1");
    assert_eq!(list[0].detail, "Noé Petit, Inès Roux");
    assert_eq!(list[1].title, "2 bulletins du trimestre 1 manquent");
    assert_eq!(list[1].detail, "Réunion parents · 1 élève sur 3 prêt");
    // En janvier, c'est le trimestre 2 qu'on attend.
    let list = todos(&data, &class, "2027-01-12");
    assert_eq!(list[0].title, "3 élèves sans fluence au trimestre 2");
}

#[test]
fn longues_listes_de_noms_raccourcies() {
    let list: Vec<String> = ["A", "B", "C", "D", "E"].map(String::from).to_vec();
    assert_eq!(names(&list[..3]), "A, B, C");
    assert_eq!(names(&list), "A, B et 3 autres");
}
