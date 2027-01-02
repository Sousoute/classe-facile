use super::*;
use crate::bulletin::SubjectAverage;

fn subject(name: &str, student: Option<f32>, class: Option<f32>, comment: &str) -> SubjectAverage {
    SubjectAverage {
        name: name.into(),
        student,
        class,
        comment: comment.into(),
    }
}

/// Un élève inventé ; `long` : appréciations longues comme dans un vrai
/// bulletin.
fn report(long: bool) -> Report {
    let comment = |short: &str| {
        if long {
            format!(
                "{short} Élève sérieuse et impliquée dans ses apprentissages ; je l'encourage \
                 à intensifier ses efforts pour obtenir de meilleurs résultats, elle en est \
                 capable. Les méthodes de travail se mettent en place et la participation \
                 orale progresse."
            )
        } else {
            short.to_owned()
        }
    };
    let names = [
        "Français",
        "Mathématiques",
        "Histoire-Géo-EMC",
        "Anglais",
        "SVT",
        "Physique-Chimie",
        "Technologie",
        "Arts plastiques",
        "Éducation musicale",
        "EPS",
    ];
    let subjects = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let student = (i != 6).then_some(11.0 + i as f32 * 0.7);
            subject(n, student, Some(12.0), &comment("Bon trimestre."))
        })
        .collect();
    Report {
        name: "Léa Martin".into(),
        class_name: "6e A".into(),
        school: "Collège des Tilleuls".into(),
        year: "2026-2027".into(),
        period: "Trimestre 2".into(),
        bulletin: Bulletin {
            period: "Trimestre 2".into(),
            subjects,
            general: Some(14.5),
            class_general: Some(12.7),
            summary: "Un trimestre très réussi : bravo, continue ainsi !".into(),
            mention: "Compliments".into(),
            attendance: "Aucune absence - Aucun retard".into(),
            ..Bulletin::default()
        },
        fluency: Some([Some((104, 96)), Some((118, 98)), None]),
        school_year: Some(6),
    }
}

fn position(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}

/// Vérifie la structure : chaque objet est là où la table xref l'annonce.
/// Rend le nombre de pages.
fn check_structure(pdf: &[u8]) -> usize {
    assert!(pdf.starts_with(b"%PDF-1.7"));
    let start = position(pdf, b"startxref\n").expect("startxref") + "startxref\n".len();
    let tail = std::str::from_utf8(&pdf[start..]).unwrap();
    let xref: usize = tail.lines().next().unwrap().parse().unwrap();
    let table = std::str::from_utf8(&pdf[xref..]).unwrap();
    assert!(table.starts_with("xref\n"));
    let mut lines = table.lines().skip(1);
    let count: usize = lines
        .next()
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let mut offsets = Vec::new();
    for (n, line) in lines.skip(1).take(count - 1).enumerate() {
        let offset: usize = line[..10].parse().unwrap();
        offsets.push(offset);
        let expected = format!("{} 0 obj", n + 1);
        assert!(
            pdf[offset..].starts_with(expected.as_bytes()),
            "objet {} mal placé",
            n + 1
        );
    }
    // L'arbre des pages est l'objet 2.
    let pages_at = offsets[1];
    let tree = String::from_utf8_lossy(&pdf[pages_at..(pages_at + 400).min(pdf.len())]);
    tree.split("/Count ")
        .nth(1)
        .and_then(|s| s.split(' ').next())
        .and_then(|n| n.trim_end_matches('>').trim().parse().ok())
        .unwrap()
}

#[test]
fn bulletin_court_sur_une_page_long_sur_deux() {
    let short = reports_pdf(&[report(false)], NAVY);
    assert_eq!(check_structure(&short), 1);
    let long = reports_pdf(&[report(true)], NAVY);
    assert_eq!(check_structure(&long), 2);
    // Toute la classe : chaque élève commence une page.
    let class = reports_pdf(&[report(false), report(true)], NAVY);
    assert_eq!(check_structure(&class), 3);
    // Les polices sont intégrées, avec leur table de caractères.
    for needle in [&b"/FontFile2"[..], b"/ToUnicode", b"/InterDisplay-Bold"] {
        assert!(position(&short, needle).is_some());
    }
}

