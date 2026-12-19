//! Correction de la dictée : chaque segment tapé est aligné mot à mot sur
//! le segment attendu (distance d'édition sur les mots), puis les points
//! évalués sont comptés par compétence.
use super::*;

/// Un mot de la dictée, corrigé.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct WordMark {
    /// Rang du mot dans toute la dictée (clé des corrections de l'enseignant).
    pub(crate) index: usize,
    /// Le mot attendu, tel qu'il est écrit dans le texte.
    pub(crate) expected: String,
    /// Ce que l'élève a écrit à sa place (`None` : mot oublié).
    pub(crate) typed: Option<String>,
    pub(crate) skill: Option<Skill>,
    pub(crate) right: bool,
    /// Jugement de l'enseignant, qui remplace la correction automatique.
    pub(crate) overridden: bool,
}

/// Les mots d'un texte, sans la ponctuation qui les entoure. Les
/// apostrophes typographiques sont ramenées à l'apostrophe droite, et une
/// espace tapée après une apostrophe (« l' arbre ») est ignorée.
pub(crate) fn words(text: &str) -> Vec<String> {
    let text = text.replace(['’', 'ʼ', '`'], "'").replace("' ", "'");
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Forme comparée : sans majuscules, « oe » et « œ » confondus (le clavier
/// ne propose pas toujours la ligature).
fn folded(word: &str) -> String {
    word.to_lowercase().replace('œ', "oe").replace('æ', "ae")
}

pub(crate) fn same(expected: &str, typed: &str) -> bool {
    folded(expected) == folded(typed)
}

/// Ressemblance de deux mots, de 0 à 1 (distance d'édition sur les lettres).
fn likeness(a: &str, b: &str) -> f32 {
    let a: Vec<char> = folded(a).chars().collect();
    let b: Vec<char> = folded(b).chars().collect();
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current.push(
                (previous[j] + cost)
                    .min(previous[j + 1] + 1)
                    .min(current[j] + 1),
            );
        }
        previous = current;
    }
    1.0 - previous[b.len()] as f32 / longest as f32
}

/// Pour chaque mot attendu, le mot tapé qui lui correspond (ou rien).
/// Remplacer un mot coûte moins que l'oublier puis en ajouter un autre, et
/// d'autant moins qu'il lui ressemble : « cheveaux » s'aligne sur « chevaux ».
pub(crate) fn align(expected: &[String], typed: &[String]) -> Vec<Option<String>> {
    let (n, m) = (expected.len(), typed.len());
    let substitution = |i: usize, j: usize| {
        if same(&expected[i], &typed[j]) {
            0.0
        } else {
            1.5 - 0.5 * likeness(&expected[i], &typed[j])
        }
    };
    // cost[i][j] : aligner expected[i..] sur typed[j..].
    let mut cost = vec![vec![0.0f32; m + 1]; n + 1];
    for i in (0..=n).rev() {
        for j in (0..=m).rev() {
            cost[i][j] = match (i < n, j < m) {
                (false, false) => 0.0,
                (true, false) => cost[i + 1][j] + 1.0,
                (false, true) => cost[i][j + 1] + 1.0,
                (true, true) => (substitution(i, j) + cost[i + 1][j + 1])
                    .min(cost[i + 1][j] + 1.0)
                    .min(cost[i][j + 1] + 1.0),
            };
        }
    }
    let mut out = Vec::with_capacity(n);
    let (mut i, mut j) = (0, 0);
    while i < n {
        if j < m && (cost[i][j] - (substitution(i, j) + cost[i + 1][j + 1])).abs() < 1e-4 {
            out.push(Some(typed[j].clone()));
            i += 1;
            j += 1;
        } else if (cost[i][j] - (cost[i + 1][j] + 1.0)).abs() < 1e-4 || j >= m {
            out.push(None);
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Les mots de la dictée corrigés, segment par segment.
pub(crate) fn dictation_marks(task: &Task, result: &TaskResult) -> Vec<Vec<WordMark>> {
    let mut index = 0;
    task.segments
        .iter()
        .enumerate()
        .map(|(n, segment)| {
            let expected = words(&segment.text);
            let typed = words(result.segments.get(n).map_or("", String::as_str));
            let aligned = align(&expected, &typed);
            expected
                .into_iter()
                .zip(aligned)
                .enumerate()
                .map(|(rank, (word, typed))| {
                    let automatic = typed.as_deref().is_some_and(|t| same(&word, t));
                    let teacher = result.corrections.get(&index).copied();
                    let mark = WordMark {
                        index,
                        right: teacher.unwrap_or(automatic),
                        overridden: teacher.is_some_and(|t| t != automatic),
                        expected: word,
                        typed,
                        skill: segment.tags.get(&rank).copied(),
                    };
                    index += 1;
                    mark
                })
                .collect()
        })
        .collect()
}

/// Réussite par compétence (points évalués) ; la réussite globale est la
/// moyenne des compétences, pour que les accords pèsent autant que les mots
/// faciles, plus nombreux.
pub(super) fn outcome(task: &Task, result: &TaskResult) -> Outcome {
    let mut skills: Vec<SkillScore> = Vec::new();
    for mark in dictation_marks(task, result).iter().flatten() {
        let Some(skill) = mark.skill else { continue };
        match skills.iter_mut().find(|s| s.skill == skill) {
            Some(score) => {
                score.total += 1;
                score.right += usize::from(mark.right);
            }
            None => skills.push(SkillScore {
                skill,
                right: usize::from(mark.right),
                total: 1,
            }),
        }
    }
    skills.sort_by_key(|s| s.skill);
    let ratio = (!skills.is_empty())
        .then(|| skills.iter().map(SkillScore::ratio).sum::<f32>() / skills.len() as f32);
    Outcome {
        skills,
        ratio,
        unknown: 0,
    }
}
