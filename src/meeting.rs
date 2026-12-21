//! Réunion parents-professeurs : règles de l'écran, sans affichage.
//!
//! Saisie d'un bulletin à la main, évolution d'une moyenne d'un trimestre à
//! l'autre, moyennes du carnet de notes de l'enseignant, résumé de la banque.

use crate::bank::Summary;
use crate::bulletin::{Bulletin, SubjectAverage};
use crate::model::{Classroom, format_score};
use crate::stats::{parse_decimal, weighted_average_20};

/// Matières proposées quand un bulletin n'en a aucune (PDF scanné).
const DEFAULT_SUBJECTS: [&str; 7] = [
    "Français",
    "Mathématiques",
    "Histoire-Géo-EMC",
    "Anglais",
    "SVT",
    "Physique-Chimie",
    "EPS",
];

/// Une matière dans la saisie : textes tels que tapés.
#[derive(Debug, PartialEq, Default, Clone)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) student: String,
    pub(crate) class: String,
    pub(crate) comment: String,
}

/// Saisie ou correction des moyennes et de la synthèse d'un bulletin.
pub(crate) struct Draft {
    pub(crate) student: u64,
    pub(crate) period: String,
    pub(crate) rows: Vec<Row>,
    pub(crate) general: String,
    pub(crate) class_general: String,
    pub(crate) summary: String,
    pub(crate) mention: String,
    pub(crate) attendance: String,
    pub(crate) error: String,
}

/// Ce qu'une saisie valide écrit dans le bulletin.
#[derive(Debug, PartialEq)]
pub(crate) struct Filled {
    subjects: Vec<SubjectAverage>,
    general: Option<f32>,
    class_general: Option<f32>,
    summary: String,
    mention: String,
    attendance: String,
}

fn text_of(value: Option<f32>) -> String {
    value.map(format_score).unwrap_or_default()
}

/// Vide : pas de moyenne ; sinon un nombre de 0 à 20.
fn parse_optional(text: &str) -> Result<Option<f32>, ()> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    match parse_decimal(text) {
        Some(v) if (0.0..=20.0).contains(&v) => Ok(Some(v)),
        _ => Err(()),
    }
}

impl Draft {
    /// Saisie pré-remplie avec ce qui a été lu dans le bulletin.
    pub(crate) fn new(student: u64, period: &str, bulletin: &Bulletin) -> Self {
        let mut rows: Vec<_> = bulletin
            .subjects
            .iter()
            .map(|s| Row {
                name: s.name.clone(),
                student: text_of(s.student),
                class: text_of(s.class),
                comment: s.comment.clone(),
            })
            .collect();
        if rows.is_empty() {
            rows = DEFAULT_SUBJECTS
                .iter()
                .map(|n| Row {
                    name: n.to_string(),
                    ..Row::default()
                })
                .collect();
        }
        Self {
            student,
            period: period.to_owned(),
            rows,
            general: text_of(bulletin.general),
            class_general: text_of(bulletin.class_general),
            summary: bulletin.summary.clone(),
            mention: bulletin.mention.clone(),
            attendance: bulletin.attendance.clone(),
            error: String::new(),
        }
    }

    /// Vérifie la saisie : les lignes sans matière sont ignorées, chaque
    /// moyenne est vide ou comprise entre 0 et 20.
    pub(crate) fn parse(&self) -> Result<Filled, String> {
        let mut subjects = Vec::new();
        for row in &self.rows {
            let name = row.name.trim();
            if name.is_empty() {
                continue;
            }
            match (parse_optional(&row.student), parse_optional(&row.class)) {
                (Ok(student), Ok(class)) => subjects.push(SubjectAverage {
                    name: name.to_owned(),
                    student,
                    class,
                    comment: row.comment.split_whitespace().collect::<Vec<_>>().join(" "),
                }),
                _ => return Err(format!("{name} : une moyenne de 0 à 20, ou vide.")),
            }
        }
        match (
            parse_optional(&self.general),
            parse_optional(&self.class_general),
        ) {
            (Ok(general), Ok(class_general)) => Ok(Filled {
                subjects,
                general,
                class_general,
                summary: self.summary.trim().to_owned(),
                mention: self.mention.trim().to_owned(),
                attendance: self.attendance.trim().to_owned(),
            }),
            _ => Err("Moyenne générale : un nombre de 0 à 20, ou vide.".into()),
        }
    }
}

