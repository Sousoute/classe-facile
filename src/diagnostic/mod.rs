//! Évaluation diagnostique de début de 6e : six épreuves passées sur les PC
//! de la salle (portail), corrigées ici, lues en niveaux de maîtrise.
//!
//! Les attendus sont ceux de la fin de CM2 (programme du cycle 3) : en
//! septembre, on vérifie ce qui doit être acquis en entrant en 6e.
//! Les réponses brutes sont gardées ; les scores sont recalculés à la
//! lecture, si bien qu'une clé de correction rectifiée s'applique à tous.
pub(crate) use crate::national::Level;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod content;
mod dictation;
mod records;
#[cfg(test)]
mod tests;

pub(crate) use content::default_tasks;
pub(crate) use dictation::{dictation_marks, words};
pub(crate) use records::{carry_results, record_result};

/// Les six épreuves, dans l'ordre conseillé de passation.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub(crate) enum TaskKind {
    Oral,
    Reading,
    Vocabulary,
    Language,
    Dictation,
    Writing,
}

impl TaskKind {
    #[cfg(test)]
    pub(crate) const ALL: [TaskKind; 6] = [
        TaskKind::Oral,
        TaskKind::Reading,
        TaskKind::Vocabulary,
        TaskKind::Language,
        TaskKind::Dictation,
        TaskKind::Writing,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            TaskKind::Oral => "Compréhension de l’oral",
            TaskKind::Reading => "Compréhension de l’écrit",
            TaskKind::Vocabulary => "Vocabulaire",
            TaskKind::Language => "Grammaire et conjugaison",
            TaskKind::Dictation => "Dictée",
            TaskKind::Writing => "Production d’écrit",
        }
    }

    /// Nom court, pour les tableaux.
    pub(crate) fn short(self) -> &'static str {
        match self {
            TaskKind::Oral => "Oral",
            TaskKind::Reading => "Lecture",
            TaskKind::Vocabulary => "Vocabulaire",
            TaskKind::Language => "Langue",
            TaskKind::Dictation => "Dictée",
            TaskKind::Writing => "Écrit",
        }
    }

    /// Durée indicative, en minutes.
    pub(crate) fn minutes(self) -> u32 {
        match self {
            TaskKind::Oral => 15,
            TaskKind::Reading => 25,
            TaskKind::Vocabulary => 10,
            TaskKind::Language => 20,
            TaskKind::Dictation => 15,
            TaskKind::Writing => 30,
        }
    }

    /// Épreuve à choix multiples (corrigée automatiquement, question par question).
    pub(crate) fn is_quiz(self) -> bool {
        matches!(
            self,
            TaskKind::Oral | TaskKind::Reading | TaskKind::Vocabulary | TaskKind::Language
        )
    }

    /// Compétences évaluées par l'épreuve.
    pub(crate) fn skills(self) -> &'static [Skill] {
        use Skill::*;
        match self {
            TaskKind::Oral => &[OralExplicit, OralSequence, OralInference],
            TaskKind::Reading => &[ReadExplicit, ReadInference, ReadReference],
            TaskKind::Vocabulary => &[VocabContext, VocabRelations, VocabMorphology],
            TaskKind::Language => &[WordClasses, Functions, Conjugation],
            TaskKind::Dictation => &[
                Lexical,
                NounAgreement,
                VerbAgreement,
                VerbForms,
                Homophones,
            ],
            TaskKind::Writing => &[],
        }
    }
}

/// Compétence évaluée, rattachée aux attendus de fin de CM2.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub(crate) enum Skill {
    OralExplicit,
    OralSequence,
    OralInference,
    ReadExplicit,
    ReadInference,
    ReadReference,
    VocabContext,
    VocabRelations,
    VocabMorphology,
    WordClasses,
    Functions,
    Conjugation,
    Lexical,
    NounAgreement,
    VerbAgreement,
    VerbForms,
    Homophones,
}

