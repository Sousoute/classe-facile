//! Dates des évaluations, sans interface : lire ce que l'enseignant tape
//! (« 5/1 », « 05/01/2027 », « 5 janvier »), l'écrire, et découper un mois en
//! semaines pour le calendrier.

use crate::library::{civil_from_days, days_from_civil};

/// Un jour du calendrier, compté depuis le 1er janvier 1970.
pub(crate) type Day = i64;

pub(crate) const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

const SHORT_MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];

pub(crate) fn today() -> Day {
    crate::library::parse_date(&crate::library::today()).unwrap_or_default()
}

/// Le jour `(année, mois, jour)`, s'il existe (pas de 31 février).
pub(crate) fn day(y: i64, m: i64, d: i64) -> Option<Day> {
    let day = days_from_civil(y, m, d);
    (civil_from_days(day) == (y, m, d)).then_some(day)
}

pub(crate) fn year_month(day: Day) -> (i64, i64) {
    let (y, m, _) = civil_from_days(day);
    (y, m)
}

/// Année où commence l'année scolaire de ce jour (elle commence en août).
fn school_start(day: Day) -> i64 {
    let (y, m) = year_month(day);
    if m >= 8 { y } else { y - 1 }
}

/// Rang (1 à 12) d'un mois écrit en lettres, entier ou abrégé : « janvier »,
/// « janv », « jan ». Au moins trois lettres, et pas d'hésitation (« jui »).
fn month_number(word: &str) -> Option<i64> {
    let word = crate::library::normalize(word);
    let mut found = (1..)
        .zip(MONTHS)
        .filter(|(_, name)| crate::library::normalize(name).starts_with(&word));
    let (rank, _) = found.next()?;
    (word.len() >= 3 && found.next().is_none()).then_some(rank)
}

/// Lit une date tapée. Sans année, c'est celle de l'année scolaire de `today` :
/// en décembre, « 5/1 » est le 5 janvier qui vient.
pub(crate) fn read(text: &str, today: Day) -> Option<Day> {
    let parts: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    let parts: Vec<&str> = match parts.first().map(String::as_str) {
        Some("lundi" | "mardi" | "mercredi" | "jeudi" | "vendredi" | "samedi" | "dimanche") => {
            parts[1..].iter().map(String::as_str).collect()
        }
        _ => parts.iter().map(String::as_str).collect(),
    };
    let number = |p: &str| p.parse::<i64>().ok();
    // « 2027-01-05 », l'ordre des fichiers et des tableurs.
    if let [y, m, d] = parts[..]
        && y.len() == 4
        && let (Some(y), Some(m), Some(d)) = (number(y), number(m), number(d))
    {
        return day(y, m, d);
    }
    let (d, m, year) = match parts[..] {
        [d, m] => (d, m, None),
        [d, m, y] => (d, m, Some(number(y)?)),
        _ => return None,
    };
    let d = number(d.trim_end_matches("er"))?;
    let m = number(m).or_else(|| month_number(m))?;
    let y = match year {
        Some(y) if y < 100 => 2000 + y,
        Some(y) => y,
        None => school_start(today) + i64::from(m < 8),
    };
    ((1..=12).contains(&m) && (1990..=2199).contains(&y))
        .then(|| day(y, m, d))
        .flatten()
}

/// « 05/01/2027 » : la forme enregistrée, relue par toutes les versions.
pub(crate) fn write(day: Day) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{d:02}/{m:02}/{y}")
}

/// « 5 janv. », avec l'année si ce n'est pas l'année scolaire de `today`. Un
/// texte qui n'est pas une date est rendu tel quel.
pub(crate) fn short(text: &str, today: Day) -> String {
    let Some(day) = read(text, today) else {
        return text.trim().to_owned();
    };
    let (y, m, d) = civil_from_days(day);
    let d = if d == 1 {
        "1er".to_owned()
    } else {
        d.to_string()
    };
    let month = SHORT_MONTHS[(m - 1) as usize];
    if school_start(day) == school_start(today) {
        format!("{d} {month}")
    } else {
        format!("{d} {month} {y}")
    }
}

/// « janvier 2027 ».
pub(crate) fn month_title((y, m): (i64, i64)) -> String {
    format!("{} {y}", MONTHS[(m - 1) as usize])
}

