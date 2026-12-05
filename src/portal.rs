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
#[derive(Serialize)]
pub(crate) struct StartView {
    attempt: String,
    quiz: PublicQuiz,
}
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct SubmitView {
    score: usize,
    total: usize,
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
    /// jeton de tentative → (élève, QCM, ouverture)
    open_attempts: HashMap<String, (u64, u64, Instant)>,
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

    pub(crate) fn start(&mut self, token: &str, quiz_id: u64) -> Result<StartView, PortalError> {
        let student_id = self.session_student(token)?;
        let quiz = self.find_quiz(student_id, quiz_id)?;
        if self.is_done(student_id, quiz) {
            return fail(409, "Tu as déjà répondu à ce QCM.");
        }
        let public =
            public_quiz(quiz).map_err(|_| (500, "Préparation du QCM impossible.".to_owned()))?;
        let attempt =
            student_token().map_err(|_| (500, "Préparation du QCM impossible.".to_owned()))?;
        self.open_attempts.retain(|_, (s, q, at)| {
            at.elapsed() < ATTEMPT_LIFETIME && !(*s == student_id && *q == quiz_id)
        });
        self.open_attempts
            .insert(attempt.clone(), (student_id, quiz_id, Instant::now()));
        Ok(StartView {
            attempt,
            quiz: public,
        })
    }

    /// Corrige, marque le QCM comme fait et renvoie la tentative à enregistrer.
    pub(crate) fn submit(
        &mut self,
        attempt: &str,
        answers: &[serde_json::Value],
    ) -> Result<(SubmitView, PortalSubmission), PortalError> {
        let Some(&(student_id, quiz_id, opened)) = self.open_attempts.get(attempt) else {
            return fail(
                403,
                "Cette tentative n’est plus valable : recommence depuis ta liste.",
            );
        };
        if opened.elapsed() >= ATTEMPT_LIFETIME {
            self.open_attempts.remove(attempt);
            return fail(
                403,
                "Cette tentative a expiré : recommence depuis ta liste.",
            );
        }
        let quiz = self.find_quiz(student_id, quiz_id)?.clone();
        if self.is_done(student_id, &quiz) {
            self.open_attempts.remove(attempt);
            return fail(409, "Tu as déjà répondu à ce QCM.");
        }
        if answers.len() != quiz.questions.len() {
            return fail(400, "Nombre de réponses invalide.");
        }
        let mut stats = Vec::new();
        let (score, canonical) = grade_submission(&quiz, answers, &mut stats);
        self.open_attempts.remove(attempt);
        self.pending.insert((student_id, quiz_id));
        let submitted_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let total = quiz.questions.len();
        Ok((
            SubmitView { score, total },
            PortalSubmission {
                quiz_id,
                attempt: PortalAttempt {
                    student_id,
                    score,
                    total,
                    answers: canonical,
                    submitted_at,
                },
            },
        ))
    }
}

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
        (Method::Post, "/api/start") => reply(match number("quiz") {
            Some(quiz) => state.start(&text("token"), quiz),
            None => fail(400, "QCM manquant."),
        }),
        (Method::Post, "/api/submit") => {
            let answers = serde_json::from_str::<Vec<serde_json::Value>>(&text("answers"));
            reply(match answers {
                Ok(answers) => {
                    state
                        .submit(&text("attempt"), &answers)
                        .map(|(view, submission)| {
                            let _ = results.send(submission);
                            view
                        })
                }
                Err(_) => fail(400, "Réponses illisibles."),
            })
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
            },
            Student {
                id: 2,
                first: "Alan".into(),
                last: "Turing".into(),
                photo: None,
                access_code: "XYZ45".into(),
            },
        ];
        let question = |correct| Question {
            prompt: "?".into(),
            choices: vec!["a".into(), "b".into(), "c".into()],
            correct,
            correct_answers: vec![correct],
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

    #[test]
    fn one_attempt_per_student_and_quiz_is_graded_and_reported() {
        let mut state = state();
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let started = state.start(&token, 10).unwrap();
        let answers = vec![serde_json::json!([0]), serde_json::json!([1])];
        let (view, submission) = state.submit(&started.attempt, &answers).unwrap();
        assert_eq!(view, SubmitView { score: 1, total: 2 });
        assert_eq!(submission.quiz_id, 10);
        assert_eq!(submission.attempt.student_id, 1);
        assert_eq!(submission.attempt.score, 1);
        // Rejouer la même tentative ou en ouvrir une autre est refusé.
        assert_eq!(code(state.submit(&started.attempt, &answers)), 403);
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
    fn snapshot_with_recorded_attempt_shows_score_and_clears_pending() {
        let mut data = data();
        let mut state = PortalState::new(PortalSnapshot::from_data(&data));
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let attempt = state.start(&token, 10).unwrap().attempt;
        let answers = vec![serde_json::json!([0]), serde_json::json!([2])];
        let (_, submission) = state.submit(&attempt, &answers).unwrap();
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
    fn invalid_sessions_and_answers_are_rejected() {
        let mut state = state();
        assert_eq!(code(state.dashboard("faux")), 401);
        assert_eq!(code(state.start("faux", 10)), 401);
        let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
        let attempt = state.start(&token, 10).unwrap().attempt;
        assert_eq!(code(state.submit(&attempt, &[serde_json::json!([0])])), 400);
        assert_eq!(code(state.students(9)), 404);
        assert_eq!(state.classes().len(), 2);
    }
}
