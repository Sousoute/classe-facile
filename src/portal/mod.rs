//! Portail QCM permanent : tous les QCM marqués « disponible en permanence » de
//! toutes les classes, sur une adresse fixe du réseau local. L'élève s'identifie
//! (classe, nom, code personnel), choisit un QCM et sa note part au carnet.
//!
//! La logique ([`PortalState`]) est séparée du transport HTTP pour être testée.
use crate::diagnostic::{Task, TaskKind, TaskResult};
use crate::model::{Data, PortalAttempt, Quiz, normalize_access_code};
use crate::server::{PublicQuiz, grade_submission, public_quiz, student_token};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod attempt;
mod diagnostic;
mod http;

use attempt::OpenAttempt;
pub(crate) use diagnostic::parse_kind;
pub(crate) use http::{PortalHandle, start};

const SESSION_LIFETIME: Duration = Duration::from_secs(3 * 3600);
const ATTEMPT_LIFETIME: Duration = Duration::from_secs(3 * 3600);
const LOCKOUT_WINDOW: Duration = Duration::from_secs(600);
const MAX_FAILURES: u8 = 8;
/// Délai toléré au-delà d’une limite de temps (réseau du collège, envoi automatique).
const GRACE: Duration = Duration::from_secs(5);

/// Ce que le portail sait des données, recopié régulièrement depuis l'application.
#[derive(Default, Clone)]
pub(crate) struct PortalSnapshot {
    /// Module Français : la page élève parle de livres et de rallye.
    pub(crate) french: bool,
    pub(crate) classes: Vec<PortalClass>,
}
#[derive(Default, Clone)]
pub(crate) struct PortalClass {
    pub(crate) name: String,
    /// (id, « Prénom Nom », code personnel)
    pub(crate) students: Vec<(u64, String, String)>,
    pub(crate) quizzes: Vec<Quiz>,
    /// Épreuves diagnostiques ouvertes à la classe (prêtes seulement).
    pub(crate) diagnostic: Vec<Task>,
    /// Copies déjà rangées : (élève, épreuve).
    pub(crate) diagnostic_done: HashSet<(u64, TaskKind)>,
}
impl PortalSnapshot {
    pub(crate) fn from_data(data: &Data) -> Self {
        Self {
            french: data.french,
            classes: data
                .classes
                .iter()
                .map(|class| {
                    let mut students = class
                        .students
                        .iter()
                        .map(|s| {
                            (
                                s.id,
                                format!("{} {}", s.first, s.last).trim().to_owned(),
                                s.access_code.clone(),
                            )
                        })
                        .collect::<Vec<_>>();
                    students.sort_by_key(|s| s.1.to_lowercase());
                    PortalClass {
                        name: class.name.clone(),
                        students,
                        quizzes: class
                            .quizzes
                            .iter()
                            .filter(|q| q.portal && q.id != 0 && !q.questions.is_empty())
                            .map(|q| Quiz {
                                sessions: vec![],
                                responses: vec![],
                                ..q.clone()
                            })
                            .collect(),
                        diagnostic: data
                            .diagnostic
                            .iter()
                            .filter(|t| {
                                data.french && class.diagnostic_open.contains(&t.kind) && t.ready()
                            })
                            .cloned()
                            .collect(),
                        diagnostic_done: class
                            .students
                            .iter()
                            .flat_map(|s| s.diagnostic.iter().map(|r| (s.id, r.kind)))
                            .collect(),
                    }
                })
                .collect(),
        }
    }
}

/// Ce que le portail transmet à l'application.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PortalEvent {
    Quiz(PortalSubmission),
    Diagnostic { student_id: u64, result: TaskResult },
}