impl Filled {
    /// Remplace moyennes et synthèse ; le PDF et son nom restent.
    pub(crate) fn apply_to(self, b: &mut Bulletin) {
        b.subjects = self.subjects;
        b.general = self.general;
        b.class_general = self.class_general;
        b.summary = self.summary;
        b.mention = self.mention;
        b.attendance = self.attendance;
    }
}

/// Nom court sur le graphique, où la place manque.
pub(crate) fn short_name(name: &str) -> &str {
    match name {
        "Mathématiques" => "Maths",
        "Histoire-Géo-EMC" => "Hist.-Géo",
        "Éducation musicale" => "Musique",
        "Arts plastiques" => "Arts plast.",
        "Physique-Chimie" => "Phys.-Chimie",
        "Sciences et technologie" => "Sciences",
        other => other,
    }
}

/// « Trimestre 2 » → « T2 ».
pub(crate) fn short_period(period: &str) -> String {
    period.replace("Trimestre ", "T")
}

/// Bulletin affiché : celui du trimestre demandé s'il est joint, sinon le
/// plus récent.
pub(crate) fn shown_bulletin<'a>(
    bulletins: &'a [Bulletin],
    wanted: Option<&str>,
) -> Option<&'a Bulletin> {
    wanted
        .and_then(|p| crate::bulletin::find(bulletins, p))
        .or_else(|| {
            crate::bulletin::PERIODS
                .iter()
                .rev()
                .find_map(|p| crate::bulletin::find(bulletins, p))
        })
}

/// Bulletins joints, dans l'ordre des trimestres, jusqu'à `until` compris :
/// l'évolution se lit jusqu'au trimestre affiché, pas au-delà.
pub(crate) fn bulletins_until<'a>(bulletins: &'a [Bulletin], until: &str) -> Vec<&'a Bulletin> {
    let last = crate::bulletin::PERIODS
        .iter()
        .position(|p| *p == until)
        .unwrap_or(crate::bulletin::PERIODS.len() - 1);
    crate::bulletin::PERIODS[..=last]
        .iter()
        .filter_map(|p| crate::bulletin::find(bulletins, p))
        .collect()
}

/// Moyenne de l'élève (ou de la classe) dans une matière du bulletin.
pub(crate) fn subject_value(b: &Bulletin, name: &str, class: bool) -> Option<f32> {
    b.subjects
        .iter()
        .find(|s| s.name == name)
        .and_then(|s| if class { s.class } else { s.student })
}

/// Sens d'une évolution, à un demi-point près.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Trend {
    Up,
    Down,
    Same,
    About,
}

impl Trend {
    pub(crate) fn arrow(self) -> &'static str {
        match self {
            Trend::Up => "▲",
            Trend::Down => "▼",
            Trend::Same => "=",
            Trend::About => "≈",
        }
    }
}

/// Écart entre la première et la dernière moyenne connues (au moins deux),
/// son sens et son texte : « ▲ +1,25 ».
pub(crate) fn evolution(values: &[Option<f32>]) -> Option<(Trend, String)> {
    let known: Vec<f32> = values.iter().flatten().copied().collect();
    let (first, last) = (known.first()?, known.last()?);
    if known.len() < 2 {
        return None;
    }
    let delta = last - first;
    let trend = if delta >= 0.5 {
        Trend::Up
    } else if delta <= -0.5 {
        Trend::Down
    } else if delta == 0.0 {
        Trend::Same
    } else {
        Trend::About
    };
    let sign = if delta > 0.0 { "+" } else { "" };
    Some((
        trend,
        format!("{} {sign}{}", trend.arrow(), format_score(delta)),
    ))
}

/// Une période du carnet de notes de l'enseignant.
#[derive(Debug, PartialEq)]
pub(crate) struct MyPeriod {
    pub(crate) period: String,
    pub(crate) own: Option<f32>,
    pub(crate) class: Option<f32>,
    pub(crate) count: usize,
}