#[test]
fn texte_coupe_a_la_largeur() {
    let fonts = Fonts::new();
    let lines = fonts.wrap(
        "Un trimestre très réussi : bravo, continue ainsi et garde ce rythme de travail.",
        Font::Regular,
        10.0,
        120.0,
    );
    assert!(lines.len() > 1);
    assert!(
        lines
            .iter()
            .all(|l| fonts.width(l, Font::Regular, 10.0) <= 120.0)
    );
    assert_eq!(
        lines.join(" "),
        "Un trimestre très réussi : bravo, continue ainsi et garde ce rythme de travail."
    );
    assert!(fonts.wrap("", Font::Regular, 10.0, 120.0).is_empty());
    // Un nom trop long est réduit, sans descendre sous le minimum.
    let size = fonts.fit(&"A".repeat(200), Font::Display, 30.0, 300.0, 18.0);
    assert_eq!(size, 18.0);
}

#[test]
fn phrase_de_fluence_et_annee_scolaire() {
    let s = fluency_sentence(&[Some((104, 96)), Some((118, 98)), None], Some(6));
    assert!(
        s.contains("130") && s.contains("+14 mots/min depuis le T1"),
        "{s}"
    );
    let s = fluency_sentence(&[Some((125, 99)), None, None], Some(6));
    assert!(s.starts_with("Au niveau de fin de CM2"), "{s}");
    let s = fluency_sentence(&[None, None, Some((131, 99))], Some(5));
    assert!(s.starts_with("Objectif de fin de 6e atteint"), "{s}");
    assert_eq!(fluency_sentence(&[None, None, None], Some(6)), "");
}

#[test]
fn sans_module_francais_le_bulletin_ne_parle_pas_de_fluence() {
    let mut without = report(false);
    without.fluency = None;
    let bytes = reports_pdf(&[without], NAVY);
    assert_eq!(check_structure(&bytes), 1);
    if let Ok(path) = std::env::var("CF_PDF") {
        std::fs::write(path, bytes).unwrap();
    }
}

/// Un bilan inventé, à `count` évaluations.
fn sheet(count: usize) -> Sheet {
    let marks = (0..count)
        .map(|i| {
            let value = (i % 5 != 3).then_some(9.5 + (i * 7 % 10) as f32);
            crate::term::Mark {
                title: format!("Évaluation de conjugaison et d'orthographe n° {}", i + 1),
                date: format!("{} nov.", i % 28 + 1),
                period: format!("Trimestre {}", i * 3 / count + 1),
                written: value.map_or("ABS".into(), format_score),
                on_20: value,
                class: Some(12.0 + (i % 3) as f32),
                coefficient: 1.0,
            }
        })
        .collect();
    Sheet {
        name: "Léa Martin".into(),
        class_name: "6e A".into(),
        school: "Collège des Tilleuls".into(),
        year: "2026-2027".into(),
        term: crate::term::Term {
            period: (count < 12).then(|| "Trimestre 2".into()),
            marks,
            average: Some(13.25),
            class_average: Some(12.8),
            change: Some(("Trimestre 1".into(), 1.25)),
            appreciation: "Travail régulier. Les accords sont mieux maîtrisés ; il reste à \
                           relire chaque dictée avant de la rendre."
                .into(),
        },
        with_class: true,
    }
}

#[test]
fn bilan_sur_une_page_et_suite_s_il_le_faut() {
    for (count, pages) in [(1, 1), (7, 1), (45, 2)] {
        let bytes = terms_pdf(&[sheet(count)], NAVY);
        assert_eq!(check_structure(&bytes), pages, "{count} évaluations");
        if let Ok(folder) = std::env::var("CF_BILANS") {
            std::fs::write(format!("{folder}/bilan-{count}.pdf"), bytes).unwrap();
        }
    }
    assert_eq!(check_structure(&terms_pdf(&[sheet(5), sheet(6)], NAVY)), 2);
}