/// Une réponse validée par le portail, à enregistrer dans les données.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortalSubmission {
    pub(crate) quiz_id: u64,
    pub(crate) attempt: PortalAttempt,
}

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct ClassView {
    id: usize,
    name: String,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct StudentView {
    id: u64,
    name: String,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct QuizView {
    id: u64,
    title: String,
    folder: Option<String>,
    questions: usize,
    timer_seconds: u32,
    question_seconds: u32,
    /// Une couverture est disponible sur /api/cover.
    cover: bool,
    /// Au moins une question est lue par l'enseignant (écouteurs conseillés).
    audio: bool,
    done: bool,
    score: Option<usize>,
    total: Option<usize>,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Dashboard {
    token: String,
    name: String,
    class: String,
    quizzes: Vec<QuizView>,
    /// Épreuves diagnostiques qui restent à passer.
    diagnostic: usize,
}
/// Une question envoyée à l’élève, avec le temps qu’il lui reste.
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct QuestionView {
    pub(crate) index: usize,
    prompt: String,
    choices: Vec<String>,
    is_multi: bool,
    /// La question est lue par l'enseignant : enregistrement sur /api/audio.
    audio: bool,
    /// Secondes restantes pour cette question (absent = sans limite).
    pub(crate) question_left: Option<u64>,
    /// Secondes restantes pour tout le QCM (absent = sans limite).
    pub(crate) total_left: Option<u64>,
}
#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
pub(crate) struct SubmitView {
    pub(crate) score: usize,
    pub(crate) total: usize,
}
/// Étape suivante d’une tentative : une question, ou la note finale.
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct StepView {
    attempt: String,
    title: String,
    total: usize,
    /// La réponse envoyée est arrivée hors délai : elle n’a pas été comptée.
    late: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) question: Option<QuestionView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<SubmitView>,
}

/// Une tentative terminée, telle que l’élève l’a vue.
struct Closed {
    student: u64,
    quiz: u64,
    title: String,
    result: SubmitView,
}

/// Au-delà, les tentatives terminées les plus anciennes sont oubliées.
const CLOSED_LIMIT: usize = 2000;

pub(crate) type PortalError = (u16, String);
fn fail<T>(status: u16, message: &str) -> Result<T, PortalError> {
    Err((status, message.to_owned()))
}

#[derive(Default)]
pub(crate) struct PortalState {
    snapshot: PortalSnapshot,
    /// Tentatives envoyées à l'application mais pas encore visibles dans `snapshot`.
    pending: HashSet<(u64, u64)>,
    /// Copies diagnostiques envoyées mais pas encore dans `snapshot`.
    diag_pending: HashSet<(u64, TaskKind)>,
    sessions: HashMap<String, (u64, Instant)>,
    /// jeton de tentative → tentative en cours
    open_attempts: HashMap<String, OpenAttempt>,
    /// Tentatives terminées : leur note est renvoyée si la dernière réponse est
    /// renvoyée (réponse du portail perdue sur le réseau).
    closed: HashMap<String, Closed>,
    failures_by_ip: HashMap<String, (u8, Instant)>,
    failures_by_student: HashMap<u64, (u8, Instant)>,
}

impl PortalState {
    pub(crate) fn new(snapshot: PortalSnapshot) -> Self {
        Self {
            snapshot,
            ..Self::default()
        }
    }

    /// Remplace l'instantané ; garde en attente ce qu'il ne contient pas encore.
    pub(crate) fn update_snapshot(&mut self, snapshot: PortalSnapshot) {
        self.snapshot = snapshot;
        let snapshot = &self.snapshot;
        self.pending.retain(|(student, quiz)| {
            !snapshot
                .classes
                .iter()
                .flat_map(|c| &c.quizzes)
                .any(|q| q.id == *quiz && q.attempt_of(*student).is_some())
        });
        self.diag_pending.retain(|key| {
            !snapshot
                .classes
                .iter()
                .any(|c| c.diagnostic_done.contains(key))
        });
    }

    /// L'enseignant autorise une nouvelle tentative.
    pub(crate) fn forget_attempt(&mut self, student_id: u64, quiz_id: u64) {
        self.pending.remove(&(student_id, quiz_id));
        self.open_attempts
            .retain(|_, a| !(a.student == student_id && a.quiz == quiz_id));
        self.closed
            .retain(|_, c| !(c.student == student_id && c.quiz == quiz_id));
    }

    fn class_of(&self, student_id: u64) -> Option<&PortalClass> {
        self.snapshot
            .classes
            .iter()
            .find(|c| c.students.iter().any(|s| s.0 == student_id))
    }

    fn is_done(&self, student_id: u64, quiz: &Quiz) -> bool {
        self.pending.contains(&(student_id, quiz.id)) || quiz.attempt_of(student_id).is_some()
    }

    /// Page d'accueil des élèves, avec les mots du rallye lecture ou ceux,
    /// neutres, de simples QCM.
    pub(crate) fn home_page(&self) -> String {
        let page = include_str!("../../eleve/portail.html");
        if self.snapshot.french {
            page.to_owned()
        } else {
            page.replace("const RALLYE=true;", "const RALLYE=false;")
                .replace("Rallye lecture — Classe Facile", "QCM — Classe Facile")
                .replace(
                    r#"<span class="brand">Rallye lecture</span></div></div>"#,
                    r#"<span class="brand">QCM</span></div></div>"#,
                )
        }
    }

    pub(crate) fn classes(&self) -> Vec<ClassView> {
        self.snapshot
            .classes
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                (!c.quizzes.is_empty() || !c.diagnostic.is_empty()) && !c.students.is_empty()
            })
            .map(|(id, c)| ClassView {
                id,
                name: c.name.clone(),
            })
            .collect()
    }

    pub(crate) fn students(&self, class: usize) -> Result<Vec<StudentView>, PortalError> {
        let Some(class) = self.snapshot.classes.get(class) else {
            return fail(404, "Classe introuvable.");
        };
        Ok(class
            .students
            .iter()
            .map(|(id, name, _)| StudentView {
                id: *id,
                name: name.clone(),
            })
            .collect())
    }

    fn locked(map_entry: Option<&(u8, Instant)>) -> bool {
        map_entry.is_some_and(|(count, at)| *count >= MAX_FAILURES && at.elapsed() < LOCKOUT_WINDOW)
    }
    fn bump<K: std::hash::Hash + Eq>(map: &mut HashMap<K, (u8, Instant)>, key: K) {
        let entry = map.entry(key).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= LOCKOUT_WINDOW {
            *entry = (0, Instant::now());
        }
        entry.0 = entry.0.saturating_add(1);
    }

    pub(crate) fn login(
        &mut self,
        ip: &str,
        student_id: u64,
        code: &str,
    ) -> Result<Dashboard, PortalError> {
        if Self::locked(self.failures_by_ip.get(ip))
            || Self::locked(self.failures_by_student.get(&student_id))
        {
            return fail(
                429,
                "Trop de codes incorrects. Attends 10 minutes ou demande ton code au professeur.",
            );
        }
        let expected = self
            .class_of(student_id)
            .and_then(|c| c.students.iter().find(|s| s.0 == student_id))
            .map(|s| s.2.clone());
        let code = normalize_access_code(code);
        match expected {
            Some(expected) if !expected.is_empty() && expected == code => {}
            _ => {
                Self::bump(&mut self.failures_by_ip, ip.to_owned());
                Self::bump(&mut self.failures_by_student, student_id);
                return fail(403, "Code personnel incorrect.");
            }
        }
        self.failures_by_student.remove(&student_id);
        let token = student_token().map_err(|_| (500, "Connexion impossible.".to_owned()))?;
        self.sessions
            .retain(|_, (_, at)| at.elapsed() < SESSION_LIFETIME);
        self.sessions
            .insert(token.clone(), (student_id, Instant::now()));
        self.dashboard(&token)
    }

    fn session_student(&self, token: &str) -> Result<u64, PortalError> {
        match self.sessions.get(token) {
            Some((student, at)) if at.elapsed() < SESSION_LIFETIME => Ok(*student),
            _ => fail(401, "Session expirée : reconnecte-toi."),
        }
    }

    pub(crate) fn dashboard(&self, token: &str) -> Result<Dashboard, PortalError> {
        let student_id = self.session_student(token)?;
        let Some(class) = self.class_of(student_id) else {
            return fail(401, "Élève introuvable : reconnecte-toi.");
        };
        let name = class
            .students
            .iter()
            .find(|s| s.0 == student_id)
            .map(|s| s.1.clone())
            .unwrap_or_default();
        let mut quizzes = class
            .quizzes
            .iter()
            .map(|quiz| {
                let attempt = quiz.attempt_of(student_id);
                QuizView {
                    id: quiz.id,
                    title: quiz.title.clone(),
                    folder: quiz.folder.clone(),
                    questions: quiz.questions.len(),
                    timer_seconds: quiz.timer_seconds,
                    question_seconds: quiz.question_seconds,
                    cover: quiz
                        .cover
                        .as_deref()
                        .is_some_and(|path| std::path::Path::new(path).is_file()),
                    audio: quiz.questions.iter().any(|q| q.audio.is_some()),
                    done: self.is_done(student_id, quiz),
                    score: attempt.map(|a| a.score),
                    total: attempt.map(|a| a.total),
                }
            })
            .collect::<Vec<_>>();
        quizzes.sort_by_key(|q| q.title.to_lowercase());
        let diagnostic = class
            .diagnostic
            .iter()
            .filter(|t| !self.diag_done(class, student_id, t.kind))
            .count();
        Ok(Dashboard {
            token: token.to_owned(),
            name,
            class: class.name.clone(),
            quizzes,
            diagnostic,
        })
    }

    fn find_quiz(&self, student_id: u64, quiz_id: u64) -> Result<&Quiz, PortalError> {
        self.class_of(student_id)
            .and_then(|c| c.quizzes.iter().find(|q| q.id == quiz_id))
            .map_or_else(
                || fail(404, "Ce QCM n’est pas disponible pour ta classe."),
                Ok,
            )
    }

    /// Couverture d'un QCM ouvert sur le portail (pas une donnée personnelle).
    pub(crate) fn cover_path(&self, quiz_id: u64) -> Option<String> {
        self.snapshot
            .classes
            .iter()
            .flat_map(|c| &c.quizzes)
            .find(|q| q.id == quiz_id)
            .and_then(|q| q.cover.clone())
    }

    /// Enregistrement de la question affichée, et d'elle seule : on ne peut pas
    /// écouter les questions suivantes à l'avance.
    pub(crate) fn audio_path(&self, attempt: &str, index: usize) -> Option<String> {
        let open = self.open_attempts.get(attempt)?;
        if open.index != index {
            return None;
        }
        let quiz = self.find_quiz(open.student, open.quiz).ok()?;
        open.current_question(quiz)?.audio.clone()
    }

    pub(crate) fn start(&mut self, token: &str, quiz_id: u64) -> StepResult {
        self.start_at(token, quiz_id, Instant::now())
    }

    /// Ouvre une tentative, ou reprend celle qui est en cours : recharger la page
    /// ne remet ni les questions ni le chronomètre à zéro.
    fn start_at(&mut self, token: &str, quiz_id: u64, now: Instant) -> StepResult {
        let student_id = self.session_student(token)?;
        let quiz = self.find_quiz(student_id, quiz_id)?.clone();
        if self.is_done(student_id, &quiz) {
            return fail(409, "Tu as déjà répondu à ce QCM.");
        }
        let existing = self
            .open_attempts
            .iter()
            .find(|(_, a)| a.student == student_id && a.quiz == quiz_id)
            .map(|(token, _)| token.clone());
        let attempt = match existing {
            Some(attempt) => {
                if let Some(open) = self.open_attempts.get_mut(&attempt) {
                    if open.opened.elapsed() >= ATTEMPT_LIFETIME {
                        // Tentative abandonnée depuis longtemps : on la clôt telle quelle.
                        open.answers.resize(open.plan.questions.len(), Vec::new());
                        open.index = open.plan.questions.len();
                    }
                }
                attempt
            }
            None => {
                let plan = public_quiz(&quiz)
                    .map_err(|_| (500, "Préparation du QCM impossible.".to_owned()))?;
                let attempt = student_token()
                    .map_err(|_| (500, "Préparation du QCM impossible.".to_owned()))?;
                self.open_attempts.insert(
                    attempt.clone(),
                    OpenAttempt {
                        student: student_id,
                        quiz: quiz_id,
                        opened: now,
                        plan,
                        index: 0,
                        question_started: now,
                        answers: Vec::new(),
                        timed_out: Vec::new(),
                    },
                );
                attempt
            }
        };
        self.step(&attempt, &quiz, now, false)
    }

    pub(crate) fn answer(&mut self, attempt: &str, index: usize, picked: &[usize]) -> StepResult {
        self.answer_at(attempt, index, picked, Instant::now())
    }

    /// Enregistre la réponse à la question `index` (positions affichées) si elle
    /// arrive à temps, puis renvoie la question suivante ou la note.
    fn answer_at(
        &mut self,
        attempt: &str,
        index: usize,
        picked: &[usize],
        now: Instant,
    ) -> StepResult {
        let Some(open) = self.open_attempts.get(attempt) else {
            if let Some(closed) = self.closed.get(attempt) {
                let view = StepView {
                    attempt: attempt.to_owned(),
                    title: closed.title.clone(),
                    total: closed.result.total,
                    late: false,
                    question: None,
                    result: Some(closed.result),
                };
                return Ok((view, None));
            }
            return fail(
                403,
                "Cette tentative n’est plus valable : recommence depuis ta liste.",
            );
        };
        let (student_id, quiz_id) = (open.student, open.quiz);
        let quiz = self.find_quiz(student_id, quiz_id)?.clone();
        if self.is_done(student_id, &quiz) {
            self.open_attempts.remove(attempt);
            return fail(409, "Tu as déjà répondu à ce QCM.");
        }
        let Some(open) = self.open_attempts.get_mut(attempt) else {
            return fail(403, "Tentative introuvable.");
        };
        open.catch_up(&quiz, now);
        let on_time = !open.finished() && open.index == index;
        let late = !on_time && open.missed(index);
        if on_time {
            let map = &open.plan.questions[index].choice_map;
            let mut chosen = picked
                .iter()
                .filter_map(|&position| map.get(position).copied())
                .collect::<Vec<_>>();
            chosen.sort_unstable();
            chosen.dedup();
            open.answers.push(chosen);
            open.index += 1;
            open.question_started = now;
        }
        self.step(attempt, &quiz, now, late)
    }

    /// Question en cours, ou correction et clôture si la tentative est terminée.
    fn step(&mut self, attempt: &str, quiz: &Quiz, now: Instant, late: bool) -> StepResult {
        let Some(open) = self.open_attempts.get_mut(attempt) else {
            return fail(403, "Tentative introuvable.");
        };
        open.catch_up(quiz, now);
        let total = open.plan.questions.len();
        let title = open.plan.title.clone();
        if !open.finished() {
            let view = StepView {
                attempt: attempt.to_owned(),
                title,
                total,
                late,
                question: open.view(quiz, now),
                result: None,
            };
            return Ok((view, None));
        }
        let Some(open) = self.open_attempts.remove(attempt) else {
            return fail(403, "Tentative introuvable.");
        };
        // Remet les réponses dans l’ordre d’origine des questions pour la correction.
        let mut canonical = vec![serde_json::json!([]); quiz.questions.len()];
        for (shown, chosen) in open.answers.iter().enumerate() {
            if let Some(&original) = open.plan.order.get(shown) {
                if let Some(slot) = canonical.get_mut(original) {
                    *slot = serde_json::json!(chosen);
                }
            }
        }
        let mut stats = Vec::new();
        let (score, answers) = grade_submission(quiz, &canonical, &mut stats);
        self.pending.insert((open.student, open.quiz));
        let submitted_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let total = quiz.questions.len();
        if self.closed.len() >= CLOSED_LIMIT {
            self.closed.clear();
        }
        self.closed.insert(
            attempt.to_owned(),
            Closed {
                student: open.student,
                quiz: open.quiz,
                title: title.clone(),
                result: SubmitView { score, total },
            },
        );
        Ok((
            StepView {
                attempt: attempt.to_owned(),
                title,
                total,
                late,
                question: None,
                result: Some(SubmitView { score, total }),
            },
            Some(PortalSubmission {
                quiz_id: open.quiz,
                attempt: PortalAttempt {
                    student_id: open.student,
                    score,
                    total,
                    answers,
                    submitted_at,
                },
            }),
        ))
    }
}

pub(crate) type StepResult = Result<(StepView, Option<PortalSubmission>), PortalError>;

#[cfg(test)]
mod tests;
