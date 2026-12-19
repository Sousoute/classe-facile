//! Bulletins trimestriels joints en PDF : lecture des moyennes par matière
//! (élève et classe) pour les réunions parents-professeurs.
//!
//! La lecture est volontairement prudente : on cherche les noms de matières
//! connus du collège, puis les deux premières moyennes qui les suivent
//! (« 14,50 » élève, « 11,82 » classe). L'enseignant vérifie et corrige
//! toujours le résultat : un bulletin scanné (image) ne contient pas de texte.

use serde::{Deserialize, Serialize};

pub(crate) const PERIODS: [&str; 3] = ["Trimestre 1", "Trimestre 2", "Trimestre 3"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct Bulletin {
    /// « Trimestre 1 », « Trimestre 2 » ou « Trimestre 3 ».
    pub(crate) period: String,
    /// Copie du PDF gardée par l'application.
    pub(crate) path: String,
    /// Nom du fichier d'origine.
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) subjects: Vec<SubjectAverage>,
    #[serde(default)]
    pub(crate) general: Option<f32>,
    #[serde(default)]
    pub(crate) class_general: Option<f32>,
    /// Synthèse du trimestre : appréciation globale du conseil de classe.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) summary: String,
    /// « Compliments », « Encouragements », « Félicitations »…
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) mention: String,
    /// « Aucune absence - Aucun retard », « 4 demi-journées d'absence… ».
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) attendance: String,
}