impl Skill {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Skill::OralExplicit => "Repérer et retenir les informations importantes",
            Skill::OralSequence => "Suivre l’enchaînement des événements",
            Skill::OralInference => "Interpréter : faire des inférences",
            Skill::ReadExplicit => "Prélever les informations explicites",
            Skill::ReadInference => "Faire des inférences",
            Skill::ReadReference => "Suivre les reprises (pronoms, substituts)",
            Skill::VocabContext => "Sens d’un mot selon le contexte",
            Skill::VocabRelations => "Synonymes, contraires, mots génériques",
            Skill::VocabMorphology => "Familles de mots, préfixes, suffixes",
            Skill::WordClasses => "Classes de mots",
            Skill::Functions => "Fonctions dans la phrase",
            Skill::Conjugation => "Conjugaison et valeur des temps",
            Skill::Lexical => "Orthographe lexicale",
            Skill::NounAgreement => "Accords du nom et de l’adjectif",
            Skill::VerbAgreement => "Accord du verbe avec le sujet",
            Skill::VerbForms => "Terminaisons verbales (-é, -er, -ait, passé simple)",
            Skill::Homophones => "Homophones grammaticaux",
        }
    }

    /// Piste de travail pour un groupe de besoin.
    pub(crate) fn remedy(self) -> &'static str {
        match self {
            Skill::OralExplicit | Skill::ReadExplicit => {
                "Questionner avant de lire ou d’écouter (« cherche qui, où, quand »), puis faire \
                 reformuler le texte avec ses mots : on retient ce qu’on a dû redire."
            }
            Skill::OralSequence => {
                "Remettre des images ou des phrases dans l’ordre, raconter l’histoire à un \
                 camarade avec des connecteurs (d’abord, ensuite, finalement)."
            }
            Skill::OralInference | Skill::ReadInference => {
                "Enseigner explicitement l’inférence : « le texte ne le dit pas, comment le \
                 sait-on ? » ; justifier chaque réponse par un indice du texte."
            }
            Skill::ReadReference => {
                "Surligner les reprises d’un même personnage d’une couleur, et faire dire à \
                 chaque pronom qui il remplace."
            }
            Skill::VocabContext => {
                "Travailler la polysémie en contexte : un mot, plusieurs phrases, plusieurs \
                 sens ; carnets de mots réemployés à l’oral et à l’écrit."
            }
            Skill::VocabRelations => {
                "Classer des mots (générique et spécifiques), chercher synonymes et contraires \
                 en contexte, avec réemploi immédiat."
            }
            Skill::VocabMorphology => {
                "Construire des familles de mots et décomposer (préfixe, radical, suffixe) : \
                 c’est aussi un appui pour l’orthographe."
            }
            Skill::WordClasses | Skill::Functions => {
                "Manipuler la phrase (déplacer, remplacer, supprimer) plutôt qu’apprendre des \
                 définitions ; quelques minutes chaque jour, avec retour immédiat."
            }
            Skill::Conjugation => {
                "Réviser les verbes fréquents en récupération espacée (ardoise, flash-cards), \
                 plutôt qu’en relecture des tableaux."
            }
            Skill::Lexical => {
                "Mémoriser quelques mots fréquents par semaine par copie différée et \
                 rappel espacé ; s’appuyer sur les familles de mots."
            }
            Skill::NounAgreement | Skill::VerbAgreement => {
                "Chaîne d’accords fléchée en relecture, une seule cible à la fois ; dictées \
                 courtes négociées à deux, justifiées à voix haute."
            }
            Skill::VerbForms => {
                "Procédure de remplacement (vendre / vendu, il vendait) systématisée, puis \
                 automatisée par des exercices courts et fréquents."
            }
            Skill::Homophones => {
                "Remplacer pour choisir (avait pour a, était pour est, là-bas pour là), en \
                 rituel quotidien bref."
            }
        }
    }
}

/// Une question à choix multiples. Les choix sont mélangés pour chaque
/// élève (voisins de PC), la clé reste celle de la liste d'origine.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Item {
    pub(crate) prompt: String,
    pub(crate) choices: Vec<String>,
    pub(crate) correct: usize,
    pub(crate) skill: Skill,
    /// Question lue par l'enseignant (enregistrement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio: Option<String>,
}

