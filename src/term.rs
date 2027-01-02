//! Bilan d'un élève sur un trimestre ou sur l'année, d'après le carnet de
//! l'enseignant : ses notes dans l'ordre du temps, sa moyenne, son évolution.
//!
//! Chaque note est comparée à la moyenne de la classe sur la même évaluation :
//! une note qui baisse quand toute la classe baisse dit que le devoir était
//! difficile, pas que l'élève recule.
use crate::dates::{self, Day};
use crate::grading;
use crate::model::{Classroom, Grade};

/// Une évaluation, vue depuis un élève.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub(crate) title: String,
    /// « 29 sept. » ; vide si l'évaluation n'est pas datée.
    pub(crate) date: String,
    pub(crate) period: String,
    /// « 15 », « 8/10 », « ABS », « — ».
    pub(crate) written: String,
    /// Note sur 20 ; `None` : absent, dispensé ou pas de note.
    pub(crate) on_20: Option<f32>,
    /// Moyenne de la classe sur 20, s'il y a au moins deux notes.
    pub(crate) class: Option<f32>,
    pub(crate) coefficient: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Term {
    /// `None` : toute l'année.
    pub(crate) period: Option<String>,
    pub(crate) marks: Vec<Mark>,
    pub(crate) average: Option<f32>,
    pub(crate) class_average: Option<f32>,
    /// Écart de moyenne, et la période dont on part.
    pub(crate) change: Option<(String, f32)>,
    pub(crate) appreciation: String,
}

impl Term {
    pub(crate) fn title(&self) -> &str {
        self.period.as_deref().unwrap_or("Année")
    }

    /// Nombre d'évaluations où l'élève a une note.
    pub(crate) fn scored(&self) -> usize {
        self.marks.iter().filter(|m| m.on_20.is_some()).count()
    }

    /// Sa meilleure note ; la plus récente en cas d'égalité.
    pub(crate) fn best(&self) -> Option<&Mark> {
        self.marks
            .iter()
            .filter(|m| m.on_20.is_some())
            .max_by(|a, b| a.on_20.unwrap_or(0.0).total_cmp(&b.on_20.unwrap_or(0.0)))
    }
}

/// Quelqu'un a une note, et elle se ramène sur 20.
fn usable(class: &Classroom, grade: &Grade) -> bool {
    grade.max > 0.0
        && class
            .students
            .iter()
            .any(|s| grade.score_for(s.id).is_some())
}

/// Évaluations de la période, de la plus ancienne à la plus récente ; celles
/// sans date ferment la marche, dans l'ordre du carnet.
fn grades<'a>(class: &'a Classroom, period: Option<&str>, today: Day) -> Vec<&'a Grade> {
    let rank = |g: &Grade| class.periods.iter().position(|p| *p == g.period);
    let mut list: Vec<&Grade> = class
        .grades
        .iter()
        .filter(|g| period.is_none_or(|p| g.period == p) && usable(class, g))
        .collect();
    list.sort_by_key(|g| {
        let day = dates::read(&g.date, today);
        (rank(g).is_none(), rank(g), day.is_none(), day)
    });
    list
}

/// Périodes où quelqu'un a une note.
pub(crate) fn periods(class: &Classroom) -> Vec<&str> {
    class
        .periods
        .iter()
        .filter(|p| {
            class
                .grades
                .iter()
                .any(|g| g.period == **p && usable(class, g))
        })
        .map(String::as_str)
        .collect()
}

fn average(grades: &[&Grade], student: u64) -> Option<f32> {
    grading::breakdown(grades.iter().copied(), student).map(|b| b.average)
}

/// Le bilan d'un élève. `None` s'il n'a ni note ni mention sur la période.
pub(crate) fn of(
    class: &Classroom,
    student: u64,
    period: Option<&str>,
    today: Day,
) -> Option<Term> {
    let list = grades(class, period, today);
    if !list
        .iter()
        .any(|g| g.score_for(student).is_some() || g.mark_for(student).is_some())
    {
        return None;
    }
    let marks = list
        .iter()
        .map(|g| {
            let scores: Vec<f32> = class
                .students
                .iter()
                .filter_map(|s| g.score_for(s.id))
                .map(|score| score / g.max * 20.0)
                .collect();
            Mark {
                title: g.title.trim().to_owned(),
                date: dates::short(&g.date, today),
                period: g.period.clone(),
                written: grading::written(g, student).unwrap_or_else(|| "—".into()),
                on_20: g.score_for(student).map(|score| score / g.max * 20.0),
                class: grading::mean(scores.iter().copied()).filter(|_| scores.len() > 1),
                coefficient: g.coefficient,
            }
        })
        .collect();
    let of_period = |p: &str| average(&grades(class, Some(p), today), student);
    let change = match period {
        Some(p) => crate::podium::previous(class, p)
            .and_then(|before| Some((before.to_owned(), of_period(p)? - of_period(before)?))),
        None => {
            let known: Vec<(&str, f32)> = periods(class)
                .into_iter()
                .filter_map(|p| Some((p, of_period(p)?)))
                .collect();
            match known[..] {
                [(first, from), .., (_, to)] => Some((first.to_owned(), to - from)),
                _ => None,
            }
        }
    };
    Some(Term {
        period: period.map(str::to_owned),
        marks,
        average: average(&list, student),
        class_average: grading::mean(class.students.iter().filter_map(|s| average(&list, s.id))),
        change,
        appreciation: period
            .and_then(|p| class.appreciation_for(student, p))
            .map(|a| a.text.trim().to_owned())
            .unwrap_or_default(),
    })
}

