//! Fluence de lecture : textes à lire, passation chronométrée d'une minute,
//! score en mots correctement lus par minute (MCLM), un par trimestre.
//!
//! Convention de comptage : un mot est ce qui est écrit entre deux espaces
//! et contient au moins une lettre ou un chiffre (« l'enfant » et
//! « aujourd'hui » comptent pour un mot ; « — » ou « ! » seuls ne comptent pas).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) use crate::bulletin::PERIODS;

/// Durée d'une passation, comme dans les évaluations nationales.
pub(crate) const SECONDS: u32 = 60;

/// Un texte à faire lire, commun à toutes les classes.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct FluencyText {
    pub(crate) id: u64,
    pub(crate) title: String,
    /// Paragraphes séparés par une ligne vide.
    pub(crate) text: String,
}

impl FluencyText {
    pub(crate) fn word_count(&self) -> usize {
        words(&self.text).len()
    }
}

/// Une passation enregistrée pour un élève.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct Run {
    pub(crate) period: String,
    /// Date de la passation (AAAA-MM-JJ).
    pub(crate) date: String,
    #[serde(default)]
    pub(crate) text_id: u64,
    /// Titre du texte lu, gardé même si le texte est supprimé ensuite.
    pub(crate) text_title: String,
    /// Durée réelle de lecture (moins d'une minute si le texte est fini avant).
    pub(crate) seconds: u32,
    /// Mots lus jusqu'au dernier mot atteint, erreurs comprises.
    pub(crate) words_read: u32,
    pub(crate) errors: u32,
    /// Les mots mal lus, dans l'ordre du texte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) misread: Vec<String>,
}

impl Run {
    /// Compte une passation : `last` est l'indice du dernier mot lu ;
    /// les erreurs marquées au-delà ne comptent pas.
    pub(crate) fn new(
        period: &str,
        date: &str,
        text: &FluencyText,
        last: usize,
        errors: &BTreeSet<usize>,
        seconds: u32,
    ) -> Self {
        let words = words(&text.text);
        let last = last.min(words.len().saturating_sub(1));
        let misread: Vec<String> = errors
            .iter()
            .filter(|&&i| i <= last)
            .filter_map(|&i| words.get(i))
            .map(|w| bare(w))
            .collect();
        Self {
            period: period.to_owned(),
            date: date.to_owned(),
            text_id: text.id,
            text_title: text.title.clone(),
            seconds: seconds.max(1),
            words_read: if words.is_empty() { 0 } else { last as u32 + 1 },
            errors: misread.len() as u32,
            misread,
        }
    }

    pub(crate) fn correct(&self) -> u32 {
        self.words_read.saturating_sub(self.errors)
    }

    /// Mots correctement lus, ramenés à une minute (arrondi).
    pub(crate) fn wcpm(&self) -> u32 {
        if self.seconds == 0 {
            return 0;
        }
        (self.correct() * 60 + self.seconds / 2) / self.seconds
    }

    /// Part des mots lus qui l'ont été correctement, en pourcentage arrondi.
    pub(crate) fn accuracy(&self) -> u32 {
        if self.words_read == 0 {
            return 0;
        }
        (self.correct() * 100 + self.words_read / 2) / self.words_read
    }
}

/// Repères du programme de français du cycle 3 : mots correctement lus par
/// minute visés « en moyenne » en fin d'année (110 en CM1, 120 en CM2, 130 en 6e).
pub(crate) const END_OF_CM2: u32 = 120;
pub(crate) const END_OF_SIXTH: u32 = 130;

/// Un score au regard des repères du programme.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Benchmark {
    /// Objectif de fin de 6e atteint.
    Reached,
    /// En 6e : au-dessus du niveau de fin de CM2, en route vers 130.
    OnTrack,
    /// En 6e : sous le niveau attendu à l'entrée au collège.
    BelowEntry,
    /// Après la 6e : sous l'attendu de fin de cycle 3.
    Below,
}

impl Benchmark {
    /// `school_year` : 6 pour une classe de 6e, 5 pour une 5e… (inconnu : après la 6e).
    pub(crate) fn of(wcpm: u32, school_year: Option<u8>) -> Self {
        match (wcpm >= END_OF_SIXTH, school_year == Some(6)) {
            (true, _) => Self::Reached,
            (false, true) if wcpm >= END_OF_CM2 => Self::OnTrack,
            (false, true) => Self::BelowEntry,
            (false, false) => Self::Below,
        }
    }

