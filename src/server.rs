use crate::{Data, QuizResult, save};
use serde::Serialize;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tiny_http::{Header, Method, Request, Response, Server};

#[derive(Serialize)]
struct PublicSession {
    active: bool,
    students: Vec<String>,
    taken: Vec<String>,
    quiz: String,
}
#[derive(Serialize)]
struct PublicQuiz {
    title: String,
    questions: Vec<PublicQuestion>,
    time_limit_seconds: u32,
}
#[derive(Serialize)]
struct PublicQuestion {
    prompt: String,
    choices: Vec<String>,
    is_multi: bool,
    original_index: usize,
    correct_answers: Vec<usize>,
    choice_map: Vec<usize>,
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

fn json<T: Serialize>(status: u16, value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    let mut response = Response::from_data(body).with_status_code(status);
    for (key, value) in [
        ("Content-Type", "application/json; charset=utf-8"),
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Methods", "GET, POST, OPTIONS"),
        ("Access-Control-Allow-Headers", "Content-Type"),
    ] {
        if let Ok(header) = Header::from_bytes(key.as_bytes(), value.as_bytes()) {
            response.add_header(header);
        }
    }
    response
}
fn error(status: u16, message: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    json(
        status,
        &ErrorView {
            error: message.into(),
        },
    )
}
fn form(request: &mut Request) -> Vec<(String, String)> {
    let mut body = String::new();
    let _ = request.as_reader().read_to_string(&mut body);
    serde_urlencoded::from_str(&body).unwrap_or_default()
}
fn value<'a>(form: &'a [(String, String)], key: &str) -> Option<&'a str> {
    form.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}
