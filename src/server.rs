use crate::{Quiz, QuizResult, ServerState};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::Read,
    sync::{Arc, Mutex, OnceLock, mpsc::Sender},
    thread,
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};

#[derive(Serialize)]
struct PublicSession {
    active: bool,
    students: Vec<String>,
    taken: Vec<u64>,
    quiz: String,
}
#[derive(Serialize, Clone)]
pub struct PublicQuiz {
    pub(crate) title: String,
    pub questions: Vec<PublicQuestion>,
    time_limit_seconds: u32,
    shuffle_questions: bool,
    pub order: Vec<usize>,
}
#[derive(Serialize, Clone)]
pub struct PublicQuestion {
    pub(crate) prompt: String,
    pub choices: Vec<String>,
    pub(crate) is_multi: bool,
    pub(crate) original_index: usize,
    pub choice_map: Vec<usize>,
}
#[derive(Serialize)]
struct JoinResult {
    token: String,
    quiz: PublicQuiz,
}
#[derive(Serialize)]
struct ResultView {
    score: usize,
    total: usize,
}
#[derive(Serialize)]
struct ErrorView {
    error: String,
}

pub(crate) fn json<T: Serialize>(status: u16, value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    let mut response = Response::from_data(body).with_status_code(status);
    if let Ok(header) = Header::from_bytes(
        b"Content-Type".as_slice(),
        b"application/json; charset=utf-8".as_slice(),
    ) {
        response.add_header(header);
    }
    response
}
pub(crate) fn error(status: u16, message: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    json(
        status,
        &ErrorView {
            error: message.into(),
        },
    )
}
pub(crate) const MAX_POST_BYTES: u64 = 64 * 1024;
pub(crate) fn form(request: &mut Request) -> Result<Vec<(String, String)>, ()> {
    let mut body = String::new();
    request
        .as_reader()
        .take(MAX_POST_BYTES + 1)
        .read_to_string(&mut body)
        .map_err(|_| ())?;
    if body.len() as u64 > MAX_POST_BYTES {
        return Err(());
    }
    serde_urlencoded::from_str(&body).map_err(|_| ())
}
pub(crate) fn value<'a>(form: &'a [(String, String)], key: &str) -> Option<&'a str> {
    form.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}
fn shuffle_indices(len: usize) -> Result<Vec<usize>, getrandom::Error> {
    let mut order = (0..len).collect::<Vec<_>>();
    for i in (1..order.len()).rev() {
        let mut random = [0u8; 4];
        getrandom::fill(&mut random)?;
        order.swap(i, u32::from_ne_bytes(random) as usize % (i + 1));
    }
    Ok(order)
}

pub fn public_quiz(quiz: &Quiz) -> Result<PublicQuiz, getrandom::Error> {
    let mut questions = Vec::with_capacity(quiz.questions.len());
    let order = if quiz.shuffle_questions {
        shuffle_indices(quiz.questions.len())?
    } else {
        (0..quiz.questions.len()).collect()
    };
    for &index in &order {
        let question = &quiz.questions[index];
        let choice_map = if quiz.shuffle_answers {
            shuffle_indices(question.choices.len())?
        } else {
            (0..question.choices.len()).collect()
        };
        let correct = correct_answers(question);
        questions.push(PublicQuestion {
            prompt: question.prompt.clone(),
            choices: choice_map
                .iter()
                .map(|&i| question.choices[i].clone())
                .collect(),
            is_multi: correct.len() > 1,
            original_index: index,
            choice_map,
        });
    }
    Ok(PublicQuiz {
        title: quiz.title.clone(),
        questions,
        time_limit_seconds: quiz.timer_seconds,
        shuffle_questions: quiz.shuffle_questions,
        order,
    })
}
pub(crate) fn request_ip(request: &Request) -> String {
    request
        .remote_addr()
        .map(|address| address.ip().to_string())
        .unwrap_or_else(|| "unknown".into())
}
static CODE_ATTEMPTS: OnceLock<Mutex<HashMap<String, (u8, Instant)>>> = OnceLock::new();
fn code_is_blocked(ip: &str) -> bool {
    CODE_ATTEMPTS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .ok()
        .and_then(|mut attempts| {
            attempts.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(600));
            attempts.get(ip).map(|(count, _)| *count >= 10)
        })
        .unwrap_or(false)
}
fn record_bad_code(ip: &str) {
    if let Ok(mut attempts) = CODE_ATTEMPTS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    {
        let entry = attempts.entry(ip.to_owned()).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= Duration::from_secs(600) {
            *entry = (0, Instant::now());
        }
        entry.0 = entry.0.saturating_add(1);
    }
}
pub(crate) fn student_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
fn valid_code(
    request: &Request,
    params: &[(String, String)],
    code: &str,
) -> Result<(), Response<std::io::Cursor<Vec<u8>>>> {
    let ip = request_ip(request);
    if code_is_blocked(&ip) {
        return Err(error(429, "Trop de tentatives. Réessayez dans 10 minutes."));
    }
    if value(params, "code") != Some(code) {
        record_bad_code(&ip);
        return Err(error(403, "Code incorrect."));
    }
    Ok(())
}
fn correct_answers(question: &crate::Question) -> Vec<usize> {
    if question.correct_answers.is_empty() {
        vec![question.correct]
    } else {
        question.correct_answers.clone()
    }
}

