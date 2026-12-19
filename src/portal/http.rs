//! Transport HTTP du portail : serveur, routes, fichiers servis.
use super::*;
use crate::server::{MAX_POST_BYTES, error, form, json, request_ip, value};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
};
use std::thread;
use tiny_http::{Header, Method, Request, Response, Server};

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
    results: Sender<PortalEvent>,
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
    results: &Sender<PortalEvent>,
) -> StepView {
    if let Some(submission) = submission {
        let _ = results.send(PortalEvent::Quiz(submission));
    }
    view
}

fn respond(
    mut request: Request,
    state: &Arc<Mutex<PortalState>>,
    results: &Sender<PortalEvent>,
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
        (Method::Get, "/") | (Method::Get, "/index.html") | (Method::Get, "/diagnostic") => {
            let page = if path == "/diagnostic" {
                include_str!("../../eleve/diagnostic.html")
            } else {
                include_str!("../../eleve/portail.html")
            };
            let mut response = Response::from_string(page);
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
        (Method::Get, "/api/diag") => reply(state.diag_home(&text("token"))),
        (Method::Get, "/api/diag/task") => reply(match parse_kind(&text("kind")) {
            Some(kind) => state.diag_task(&text("token"), kind),
            None => fail(400, "Épreuve inconnue."),
        }),
        (Method::Post, "/api/diag/submit") => reply(match parse_kind(&text("kind")) {
            Some(kind) => state
                .diag_submit(
                    &text("token"),
                    kind,
                    &text("answers"),
                    &text("text"),
                    number("seconds").unwrap_or(0).min(u64::from(u32::MAX)) as u32,
                )
                .map(|event| {
                    let _ = results.send(event);
                    serde_json::json!({"ok": true})
                }),
            None => fail(400, "Épreuve inconnue."),
        }),
        (Method::Get, "/api/diag/audio") => {
            let path = parse_kind(&text("kind"))
                .and_then(|kind| state.diag_audio(&text("token"), kind, &text("clip")));
            drop(state);
            let _ = request.respond(media_response(path));
            return;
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