fn public_quiz(data: &Data, class: usize, quiz: usize) -> Option<PublicQuiz> {
    let quiz = data.classes.get(class)?.quizzes.get(quiz)?;
    let seed_base = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos() as u64;
    let mut questions = quiz
        .questions
        .iter()
        .enumerate()
        .map(|(index, q)| PublicQuestion {
            prompt: q.prompt.clone(),
            choices: q.choices.clone(),
            is_multi: q.correct_answers.len() > 1,
            original_index: index,
            correct_answers: if q.correct_answers.is_empty() {
                vec![q.correct]
            } else {
                q.correct_answers.clone()
            },
            choice_map: {
                let mut map = (0..q.choices.len()).collect::<Vec<_>>();
                if quiz.shuffle_answers {
                    let mut seed = seed_base.wrapping_add(index as u64);
                    for i in (1..map.len()).rev() {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                        map.swap(i, (seed as usize) % (i + 1));
                    }
                }
                map
            },
        })
        .collect::<Vec<_>>();
    if quiz.shuffle_questions {
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos() as u64;
        for i in (1..questions.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (seed as usize) % (i + 1);
            questions.swap(i, j);
        }
    }
    Some(PublicQuiz {
        title: quiz.title.clone(),
        questions,
        time_limit_seconds: quiz.timer_seconds,
    })
}
fn send(
    mut request: Request,
    data: &Arc<Mutex<Data>>,
    class: usize,
    quiz_index: usize,
    code: &str,
) {
    let url = request.url().to_owned();
    let path = url.split('?').next().unwrap_or("/");
    let response = match (request.method().clone(), path) {
        (Method::Options, _) => json(200, &serde_json::json!({"ok": true})),
        (Method::Get, "/") | (Method::Get, "/index.html") => {
            let header =
                Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
            Response::from_string(include_str!("../eleve/index.html")).with_header(header)
        }
        (Method::Get, "/api/info") => {
            let active = data
                .lock()
                .ok()
                .and_then(|d| {
                    d.classes
                        .get(class)?
                        .quizzes
                        .get(quiz_index)?
                        .sessions
                        .iter()
                        .find(|s| s.code == code)
                        .map(|s| s.active)
                })
                .unwrap_or(false);
            json(200, &serde_json::json!({"active": active}))
        }
        (Method::Get, "/api/session") => {
            let query = url.split_once('?').map(|(_, q)| q).unwrap_or("");
            let params: Vec<(String, String)> =
                serde_urlencoded::from_str(query).unwrap_or_default();
            if value(&params, "code") != Some(code) {
                error(403, "Code incorrect.")
            } else if let Ok(data) = data.lock() {
                if let Some(class_data) = data.classes.get(class) {
                    if let Some(quiz) = class_data.quizzes.get(quiz_index) {
                        if quiz.sessions.iter().any(|s| s.code == code && s.active) {
                            json(
                                200,
                                &PublicSession {
                                    active: true,
                                    students: class_data
                                        .students
                                        .iter()
                                        .map(|s| format!("{} {}", s.first, s.last))
                                        .collect(),
                                    taken: quiz
                                        .sessions
                                        .iter()
                                        .find(|s| s.code == code)
                                        .map(|s| {
                                            s.results
                                                .iter()
                                                .map(|r| r.student.clone())
                                                .chain(
                                                    s.tokens.iter().map(|(name, _)| name.clone()),
                                                )
                                                .collect()
                                        })
                                        .unwrap_or_default(),
                                    quiz: quiz.title.clone(),
                                },
                            )
                        } else {
                            error(403, "La session est terminée.")
                        }
                    } else {
                        error(404, "QCM introuvable.")
                    }
                } else {
                    error(404, "Classe introuvable.")
                }
            } else {
                error(500, "Données indisponibles.")
            }
        }
        (Method::Post, "/api/join") => {
            let params = form(&mut request);
            let student = value(&params, "student").unwrap_or("").to_owned();
            if value(&params, "code") != Some(code) {
                error(403, "Code incorrect.")
            } else if let Ok(mut data) = data.lock() {
                let allowed = data.classes.get(class).is_some_and(|c| {
                    c.students
                        .iter()
                        .any(|s| format!("{} {}", s.first, s.last) == student)
                });
                let snapshot = public_quiz(&data, class, quiz_index);
                if !allowed {
                    error(403, "Choisissez un nom dans la liste de la classe.")
                } else if let Some(quiz) = data
                    .classes
                    .get_mut(class)
                    .and_then(|c| c.quizzes.get_mut(quiz_index))
                {
                    if let Some(session) = quiz
                        .sessions
                        .iter_mut()
                        .find(|s| s.code == code && s.active)
                    {
                        if !session.results.is_empty() && quiz.questions.is_empty() {
                            error(409, "Le QCM n’a aucune question.")
                        } else if session
                            .results
                            .iter()
                            .any(|r| r.student.eq_ignore_ascii_case(&student))
                        {
                            error(409, "Une réponse a déjà été enregistrée pour ce nom.")
                        } else if session
                            .tokens
                            .iter()
                            .any(|(name, _)| name.eq_ignore_ascii_case(&student))
                        {
                            error(409, "Ce nom est déjà connecté au QCM.")
                        } else {
                            let token = format!(
                                "{:x}{:x}",
                                std::process::id(),
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_nanos())
                                    .unwrap_or(0)
                            );
                            session.tokens.push((student, token.clone()));
                            if let Some(quiz) = snapshot {
                                json(200, &JoinResult { token, quiz })
                            } else {
                                error(404, "QCM introuvable.")
                            }
                        }
                    } else {
                        error(403, "La session est fermée.")
                    }
                } else {
                    error(404, "QCM introuvable.")
                }
            } else {
                error(500, "Données indisponibles.")
            }
        }
        (Method::Post, "/api/submit") => {
            let params = form(&mut request);
            let student = value(&params, "student").unwrap_or("").to_owned();
            let token = value(&params, "token").unwrap_or("").to_owned();
            let answers: Vec<serde_json::Value> =
                serde_json::from_str(value(&params, "answers").unwrap_or("[]")).unwrap_or_default();
            if value(&params, "code") != Some(code) {
                error(403, "Code incorrect.")
            } else if let Ok(mut data) = data.lock() {
                let quiz_settings = data
                    .classes
                    .get(class)
                    .and_then(|c| c.quizzes.get(quiz_index))
                    .map(|q| {
                        (
                            q.questions
                                .iter()
                                .map(|question| {
                                    if question.correct_answers.is_empty() {
                                        vec![question.correct]
                                    } else {
                                        question.correct_answers.clone()
                                    }
                                })
                                .collect::<Vec<_>>(),
                            q.questions
                                .iter()
                                .map(|question| question.correct_answers.len() > 1)
                                .collect::<Vec<_>>(),
                            q.questions
                                .iter()
                                .map(|question| question.correct_answers.clone())
                                .collect::<Vec<_>>(),
                            q.shuffle_questions,
                        )
                    });
                if let Some((correct, multi_answers, _original_correct, shuffle_questions)) =
                    quiz_settings
                {
                    let maps = public_quiz(&data, class, quiz_index)
                        .map(|q| {
                            q.questions
                                .iter()
                                .map(|question| question.choice_map.clone())
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    if answers.len() != correct.len() {
                        error(400, "Nombre de réponses invalide.")
                    } else if let Some(session) = data
                        .classes
                        .get_mut(class)
                        .and_then(|c| c.quizzes.get_mut(quiz_index))
                        .and_then(|q| q.sessions.iter_mut().find(|s| s.code == code && s.active))
                    {
                        let _shuffle_questions = shuffle_questions;
                        if !session.tokens.iter().any(|(name, saved_token)| {
                            name.eq_ignore_ascii_case(&student) && saved_token == &token
                        }) {
                            error(403, "Cette connexion n’est pas autorisée.")
                        } else if session
                            .results
                            .iter()
                            .any(|r| r.student.eq_ignore_ascii_case(&student))
                        {
                            error(409, "Une réponse a déjà été enregistrée.")
                        } else {
                            let score = correct
                                .iter()
                                .zip(&answers)
                                .enumerate()
                                .filter(|(index, (expected, answer))| {
                                    if multi_answers.get(*index).copied().unwrap_or(false) {
                                        let mut chosen = answer
                                            .as_array()
                                            .map(|a| {
                                                a.iter()
                                                    .filter_map(|v| v.as_u64())
                                                    .map(|v| v as usize)
                                                    .collect::<Vec<_>>()
                                            })
                                            .unwrap_or_default();
                                        let mut expected = (*expected).clone();
                                        chosen.sort_unstable();
                                        expected.sort_unstable();
                                        chosen == *expected
                                    } else {
                                        answer
                                            .as_u64()
                                            .is_some_and(|v| expected.contains(&(v as usize)))
                                    }
                                })
                                .count();
                            let total = correct.len();
                            let mut canonical_answers =
                                vec![serde_json::Value::Null; answers.len()];
                            for (index, answer) in answers.iter().enumerate() {
                                let map = maps.get(index).cloned().unwrap_or_default();
                                let selected = answer
                                    .as_array()
                                    .map(|a| {
                                        a.iter()
                                            .filter_map(|v| v.as_u64())
                                            .map(|n| n as usize)
                                            .collect::<Vec<_>>()
                                    })
                                    .unwrap_or_else(|| {
                                        answer
                                            .as_u64()
                                            .map(|n| vec![n as usize])
                                            .unwrap_or_default()
                                    });
                                canonical_answers[index] = serde_json::json!(
                                    selected
                                        .iter()
                                        .filter_map(|choice| map.get(*choice).copied())
                                        .collect::<Vec<_>>()
                                );
                            }
                            let mut question_stats = session.question_stats.clone();
                            for (idx, answer) in canonical_answers.iter().enumerate() {
                                if let Some(counts) = question_stats.get_mut(idx) {
                                    if multi_answers.get(idx).copied().unwrap_or(false) {
                                        if let Some(selected) = answer.as_array() {
                                            for choice in selected
                                                .iter()
                                                .filter_map(|n| n.as_u64())
                                                .map(|n| n as usize)
                                            {
                                                if choice < counts.len() {
                                                    counts[choice] += 1;
                                                }
                                            }
                                        }
                                    } else if let Some(choice) = answer.as_u64().map(|n| n as usize)
                                    {
                                        if choice < counts.len() {
                                            counts[choice] += 1;
                                        }
                                    }
                                }
                            }
                            session.question_stats = question_stats;
                            session.results.push(QuizResult {
                                student,
                                answers: canonical_answers
                                    .iter()
                                    .map(|v| v.as_u64().unwrap_or(usize::MAX as u64) as usize)
                                    .collect(),
                                score,
                                multi_answers: Some(
                                    canonical_answers
                                        .iter()
                                        .map(|v| {
                                            v.as_array()
                                                .map(|a| {
                                                    a.iter()
                                                        .filter_map(|n| n.as_u64())
                                                        .map(|n| n as usize)
                                                        .collect()
                                                })
                                                .unwrap_or_default()
                                        })
                                        .collect(),
                                ),
                            });
                            session
                                .tokens
                                .retain(|(_, saved_token)| saved_token != &token);
                            save(&data);
                            json(200, &ResultView { score, total })
                        }
                    } else {
                        error(403, "La session est fermée.")
                    }
                } else {
                    error(404, "QCM introuvable.")
                }
            } else {
                error(500, "Données indisponibles.")
            }
        }
        _ => error(404, "Page introuvable."),
    };
    let _ = request.respond(response);
}
pub fn serve(server: Server, data: Arc<Mutex<Data>>, class: usize, quiz: usize, code: String) {
    loop {
        let active = data
            .lock()
            .ok()
            .and_then(|d| {
                d.classes
                    .get(class)?
                    .quizzes
                    .get(quiz)?
                    .sessions
                    .iter()
                    .find(|s| s.code == code)
                    .map(|s| s.active)
            })
            .unwrap_or(false);
        if !active {
            break;
        }
        match server.recv_timeout(Duration::from_millis(250)) {
            Ok(Some(request)) => send(request, &data, class, quiz, &code),
            Ok(None) => {}
            Err(_) => break,
        }
    }
}