pub(crate) fn grade_submission(
    quiz: &Quiz,
    answers: &[serde_json::Value],
    question_stats: &mut Vec<Vec<usize>>,
) -> (usize, Vec<Vec<usize>>) {
    let mut score = 0;
    let mut canonical_answers = vec![Vec::new(); quiz.questions.len()];
    for (index, (question, answer)) in quiz.questions.iter().zip(answers.iter()).enumerate() {
        let mut selected = answer
            .as_array()
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| value.as_u64().map(|n| n as usize))
                    .collect::<Vec<_>>()
            })
            .or_else(|| answer.as_u64().map(|n| vec![n as usize]))
            .unwrap_or_default();
        selected.retain(|&choice| choice < question.choices.len());
        selected.sort_unstable();
        selected.dedup();
        let mut expected = correct_answers(question);
        expected.sort_unstable();
        expected.dedup();
        if selected == expected {
            score += 1;
        }
        if question_stats.len() <= index {
            question_stats.resize_with(index + 1, Vec::new);
        }
        if question_stats[index].len() < question.choices.len() {
            question_stats[index].resize(question.choices.len(), 0);
        }
        for choice in &selected {
            if let Some(count) = question_stats[index].get_mut(*choice) {
                *count += 1;
            }
        }
        canonical_answers[index] = selected;
    }
    (score, canonical_answers)
}
fn send(
    mut request: Request,
    state: &Arc<Mutex<ServerState>>,
    code: &str,
    result_sender: &Sender<QuizResult>,
) {
    let url = request.url().to_owned();
    let path = url.split('?').next().unwrap_or("/");
    let response = match (request.method().clone(), path) {
        (Method::Options, _) => json(200, &serde_json::json!({"ok": true})),
        (Method::Get, "/") | (Method::Get, "/index.html") => {
            let header = Header::from_bytes(
                b"Content-Type".as_slice(),
                b"text/html; charset=utf-8".as_slice(),
            )
            .unwrap();
            Response::from_string(include_str!("../eleve/index.html")).with_header(header)
        }
        (Method::Get, "/api/info") => {
            let active = state.lock().ok().is_some_and(|state| state.session.active);
            json(200, &serde_json::json!({"active": active}))
        }
        (Method::Get, "/api/session") => {
            let query = url.split_once('?').map(|(_, query)| query).unwrap_or("");
            let params =
                serde_urlencoded::from_str::<Vec<(String, String)>>(query).unwrap_or_default();
            match valid_code(&request, &params, code) {
                Err(response) => response,
                Ok(()) => match state.lock() {
                    Ok(state) if state.session.active => {
                        let taken = state
                            .session
                            .results
                            .iter()
                            .filter_map(|result| result.student_id)
                            .collect::<Vec<_>>();
                        let students = state
                            .students
                            .iter()
                            .filter(|(id, _)| !taken.contains(id))
                            .map(|(_, name)| name.clone())
                            .collect();
                        json(
                            200,
                            &PublicSession {
                                active: true,
                                students,
                                taken,
                                quiz: state.quiz.title.clone(),
                            },
                        )
                    }
                    Ok(_) => error(403, "La session est terminée."),
                    Err(_) => error(500, "Données indisponibles."),
                },
            }
        }
        (Method::Post, "/api/join") => {
            let params = match form(&mut request) {
                Ok(params) => params,
                Err(()) => {
                    let _ =
                        request.respond(error(413, "Corps POST invalide ou supérieur à 64 Ko."));
                    return;
                }
            };
            let student = value(&params, "student").unwrap_or("").to_owned();
            match valid_code(&request, &params, code) {
                Err(response) => response,
                Ok(()) => match state.lock() {
                    Ok(mut state) => {
                        if !state.session.active {
                            error(403, "La session est fermée.")
                        } else if state.quiz.questions.is_empty() {
                            error(409, "Le QCM n’a aucune question.")
                        } else if !state.students.iter().any(|(_, name)| name == &student) {
                            error(403, "Choisissez un nom dans la liste de la classe.")
                        } else if state
                            .session
                            .results
                            .iter()
                            .any(|result| result.student.eq_ignore_ascii_case(&student))
                        {
                            error(409, "Une réponse a déjà été enregistrée pour ce nom.")
                        } else if state
                            .session
                            .tokens
                            .iter()
                            .any(|(name, _)| name.eq_ignore_ascii_case(&student))
                        {
                            error(409, "Ce nom est déjà connecté au QCM.")
                        } else {
                            match student_token() {
                                Ok(token) => {
                                    state.session.tokens.push((student.clone(), token.clone()));
                                    json(
                                        200,
                                        &JoinResult {
                                            token,
                                            quiz: state.public_quiz.clone(),
                                        },
                                    )
                                }
                                Err(_) => error(500, "Impossible de générer un jeton sécurisé."),
                            }
                        }
                    }
                    Err(_) => error(500, "Données indisponibles."),
                },
            }
        }
        (Method::Post, "/api/submit") => {
            let params = match form(&mut request) {
                Ok(params) => params,
                Err(()) => {
                    let _ =
                        request.respond(error(413, "Corps POST invalide ou supérieur à 64 Ko."));
                    return;
                }
            };
            let student = value(&params, "student").unwrap_or("").to_owned();
            let token = value(&params, "token").unwrap_or("").to_owned();
            let answers = serde_json::from_str::<Vec<serde_json::Value>>(
                value(&params, "answers").unwrap_or("[]"),
            );
            match valid_code(&request, &params, code) {
                Err(response) => response,
                Ok(()) => match (state.lock(), answers) {
                    (Ok(mut state), Ok(answers)) if state.session.active => {
                        if !state.session.tokens.iter().any(|(name, saved)| {
                            name.eq_ignore_ascii_case(&student) && saved == &token
                        }) {
                            error(403, "Cette connexion n’est pas autorisée.")
                        } else if state
                            .session
                            .results
                            .iter()
                            .any(|result| result.student.eq_ignore_ascii_case(&student))
                        {
                            error(409, "Une réponse a déjà été enregistrée.")
                        } else if answers.len() != state.quiz.questions.len() {
                            error(400, "Nombre de réponses invalide.")
                        } else {
                            let mut question_stats = state.session.question_stats.clone();
                            let (score, canonical_answers) =
                                grade_submission(&state.quiz, &answers, &mut question_stats);
                            state.session.question_stats = question_stats;
                            let student_id = state
                                .students
                                .iter()
                                .find(|(_, name)| name.eq_ignore_ascii_case(&student))
                                .map(|(id, _)| *id);
                            let result = QuizResult {
                                student: student.clone(),
                                student_id,
                                answers: canonical_answers
                                    .iter()
                                    .map(|answer| answer.first().copied().unwrap_or(usize::MAX))
                                    .collect(),
                                score,
                                multi_answers: Some(canonical_answers),
                            };
                            state.session.results.push(result.clone());
                            state.session.tokens.retain(|(_, saved)| saved != &token);
                            let _ = result_sender.send(result);
                            json(
                                200,
                                &ResultView {
                                    score,
                                    total: state.quiz.questions.len(),
                                },
                            )
                        }
                    }
                    (Ok(_), Ok(_)) => error(403, "La session est fermée."),
                    (Ok(_), Err(_)) => error(400, "Réponses invalides."),
                    (Err(_), _) => error(500, "Données indisponibles."),
                },
            }
        }
        _ => error(404, "Page introuvable."),
    };
    let _ = request.respond(response);
}

