//! Règles du carnet de notes, sans interface : vérifier une saisie
//! d'évaluation, appliquer des notes, détailler une moyenne, calculer les
//! statistiques d'un onglet, enregistrer une appréciation.

use crate::dates::{self, Day};
use crate::model::{Appreciation, CellValue, Classroom, Grade, format_score, parse_cell};
use crate::stats::{parse_decimal, sample_stats, weighted_average_20};

/// La fiche d'une évaluation, telle qu'elle est tapée.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Form {
    pub(crate) title: String,
    pub(crate) date: String,
    pub(crate) coefficient: String,
    pub(crate) max: String,
    pub(crate) period: String,
}

/// Champ d'une fiche.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Field {
    Title,
    Date,
    Coefficient,
    Max,
    Period,
}

impl Field {
    const ALL: [Self; 5] = [
        Self::Title,
        Self::Date,
        Self::Coefficient,
        Self::Max,
        Self::Period,
    ];
}

impl Form {
    pub(crate) fn of(grade: &Grade) -> Self {
        Self {
            title: grade.title.clone(),
            date: grade.date.clone(),
            coefficient: format_score(grade.coefficient),
            max: format_score(grade.max),
            period: grade.period.clone(),
        }
    }

    /// Reporte un champ dans l'évaluation. `Err` : la saisie n'est pas
    /// valable, l'évaluation garde sa valeur ; le message dit quoi corriger.
    pub(crate) fn apply(&self, field: Field, grade: &mut Grade, today: Day) -> Result<(), String> {
        match field {
            Field::Title => {
                let title = self.title.trim();
                if title.is_empty() {
                    return Err("Donnez un nom à l’évaluation.".into());
                }
                grade.title = title.to_owned();
            }
            Field::Date => {
                grade.date = match self.date.trim() {
                    "" => String::new(),
                    text => dates::read(text, today).map(dates::write).ok_or(
                        "Date non reconnue : tapez par exemple 5/1, ou choisissez un jour.",
                    )?,
                };
            }
            Field::Coefficient => {
                grade.coefficient = parse_decimal(&self.coefficient)
                    .filter(|c| *c > 0.0)
                    .ok_or("Le coefficient est un nombre plus grand que 0 : 0,5, 1, 2…")?;
            }
            Field::Max => {
                let max = parse_decimal(&self.max)
                    .filter(|m| *m > 0.0)
                    .ok_or("La note maximale est un nombre plus grand que 0 : 10, 20…")?;
                // Une grille recalcule ses notes ; les autres doivent tenir.
                let best = grade.scores_by_student_id.values().flatten();
                let best = best.copied().fold(0.0, f32::max);
                if grade.rubric.is_none() && best > max {
                    return Err(format!(
                        "Un élève a déjà {} : la note maximale ne peut pas être plus basse.",
                        format_score(best)
                    ));
                }
                grade.max = max;
                grade.refresh_rubric_scores();
            }
            Field::Period => grade.period = self.period.clone(),
        }
        Ok(())
    }

    /// Reporte toute la fiche ; au premier champ refusé, s'arrête et le dit.
    pub(crate) fn apply_all(&self, grade: &mut Grade, today: Day) -> Result<(), String> {
        Field::ALL
            .iter()
            .try_for_each(|field| self.apply(*field, grade, today))
    }

    /// Nouvelle évaluation d'après la fiche, sans note.
    pub(crate) fn create(&self, today: Day) -> Result<Grade, String> {
        let mut grade = Grade::default();
        self.apply_all(&mut grade, today)?;
        Ok(grade)
    }
}

/// Une évaluation dans le détail d'une moyenne.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Share {
    pub(crate) title: String,
    /// « 6,5/10 », « 14 », « ABS » : ce qui est écrit dans la case.
    pub(crate) written: String,
    /// La note ramenée sur 20 ; `None` si elle ne compte pas.
    pub(crate) on_20: Option<f32>,
    pub(crate) coefficient: f32,
}

/// Le calcul d'une moyenne, montré à l'enseignant.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Breakdown {
    pub(crate) shares: Vec<Share>,
    /// Somme des notes sur 20, chacune multipliée par son coefficient.
    pub(crate) sum: f32,
    /// Somme des coefficients qui comptent.
    pub(crate) coefficients: f32,
    pub(crate) average: f32,
}