impl Bulletin {
    pub(crate) fn has_synthesis(&self) -> bool {
        !(self.summary.is_empty() && self.mention.is_empty() && self.attendance.is_empty())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct SubjectAverage {
    pub(crate) name: String,
    /// `None` : absent, non noté, dispensé.
    pub(crate) student: Option<f32>,
    pub(crate) class: Option<f32>,
    /// Appréciation du professeur de la matière.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) comment: String,
}

#[derive(Debug, PartialEq, Default)]
pub(crate) struct Parsed {
    pub(crate) subjects: Vec<SubjectAverage>,
    pub(crate) general: Option<f32>,
    pub(crate) class_general: Option<f32>,
    pub(crate) summary: String,
    pub(crate) mention: String,
    pub(crate) attendance: String,
}

/// Matières du collège : nom affiché, puis formes reconnues (lettres seules,
/// majuscules, sans accents). Les plus longues d'abord.
const SUBJECTS: &[(&str, &[&str])] = &[
    ("Français", &["FRANCAIS"]),
    ("Mathématiques", &["MATHEMATIQUES", "MATHS"]),
    (
        "Histoire-Géo-EMC",
        &["HISTOIREGEOGRAPHIE", "HISTOIREGEO", "HISTGEO", "HISTOIRE"],
    ),
    ("Anglais", &["ANGLAIS"]),
    ("Espagnol", &["ESPAGNOL"]),
    ("Allemand", &["ALLEMAND"]),
    ("Italien", &["ITALIEN"]),
    ("Portugais", &["PORTUGAIS"]),
    ("Arabe", &["ARABE"]),
    ("Chinois", &["CHINOIS"]),
    (
        "Latin",
        &["LATIN", "LANGUESETCULTURESDELANTIQUITE", "LCALATIN"],
    ),
    ("Grec", &["GREC"]),
    (
        "Sciences et technologie",
        &["SCIENCESETTECHNOLOGIE", "SCIENCESTECHNOLOGIE"],
    ),
    (
        "Physique-Chimie",
        &["PHYSIQUECHIMIE", "SCIENCESPHYSIQUES", "PHYSIQUE"],
    ),
    (
        "SVT",
        &[
            "SCIENCESDELAVIEETDELATERRE",
            "SCIENCESVIEETTERRE",
            "SCIENCESVIE",
            "SVT",
        ],
    ),
    ("Technologie", &["TECHNOLOGIE"]),
    ("Arts plastiques", &["ARTSPLASTIQUES"]),
    ("Éducation musicale", &["EDUCATIONMUSICALE", "MUSIQUE"]),
    (
        "EPS",
        &[
            "EDUCATIONPHYSIQUEETSPORTIVE",
            "EDUCATIONPHYSIQUE",
            "EDPHYSIQUEETSPORT",
            "EDPHYSIQUESPORT",
            "EDUCPHYSIQUE",
            "EDPHYSIQUE",
            "EPS",
        ],
    ),
];

/// Formes courtes : acceptées seulement comme mot entier.
const SHORT: usize = 4;

fn fold(c: char) -> Option<char> {
    let c = match c {
        'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'A',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'î' | 'ï' | 'Î' | 'Ï' => 'I',
        'ô' | 'ö' | 'Ô' | 'Ö' => 'O',
        'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' | 'Ç' => 'C',
        'œ' | 'Œ' => 'O',
        c if c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
        _ => return None,
    };
    Some(c)
}

/// Une moyenne : « 14,50 », « 9.75 », « 8,5 » entre 0 et 20.
fn average(token: &str) -> Option<f32> {
    let token = token.trim_matches(|c: char| !c.is_ascii_digit());
    let (int, dec) = token.split_once([',', '.'])?;
    if int.is_empty() || int.len() > 2 || dec.is_empty() || dec.len() > 2 {
        return None;
    }
    if !int.chars().chain(dec.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let value: f32 = format!("{int}.{dec}").parse().ok()?;
    (0.0..=20.0).contains(&value).then_some(value)
}

/// « Abs », « N.Not », « Disp », « NN » : une case sans moyenne.
fn missing(token: &str) -> bool {
    let letters = token.chars().filter_map(fold).collect::<String>();
    matches!(
        letters.as_str(),
        "ABS" | "NNOT" | "NN" | "NNOTE" | "DISP" | "NE" | "NR" | "NC"
    ) && token.chars().any(|c| c.is_alphabetic())
}

/// Lit les moyennes dans le texte d'un bulletin.
pub(crate) fn parse_text(text: &str) -> Parsed {
    let tokens = text.split_whitespace().collect::<Vec<_>>();
    // Les lettres de tous les mots mis bout à bout, et où commence chaque mot.
    let mut letters = String::new();
    let mut starts = Vec::with_capacity(tokens.len());
    for token in &tokens {
        starts.push(letters.len());
        letters.extend(token.chars().filter_map(fold));
    }
    let token_at = |offset: usize| match starts.binary_search(&offset) {
        Ok(mut i) => {
            // Des mots sans lettres partagent le même début : le premier qui en a.
            while i + 1 < starts.len() && starts[i + 1] == offset {
                i += 1;
            }
            i
        }
        Err(i) => i - 1,
    };

    // Toutes les mentions de matières, en début de mot.
    struct Hit {
        token: usize,
        /// Dernier mot de l'intitulé (il peut tenir sur plusieurs mots).
        last: usize,
        subject: usize,
        upper: bool,
    }
    let mut hits: Vec<Hit> = Vec::new();
    let mut next_free = 0;
    for (t, &start) in starts.iter().enumerate() {
        if start < next_free || tokens[t].chars().filter_map(fold).next().is_none() {
            continue;
        }
        let rest = &letters[start..];
        let found = SUBJECTS
            .iter()
            .enumerate()
            .flat_map(|(s, (_, forms))| forms.iter().map(move |f| (s, *f)))
            .filter(|(_, form)| rest.starts_with(form))
            .filter(|(_, form)| {
                // Une forme courte doit être un mot entier (« EPS », pas « EPSILON »).
                form.len() > SHORT || tokens[t].chars().filter_map(fold).count() == form.len()
            })
            .max_by_key(|(_, form)| form.len());
        if let Some((subject, form)) = found {
            let last = token_at(start + form.len() - 1);
            let upper = tokens[t..=last]
                .iter()
                .flat_map(|w| w.chars())
                .filter(|c| c.is_alphabetic())
                .all(|c| !c.is_lowercase());
            hits.push(Hit {
                token: t,
                last,
                subject,
                upper,
            });
            next_free = start + form.len();
        }
    }
    // Les intitulés de matières sont en capitales ; les appréciations, non.
    if hits.iter().filter(|h| h.upper).count() >= 3 {
        hits.retain(|h| h.upper);
    }

    // « Moyenne générale », « Moyennes générales », « Moy. générale » : la fin
    // du tableau des matières. Sans ce repère, une matière sans note
    // prendrait les moyennes générales qui la suivent.
    let general_at = (0..tokens.len()).find(|&t| {
        let rest = &letters[starts[t]..];
        ["MOYENNEGENERALE", "MOYENNESGENERALE", "MOYGENERALE"]
            .iter()
            .any(|form| rest.starts_with(form))
    });

    let mut parsed = Parsed::default();
    let mut seen = Vec::new();
    for (h, hit) in hits.iter().enumerate() {
        let end = hits
            .get(h + 1)
            .map(|next| next.token)
            .unwrap_or(tokens.len())
            .min(
                general_at
                    .filter(|&g| g > hit.token)
                    .unwrap_or(tokens.len()),
            );
        let values = tokens[hit.token + 1..end]
            .iter()
            .filter_map(|token| {
                if let Some(value) = average(token) {
                    Some(Some(value))
                } else if missing(token) {
                    Some(None)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let comment = subject_comment(text, &tokens, hit.last + 1, end);
        // Une mention sans moyenne ni appréciation derrière : un intitulé de
        // colonne, un mot d'une appréciation… On l'ignore, comme un doublon.
        // Une matière en capitales suivie d'une appréciation reste (matière
        // non notée).
        let kept = !values.is_empty() || (hit.upper && !comment.is_empty());
        if !kept || seen.contains(&hit.subject) {
            continue;
        }
        seen.push(hit.subject);
        parsed.subjects.push(SubjectAverage {
            name: SUBJECTS[hit.subject].0.to_owned(),
            student: values.first().copied().flatten(),
            class: values.get(1).copied().flatten(),
            comment,
        });
    }
    if let Some(g) = general_at {
        let values = tokens[g + 1..]
            .iter()
            .take(12)
            .filter_map(|t| average(t))
            .collect::<Vec<_>>();
        parsed.general = values.first().copied();
        parsed.class_general = values.get(1).copied();
    }
    let synthesis = read_synthesis(text);
    parsed.summary = synthesis.summary;
    parsed.mention = synthesis.mention;
    parsed.attendance = synthesis.attendance;
    parsed
}

/// « M. », « Mme », « Mlle »… devant le nom d'un professeur.
fn civility(token: &str) -> bool {
    matches!(
        token.trim_end_matches([',', '.']),
        "M" | "Mme" | "Mlle" | "MM" | "Mmes" | "Mr" | "Dr"
    )
}

/// Plus longue appréciation gardée : au-delà, la lecture s'est égarée.
const MAX_COMMENT: usize = 1200;

/// Appréciation d'une matière, entre ses mots `from` et `end` (exclu).
///
/// Dans un bulletin Pronote, le bloc d'une matière enchaîne : la fin de son
/// intitulé (« LV1 », « TERRE »), le ou les professeurs, les moyennes (élève,
/// classe, parfois min et max), puis, quand l'établissement les publie, les
/// éléments du programme (une ligne par élément, commençant par « - ») et
/// enfin l'appréciation, qui commence par une ligne en retrait.
fn subject_comment(text: &str, tokens: &[&str], from: usize, end: usize) -> String {
    let offset = |t: &str| t.as_ptr() as usize - text.as_ptr() as usize;
    let mut i = from;
    // Fin d'intitulé et professeurs : des mots sans minuscule, des civilités.
    while i < end {
        let t = tokens[i];
        if average(t).is_some() || missing(t) {
            break;
        }
        let letters = t.chars().any(char::is_alphabetic);
        let lower = t.chars().any(char::is_lowercase);
        if civility(t) || (letters && !lower) || matches!(t, "&" | ",") {
            i += 1;
        } else {
            break;
        }
    }
    while i < end && (average(tokens[i]).is_some() || missing(tokens[i])) {
        i += 1;
    }
    if i >= end {
        return String::new();
    }
    let last = tokens[end - 1];
    let rest = &text[offset(tokens[i])..offset(last) + last.len()];
    let comment = if rest.starts_with('-') {
        // Éléments du programme : l'appréciation commence à la première
        // ligne en retrait qui n'est pas un élément. Les éléments sur
        // plusieurs lignes continuent sans retrait.
        let mut at = None;
        let mut position = 0;
        for line in rest.split_inclusive('\n') {
            if position > 0
                && line.starts_with([' ', '\t'])
                && !line.trim().is_empty()
                && !line.trim_start().starts_with('-')
            {
                at = Some(position);
                break;
            }
            position += line.len();
        }
        at.map_or("", |p| &rest[p..])
    } else {
        rest
    };
    let comment = clean(comment);
    if comment.len() > MAX_COMMENT {
        return String::new();
    }
    comment
}

/// Le texte réduit à ses lettres (majuscules sans accents), avec, pour chaque
/// lettre, sa position dans le texte d'origine et si elle commence un mot.
struct Folded {
    letters: String,
    at: Vec<(usize, usize, bool)>,
}

impl Folded {
    fn new(text: &str) -> Self {
        let mut letters = String::new();
        let mut at = Vec::new();
        let mut previous_alpha = false;
        for (i, c) in text.char_indices() {
            if let Some(f) = fold(c) {
                letters.push(f);
                at.push((i, i + c.len_utf8(), !previous_alpha));
            }
            previous_alpha = c.is_alphanumeric();
        }
        Self { letters, at }
    }

    /// Première occurrence, en début de mot, d'une des formes, après l'octet
    /// `from` du texte : (début, fin) dans le texte d'origine.
    fn find(&self, forms: &[&str], from: usize) -> Option<(usize, usize)> {
        let first = self.at.partition_point(|&(start, _, _)| start < from);
        (first..self.at.len())
            .filter(|&i| self.at[i].2)
            .find_map(|i| {
                let form = forms
                    .iter()
                    .find(|form| self.letters[i..].starts_with(**form))?;
                Some((self.at[i].0, self.at[i + form.len() - 1].1))
            })
    }
}

/// Espaces et retours à la ligne réduits, deux-points de tête retirés.
fn clean(text: &str) -> String {
    text.trim_start_matches(|c: char| c == ':' || c.is_whitespace())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const SUMMARY_TITLES: &[&str] = &[
    "APPRECIATIONGLOBALE",
    "APPRECIATIONGENERALE",
    "APPRECIATIONDUCONSEILDECLASSE",
    "AVISDUCONSEILDECLASSE",
    "SYNTHESE",
];
const MENTION_TITLES: &[&str] = &["MENTIONS", "MENTION"];
/// Ce qui suit la synthèse au bas du bulletin.
const FOOTER: &[&str] = &[
    "LECHEFDETABLISSEMENT",
    "LACHEFFEDETABLISSEMENT",
    "LEPRINCIPAL",
    "LAPRINCIPALE",
    "INDEXEDUCATION",
    "SIGNATURE",
    "VISA",
];

struct Synthesis {
    summary: String,
    mention: String,
    attendance: String,
}

/// Appréciation globale, mention et assiduité, au bas du bulletin.
fn read_synthesis(text: &str) -> Synthesis {
    let folded = Folded::new(text);
    let footer = |from: usize| {
        let stop = folded.find(FOOTER, from).map_or(text.len(), |(s, _)| s);
        text[from..].find('©').map_or(stop, |i| stop.min(from + i))
    };
    // La fin du tableau des moyennes : tout ce qui précède est par matière.
    let table_end = folded
        .find(&["MOYENNEGENERALE", "MOYENNESGENERALE", "MOYGENERALE"], 0)
        .map_or(0, |(_, end)| end);

    let mut summary = String::new();
    let mut mention_from = table_end;
    if let Some((_, mut start)) = folded.find(SUMMARY_TITLES, table_end) {
        // « Appréciation générale du conseil de classe : » : la fin du titre.
        if let Some(colon) = text[start..].find(':')
            && colon <= 40
            && !text[start..start + colon].contains(['.', '\n'])
        {
            start += colon + 1;
        }
        let end = footer(start).min(
            folded
                .find(MENTION_TITLES, start)
                .map_or(text.len(), |(s, _)| s),
        );
        summary = clean(&text[start..end]);
        mention_from = end;
    }
    let mention = folded
        .find(MENTION_TITLES, mention_from)
        .map(|(_, start)| {
            let line = text[start..].lines().next().unwrap_or_default();
            clean(&line[..line.len().min(footer(start) - start)])
        })
        .unwrap_or_default();
    let attendance = text[table_end..]
        .lines()
        .map(str::trim)
        .find(|line| {
            let letters = line.chars().filter_map(fold).collect::<String>();
            line.len() <= 160
                && (letters.contains("ABSENCE") || letters.contains("DEMIJOURNEE"))
                && (letters.contains("RETARD") || line.chars().any(|c| c.is_ascii_digit()))
        })
        .map(clean)
        .unwrap_or_default();
    Synthesis {
        summary,
        mention,
        attendance,
    }
}

/// Lit un bulletin PDF. Erreur si le fichier n'a pas de texte (scan).
pub(crate) fn read_pdf(path: &std::path::Path) -> Result<Parsed, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    // La bibliothèque PDF peut paniquer sur un fichier mal formé.
    let text = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
        .map_err(|_| "PDF illisible".to_owned())?
        .map_err(|e| format!("PDF illisible ({e})"))?;
    if text.split_whitespace().count() < 10 {
        return Err("ce PDF ne contient pas de texte (bulletin scanné ?)".into());
    }
    Ok(parse_text(&text))
}

/// Moyenne d'une matière, pour une période, chez un élève.
pub(crate) fn find<'a>(bulletins: &'a [Bulletin], period: &str) -> Option<&'a Bulletin> {
    bulletins.iter().find(|b| b.period == period)
}

/// Matières de tous les bulletins, dans l'ordre du premier où elles paraissent.
pub(crate) fn subject_names(bulletins: &[Bulletin]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for period in PERIODS {
        if let Some(b) = find(bulletins, period) {
            for s in &b.subjects {
                if !names.contains(&s.name) {
                    names.push(s.name.clone());
                }
            }
        }
    }
    names
}

/// Joint (ou remplace) le bulletin d'une période.
pub(crate) fn attach(bulletins: &mut Vec<Bulletin>, bulletin: Bulletin) {
    bulletins.retain(|b| b.period != bulletin.period);
    bulletins.push(bulletin);
    bulletins.sort_by_key(|b| PERIODS.iter().position(|p| *p == b.period));
}

/// Période citée dans le nom du fichier ou le texte (« 2e trimestre », « T3 »).
pub(crate) fn guess_period(name: &str) -> Option<&'static str> {
    let folded = name
        .chars()
        .map(|c| fold(c).unwrap_or(if c.is_ascii_digit() { c } else { ' ' }))
        .collect::<String>();
    let words = folded.split_whitespace().collect::<Vec<_>>();
    for (i, w) in words.iter().enumerate() {
        let n = match *w {
            "T1" | "TRIM1" => Some(0),
            "T2" | "TRIM2" => Some(1),
            "T3" | "TRIM3" => Some(2),
            "TRIMESTRE" => words
                .get(i + 1)
                .and_then(|n| n.parse::<usize>().ok())
                .or_else(|| {
                    i.checked_sub(1).and_then(|j| {
                        words[j]
                            .trim_end_matches(|c: char| c.is_alphabetic())
                            .parse()
                            .ok()
                    })
                })
                .and_then(|n: usize| n.checked_sub(1)),
            _ => None,
        };
        if let Some(n) = n.filter(|n| *n < 3) {
            return Some(PERIODS[n]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Texte tel que l'extrait la bibliothèque PDF d'un bulletin Pronote.
    const PRONOTE: &str = "Collège Jean Moulin — Bulletin du 1er trimestre
Élève : Léa MARTIN — Classe : 5e B — Née le 12/03/2013
Matières Moy.
élève Moy.
classe Min Max Appréciations
FRANÇAIS
Mme BERBRA 14,50 11,82 4,00 18,50 Bon trimestre, 3 évaluations réussies sur 4.
MATHÉMATIQUES
M. DURAND 9,75 10,40 2,50 17,00 Des difficultés en calcul littéral, revoir le français des énoncés.
HISTOIRE-GÉOGRAP
HIE-EMC
M. PETIT 12,00 11,95 5,00 17,50 Ensemble correct.
ANGLAIS LV1
Mme SMITH 16,25 12,30 6,00 19,00 Excellente participation.
SCIENCES VIE &
TERRE
Mme BLANC 13,00 12,10 6,00 18,00 Bien.
ARTS PLASTIQUES
Mme NOIR Abs 13,50 9,00 18,00
ÉDUCATION
PHYSIQUE ET
SPORTIVE
M. BRUN
 17,00 14,20 9,00 19,50 Très investie.
Moyenne générale 13,15 12,28
Appréciation générale : Trimestre sérieux. Absences : 2 demi-journées.";

    #[test]
    fn reads_a_pronote_like_bulletin() {
        let parsed = parse_text(PRONOTE);
        let names = parsed
            .subjects
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                "Français",
                "Mathématiques",
                "Histoire-Géo-EMC",
                "Anglais",
                "SVT",
                "Arts plastiques",
                "EPS"
            ]
        );
        let get = |n: &str| parsed.subjects.iter().find(|s| s.name == n).unwrap();
        assert_eq!(get("Français").student, Some(14.5));
        assert_eq!(get("Français").class, Some(11.82));
        // « français » dans une appréciation n'est pas une matière.
        assert_eq!(get("Mathématiques").student, Some(9.75));
        assert_eq!(get("Histoire-Géo-EMC").class, Some(11.95));
        assert_eq!(get("Arts plastiques").student, None);
        assert_eq!(get("Arts plastiques").class, Some(13.5));
        assert_eq!(get("EPS").student, Some(17.0));
        // Appréciation après les moyennes (élève, classe, min, max).
        assert_eq!(
            get("Français").comment,
            "Bon trimestre, 3 évaluations réussies sur 4."
        );
        assert_eq!(get("Histoire-Géo-EMC").comment, "Ensemble correct.");
        assert_eq!(get("Arts plastiques").comment, "");
        assert_eq!(get("EPS").comment, "Très investie.");
        assert_eq!(parsed.general, Some(13.15));
        assert_eq!(parsed.class_general, Some(12.28));
    }

    /// Mise en page d'un vrai bulletin Pronote, telle que la lit la
    /// bibliothèque PDF (noms, notes et appréciations inventés) : éléments du
    /// programme en lignes « - » (parfois sur deux lignes), appréciation en
    /// retrait, « ED.PHYSIQUE & SPORT. » collé au nom du professeur et à la
    /// note, une matière sans note, « Moyennes générales » au pluriel.
    const PRONOTE_REEL: &str = "Matières Moyennes
Élève
Moyennes
Clas. Éléments du programme travaillés durant la période Appréciations

ARTS PLASTIQUES
M. MARTIN 15,00 12,50 les compétences travaillées sont bien maîtrisées
continuez ainsi.

ED.PHYSIQUE & SPORT.
M. DURAND12,50 14,50 - Adapter son engagement physique à ses possibilités pour ne pas se
mettre en danger
- Apprendre par l'action et l'observation.
 Un trimestre correct. Léa s'investit
dans les activités proposées.

ANGLAIS LV1
Mme PETIT 15,75 12,95 - Se présenter
 Bon trimestre.

FRANCAIS
M. LEROY 13,00 12,58 - Comprendre un texte et l'interpréter
- Le monstre, aux limites de l'humain
 Des résultats satisfaisants, des
efforts à poursuivre en orthographe.

HISTOIRE-GEOGRAPHIE
M. VAN DER BERG 11,75 10,50 - Extraire des informations d'un document
 Un manque d'implication.

SCIENCES VIE & TERRE
Mme LEGRAND 16,00 13,38 - Les besoins énergétiques
 De bons résultats.

PHYSIQUE-CHIMIE
Mme SIMON 14,25 11,36 De très bons résultats, compliment de
physique-chimie.

TECHNOLOGIE
M. LAURENT C'est un bon trimestre.

Moyennes générales 14,10 12,93

Aucune absence - Aucun retard

Appréciation globale :  Un début satisfaisant. Élève  sérieuse et impliquée. Poursuivez ainsi et étendez  les efforts en Histoire-géographie.
Mentions :  Compliments
 Le chef d'établissement

© Index Education 2026";

    #[test]
    fn reads_a_real_pronote_layout() {
        let parsed = parse_text(PRONOTE_REEL);
        let read = parsed
            .subjects
            .iter()
            .map(|s| (s.name.as_str(), s.student, s.class))
            .collect::<Vec<_>>();
        assert_eq!(
            read,
            [
                ("Arts plastiques", Some(15.0), Some(12.5)),
                ("EPS", Some(12.5), Some(14.5)),
                ("Anglais", Some(15.75), Some(12.95)),
                ("Français", Some(13.0), Some(12.58)),
                ("Histoire-Géo-EMC", Some(11.75), Some(10.5)),
                ("SVT", Some(16.0), Some(13.38)),
                ("Physique-Chimie", Some(14.25), Some(11.36)),
                ("Technologie", None, None),
            ]
        );
        // Les appréciations, sans professeur, moyennes ni programme.
        let comments = parsed
            .subjects
            .iter()
            .map(|s| s.comment.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            comments,
            [
                "les compétences travaillées sont bien maîtrisées continuez ainsi.",
                "Un trimestre correct. Léa s'investit dans les activités proposées.",
                "Bon trimestre.",
                "Des résultats satisfaisants, des efforts à poursuivre en orthographe.",
                "Un manque d'implication.",
                "De bons résultats.",
                "De très bons résultats, compliment de physique-chimie.",
                "C'est un bon trimestre.",
            ]
        );
        // La technologie, sans note, ne prend pas les moyennes générales.
        assert_eq!(parsed.general, Some(14.1));
        assert_eq!(parsed.class_general, Some(12.93));
        // La synthèse du trimestre, au bas du bulletin.
        assert_eq!(
            parsed.summary,
            "Un début satisfaisant. Élève sérieuse et impliquée. Poursuivez ainsi \
             et étendez les efforts en Histoire-géographie."
        );
        assert_eq!(parsed.mention, "Compliments");
        assert_eq!(parsed.attendance, "Aucune absence - Aucun retard");
    }

    #[test]
    fn synthesis_variants() {
        let s = read_synthesis(
            "FRANCAIS 12,00 11,00\nMoyenne générale 12,00 11,00\n\
             Absences : 4 demi-journées dont 1 non justifiée - Retards : 2\n\
             Appréciation générale du conseil : trimestre fragile, \
             commentaire à reprendre. Mention : Encouragements Le principal",
        );
        assert_eq!(
            s.attendance,
            "Absences : 4 demi-journées dont 1 non justifiée - Retards : 2"
        );
        // « commentaire » ne coupe pas l'appréciation ; « Mention » oui.
        assert_eq!(s.summary, "trimestre fragile, commentaire à reprendre.");
        assert_eq!(s.mention, "Encouragements");
        // Rien de tout cela : des champs vides, pas d'invention.
        let none = read_synthesis("FRANCAIS 12,00 11,00 Moyenne générale 12,00");
        assert!(none.summary.is_empty() && none.mention.is_empty());
        assert!(none.attendance.is_empty());
        // « absence » dans une appréciation de matière ne compte pas.
        let s =
            read_synthesis("FRANCAIS 12,00 11,00 Une absence de travail.\nMoyenne générale 12,00");
        assert!(s.attendance.is_empty());
    }

    #[test]
    fn tokens_and_periods() {
        assert_eq!(average("14,50"), Some(14.5));
        assert_eq!(average("8.5"), Some(8.5));
        assert_eq!(average("21,00"), None);
        assert_eq!(average("12/03/2013"), None);
        assert_eq!(average("4"), None);
        assert!(missing("Abs"));
        assert!(missing("N.Not"));
        assert!(!missing("12,0"));
        assert_eq!(
            guess_period("Bulletin 2e trimestre Léa.pdf"),
            Some("Trimestre 2")
        );
        assert_eq!(guess_period("MARTIN_Lea_T3.pdf"), Some("Trimestre 3"));
        assert_eq!(guess_period("Trimestre 1 - 5e B"), Some("Trimestre 1"));
        assert_eq!(guess_period("bulletin.pdf"), None);
        let text = "rien à lire ici";
        assert_eq!(parse_text(text), Parsed::default());
    }

    /// Un vrai PDF (bulletin fictif) lu de bout en bout.
    #[test]
    fn reads_a_real_pdf() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/bulletin-fictif-t1.pdf");
        let parsed = read_pdf(&path).unwrap();
        assert_eq!(parsed.subjects.len(), 11);
        assert_eq!(parsed.subjects[0].name, "Français");
        assert_eq!(parsed.subjects[0].student, Some(14.5));
        assert_eq!(parsed.general, Some(13.15));
        // Un fichier qui n'est pas un PDF : une erreur, pas un plantage.
        let not_pdf = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(read_pdf(&not_pdf).is_err());
    }

    #[test]
    fn one_bulletin_per_period_in_order() {
        let b = |p: &str, path: &str| Bulletin {
            period: p.into(),
            path: path.into(),
            ..Bulletin::default()
        };
        let mut list = vec![];
        attach(&mut list, b("Trimestre 3", "/c"));
        attach(&mut list, b("Trimestre 1", "/a"));
        attach(&mut list, b("Trimestre 3", "/d"));
        assert_eq!(
            list.iter().map(|b| b.path.as_str()).collect::<Vec<_>>(),
            ["/a", "/d"]
        );
    }
}