/// Moyennes de l'élève et de la classe, période par période, dans le carnet
/// de notes (les périodes sans évaluation sont omises).
pub(crate) fn my_periods(class: &Classroom, student_id: u64) -> Vec<MyPeriod> {
    class
        .periods
        .iter()
        .filter_map(|period| {
            let grades: Vec<_> = class
                .grades
                .iter()
                .filter(|g| &g.period == period)
                .collect();
            if grades.is_empty() {
                return None;
            }
            let average = |id: u64| {
                weighted_average_20(
                    grades
                        .iter()
                        .map(|g| (g.score_for(id), g.max, g.coefficient)),
                )
            };
            let all: Vec<f32> = class
                .students
                .iter()
                .filter_map(|s| average(s.id))
                .collect();
            Some(MyPeriod {
                period: period.clone(),
                own: average(student_id),
                class: (!all.is_empty()).then(|| all.iter().sum::<f32>() / all.len() as f32),
                count: grades.len(),
            })
        })
        .collect()
}

/// « 7 € gagnés depuis le début · solde 1 € · 5 € de récompenses ».
pub(crate) fn bank_line(all: &Summary, balance: u32) -> String {
    let mut line = format!(
        "{} € gagnés depuis le début · solde {balance} €",
        all.gained
    );
    if all.spent > 0 {
        line.push_str(&format!(" · {} € de récompenses", all.spent));
    }
    if all.given > 0 {
        line.push_str(&format!(" · {} € donnés au coffre", all.given));
    }
    line
}

