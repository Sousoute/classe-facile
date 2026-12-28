//! Écran « Aujourd'hui » : ce qui attend une action dans la classe, calculé
//! à partir des données, sans rien enregistrer. Les plus pressés d'abord.

use crate::dates;
use crate::diagnostic::TaskKind;
use crate::model::{Classroom, Data, Student, StudentOrder};

/// Écran où se règle une tâche.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    /// La liste des élèves : la classe est encore vide.
    Students,
    /// Le carnet, sur l'évaluation de ce rang ; toute l'année s'il y en a
    /// plusieurs.
    Grades(Option<usize>),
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
    /// Libellé de l'action, à droite de la ligne.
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

/// « un livre », « trois livres », « 25 livres ».
fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        one.to_owned()
    } else {
        format!("{} {many}", spelled(n))
    }
}

/// En lettres jusqu'à dix, puis en chiffres.
fn spelled(n: usize) -> String {
    const WORDS: [&str; 9] = [
        "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix",
    ];
    match n {
        2..=10 => WORDS[n - 2].to_owned(),
        _ => n.to_string(),
    }
}

/// La phrase sous la date : « Trois choses attendent avec la 6e A. »
pub(crate) fn summary(class: &str, todos: usize) -> String {
    // « la 6e A », mais pas « la Groupe 2 » : seul un niveau prend l'article.
    let level = class.starts_with(|c: char| c.is_ascii_digit());
    let start = match todos {
        0 => "Rien n’attend".to_owned(),
        1 => "Une chose attend".to_owned(),
        n => format!(
            "{}{} choses attendent",
            spelled(n)[..1].to_uppercase(),
            &spelled(n)[1..]
        ),
    };
    if level {
        format!("{start} avec la {class}.")
    } else {
        format!("{start} pour {class}.")
    }
}

/// « trimestre 1 » au milieu d'une phrase ; une période nommée par
/// l'enseignant garde sa majuscule.
fn period_in_sentence(period: &str) -> String {
    period.replace("Trimestre ", "trimestre ")
}

fn name(student: &Student, order: StudentOrder) -> String {
    student.display_name(order)
}

/// Les évaluations dont des notes manquent. Celles du portail se remplissent
/// seules, celles qui sont prévues pour plus tard n'ont encore rien à noter ;
/// au-delà de deux, une seule ligne les rassemble.
fn unfinished_grades(class: &Classroom, today: &str) -> Vec<Todo> {
    let today = crate::library::parse_date(today).unwrap_or_else(dates::today);
    let later = |date: &str| dates::read(date, today).is_some_and(|day| day > today);
    let unfinished: Vec<_> = class
        .grades
        .iter()
        .enumerate()
        .filter(|(_, g)| g.quiz_id.is_none() && !later(&g.date))
        .map(|(index, grade)| {
            let without =
                |s: &&Student| grade.score_for(s.id).is_none() && grade.mark_for(s.id).is_none();
            let empty = class.students.iter().filter(without).count();
            (index, grade, empty)
        })
        .filter(|(_, _, empty)| *empty > 0)
        .collect();
    if unfinished.len() > 2 {
        let titles: Vec<String> = unfinished
            .iter()
            .map(|(_, g, _)| g.title.trim().to_owned())
            .collect();
        return vec![Todo {
            urgent: false,
            title: format!("Compléter {} évaluations", spelled(unfinished.len())),
            detail: names(&titles),
            action: "Compléter",
            target: Target::Grades(None),
        }];
    }
    unfinished
        .into_iter()
        .map(|(index, grade, empty)| {
            let period = period_in_sentence(&grade.period);
            let none = empty == class.students.len();
            let title = grade.title.trim();
            Todo {
                urgent: false,
                title: format!("{} « {title} »", if none { "Noter" } else { "Compléter" }),
                detail: match empty {
                    _ if none => format!("Aucune note, {period}"),
                    1 => format!("1 élève sans note, {period}"),
                    n => format!("{n} élèves sans note, {period}"),
                },
                action: if none { "Noter" } else { "Compléter" },
                target: Target::Grades(Some(index)),
            }
        })
        .collect()
}

/// Les tâches de la classe à la date `today` (AAAA-MM-JJ).
pub(crate) fn todos(data: &Data, class: &Classroom, today: &str) -> Vec<Todo> {
    let order = data.student_order;
    if class.students.is_empty() {
        return vec![Todo {
            urgent: false,
            title: "Ajouter les élèves".into(),
            detail: "Une liste collée suffit : un nom par ligne".into(),
            action: "Ajouter",
            target: Target::Students,
        }];
    }
    let mut list = Vec::new();

    // Livres en retard.
    let late: Vec<String> = data
        .library
        .loans
        .iter()
        .filter(|l| data.french && l.days_late(today) > 0)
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
            title: format!(
                "Réclamer {}",
                count(late.len(), "un livre en retard", "livres en retard")
            ),
            detail: names(&late),
            action: "Voir",
            target: Target::Library,
        });
    }

    // Productions d'écrit du diagnostic qui attendent la grille.
    if data.french && class.school_year() == Some(6) {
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
                    "Corriger {}",
                    count(
                        waiting.len(),
                        "une production d’écrit",
                        "productions d’écrit"
                    )
                ),
                detail: format!("Diagnostic de 6e : {}", names(&waiting)),
                action: "Corriger",
                target: Target::Diagnostic,
            });
        }
    }

    list.extend(unfinished_grades(class, today));

    // Fluence du trimestre en cours, si des textes sont prêts.
    if data.french && !data.fluency_texts.is_empty() {
        let period = crate::fluency::period_of(today);
        let missing: Vec<String> = class
            .students
            .iter()
            .filter(|s| crate::fluency::find(&s.fluency, period).is_none())
            .map(|s| name(s, order))
            .collect();
        if !missing.is_empty() {
            let none_yet = format!("Pas encore de fluence au {}", period_in_sentence(period));
            let (who, detail) = match missing.len() {
                n if n == class.students.len() => ("la classe".to_owned(), none_yet),
                1 | 2 => (missing.join(" et "), none_yet),
                n => (
                    count(n, "un élève", "élèves"),
                    format!("{none_yet} : {}", names(&missing)),
                ),
            };
            list.push(Todo {
                urgent: false,
                title: format!("Faire lire {who}"),
                detail,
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
                title: format!("Joindre {}", count(missing, "un bulletin", "bulletins")),
                detail: format!(
                    "Réunion parents, {} : {ready} élève{} prêt{} sur {}",
                    period_in_sentence(period),
                    if ready > 1 { "s" } else { "" },
                    if ready > 1 { "s" } else { "" },
                    class.students.len(),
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
