use eframe::egui::Color32;

/// Couleur d'une case du carnet, à partir de la note ramenée sur 20 :
/// rouge sous 5, orange sous 10, vert clair sous 14, vert au-delà.
pub(crate) fn sheet_color(score20: f32) -> Color32 {
    if score20 < 5.0 {
        Color32::from_rgb(226, 62, 52)
    } else if score20 < 10.0 {
        Color32::from_rgb(242, 160, 58)
    } else if score20 < 14.0 {
        Color32::from_rgb(205, 228, 140)
    } else {
        Color32::from_rgb(112, 189, 88)
    }
}
pub(crate) fn sample_stats(values: &[f32]) -> Option<(f32, f32, f32, f32, f32)> {
    if values.is_empty() {
        return None;
    }
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = if sorted.len() % 2 == 0 {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    };
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32;
    Some((
        mean,
        median,
        variance.sqrt(),
        sorted[0],
        *sorted.last().unwrap(),
    ))
}

/// Lit un nombre décimal saisi en français (« 12,5 » ou « 12.5 »).
/// Refuse les valeurs non finies (`NaN`, `inf`), que `str::parse` accepte.
pub(crate) fn parse_decimal(text: &str) -> Option<f32> {
    text.trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
}

/// Valide une colonne de notes saisies. Une case vide signifie « pas de note ».
/// Renvoie le rang (0-based) de la première saisie invalide ou hors de `0..=max`.
pub(crate) fn parse_scores(inputs: &[String], max: f32) -> Result<Vec<Option<f32>>, usize> {
    inputs
        .iter()
        .enumerate()
        .map(|(index, input)| {
            if input.trim().is_empty() {
                return Ok(None);
            }
            match parse_decimal(input) {
                Some(score) if (0.0..=max).contains(&score) => Ok(Some(score)),
                _ => Err(index),
            }
        })
        .collect()
}

/// Moyenne sur 20 pondérée par les coefficients, à partir de triplets
/// `(note, barème, coefficient)`. Les notes absentes et les évaluations dont le
/// barème ou le coefficient n’est pas strictement positif sont ignorées.
pub(crate) fn weighted_average_20(
    entries: impl IntoIterator<Item = (Option<f32>, f32, f32)>,
) -> Option<f32> {
    let (sum, total) = entries.into_iter().fold(
        (0.0_f32, 0.0_f32),
        |(sum, total), (score, max, coefficient)| match score {
            Some(score) if max > 0.0 && coefficient > 0.0 => {
                (sum + score / max * 20.0 * coefficient, total + coefficient)
            }
            _ => (sum, total),
        },
    );
    (total > 0.0).then(|| sum / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_decimal_accepts_french_comma_and_rejects_non_finite() {
        assert_eq!(parse_decimal(" 12,5 "), Some(12.5));
        assert_eq!(parse_decimal("7.25"), Some(7.25));
        assert_eq!(parse_decimal("NaN"), None);
        assert_eq!(parse_decimal("inf"), None);
        assert_eq!(parse_decimal("1O"), None);
        assert_eq!(parse_decimal(""), None);
    }

    #[test]
    fn parse_scores_reports_first_invalid_row() {
        let inputs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_scores(&inputs(&["15", "", "0", "20"]), 20.0),
            Ok(vec![Some(15.0), None, Some(0.0), Some(20.0)])
        );
        assert_eq!(parse_scores(&inputs(&["12", "25"]), 20.0), Err(1));
        assert_eq!(parse_scores(&inputs(&["-1"]), 20.0), Err(0));
        assert_eq!(parse_scores(&inputs(&["10", "1O"]), 20.0), Err(1));
        assert_eq!(parse_scores(&inputs(&["NaN"]), 20.0), Err(0));
    }

    #[test]
    fn weighted_average_respects_coefficients_and_scales() {
        // 15/20 coef 1, 8/10 coef 2 (=16/20) → (15 + 32) / 3
        let average = weighted_average_20([(Some(15.0), 20.0, 1.0), (Some(8.0), 10.0, 2.0)]);
        assert!((average.unwrap() - 47.0 / 3.0).abs() < 1e-4);
    }

    #[test]
    fn weighted_average_ignores_missing_and_degenerate_entries() {
        assert_eq!(
            weighted_average_20([
                (Some(12.0), 20.0, 1.0),
                (None, 20.0, 3.0),
                (Some(5.0), 0.0, 1.0),
                (Some(2.0), 20.0, 0.0),
            ]),
            Some(12.0)
        );
        assert_eq!(weighted_average_20([(None, 20.0, 1.0)]), None);
        assert_eq!(weighted_average_20([]), None);
    }

    #[test]
    fn sample_stats_median_and_spread() {
        assert_eq!(sample_stats(&[]), None);
        let (mean, median, stddev, min, max) = sample_stats(&[4.0, 8.0, 10.0, 18.0]).unwrap();
        assert_eq!((mean, median, min, max), (10.0, 9.0, 4.0, 18.0));
        assert!((stddev - 26.0_f32.sqrt()).abs() < 1e-4);
        assert_eq!(sample_stats(&[3.0, 1.0, 2.0]).unwrap().1, 2.0);
    }

    #[test]
    fn sheet_colors_follow_four_bands() {
        assert_eq!(sheet_color(4.9), sheet_color(0.0));
        assert_eq!(sheet_color(5.0), sheet_color(9.99));
        assert_eq!(sheet_color(10.0), sheet_color(13.9));
        assert_eq!(sheet_color(14.0), sheet_color(20.0));
        assert_ne!(sheet_color(9.99), sheet_color(10.0));
    }
}
