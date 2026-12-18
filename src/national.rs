//! Évaluations nationales (début de 6e) : résultats de chaque élève en
//! français et en mathématiques, domaine par domaine.
//!
//! La fiche individuelle du ministère montre, pour chaque domaine, une barre
//! dans une « gélule » graduée en trois zones : « À besoins », « Fragile » et
//! « Satisfaisant ». Une fiche scannée (photo, scanner du téléphone) n'a que
//! l'image de ces barres : on les mesure dans l'image elle-même. Le texte
//! reconnu par le scanner (OCR) donne la matière, l'année et le nom de
//! l'élève. L'enseignant vérifie toujours la lecture avant de l'enregistrer.

use image::GrayImage;
use serde::{Deserialize, Serialize};

/// Limites des trois zones sur la barre (fraction de sa longueur), mesurées
/// sur les fiches 2026-2027. Les traits pointillés de la fiche, quand on les
/// trouve, priment.
pub(crate) const LIMITS: (f32, f32) = (0.177, 0.356);

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub(crate) enum Subject {
    #[default]
    Francais,
    Maths,
}

impl Subject {
    pub(crate) const ALL: [Subject; 2] = [Subject::Francais, Subject::Maths];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Subject::Francais => "Français",
            Subject::Maths => "Mathématiques",
        }
    }

    /// Domaines de la fiche de 6e, dans l'ordre où elle les présente.
    pub(crate) fn domains(self) -> &'static [&'static str] {
        match self {
            Subject::Francais => &[
                "Compréhension de l’oral",
                "Compréhension de l’écrit",
                "Se repérer dans une phrase",
                "Maîtriser l’orthographe",
                "Comprendre et mobiliser le lexique",
                "Fluence (lecture à voix haute)",
            ],
            Subject::Maths => &[
                "Automatismes",
                "Résolution de problèmes",
                "Espace et géométrie",
                "Grandeurs et mesures",
                "Nombres et calculs",
            ],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub(crate) enum Level {
    ABesoins,
    Fragile,
    Satisfaisant,
}

impl Level {
    pub(crate) const ALL: [Level; 3] = [Level::ABesoins, Level::Fragile, Level::Satisfaisant];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Level::ABesoins => "À besoins",
            Level::Fragile => "Fragile",
            Level::Satisfaisant => "Satisfaisant",
        }
    }

    /// Zone où tombe une position sur la barre (0 à 1).
    pub(crate) fn of_score(score: f32, limits: (f32, f32)) -> Level {
        if score <= limits.0 {
            Level::ABesoins
        } else if score <= limits.1 {
            Level::Fragile
        } else {
            Level::Satisfaisant
        }
    }

    /// Milieu de la zone : position donnée quand on choisit le niveau seul.
    pub(crate) fn middle(self) -> f32 {
        match self {
            Level::ABesoins => LIMITS.0 / 2.0,
            Level::Fragile => (LIMITS.0 + LIMITS.1) / 2.0,
            Level::Satisfaisant => (LIMITS.1 + 1.0) / 2.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct Domain {
    pub(crate) name: String,
    /// Longueur de la barre sur la fiche (0 à 1).
    #[serde(default)]
    pub(crate) score: Option<f32>,
    /// `None` : pas d'évaluation possible (trop peu de réponses, absent).
    #[serde(default)]
    pub(crate) level: Option<Level>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct NationalEval {
    pub(crate) subject: Subject,
    /// « 2026-2027 ».
    #[serde(default)]
    pub(crate) year: String,
    pub(crate) domains: Vec<Domain>,
    /// Copie de la fiche (PDF) gardée par l'application, et sa page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) page: u32,
}

impl NationalEval {
    /// Fiche vierge : tous les domaines de la matière, sans résultat.
    pub(crate) fn blank(subject: Subject, year: &str) -> NationalEval {
        NationalEval {
            subject,
            year: year.to_string(),
            domains: subject
                .domains()
                .iter()
                .map(|name| Domain {
                    name: name.to_string(),
                    ..Default::default()
                })
                .collect(),
            path: String::new(),
            page: 0,
        }
    }
}

/// Remplace la fiche de la même matière et de la même année, ou l'ajoute.
pub(crate) fn attach(evals: &mut Vec<NationalEval>, eval: NationalEval) {
    evals.retain(|e| !(e.subject == eval.subject && e.year == eval.year));
    evals.push(eval);
    evals.sort_by(|a, b| {
        b.year
            .cmp(&a.year)
            .then(a.subject.cmp_key().cmp(&b.subject.cmp_key()))
    });
}

impl Subject {
    /// Nom court du domaine, pour les en-têtes de colonnes.
    pub(crate) fn short(self, index: usize, name: &str) -> String {
        let shorts: &[&str] = match self {
            Subject::Francais => &[
                "Oral",
                "Écrit",
                "Phrase",
                "Orthographe",
                "Lexique",
                "Fluence",
            ],
            Subject::Maths => &[
                "Automatismes",
                "Problèmes",
                "Géométrie",
                "Grandeurs",
                "Nombres",
            ],
        };
        match self.domains().get(index) {
            Some(full) if *full == name => shorts[index].to_string(),
            _ => name.chars().take(12).collect(),
        }
    }

    fn cmp_key(self) -> u8 {
        self as u8
    }
}

/// La fiche la plus récente d'une matière.
pub(crate) fn latest(evals: &[NationalEval], subject: Subject) -> Option<&NationalEval> {
    evals
        .iter()
        .filter(|e| e.subject == subject)
        .max_by(|a, b| a.year.cmp(&b.year))
}

/// L'année scolaire en cours : « 2026-2027 » de septembre à août.
pub(crate) fn school_year(today: &str) -> String {
    let year: i32 = today.get(..4).and_then(|y| y.parse().ok()).unwrap_or(2026);
    let month: u32 = today.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(9);
    let start = if month >= 8 { year } else { year - 1 };
    format!("{start}-{}", start + 1)
}

// ---------------------------------------------------------------------------
// Règles de l'écran
// ---------------------------------------------------------------------------

/// Les niveaux d'un domaine dans l'ordre des barres de la classe : à besoins,
/// fragile, satisfaisant, puis « pas d'évaluation ».
pub(crate) const BANDS: [Option<Level>; 4] = [
    Some(Level::ABesoins),
    Some(Level::Fragile),
    Some(Level::Satisfaisant),
    None,
];

/// Niveau d'un élève dans le domaine `index` de sa fiche.
pub(crate) fn level_in(eval: &NationalEval, index: usize) -> Option<Level> {
    eval.domains.get(index).and_then(|d| d.level)
}

/// Nombre d'élèves évalués par niveau dans un domaine, dans l'ordre de `BANDS`.
pub(crate) fn band_counts(evals: &[&NationalEval], index: usize) -> [(Option<Level>, usize); 4] {
    BANDS.map(|level| {
        let n = evals.iter().filter(|e| level_in(e, index) == level).count();
        (level, n)
    })
}

/// Noms des domaines de la classe : ceux de la première fiche, ou ceux de la
/// matière s'il n'y en a aucune.
pub(crate) fn domain_names(evals: &[&NationalEval], subject: Subject) -> Vec<String> {
    match evals.first() {
        Some(e) => e.domains.iter().map(|d| d.name.clone()).collect(),
        None => subject.domains().iter().map(|d| d.to_string()).collect(),
    }
}

/// Modification d'un domaine depuis la fiche dessinée.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    /// Clic dans la gélule : la longueur de la barre, qui donne le niveau.
    Score(f32),
    /// Niveau choisi dans la liste : la barre est gardée si elle y tombe déjà.
    Level(Option<Level>),
}

impl Domain {
    pub(crate) fn apply(&mut self, change: Change) {
        match change {
            Change::Score(score) => {
                self.score = Some(score);
                self.level = Some(Level::of_score(score, LIMITS));
            }
            Change::Level(level) => {
                self.score = level.map(|l| match self.score {
                    Some(s) if Level::of_score(s, LIMITS) == l => s,
                    _ => l.middle(),
                });
                self.level = level;
            }
        }
    }
}

/// Applique une modification au domaine `index` de la fiche la plus récente
/// de la matière. Renvoie `false` si rien n'a changé.
pub(crate) fn change_latest(
    evals: &mut [NationalEval],
    subject: Subject,
    index: usize,
    change: Change,
) -> bool {
    let Some(year) = latest(evals, subject).map(|e| e.year.clone()) else {
        return false;
    };
    let Some(domain) = evals
        .iter_mut()
        .find(|e| e.subject == subject && e.year == year)
        .and_then(|e| e.domains.get_mut(index))
    else {
        return false;
    };
    let before = domain.clone();
    domain.apply(change);
    *domain != before
}

impl PageReading {
    /// Matière choisie à la main : les domaines lus gardent leurs niveaux et
    /// prennent les noms de la matière ; s'ils ne correspondent pas en
    /// nombre, la fiche repart vierge.
    pub(crate) fn set_subject(&mut self, subject: Subject) {
        self.subject = Some(subject);
        let names = subject.domains();
        if names.len() == self.domains.len() {
            for (d, n) in self.domains.iter_mut().zip(names) {
                d.name = n.to_string();
            }
        } else {
            self.domains = NationalEval::blank(subject, "").domains;
            self.doubtful.clear();
        }
    }

    /// Une fiche lue mérite d'être enregistrée : une matière et au moins un
    /// niveau lu.
    pub(crate) fn readable(&self) -> bool {
        self.subject.is_some() && self.domains.iter().any(|d| d.level.is_some())
    }
}

/// Une fiche de l'import, telle que la vérification la voit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pick {
    pub(crate) include: bool,
    pub(crate) student: Option<u64>,
    pub(crate) subject: Option<Subject>,
}

impl Pick {
    pub(crate) fn ready(&self) -> bool {
        self.include && self.student.is_some() && self.subject.is_some()
    }
}

/// Remarques sous une fiche lue : problème de lecture, doutes, élève ou
/// matière à choisir, doublon dans l'import, résultats déjà saisis.
pub(crate) fn import_notes(
    reading: &PageReading,
    pick: Pick,
    all: &[Pick],
    existing: &[(u64, Subject)],
) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(problem) = &reading.problem {
        notes.push(format!("Lecture : {problem}."));
    }
    if !reading.doubtful.is_empty() {
        notes.push("« ? » : barre tout près d’une limite, vérifiez le symbole.".into());
    }
    if pick.include {
        match (pick.student, pick.subject) {
            (None, _) => notes.push("Élève non reconnu : choisissez-le.".into()),
            (_, None) => notes.push("Matière non reconnue : choisissez-la.".into()),
            (Some(id), Some(s)) => {
                let twice = all
                    .iter()
                    .filter(|p| p.include && p.student == Some(id) && p.subject == Some(s))
                    .count();
                if twice > 1 {
                    notes.push(
                        "Deux fiches de la même matière pour cet élève : la dernière l’emporte."
                            .into(),
                    );
                } else if existing.contains(&(id, s)) {
                    notes.push("Remplacera les résultats déjà saisis.".into());
                }
            }
        }
    }
    notes
}

// ---------------------------------------------------------------------------
// Lecture d'une fiche
// ---------------------------------------------------------------------------

/// Une page lue : une fiche (une matière, un élève).
#[derive(Clone, Debug, Default)]
pub(crate) struct PageReading {
    /// Numéro de page, à partir de 1.
    pub(crate) page: u32,
    pub(crate) subject: Option<Subject>,
    pub(crate) year: String,
    /// Texte reconnu sur la page, pour retrouver l'élève.
    pub(crate) text: String,
    pub(crate) domains: Vec<Domain>,
    /// Domaines dont la barre est tout près d'une limite de zone.
    pub(crate) doubtful: Vec<usize>,
    /// Lecture impossible ou incomplète : à saisir ou corriger à la main.
    pub(crate) problem: Option<String>,
}

/// Lit toutes les pages d'un PDF de fiches (une fiche par page).
pub(crate) fn read_pdf(bytes: &[u8]) -> Result<Vec<PageReading>, String> {
    let doc = pdf_extract::Document::load_mem(bytes).map_err(|_| "PDF illisible".to_string())?;
    let texts = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes))
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    let mut pages = Vec::new();
    for (index, (number, page_id)) in doc.get_pages().into_iter().enumerate() {
        let text = texts.get(index).cloned().unwrap_or_default();
        let image = page_image(&doc, page_id);
        pages.push(read_page(number, text, image.as_ref()));
    }
    if pages.is_empty() {
        return Err("aucune page".into());
    }
    Ok(pages)
}