/// Une note telle qu'on la lit : « 15 », « 8/10 », « ABS ». `None` : rien.
pub(crate) fn written(grade: &Grade, student: u64) -> Option<String> {
    if let Some(mark) = grade.mark_for(student) {
        return Some(mark.label().to_owned());
    }
    let score = format_score(grade.score_for(student)?);
    Some(if grade.max == 20.0 {
        score
    } else {
        format!("{score}/{}", format_score(grade.max))
    })
}

/// Détail de la moyenne d'un élève dans ces évaluations ; les cases vides n'y
/// figurent pas. `None` s'il n'a aucune note.
pub(crate) fn breakdown<'a>(
    grades: impl IntoIterator<Item = &'a Grade>,
    student: u64,
) -> Option<Breakdown> {
    let mut shares = Vec::new();
    let mut entries = Vec::new();
    for grade in grades {
        let (score, mark) = (grade.score_for(student), grade.mark_for(student));
        if score.is_none() && mark.is_none() {
            continue;
        }
        entries.push((score, grade.max, grade.coefficient));
        let counts = grade.max > 0.0 && grade.coefficient > 0.0;
        shares.push(Share {
            title: grade.title.clone(),
            written: written(grade, student).unwrap_or_default(),
            on_20: score
                .filter(|_| counts)
                .map(|score| score / grade.max * 20.0),
            coefficient: grade.coefficient,
        });
    }
    let average = weighted_average_20(entries)?;
    let counted = || {
        shares
            .iter()
            .filter_map(|s| Some((s.on_20?, s.coefficient)))
    };
    Some(Breakdown {
        sum: counted()
            .map(|(score, coefficient)| score * coefficient)
            .sum(),
        coefficients: counted().map(|(_, coefficient)| coefficient).sum(),
        average,
        shares,
    })
}

/// Lit les cases saisies, élève par élève (note, « 7/10 », ABS, DISP, NR ou
/// vide). En cas d'erreur, rend l'élève dont la case est invalide.
pub(crate) fn parse_cells<'a>(
    inputs: impl IntoIterator<Item = (u64, &'a str)>,
    max: f32,
) -> Result<Vec<(u64, CellValue)>, u64> {
    inputs
        .into_iter()
        .map(|(id, text)| parse_cell(text, max).map(|cell| (id, cell)).ok_or(id))
        .collect()
}

/// Remplace les notes des élèves donnés ; ceux qui n'y sont pas gardent la leur.
pub(crate) fn apply_cells(grade: &mut Grade, cells: &[(u64, CellValue)]) {
    for (id, cell) in cells {
        grade.set_cell(*id, *cell);
    }
}

/// Statistiques d'un ensemble de notes, ramenées sur 20.
#[derive(Debug, PartialEq)]
pub(crate) struct Summary {
    pub(crate) count: usize,
    pub(crate) mean: f32,
    pub(crate) median: f32,
    pub(crate) stddev: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
    /// Effectifs par tranche de 4 points : 0–4, 4–8, …, 16–20 (20 compris).
    pub(crate) bins: [usize; 5],
}

/// Notes des élèves de la classe dans ces évaluations, sur 20. ABS et DISP
/// ne comptent pas ; NR compte 0.
pub(crate) fn summary<'a>(
    grades: impl IntoIterator<Item = &'a Grade>,
    students: &[u64],
) -> Option<Summary> {
    let values: Vec<f32> = grades
        .into_iter()
        .filter(|g| g.max > 0.0)
        .flat_map(|g| {
            students
                .iter()
                .filter_map(move |id| g.score_for(*id).map(|s| s / g.max * 20.0))
        })
        .collect();
    let (mean, median, stddev, min, max) = sample_stats(&values)?;
    let mut bins = [0; 5];
    for value in &values {
        bins[((value / 4.0).floor().max(0.0) as usize).min(4)] += 1;
    }
    Some(Summary {
        count: values.len(),
        mean,
        median,
        stddev,
        min,
        max,
        bins,
    })
}

/// Écrit (ou remplace) l'appréciation d'un élève pour une période.
pub(crate) fn set_appreciation(class: &mut Classroom, student_id: u64, period: &str, text: String) {
    match class
        .appreciations
        .iter_mut()
        .find(|a| a.student_id == student_id && a.period == period)
    {
        Some(existing) => existing.text = text,
        None => class.appreciations.push(Appreciation {
            legacy_student: 0,
            student_id,
            period: period.to_owned(),
            text,
        }),
    }
}