/// Un segment de la dictée, enregistré par l'enseignant.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct Segment {
    pub(crate) text: String,
    /// Points évalués : rang du mot dans le segment → compétence.
    /// Les mots sans étiquette sont corrigés mais ne comptent pas.
    #[serde(default)]
    pub(crate) tags: BTreeMap<usize, Skill>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio: Option<String>,
}

/// Critère de la grille de production d'écrit.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Criterion {
    pub(crate) name: String,
    /// Ce qu'on regarde (aide à la correction).
    #[serde(default)]
    pub(crate) detail: String,
}

/// Une épreuve. Commune à toutes les classes de 6e.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Task {
    pub(crate) kind: TaskKind,
    pub(crate) title: String,
    /// Consigne affichée à l'élève avant de commencer.
    #[serde(default)]
    pub(crate) instructions: String,
    /// Oral : le texte que lit l'enseignant (jamais envoyé aux élèves).
    /// Lecture : le texte à lire. Écrit : le sujet.
    #[serde(default)]
    pub(crate) text: String,
    /// Oral : le texte enregistré. Dictée : la lecture intégrale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) segments: Vec<Segment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) criteria: Vec<Criterion>,
    /// Écrit : longueur attendue, en mots (indication pour l'élève).
    #[serde(default)]
    pub(crate) min_words: u32,
}

/// Écoutes permises du texte de l'épreuve orale.
pub(crate) const ORAL_LISTENS: u32 = 2;
/// Écoutes permises de chaque segment de la dictée.
pub(crate) const SEGMENT_LISTENS: u32 = 2;

impl Task {
    /// Ce qui manque pour ouvrir l'épreuve aux élèves (vide : prête).
    pub(crate) fn missing(&self) -> Vec<String> {
        let mut missing = Vec::new();
        let blank = self.text.trim().is_empty();
        match self.kind {
            TaskKind::Oral if self.audio.is_none() => {
                missing.push("l’enregistrement du texte".to_owned());
            }
            TaskKind::Dictation => {
                if self.audio.is_none() {
                    missing.push("la lecture intégrale".to_owned());
                }
                let silent = self.segments.iter().filter(|s| s.audio.is_none()).count();
                if silent > 0 {
                    missing.push(format!(
                        "{silent} segment{} à enregistrer",
                        if silent > 1 { "s" } else { "" }
                    ));
                }
                if self.segments.is_empty() {
                    missing.push("le texte de la dictée".to_owned());
                }
            }
            TaskKind::Writing if blank => missing.push("le sujet".to_owned()),
            TaskKind::Reading if blank => missing.push("le texte à lire".to_owned()),
            _ => {}
        }
        if self.kind.is_quiz() && self.items.is_empty() {
            missing.push("des questions".to_owned());
        }
        missing
    }

    pub(crate) fn ready(&self) -> bool {
        self.missing().is_empty()
    }
}

/// Les épreuves du kit, dans l'ordre, complétées par le contenu par
/// défaut si l'une manque (fichier ancien ou abîmé).
pub(crate) fn ensure_tasks(tasks: &mut Vec<Task>) {
    let defaults = default_tasks();
    let mut seen = std::collections::HashSet::new();
    tasks.retain(|t| seen.insert(t.kind));
    for task in defaults {
        if !tasks.iter().any(|t| t.kind == task.kind) {
            tasks.push(task);
        }
    }
    tasks.sort_by_key(|t| t.kind);
}

/// Résultat d'un élève à une épreuve : ses réponses brutes, et pour
/// l'écrit l'évaluation de l'enseignant.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct TaskResult {
    pub(crate) kind: TaskKind,
    /// Secondes depuis 1970.
    pub(crate) submitted_at: u64,
    /// Temps passé sur l'épreuve, en secondes (mesuré par la page).
    #[serde(default)]
    pub(crate) seconds: u32,
    /// Choix d'origine retenus ; `None` : « Je ne sais pas ».
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) choices: Vec<Option<usize>>,
    /// Dictée : ce que l'élève a tapé, segment par segment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) segments: Vec<String>,
    /// Production d'écrit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) text: String,
    /// Écrit : niveau par critère, donné par l'enseignant.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) grid: Vec<Option<Level>>,
    /// Dictée : corrections de l'enseignant (rang du mot dans la dictée →
    /// juste ou faux), quand l'alignement automatique se trompe.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) corrections: BTreeMap<usize, bool>,
}

