//! Portail QCM permanent : tous les QCM marqués « disponible en permanence » de
//! toutes les classes, sur une adresse fixe du réseau local. L'élève s'identifie
//! (classe, nom, code personnel), choisit un QCM et sa note part au carnet.
//!
//! La logique ([`PortalState`]) est séparée du transport HTTP pour être testée.
use crate::model::{Data, PortalAttempt, Quiz, normalize_access_code};
use crate::server::{
    MAX_POST_BYTES, PublicQuiz, error, form, grade_submission, json, public_quiz, request_ip,
    student_token, value,
};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Method, Request, Response, Server};

const SESSION_LIFETIME: Duration = Duration::from_secs(3 * 3600);
const ATTEMPT_LIFETIME: Duration = Duration::from_secs(3 * 3600);
const LOCKOUT_WINDOW: Duration = Duration::from_secs(600);
const MAX_FAILURES: u8 = 8;
/// Délai toléré au-delà d’une limite de temps (réseau du collège, envoi automatique).
const GRACE: Duration = Duration::from_secs(5);

/// Ce que le portail sait des données, recopié régulièrement depuis l'application.
#[derive(Default, Clone)]
pub(crate) struct PortalSnapshot {
    pub(crate) classes: Vec<PortalClass>,
}
#[derive(Default, Clone)]
pub(crate) struct PortalClass {
    pub(crate) name: String,
    /// (id, « Prénom Nom », code personnel)
    pub(crate) students: Vec<(u64, String, String)>,
    pub(crate) quizzes: Vec<Quiz>,
}
impl PortalSnapshot {
    pub(crate) fn from_data(data: &Data) -> Self {
        Self {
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
                    }
                })
                .collect(),
        }
    }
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
#[derive(Serialize, Debug, PartialEq)]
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

/// Tentative en cours, cadencée par le portail : l’élève ne reçoit qu’une
/// question à la fois et c’est le portail qui chronomètre.
struct OpenAttempt {
    student: u64,
    quiz: u64,
    opened: Instant,
    plan: PublicQuiz,
    /// Question affichée (dans l’ordre présenté à l’élève).
    index: usize,
    question_started: Instant,
    /// Choix d’origine retenus, dans l’ordre présenté.
    answers: Vec<Vec<usize>>,
}
impl OpenAttempt {
    /// Question d'origine de la question affichée.
    fn current_question<'q>(&self, quiz: &'q Quiz) -> Option<&'q crate::model::Question> {
        let shown = self.plan.questions.get(self.index)?;
        quiz.questions.get(shown.original_index)
    }
    /// Le temps d'écoute de l'enregistrement s'ajoute au temps de la question.
    fn question_deadline(&self, quiz: &Quiz) -> Option<Instant> {
        let listening = self.current_question(quiz).map_or(0, |q| q.audio_seconds);
        (quiz.question_seconds > 0).then(|| {
            self.question_started
                + Duration::from_secs(u64::from(quiz.question_seconds + listening))
        })
    }
    fn total_deadline(&self, quiz: &Quiz) -> Option<Instant> {
        (quiz.timer_seconds > 0)
            .then(|| self.opened + Duration::from_secs(quiz.timer_seconds.into()))
    }
    fn finished(&self) -> bool {
        self.index >= self.plan.questions.len()
    }
    /// Passe les questions dont le temps est écoulé (réponse vide).
    fn catch_up(&mut self, quiz: &Quiz, now: Instant) {
        while !self.finished() {
            if self.total_deadline(quiz).is_some_and(|d| now > d + GRACE) {
                self.answers.resize(self.plan.questions.len(), Vec::new());
                self.index = self.plan.questions.len();
                return;
            }
            match self.question_deadline(quiz) {
                Some(deadline) if now > deadline + GRACE => {
                    self.answers.push(Vec::new());
                    self.index += 1;
                    self.question_started = deadline + GRACE;
                }
                _ => return,
            }
        }
    }
    fn view(&self, quiz: &Quiz, now: Instant) -> Option<QuestionView> {
        let question = self.plan.questions.get(self.index)?;
        let left = |deadline: Option<Instant>| {
            deadline.map(|d| {
                let rest = d.saturating_duration_since(now);
                rest.as_secs() + u64::from(rest.subsec_nanos() > 0)
            })
        };
        Some(QuestionView {
            index: self.index,
            prompt: question.prompt.clone(),
            choices: question.choices.clone(),
            is_multi: question.is_multi,
            audio: self
                .current_question(quiz)
                .and_then(|q| q.audio.as_deref())
                .is_some_and(|path| std::path::Path::new(path).is_file()),
            question_left: left(self.question_deadline(quiz)),
            total_left: left(self.total_deadline(quiz)),
        })
    }
}