/// Rang voisin dans une liste qui boucle (le premier suit le dernier).
pub(crate) fn step(position: usize, len: usize, offset: isize) -> usize {
    (position as isize + offset).rem_euclid(len.max(1) as isize) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Grade, Student};

    fn bulletin() -> Bulletin {
        Bulletin {
            period: "Trimestre 1".into(),
            path: "t1.pdf".into(),
            name: "t1.pdf".into(),
            subjects: vec![SubjectAverage {
                name: "Français".into(),
                student: Some(14.5),
                class: None,
                comment: "Bon travail.".into(),
            }],
            general: Some(13.15),
            class_general: None,
            summary: "Bon trimestre".into(),
            mention: String::new(),
            attendance: String::new(),
        }
    }

    #[test]
    fn saisie_pre_remplie_et_matieres_par_defaut() {
        let draft = Draft::new(7, "Trimestre 1", &bulletin());
        assert_eq!(
            draft.rows,
            [Row {
                name: "Français".into(),
                student: "14,5".into(),
                class: String::new(),
                comment: "Bon travail.".into(),
            }]
        );
        assert_eq!(
            (draft.general.as_str(), draft.class_general.as_str()),
            ("13,15", "")
        );
        let empty = Draft::new(7, "Trimestre 2", &Bulletin::default());
        assert_eq!(empty.rows.len(), 7);
        assert_eq!(empty.rows[1].name, "Mathématiques");
    }

    #[test]
    fn saisie_verifiee_puis_appliquee() {
        let mut draft = Draft::new(7, "Trimestre 1", &bulletin());
        draft.rows[0].student = "16,5".into();
        draft.rows[0].comment = " Très bon\n trimestre. ".into();
        draft.rows.push(Row {
            name: "  ".into(),
            student: "n'importe".into(),
            ..Row::default()
        });
        draft.rows.push(Row {
            name: " SVT ".into(),
            class: "12.4".into(),
            ..Row::default()
        });
        draft.mention = " Compliments ".into();
        let mut b = bulletin();
        draft.parse().unwrap().apply_to(&mut b);
        assert_eq!(b.subjects.len(), 2, "la ligne sans matière est ignorée");
        assert_eq!(b.subjects[0].student, Some(16.5));
        assert_eq!(b.subjects[0].comment, "Très bon trimestre.");
        assert_eq!(
            (b.subjects[1].name.as_str(), b.subjects[1].class),
            ("SVT", Some(12.4))
        );
        assert_eq!(
            (b.mention.as_str(), b.path.as_str()),
            ("Compliments", "t1.pdf")
        );

        draft.rows[0].class = "21".into();
        assert_eq!(
            draft.parse().unwrap_err(),
            "Français : une moyenne de 0 à 20, ou vide."
        );
        draft.rows[0].class = String::new();
        draft.general = "abc".into();
        assert!(draft.parse().unwrap_err().starts_with("Moyenne générale"));
    }

    #[test]
    fn trimestre_affiche_et_evolution_jusqu_a_lui() {
        let of = |period: &str| Bulletin {
            period: period.into(),
            ..bulletin()
        };
        let all = vec![of("Trimestre 2"), of("Trimestre 1"), of("Trimestre 3")];
        assert_eq!(shown_bulletin(&all, None).unwrap().period, "Trimestre 3");
        assert_eq!(
            shown_bulletin(&all, Some("Trimestre 1")).unwrap().period,
            "Trimestre 1"
        );
        let partial = vec![of("Trimestre 1"), of("Trimestre 2")];
        // Le trimestre choisi chez l'élève précédent manque : le plus récent.
        assert_eq!(
            shown_bulletin(&partial, Some("Trimestre 3"))
                .unwrap()
                .period,
            "Trimestre 2"
        );
        assert!(shown_bulletin(&[], Some("Trimestre 1")).is_none());
        let periods = |until: &str| -> Vec<String> {
            bulletins_until(&all, until)
                .iter()
                .map(|b| b.period.clone())
                .collect()
        };
        assert_eq!(periods("Trimestre 2"), ["Trimestre 1", "Trimestre 2"]);
        assert_eq!(periods("Trimestre 3").len(), 3);
    }

    #[test]
    fn evolution_d_une_moyenne() {
        assert_eq!(
            evolution(&[Some(9.75), Some(11.0)]).unwrap(),
            (Trend::Up, "▲ +1,25".into())
        );
        assert_eq!(
            evolution(&[Some(16.25), None, Some(15.5)]).unwrap(),
            (Trend::Down, "▼ -0,75".into())
        );
        assert_eq!(
            evolution(&[Some(12.0), Some(12.0)]).unwrap(),
            (Trend::Same, "= 0".into())
        );
        assert_eq!(
            evolution(&[Some(13.15), Some(13.6)]).unwrap().0,
            Trend::About
        );
        assert_eq!(evolution(&[None, Some(12.0)]), None);
        assert_eq!(evolution(&[]), None);
    }

    #[test]
    fn mon_carnet_par_periode() {
        let mut class = Classroom::new("5e B".into());
        class.periods = vec!["Trimestre 1".into(), "Trimestre 2".into()];
        class.students = (1..=2)
            .map(|id| Student {
                id,
                ..Default::default()
            })
            .collect();
        let mut grade = Grade {
            period: "Trimestre 1".into(),
            max: 10.0,
            coefficient: 1.0,
            ..Grade::default()
        };
        grade.set_scores(&class.students, &[Some(8.0), Some(4.0)]);
        class.grades.push(grade);
        let mine = my_periods(&class, 1);
        assert_eq!(
            mine,
            [MyPeriod {
                period: "Trimestre 1".into(),
                own: Some(16.0),
                class: Some(12.0),
                count: 1,
            }]
        );
        assert_eq!(my_periods(&class, 99)[0].own, None);
    }

    #[test]
    fn banque_et_navigation() {
        let all = Summary {
            gained: 7,
            lost: 1,
            spent: 5,
            given: 0,
        };
        assert_eq!(
            bank_line(&all, 1),
            "7 € gagnés depuis le début · solde 1 € · 5 € de récompenses"
        );
        assert_eq!(
            (step(0, 28, -1), step(27, 28, 1), step(3, 28, 1)),
            (27, 0, 4)
        );
        assert_eq!(short_period("Trimestre 2"), "T2");
        assert_eq!(short_name("Arts plastiques"), "Arts plast.");
        assert_eq!(subject_value(&bulletin(), "Français", false), Some(14.5));
        assert_eq!(subject_value(&bulletin(), "Français", true), None);
    }
}