/// Le mois à `delta` mois de celui-ci.
pub(crate) fn month_after((y, m): (i64, i64), delta: i64) -> (i64, i64) {
    let k = y * 12 + (m - 1) + delta;
    (k.div_euclid(12), k.rem_euclid(12) + 1)
}

/// Les semaines d'un mois, du lundi au dimanche ; `None` hors du mois.
pub(crate) fn weeks((y, m): (i64, i64)) -> Vec<[Option<Day>; 7]> {
    let first = days_from_civil(y, m, 1);
    let (next_y, next_m) = month_after((y, m), 1);
    let end = days_from_civil(next_y, next_m, 1);
    // Le 1er janvier 1970 était un jeudi : lundi vaut 0.
    let monday = first - (first + 3).rem_euclid(7);
    (monday..end)
        .step_by(7)
        .map(|week| {
            std::array::from_fn(|k| Some(week + k as i64).filter(|d| (first..end).contains(d)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i64, m: i64, d: i64) -> Day {
        day(y, m, d).unwrap()
    }

    #[test]
    fn dates_tapees_de_plusieurs_facons() {
        let today = at(2026, 12, 24);
        let january = Some(at(2027, 1, 5));
        for text in [
            "5/1",
            "05/01",
            " 5.1 ",
            "5 janvier",
            "5 janv.",
            "5 JANV",
            "mardi 5 janvier",
            "5/1/27",
            "05/01/2027",
            "5-1-2027",
            "2027-01-05",
        ] {
            assert_eq!(read(text, today), january, "« {text} »");
        }
        assert_eq!(read("1er sept.", today), Some(at(2026, 9, 1)));
        assert_eq!(read("3 août", today), Some(at(2026, 8, 3)));
        assert_eq!(read("14 fevrier", today), Some(at(2027, 2, 14)));
        assert_eq!(read("2 juin", today), Some(at(2027, 6, 2)));
        assert_eq!(read("2 juil", today), Some(at(2027, 7, 2)));
    }

    #[test]
    fn l_annee_manquante_est_celle_de_l_annee_scolaire() {
        // En mars, « 12/10 » est l'octobre passé et « 2/6 » le juin à venir.
        let march = at(2027, 3, 10);
        assert_eq!(read("12/10", march), Some(at(2026, 10, 12)));
        assert_eq!(read("2/6", march), Some(at(2027, 6, 2)));
    }

    #[test]
    fn textes_qui_ne_sont_pas_des_dates() {
        let today = at(2026, 12, 24);
        for text in [
            "", "31/2", "0/5", "12/13", "bientôt", "5 jui", "5", "1/2/3/4", "5/1/1200",
        ] {
            assert_eq!(read(text, today), None, "« {text} »");
        }
        assert_eq!(read("29/2/2027", today), None);
        assert_eq!(read("29/2/2028", today), Some(at(2028, 2, 29)));
    }

    #[test]
    fn ecriture_longue_et_courte() {
        let today = at(2026, 12, 24);
        assert_eq!(write(at(2027, 1, 5)), "05/01/2027");
        assert_eq!(read(&write(at(2027, 1, 5)), today), Some(at(2027, 1, 5)));
        assert_eq!(short("05/01/2027", today), "5 janv.");
        assert_eq!(short("01/10/2026", today), "1er oct.");
        assert_eq!(short("05/01/2026", today), "5 janv. 2026");
        assert_eq!(short(" semaine 3 ", today), "semaine 3");
        assert_eq!(short("", today), "");
    }

    #[test]
    fn semaines_du_calendrier() {
        // Janvier 2027 commence un vendredi et finit un dimanche.
        let january = weeks((2027, 1));
        assert_eq!(january.len(), 5);
        assert_eq!(january[0][3], None);
        assert_eq!(january[0][4], Some(at(2027, 1, 1)));
        assert_eq!(january[4][6], Some(at(2027, 1, 31)));
        // Février 2027 tient en quatre semaines pleines.
        let february = weeks((2027, 2));
        assert_eq!(february.len(), 4);
        assert!(february.iter().flatten().all(Option::is_some));
        assert_eq!(month_after((2026, 12), 1), (2027, 1));
        assert_eq!(month_after((2027, 1), -1), (2026, 12));
        assert_eq!(month_title((2027, 1)), "janvier 2027");
    }
}
