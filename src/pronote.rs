//! Passerelle vers Pronote par le presse-papiers : la colonne de notes d'une
//! évaluation, dans l'ordre des élèves de Pronote, prête à coller dans un devoir.
//!
//! Pronote n'offre pas d'accès direct aux enseignants ; en revanche son tableau
//! de notes accepte un collage depuis un tableur, une valeur par ligne. Les
//! mentions deviennent les codes que Pronote comprend à la saisie : A (absent),
//! D (dispensé), W (non rendu, compté 0).

use crate::model::{Classroom, Grade, Mark};

pub(crate) struct Line {
    pub(crate) last: String,
    pub(crate) first: String,
    /// Ce qui sera collé dans la case : note, code ou rien.
    pub(crate) value: String,
}

/// Les élèves de la classe dans l'ordre de Pronote (nom puis prénom,
/// alphabétique, sans tenir compte des accents ni des majuscules), avec la
/// valeur à coller. `scale` ramène les notes sur un autre barème.
pub(crate) fn column(class: &Classroom, grade: &Grade, scale: Option<f32>) -> Vec<Line> {
    let mut students: Vec<_> = class.students.iter().collect();
    students.sort_by_cached_key(|s| (fold(&s.last), fold(&s.first)));
    students
        .into_iter()
        .map(|s| Line {
            last: s.last.trim().to_owned(),
            first: s.first.trim().to_owned(),
            value: match grade.mark_for(s.id) {
                Some(Mark::Abs) => "A".into(),
                Some(Mark::Disp) => "D".into(),
                Some(Mark::Nr) => "W".into(),
                None => grade
                    .score_for(s.id)
                    .map(|score| number(rescale(score, grade.max, scale)))
                    .unwrap_or_default(),
            },
        })
        .collect()
}

/// Le texte du presse-papiers : une valeur par ligne, fins de ligne Windows
/// comme une colonne copiée depuis Excel.
pub(crate) fn clipboard(lines: &[Line]) -> String {
    lines.iter().map(|l| format!("{}\r\n", l.value)).collect()
}

fn rescale(score: f32, max: f32, scale: Option<f32>) -> f32 {
    match scale {
        Some(target) if max > 0.0 && (target - max).abs() > f32::EPSILON => score * target / max,
        _ => score,
    }
}

/// « 12,5 », « 14 », « 13,33 » : virgule française, deux décimales au plus.
fn number(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', ",")
}

/// Clé de tri : minuscules sans accents.
fn fold(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' | 'ý' => 'y',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CellValue, Student};

    fn class() -> Classroom {
        let mut class = Classroom {
            name: "5e B".into(),
            ..Default::default()
        };
        for (id, last, first) in [
            (1, "MARTIN", "Léa"),
            (2, "ÉMERY", "Hugo"),
            (3, "BERNARD", "Inès"),
            (4, "DUPONT", "Zoé"),
            (5, "BERNARD", "Adam"),
            (6, "DURAND", "Noah"),
        ] {
            class.students.push(Student {
                id,
                last: last.into(),
                first: first.into(),
                ..Default::default()
            });
        }
        class
    }

    fn grade() -> Grade {
        let mut grade = Grade {
            title: "Dictée".into(),
            max: 20.0,
            ..Default::default()
        };
        grade.set_cell(1, CellValue::Score(12.5));
        grade.set_cell(2, CellValue::Mark(Mark::Abs));
        grade.set_cell(3, CellValue::Score(14.0));
        grade.set_cell(4, CellValue::Mark(Mark::Disp));
        grade.set_cell(5, CellValue::Mark(Mark::Nr));
        grade
    }

    #[test]
    fn ordre_de_pronote_et_codes() {
        let lines = column(&class(), &grade(), None);
        let order: Vec<_> = lines
            .iter()
            .map(|l| format!("{} {}", l.last, l.first))
            .collect();
        // L'accent d'ÉMERY ne le renvoie pas en fin de liste.
        assert_eq!(
            order,
            [
                "BERNARD Adam",
                "BERNARD Inès",
                "DUPONT Zoé",
                "DURAND Noah",
                "ÉMERY Hugo",
                "MARTIN Léa"
            ]
        );
        assert_eq!(clipboard(&lines), "W\r\n14\r\nD\r\n\r\nA\r\n12,5\r\n");
    }

    #[test]
    fn changement_de_bareme() {
        let mut grade = grade();
        grade.max = 15.0;
        grade.set_cell(6, CellValue::Score(10.0));
        let lines = column(&class(), &grade, Some(20.0));
        let durand = lines.iter().find(|l| l.last == "DURAND").unwrap();
        assert_eq!(durand.value, "13,33");
        let bernard = lines.iter().find(|l| l.first == "Inès").unwrap();
        assert_eq!(bernard.value, "18,67");
        // Les codes ne changent pas avec le barème.
        assert_eq!(lines[0].value, "W");
    }

    #[test]
    fn nombres_a_la_francaise() {
        assert_eq!(number(14.0), "14");
        assert_eq!(number(12.5), "12,5");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(9.999), "10");
        assert_eq!(number(13.333_333), "13,33");
    }
}