    pub(crate) fn sentence(self) -> String {
        match self {
            Self::Reached => format!("Objectif de fin de 6e atteint ({END_OF_SIXTH} mots/min)."),
            Self::OnTrack => format!(
                "Au niveau de fin de CM2 ({END_OF_CM2} mots/min)\u{a0}; objectif de fin de 6e\u{a0}: {END_OF_SIXTH}."
            ),
            Self::BelowEntry => format!(
                "Sous le repère de fin de CM2 ({END_OF_CM2} mots/min) : le déchiffrage n'est pas \
                 encore automatique, la compréhension en pâtit."
            ),
            Self::Below => format!(
                "Sous l'objectif de fin de 6e ({END_OF_SIXTH} mots/min), attendu en fin de cycle 3."
            ),
        }
    }

    /// Score à surveiller.
    pub(crate) fn is_alert(self) -> bool {
        matches!(self, Self::BelowEntry | Self::Below)
    }
}

/// Le score de cette période, s'il existe.
pub(crate) fn find<'a>(runs: &'a [Run], period: &str) -> Option<&'a Run> {
    runs.iter().find(|r| r.period == period)
}

/// Range une passation : elle remplace celle de la même période.
pub(crate) fn record(runs: &mut Vec<Run>, run: Run) {
    runs.retain(|r| r.period != run.period);
    runs.push(run);
    runs.sort_by_key(|r| PERIODS.iter().position(|p| *p == r.period));
}

/// Le texte que la classe a lu à une période (le plus fréquent) : tous les
/// élèves doivent lire le même, sinon la médiane ne veut rien dire.
pub(crate) fn usual_text<'a>(runs: impl IntoIterator<Item = &'a Run>) -> Option<u64> {
    let mut counts = std::collections::BTreeMap::<u64, usize>::new();
    for run in runs {
        *counts.entry(run.text_id).or_default() += 1;
    }
    counts.into_iter().max_by_key(|&(_, n)| n).map(|(id, _)| id)
}

/// Médiane des scores (la moitié de la classe lit plus vite, l'autre moins).
pub(crate) fn median(mut values: Vec<u32>) -> Option<u32> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let n = values.len();
    Some(if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]).div_ceil(2)
    })
}

/// Trimestre probable d'après la date (AAAA-MM-JJ) : septembre à décembre,
/// janvier à mars, puis avril à l'été.
pub(crate) fn period_of(date: &str) -> &'static str {
    match date.get(5..7).and_then(|m| m.parse::<u32>().ok()) {
        Some(1..=3) => PERIODS[1],
        Some(4..=8) => PERIODS[2],
        _ => PERIODS[0],
    }
}

/// Un élément du texte affiché : un mot cliquable (avec son rang parmi les
/// mots comptés) ou une ponctuation isolée.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Token {
    pub(crate) text: String,
    pub(crate) word: Option<usize>,
}

/// Le texte en paragraphes de mots, numérotés à la suite.
pub(crate) fn paragraphs(text: &str) -> Vec<Vec<Token>> {
    let mut next = 0;
    text.split("\n\n")
        .map(|paragraph| {
            paragraph
                .split_whitespace()
                .map(|piece| {
                    let word = is_word(piece).then(|| {
                        next += 1;
                        next - 1
                    });
                    Token {
                        text: piece.to_owned(),
                        word,
                    }
                })
                .collect::<Vec<_>>()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// Les mots comptés, dans l'ordre.
pub(crate) fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().filter(|w| is_word(w)).collect()
}

fn is_word(piece: &str) -> bool {
    piece.chars().any(char::is_alphanumeric)
}

/// Le mot sans la ponctuation collée (« mer. » → « mer »).
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_owned()
}

/// Lit le texte d'un PDF, remis en paragraphes. Erreur si le PDF n'a pas
/// de texte (document scanné).
pub(crate) fn read_pdf(bytes: &[u8]) -> Result<String, String> {
    // La bibliothèque PDF peut paniquer sur un fichier mal formé.
    let raw = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes))
        .map_err(|_| "PDF illisible".to_owned())?
        .map_err(|e| format!("PDF illisible ({e})"))?;
    let text = clean_pdf_text(&raw);
    if words(&text).len() < 10 {
        return Err(
            "ce PDF ne contient pas de texte (document scanné ?) : collez le texte avec « Saisir un texte »"
                .into(),
        );
    }
    Ok(text)
}

/// Remet en paragraphes le texte tiré d'un PDF : lignes recollées, mots
/// coupés en fin de ligne réunis, numéros de page retirés.
pub(crate) fn clean_pdf_text(raw: &str) -> String {
    let raw = raw.replace(['\u{a0}', '\u{202f}', '\u{2009}'], " ");
    // (ligne, précédée d'une ligne vide)
    let mut lines: Vec<(String, bool)> = Vec::new();
    let mut blank = false;
    for line in raw.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank = true;
            continue;
        }
        if line.chars().all(|c| c.is_ascii_digit()) {
            // Numéro de page.
            blank = true;
            continue;
        }
        lines.push((line, blank));
        blank = false;
    }
    let mut paragraphs: Vec<String> = Vec::new();
    for (line, after_blank) in lines {
        let Some(current) = paragraphs.last_mut() else {
            paragraphs.push(line);
            continue;
        };
        if let Some(stem) = current.strip_suffix('-')
            && stem.chars().last().is_some_and(char::is_alphabetic)
            && line.chars().next().is_some_and(char::is_lowercase)
        {
            if !keeps_hyphen(stem, &line) {
                current.pop();
            }
            current.push_str(&line);
            continue;
        }
        if after_blank && starts_paragraph(current, &line) {
            paragraphs.push(line);
        } else {
            current.push(' ');
            current.push_str(&line);
        }
    }
    paragraphs.join("\n\n")
}