pub(crate) type PortalError = (u16, String);
fn fail<T>(status: u16, message: &str) -> Result<T, PortalError> {
    Err((status, message.to_owned()))
}

#[derive(Default)]
pub(crate) struct PortalState {
    snapshot: PortalSnapshot,
    /// Tentatives envoyées à l'application mais pas encore visibles dans `snapshot`.
    pending: HashSet<(u64, u64)>,
    sessions: HashMap<String, (u64, Instant)>,
    /// jeton de tentative → tentative en cours
    open_attempts: HashMap<String, OpenAttempt>,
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
    }

    /// L'enseignant autorise une nouvelle tentative.
    pub(crate) fn forget_attempt(&mut self, student_id: u64, quiz_id: u64) {
        self.pending.remove(&(student_id, quiz_id));
        self.open_attempts
            .retain(|_, a| !(a.student == student_id && a.quiz == quiz_id));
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

    pub(crate) fn classes(&self) -> Vec<ClassView> {
        self.snapshot
            .classes
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.quizzes.is_empty() && !c.students.is_empty())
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
        Ok(Dashboard {
            token: token.to_owned(),
            name,
            class: class.name.clone(),
            quizzes,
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
        self.step(attempt, &quiz, now, !on_time)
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

/// Poignée détenue par l'application tant que le portail tourne.
pub(crate) struct PortalHandle {
    pub(crate) state: Arc<Mutex<PortalState>>,
    pub(crate) port: u16,
    running: Arc<AtomicBool>,
}
impl PortalHandle {
    pub(crate) fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}
impl Drop for PortalHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) fn start(
    port: u16,
    snapshot: PortalSnapshot,
    results: Sender<PortalSubmission>,
) -> Result<PortalHandle, String> {
    let server = Server::http(("0.0.0.0", port)).map_err(|e| {
        format!("Impossible d’ouvrir le portail sur le port {port} : {e}. Ce port est peut-être déjà utilisé.")
    })?;
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(port);
    let state = Arc::new(Mutex::new(PortalState::new(snapshot)));
    let running = Arc::new(AtomicBool::new(true));
    let (requests_tx, requests_rx) = std::sync::mpsc::sync_channel::<Request>(64);
    let requests_rx = Arc::new(Mutex::new(requests_rx));
    for _ in 0..8 {
        let requests = Arc::clone(&requests_rx);
        let state = Arc::clone(&state);
        let results = results.clone();
        thread::spawn(move || {
            loop {
                let request = requests.lock().ok().and_then(|r| r.recv().ok());
                let Some(request) = request else { break };
                respond(request, &state, &results);
            }
        });
    }
    let accept_running = Arc::clone(&running);
    thread::spawn(move || {
        while accept_running.load(Ordering::SeqCst) {
            match server.recv_timeout(Duration::from_millis(250)) {
                Ok(Some(request)) => {
                    if let Err(std::sync::mpsc::TrySendError::Full(request)) =
                        requests_tx.try_send(request)
                    {
                        let _ = request.respond(error(503, "Serveur occupé, réessaie."));
                    }
                }
                Ok(None) => {}
                Err(_) => break,
            }
        }
    });
    Ok(PortalHandle {
        state,
        port,
        running,
    })
}

type HttpResponse = Response<std::io::Cursor<Vec<u8>>>;
fn reply<T: Serialize>(result: Result<T, PortalError>) -> HttpResponse {
    match result {
        Ok(value) => json(200, &value),
        Err((status, message)) => error(status, &message),
    }
}
fn query(url: &str) -> Vec<(String, String)> {
    url.split_once('?')
        .and_then(|(_, q)| serde_urlencoded::from_str(q).ok())
        .unwrap_or_default()
}

/// Sert un fichier de couverture ou d'enregistrement.
fn media_response(path: Option<String>) -> HttpResponse {
    let Some((path, bytes)) = path.and_then(|p| crate::media::read_for_portal(&p).map(|b| (p, b)))
    else {
        return error(404, "Média introuvable.");
    };
    let mut response = Response::from_data(bytes);
    let content_type = crate::media::content_type(std::path::Path::new(&path));
    for (name, value) in [
        ("Content-Type", content_type),
        ("Cache-Control", "private, max-age=600"),
    ] {
        if let Ok(header) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            response.add_header(header);
        }
    }
    response
}

/// Transmet la note à l’application quand la tentative vient de se terminer.
fn deliver(
    (view, submission): (StepView, Option<PortalSubmission>),
    results: &Sender<PortalSubmission>,
) -> StepView {
    if let Some(submission) = submission {
        let _ = results.send(submission);
    }
    view
}

fn respond(
    mut request: Request,
    state: &Arc<Mutex<PortalState>>,
    results: &Sender<PortalSubmission>,
) {
    let url = request.url().to_owned();
    let path = url.split('?').next().unwrap_or("/").to_owned();
    let method = request.method().clone();
    let params = if method == Method::Post {
        match form(&mut request) {
            Ok(params) => params,
            Err(()) => {
                let _ = request.respond(error(
                    413,
                    &format!(
                        "Requête invalide ou supérieure à {} Ko.",
                        MAX_POST_BYTES / 1024
                    ),
                ));
                return;
            }
        }
    } else {
        query(&url)
    };
    let ip = request_ip(&request);
    let Ok(mut state) = state.lock() else {
        let _ = request.respond(error(500, "Portail indisponible."));
        return;
    };
    let number = |key: &str| value(&params, key).and_then(|v| v.parse::<u64>().ok());
    let text = |key: &str| value(&params, key).unwrap_or("").to_owned();
    let response = match (method, path.as_str()) {
        (Method::Get, "/") | (Method::Get, "/index.html") => {
            let mut response = Response::from_string(include_str!("../eleve/portail.html"));
            if let Ok(header) =
                Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
            {
                response.add_header(header);
            }
            let _ = request.respond(response);
            return;
        }
        (Method::Get, "/api/classes") => {
            json(200, &serde_json::json!({"classes": state.classes()}))
        }
        (Method::Get, "/api/students") => reply(
            number("class")
                .map_or_else(
                    || fail(400, "Classe manquante."),
                    |c| state.students(c as usize),
                )
                .map(|students| serde_json::json!({"students": students})),
        ),
        (Method::Post, "/api/login") => reply(match number("student") {
            Some(student) => state.login(&ip, student, &text("code")),
            None => fail(400, "Choisis ton nom."),
        }),
        (Method::Get, "/api/quizzes") => reply(state.dashboard(&text("token"))),
        (Method::Post, "/api/start") => reply(
            match number("quiz") {
                Some(quiz) => state.start(&text("token"), quiz),
                None => fail(400, "QCM manquant."),
            }
            .map(|step| deliver(step, results)),
        ),
        (Method::Post, "/api/answer") => {
            let picked = serde_json::from_str::<Vec<usize>>(&text("answer"));
            reply(match (number("index"), picked) {
                (Some(index), Ok(picked)) => state
                    .answer(&text("attempt"), index as usize, &picked)
                    .map(|step| deliver(step, results)),
                _ => fail(400, "Réponse illisible."),
            })
        }
        (Method::Get, "/api/cover") | (Method::Get, "/api/audio") => {
            let path = if path == "/api/cover" {
                number("quiz").and_then(|quiz| state.cover_path(quiz))
            } else {
                number("index").and_then(|index| state.audio_path(&text("attempt"), index as usize))
            };
            drop(state);
            let _ = request.respond(media_response(path));
            return;
        }
        _ => error(404, "Page introuvable."),
    };
    drop(state);
    let _ = request.respond(response);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Classroom, Question, Student};

    fn data() -> Data {
        let mut class = Classroom::new("6e A".into());
        class.students = vec![
            Student {
                id: 1,
                first: "Ada".into(),
                last: "Lovelace".into(),
                photo: None,
                access_code: "ABC23".into(),
                spoken: String::new(),
                ..Default::default()
            },
            Student {
                id: 2,
                first: "Alan".into(),
                last: "Turing".into(),
                photo: None,
                access_code: "XYZ45".into(),
                spoken: String::new(),
                ..Default::default()
            },
        ];
        let question = |correct| Question {
            prompt: "?".into(),
            choices: vec!["a".into(), "b".into(), "c".into()],
            correct,
            correct_answers: vec![correct],
            audio: None,
            audio_seconds: 0,
        };
        class.quizzes = vec![
            Quiz {
                id: 10,
                title: "Le Petit Prince".into(),
                portal: true,
                questions: vec![question(0), question(2)],
                ..Quiz::default()
            },
            Quiz {
                id: 11,
                title: "Brouillon".into(),
                portal: false,
                questions: vec![question(1)],
                ..Quiz::default()
            },
        ];
        let mut other = Classroom::new("5e B".into());
        other.students = vec![Student {
            id: 3,
            first: "Grace".into(),
            last: "Hopper".into(),
            photo: None,
            access_code: "QQQ77".into(),
            spoken: String::new(),
            ..Default::default()
        }];
        other.quizzes = vec![Quiz {
            id: 20,
            title: "Vendredi".into(),
            portal: true,
            questions: vec![question(1)],
            ..Quiz::default()
        }];
        Data {
            classes: vec![class, other],
            ..Data::default()
        }
    }

    fn code<T>(result: Result<T, PortalError>) -> u16 {
        result.err().expect("une erreur était attendue").0
    }

    fn state() -> PortalState {
        PortalState::new(PortalSnapshot::from_data(&data()))
    }

    #[test]
    fn only_portal_quizzes_of_the_students_class_are_listed() {
        let mut state = state();
        let dashboard = state.login("10.0.0.2", 1, "abc-23").unwrap();
        assert_eq!(dashboard.name, "Ada Lovelace");
        let ids: Vec<u64> = dashboard.quizzes.iter().map(|q| q.id).collect();
        assert_eq!(ids, vec![10]);
        let token = dashboard.token;
        assert_eq!(code(state.start(&token, 11)), 404, "brouillon");
        assert_eq!(code(state.start(&token, 20)), 404, "autre classe");
    }

    #[test]
    fn wrong_code_is_refused_and_repeated_failures_lock_the_student() {
        let mut state = state();
        assert_eq!(code(state.login("10.0.0.2", 1, "XYZ45")), 403);
        for i in 0..MAX_FAILURES {
            let _ = state.login(&format!("10.0.1.{i}"), 2, "NOPE1");
        }
        // Même le bon code est refusé pendant le verrouillage, depuis une autre machine.
        assert_eq!(code(state.login("10.0.9.9", 2, "XYZ45")), 429);
    }

    /// Répond à toutes les questions dans l’ordre, sans attendre.
    fn finish(state: &mut PortalState, token: &str, quiz: u64, picks: &[usize]) -> StepView {
        let (mut step, _) = state.start(token, quiz).unwrap();
        let mut submission = None;
        for (index, pick) in picks.iter().enumerate() {
            let (next, sent) = state.answer(&step.attempt, index, &[*pick]).unwrap();
            step = next;
            submission = submission.or(sent);
        }
        assert!(submission.is_some(), "la note doit partir au carnet");
        step
    }

    fn timed(total: u32, per_question: u32) -> (PortalState, String) {
        let mut data = data();
        data.classes[0].quizzes[0].timer_seconds = total;
        data.classes[0].quizzes[0].question_seconds = per_question;
        let mut state = PortalState::new(PortalSnapshot::from_data(&data));
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        (state, token)
    }

    #[test]
    fn one_attempt_per_student_and_quiz_is_graded_and_reported() {
        let mut state = state();
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let (first, _) = state.start(&token, 10).unwrap();
        assert_eq!(first.question.as_ref().unwrap().index, 0);
        assert_eq!(first.question.as_ref().unwrap().question_left, None);
        let (second, none) = state.answer(&first.attempt, 0, &[0]).unwrap();
        assert!(none.is_none());
        let (done, submission) = state.answer(&second.attempt, 1, &[1]).unwrap();
        assert_eq!(done.result, Some(SubmitView { score: 1, total: 2 }));
        let submission = submission.unwrap();
        assert_eq!(submission.quiz_id, 10);
        assert_eq!(submission.attempt.student_id, 1);
        assert_eq!(submission.attempt.answers, vec![vec![0], vec![1]]);
        // Rejouer la même tentative ou en ouvrir une autre est refusé.
        assert_eq!(code(state.answer(&first.attempt, 1, &[2])), 403);
        assert_eq!(code(state.start(&token, 10)), 409);
        assert!(state.dashboard(&token).unwrap().quizzes[0].done);
        // Tant que l'application n'a pas relu les données, la tentative reste bloquée.
        state.update_snapshot(PortalSnapshot::from_data(&data()));
        assert_eq!(code(state.start(&token, 10)), 409);
        // L'enseignant autorise une nouvelle tentative.
        state.forget_attempt(1, 10);
        assert!(state.start(&token, 10).is_ok());
    }

    #[test]
    fn reloading_resumes_the_attempt_instead_of_restarting_it() {
        let mut state = state();
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let (first, _) = state.start(&token, 10).unwrap();
        state.answer(&first.attempt, 0, &[0]).unwrap();
        let (again, _) = state.start(&token, 10).unwrap();
        assert_eq!(again.attempt, first.attempt);
        assert_eq!(
            again.question.unwrap().index,
            1,
            "pas de retour à la question 1"
        );
    }

    #[test]
    fn late_answer_to_a_timed_question_is_not_counted() {
        let (mut state, token) = timed(0, 30);
        let t0 = Instant::now();
        let (first, _) = state.start_at(&token, 10, t0).unwrap();
        assert_eq!(first.question.unwrap().question_left, Some(30));
        // Réponse juste (choix 0) mais 40 s plus tard : question 1 déjà fermée.
        let (step, _) = state
            .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(40))
            .unwrap();
        assert!(step.late);
        let question = step.question.unwrap();
        assert_eq!(question.index, 1);
        // La question 2 a démarré à la fermeture de la première (30 s + délai de grâce).
        assert_eq!(question.question_left, Some(30 - 5));
        let (done, _) = state
            .answer_at(&first.attempt, 1, &[2], t0 + Duration::from_secs(41))
            .unwrap();
        assert_eq!(done.result, Some(SubmitView { score: 1, total: 2 }));
    }

    #[test]
    fn listening_time_is_added_and_only_the_current_recording_is_served() {
        let file = std::env::temp_dir().join(format!("cf-audio-{}.mp3", std::process::id()));
        std::fs::write(&file, b"son").unwrap();
        let path = file.to_string_lossy().into_owned();
        let mut data = data();
        data.classes[0].quizzes[0].question_seconds = 30;
        data.classes[0].quizzes[0].cover = Some(path.clone());
        for question in &mut data.classes[0].quizzes[0].questions {
            question.audio = Some(path.clone());
            question.audio_seconds = 12;
        }
        let mut state = PortalState::new(PortalSnapshot::from_data(&data));
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        assert!(state.dashboard(&token).unwrap().quizzes[0].cover);
        assert_eq!(state.cover_path(10), Some(path.clone()));
        let t0 = Instant::now();
        let (first, _) = state.start_at(&token, 10, t0).unwrap();
        let question = first.question.unwrap();
        assert!(question.audio);
        assert_eq!(question.question_left, Some(42), "30 s + 12 s d'écoute");
        assert_eq!(state.audio_path(&first.attempt, 0), Some(path.clone()));
        assert_eq!(
            state.audio_path(&first.attempt, 1),
            None,
            "pas d'écoute à l'avance"
        );
        // 40 s : hors des 30 s, mais dans les 42 s.
        let (step, _) = state
            .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(40))
            .unwrap();
        assert!(!step.late);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn answer_within_the_grace_delay_is_accepted() {
        let (mut state, token) = timed(0, 30);
        let t0 = Instant::now();
        let (first, _) = state.start_at(&token, 10, t0).unwrap();
        let (step, _) = state
            .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(33))
            .unwrap();
        assert!(!step.late);
        assert_eq!(step.question.unwrap().index, 1);
    }

    #[test]
    fn total_time_limit_closes_the_quiz_and_keeps_answers_given() {
        let (mut state, token) = timed(60, 0);
        let t0 = Instant::now();
        let (first, _) = state.start_at(&token, 10, t0).unwrap();
        assert_eq!(first.question.unwrap().total_left, Some(60));
        let (second, _) = state
            .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(10))
            .unwrap();
        assert_eq!(second.question.unwrap().total_left, Some(50));
        // Même en revenant sur la page après la limite, le QCM est clos.
        let (done, submission) = state
            .start_at(&token, 10, t0 + Duration::from_secs(70))
            .unwrap();
        assert_eq!(done.result, Some(SubmitView { score: 1, total: 2 }));
        assert_eq!(submission.unwrap().attempt.answers, vec![vec![0], vec![]]);
    }

    #[test]
    fn snapshot_with_recorded_attempt_shows_score_and_clears_pending() {
        let mut data = data();
        let mut state = PortalState::new(PortalSnapshot::from_data(&data));
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let (first, _) = state.start(&token, 10).unwrap();
        state.answer(&first.attempt, 0, &[0]).unwrap();
        let (_, submission) = state.answer(&first.attempt, 1, &[2]).unwrap();
        let submission = submission.unwrap();
        assert!(crate::model::record_portal_attempt(
            &mut data,
            submission.quiz_id,
            submission.attempt,
            "Trimestre 1"
        ));
        state.update_snapshot(PortalSnapshot::from_data(&data));
        assert!(state.pending.is_empty());
        let quiz = &state.dashboard(&token).unwrap().quizzes[0];
        assert_eq!(
            (quiz.done, quiz.score, quiz.total),
            (true, Some(2), Some(2))
        );
    }

    #[test]
    fn shuffled_choices_are_mapped_back_before_grading() {
        let mut data = data();
        data.classes[0].quizzes[0].shuffle_answers = true;
        data.classes[0].quizzes[0].shuffle_questions = true;
        let mut state = PortalState::new(PortalSnapshot::from_data(&data));
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let (mut step, _) = state.start(&token, 10).unwrap();
        let attempt = step.attempt.clone();
        let plan_correct = |state: &PortalState, shown: usize| {
            let open = &state.open_attempts[&attempt];
            let original = open.plan.order[shown];
            let correct = [0usize, 2][original];
            open.plan.questions[shown]
                .choice_map
                .iter()
                .position(|&c| c == correct)
                .unwrap()
        };
        for shown in 0..2 {
            let pick = plan_correct(&state, shown);
            step = state.answer(&attempt, shown, &[pick]).unwrap().0;
        }
        assert_eq!(step.result, Some(SubmitView { score: 2, total: 2 }));
    }

    #[test]
    fn invalid_sessions_and_answers_are_rejected() {
        let mut state = state();
        assert_eq!(code(state.dashboard("faux")), 401);
        assert_eq!(code(state.start("faux", 10)), 401);
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        assert_eq!(code(state.answer("faux", 0, &[0])), 403);
        let _ = finish(&mut state, &token, 10, &[0, 2]);
        assert_eq!(code(state.students(9)), 404);
        assert_eq!(state.classes().len(), 2);
    }
}