/// Rang d'une évaluation suivie (en cours de modification…) après la
/// suppression de l'évaluation `removed` : elle disparaît, ou recule d'un rang.
pub(crate) fn index_after_removal(index: usize, removed: usize) -> Option<usize> {
    match index.cmp(&removed) {
        std::cmp::Ordering::Less => Some(index),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(index - 1),
    }
}

/// Ordre des lignes du tableau de notes.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(crate) enum SheetSort {
    /// Ordre de la liste de classe.
    #[default]
    Class,
    Name,
    /// Moyenne décroissante.
    Average,
    /// Note décroissante dans cette évaluation (rang dans la classe).
    Column(usize),
}

/// Rangs des élèves dans l'ordre d'affichage. Les élèves sans note (ou
/// absents) finissent en bas ; à égalité, l'ordre de la liste est gardé.
/// `column` : notes de l'évaluation triée, si `sort` en désigne une.
pub(crate) fn sheet_order(
    sort: SheetSort,
    names: &[String],
    averages: &[Option<f32>],
    column: Option<&[Option<f32>]>,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    let descending = |values: &[Option<f32>], order: &mut Vec<usize>| {
        order.sort_by(|a, b| {
            values[*b]
                .unwrap_or(-1.0)
                .total_cmp(&values[*a].unwrap_or(-1.0))
        });
    };
    match (sort, column) {
        (SheetSort::Name, _) => order.sort_by_cached_key(|i| crate::library::normalize(&names[*i])),
        (SheetSort::Average, _) => descending(averages, &mut order),
        (SheetSort::Column(_), Some(scores)) => descending(scores, &mut order),
        _ => {}
    }
    order
}

/// Déplacement au clavier dans le tableau.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Move {
    Down,
    Up,
    Right,
    Left,
}

/// Case atteinte depuis `(colonne, ligne)`. Les colonnes `skip` (évaluations
/// à grille, qui se remplissent ailleurs) sont sautées de gauche à droite ;
/// `None` au bord du tableau.
pub(crate) fn next_cell(
    skip: &[bool],
    lines: usize,
    from: (usize, usize),
    direction: Move,
) -> Option<(usize, usize)> {
    let (mut col, mut line) = (from.0 as isize, from.1 as isize);
    loop {
        match direction {
            Move::Down => line += 1,
            Move::Up => line -= 1,
            Move::Right => col += 1,
            Move::Left => col -= 1,
        }
        if col < 0 || line < 0 || col >= skip.len() as isize || line >= lines as isize {
            return None;
        }
        if !skip[col as usize] {
            return Some((col as usize, line as usize));
        }
        if matches!(direction, Move::Down | Move::Up) {
            return None;
        }
    }
}