/// Une ligne précédée d'un blanc ouvre un paragraphe si la précédente finit
/// une phrase, ou si elle commence comme une phrase (majuscule, dialogue).
fn starts_paragraph(previous: &str, line: &str) -> bool {
    let ends = previous
        .trim_end()
        .ends_with(['.', '!', '?', '»', '…', ':', '"']);
    let opens = line
        .chars()
        .next()
        .is_some_and(|c| c.is_uppercase() || matches!(c, '«' | '—' | '–' | '-' | '"'));
    ends || opens
}

/// Mot coupé en fin de ligne : garde le trait d'union des mots composés
/// (« peut-/être », « dit-/il », « grand-/mère »), le retire sinon (« mar-/ches »).
fn keeps_hyphen(stem: &str, next: &str) -> bool {
    let before = stem
        .rsplit(' ')
        .next()
        .unwrap_or(stem)
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    let after = next
        .split([' ', '-'])
        .next()
        .unwrap_or(next)
        .trim_end_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    const AFTER: [&str; 22] = [
        "il", "ils", "elle", "elles", "on", "je", "tu", "nous", "vous", "le", "la", "les", "moi",
        "toi", "lui", "leur", "y", "en", "là", "ci", "même", "être",
    ];
    const BEFORE: [&str; 18] = [
        "grand", "grande", "peut", "demi", "mi", "semi", "arc", "avant", "après", "sous", "contre",
        "porte", "garde", "arrière", "beau", "belle", "petit", "petite",
    ];
    // « c'est-à-/dire », « a-t-/il » : la partie coupée a déjà un trait d'union.
    before.contains('-') || AFTER.contains(&after.as_str()) || BEFORE.contains(&before.as_str())
}