/// La plus grande image de la page (le scan), en niveaux de gris.
fn page_image(doc: &pdf_extract::Document, page_id: pdf_extract::ObjectId) -> Option<GrayImage> {
    let images = doc.get_page_images(page_id).ok()?;
    let biggest = images.iter().max_by_key(|i| i.width * i.height)?;
    let filters = biggest.filters.clone().unwrap_or_default();
    let (w, h) = (biggest.width as u32, biggest.height as u32);
    if filters.iter().any(|f| f == "DCTDecode") {
        return image::load_from_memory(biggest.content)
            .ok()
            .map(|i| i.to_luma8());
    }
    let stream = doc.get_object(biggest.id).ok()?.as_stream().ok()?;
    let raw = if filters.is_empty() {
        stream.content.clone()
    } else {
        stream.decompressed_content().ok()?
    };
    let pixels = (w * h) as usize;
    if biggest.bits_per_component.unwrap_or(8) != 8 {
        return None;
    }
    if raw.len() == pixels {
        GrayImage::from_raw(w, h, raw)
    } else if raw.len() == pixels * 3 {
        image::RgbImage::from_raw(w, h, raw).map(|i| image::DynamicImage::ImageRgb8(i).to_luma8())
    } else {
        None
    }
}

pub(crate) fn read_page(page: u32, text: String, image: Option<&GrayImage>) -> PageReading {
    let mut reading = PageReading {
        page,
        subject: subject_in(&text),
        year: year_in(&text).unwrap_or_default(),
        text,
        ..Default::default()
    };
    let Some(bars) = image.and_then(read_bars) else {
        reading.problem = Some(if image.is_none() {
            "pas de fiche scannée sur cette page".into()
        } else {
            "barres introuvables".into()
        });
        if let Some(subject) = reading.subject {
            reading.domains = NationalEval::blank(subject, "").domains;
        }
        return reading;
    };
    let subject = reading.subject.or(match bars.rows.len() {
        5 => Some(Subject::Maths),
        6 => Some(Subject::Francais),
        _ => None,
    });
    reading.subject = subject;
    let names: Vec<String> = match subject {
        Some(s) => s.domains().iter().map(|d| d.to_string()).collect(),
        None => (1..=bars.rows.len())
            .map(|i| format!("Domaine {i}"))
            .collect(),
    };
    if names.len() != bars.rows.len() {
        reading.problem = Some(format!(
            "{} lignes trouvées au lieu de {} : vérifiez l'ordre",
            bars.rows.len(),
            names.len()
        ));
    }
    for (i, name) in names.into_iter().enumerate() {
        let row = bars.rows.get(i).copied().flatten();
        let score = row.map(|r| r.0);
        if row.is_some_and(|r| r.1) {
            reading.doubtful.push(i);
        }
        reading.domains.push(Domain {
            name,
            score,
            level: score.map(|s| Level::of_score(s, bars.limits)),
        });
    }
    reading
}

fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'À' | 'Â' | 'Ä' => 'A',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'î' | 'ï' => 'i',
            'Î' | 'Ï' => 'I',
            'ô' | 'ö' => 'o',
            'Ô' | 'Ö' => 'O',
            'ù' | 'û' | 'ü' => 'u',
            'Ù' | 'Û' | 'Ü' => 'U',
            'ç' => 'c',
            'Ç' => 'C',
            'ÿ' => 'y',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// La matière s'écrit en capitales dans l'en-tête ; la phrase d'introduction
/// cite les deux matières en minuscules, d'où la casse stricte.
fn subject_in(text: &str) -> Option<Subject> {
    let folded = fold(text);
    let maths = folded.find("MATHEMATIQUES");
    let french = folded.find("FRANCAIS");
    match (maths, french) {
        (Some(m), Some(f)) => Some(if m < f {
            Subject::Maths
        } else {
            Subject::Francais
        }),
        (Some(_), None) => Some(Subject::Maths),
        (None, Some(_)) => Some(Subject::Francais),
        (None, None) => None,
    }
}

/// « Année scolaire 2026 - 2027 » → « 2026-2027 ».
fn year_in(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let digits = |at: usize| -> Option<u32> {
        let s: String = chars.get(at..at + 4)?.iter().collect();
        if s.starts_with("20") && s.chars().all(|c| c.is_ascii_digit()) {
            s.parse().ok()
        } else {
            None
        }
    };
    for i in 0..chars.len() {
        let Some(first) = digits(i) else { continue };
        let mut j = i + 4;
        while chars
            .get(j)
            .is_some_and(|c| *c == ' ' || *c == '-' || *c == '/')
        {
            j += 1;
        }
        if j > i + 4 && digits(j) == Some(first + 1) {
            return Some(format!("{first}-{}", first + 1));
        }
    }
    None
}

