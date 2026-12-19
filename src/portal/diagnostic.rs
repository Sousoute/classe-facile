//! Évaluation diagnostique sur le portail : l'élève reçoit une épreuve
//! entière (sans la clé), la passe à son rythme et envoie sa copie une
//! seule fois. Les choix sont mélangés différemment pour chaque élève.
use super::*;
use crate::diagnostic::{ORAL_LISTENS, SEGMENT_LISTENS, choice_order};

/// Longueur maximale d'un segment de dictée tapé.
const MAX_SEGMENT_CHARS: usize = 400;
/// Longueur maximale d'une production d'écrit.
const MAX_TEXT_CHARS: usize = 15_000;

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct DiagSummary {
    pub(crate) kind: TaskKind,
    label: &'static str,
    title: String,
    minutes: u32,
    pub(crate) done: bool,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct DiagHome {
    name: String,
    class: String,
    pub(crate) tasks: Vec<DiagSummary>,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct DiagItemView {
    prompt: String,
    /// Dans l'ordre propre à l'élève.
    pub(crate) choices: Vec<String>,
    /// Question lue par l'enseignant.
    audio: bool,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct DiagTaskView {
    kind: TaskKind,
    label: &'static str,
    title: String,
    instructions: String,
    minutes: u32,
    /// Texte à lire (lecture) ou sujet (écrit) ; jamais le texte de l'oral.
    text: Option<String>,
    /// Texte enregistré (oral) ou lecture intégrale (dictée).
    audio: bool,
    listens: u32,
    pub(crate) items: Vec<DiagItemView>,
    /// Dictée : nombre de segments.
    segments: usize,
    segment_listens: u32,
    min_words: u32,
}

/// Nature de l'épreuve lue dans une requête (« Oral », « Dictation »…).
pub(crate) fn parse_kind(text: &str) -> Option<TaskKind> {
    serde_json::from_value(serde_json::Value::String(text.to_owned())).ok()
}

impl PortalState {
    pub(super) fn diag_done(&self, class: &PortalClass, student: u64, kind: TaskKind) -> bool {
        class.diagnostic_done.contains(&(student, kind))
            || self.diag_pending.contains(&(student, kind))
    }

    /// L'enseignant efface une copie : l'élève peut repasser l'épreuve.
    pub(crate) fn forget_diagnostic(&mut self, student: u64, kind: TaskKind) {
        self.diag_pending.remove(&(student, kind));
    }

    /// Épreuve ouverte à la classe de l'élève et pas encore rendue.
    fn open_task(&self, token: &str, kind: TaskKind) -> Result<(u64, &Task), PortalError> {
        let student = self.session_student(token)?;
        let Some(class) = self.class_of(student) else {
            return fail(401, "Élève introuvable : reconnecte-toi.");
        };
        let Some(task) = class.diagnostic.iter().find(|t| t.kind == kind) else {
            return fail(404, "Cette épreuve n’est pas ouverte pour ta classe.");
        };
        if self.diag_done(class, student, kind) {
            return fail(409, "Tu as déjà fait cette épreuve.");
        }
        Ok((student, task))
    }

    pub(crate) fn diag_home(&self, token: &str) -> Result<DiagHome, PortalError> {
        let student = self.session_student(token)?;
        let Some(class) = self.class_of(student) else {
            return fail(401, "Élève introuvable : reconnecte-toi.");
        };
        let name = class
            .students
            .iter()
            .find(|s| s.0 == student)
            .map(|s| s.1.clone())
            .unwrap_or_default();
        Ok(DiagHome {
            name,
            class: class.name.clone(),
            tasks: class
                .diagnostic
                .iter()
                .map(|t| DiagSummary {
                    kind: t.kind,
                    label: t.kind.label(),
                    title: t.title.clone(),
                    minutes: t.kind.minutes(),
                    done: self.diag_done(class, student, t.kind),
                })
                .collect(),
        })
    }

    pub(crate) fn diag_task(
        &self,
        token: &str,
        kind: TaskKind,
    ) -> Result<DiagTaskView, PortalError> {
        let (student, task) = self.open_task(token, kind)?;
        let has = |path: &Option<String>| {
            path.as_deref()
                .is_some_and(|p| std::path::Path::new(p).is_file())
        };
        Ok(DiagTaskView {
            kind,
            label: kind.label(),
            title: task.title.clone(),
            instructions: task.instructions.clone(),
            minutes: kind.minutes(),
            text: matches!(kind, TaskKind::Reading | TaskKind::Writing).then(|| task.text.clone()),
            audio: has(&task.audio),
            listens: ORAL_LISTENS,
            items: task
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| DiagItemView {
                    prompt: item.prompt.clone(),
                    choices: choice_order(student, kind, i, item.choices.len())
                        .into_iter()
                        .map(|c| item.choices[c].clone())
                        .collect(),
                    audio: has(&item.audio),
                })
                .collect(),
            segments: task.segments.len(),
            segment_listens: SEGMENT_LISTENS,
            min_words: task.min_words,
        })
    }

    /// Enregistrement d'une épreuve en cours : « support » (texte, lecture
    /// intégrale), « item-3 » (question), « segment-2 » (dictée).
    pub(crate) fn diag_audio(&self, token: &str, kind: TaskKind, clip: &str) -> Option<String> {
        let (_, task) = self.open_task(token, kind).ok()?;
        let number = |prefix: &str| clip.strip_prefix(prefix)?.parse::<usize>().ok();
        if clip == "support" {
            task.audio.clone()
        } else if let Some(i) = number("item-") {
            task.items.get(i)?.audio.clone()
        } else {
            task.segments.get(number("segment-")?)?.audio.clone()
        }
    }

    /// Reçoit une copie : les choix affichés sont ramenés à l'ordre
    /// d'origine. Une seule copie par épreuve.
    pub(crate) fn diag_submit(
        &mut self,
        token: &str,
        kind: TaskKind,
        answers: &str,
        text: &str,
        seconds: u32,
    ) -> Result<PortalEvent, PortalError> {
        let (student, task) = self.open_task(token, kind)?;
        let submitted_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let mut result = TaskResult::new(kind, submitted_at);
        result.seconds = seconds.min(4 * 3600);
        if kind.is_quiz() {
            let Ok(picked) = serde_json::from_str::<Vec<Option<usize>>>(answers) else {
                return fail(400, "Réponses illisibles.");
            };
            if picked.len() != task.items.len() {
                return fail(400, "Il manque des réponses.");
            }
            for (i, (item, position)) in task.items.iter().zip(picked).enumerate() {
                let order = choice_order(student, kind, i, item.choices.len());
                match position {
                    None => result.choices.push(None),
                    Some(p) => match order.get(p) {
                        Some(&original) => result.choices.push(Some(original)),
                        None => return fail(400, "Réponse inconnue."),
                    },
                }
            }
        } else if kind == TaskKind::Dictation {
            let Ok(typed) = serde_json::from_str::<Vec<String>>(answers) else {
                return fail(400, "Dictée illisible.");
            };
            if typed.len() != task.segments.len()
                || typed.iter().any(|t| t.chars().count() > MAX_SEGMENT_CHARS)
            {
                return fail(400, "Dictée incomplète ou trop longue.");
            }
            result.segments = typed.into_iter().map(|t| t.trim().to_owned()).collect();
        } else {
            let text = text.trim();
            if text.is_empty() {
                return fail(400, "Ton texte est vide.");
            }
            if text.chars().count() > MAX_TEXT_CHARS {
                return fail(400, "Ton texte est trop long.");
            }
            result.text = text.to_owned();
        }
        self.diag_pending.insert((student, kind));
        Ok(PortalEvent::Diagnostic {
            student_id: student,
            result,
        })
    }
}