/// Propose comme titre un premier paragraphe court sans ponctuation finale,
/// et le retire du texte à lire.
pub(crate) fn split_title(text: &str) -> (Option<String>, String) {
    let mut parts = text.splitn(2, "\n\n");
    let first = parts.next().unwrap_or("").trim();
    let rest = parts.next().unwrap_or("").trim();
    let short = first.split_whitespace().count() <= 12;
    let sentence = first.ends_with(['.', '!', '?', '»', '…', ':']);
    if short && !sentence && !rest.is_empty() {
        (Some(first.to_owned()), rest.to_owned())
    } else {
        (None, text.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ce que `pdf-extract` renvoie pour un texte mis en page (paragraphes
    /// séparés par une ligne vide, numéro de page isolé).
    const FLOWING: &str = "\n\n1\n\nLe phare de l’île aux Mouettes\n\nChaque soir, Malo grimpait les cent douze marches du vieux phare. Son\ngrand-père l’attendait en haut.\n\nUn matin de novembre, une brume épaisse recouvrit la baie.\n\n2\n\n— Il faut rallumer la grande lampe ! cria-t-il.";

    /// Et pour des lignes posées une à une (une ligne vide après chacune),
    /// avec des mots coupés en fin de ligne.
    const LINE_BY_LINE: &str = "\n\nLe phare de l’île aux Mouettes\n\nChaque soir, Malo grimpait les cent douze mar-\n\nches du vieux phare. Son grand-père l’atten-\n\ndait en haut, une lampe à la main.\n\n« Écoute le vent, disait-il : il connaît toutes\n\nles histoires de la mer. » Un matin de novem-\n\nbre, une brume épaisse recouvrit la baie, peut-\n\nêtre la plus épaisse de l’année.\n 1";

    #[test]
    fn texte_de_pdf_remis_en_paragraphes() {
        let text = clean_pdf_text(FLOWING);
        assert_eq!(
            text,
            "Le phare de l’île aux Mouettes\n\n\
             Chaque soir, Malo grimpait les cent douze marches du vieux phare. Son grand-père l’attendait en haut.\n\n\
             Un matin de novembre, une brume épaisse recouvrit la baie.\n\n\
             — Il faut rallumer la grande lampe ! cria-t-il."
        );
        let (title, body) = split_title(&text);
        assert_eq!(title.as_deref(), Some("Le phare de l’île aux Mouettes"));
        assert!(body.starts_with("Chaque soir"));
    }

    #[test]
    fn mots_coupes_en_fin_de_ligne_recolles() {
        let text = clean_pdf_text(LINE_BY_LINE);
        assert_eq!(
            text,
            "Le phare de l’île aux Mouettes\n\n\
             Chaque soir, Malo grimpait les cent douze marches du vieux phare. Son grand-père l’attendait en haut, une lampe à la main.\n\n\
             « Écoute le vent, disait-il : il connaît toutes les histoires de la mer. » Un matin de novembre, une brume épaisse recouvrit la baie, peut-être la plus épaisse de l’année."
        );
        assert!(keeps_hyphen("a-t", "il partit"));
        assert!(keeps_hyphen("Ma grand", "mère"));
        assert!(!keeps_hyphen("la mai", "son"));
    }

    #[test]
    fn mots_comptes_sans_la_ponctuation_isolee() {
        let text = "« Écoute le vent ! » dit-il.\n\n— Aujourd’hui, l’enfant rit.";
        // Écoute, le, vent, dit-il. / Aujourd’hui, l’enfant, rit.
        assert_eq!(words(text).len(), 7);
        let p = paragraphs(text);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0][0].word, None); // «
        assert_eq!(p[0][1].word, Some(0)); // Écoute
        assert_eq!(p[1][0].word, None); // —
        assert_eq!(p[1][1].word, Some(4)); // Aujourd’hui,
    }

    fn text() -> FluencyText {
        FluencyText {
            id: 4,
            title: "Le phare".into(),
            text: "Chaque soir, Malo grimpait les cent douze marches du vieux phare.".into(),
        }
    }

    #[test]
    fn score_en_mots_correctement_lus_par_minute() {
        // Lu jusqu'à « marches » (8e mot, rang 7), « grimpait » et « douze »
        // mal lus ; une erreur marquée après le dernier mot lu ne compte pas.
        let errors = BTreeSet::from([3, 6, 9]);
        let run = Run::new("Trimestre 1", "2026-10-05", &text(), 7, &errors, 60);
        assert_eq!((run.words_read, run.errors, run.correct()), (8, 2, 6));
        assert_eq!(run.misread, ["grimpait", "douze"]);
        assert_eq!(run.wcpm(), 6);
        assert_eq!(run.accuracy(), 75);
        // Texte fini en 40 s : le score est ramené à la minute.
        let all = Run::new(
            "Trimestre 1",
            "2026-10-05",
            &text(),
            99,
            &BTreeSet::new(),
            40,
        );
        assert_eq!((all.words_read, all.wcpm(), all.accuracy()), (11, 17, 100));
    }

    #[test]
    fn un_score_par_trimestre() {
        let mut runs = Vec::new();
        let at = |period: &str, last| {
            Run::new(period, "2026-01-10", &text(), last, &BTreeSet::new(), 60)
        };
        record(&mut runs, at("Trimestre 2", 8));
        record(&mut runs, at("Trimestre 1", 4));
        record(&mut runs, at("Trimestre 2", 10));
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].period, "Trimestre 1");
        assert_eq!(find(&runs, "Trimestre 2").map(Run::wcpm), Some(11));
        assert_eq!(median(vec![90, 120, 100]), Some(100));
        assert_eq!(median(vec![90, 101]), Some(96));
        assert_eq!(median(vec![]), None);
        assert_eq!(period_of("2026-10-05"), "Trimestre 1");
        assert_eq!(period_of("2027-02-01"), "Trimestre 2");
        assert_eq!(period_of("2027-05-20"), "Trimestre 3");
    }

    #[test]
    fn la_classe_garde_le_texte_deja_lu_ce_trimestre() {
        let text = |id| FluencyText {
            id,
            title: format!("Texte {id}"),
            text: "Un deux trois quatre.".into(),
        };
        let run = |id| {
            Run::new(
                "Trimestre 1",
                "2026-10-05",
                &text(id),
                3,
                &BTreeSet::new(),
                60,
            )
        };
        let runs = [run(2), run(5), run(2)];
        assert_eq!(usual_text(&runs), Some(2));
        assert_eq!(usual_text(&[]), None);
    }

    #[test]
    fn reperes_du_programme_selon_le_niveau_de_la_classe() {
        assert_eq!(Benchmark::of(131, Some(6)), Benchmark::Reached);
        assert_eq!(Benchmark::of(130, Some(5)), Benchmark::Reached);
        assert_eq!(Benchmark::of(125, Some(6)), Benchmark::OnTrack);
        assert_eq!(Benchmark::of(119, Some(6)), Benchmark::BelowEntry);
        assert_eq!(Benchmark::of(125, Some(5)), Benchmark::Below);
        assert_eq!(Benchmark::of(125, None), Benchmark::Below);
        assert!(Benchmark::of(100, Some(6)).is_alert());
        assert!(!Benchmark::of(125, Some(6)).is_alert());
    }
}