pub fn serve(
    server: Server,
    state: Arc<Mutex<ServerState>>,
    code: String,
    result_sender: Sender<QuizResult>,
) {
    let (requests_tx, requests_rx) = std::sync::mpsc::sync_channel(16);
    let requests_rx = Arc::new(Mutex::new(requests_rx));
    for _ in 0..6 {
        let requests = Arc::clone(&requests_rx);
        let state = Arc::clone(&state);
        let code = code.clone();
        let sender = result_sender.clone();
        thread::spawn(move || {
            loop {
                let request = requests
                    .lock()
                    .ok()
                    .and_then(|receiver| receiver.recv().ok());
                let Some(request) = request else { break };
                send(request, &state, &code, &sender);
            }
        });
    }
    loop {
        if !state.lock().ok().is_some_and(|state| state.session.active) {
            break;
        }
        match server.recv_timeout(Duration::from_millis(250)) {
            Ok(Some(request)) => {
                let _ = requests_tx.try_send(request);
            }
            Ok(None) => {}
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Question;

    #[test]
    fn server_generates_128_bit_hex_tokens() {
        let token = student_token().unwrap();
        assert_eq!(token.len(), 32);
        assert!(token.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }

    #[test]
    fn response_headers_do_not_allow_cross_origin_access() {
        let response = json(200, &serde_json::json!({"ok": true}));
        assert!(!response.headers().iter().any(|header| {
            header
                .field
                .as_str()
                .as_str()
                .eq_ignore_ascii_case("Access-Control-Allow-Origin")
        }));
    }

    #[test]
    fn public_quiz_and_grade_submission_score_shuffled_questions_and_choices() {
        let quiz = Quiz {
            cover: None,
            title: "Maths".into(),
            shuffle_questions: true,
            shuffle_answers: true,
            questions: vec![
                Question {
                    prompt: "2 + 2 ?".into(),
                    choices: vec!["1".into(), "4".into(), "5".into(), "9".into()],
                    correct: 1,
                    correct_answers: vec![1],
                    audio: None,
                    audio_seconds: 0,
                },
                Question {
                    prompt: "Nombres pairs".into(),
                    choices: vec!["2".into(), "3".into(), "4".into(), "5".into()],
                    correct: 0,
                    correct_answers: vec![0, 2],
                    audio: None,
                    audio_seconds: 0,
                },
                Question {
                    prompt: "3 x 3 ?".into(),
                    choices: vec!["6".into(), "9".into(), "12".into(), "15".into()],
                    correct: 1,
                    correct_answers: vec![1],
                    audio: None,
                    audio_seconds: 0,
                },
            ],
            ..Quiz::default()
        };
        let public = public_quiz(&quiz).unwrap();
        assert_eq!(public.questions.len(), 3);
        let mut sorted_order = public.order.clone();
        sorted_order.sort_unstable();
        assert_eq!(sorted_order, vec![0, 1, 2]);

        let mut canonical = vec![serde_json::Value::Null; quiz.questions.len()];
        for (display_idx, pq) in public.questions.iter().enumerate() {
            let orig_q = &quiz.questions[pq.original_index];
            for (choice_pos, mapped) in pq.choice_map.iter().enumerate() {
                assert_eq!(pq.choices[choice_pos], orig_q.choices[*mapped]);
            }
            let expected = correct_answers(orig_q);
            let selected_values: Vec<usize> = pq
                .choice_map
                .iter()
                .copied()
                .filter(|orig_choice| expected.contains(orig_choice))
                .collect();
            canonical[public.order[display_idx]] = if pq.is_multi {
                serde_json::json!(selected_values)
            } else {
                serde_json::json!(selected_values[0])
            };
        }

        let mut stats = vec![vec![0; 4]; 3];
        let (score, recorded) = grade_submission(&quiz, &canonical, &mut stats);
        assert_eq!(score, 3);
        assert_eq!(recorded, vec![vec![1], vec![0, 2], vec![1]]);
        assert_eq!(stats[0], vec![0, 1, 0, 0]);
        assert_eq!(stats[1], vec![1, 0, 1, 0]);
        assert_eq!(stats[2], vec![0, 1, 0, 0]);
    }

    #[test]
    fn grade_submission_filters_invalid_and_duplicate_choices() {
        let quiz = Quiz {
            questions: vec![Question {
                prompt: "Multi".into(),
                choices: vec!["A".into(), "B".into(), "C".into(), "D".into()],
                correct: 0,
                correct_answers: vec![0, 2],
                audio: None,
                audio_seconds: 0,
            }],
            ..Quiz::default()
        };
        let mut stats = Vec::new();
        let answers = vec![serde_json::json!([2, 0, 2, 99])];
        let (score, recorded) = grade_submission(&quiz, &answers, &mut stats);
        assert_eq!(score, 1);
        assert_eq!(recorded, vec![vec![0, 2]]);
        assert_eq!(stats, vec![vec![1, 0, 1, 0]]);
    }
}