impl TaskResult {
    pub(crate) fn new(kind: TaskKind, submitted_at: u64) -> Self {
        Self {
            kind,
            submitted_at,
            seconds: 0,
            choices: Vec::new(),
            segments: Vec::new(),
            text: String::new(),
            grid: Vec::new(),
            corrections: BTreeMap::new(),
        }
    }
}

/// Résultat d'un élève à une épreuve, s'il l'a passée.
pub(crate) fn result_of(results: &[TaskResult], kind: TaskKind) -> Option<&TaskResult> {
    results.iter().find(|r| r.kind == kind)
}

/// Réussite à une compétence.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SkillScore {
    pub(crate) skill: Skill,
    pub(crate) right: usize,
    pub(crate) total: usize,
}

/// En dessous, une compétence n'a pas assez de questions pour être située.
pub(crate) const MIN_ITEMS: usize = 3;

impl SkillScore {
    pub(crate) fn ratio(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.right as f32 / self.total as f32
        }
    }
    /// Niveau, s'il y a assez de questions pour le dire.
    pub(crate) fn level(&self) -> Option<Level> {
        (self.total >= MIN_ITEMS).then(|| level_of(self.ratio()))
    }
}

/// Moins de la moitié : à besoins ; 80 % et plus : satisfaisant.
pub(crate) fn level_of(ratio: f32) -> Level {
    if ratio < 0.5 {
        Level::ABesoins
    } else if ratio < 0.8 {
        Level::Fragile
    } else {
        Level::Satisfaisant
    }
}

/// Correction d'une épreuve.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Outcome {
    pub(crate) skills: Vec<SkillScore>,
    /// Réussite globale ; `None` : écrit pas encore évalué.
    pub(crate) ratio: Option<f32>,
    /// Questions à choix : réponses « Je ne sais pas ».
    pub(crate) unknown: usize,
}

impl Outcome {
    pub(crate) fn level(&self) -> Option<Level> {
        self.ratio.map(level_of)
    }
}

/// Corrige une épreuve avec la clé actuelle.
pub(crate) fn outcome(task: &Task, result: &TaskResult) -> Outcome {
    match task.kind {
        kind if kind.is_quiz() => quiz_outcome(task, result),
        TaskKind::Dictation => dictation::outcome(task, result),
        _ => writing_outcome(task, result),
    }
}

fn quiz_outcome(task: &Task, result: &TaskResult) -> Outcome {
    let mut skills: Vec<SkillScore> = Vec::new();
    let mut right_total = 0;
    let mut unknown = 0;
    for (index, item) in task.items.iter().enumerate() {
        let answer = result.choices.get(index).copied().flatten();
        let right = answer == Some(item.correct);
        if result.choices.get(index).is_some_and(Option::is_none) {
            unknown += 1;
        }
        right_total += usize::from(right);
        match skills.iter_mut().find(|s| s.skill == item.skill) {
            Some(score) => {
                score.total += 1;
                score.right += usize::from(right);
            }
            None => skills.push(SkillScore {
                skill: item.skill,
                right: usize::from(right),
                total: 1,
            }),
        }
    }
    skills.sort_by_key(|s| s.skill);
    Outcome {
        skills,
        ratio: (!task.items.is_empty()).then(|| right_total as f32 / task.items.len() as f32),
        unknown,
    }
}

/// Valeur d'un niveau de la grille, pour la moyenne.
fn level_value(level: Level) -> f32 {
    match level {
        Level::ABesoins => 0.0,
        Level::Fragile => 0.5,
        Level::Satisfaisant => 1.0,
    }
}