/// Mots d'un texte, en minuscules et sans accents.
fn words(text: &str) -> Vec<String> {
    fold(text)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// L'élève dont le prénom et le nom figurent sur la page.
pub(crate) fn find_student<'a>(
    text: &str,
    students: impl Iterator<Item = (u64, &'a str, &'a str)>,
) -> Option<u64> {
    let page = words(text);
    let has_all = |name: &str| {
        let parts = words(name);
        !parts.is_empty() && parts.iter().all(|p| page.contains(p))
    };
    let found: Vec<u64> = students
        .filter(|(_, first, last)| has_all(first) && has_all(last))
        .map(|(id, _, _)| id)
        .collect();
    (found.len() == 1).then(|| found[0])
}

// ---------------------------------------------------------------------------
// Mesure des barres dans l'image
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct Bars {
    /// Une entrée par ligne de la fiche : longueur de la barre (0 à 1) et
    /// « tout près d'une limite » ; `None` : gélule vide (pas d'évaluation).
    pub(crate) rows: Vec<Option<(f32, bool)>>,
    pub(crate) limits: (f32, f32),
}

struct Band {
    start: usize,
    top: usize,
    bottom: usize,
    ends: Vec<usize>,
}

/// Mesure les barres d'une fiche : des bandes sombres qui partent toutes du
/// même bord gauche, dans des gélules au contour gris.
pub(crate) fn read_bars(img: &GrayImage) -> Option<Bars> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w < 200 || h < 200 {
        return None;
    }
    let px = |x: usize, y: usize| img.as_raw()[y * w + x] as f32;
    // Fond du papier : le gris clair le plus courant.
    let mut histogram = [0usize; 256];
    for &v in img.as_raw() {
        histogram[v as usize] += 1;
    }
    let paper = (0..256)
        .max_by_key(|&v| histogram[v])
        .unwrap_or(255)
        .max(120) as f32;
    let dark = paper * 0.45;
    let gray = paper * 0.8;

    // 1. Bandes sombres : suites de lignes où une plage sombre part du même x.
    let min_run = (w / 120).max(6);
    let tolerance = (w / 250).max(3);
    let mut open: Vec<Band> = Vec::new();
    let mut bands: Vec<Band> = Vec::new();
    for y in 0..h {
        let mut runs = Vec::new();
        let mut start = None;
        for x in 0..=w {
            let is_dark = x < w && px(x, y) < dark;
            match (is_dark, start) {
                (true, None) => start = Some(x),
                (false, Some(s)) => {
                    if x - s >= min_run {
                        runs.push((s, x));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        let mut still = Vec::new();
        for (s, e) in runs {
            if let Some(i) = open.iter().position(|b| b.start.abs_diff(s) <= tolerance) {
                let mut band = open.swap_remove(i);
                band.bottom = y;
                band.ends.push(e);
                still.push(band);
            } else {
                still.push(Band {
                    start: s,
                    top: y,
                    bottom: y,
                    ends: vec![e],
                });
            }
        }
        bands.append(&mut open);
        open = still;
    }
    bands.append(&mut open);
    let (min_h, max_h) = ((h / 200).max(4), (h / 50).max(10));
    bands.retain(|b| (min_h..=max_h).contains(&(b.bottom - b.top + 1)));

    // 2. Les barres : le plus grand groupe de bandes alignées à gauche,
    // nettement espacées les unes des autres.
    let mut best: Vec<&Band> = Vec::new();
    for anchor in &bands {
        let mut group: Vec<&Band> = bands
            .iter()
            .filter(|b| b.start.abs_diff(anchor.start) <= tolerance)
            .collect();
        group.sort_by_key(|b| b.top);
        group.dedup_by(|b, a| b.top < a.bottom + h / 40);
        let better = group.len() > best.len()
            || (group.len() == best.len()
                && group.first().map(|b| b.start) > best.first().map(|b| b.start));
        if better {
            best = group;
        }
    }
    if best.len() < 2 {
        return None;
    }
    let x0 = {
        let mut starts: Vec<usize> = best.iter().map(|b| b.start).collect();
        starts.sort();
        starts[starts.len() / 2]
    };
    let bars: Vec<(usize, usize)> = best
        .iter()
        .map(|b| {
            let mut ends = b.ends.clone();
            ends.sort();
            ((b.top + b.bottom) / 2, ends[ends.len() / 2])
        })
        .collect();

    // 3. Bout droit de la gélule : premier gris après la barre, sur sa ligne.
    let mut capsule_ends: Vec<usize> = bars
        .iter()
        .filter_map(|&(y, end)| ((end + 3).min(w)..w).find(|&x| px(x, y) < gray))
        .collect();
    capsule_ends.sort();
    let x1 = *capsule_ends.get(capsule_ends.len() / 2)?;
    let width = (x1 - x0) as f32;
    if width < w as f32 * 0.15 {
        return None;
    }

    // 4. Écart entre deux lignes, puis gélules présentes (contour du haut
    // tracé d'un bout à l'autre), barre ou non.
    let mut gaps: Vec<usize> = bars.windows(2).map(|p| p[1].0 - p[0].0).collect();
    gaps.sort();
    let step = gaps[gaps.len() / 2]
        / (1..=4)
            .find(|k| {
                let g = gaps[gaps.len() / 2] / k;
                gaps.iter().all(|d| {
                    let r = *d as f32 / g as f32;
                    (r - r.round()).abs() < 0.2
                })
            })
            .unwrap_or(1);
    let step = step.max(1);
    let outline_at = |mid: isize| -> bool {
        let from = mid - step as isize / 2;
        let to = mid - step as isize / 12;
        (from..to).any(|y| {
            if y < 1 || y as usize + 1 >= h {
                return false;
            }
            let y = y as usize;
            let a = x0 + (width * 0.1) as usize;
            let b = x0 + (width * 0.9) as usize;
            let covered = (a..b)
                .filter(|&x| (y - 1..=y + 1).any(|yy| px(x, yy) < gray))
                .count();
            covered as f32 >= (b - a) as f32 * 0.85
        })
    };
    let first = bars[0].0 as isize;
    let mut rows: Vec<isize> = Vec::new();
    for k in -4isize..=12 {
        let mid = first + k * step as isize;
        let has_bar = bars
            .iter()
            .any(|&(y, _)| (y as isize - mid).abs() < step as isize / 3);
        if has_bar || outline_at(mid) {
            rows.push(mid);
        }
    }
    // Ne garder que la suite continue qui contient les barres.
    let index_of_first = rows.iter().position(|&m| m == first)?;
    let mut lo = index_of_first;
    while lo > 0 && rows[lo] - rows[lo - 1] == step as isize {
        lo -= 1;
    }
    let mut hi = index_of_first;
    while hi + 1 < rows.len() && rows[hi + 1] - rows[hi] == step as isize {
        hi += 1;
    }
    let rows = &rows[lo..=hi];

    // 5. Limites des zones : les traits pointillés entre les gélules.
    let mut columns = vec![0usize; w];
    let mut counted = 0;
    for pair in rows.windows(2) {
        let (a, b) = (pair[0] + step as isize / 3, pair[1] - step as isize / 3);
        for y in a.max(0)..b.min(h as isize) {
            counted += 1;
            for (x, c) in columns.iter_mut().enumerate().take(x1).skip(x0) {
                if px(x, y as usize) < gray {
                    *c += 1;
                }
            }
        }
    }
    let mut lines: Vec<(f32, usize)> = Vec::new();
    let margin = (width * 0.05) as usize;
    let mut x = x0 + margin;
    while x + margin < x1 {
        if counted > 0 && columns[x] * 4 >= counted {
            let start = x;
            let mut strength = 0;
            while x < x1 && columns[x] * 4 >= counted {
                strength += columns[x];
                x += 1;
            }
            lines.push((((start + x - 1) as f32 / 2.0 - x0 as f32) / width, strength));
        }
        x += 1;
    }
    let limits = {
        let near = |target: f32| {
            lines
                .iter()
                .filter(|(f, _)| (f - target).abs() < 0.06)
                .max_by_key(|(_, s)| *s)
                .map(|(f, _)| *f)
        };
        match (near(LIMITS.0), near(LIMITS.1)) {
            (Some(a), Some(b)) if a < b => (a, b),
            _ => LIMITS,
        }
    };

    // 6. Une mesure par ligne. Le trait d'une limite mord sur la barre :
    // une barre qui s'arrête dessus reste dans la zone du dessous.
    let slack = 0.006;
    let rows = rows
        .iter()
        .map(|&mid| {
            bars.iter()
                .find(|&&(y, _)| (y as isize - mid).abs() < step as isize / 3)
                .map(|&(_, end)| {
                    let score = ((end - x0) as f32 / width).clamp(0.0, 1.0);
                    let doubtful =
                        (score - limits.0).abs() < 0.015 || (score - limits.1).abs() < 0.015;
                    let adjusted = if (score - limits.0).abs() <= slack {
                        limits.0
                    } else if (score - limits.1).abs() <= slack {
                        limits.1
                    } else {
                        score
                    };
                    (adjusted, doubtful)
                })
        })
        .collect();
    Some(Bars { rows, limits })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    /// Fiche dessinée : gélules au contour gris, traits pointillés aux
    /// limites, une barre sombre par ligne (`None` : gélule vide).
    fn sheet(scores: &[Option<f32>]) -> GrayImage {
        let (w, h) = (1200u32, 1700u32);
        let mut img = GrayImage::from_pixel(w, h, Luma([248]));
        let (x0, x1) = (560u32, 1020u32);
        let width = (x1 - x0) as f32;
        let top = 600u32;
        let step = 85u32;
        let span = top - 40..top + step * scores.len() as u32;
        for limit in [LIMITS.0, LIMITS.1] {
            let x = x0 + (limit * width) as u32;
            for y in span.clone() {
                if (y / 6) % 2 == 0 {
                    img.put_pixel(x, y, Luma([150]));
                    img.put_pixel(x + 1, y, Luma([150]));
                }
            }
        }
        // Bandeau noir de l'en-tête : il ne doit pas passer pour une barre.
        for y in 280..296 {
            for x in 100..430 {
                img.put_pixel(x, y, Luma([30]));
            }
        }
        for (i, score) in scores.iter().enumerate() {
            let mid = top + step * i as u32;
            for x in x0 - 4..=x1 {
                for y in [mid - 13, mid - 12, mid + 12, mid + 13] {
                    img.put_pixel(x, y, Luma([160]));
                }
            }
            for y in mid - 13..=mid + 13 {
                for x in [x1, x1 + 1] {
                    img.put_pixel(x, y, Luma([160]));
                }
                for x in x0..x1 {
                    if y > mid - 12 && y < mid + 12 {
                        img.put_pixel(x, y, Luma([252]));
                    }
                }
            }
            if let Some(score) = score {
                let end = x0 + (score * width) as u32;
                for y in mid - 7..=mid + 7 {
                    for x in x0..end {
                        img.put_pixel(x, y, Luma([45]));
                    }
                }
            }
        }
        img
    }

    #[test]
    fn mesure_les_barres_et_les_zones() {
        let scores = [Some(0.47), Some(0.42), Some(0.17), Some(0.43), Some(0.40)];
        let bars = read_bars(&sheet(&scores)).expect("barres lues");
        assert_eq!(bars.rows.len(), 5);
        for (row, expected) in bars.rows.iter().zip(scores) {
            let (score, _) = row.unwrap();
            assert!(
                (score - expected.unwrap()).abs() < 0.01,
                "{score} / {expected:?}"
            );
        }
        let levels: Vec<Level> = bars
            .rows
            .iter()
            .map(|r| Level::of_score(r.unwrap().0, bars.limits))
            .collect();
        assert_eq!(
            levels,
            [
                Level::Satisfaisant,
                Level::Satisfaisant,
                Level::ABesoins,
                Level::Satisfaisant,
                Level::Satisfaisant
            ]
        );
    }

    #[test]
    fn une_gelule_vide_reste_une_ligne() {
        // Français : « Pas d'évaluation possible » pour l'oral.
        let scores = [None, Some(0.5), Some(0.5), Some(0.6), Some(0.55), Some(0.3)];
        let reading = read_page(
            2,
            "ÉVALUATION NATIONALE FRANÇAIS".into(),
            Some(&sheet(&scores)),
        );
        assert_eq!(reading.subject, Some(Subject::Francais));
        assert_eq!(reading.problem, None);
        assert_eq!(reading.domains.len(), 6);
        assert_eq!(reading.domains[0].level, None);
        assert_eq!(reading.domains[5].level, Some(Level::Fragile));
        assert_eq!(reading.domains[1].level, Some(Level::Satisfaisant));
    }

    #[test]
    fn matiere_annee_et_eleve() {
        let text = "ÉVALUATION NATIONALE\nMATHÉMATIQUES 6\nAnnée scolaire 2026 - 2027\nLina ABROUK\n\
                    évaluation en mathématiques et en français";
        assert_eq!(subject_in(text), Some(Subject::Maths));
        assert_eq!(year_in(text).as_deref(), Some("2026-2027"));
        let students = [
            (1, "Lina", "Abrouk"),
            (2, "Léna", "Abrouk"),
            (3, "Lina", "Martin"),
        ];
        assert_eq!(find_student(text, students.iter().copied()), Some(1));
        assert_eq!(find_student("Personne", students.iter().copied()), None);
        assert_eq!(school_year("2026-12-09"), "2026-2027");
        assert_eq!(school_year("2027-03-01"), "2026-2027");
    }

    /// `CF_NATIONAL=fiche.pdf cargo test real_sheet -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_sheet() {
        let path = std::env::var("CF_NATIONAL").expect("CF_NATIONAL");
        let pages = read_pdf(&std::fs::read(path).unwrap()).unwrap();
        for page in pages {
            println!(
                "page {} {:?} {} {:?} douteux {:?}",
                page.page, page.subject, page.year, page.problem, page.doubtful
            );
            for d in page.domains {
                println!("  {:40} {:?} {:?}", d.name, d.score, d.level);
            }
        }
    }

    #[test]
    fn une_seule_fiche_par_matiere_et_par_annee() {
        let mut evals = Vec::new();
        attach(&mut evals, NationalEval::blank(Subject::Maths, "2026-2027"));
        attach(
            &mut evals,
            NationalEval::blank(Subject::Francais, "2026-2027"),
        );
        let mut again = NationalEval::blank(Subject::Maths, "2026-2027");
        again.domains[0].level = Some(Level::Fragile);
        attach(&mut evals, again);
        assert_eq!(evals.len(), 2);
        assert_eq!(
            latest(&evals, Subject::Maths).unwrap().domains[0].level,
            Some(Level::Fragile)
        );
    }

    #[test]
    fn niveaux_de_la_classe_par_domaine() {
        let mut a = NationalEval::blank(Subject::Maths, "2026-2027");
        a.domains[0].level = Some(Level::Fragile);
        let mut b = a.clone();
        b.domains[0].level = Some(Level::Satisfaisant);
        let c = NationalEval::blank(Subject::Maths, "2026-2027");
        let evals = [&a, &b, &c];
        assert_eq!(
            band_counts(&evals, 0),
            [
                (Some(Level::ABesoins), 0),
                (Some(Level::Fragile), 1),
                (Some(Level::Satisfaisant), 1),
                (None, 1)
            ]
        );
        assert_eq!(level_in(&a, 99), None);
        assert_eq!(domain_names(&evals, Subject::Maths)[0], "Automatismes");
        assert_eq!(domain_names(&[], Subject::Francais).len(), 6);
    }

    #[test]
    fn corriger_une_barre_ou_un_niveau() {
        let mut evals = vec![
            NationalEval::blank(Subject::Maths, "2025-2026"),
            NationalEval::blank(Subject::Maths, "2026-2027"),
        ];
        assert!(change_latest(
            &mut evals,
            Subject::Maths,
            1,
            Change::Score(0.25)
        ));
        let d = &evals[1].domains[1];
        assert_eq!((d.score, d.level), (Some(0.25), Some(Level::Fragile)));
        assert_eq!(evals[0].domains[1].level, None, "l'année passée reste");
        // Même niveau : la barre est gardée ; autre niveau : milieu de la zone.
        assert!(!change_latest(
            &mut evals,
            Subject::Maths,
            1,
            Change::Level(Some(Level::Fragile))
        ));
        assert_eq!(evals[1].domains[1].score, Some(0.25));
        assert!(change_latest(
            &mut evals,
            Subject::Maths,
            1,
            Change::Level(Some(Level::Satisfaisant))
        ));
        assert_eq!(
            evals[1].domains[1].score,
            Some(Level::Satisfaisant.middle())
        );
        assert!(change_latest(
            &mut evals,
            Subject::Maths,
            1,
            Change::Level(None)
        ));
        assert_eq!(evals[1].domains[1].score, None);
        assert!(!change_latest(
            &mut evals,
            Subject::Francais,
            0,
            Change::Score(0.5)
        ));
        assert!(!change_latest(
            &mut evals,
            Subject::Maths,
            40,
            Change::Score(0.5)
        ));
    }

    #[test]
    fn verification_d_un_import() {
        let mut reading = PageReading {
            page: 1,
            domains: NationalEval::blank(Subject::Maths, "").domains,
            ..Default::default()
        };
        assert!(!reading.readable());
        reading.domains[2].level = Some(Level::ABesoins);
        reading.set_subject(Subject::Maths);
        assert!(reading.readable());
        assert_eq!(reading.domains[2].level, Some(Level::ABesoins));
        reading.doubtful = vec![2];
        reading.set_subject(Subject::Francais);
        assert_eq!(reading.domains.len(), 6);
        assert!(reading.doubtful.is_empty() && !reading.readable());

        let pick = |student, subject| Pick {
            include: true,
            student,
            subject,
        };
        let one = pick(Some(1), Some(Subject::Maths));
        assert_eq!(
            import_notes(&reading, pick(None, None), &[], &[]),
            ["Élève non reconnu : choisissez-le."]
        );
        assert_eq!(
            import_notes(&reading, pick(Some(1), None), &[], &[]),
            ["Matière non reconnue : choisissez-la."]
        );
        assert!(import_notes(&reading, one, &[one, one], &[])[0].starts_with("Deux fiches"));
        assert_eq!(
            import_notes(&reading, one, &[one], &[(1, Subject::Maths)]),
            ["Remplacera les résultats déjà saisis."]
        );
        let off = Pick {
            include: false,
            ..one
        };
        assert!(import_notes(&reading, off, &[off], &[(1, Subject::Maths)]).is_empty());
        assert!(one.ready() && !off.ready() && !pick(Some(1), None).ready());
    }
}