/// Moyenne simple ; `None` sans valeur.
pub(crate) fn mean(values: impl IntoIterator<Item = f32>) -> Option<f32> {
    let (sum, count) = values
        .into_iter()
        .fold((0.0, 0usize), |(s, c), v| (s + v, c + 1));
    (count > 0).then_some(sum / count as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mark;

    #[test]
    fn cases_lues_avec_mentions_et_erreur_par_eleve() {
        let cells = parse_cells(
            [(1, "12,5"), (2, "abs"), (3, ""), (4, "NR"), (5, "7/10")],
            20.0,
        )
        .unwrap();
        assert_eq!(
            cells,
            vec![
                (1, CellValue::Score(12.5)),
                (2, CellValue::Mark(Mark::Abs)),
                (3, CellValue::Empty),
                (4, CellValue::Mark(Mark::Nr)),
                (5, CellValue::Score(14.0)),
            ]
        );
        assert_eq!(parse_cells([(1, "12"), (7, "25"), (8, "x")], 20.0), Err(7));
    }

    #[test]
    fn appliquer_les_cases_garde_les_autres_eleves() {
        let mut grade = Grade {
            max: 20.0,
            ..Grade::default()
        };
        grade.set_cell(9, CellValue::Score(15.0));
        apply_cells(
            &mut grade,
            &[(1, CellValue::Mark(Mark::Abs)), (2, CellValue::Score(8.0))],
        );
        assert_eq!(grade.mark_for(1), Some(Mark::Abs));
        assert_eq!(grade.score_for(2), Some(8.0));
        assert_eq!(grade.score_for(9), Some(15.0));
        apply_cells(&mut grade, &[(1, CellValue::Empty)]);
        assert_eq!(grade.mark_for(1), None);
        assert_eq!(grade.cell_text(1), "");
    }

    #[test]
    fn statistiques_sur_20_sans_absents_ni_anciens_eleves() {
        let mut on_10 = Grade {
            max: 10.0,
            ..Grade::default()
        };
        on_10.set_cell(1, CellValue::Score(5.0)); // 10/20
        on_10.set_cell(2, CellValue::Mark(Mark::Abs)); // ne compte pas
        on_10.set_cell(3, CellValue::Mark(Mark::Nr)); // 0
        on_10.set_cell(99, CellValue::Score(10.0)); // plus dans la classe
        let mut on_20 = Grade {
            max: 20.0,
            ..Grade::default()
        };
        on_20.set_cell(1, CellValue::Score(20.0));
        let s = summary([&on_10, &on_20], &[1, 2, 3]).unwrap();
        assert_eq!(s.count, 3);
        assert_eq!(s.mean, 10.0);
        assert_eq!(s.median, 10.0);
        assert_eq!((s.min, s.max), (0.0, 20.0));
        assert_eq!(s.bins, [1, 0, 1, 0, 1]);
        assert_eq!(summary([&on_20], &[2]), None);
    }

    fn day(text: &str) -> Day {
        dates::read(text, 0).unwrap()
    }

    fn dictation() -> Grade {
        Grade {
            title: "Dictée".into(),
            max: 20.0,
            coefficient: 1.0,
            period: "Trimestre 1".into(),
            scores_by_student_id: [(1, Some(14.0)), (2, Some(8.0))].into(),
            ..Grade::default()
        }
    }

    #[test]
    fn fiche_appliquee_champ_par_champ() {
        let today = day("24/12/2026");
        let mut grade = dictation();
        let mut form = Form::of(&grade);
        assert_eq!((form.coefficient.as_str(), form.max.as_str()), ("1", "20"));

        form.date = "5/1".into();
        form.coefficient = "1,5".into();
        assert_eq!(form.apply(Field::Date, &mut grade, today), Ok(()));
        assert_eq!(form.apply(Field::Coefficient, &mut grade, today), Ok(()));
        assert_eq!(
            (grade.date.as_str(), grade.coefficient),
            ("05/01/2027", 1.5)
        );

        // Refusé : l'évaluation garde ses valeurs.
        for (coefficient, date, max, title) in [("0", "bientôt", "10", " "), ("x", "32/1", "0", "")]
        {
            form = Form {
                title: title.into(),
                date: date.into(),
                coefficient: coefficient.into(),
                max: max.into(),
                period: "Trimestre 1".into(),
            };
            for field in [Field::Title, Field::Date, Field::Coefficient, Field::Max] {
                assert!(form.apply(field, &mut grade, today).is_err(), "{field:?}");
            }
        }
        assert_eq!(grade.title, "Dictée");
        assert_eq!(
            (grade.date.as_str(), grade.coefficient, grade.max),
            ("05/01/2027", 1.5, 20.0)
        );

        // La date s'efface ; le barème baisse jusqu'à la meilleure note.
        form.date = "  ".into();
        form.max = "14".into();
        assert_eq!(form.apply(Field::Date, &mut grade, today), Ok(()));
        assert_eq!(form.apply(Field::Max, &mut grade, today), Ok(()));
        assert_eq!((grade.date.as_str(), grade.max), ("", 14.0));
    }

    #[test]
    fn evaluation_creee_depuis_la_fiche() {
        let today = day("24/12/2026");
        let mut form = Form {
            title: " Écriture ".into(),
            date: "24/12".into(),
            coefficient: "3".into(),
            max: "20".into(),
            period: "Trimestre 2".into(),
        };
        let grade = form.create(today).unwrap();
        assert_eq!(grade.title, "Écriture");
        assert_eq!(grade.date, "24/12/2026");
        assert_eq!((grade.coefficient, grade.max), (3.0, 20.0));
        assert_eq!(grade.period, "Trimestre 2");
        assert!(grade.scores_by_student_id.is_empty());
        form.title.clear();
        assert!(form.create(today).is_err());
    }

    #[test]
    fn le_coefficient_compte_dans_la_moyenne() {
        let mut writing = dictation();
        writing.title = "Écriture".into();
        writing.coefficient = 3.0;
        writing.scores_by_student_id = [(1, Some(10.0))].into();
        let mut grammar = dictation();
        grammar.max = 10.0;
        grammar.scores_by_student_id = [(1, Some(6.0))].into();
        let mut absent = dictation();
        absent.set_cell(1, CellValue::Mark(Mark::Abs));
        let mut late = dictation();
        late.set_cell(2, CellValue::Mark(Mark::Nr));
        let grades = [dictation(), grammar, writing, absent, late];

        // 14 × 1 + 12 × 1 (6 sur 10) + 10 × 3, divisé par 5 : l'absence ne
        // compte pas.
        let first = breakdown(&grades[..4], 1).unwrap();
        assert_eq!((first.sum, first.coefficients), (56.0, 5.0));
        assert!((first.average - 11.2).abs() < 1e-4);
        assert_eq!(first.shares.len(), 4);
        assert_eq!(first.shares[1].written, "6/10");
        assert_eq!(first.shares[1].on_20, Some(12.0));
        assert_eq!(
            (first.shares[3].written.as_str(), first.shares[3].on_20),
            ("ABS", None)
        );

        // Non rendu : compte 0. Les cases vides n'apparaissent pas.
        let second = breakdown(&grades, 2).unwrap();
        assert_eq!((second.sum, second.coefficients), (16.0, 3.0));
        assert_eq!(second.shares.last().unwrap().written, "NR");
        assert_eq!(second.shares.last().unwrap().on_20, Some(0.0));
        assert_eq!(second.shares.len(), 3);

        // Le même élève, coefficient ramené à 1 : la moyenne change.
        let mut lighter = grades[..4].to_vec();
        lighter[2].coefficient = 1.0;
        assert_eq!(breakdown(&lighter, 1).unwrap().average, 12.0);
        assert_eq!(breakdown(&grades, 99), None);
    }

    #[test]
    fn appreciation_creee_puis_remplacee() {
        let mut class = Classroom::default();
        set_appreciation(&mut class, 4, "Trimestre 1", "Bon début.".into());
        set_appreciation(&mut class, 4, "Trimestre 2", "Progrès.".into());
        set_appreciation(&mut class, 4, "Trimestre 1", "Très bon début.".into());
        assert_eq!(class.appreciations.len(), 2);
        assert_eq!(
            class.appreciation_for(4, "Trimestre 1").unwrap().text,
            "Très bon début."
        );
    }

    #[test]
    fn rang_apres_suppression() {
        assert_eq!(index_after_removal(1, 3), Some(1));
        assert_eq!(index_after_removal(3, 3), None);
        assert_eq!(index_after_removal(5, 3), Some(4));
    }

    #[test]
    fn ordre_du_tableau() {
        let names: Vec<String> = ["Zoé", "Élise", "adam"].map(String::from).to_vec();
        let averages = [Some(12.0), None, Some(15.0)];
        assert_eq!(
            sheet_order(SheetSort::Class, &names, &averages, None),
            [0, 1, 2]
        );
        assert_eq!(
            sheet_order(SheetSort::Name, &names, &averages, None),
            [2, 1, 0]
        );
        assert_eq!(
            sheet_order(SheetSort::Average, &names, &averages, None),
            [2, 0, 1]
        );
        let column = [None, Some(5.0), Some(5.0)];
        assert_eq!(
            sheet_order(SheetSort::Column(3), &names, &averages, Some(&column)),
            [1, 2, 0]
        );
        // Évaluation disparue : ordre de la liste.
        assert_eq!(
            sheet_order(SheetSort::Column(3), &names, &averages, None),
            [0, 1, 2]
        );
    }

    #[test]
    fn case_suivante_saute_les_grilles() {
        let skip = [false, true, false];
        assert_eq!(next_cell(&skip, 3, (0, 0), Move::Right), Some((2, 0)));
        assert_eq!(next_cell(&skip, 3, (2, 1), Move::Left), Some((0, 1)));
        assert_eq!(next_cell(&skip, 3, (0, 1), Move::Down), Some((0, 2)));
        assert_eq!(next_cell(&skip, 3, (0, 2), Move::Down), None);
        assert_eq!(next_cell(&skip, 3, (0, 0), Move::Up), None);
        assert_eq!(next_cell(&skip, 3, (2, 0), Move::Right), None);
        assert_eq!(next_cell(&[false, true], 3, (0, 0), Move::Right), None);
    }

    #[test]
    fn moyenne_simple() {
        assert_eq!(mean([10.0, 15.0]), Some(12.5));
        assert_eq!(mean([]), None);
    }
}