fn writing_outcome(task: &Task, result: &TaskResult) -> Outcome {
    let levels = task
        .criteria
        .iter()
        .enumerate()
        .map(|(i, _)| result.grid.get(i).copied().flatten())
        .collect::<Option<Vec<_>>>();
    Outcome {
        skills: Vec::new(),
        ratio: levels
            .filter(|l| !l.is_empty())
            .map(|l| l.iter().map(|&x| level_value(x)).sum::<f32>() / l.len() as f32),
        unknown: 0,
    }
}

/// Nombre de mots d'une production.
pub(crate) fn word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Ordre d'affichage des choix d'une question pour un élève : toujours le
/// même pour lui (une page rechargée ne change rien), différent de son
/// voisin. `order[position affichée] = choix d'origine`.
pub(crate) fn choice_order(student: u64, kind: TaskKind, item: usize, len: usize) -> Vec<usize> {
    let mut state = student
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((kind as u64) << 32)
        .wrapping_add(item as u64);
    let mut next = || {
        // splitmix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut order: Vec<usize> = (0..len).collect();
    for i in (1..len).rev() {
        let j = (next() % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order
}

/// Repère du programme en fin de CM1 : en dessous, en entrant en 6e, la
/// lecture a plus d'un an de retard et n'est pas automatisée.
pub(crate) const DECODING_ALERT: u32 = 110;

/// Profil de lecteur, d'après le modèle simple de la lecture : comprendre
/// un texte écrit, c'est décoder (fluence) et comprendre la langue (oral).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ReaderProfile {
    /// Ni le décodage ni la compréhension orale ne font obstacle.
    Fluent,
    /// Comprend ce qu'il entend, mais décode lentement.
    Decoding,
    /// Décode correctement, mais comprend mal même à l'oral.
    Comprehension,
    /// Les deux à la fois.
    Both,
}

impl ReaderProfile {
    pub(crate) fn of(wcpm: u32, oral: f32) -> Self {
        match (wcpm < DECODING_ALERT, oral < 0.5) {
            (false, false) => Self::Fluent,
            (true, false) => Self::Decoding,
            (false, true) => Self::Comprehension,
            (true, true) => Self::Both,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Fluent => "Lecteur sans obstacle majeur",
            Self::Decoding => "Décodage à automatiser",
            Self::Comprehension => "Compréhension à construire",
            Self::Both => "Difficultés cumulées",
        }
    }

    pub(crate) fn advice(self) -> &'static str {
        match self {
            Self::Fluent => {
                "Décodage et compréhension orale suffisants : si la compréhension de l’écrit \
                 reste faible, enseigner les stratégies de lecture (se poser des questions, \
                 reformuler, vérifier qu’on a compris)."
            }
            Self::Decoding => {
                "Comprend bien ce qu’il ou elle entend : la difficulté vient du décodage, qui \
                 accapare l’attention. Lecture répétée quotidienne (même texte, chronométré), \
                 lecture en binôme, textes enregistrés en appui."
            }
            Self::Comprehension => {
                "Lit assez vite mais comprend difficilement, même à l’oral : travailler le \
                 vocabulaire, les inférences et le rappel de récit, d’abord à l’oral, avec \
                 des textes lus par l’adulte."
            }
            Self::Both => {
                "Décodage lent et compréhension orale fragile : à signaler à l’équipe \
                 (PPRE, échange avec la famille, bilan à envisager)."
            }
        }
    }

    pub(crate) fn is_alert(self) -> bool {
        self != Self::Fluent
    }
}

/// Profil de lecteur d'un élève : fluence de début d'année (première
/// passation) croisée avec l'épreuve orale. `None` s'il manque l'une des deux.
pub(crate) fn reader_profile(
    tasks: &[Task],
    results: &[TaskResult],
    first_wcpm: Option<u32>,
) -> Option<ReaderProfile> {
    let oral = tasks.iter().find(|t| t.kind == TaskKind::Oral)?;
    let ratio = outcome(oral, result_of(results, TaskKind::Oral)?).ratio?;
    Some(ReaderProfile::of(first_wcpm?, ratio))
}
