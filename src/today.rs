//! Écran « Aujourd'hui » : ce qui attend une action dans la classe, calculé
//! à partir des données, sans rien enregistrer. Les plus pressés d'abord.

use crate::diagnostic::TaskKind;
use crate::model::{Classroom, Data, Student, StudentOrder};

/// Écran où se règle une tâche.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    Grades,
    Library,
    Diagnostic,
    Fluency,
    Meeting,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Todo {
    /// À traiter vite (retard, copie qui attend) : pastille orange.
    pub(crate) urgent: bool,
    pub(crate) title: String,
    pub(crate) detail: String,
    /// Libellé du bouton.
    pub(crate) action: &'static str,
    pub(crate) target: Target,
}

/// Au plus trois noms, puis « et N autres ».
fn names(list: &[String]) -> String {
    match list.len() {
        0..=3 => list.join(", "),
        n => format!("{} et {} autres", list[..2].join(", "), n - 2),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}

fn name(student: &Student, order: StudentOrder) -> String {
    student.display_name(order)
}

/// Les tâches de la classe à la date `today` (AAAA-MM-JJ).
pub(crate) fn todos(data: &Data, class: &Classroom, today: &str) -> Vec<Todo> {
    let order = data.student_order;
    let mut list = Vec::new();

    // Livres en retard.
    let late: Vec<String> = data
        .library
        .loans
        .iter()
        .filter(|l| l.days_late(today) > 0)
        .filter_map(|l| {
            let student = class.students.iter().find(|s| s.id == l.student_id)?;
            let book = data
                .library
                .book(l.book_id)
                .map_or("?", |b| b.title.as_str());
            Some(format!("{book} ({})", name(student, order)))
        })
        .collect();
    if !late.is_empty() {
        list.push(Todo {
            urgent: true,
            title: format!("{} en retard", plural(late.len(), "livre", "livres")),
            detail: names(&late),
            action: "Voir",
            target: Target::Library,
        });
    }

    // Productions d'écrit du diagnostic qui attendent la grille.
    if class.school_year() == Some(6) {
        let criteria = data
            .diagnostic
            .iter()
            .find(|t| t.kind == TaskKind::Writing)
            .map_or(0, |t| t.criteria.len());
        let waiting: Vec<String> = class
            .students
            .iter()
            .filter(|s| {
                crate::diagnostic::result_of(&s.diagnostic, TaskKind::Writing).is_some_and(|r| {
                    (0..criteria.max(1)).any(|c| r.grid.get(c).copied().flatten().is_none())
                })
            })
            .map(|s| name(s, order))
            .collect();
        if !waiting.is_empty() {
            list.push(Todo {
                urgent: true,
                title: format!(
                    "{} à corriger",
                    plural(waiting.len(), "production d’écrit", "productions d’écrit")
                ),
                detail: format!("Diagnostic 6e · {}", names(&waiting)),
                action: "Corriger",
                target: Target::Diagnostic,
            });
        }
    }

    // Notes à saisir (les colonnes du portail se remplissent seules).
    for grade in class.grades.iter().filter(|g| g.quiz_id.is_none()) {
        let empty = class
            .students
            .iter()
            .filter(|s| grade.score_for(s.id).is_none() && grade.mark_for(s.id).is_none())
            .count();
        if empty > 0 {
            list.push(Todo {
                urgent: false,
                title: format!("Notes à saisir : {}", grade.title.trim()),
                detail: format!(
                    "{} sans note · {}",
                    plural(empty, "élève", "élèves"),
                    grade.period
                ),
                action: "Saisir",
                target: Target::Grades,
            });
        }
    }

    // Fluence du trimestre en cours, si des textes sont prêts.
    if !data.fluency_texts.is_empty() {
        let period = crate::fluency::period_of(today);
        let missing: Vec<String> = class
            .students
            .iter()
            .filter(|s| crate::fluency::find(&s.fluency, period).is_none())
            .map(|s| name(s, order))
            .collect();
        if !missing.is_empty() {
            let short = period.replace("Trimestre ", "trimestre ");
            list.push(Todo {
                urgent: false,
                title: format!(
                    "{} sans fluence au {short}",
                    plural(missing.len(), "élève", "élèves")
                ),
                detail: names(&missing),
                action: "Faire lire",
                target: Target::Fluency,
            });
        }
    }

    // Bulletins manquants du dernier trimestre déjà commencé.
    if let Some(period) = crate::bulletin::PERIODS.iter().rev().find(|p| {
        class
            .students
            .iter()
            .any(|s| crate::bulletin::find(&s.bulletins, p).is_some())
    }) {
        let missing = class
            .students
            .iter()
            .filter(|s| crate::bulletin::find(&s.bulletins, period).is_none())
            .count();
        if missing > 0 {
            let ready = class.students.len() - missing;
            list.push(Todo {
                urgent: false,
                title: format!(
                    "{} du {} {}",
                    plural(missing, "bulletin", "bulletins"),
                    period.to_lowercase(),
                    if missing > 1 { "manquent" } else { "manque" }
                ),
                detail: format!(
                    "Réunion parents · {ready} élève{} sur {} prêt{}",
                    if ready > 1 { "s" } else { "" },
                    class.students.len(),
                    if ready > 1 { "s" } else { "" }
                ),
                action: "Joindre",
                target: Target::Meeting,
            });
        }
    }

    list.sort_by_key(|t| !t.urgent);
    list
}

#[cfg(test)]
mod tests;