/// « +1,25 », « −0,50 », « 0,00 ».
pub(crate) fn signed(delta: f32) -> String {
    let text = crate::podium::average_text(delta.abs());
    match text.as_str() {
        "0,00" => text,
        _ if delta > 0.0 => format!("+{text}"),
        _ => format!("−{text}"),
    }
}

/// Une étiquette sur combien, pour qu'elles ne se chevauchent pas.
pub(crate) fn every(count: usize, step: f32, label: f32) -> usize {
    if count == 0 || step <= 0.0 {
        return 1;
    }
    ((label / step).ceil() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Appreciation, CellValue, Student};

    fn today() -> Day {
        dates::day(2027, 1, 10).unwrap()
    }

    fn class() -> Classroom {
        let mut class = Classroom::new("6e A".into());
        class.periods = vec!["Trimestre 1".into(), "Trimestre 2".into()];
        class.students = (1..=3)
            .map(|id| Student {
                id,
                ..Default::default()
            })
            .collect();
        let mut add = |title: &str, date: &str, period: &str, max: f32, cells: &[CellValue]| {
            let mut grade = Grade {
                title: title.into(),
                date: date.into(),
                period: period.into(),
                max,
                coefficient: 1.0,
                ..Grade::default()
            };
            for (id, cell) in (1..).zip(cells) {
                grade.set_cell(id, *cell);
            }
            class.grades.push(grade);
        };
        use CellValue::{Empty, Mark as Said, Score};
        let (abs, nr) = (crate::model::Mark::Abs, crate::model::Mark::Nr);
        // Saisies dans le désordre.
        add(
            "Récit",
            "20/11/2026",
            "Trimestre 1",
            20.0,
            &[Score(15.0), Score(9.0), Empty],
        );
        add(
            "Dictée",
            "29/09/2026",
            "Trimestre 1",
            10.0,
            &[Score(6.0), Score(4.0), Empty],
        );
        add(
            "Exposé",
            "",
            "Trimestre 1",
            20.0,
            &[Said(abs), Score(10.0), Empty],
        );
        add(
            "À venir",
            "18/12/2026",
            "Trimestre 1",
            20.0,
            &[Empty, Empty, Empty],
        );
        add(
            "Lecture",
            "08/01/2027",
            "Trimestre 2",
            20.0,
            &[Score(16.0), Said(nr), Empty],
        );
        class.appreciations.push(Appreciation {
            student_id: 1,
            period: "Trimestre 1".into(),
            text: " En progrès. ".into(),
            ..Default::default()
        });
        class
    }

    #[test]
    fn les_notes_suivent_le_temps() {
        let term = of(&class(), 1, Some("Trimestre 1"), today()).unwrap();
        let seen: Vec<_> = term
            .marks
            .iter()
            .map(|m| (m.title.as_str(), m.written.as_str(), m.on_20, m.class))
            .collect();
        // L'évaluation que personne n'a passée n'y est pas ; sans date, à la fin.
        assert_eq!(
            seen,
            [
                ("Dictée", "6/10", Some(12.0), Some(10.0)),
                ("Récit", "15", Some(15.0), Some(12.0)),
                ("Exposé", "ABS", None, None),
            ]
        );
        assert_eq!(term.average, Some(13.5), "l'absence ne compte pas");
        assert_eq!(term.scored(), 2);
        assert_eq!(term.best().unwrap().title, "Récit");
        assert_eq!(term.appreciation, "En progrès.");
        assert_eq!(term.change, None, "rien avant le premier trimestre");
    }

    #[test]
    fn l_evolution_part_de_la_periode_d_avant() {
        let class = class();
        let term = of(&class, 1, Some("Trimestre 2"), today()).unwrap();
        assert_eq!(term.change, Some(("Trimestre 1".into(), 2.5)));
        let year = of(&class, 1, None, today()).unwrap();
        assert_eq!(year.title(), "Année");
        assert_eq!(year.marks.len(), 4);
        assert_eq!(year.marks[3].title, "Lecture");
        assert_eq!(year.change, Some(("Trimestre 1".into(), 2.5)));
        // Non rendu : un 0 qui compte et se voit.
        let other = of(&class, 2, Some("Trimestre 2"), today()).unwrap();
        assert_eq!(other.marks[0].written, "NR");
        assert_eq!(
            (other.marks[0].on_20, other.average),
            (Some(0.0), Some(0.0))
        );
    }

    #[test]
    fn sans_note_pas_de_bilan() {
        let class = class();
        assert_eq!(of(&class, 3, Some("Trimestre 1"), today()), None);
        assert_eq!(of(&class, 99, None, today()), None);
        assert_eq!(periods(&class), ["Trimestre 1", "Trimestre 2"]);
    }

    #[test]
    fn ecarts_et_etiquettes() {
        assert_eq!(signed(1.25), "+1,25");
        assert_eq!(signed(-0.5), "−0,50");
        assert_eq!(signed(-0.001), "0,00");
        assert_eq!(every(5, 100.0, 46.0), 1);
        assert_eq!(every(40, 15.0, 46.0), 4);
        assert_eq!(every(0, 0.0, 46.0), 1);
    }
}
