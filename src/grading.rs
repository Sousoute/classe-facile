//! Règles du carnet de notes, sans interface : vérifier une saisie
//! d'évaluation, appliquer des notes, calculer les statistiques d'un onglet,
//! enregistrer une appréciation.

use crate::model::{Appreciation, CellValue, Classroom, Grade, parse_cell};
use crate::stats::{parse_decimal, sample_stats};

/// En-tête d'une évaluation tel qu'il est saisi dans un formulaire.
pub(crate) struct Header<'a> {
    pub(crate) title: &'a str,
    pub(crate) max: &'a str,
    pub(crate) coefficient: &'a str,
}

#[derive(Debug, PartialEq)]
pub(crate) struct ValidHeader {
    pub(crate) title: String,
    pub(crate) max: f32,
    pub(crate) coefficient: f32,
}

/// Titre non vide, barème et coefficient strictement positifs.
pub(crate) fn check_header(header: &Header) -> Option<ValidHeader> {
    let title = header.title.trim().to_owned();
    let max = parse_decimal(header.max).filter(|m| *m > 0.0)?;
    let coefficient = parse_decimal(header.coefficient).filter(|c| *c > 0.0)?;
    (!title.is_empty()).then_some(ValidHeader {
        title,
        max,
        coefficient,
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
    (count > 0).then(|| sum / count as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mark;

    fn header<'a>(title: &'a str, max: &'a str, coefficient: &'a str) -> Header<'a> {
        Header {
            title,
            max,
            coefficient,
        }
    }

    #[test]
    fn en_tete_valide_ou_refuse() {
        assert_eq!(
            check_header(&header(" Dictée ", "10", "0,5")),
            Some(ValidHeader {
                title: "Dictée".into(),
                max: 10.0,
                coefficient: 0.5
            })
        );
        assert_eq!(check_header(&header("", "20", "1")), None);
        assert_eq!(check_header(&header("Dictée", "0", "1")), None);
        assert_eq!(check_header(&header("Dictée", "20", "-1")), None);
        assert_eq!(check_header(&header("Dictée", "vingt", "1")), None);
    }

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
