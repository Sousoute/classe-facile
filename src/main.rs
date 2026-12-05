#![allow(
    clippy::collapsible_if,
    clippy::manual_is_multiple_of,
    clippy::manual_next_back,
    clippy::possible_missing_else
)]

use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, RichText, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
};
mod server;
mod theme;
mod wheel;

use theme::{BACKGROUND, BLUE, GREEN, INK, MUTED, PALE_BLUE};

#[derive(Serialize, Deserialize, Default, Clone)]
struct Data {
    classes: Vec<Classroom>,
    active_class: usize,
    #[serde(default)]
    next_student_id: u64,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Classroom {
    name: String,
    students: Vec<Student>,
    grades: Vec<Grade>,
    seats: Vec<Option<usize>>,
    #[serde(default = "default_class_icon")]
    icon: String,
    #[serde(default)]
    quizzes: Vec<Quiz>,
    #[serde(default)]
    plans: Vec<SeatingPlan>,
    #[serde(default)]
    current_plan: usize,
    #[serde(default)]
    periods: Vec<String>,
    #[serde(default)]
    appreciations: Vec<Appreciation>,
    #[serde(default)]
    quiz_folders: Vec<String>,
    #[serde(default)]
    wheel_excluded_ids: Vec<u64>,
    #[serde(default = "default_desk_id")]
    next_desk_id: u64,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Student {
    #[serde(default)]
    id: u64,
    first: String,
    last: String,
    #[serde(default)]
    photo: Option<String>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Grade {
    title: String,
    date: String,
    max: f32,
    scores: Vec<Option<f32>>,
    #[serde(default)]
    scores_by_student_id: std::collections::HashMap<u64, Option<f32>>,
    #[serde(default = "default_coefficient")]
    coefficient: f32,
    #[serde(default = "default_period")]
    period: String,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct SeatingPlan {
    name: String,
    rows: usize,
    columns: usize,
    seats: Vec<Option<usize>>,
    #[serde(default)]
    student_ids: Vec<Option<u64>>,
    #[serde(default)]
    desk_positions: Vec<DeskPosition>,
    #[serde(default)]
    desk_positions_initialized: bool,
}
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
struct DeskPosition {
    #[serde(default)]
    id: u64,
    student_id: u64,
    x: f32,
    y: f32,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Appreciation {
    student: usize,
    period: String,
    text: String,
    #[serde(default)]
    student_id: u64,
}
fn default_coefficient() -> f32 {
    1.0
}
fn default_period() -> String {
    "Trimestre 1".into()
}
fn default_class_icon() -> String {
    "📘".into()
}
fn default_desk_id() -> u64 {
    1
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Quiz {
    title: String,
    questions: Vec<Question>,
    responses: Vec<Option<usize>>,
    #[serde(default)]
    published: bool,
    #[serde(default)]
    sessions: Vec<QuizSession>,
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    shuffle_questions: bool,
    #[serde(default)]
    shuffle_answers: bool,
    #[serde(default)]
    timer_seconds: u32,
}
#[derive(Clone)]
struct ServerState {
    students: Vec<(u64, String)>,
    quiz: Quiz,
    session: QuizSession,
    public_quiz: server::PublicQuiz,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct QuizSession {
    code: String,
    active: bool,
    results: Vec<QuizResult>,
    #[serde(default)]
    tokens: Vec<(String, String)>,
    #[serde(default)]
    question_stats: Vec<Vec<usize>>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct QuizResult {
    student: String,
    answers: Vec<usize>,
    #[serde(default)]
    student_id: Option<u64>,
    score: usize,
    #[serde(default)]
    multi_answers: Option<Vec<Vec<usize>>>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Question {
    prompt: String,
    choices: Vec<String>,
    correct: usize,
    #[serde(default)]
    correct_answers: Vec<usize>,
}
fn remove_student_records(
    class: &mut Classroom,
    index: usize,
    clear_all_tokens: bool,
) -> Option<String> {
    if index >= class.students.len() {
        return None;
    }
    let removed = class.students.remove(index);
    let student_id = removed.id;
    let student_name = format!("{} {}", removed.first, removed.last);
    for grade in &mut class.grades {
        grade.scores_by_student_id.remove(&student_id);
        if index < grade.scores.len() {
            grade.scores.remove(index);
        }
    }
    class.appreciations.retain(|appreciation| {
        appreciation.student_id != student_id
            && !(appreciation.student_id == 0 && appreciation.student == index)
    });
    for appreciation in &mut class.appreciations {
        if appreciation.student > index {
            appreciation.student -= 1;
        }
    }
    class.wheel_excluded_ids.retain(|&id| id != student_id);
    for seat in &mut class.seats {
        if let Some(student) = seat {
            if *student == index {
                *seat = None;
            } else if *student > index {
                *student -= 1;
            }
        }
    }
    for plan in &mut class.plans {
        for seat in &mut plan.seats {
            if seat.is_some_and(|student| student == index) {
                *seat = None;
            } else if let Some(student) = seat
                && *student > index
            {
                *student -= 1;
            }
        }
        for id in &mut plan.student_ids {
            if *id == Some(student_id) {
                *id = None;
            }
        }
        for desk in &mut plan.desk_positions {
            if desk.student_id == student_id {
                desk.student_id = 0;
            }
        }
    }
    for quiz in &mut class.quizzes {
        for session in &mut quiz.sessions {
            session.results.retain(|result| {
                result.student_id != Some(student_id)
                    && !result.student.eq_ignore_ascii_case(&student_name)
            });
            if clear_all_tokens {
                session.tokens.clear();
            } else {
                session
                    .tokens
                    .retain(|(name, _)| !name.eq_ignore_ascii_case(&student_name));
            }
        }
    }
    removed.photo
}

impl Classroom {
    fn new(name: String) -> Self {
        let primary_plan = SeatingPlan {
            name: "Plan principal".into(),
            rows: 4,
            columns: 6,
            seats: vec![None; 24],
            student_ids: vec![None; 24],
            desk_positions: vec![],
            desk_positions_initialized: true,
        };
        Self {
            name,
            students: vec![],
            grades: vec![],
            seats: vec![None; 24],
            icon: "📘".into(),
            quizzes: vec![],
            plans: vec![primary_plan],
            current_plan: 0,
            periods: vec![
                "Trimestre 1".into(),
                "Trimestre 2".into(),
                "Trimestre 3".into(),
            ],
            appreciations: vec![],
            quiz_folders: vec![],
            wheel_excluded_ids: vec![],
            next_desk_id: 1,
        }
    }
}
struct InstanceLock(fs::File);
impl InstanceLock {
    fn acquire() -> std::io::Result<Option<Self>> {
        let path = directories::BaseDirs::new()
            .map(|dirs| dirs.data_dir().join("classe-facile/app.lock"))
            .unwrap_or_else(|| PathBuf::from("classe-facile.lock"));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        use fs2::FileExt;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Some(Self(file))),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(error),
        }
    }
}
impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.0);
    }
}
fn acquire_instance_lock() -> std::io::Result<Option<InstanceLock>> {
    InstanceLock::acquire()
}
fn data_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().join(".classe-facile.json"))
        .unwrap_or_else(|| PathBuf::from(".classe-facile.json"))
}
static STORE_PASSWORD: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
fn store_password() -> &'static Mutex<Option<String>> {
    STORE_PASSWORD.get_or_init(|| Mutex::new(None))
}
fn load() -> Data {
    let result = if secure_store_exists() {
        let password=std::process::Command::new("zenity").args(["--password","--title=Déverrouiller Classe Facile","--text=Saisissez le mot de passe. En cas de perte, les données sont irrécupérables."]).output().ok().filter(|output|output.status.success()).map(|output|String::from_utf8_lossy(&output.stdout).trim().to_owned());
        let Some(password) = password else {
            set_storage_alert(
                "Déverrouillage annulé : aucune donnée chiffrée n’a été chargée.".into(),
            );
            return Data::default();
        };
        let Ok(bytes) = fs::read(secure_store_path()) else {
            set_storage_alert("Lecture du fichier chiffré impossible.".into());
            return Data::default();
        };
        let Some(plain) = decrypt_store(&bytes, password.as_bytes()) else {
            set_storage_alert(
                "Mot de passe incorrect : les données chiffrées n’ont pas pu être déverrouillées."
                    .into(),
            );
            return Data::default();
        };
        if let Ok(mut saved) = store_password().lock() {
            *saved = Some(password);
        }
        serde_json::from_slice::<Data>(&plain)
    } else {
        match fs::read(data_path()) {
            Ok(bytes) if bytes.starts_with(b"CFENC1") => return Data::default(),
            Ok(bytes) => serde_json::from_slice::<Data>(&bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Data::default(),
            Err(error) => {
                set_storage_alert(format!("Lecture des données impossible : {error}"));
                return Data::default();
            }
        }
    };
    match result {
        Ok(mut data) => {
            migrate_data(&mut data);
            if data.classes.iter().any(|class| {
                class.name == "0"
                    && class.students.is_empty()
                    && class.grades.is_empty()
                    && class.quizzes.is_empty()
            }) {
                data.classes.retain(|class| {
                    !(class.name == "0"
                        && class.students.is_empty()
                        && class.grades.is_empty()
                        && class.quizzes.is_empty())
                });
                data.active_class = data.active_class.min(data.classes.len().saturating_sub(1));
                set_storage_alert("Une classe vide nommée « 0 » a été supprimée au chargement. Les autres classes et leurs données ont été conservées.".into());
            }
            data
        }
        Err(error) => {
            let path = if secure_store_exists() {
                secure_store_path()
            } else {
                data_path()
            };
            match quarantine_corrupt_file(&path) {
                Ok(()) => set_storage_alert("Le fichier de données était invalide. Il a été conservé sous un nom .corrupt-*. Aucune sauvegarde ne l’écrasera; récupérez ou restaurez vos données avant de continuer.".into()),
                Err(rename_error) => set_storage_alert(format!("Données invalides ({error}); déplacement de protection impossible : {rename_error}. Aucune sauvegarde ne sera effectuée.")),
            }
            Data::default()
        }
    }
}
static STORAGE_ALERT: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
fn set_storage_alert(message: String) {
    if let Ok(mut alert) = STORAGE_ALERT.get_or_init(|| Mutex::new(None)).lock() {
        *alert = Some(message);
    }
}
fn quarantine_corrupt_file(path: &std::path::Path) -> std::io::Result<()> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let target = path.with_file_name(format!(
        "{}.corrupt-{stamp}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    fs::rename(path, &target)
}
fn migrate_data(data: &mut Data) {
    data.next_student_id = data.next_student_id.max(1);
    for class in &mut data.classes {
        for student in &mut class.students {
            if student.id == 0 {
                student.id = data.next_student_id;
                data.next_student_id = data.next_student_id.saturating_add(1).max(1);
            } else {
                data.next_student_id = data.next_student_id.max(student.id.saturating_add(1));
            }
        }
        for grade in &mut class.grades {
            if grade.scores_by_student_id.is_empty() {
                grade.scores_by_student_id = class
                    .students
                    .iter()
                    .zip(&grade.scores)
                    .map(|(student, score)| (student.id, *score))
                    .collect();
            }
            grade.scores = class
                .students
                .iter()
                .map(|student| {
                    grade
                        .scores_by_student_id
                        .get(&student.id)
                        .copied()
                        .flatten()
                })
                .collect();
        }
        for plan in &mut class.plans {
            for desk in &mut plan.desk_positions {
                if desk.id == 0 {
                    desk.id = data.next_student_id.saturating_add(class.next_desk_id);
                    class.next_desk_id = class.next_desk_id.saturating_add(1);
                }
                class.next_desk_id = class.next_desk_id.max(desk.id.saturating_add(1));
            }
            if !plan.desk_positions_initialized {
                plan.desk_positions = class
                    .students
                    .iter()
                    .enumerate()
                    .map(|(index, student)| DeskPosition {
                        id: index as u64 + 1,
                        student_id: student.id,
                        x: 0.08 + (index % 4) as f32 * 0.21,
                        y: 0.15 + (index / 4) as f32 * 0.20,
                    })
                    .collect();
                plan.desk_positions_initialized = true;
            }
            if plan.student_ids.is_empty() {
                plan.student_ids = plan
                    .seats
                    .iter()
                    .map(|seat| {
                        seat.and_then(|index| class.students.get(index).map(|student| student.id))
                    })
                    .collect();
            } else {
                plan.seats = plan
                    .student_ids
                    .iter()
                    .map(|id| {
                        id.and_then(|id| class.students.iter().position(|student| student.id == id))
                    })
                    .collect();
            }
        }
        for appreciation in &mut class.appreciations {
            if appreciation.student_id == 0 {
                appreciation.student_id = class
                    .students
                    .get(appreciation.student)
                    .map(|student| student.id)
                    .unwrap_or_default();
            }
            if let Some(index) = class
                .students
                .iter()
                .position(|student| student.id == appreciation.student_id)
            {
                appreciation.student = index;
            }
        }
        for quiz in &mut class.quizzes {
            for session in &mut quiz.sessions {
                for result in &mut session.results {
                    if result.student_id.is_none() {
                        let mut matches = class.students.iter().filter(|student| {
                            format!("{} {}", student.first, student.last)
                                .eq_ignore_ascii_case(&result.student)
                        });
                        let found = matches.next().map(|student| student.id);
                        result.student_id = if matches.next().is_none() {
                            found
                        } else {
                            None
                        };
                    }
                }
            }
        }
        if class.periods.is_empty() {
            class.periods = vec![
                "Trimestre 1".into(),
                "Trimestre 2".into(),
                "Trimestre 3".into(),
            ];
        }
        if class.plans.is_empty() {
            let seats = if class.seats.is_empty() {
                vec![None; 24]
            } else {
                class.seats.clone()
            };
            let columns = 6;
            let rows = seats.len().div_ceil(columns).max(1);
            class.plans.push(SeatingPlan {
                name: "Plan principal".into(),
                rows,
                columns,
                student_ids: seats
                    .iter()
                    .map(|seat| {
                        seat.and_then(|index| class.students.get(index).map(|student| student.id))
                    })
                    .collect(),
                seats,
                desk_positions: vec![],
                desk_positions_initialized: false,
            });
            class.current_plan = 0;
        }
        class.current_plan = class.current_plan.min(class.plans.len().saturating_sub(1));
        for grade in &mut class.grades {
            if grade.period.is_empty() {
                grade.period = "Trimestre 1".into();
            }
        }
    }
}
fn save(data: &Data) {
    if let Err(error) = save_inner(data) {
        set_storage_alert(format!("Sauvegarde impossible : {error}"));
    }
}
fn save_inner(data: &Data) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(data).map_err(|error| error.to_string())?;
    let encrypted = secure_store_exists();
    let destination = if encrypted {
        secure_store_path()
    } else {
        data_path()
    };
    let bytes = if encrypted {
        let saved = store_password().lock().map_err(|error| error.to_string())?;
        let password = saved
            .as_ref()
            .ok_or_else(|| "Mot de passe de sauvegarde indisponible.".to_owned())?;
        encrypt_store(&json, password.as_bytes())
            .ok_or_else(|| "Chiffrement de sauvegarde impossible.".to_owned())?
    } else {
        json
    };
    if destination.exists() {
        rotate_backups(&destination)?;
    } else if !encrypted && backup_path(&destination, 1).exists() {
        return Err("Une sauvegarde de récupération existe déjà; restaurez ou retirez-la avant de créer un nouveau fichier.".into());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temp = destination.with_extension("tmp");
    fs::write(&temp, bytes).map_err(|error| error.to_string())?;
    fs::rename(&temp, &destination).map_err(|error| error.to_string())
}
fn rotate_backups(destination: &std::path::Path) -> Result<(), String> {
    for rotation in (1..=3).rev() {
        let old = backup_path(destination, rotation);
        let new = backup_path(destination, rotation + 1);
        if rotation == 3 {
            if old.exists() {
                fs::remove_file(old).map_err(|error| error.to_string())?;
            }
        } else if old.exists() {
            fs::rename(old, new).map_err(|error| error.to_string())?;
        }
    }
    fs::copy(destination, backup_path(destination, 1)).map_err(|error| error.to_string())?;
    Ok(())
}
fn backup_path(destination: &std::path::Path, rotation: usize) -> PathBuf {
    let suffix = if rotation == 1 {
        ".bak".to_owned()
    } else {
        format!(".bak.{}", rotation - 1)
    };
    let name = destination
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(".classe-facile.json");
    destination.with_file_name(format!("{name}{suffix}"))
}
fn secure_store_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().join(".classe-facile.secure"))
        .unwrap_or_else(|| PathBuf::from(".classe-facile.secure"))
}
fn secure_store_exists() -> bool {
    secure_store_path().exists()
}
fn derive_key(password: &[u8], salt: &[u8]) -> Option<[u8; 32]> {
    let params = argon2::Params::new(19456, 2, 1, Some(32)).ok()?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut key = [0u8; 32];
    argon.hash_password_into(password, salt, &mut key).ok()?;
    Some(key)
}
fn encrypt_store(plain: &[u8], password: &[u8]) -> Option<Vec<u8>> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut salt).ok()?;
    getrandom::fill(&mut nonce).ok()?;
    let key = derive_key(password, &salt)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&key).ok()?;
    let encrypted = cipher.encrypt(XNonce::from_slice(&nonce), plain).ok()?;
    let mut out = b"CFENC1".to_vec();
    out.extend(salt);
    out.extend(nonce);
    out.extend(encrypted);
    Some(out)
}
fn decrypt_store(bytes: &[u8], password: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 46 {
        return None;
    }
    let salt = &bytes[6..22];
    let nonce = &bytes[22..46];
    let key = derive_key(password, salt)?;
    XChaCha20Poly1305::new_from_slice(&key)
        .ok()?
        .decrypt(XNonce::from_slice(nonce), &bytes[46..])
        .ok()
}
fn discover_lan_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .ok()
        .and_then(|socket| {
            socket.connect("192.0.2.1:80").ok()?;
            socket.local_addr().ok().map(|addr| addr.ip().to_string())
        })
        .unwrap_or_else(|| "127.0.0.1".into())
}
fn score_color(score: f32) -> Color32 {
    let percent = score.clamp(0.0, 100.0);
    if percent >= 75.0 {
        Color32::from_rgb(220, 247, 235)
    } else if percent >= 50.0 {
        Color32::from_rgb(255, 247, 214)
    } else {
        Color32::from_rgb(255, 231, 229)
    }
}
fn score_label(score: f32) -> &'static str {
    if score >= 75.0 {
        "● Maîtrisé"
    } else if score >= 50.0 {
        "◐ En cours"
    } else {
        "○ À renforcer"
    }
}
fn sample_stats(values: &[f32]) -> Option<(f32, f32, f32, f32, f32)> {
    if values.is_empty() {
        return None;
    }
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = if sorted.len() % 2 == 0 {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    };
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32;
    Some((
        mean,
        median,
        variance.sqrt(),
        sorted[0],
        *sorted.last().unwrap(),
    ))
}
fn draw_qr(ctx: &egui::Context, text: &str) -> Option<egui::TextureHandle> {
    let code = qrcode::QrCode::new(text).ok()?;
    let width = code.width();
    let pixels = code
        .to_colors()
        .iter()
        .map(|p| {
            if *p == qrcode::Color::Dark {
                Color32::BLACK
            } else {
                Color32::WHITE
            }
        })
        .collect::<Vec<_>>();
    let image = egui::ColorImage {
        size: [width, width],
        source_size: Vec2::new(width as f32, width as f32),
        pixels,
    };
    Some(ctx.load_texture("session_qr", image, Default::default()))
}
fn copy_student_photo(source: &str) -> Option<String> {
    let source = PathBuf::from(source);
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("img");
    let folder = directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/photos"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/photos"));
    fs::create_dir_all(&folder).ok()?;
    let name = format!(
        "photo-{}.{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
        ext
    );
    let destination = folder.join(name);
    fs::copy(source, destination.clone()).ok()?;
    Some(destination.to_string_lossy().into_owned())
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Accueil,
    Eleves,
    Notes,
    Plan,
    Qcm,
    Roulette,
}
#[derive(Default)]
struct StudentDraft {
    first: String,
    last: String,
    photo: Option<String>,
}
struct ClasseFacileApp {
    data: Data,
    server: Option<Arc<Mutex<ServerState>>>,
    server_results: Option<mpsc::Receiver<QuizResult>>,
    server_address: Option<String>,
    server_error: Option<String>,
    session_started: Option<std::time::Instant>,
    lan_ip: String,
    edit_student: Option<usize>,
    student_form_edit: bool,
    student_delete_pending: Option<usize>,
    delete_student_confirmed: bool,
    delete_quiz: Option<usize>,
    quiz_session_code: String,
    selected_quiz_folder: String,
    new_quiz_folder: String,
    show_new_quiz_folder: bool,
    renaming_quiz_folder: bool,
    page: Page,
    student_search: String,
    selected_student: Option<usize>,
    draft: StudentDraft,
    new_grade: bool,
    grade_title: String,
    grade_date: String,
    grade_period: String,
    new_period_name: String,
    show_period_editor: bool,
    grade_max: String,
    grade_coefficient: String,
    grade_scores: Vec<String>,
    grade_message: String,
    selected_period: String,
    appreciation_period: String,
    appreciation_new_period: String,
    appreciation_student: usize,
    appreciation_texts: Vec<String>,
    csv_export_message: String,
    dark_theme: bool,
    undo_stack: Vec<Data>,
    redo_stack: Vec<Data>,
    encryption_enabled: bool,
    password_first: String,
    password_disable_confirm: String,
    password_confirm: String,
    secure_message: String,
    erase_student_pending: Option<usize>,
    edit_grade: Option<usize>,
    delete_grade_pending: Option<usize>,
    edit_grade_scores: Vec<String>,
    edit_grade_title: String,
    edit_grade_date: String,
    edit_grade_max: String,
    edit_grade_period: String,
    edit_grade_coefficient: String,
    gradebook_compact: bool,
    new_class_name: String,
    class_icon: String,
    selected_quiz: Option<usize>,
    quiz_title: String,
    quiz_question: String,
    quiz_choices: [String; 4],
    quiz_correct: usize,
    quiz_correct_answers: [bool; 4],
    quiz_shuffle_questions: bool,
    quiz_shuffle_answers: bool,
    quiz_timer: String,
    quiz_draft_questions: Vec<Question>,
    quiz_answer: usize,
    quiz_selected_answer: Option<usize>,
    quiz_preview_answers: Vec<Vec<usize>>,
    quiz_result: Option<(usize, usize)>,
    new_class_dialog: bool,
    class_manager_open: bool,
    class_edit_index: Option<usize>,
    class_edit_name: String,
    class_delete_pending: Option<String>,
    qr_texture: Option<egui::TextureHandle>,
    seating_rows: String,
    seating_columns: String,
    seating_synced_plan: Option<(usize, usize)>,
    plan_name: String,
    settings_open: bool,
    student_erase_confirmed: bool,
    notice: Option<String>,
    textures: Vec<(String, egui::TextureHandle)>,
    wheel_spin: Option<(std::time::Instant, f32, f32, u64)>,
    wheel_winner_id: Option<u64>,
    wheel_elapsed_ids: Vec<u64>,
}
impl Default for ClasseFacileApp {
    fn default() -> Self {
        let encryption_enabled = secure_store_exists();
        Self {
            data: load(),
            server: None,
            server_results: None,
            server_address: None,
            server_error: None,
            session_started: None,
            lan_ip: discover_lan_ip(),
            edit_student: None,
            student_form_edit: false,
            student_delete_pending: None,
            delete_student_confirmed: false,
            delete_quiz: None,
            quiz_session_code: String::new(),
            selected_quiz_folder: "Tous les QCM".into(),
            new_quiz_folder: String::new(),
            show_new_quiz_folder: false,
            renaming_quiz_folder: false,
            page: Page::Accueil,
            student_search: String::new(),
            selected_student: None,
            draft: StudentDraft::default(),
            new_grade: false,
            grade_title: String::new(),
            grade_date: String::new(),
            grade_period: "Trimestre 1".into(),
            new_period_name: String::new(),
            show_period_editor: false,
            grade_max: "20".into(),
            grade_coefficient: "1".into(),
            grade_scores: vec![],
            grade_message: String::new(),
            selected_period: "Tous les trimestres".into(),
            appreciation_period: "Trimestre 1".into(),
            appreciation_new_period: String::new(),
            appreciation_student: 0,
            appreciation_texts: vec![],
            csv_export_message: String::new(),
            dark_theme: false,
            undo_stack: vec![],
            redo_stack: vec![],
            encryption_enabled,
            password_first: String::new(),
            password_disable_confirm: String::new(),
            password_confirm: String::new(),
            secure_message: String::new(),
            erase_student_pending: None,
            edit_grade: None,
            delete_grade_pending: None,
            edit_grade_scores: vec![],
            edit_grade_title: String::new(),
            edit_grade_date: String::new(),
            edit_grade_max: "20".into(),
            edit_grade_period: "Trimestre 1".into(),
            edit_grade_coefficient: "1".into(),
            gradebook_compact: false,
            new_class_name: String::new(),
            class_icon: "📘".into(),
            selected_quiz: None,
            quiz_title: String::new(),
            quiz_question: String::new(),
            quiz_choices: Default::default(),
            quiz_correct: 0,
            quiz_correct_answers: [false; 4],
            quiz_shuffle_questions: false,
            quiz_shuffle_answers: false,
            quiz_timer: "0".into(),
            quiz_draft_questions: vec![],
            quiz_answer: 0,
            quiz_selected_answer: None,
            quiz_preview_answers: vec![],
            quiz_result: None,
            new_class_dialog: false,
            class_manager_open: false,
            class_edit_index: None,
            class_edit_name: String::new(),
            class_delete_pending: None,
            qr_texture: None,
            seating_rows: "4".into(),
            seating_columns: "6".into(),
            seating_synced_plan: None,
            plan_name: String::new(),
            settings_open: false,
            student_erase_confirmed: false,
            notice: None,
            textures: vec![],
            wheel_spin: None,
            wheel_winner_id: None,
            wheel_elapsed_ids: vec![],
        }
    }
}
impl ClasseFacileApp {
    fn launch_quiz_server(&mut self, quiz_index: usize) -> Result<String, String> {
        if self.server.is_some() {
            return Err(
                "Une autre session est déjà ouverte. Fermez-la avant d’en démarrer une nouvelle."
                    .into(),
            );
        }
        let class_index = self.data.active_class;
        self.data
            .classes
            .get(class_index)
            .and_then(|c| c.quizzes.get(quiz_index))
            .ok_or_else(|| "QCM introuvable".to_owned())?;
        let listener = tiny_http::Server::http("0.0.0.0:0")
            .map_err(|e| format!("Impossible de démarrer le serveur : {e}"))?;
        let local_ip = self.lan_ip.clone();
        let address = listener
            .server_addr()
            .to_ip()
            .map(|a| format!("http://{}:{}", local_ip, a.port()))
            .unwrap_or_else(|| "Adresse du serveur indisponible".into());
        let mut code = String::new();
        for _ in 0..32 {
            let mut random = [0u8; 4];
            getrandom::fill(&mut random)
                .map_err(|error| format!("Génération du code impossible : {error}"))?;
            code = format!("{:06}", u32::from_ne_bytes(random) % 1_000_000);
            if !self
                .data
                .classes
                .iter()
                .flat_map(|c| &c.quizzes)
                .flat_map(|q| &q.sessions)
                .any(|s| s.code == code && s.active)
            {
                break;
            }
        }
        if self
            .data
            .classes
            .iter()
            .flat_map(|c| &c.quizzes)
            .flat_map(|q| &q.sessions)
            .any(|s| s.code == code && s.active)
        {
            return Err("Impossible de générer un code de session unique.".into());
        }
        let quiz = self.data.classes[class_index].quizzes[quiz_index].clone();
        let public = server::public_quiz(&quiz)
            .map_err(|error| format!("Préparation du QCM aléatoire impossible : {error}"))?;
        let mut session = QuizSession {
            code: code.clone(),
            active: true,
            results: vec![],
            tokens: vec![],
            question_stats: quiz
                .questions
                .iter()
                .map(|question| vec![0; question.choices.len()])
                .collect(),
        };
        if session.question_stats.len() < quiz.questions.len() {
            session
                .question_stats
                .resize_with(quiz.questions.len(), Vec::new);
        }
        self.data.classes[class_index].quizzes[quiz_index]
            .sessions
            .push(session);
        save(&self.data);
        let students = self.data.classes[class_index]
            .students
            .iter()
            .map(|student| (student.id, format!("{} {}", student.first, student.last)))
            .collect();
        let session = self.data.classes[class_index].quizzes[quiz_index]
            .sessions
            .last()
            .cloned()
            .unwrap_or_default();
        let shared = Arc::new(Mutex::new(ServerState {
            students,
            quiz,
            session,
            public_quiz: public,
        }));
        let session_code = code.clone();
        let worker_data = Arc::clone(&shared);
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || server::serve(listener, worker_data, code, sender));
        self.server_results = Some(receiver);
        self.server = Some(shared);
        self.session_started = Some(std::time::Instant::now());
        self.server_address = Some(address.clone());
        self.quiz_session_code = session_code;
        Ok(self.server_address.clone().unwrap_or_default())
    }
    fn sync_from_server(&mut self) {
        let results = self
            .server_results
            .as_ref()
            .map(|receiver| std::iter::from_fn(|| receiver.try_recv().ok()).collect::<Vec<_>>())
            .unwrap_or_default();
        let has_results = !results.is_empty();
        let session_code = self.quiz_session_code.clone();
        for result in results {
            if let Some(session) = self.current_mut().and_then(|class| {
                class
                    .quizzes
                    .iter_mut()
                    .flat_map(|quiz| &mut quiz.sessions)
                    .find(|session| session.code == session_code)
            }) {
                session.results.push(result);
            }
        }
        if has_results {
            save(&self.data);
        }
    }

    fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(self.data.clone());
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }
    fn undo(&mut self) {
        if let Some(previous) = self.undo_stack.pop() {
            self.redo_stack.push(self.data.clone());
            self.data = previous;
            save(&self.data);
            self.toast("Modification annulée.");
        }
    }
    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.data.clone());
            self.data = next;
            save(&self.data);
            self.toast("Modification rétablie.");
        }
    }
    fn erase_student_personal_data(&mut self, index: usize) {
        self.push_undo_snapshot();
        let photo = self
            .current_mut()
            .and_then(|class| remove_student_records(class, index, true));
        if let Some(photo) = photo {
            let photo_path = PathBuf::from(photo);
            let _ = fs::remove_file(photo_path);
        }
        save(&self.data);
        self.erase_student_pending = None;
        self.student_erase_confirmed = false;
        self.toast("Données personnelles de l’élève effacées du carnet local.");
    }
    fn save_encrypted(&mut self) {
        if self.password_first.len() < 10 || self.password_first != self.password_confirm {
            self.secure_message="Choisissez deux fois le même mot de passe (10 caractères minimum). Perte du mot de passe = perte définitive des données.".into();
            return;
        }
        let Ok(json) = serde_json::to_vec_pretty(&self.data) else {
            return;
        };
        let Some(cipher) = encrypt_store(&json, self.password_first.as_bytes()) else {
            self.secure_message = "Chiffrement impossible.".into();
            return;
        };
        let path = secure_store_path();
        if data_path().exists()
            && let Err(error) = rotate_backups(&data_path())
        {
            self.secure_message = format!("Sauvegarde avant chiffrement impossible : {error}");
            return;
        }
        let temp = path.with_extension("tmp");
        if fs::write(&temp, cipher).is_ok() && fs::rename(temp, &path).is_ok() {
            if let Ok(mut saved) = store_password().lock() {
                *saved = Some(self.password_first.clone());
            }
            self.encryption_enabled = true;
            if data_path().exists()
                && let Err(error) = fs::remove_file(data_path())
            {
                self.secure_message = format!(
                    "Chiffrement écrit, mais suppression du JSON en clair impossible : {error}"
                );
                return;
            }
            self.secure_message =
                "Sauvegarde chiffrée activée. Notez le mot de passe et gardez-le en lieu sûr."
                    .into();
            self.password_first.clear();
            self.password_confirm.clear();
        } else {
            self.secure_message = "Impossible d’écrire la sauvegarde chiffrée.".into();
        }
    }
    fn stop_quiz_session(&mut self, quiz_index: usize, code: &str) {
        self.sync_from_server();
        if let Some(shared) = self.server.as_ref() {
            if let Ok(mut state) = shared.lock() {
                state.session.active = false;
                if let Some(session) = self
                    .data
                    .classes
                    .get_mut(self.data.active_class)
                    .and_then(|class| class.quizzes.get_mut(quiz_index))
                    .and_then(|quiz| {
                        quiz.sessions
                            .iter_mut()
                            .find(|session| session.code == code)
                    })
                {
                    session.active = false;
                    session.results = state.session.results.clone();
                    session.question_stats = state.session.question_stats.clone();
                }
                save(&self.data);
            }
        } else if let Some(session) = self
            .current_mut()
            .and_then(|class| class.quizzes.get_mut(quiz_index))
            .and_then(|quiz| {
                quiz.sessions
                    .iter_mut()
                    .find(|session| session.code == code)
            })
        {
            session.active = false;
            save(&self.data);
        }
        self.server = None;
        self.session_started = None;
        self.server_address = None;
    }
    fn import_quiz_results(&mut self, quiz_index: usize) {
        let Some(class) = self.current() else { return };
        let Some(quiz) = class.quizzes.get(quiz_index) else {
            return;
        };
        let results = quiz
            .sessions
            .iter()
            .rev()
            .next()
            .map(|s| s.results.clone())
            .unwrap_or_default();
        if results.is_empty() {
            self.toast("Aucun résultat à importer.");
            return;
        }
        let title = format!("QCM — {}", quiz.title);
        let max = quiz.questions.len() as f32;
        let period = self.selected_period.clone();
        let scores = class
            .students
            .iter()
            .map(|student| {
                results
                    .iter()
                    .find(|result| result.student_id == Some(student.id))
                    .or_else(|| {
                        let name = format!("{} {}", student.first, student.last);
                        let mut matches = results
                            .iter()
                            .filter(|result| result.student.eq_ignore_ascii_case(&name));
                        let first = matches.next();
                        if matches.next().is_none() {
                            first
                        } else {
                            None
                        }
                    })
                    .map(|result| result.score as f32)
            })
            .collect::<Vec<_>>();
        if let Some(class) = self.current_mut() {
            class.grades.push(Grade {
                title,
                date: String::new(),
                max,
                scores_by_student_id: class
                    .students
                    .iter()
                    .zip(scores.iter())
                    .map(|(student, score)| (student.id, *score))
                    .collect(),
                scores,
                coefficient: 1.0,
                period,
            });
        }
        save(&self.data);
        self.toast("Résultats importés dans le carnet de notes.");
    }
    fn current(&self) -> Option<&Classroom> {
        self.data.classes.get(self.data.active_class)
    }
    fn current_mut(&mut self) -> Option<&mut Classroom> {
        self.data.classes.get_mut(self.data.active_class)
    }
    fn toast(&mut self, message: impl Into<String>) {
        self.notice = Some(message.into());
    }
    fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.label(RichText::new(title).size(27.0).strong().color(INK));
        ui.add_space(3.0);
        ui.label(RichText::new(sub).size(14.0).color(MUTED));
    }
    fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        egui::Frame::new()
            .fill(theme::card_fill(ui.visuals().dark_mode))
            .stroke(Stroke::new(1.0, theme::border(ui.visuals().dark_mode)))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(egui::Margin::same(20))
            .show(ui, add)
            .inner
    }
    fn primary(ui: &mut egui::Ui, text: &str) -> bool {
        ui.add_sized(
            [ui.available_width().min(260.0), 43.0],
            egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
                .fill(BLUE)
                .corner_radius(11),
        )
        .clicked()
    }
    fn photo_bytes(&mut self, path: &str) -> Option<Vec<u8>> {
        if self.textures.iter().any(|(p, _)| p == path) {
            return None;
        }
        fs::read(path).ok()
    }
    fn show_photo(&mut self, ui: &mut egui::Ui, path: Option<&str>, size: f32) {
        let Some(path) = path else {
            ui.allocate_ui_with_layout(
                Vec2::splat(size),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.painter()
                        .circle_filled(ui.min_rect().center(), size / 2.0, PALE_BLUE);
                    ui.painter().text(
                        ui.min_rect().center(),
                        egui::Align2::CENTER_CENTER,
                        "👤",
                        FontId::proportional(size * 0.44),
                        BLUE,
                    );
                },
            );
            return;
        };
        if let Some((_, texture)) = self.textures.iter().find(|(p, _)| p == path) {
            ui.add(
                egui::Image::new(texture)
                    .fit_to_exact_size(Vec2::splat(size))
                    .corner_radius(CornerRadius::same(12)),
            );
            return;
        }
        if let Some(bytes) = self.photo_bytes(path) {
            if let Ok(image) = image::load_from_memory(&bytes) {
                let image = image.thumbnail(500, 500).to_rgba8();
                let size_px = [image.width() as usize, image.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size_px, image.as_raw());
                let texture = ui
                    .ctx()
                    .load_texture(path.to_owned(), color, Default::default());
                ui.add(
                    egui::Image::new(&texture)
                        .fit_to_exact_size(Vec2::splat(size))
                        .corner_radius(CornerRadius::same(12)),
                );
                self.textures.push((path.to_owned(), texture));
                return;
            }
        }
        ui.add_sized(
            [size, size],
            egui::Label::new(RichText::new("📷").size(size * 0.45)),
        );
    }
    fn top_bar(&mut self, root_ui: &mut egui::Ui) {
        egui::Panel::top("top_v2")
            .frame(
                egui::Frame::new()
                    .fill(theme::card_fill(self.dark_theme))
                    .inner_margin(egui::Margin::symmetric(26, 15))
                    .stroke(Stroke::new(1.0, theme::border(self.dark_theme))),
            )
            .show(root_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("✦ Classe Facile")
                            .size(19.0)
                            .strong()
                            .color(theme::accent(self.dark_theme)),
                    );
                    if let Some(class) = self.current() {
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{}  {}", class.icon, class.name))
                                .size(13.0)
                                .strong()
                                .color(theme::text(self.dark_theme)),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(theme::selected_fill(self.dark_theme))
                            .corner_radius(CornerRadius::same(20))
                            .inner_margin(egui::Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("●  Données locales")
                                        .size(11.0)
                                        .strong()
                                        .color(if self.dark_theme {
                                            theme::accent(true)
                                        } else {
                                            GREEN
                                        }),
                                );
                            });
                    });
                });
                if !self.data.classes.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let mut active = self.data.active_class;
                        egui::ComboBox::from_id_salt("select_class")
                            .selected_text(self.data.classes.get(active)
                                .map(|class| format!("{}  {}", class.icon, class.name))
                                .unwrap_or_else(|| "Choisir une classe".into()))
                            .show_ui(ui, |ui| {
                                for (index, class) in self.data.classes.iter().enumerate() {
                                    ui.selectable_value(&mut active, index, format!("{}  {}", class.icon, class.name));
                                }
                            });
                        if active != self.data.active_class {
                            if self.server.is_some() {
                                self.toast("Fermez d’abord la session QCM réseau avant de changer de classe.");
                            } else {
                                self.push_undo_snapshot();
                                self.data.active_class = active;
                                self.selected_student = None;
                                self.page = Page::Accueil;
                                save(&self.data);
                            }
                        }
                        let mut icon = self.current().map(|class| class.icon.clone()).unwrap_or_else(|| "📘".into());
                        egui::ComboBox::from_id_salt("class_icon")
                            .selected_text(format!("Icône {icon}"))
                            .show_ui(ui, |ui| {
                                for option in ["📘", "🧪", "🎨", "🌍", "📐", "🧬", "🎵", "⭐", "⚽", "💻"] {
                                    ui.selectable_value(&mut icon, option.into(), option);
                                }
                            });
                        if self.current().is_some_and(|class| class.icon != icon) {
                            if let Some(class) = self.current_mut() { class.icon = icon; }
                            save(&self.data);
                        }
                        if ui.button("⚙ Gérer les classes").clicked() {
                            self.class_manager_open = true;
                            self.class_edit_index = None;
                            self.class_delete_pending = None;
                        }
                    });
                }
            });
    }
    fn sidebar(&mut self, root_ui: &mut egui::Ui) {
        // New panel ID resets any stale persisted width/position from earlier layouts.
        egui::Panel::left("sidebar_v4")
            .resizable(false)
            .exact_size(236.0)
            .frame(
                egui::Frame::new()
                    .fill(if self.dark_theme {
                        Color32::from_rgb(26, 35, 49)
                    } else {
                        theme::SIDEBAR
                    })
                    .inner_margin(egui::Margin::symmetric(16, 22))
                    .stroke(Stroke::new(1.0, theme::border(self.dark_theme))),
            )
            .show(root_ui, |ui| {
                ui.set_clip_rect(ui.max_rect());
                ui.label(
                    RichText::new("ESPACE ENSEIGNANT")
                        .size(10.0)
                        .strong()
                        .color(MUTED),
                );
                ui.add_space(14.0);
                for (page, icon, label) in [
                    (Page::Accueil, "⌂", "Vue d’ensemble"),
                    (Page::Eleves, "♙", "Élèves"),
                    (Page::Notes, "▤", "Carnet de notes"),
                    (Page::Plan, "▦", "Plan de classe"),
                    (Page::Roulette, "◉", "Roulette élèves"),
                    (Page::Qcm, "☷", "QCM en ligne"),
                ] {
                    let selected = self.page == page;
                    let button = egui::Button::new(
                        RichText::new(format!("{icon}     {label}"))
                            .size(14.0)
                            .color(if selected {
                                theme::accent(self.dark_theme)
                            } else {
                                theme::text(self.dark_theme)
                            }),
                    )
                    .fill(if selected {
                        theme::selected_fill(self.dark_theme)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .corner_radius(11)
                    .stroke(if selected {
                        Stroke::new(1.0, theme::border(self.dark_theme))
                    } else {
                        Stroke::NONE
                    });
                    if ui.add_sized([ui.available_width(), 44.0], button).clicked() {
                        self.page = page;
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(12.0);
                if ui.button("⚙ Paramètres").clicked() {
                    self.settings_open = !self.settings_open;
                }
                ui.vertical(|ui| {
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::Button::new("↶ Annuler  ·  Ctrl+Z"),
                        )
                        .clicked()
                    {
                        self.undo();
                    }
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::Button::new("↷ Rétablir  ·  Ctrl+Y"),
                        )
                        .clicked()
                    {
                        self.redo();
                    }
                });
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);
                if !self.data.classes.is_empty()
                    && ui.button("⚙ Gérer les classes existantes").clicked()
                {
                    self.class_manager_open = true;
                }
                ui.add_space(8.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 43.0],
                        egui::Button::new(
                            RichText::new("＋ Nouvelle classe")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(BLUE)
                        .corner_radius(11),
                    )
                    .clicked()
                {
                    self.new_class_name.clear();
                    self.class_icon = "📘".into();
                    self.new_class_dialog = true;
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        RichText::new(concat!(
                            "Version ",
                            env!("CARGO_PKG_VERSION"),
                            " • conçue pour les enseignants"
                        ))
                        .size(10.0)
                        .color(MUTED),
                    );
                });
            });
    }
    fn home(&mut self, ui: &mut egui::Ui) {
        let Some(class) = self.current() else {
            Self::heading(
                ui,
                "Bienvenue dans Classe Facile 👋",
                "Votre espace de classe, simple et privé.",
            );
            ui.add_space(24.0);
            Self::card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Commençons par créer votre classe")
                            .size(20.0)
                            .strong()
                            .color(INK),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Ajoutez vos élèves, gérez les notes et dessinez votre plan de classe.",
                        )
                        .color(MUTED),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.label("Nom de la classe");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_class_name)
                                .hint_text("Ex. 6e A")
                                .desired_width(220.0),
                        );
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Créer ma classe  →")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(BLUE)
                                .corner_radius(10),
                            )
                            .clicked()
                        {
                            let name = self.new_class_name.trim().to_owned();
                            if !name.is_empty() {
                                self.push_undo_snapshot();
                                self.data.classes.push(Classroom::new(name));
                                self.data.active_class = self.data.classes.len() - 1;
                                save(&self.data);
                                self.toast("Votre classe est prête !");
                            }
                        }
                    });
                });
            });
            return;
        };
        let (name, students, grades) =
            (class.name.clone(), class.students.len(), class.grades.len());
        Self::heading(
            ui,
            &format!("Bonjour, voici votre classe {name} 👋"),
            "Tout ce dont vous avez besoin pour préparer et suivre votre classe.",
        );
        ui.add_space(22.0);
        ui.columns(3, |cols| {
            for (i, (title, value, icon, color, desc)) in [
                ("Élèves", students.to_string(), "♙", BLUE, "dans la classe"),
                (
                    "Évaluations",
                    grades.to_string(),
                    "▤",
                    GREEN,
                    "dans le carnet",
                ),
                (
                    "Places",
                    "24".to_owned(),
                    "▦",
                    Color32::from_rgb(237, 151, 62),
                    "sur le plan de classe",
                ),
            ]
            .iter()
            .enumerate()
            {
                Self::card(&mut cols[i], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(*icon).size(23.0).color(*color));
                        ui.label(RichText::new(*title).size(14.0).color(MUTED));
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new(value).size(32.0).strong().color(INK));
                    ui.label(RichText::new(*desc).size(12.0).color(MUTED));
                });
            }
        });
        ui.add_space(20.0);
        Self::card(ui, |ui| {
            ui.label(RichText::new("Accès rapide").size(17.0).strong().color(INK));
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                for (page, text) in [
                    (Page::Eleves, "＋  Ajouter ou consulter les élèves"),
                    (Page::Notes, "▤  Saisir une évaluation"),
                    (Page::Plan, "▦  Organiser le plan de classe"),
                    (Page::Qcm, "☷  Créer un QCM"),
                ] {
                    if ui
                        .add(
                            egui::Button::new(text)
                                .fill(PALE_BLUE)
                                .corner_radius(10)
                                .min_size(Vec2::new(210.0, 46.0)),
                        )
                        .clicked()
                    {
                        self.page = page;
                    }
                }
            });
        });
        ui.add_space(18.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Vos données restent chez vous")
                    .strong()
                    .color(INK),
            );
            ui.label(RichText::new("Le carnet est enregistré sur cet ordinateur. Pensez à conserver une copie de sauvegarde.").size(13.0).color(MUTED));
        });
    }
    fn students_page(&mut self, ui: &mut egui::Ui) {
        let (class_name, count) = self
            .current()
            .map(|c| (c.name.clone(), c.students.len()))
            .unwrap_or_default();
        Self::heading(
            ui,
            "Mes élèves",
            &format!("{count} élève(s) • {class_name}"),
        );
        ui.add_space(18.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [ui.available_width().min(320.0), 38.0],
                egui::TextEdit::singleline(&mut self.student_search)
                    .hint_text("⌕  Rechercher un élève…"),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("＋  Ajouter un élève")
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(BLUE)
                    .corner_radius(10)
                    .min_size(Vec2::new(150.0, 38.0)),
                )
                .clicked()
            {
                self.draft = StudentDraft::default();
                self.edit_student = None;
                self.student_form_edit = false;
                self.grade_message.clear();
                self.selected_student = Some(usize::MAX);
            }
        });
        ui.add_space(12.0);
        if self.selected_student == Some(usize::MAX) {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(if self.student_form_edit {
                        "Modifier la fiche élève"
                    } else {
                        "Nouvelle fiche élève"
                    })
                    .size(18.0)
                    .strong()
                    .color(INK),
                );
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label("Prénom");
                    ui.add_sized(
                        [ui.available_width(), 38.0],
                        egui::TextEdit::singleline(&mut self.draft.first)
                            .hint_text("Saisir le prénom"),
                    );
                    ui.add_space(8.0);
                    ui.label("Nom");
                    ui.add_sized(
                        [ui.available_width(), 38.0],
                        egui::TextEdit::singleline(&mut self.draft.last)
                            .hint_text("Saisir le nom de famille"),
                    );
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let draft_photo = self.draft.photo.clone();
                    self.show_photo(ui, draft_photo.as_deref(), 64.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Photo de l’élève").strong().color(INK));
                        ui.label(
                            RichText::new("Stockée sur cet ordinateur.")
                                .size(12.0)
                                .color(MUTED),
                        );
                        if ui.button("📷 Choisir une photo…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
                                .pick_file()
                            {
                                let original = path.to_string_lossy().into_owned();
                                self.draft.photo = copy_student_photo(&original).or(Some(original));
                                self.textures.clear();
                            }
                        }
                    });
                });
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Enregistrer l’élève")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(BLUE)
                            .corner_radius(10),
                        )
                        .clicked()
                    {
                        let first = self.draft.first.trim().to_owned();
                        let last = self.draft.last.trim().to_owned();
                        if !first.is_empty() && !last.is_empty() {
                            self.push_undo_snapshot();
                            let photo = self.draft.photo.clone();
                            let edit_index = self.edit_student;
                            let new_id = self.data.next_student_id;
                            self.data.next_student_id = self.data.next_student_id.saturating_add(1);
                            if let Some(c) = self.current_mut() {
                                if let Some(index) = edit_index.filter(|i| *i < c.students.len()) {
                                    let id = c.students[index].id;
                                    c.students[index] = Student {
                                        id,
                                        first,
                                        last,
                                        photo,
                                    };
                                } else {
                                    c.students.push(Student {
                                        id: new_id,
                                        first,
                                        last,
                                        photo,
                                    });
                                    c.seats.resize(c.students.len().max(24), None);
                                }
                            }
                            save(&self.data);
                            self.selected_student = None;
                            self.edit_student = None;
                            self.student_form_edit = false;
                            self.grade_message.clear();
                            self.toast("Fiche élève enregistrée.");
                        } else {
                            self.grade_message =
                                "Saisissez le prénom et le nom pour continuer.".into();
                        }
                    }
                    if ui.button("Annuler").clicked() {
                        self.selected_student = None;
                        self.edit_student = None;
                        self.student_form_edit = false;
                        self.grade_message.clear();
                    }
                });
                if !self.grade_message.is_empty() {
                    ui.colored_label(Color32::from_rgb(190, 67, 67), &self.grade_message);
                }
            });
            ui.add_space(12.0);
        }
        let q = self.student_search.to_lowercase();
        let students = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        format!("{} {}", s.first, s.last)
                            .to_lowercase()
                            .contains(&q)
                    })
                    .map(|(i, s)| (i, s.first.clone(), s.last.clone(), s.photo.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if students.is_empty() && self.selected_student != Some(usize::MAX) {
            Self::card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if q.is_empty() {
                            "Pas encore d’élèves"
                        } else {
                            "Aucun résultat"
                        })
                        .size(18.0)
                        .strong()
                        .color(INK),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new("Ajoutez votre premier élève pour commencer.").color(MUTED),
                    );
                });
            });
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, first, last, photo) in students {
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        self.show_photo(ui, photo.as_deref(), 58.0);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("{first} {last}"))
                                    .size(16.0)
                                    .strong()
                                    .color(INK),
                            );
                            ui.label(RichText::new("Élève").size(12.0).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✎ Modifier").clicked() {
                                self.draft = StudentDraft {
                                    first: first.clone(),
                                    last: last.clone(),
                                    photo: photo.clone(),
                                };
                                self.edit_student = Some(id);
                                self.student_form_edit = true;
                                self.grade_message.clear();
                                self.selected_student = Some(usize::MAX);
                            }
                            if ui
                                .button("✕  Supprimer")
                                .on_hover_text("Supprimer la fiche élève")
                                .clicked()
                            {
                                self.student_delete_pending = Some(id);
                                self.delete_student_confirmed = false;
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }
        });
        if self.student_delete_pending.is_some() {
            egui::Window::new("Confirmer la suppression").collapsible(false).resizable(false).show(ui.ctx(), |ui| {
                ui.label("Cette action supprimera la fiche, les notes associées et la place de cet élève. Continuer ?");
                ui.horizontal(|ui| {
                    if ui.button("Annuler").clicked() { self.student_delete_pending=None; }
                    if ui.add(egui::Button::new("Supprimer définitivement").fill(Color32::from_rgb(190,67,67))).clicked() { self.delete_student_confirmed=true; }
                });
            });
        }
        if self.delete_student_confirmed {
            if let Some(id) = self.student_delete_pending.take() {
                self.push_undo_snapshot();
                if let Some(c) = self.current_mut() {
                    remove_student_records(c, id, false);
                }
                save(&self.data);
                self.delete_student_confirmed = false;
                self.toast("Fiche élève supprimée, notes conservées pour les autres élèves.");
            }
        }
    }
    fn export_grades_csv(&mut self) {
        let Some(class) = self.current() else { return };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("carnet-notes.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        let mut writer = csv::WriterBuilder::new().from_path(&path).ok();
        if let Some(w) = writer.as_mut() {
            let mut header = vec!["Prénom".to_owned(), "Nom".into()];
            for grade in &class.grades {
                header.extend([
                    format!("{} - note", grade.title),
                    format!("{} - /{}", grade.title, grade.max),
                    format!("{} - coefficient", grade.title),
                ]);
            }
            let export_periods: Vec<String> = if class.periods.is_empty() {
                vec![
                    "Trimestre 1".into(),
                    "Trimestre 2".into(),
                    "Trimestre 3".into(),
                ]
            } else {
                class.periods.clone()
            };
            header.push("Moyenne /20".into());
            for period in &export_periods {
                header.push(format!("Appréciation {period}"));
            }
            let _ = w.write_record(header);
            for (i, student) in class.students.iter().enumerate() {
                let mut record = vec![student.first.clone(), student.last.clone()];
                let (mut sum, mut coeff) = (0.0, 0.0);
                for grade in &class.grades {
                    let score = grade
                        .scores_by_student_id
                        .get(&student.id)
                        .copied()
                        .flatten()
                        .or_else(|| grade.scores.get(i).copied().flatten());
                    record.push(score.map(|n| n.to_string()).unwrap_or_default());
                    record.push(grade.max.to_string());
                    record.push(grade.coefficient.to_string());
                    if let Some(n) = score {
                        if grade.max > 0.0 {
                            sum += n / grade.max * 20.0 * grade.coefficient;
                            coeff += grade.coefficient;
                        }
                    }
                }
                record.push(if coeff > 0.0 {
                    format!("{:.2}", sum / coeff)
                } else {
                    String::new()
                });
                for period in &export_periods {
                    record.push(
                        class
                            .appreciations
                            .iter()
                            .find(|a| {
                                (a.student_id == student.id
                                    || (a.student_id == 0 && a.student == i))
                                    && a.period == *period
                            })
                            .map(|a| a.text.clone())
                            .unwrap_or_default(),
                    );
                }
                let _ = w.write_record(record);
            }
            let _ = w.flush();
        }
        self.csv_export_message = format!("Export CSV enregistré dans {}", path.display());
    }
    fn begin_edit_grade(&mut self, real_index: usize) {
        let Some((title, date, max, period, coefficient, scores)) =
            self.current().and_then(|class| {
                let grade = class.grades.get(real_index)?;
                let scores = class
                    .students
                    .iter()
                    .enumerate()
                    .map(|(i, student)| {
                        grade
                            .scores_by_student_id
                            .get(&student.id)
                            .copied()
                            .flatten()
                            .or_else(|| grade.scores.get(i).copied().flatten())
                            .map(|n| n.to_string())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>();
                Some((
                    grade.title.clone(),
                    grade.date.clone(),
                    grade.max.to_string(),
                    grade.period.clone(),
                    grade.coefficient.to_string(),
                    scores,
                ))
            })
        else {
            return;
        };
        self.edit_grade = Some(real_index);
        self.edit_grade_title = title;
        self.edit_grade_date = date;
        self.edit_grade_max = max;
        self.edit_grade_period = period;
        self.edit_grade_coefficient = coefficient;
        self.edit_grade_scores = scores;
    }
    fn grades_page(&mut self, ui: &mut egui::Ui) {
        let (class_name, grades, students, periods) = self
            .current()
            .map(|c| {
                (
                    c.name.clone(),
                    c.grades
                        .iter()
                        .enumerate()
                        .map(|(grade_index, g)| {
                            (
                                g.title.clone(),
                                g.date.clone(),
                                g.max,
                                c.students
                                    .iter()
                                    .enumerate()
                                    .map(|(index, student)| {
                                        g.scores_by_student_id
                                            .get(&student.id)
                                            .copied()
                                            .unwrap_or_else(|| {
                                                g.scores.get(index).copied().flatten()
                                            })
                                    })
                                    .collect::<Vec<_>>(),
                                g.coefficient,
                                g.period.clone(),
                                grade_index,
                            )
                        })
                        .collect::<Vec<_>>(),
                    c.students
                        .iter()
                        .map(|s| (s.id, s.first.clone(), s.last.clone(), s.photo.clone()))
                        .collect::<Vec<_>>(),
                    c.periods.clone(),
                )
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "Carnet de notes",
            &format!("Évaluations et résultats • {class_name}"),
        );
        ui.add_space(14.0);
        if !periods.is_empty() && !periods.contains(&self.appreciation_period) {
            self.appreciation_period = periods[0].clone();
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Affichage").strong().color(MUTED));
            ui.selectable_value(&mut self.gradebook_compact, false, "▥ Tableau visuel");
            ui.selectable_value(&mut self.gradebook_compact, true, "☷ Vue par évaluation");
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Période").strong().color(MUTED));
            egui::ComboBox::from_id_salt("grade_period_filter")
                .selected_text(&self.selected_period)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.selected_period,
                        "Tous les trimestres".into(),
                        "Tous les trimestres",
                    );
                    for p in &periods {
                        ui.selectable_value(&mut self.selected_period, p.clone(), p);
                    }
                });
            if ui.button("📄 Export CSV").clicked() {
                self.export_grades_csv();
            }
            if ui.button("Ajouter une période").clicked() {
                self.new_period_name.clear();
                self.show_period_editor = true;
            }
            if self.show_period_editor {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_period_name)
                        .hint_text("Nom de la période"),
                );
                if ui.button("Enregistrer période").clicked() {
                    let name = self.new_period_name.trim().to_owned();
                    if !name.is_empty() {
                        self.push_undo_snapshot();
                        if let Some(c) = self.current_mut() {
                            if !c.periods.contains(&name) {
                                c.periods.push(name.clone());
                            }
                        }
                        self.grade_period = name.clone();
                        self.appreciation_period = name.clone();
                        self.selected_period = name.clone();
                        save(&self.data);
                        self.new_period_name.clear();
                        self.show_period_editor = false;
                        self.toast(format!("Période « {name} » ajoutée."));
                    }
                }
            }
        });
        if !self.csv_export_message.is_empty() {
            ui.label(RichText::new(&self.csv_export_message).color(GREEN));
        }
        ui.add_space(8.0);
        if Self::primary(ui, "＋  Nouvelle évaluation") {
            self.new_grade = !self.new_grade;
            self.grade_title.clear();
            self.grade_date.clear();
            self.grade_max = "20".into();
            self.grade_coefficient = "1".into();
            self.grade_scores = vec![String::new(); students.len()];
        }
        if self.new_grade {
            ui.add_space(10.0);
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(format!("Période : {}", self.grade_period))
                        .size(12.0)
                        .color(BLUE),
                );
                ui.label(
                    RichText::new("Créer une évaluation")
                        .size(17.0)
                        .strong()
                        .color(INK),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label("Nom de l’évaluation");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grade_title)
                                .hint_text("Ex. Contrôle chapitre 1"),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.label("Date");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grade_date)
                                .hint_text("JJ/MM/AAAA"),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.label("Note maximale");
                        ui.add(egui::TextEdit::singleline(&mut self.grade_max).desired_width(85.0));
                    });
                    ui.vertical(|ui| {
                        ui.label("Trimestre");
                        egui::ComboBox::from_id_salt("new_grade_period")
                            .selected_text(&self.grade_period)
                            .show_ui(ui, |ui| {
                                for p in ["Trimestre 1", "Trimestre 2", "Trimestre 3"] {
                                    ui.selectable_value(&mut self.grade_period, p.into(), p);
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        ui.label("Coefficient");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grade_coefficient)
                                .desired_width(85.0),
                        );
                    });
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (i, (_id, first, last, _photo)) in students.iter().enumerate() {
                            if i < self.grade_scores.len() {
                                ui.horizontal(|ui| {
                                    ui.label(format!("{first} {last}"));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.grade_scores[i])
                                            .hint_text("Note ou vide")
                                            .desired_width(120.0),
                                    );
                                });
                            }
                        }
                    });
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Enregistrer les notes")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(BLUE)
                        .corner_radius(10),
                    )
                    .clicked()
                {
                    let title = self.grade_title.trim().to_owned();
                    let max = self
                        .grade_max
                        .replace(',', ".")
                        .parse::<f32>()
                        .unwrap_or(20.0);
                    let coefficient = self
                        .grade_coefficient
                        .replace(',', ".")
                        .parse::<f32>()
                        .unwrap_or(0.0);
                    if title.is_empty() || max <= 0.0 || coefficient <= 0.0 {
                        self.grade_message =
                            "Indiquez un titre, une note maximale et un coefficient positif."
                                .into();
                    } else {
                        let scores: Vec<Option<f32>> = self
                            .grade_scores
                            .iter()
                            .map(|s| {
                                if s.trim().is_empty() {
                                    None
                                } else {
                                    s.replace(',', ".").parse::<f32>().ok()
                                }
                            })
                            .collect();
                        let date = self.grade_date.trim().to_owned();
                        let grade_period = self.grade_period.clone();
                        self.push_undo_snapshot();
                        if let Some(c) = self.current_mut() {
                            c.grades.push(Grade {
                                scores_by_student_id: c
                                    .students
                                    .iter()
                                    .zip(scores.iter())
                                    .map(|(student, score)| (student.id, *score))
                                    .collect(),
                                title,
                                date,
                                max,
                                scores,
                                coefficient,
                                period: grade_period,
                            });
                        }
                        save(&self.data);
                        self.new_grade = false;
                        self.grade_message.clear();
                        self.toast("Évaluation enregistrée.");
                    }
                }
                if !self.grade_message.is_empty() {
                    ui.colored_label(Color32::from_rgb(190, 67, 67), &self.grade_message);
                }
            });
        }
        ui.add_space(14.0);
        let filtered_grades = grades
            .iter()
            .filter(|grade| {
                self.selected_period == "Tous les trimestres" || grade.5 == self.selected_period
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut requested_delete_grade = None;
        let mut requested_edit = None;
        if !self.csv_export_message.is_empty() {
            ui.label(RichText::new(&self.csv_export_message).color(GREEN));
        }
        if !filtered_grades.is_empty() && !students.is_empty() {
            let normalized = filtered_grades
                .iter()
                .flat_map(|g| {
                    g.3.iter().flatten().filter_map(|score| {
                        if g.2 > 0.0 {
                            Some(score / g.2 * 20.0)
                        } else {
                            None
                        }
                    })
                })
                .collect::<Vec<_>>();
            if let Some((mean, median, stddev, min, max)) = sample_stats(&normalized) {
                let bins = (0..5)
                    .map(|b| {
                        normalized
                            .iter()
                            .filter(|n| {
                                **n >= b as f32 * 4.0 && (**n < (b + 1) as f32 * 4.0 || b == 4)
                            })
                            .count()
                    })
                    .collect::<Vec<_>>();
                Self::card(ui, |ui| {
                    ui.label(
                        RichText::new("Statistiques de la période — notes ramenées sur 20")
                            .strong()
                            .color(INK),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for label in [
                            format!("Moyenne {mean:.2}"),
                            format!("Médiane {median:.2}"),
                            format!("Écart-type {stddev:.2}"),
                            format!("Min {min:.2}"),
                            format!("Max {max:.2}"),
                        ] {
                            ui.label(RichText::new(label).color(BLUE));
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Histogramme (0–4, 4–8, …, 16–20)")
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.horizontal(|ui| {
                        for (i, count) in bins.iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.label(format!("{count}"));
                                ui.add(
                                    egui::ProgressBar::new(if normalized.is_empty() {
                                        0.0
                                    } else {
                                        *count as f32 / normalized.len() as f32
                                    })
                                    .desired_width(72.0)
                                    .text(format!(
                                        "{}–{}",
                                        i * 4,
                                        (i + 1) * 4
                                    )),
                                );
                            });
                        }
                    });
                });
            }
            let weighted = students
                .iter()
                .enumerate()
                .map(|(student, _)| {
                    let (sum, total) =
                        filtered_grades
                            .iter()
                            .fold((0.0_f32, 0.0_f32), |(sum, total), grade| {
                                if let Some(score) = grade.3.get(student).copied().flatten() {
                                    if grade.2 > 0.0 && grade.4 > 0.0 {
                                        (sum + score / grade.2 * 20.0 * grade.4, total + grade.4)
                                    } else {
                                        (sum, total)
                                    }
                                } else {
                                    (sum, total)
                                }
                            });
                    (
                        students[student].0,
                        students[student].1.clone(),
                        if total > 0.0 { Some(sum / total) } else { None },
                    )
                })
                .collect::<Vec<_>>();
            Self::card(ui, |ui| {
                ui.label(RichText::new("Moyenne pondérée sur 20").strong().color(INK));
                ui.label(
                    RichText::new("Les coefficients sont pris en compte dans le calcul.")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(6.0);
                egui::Grid::new("weighted_grade_means")
                    .striped(true)
                    .show(ui, |ui| {
                        for (first, last, mean) in &weighted {
                            ui.label(format!("{first} {last}"));
                            ui.label(
                                RichText::new(
                                    mean.map(|n| format!("{n:.2} / 20"))
                                        .unwrap_or_else(|| "Pas encore noté".into()),
                                )
                                .strong()
                                .color(BLUE),
                            );
                            ui.end_row();
                        }
                    });
            });
            ui.add_space(10.0);
        }
        if filtered_grades.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(if grades.is_empty() {
                        "Aucune évaluation pour le moment."
                    } else {
                        "Aucune évaluation pour cette période."
                    })
                    .color(MUTED),
                );
            });
        }
        if let Some(real_index) = self.edit_grade {
            if real_index < grades.len() {
                Self::card(ui, |ui| {
                    ui.label(
                        RichText::new("Modifier l’évaluation")
                            .size(16.0)
                            .strong()
                            .color(INK),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Titre :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_title)
                                .desired_width(150.0),
                        );
                        ui.label("Date :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_date)
                                .desired_width(90.0),
                        );
                        ui.label("Sur :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_max)
                                .desired_width(55.0),
                        );
                        ui.label("Coef. :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_coefficient)
                                .desired_width(55.0),
                        );
                        egui::ComboBox::from_id_salt("edit_grade_period")
                            .selected_text(&self.edit_grade_period)
                            .show_ui(ui, |ui| {
                                for period in &periods {
                                    ui.selectable_value(
                                        &mut self.edit_grade_period,
                                        period.clone(),
                                        period,
                                    );
                                }
                            });
                    });
                    if self.gradebook_compact && !students.is_empty() {
                        ui.add_space(6.0);
                        egui::Grid::new("edit_grade_compact_scores")
                            .striped(true)
                            .show(ui, |ui| {
                                for (student_index, (_id, first, last, _photo)) in
                                    students.iter().enumerate()
                                {
                                    ui.label(format!("{first} {last}"));
                                    if let Some(score) =
                                        self.edit_grade_scores.get_mut(student_index)
                                    {
                                        ui.add(
                                            egui::TextEdit::singleline(score)
                                                .desired_width(80.0)
                                                .hint_text("—"),
                                        );
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Enregistrer les modifications")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(GREEN)
                                .corner_radius(8),
                            )
                            .clicked()
                        {
                            let title = self.edit_grade_title.trim().to_owned();
                            let max = self
                                .edit_grade_max
                                .replace(',', ".")
                                .parse::<f32>()
                                .unwrap_or(0.0);
                            let coefficient = self
                                .edit_grade_coefficient
                                .replace(',', ".")
                                .parse::<f32>()
                                .unwrap_or(0.0);
                            let scores: Vec<Option<f32>> = self
                                .edit_grade_scores
                                .iter()
                                .map(|s| {
                                    if s.trim().is_empty() {
                                        None
                                    } else {
                                        s.replace(',', ".").parse::<f32>().ok()
                                    }
                                })
                                .collect::<Vec<_>>();
                            let scores_valid = max > 0.0
                                && self.edit_grade_scores.iter().all(|s| {
                                    s.trim().is_empty()
                                        || s.replace(',', ".")
                                            .parse::<f32>()
                                            .is_ok_and(|n| n >= 0.0 && n <= max)
                                });
                            if !title.is_empty() && coefficient > 0.0 && scores_valid {
                                let date = self.edit_grade_date.trim().to_owned();
                                let period = self.edit_grade_period.clone();
                                self.push_undo_snapshot();
                                if let Some(class) = self.current_mut() {
                                    if let Some(grade) = class.grades.get_mut(real_index) {
                                        grade.title = title;
                                        grade.date = date;
                                        grade.max = max;
                                        grade.period = period;
                                        grade.coefficient = coefficient;
                                        grade.scores_by_student_id = class
                                            .students
                                            .iter()
                                            .zip(scores.iter())
                                            .map(|(student, score)| (student.id, *score))
                                            .collect();
                                        grade.scores = scores;
                                    }
                                }
                                save(&self.data);
                                self.edit_grade = None;
                                self.toast("Notes enregistrées.");
                            } else {
                                self.toast("Vérifiez le titre, le coefficient (> 0) et les notes (dans l’intervalle autorisé).");
                            }
                        }
                        if ui.button("Annuler").clicked() {
                            self.edit_grade = None;
                        }
                    });
                });
                ui.add_space(10.0);
            } else {
                self.edit_grade = None;
            }
        }
        if !self.gradebook_compact && !filtered_grades.is_empty() && students.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Ajoutez des élèves pour saisir leurs notes, ou gérez les évaluations ci-dessous :")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(6.0);
                for (title, date, max, _, coefficient, period, real_grade_index) in &filtered_grades
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{title} ({period} · {} · /{max} · coef {coefficient})",
                                if date.is_empty() { "Sans date" } else { date }
                            ))
                            .strong()
                            .color(INK),
                        );
                        if ui.small_button("✎ Modifier").clicked() {
                            requested_edit = Some(*real_grade_index);
                        }
                        if ui.small_button("🗑 Supprimer").clicked() {
                            requested_delete_grade = Some(*real_grade_index);
                        }
                    });
                }
            });
            ui.add_space(10.0);
        }
        if !self.gradebook_compact && !filtered_grades.is_empty() && !students.is_empty() {
            ui.label(RichText::new("Chaque colonne représente une évaluation. Cliquez sur ✎ pour modifier ou 🗑 pour supprimer.").size(12.0).color(MUTED));
            ui.add_space(8.0);
            Self::card(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("gradebook_matrix")
                    .show(ui, |ui| {
                        egui::Grid::new("gradebook_visual_matrix")
                            .striped(true)
                            .min_col_width(116.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("ÉLÈVES").size(11.0).strong().color(MUTED));
                                for (title, date, max, _, coefficient, _period, real_grade_index) in
                                    &filtered_grades
                                {
                                    ui.vertical_centered(|ui| {
                                        ui.label(RichText::new(title).strong().color(INK));
                                        ui.label(RichText::new(_period).size(10.0).color(BLUE));
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · /{} · coef {}",
                                                if date.is_empty() { "Sans date" } else { date },
                                                max,
                                                coefficient
                                            ))
                                            .size(10.0)
                                            .color(MUTED),
                                        );
                                        ui.horizontal(|ui| {
                                            if ui
                                                .small_button("✎")
                                                .on_hover_text("Modifier cette évaluation")
                                                .clicked()
                                            {
                                                requested_edit = Some(*real_grade_index);
                                            }
                                            if ui
                                                .small_button("🗑")
                                                .on_hover_text("Supprimer cette évaluation")
                                                .clicked()
                                            {
                                                requested_delete_grade = Some(*real_grade_index);
                                            }
                                        });
                                    });
                                }
                                ui.label(RichText::new("MOYENNE").strong().color(BLUE));
                                ui.end_row();
                                for (student_index, (_student_id, first, last, photo)) in
                                    students.iter().enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        self.show_photo(ui, photo.as_deref(), 38.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(first).strong().color(INK));
                                            ui.label(RichText::new(last).size(11.0).color(MUTED));
                                        });
                                    });
                                    let mut sum = 0.0_f32;
                                    let mut total = 0.0_f32;
                                    for (
                                        _,
                                        _,
                                        max,
                                        scores,
                                        coefficient,
                                        _period,
                                        real_grade_index,
                                    ) in &filtered_grades
                                    {
                                        let value = if self.edit_grade == Some(*real_grade_index) {
                                            self.edit_grade_scores.get(student_index).and_then(
                                                |s| {
                                                    if s.trim().is_empty() {
                                                        None
                                                    } else {
                                                        s.replace(',', ".").parse::<f32>().ok()
                                                    }
                                                },
                                            )
                                        } else {
                                            scores.get(student_index).copied().flatten()
                                        };
                                        if let Some(score) = value {
                                            if *max > 0.0 {
                                                sum += score / *max * 20.0 * *coefficient;
                                                total += *coefficient;
                                            }
                                        }
                                        let percent = value
                                            .map(
                                                |n| if *max > 0.0 { n / *max * 100.0 } else { 0.0 },
                                            )
                                            .unwrap_or(0.0);
                                        let fill = value
                                            .map(|_| score_color(percent))
                                            .unwrap_or(Color32::from_rgb(246, 248, 252));
                                        egui::Frame::new()
                                            .fill(fill)
                                            .corner_radius(8)
                                            .inner_margin(egui::Margin::symmetric(5, 4))
                                            .show(ui, |ui| {
                                                if self.edit_grade == Some(*real_grade_index) {
                                                    if let Some(score) = self
                                                        .edit_grade_scores
                                                        .get_mut(student_index)
                                                    {
                                                        ui.add(
                                                            egui::TextEdit::singleline(score)
                                                                .desired_width(62.0)
                                                                .hint_text("—"),
                                                        );
                                                    }
                                                } else {
                                                    ui.vertical_centered(|ui| {
                                                        ui.label(
                                                            RichText::new(
                                                                value
                                                                    .map(|n| format!("{n}"))
                                                                    .unwrap_or_else(|| "—".into()),
                                                            )
                                                            .strong()
                                                            .color(if value.is_some() {
                                                                INK
                                                            } else {
                                                                MUTED
                                                            }),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!("/ {max}"))
                                                                .size(10.0)
                                                                .color(MUTED),
                                                        );
                                                        if value.is_some() {
                                                            ui.label(
                                                                RichText::new(score_label(percent))
                                                                    .size(9.0)
                                                                    .color(INK),
                                                            );
                                                        }
                                                    });
                                                }
                                            });
                                    }
                                    ui.label(
                                        RichText::new(if total > 0.0 {
                                            format!("{:.1}", sum / total)
                                        } else {
                                            "—".into()
                                        })
                                        .strong()
                                        .color(BLUE),
                                    );
                                    ui.end_row();
                                }
                                ui.label(RichText::new("MOYENNE CLASSE").strong().color(INK));
                                for (_, _, max, scores, _, _, _) in &filtered_grades {
                                    let values = scores
                                        .iter()
                                        .flatten()
                                        .filter(|_| *max > 0.0)
                                        .map(|n| n / *max * 20.0)
                                        .collect::<Vec<_>>();
                                    ui.label(
                                        RichText::new(if values.is_empty() {
                                            "—".into()
                                        } else {
                                            format!(
                                                "{:.1}/20",
                                                values.iter().sum::<f32>() / values.len() as f32
                                            )
                                        })
                                        .strong()
                                        .color(GREEN),
                                    );
                                }
                                ui.label(" ");
                                ui.end_row();
                            });
                    });
            });
        }
        ui.add_space(12.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Appréciations de période")
                    .strong()
                    .color(INK),
            );
            let previous_appreciation_period = self.appreciation_period.clone();
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("app_period")
                    .selected_text(&self.appreciation_period)
                    .show_ui(ui, |ui| {
                        for p in &periods {
                            ui.selectable_value(&mut self.appreciation_period, p.clone(), p);
                        }
                    });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.appreciation_new_period)
                            .hint_text("Nouvelle période"),
                    );
                    if ui.button("＋ Ajouter").clicked()
                        && !self.appreciation_new_period.trim().is_empty()
                    {
                        let value = self.appreciation_new_period.trim().to_owned();
                        if let Some(class) = self.current_mut() {
                            if !class.periods.iter().any(|p| p.eq_ignore_ascii_case(&value)) {
                                class.periods.push(value.clone());
                            }
                        }
                        self.appreciation_period = value;
                        self.appreciation_new_period.clear();
                        save(&self.data);
                    }
                });
                let mut student = self.appreciation_student;
                egui::ComboBox::from_id_salt("app_student")
                    .selected_text(
                        students
                            .get(student)
                            .map(|s| format!("{} {}", s.1, s.2))
                            .unwrap_or_else(|| "Choisir un élève".into()),
                    )
                    .show_ui(ui, |ui| {
                        for (i, s) in students.iter().enumerate() {
                            ui.selectable_value(&mut student, i, format!("{} {}", s.1, s.2));
                        }
                    });
                self.appreciation_student = student;
            });
            if self.appreciation_period != previous_appreciation_period {
                self.appreciation_texts.clear();
            }
            if self.appreciation_texts.len() != students.len() {
                self.appreciation_texts = students
                    .iter()
                    .enumerate()
                    .map(|(i, (student_id, _, _, _))| {
                        self.current()
                            .and_then(|c| {
                                c.appreciations.iter().find(|a| {
                                    (a.student_id == *student_id
                                        || (a.student_id == 0 && a.student == i))
                                        && a.period == self.appreciation_period
                                })
                            })
                            .map(|a| a.text.clone())
                            .unwrap_or_default()
                    })
                    .collect();
            }
            if let Some((student_id, first, last, _)) = students.get(self.appreciation_student) {
                let target_student_id = *student_id;
                ui.label(format!("{} {}", first, last));
                if self.appreciation_student < self.appreciation_texts.len() {
                    ui.add(
                        egui::TextEdit::multiline(
                            &mut self.appreciation_texts[self.appreciation_student],
                        )
                        .desired_rows(3)
                        .hint_text("Appréciation de la période…"),
                    );
                }
                if ui.button("Enregistrer l’appréciation").clicked() {
                    let text = self
                        .appreciation_texts
                        .get(self.appreciation_student)
                        .cloned()
                        .unwrap_or_default();
                    let app_student = self.appreciation_student;
                    let app_period = self.appreciation_period.clone();
                    if let Some(c) = self.current_mut() {
                        if let Some(a) = c.appreciations.iter_mut().find(|a| {
                            (a.student_id == target_student_id
                                || (a.student_id == 0 && a.student == app_student))
                                && a.period == app_period
                        }) {
                            a.text = text;
                            a.student = app_student;
                            a.student_id = target_student_id;
                        } else {
                            c.appreciations.push(Appreciation {
                                student: app_student,
                                student_id: target_student_id,
                                period: app_period,
                                text,
                            });
                        }
                    }
                    save(&self.data);
                    self.toast("Appréciation enregistrée.");
                }
            }
        });
        if self.gradebook_compact {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (
                    _filtered_index,
                    (title, date, max, scores, coefficient, _period, grade_index),
                ) in filtered_grades.iter().enumerate().rev()
                {
                    Self::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(title).size(17.0).strong().color(INK));
                                ui.label(
                                    RichText::new(format!(
                                        "{}  •  {}  •  Sur {max}  •  Coef. {coefficient}",
                                        _period,
                                        if date.is_empty() { "Sans date" } else { date }
                                    ))
                                    .size(12.0)
                                    .color(MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("🗑 Supprimer")
                                        .on_hover_text("Supprimer cette évaluation")
                                        .clicked()
                                    {
                                        requested_delete_grade = Some(*grade_index);
                                    }
                                    if ui
                                        .small_button("✎ Modifier")
                                        .on_hover_text("Modifier cette évaluation et ses notes")
                                        .clicked()
                                    {
                                        requested_edit = Some(*grade_index);
                                    }
                                    let graded = scores.iter().filter(|s| s.is_some()).count();
                                    ui.label(
                                        RichText::new(format!("{graded}/{} notés", students.len()))
                                            .color(BLUE),
                                    );
                                },
                            );
                        });
                        ui.add_space(8.0);
                        egui::Grid::new(format!("grade_{grade_index}_{title}_{date}"))
                            .striped(true)
                            .show(ui, |ui| {
                                for (i, (_id, first, last, _photo)) in students.iter().enumerate() {
                                    ui.label(format!("{first} {last}"));
                                    let score = scores
                                        .get(i)
                                        .copied()
                                        .flatten()
                                        .map(|n| format!("{n} / {max}"))
                                        .unwrap_or_else(|| "—".into());
                                    ui.label(RichText::new(score).strong().color(INK));
                                    ui.end_row();
                                }
                            });
                    });
                    ui.add_space(8.0);
                }
            });
        }
        if let Some(index) = requested_delete_grade {
            self.delete_grade_pending = Some(index);
        }
        if let Some(index) = requested_edit {
            self.begin_edit_grade(index);
        }
        if let Some(index) = self.delete_grade_pending {
            let title = grades
                .get(index)
                .map(|grade| grade.0.as_str())
                .unwrap_or("cette évaluation");
            egui::Window::new("Confirmer la suppression de l’évaluation")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.colored_label(
                        Color32::from_rgb(190, 67, 67),
                        format!("Supprimer définitivement l’évaluation « {title} » et toutes ses notes ?"),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            self.delete_grade_pending = None;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Supprimer définitivement").color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(190, 67, 67)),
                            )
                            .clicked()
                        {
                            self.push_undo_snapshot();
                            if let Some(class) = self.current_mut() {
                                if index < class.grades.len() {
                                    class.grades.remove(index);
                                }
                            }
                            save(&self.data);
                            self.delete_grade_pending = None;
                            if self.edit_grade == Some(index) {
                                self.edit_grade = None;
                            } else if let Some(editing) = self.edit_grade
                                && editing > index
                            {
                                self.edit_grade = Some(editing - 1);
                            }
                            self.toast("Évaluation supprimée.");
                        }
                    });
                });
        }
    }
    fn quiz_page(&mut self, ui: &mut egui::Ui) {
        let (class_name, quizzes, quiz_students, saved_folders) = self
            .current()
            .map(|c| {
                (
                    c.name.clone(),
                    c.quizzes.clone(),
                    c.students.len(),
                    c.quiz_folders.clone(),
                )
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "QCM en ligne",
            &format!(
                "Créez des dossiers pour classer vos questionnaires par niveau, livre ou chapitre • {class_name}"
            ),
        );
        ui.add_space(14.0);
        let mut folders = saved_folders;
        folders.extend(
            quizzes
                .iter()
                .filter_map(|quiz| quiz.folder.clone())
                .filter(|name| !name.trim().is_empty()),
        );
        folders.sort_by_key(|name| name.to_lowercase());
        folders.dedup();
        ui.horizontal(|ui| {
            ui.label(RichText::new("📁 Dossier").strong().color(MUTED));
            egui::ComboBox::from_id_salt("quiz_folders")
                .selected_text(&self.selected_quiz_folder)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.selected_quiz_folder,
                        "Tous les QCM".into(),
                        "Tous les QCM",
                    );
                    for folder in &folders {
                        ui.selectable_value(&mut self.selected_quiz_folder, folder.clone(), folder);
                    }
                });
            if ui.button("＋ Créer un dossier").clicked() {
                self.new_quiz_folder.clear();
                self.show_new_quiz_folder = true;
            }
            if self.selected_quiz_folder != "Tous les QCM" && ui.button("✎ Renommer").clicked() {
                self.new_quiz_folder = self.selected_quiz_folder.clone();
                self.renaming_quiz_folder = true;
                self.show_new_quiz_folder = true;
            }
            if self.selected_quiz_folder != "Tous les QCM"
                && ui.button("🗑 Supprimer dossier").clicked()
            {
                let old = self.selected_quiz_folder.clone();
                self.push_undo_snapshot();
                if let Some(class) = self.current_mut() {
                    class.quiz_folders.retain(|name| name != &old);
                    for quiz in &mut class.quizzes {
                        if quiz.folder.as_deref() == Some(old.as_str()) {
                            quiz.folder = None;
                        }
                    }
                }
                self.selected_quiz_folder = "Tous les QCM".into();
                save(&self.data);
                self.toast("Dossier supprimé. Les QCM ont été conservés dans « Sans dossier ».");
            }
        });
        if self.show_new_quiz_folder {
            ui.horizontal(|ui| {
                ui.label(if self.renaming_quiz_folder {
                    "Nouveau nom du dossier"
                } else {
                    "Nom du nouveau dossier"
                });
                ui.text_edit_singleline(&mut self.new_quiz_folder);
                if ui.button("Enregistrer").clicked() {
                    let name = self.new_quiz_folder.trim().to_owned();
                    if !name.is_empty() {
                        self.push_undo_snapshot();
                        let renamed_from = if self.renaming_quiz_folder {
                            Some(self.selected_quiz_folder.clone())
                        } else {
                            None
                        };
                        if let Some(class) = self.current_mut() {
                            if let Some(old) = renamed_from.as_deref() {
                                for quiz in &mut class.quizzes {
                                    if quiz.folder.as_deref() == Some(old) {
                                        quiz.folder = Some(name.clone());
                                    }
                                }
                                class.quiz_folders.retain(|folder| folder != old);
                            }
                            if !class
                                .quiz_folders
                                .iter()
                                .any(|item| item.eq_ignore_ascii_case(&name))
                            {
                                class.quiz_folders.push(name.clone());
                            }
                        }
                        self.selected_quiz_folder = name.clone();
                        save(&self.data);
                        self.new_quiz_folder.clear();
                        self.show_new_quiz_folder = false;
                        self.renaming_quiz_folder = false;
                        self.toast(format!("Dossier « {name} » enregistré."));
                    }
                }
                if ui.button("Annuler").clicked() {
                    self.new_quiz_folder.clear();
                    self.show_new_quiz_folder = false;
                    self.renaming_quiz_folder = false;
                }
            });
        }
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("QCM en réseau — démarrage rapide")
                    .strong()
                    .color(INK),
            );
            ui.label(RichText::new("1. Cliquez sur « Nouveau QCM ».  2. Ajoutez vos questions et enregistrez.  3. Démarrez le QCM en réseau et communiquez l’adresse et le code aux élèves.").size(12.0).color(MUTED));
            let active = self.server.is_some();
            if !self.server_error.as_deref().unwrap_or("").is_empty() {
                ui.colored_label(
                    Color32::from_rgb(190, 67, 67),
                    self.server_error.as_deref().unwrap_or(""),
                );
            }
            if active {
                if let Some(started) = self.session_started {
                    if let Some(seconds) = quizzes
                        .iter()
                        .flat_map(|q| &q.sessions)
                        .find(|s| s.code == self.quiz_session_code)
                        .and_then(|_| {
                            quizzes.iter().find(|q| {
                                q.sessions
                                    .iter()
                                    .any(|s| s.code == self.quiz_session_code && s.active)
                            })
                        })
                        .map(|q| q.timer_seconds)
                        .filter(|n| *n > 0)
                    {
                        let elapsed = started.elapsed().as_secs() as u32;
                        let left = seconds.saturating_sub(elapsed);
                        ui.label(
                            RichText::new(format!(
                                "Temps restant : {:02}:{:02}",
                                left / 60,
                                left % 60
                            ))
                            .strong()
                            .color(if left < 30 {
                                Color32::from_rgb(200, 50, 50)
                            } else {
                                BLUE
                            }),
                        );
                        if left == 0 {
                            if let Some(index) = quizzes.iter().position(|q| {
                                q.sessions
                                    .iter()
                                    .any(|s| s.code == self.quiz_session_code && s.active)
                            }) {
                                let code = self.quiz_session_code.clone();
                                self.stop_quiz_session(index, &code);
                                self.toast("Temps écoulé, la session est terminée.");
                            }
                        }
                    }
                }
            }
            ui.label(
                RichText::new(if active {
                    "● Le serveur élève est actif"
                } else {
                    "○ Aucune session en cours"
                })
                .strong()
                .color(if active { GREEN } else { MUTED }),
            );
            if self.server.is_some() {
                if let Some(results) = self
                    .current()
                    .and_then(|c| {
                        c.quizzes
                            .iter()
                            .find(|q| q.sessions.iter().any(|s| s.code == self.quiz_session_code))
                    })
                    .and_then(|q| q.sessions.iter().find(|s| s.code == self.quiz_session_code))
                {
                    ui.label(format!(
                        "Réponses reçues : {} / {}",
                        results.results.len(),
                        self.current().map(|c| c.students.len()).unwrap_or(0)
                    ));
                }
            }
            if let Some(address) = &self.server_address {
                ui.label(
                    RichText::new(format!("Adresse élève : {address}"))
                        .strong()
                        .color(BLUE),
                );
                ui.label(
                    RichText::new(format!("Code à communiquer : {}", self.quiz_session_code))
                        .size(18.0)
                        .strong()
                        .color(BLUE),
                );
                if self.qr_texture.is_none() {
                    self.qr_texture = draw_qr(ui.ctx(), address);
                }
                if let Some(qr) = &self.qr_texture {
                    ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(148.0)));
                }
            }
            if !self.lan_ip.starts_with("127.") {
                ui.label(
                    RichText::new(format!("Adresse réseau de ce poste : {}", self.lan_ip))
                        .size(11.0)
                        .color(MUTED),
                );
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("＋  Nouveau QCM")
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(BLUE)
                    .corner_radius(10)
                    .min_size(Vec2::new(160.0, 40.0)),
                )
                .clicked()
            {
                self.quiz_title.clear();
                self.quiz_question.clear();
                self.quiz_choices = Default::default();
                self.quiz_correct = 0;
                self.quiz_correct_answers = [false; 4];
                self.quiz_shuffle_questions = false;
                self.quiz_shuffle_answers = false;
                self.quiz_timer = "0".into();
                self.quiz_draft_questions.clear();
                self.selected_quiz = Some(usize::MAX);
                self.quiz_result = None;
                self.quiz_preview_answers.clear();
            }
        });
        if self.selected_quiz == Some(usize::MAX) {
            ui.add_space(12.0);
            Self::card(ui, |ui| {
                ui.label(RichText::new("Créer un QCM").size(18.0).strong().color(INK));
                ui.add_space(8.0);
                ui.label("Titre du questionnaire");
                ui.add(
                    egui::TextEdit::singleline(&mut self.quiz_title)
                        .hint_text("Ex. Révision sur les fractions"),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.quiz_shuffle_questions,
                        "Mélanger l’ordre des questions",
                    );
                    ui.checkbox(&mut self.quiz_shuffle_answers, "Mélanger les réponses");
                    ui.label("Minuteur (sec, 0 = sans limite)");
                    ui.add(egui::TextEdit::singleline(&mut self.quiz_timer).desired_width(64.0));
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Questions ajoutées : {}",
                            self.quiz_draft_questions.len()
                        ))
                        .strong()
                        .color(BLUE),
                    );
                });
                ui.separator();
                ui.label("Question");
                ui.add(
                    egui::TextEdit::multiline(&mut self.quiz_question)
                        .hint_text("Écrivez votre question ici…")
                        .desired_rows(2),
                );
                if self
                    .quiz_draft_questions
                    .last()
                    .is_some_and(|q| q.correct_answers.len() > 1)
                {
                    for choice in &self.quiz_draft_questions.last().unwrap().correct_answers {
                        if *choice < 4 {
                            self.quiz_correct_answers[*choice] = true;
                        }
                    }
                }
                for i in 0..4 {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.quiz_correct_answers[i], "Bonne réponse");
                        ui.label(format!("Réponse {}", i + 1));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.quiz_choices[i])
                                .hint_text("Proposition de réponse"),
                        );
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button("Ajouter cette question").clicked() {
                        let prompt = self.quiz_question.trim().to_owned();
                        let choices = self
                            .quiz_choices
                            .iter()
                            .map(|s| s.trim().to_owned())
                            .collect::<Vec<_>>();
                        let correct_answers = self
                            .quiz_correct_answers
                            .iter()
                            .enumerate()
                            .filter_map(|(i, on)| if *on { Some(i) } else { None })
                            .collect::<Vec<_>>();
                        let correct = correct_answers.first().copied().unwrap_or(usize::MAX);
                        if !prompt.is_empty()
                            && choices.iter().all(|c| !c.is_empty())
                            && !correct_answers.is_empty()
                        {
                            self.quiz_draft_questions.push(Question {
                                prompt,
                                choices,
                                correct,
                                correct_answers,
                            });
                            self.quiz_question.clear();
                            self.quiz_choices = Default::default();
                            self.quiz_correct = 0;
                            self.quiz_correct_answers = [false; 4];
                            self.toast("Question ajoutée au brouillon.");
                        } else {
                            self.toast("Complétez la question et les quatre réponses.");
                        }
                    }
                    if ui.button("Retirer la dernière question").clicked() {
                        self.quiz_draft_questions.pop();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Enregistrer le QCM")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(GREEN)
                            .corner_radius(10),
                        )
                        .clicked()
                    {
                        let title = self.quiz_title.trim().to_owned();
                        if !title.is_empty() && !self.quiz_draft_questions.is_empty() {
                            self.push_undo_snapshot();
                            let questions = self.quiz_draft_questions.clone();
                            let shuffle_questions = self.quiz_shuffle_questions;
                            let shuffle_answers = self.quiz_shuffle_answers;
                            let timer_seconds = self.quiz_timer.parse::<u32>().unwrap_or(0);
                            let folder = if self.selected_quiz_folder == "Tous les QCM" {
                                None
                            } else {
                                Some(self.selected_quiz_folder.clone())
                            };
                            if let Some(c) = self.current_mut() {
                                let responses = vec![None; c.students.len()];
                                c.quizzes.push(Quiz {
                                    title,
                                    questions,
                                    responses,
                                    published: false,
                                    sessions: vec![],
                                    folder,
                                    shuffle_questions,
                                    shuffle_answers,
                                    timer_seconds,
                                });
                            }
                            save(&self.data);
                            self.selected_quiz = None;
                            self.toast("QCM enregistré. Vous pouvez le tester en mode aperçu.");
                        } else {
                            self.toast("Ajoutez un titre et au moins une question.");
                        }
                    }
                    if ui.button("Annuler").clicked() {
                        self.selected_quiz = None;
                    }
                });
                ui.add_space(8.0);
                for (i, q) in self.quiz_draft_questions.iter().enumerate() {
                    ui.label(format!("{}. {}", i + 1, q.prompt));
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("⬆ Importer un QCM JSON").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("QCM JSON", &["json"])
                    .pick_file()
                {
                    match fs::read_to_string(path)
                        .ok()
                        .and_then(|json| serde_json::from_str::<Quiz>(&json).ok())
                    {
                        Some(mut quiz) => {
                            quiz.sessions.clear();
                            quiz.responses.clear();
                            if quiz.title.trim().is_empty() || quiz.questions.is_empty() {
                                self.toast(
                                    "Le fichier QCM ne contient ni titre ni questions valides.",
                                );
                            } else {
                                if quiz.questions.iter().any(|q| q.correct_answers.is_empty()) {
                                    for q in &mut quiz.questions {
                                        q.correct_answers = vec![q.correct];
                                    }
                                }
                                if let Some(c) = self.current_mut() {
                                    if c.quizzes.iter().any(|existing| {
                                        existing.title.eq_ignore_ascii_case(&quiz.title)
                                    }) {
                                        quiz.title = format!("{} (importé)", quiz.title);
                                    }
                                    c.quizzes.push(quiz);
                                }
                                save(&self.data);
                                self.toast("QCM importé.");
                            }
                        }
                        None => self.toast("Fichier JSON invalide."),
                    }
                }
            }
        });
        ui.add_space(14.0);
        let folder_filter = self.selected_quiz_folder.clone();
        let mut preview_quiz = None;
        let mut import_quiz_file = None;
        let mut export_quiz_file = None;
        if quizzes.is_empty() && self.selected_quiz != Some(usize::MAX) {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Aucun QCM pour l’instant")
                        .size(17.0)
                        .strong()
                        .color(INK),
                );
                ui.label(
                    RichText::new("Créez un questionnaire à choix multiples pour démarrer.")
                        .color(MUTED),
                );
            });
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, quiz) in quizzes.iter().enumerate().rev().filter(|(_, quiz)| folder_filter == "Tous les QCM" || quiz.folder.as_deref() == Some(folder_filter.as_str())) {
                Self::card(ui, |ui| {
                    ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&quiz.title).size(17.0).strong().color(INK));
                            ui.label(RichText::new(format!("📁 {}",quiz.folder.as_deref().unwrap_or("Sans dossier"))).size(11.0).color(BLUE));
                            ui.label(
                                RichText::new(format!(
                                    "{} question(s) • {}",
                                    quiz.questions.len(),
                                    if quiz.published {
                                        "Préparé"
                                    } else {
                                        "Brouillon local"
                                    }
                                ))
                                .size(12.0)
                                .color(MUTED),
                            );
                        });
                        ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let mut folder_selection=quiz.folder.clone().unwrap_or_else(||"Sans dossier".into());
                            egui::ComboBox::from_id_salt(format!("quiz_folder_{i}")).selected_text(format!("📁 {}",folder_selection)).show_ui(ui,|ui|{
                                ui.selectable_value(&mut folder_selection,"Sans dossier".into(),"Sans dossier");
                                for folder in &folders {ui.selectable_value(&mut folder_selection,folder.clone(),folder);}
                            });
                            if folder_selection!=quiz.folder.clone().unwrap_or_else(||"Sans dossier".into()) {
                                self.push_undo_snapshot();
                                let target=if folder_selection=="Sans dossier"{None}else{Some(folder_selection.clone())};
                                if let Some(class)=self.current_mut(){if let Some(item)=class.quizzes.get_mut(i){item.folder=target;}}
                                save(&self.data);self.toast(format!("QCM déplacé dans « {folder_selection} »."));
                            }
                            if ui.button("⬇ JSON").on_hover_text("Exporter ce QCM").clicked(){export_quiz_file=Some(i);}
                            if ui.button("⬆ Remplacer depuis JSON").on_hover_text("Importer un fichier JSON pour remplacer ce QCM").clicked(){import_quiz_file=Some(i);}
                            if ui.button("🗑 Supprimer").clicked() {
                                self.delete_quiz = Some(i);
                            }
                            if ui
                                .add(
                                    egui::Button::new("▶  Aperçu")
                                        .fill(PALE_BLUE)
                                        .corner_radius(9),
                                )
                                .clicked()
                            {
                                preview_quiz = Some(i);
                            }
                            let mut shuffle_questions = quiz.shuffle_questions;
                            let mut shuffle_answers = quiz.shuffle_answers;
                            ui.checkbox(&mut shuffle_questions, "Mélanger questions");
                            ui.checkbox(&mut shuffle_answers, "Mélanger réponses");
                            if shuffle_questions != quiz.shuffle_questions
                                || shuffle_answers != quiz.shuffle_answers
                            {
                                self.push_undo_snapshot();
                                if let Some(class) = self.current_mut() {
                                    if let Some(target_quiz) = class.quizzes.get_mut(i) {
                                        target_quiz.shuffle_questions = shuffle_questions;
                                        target_quiz.shuffle_answers = shuffle_answers;
                                    }
                                }
                                save(&self.data);
                            }
                            if ui
                                .button(if quiz.sessions.iter().any(|s| s.active) {
                                    "⏹ Terminer"
                                } else {
                                    "🌐 Démarrer le QCM en réseau"
                                })
                                .clicked()
                            {
                                if quiz.sessions.iter().any(|s| s.active) {
                                    self.quiz_session_code = quiz
                                        .sessions
                                        .iter()
                                        .find(|s| s.active)
                                        .map(|s| s.code.clone())
                                        .unwrap_or_default();
                                    let closing_code = self.quiz_session_code.clone();
                                    self.stop_quiz_session(i,&closing_code);
                                    self.toast("Session fermée. Les résultats reçus sont conservés ci-dessous.");
                                } else {
                                    self.server_error=None;self.qr_texture=None;
                                    match self.launch_quiz_server(i) {
                                        Ok(address) => self.toast(format!(
                                            "Session lancée : {address} — Code {}",
                                            self.quiz_session_code
                                        )),
                                        Err(message) => self.server_error = Some(message),
                                    }
                                }
                            }
                        });
                        if quiz.sessions.iter().any(|s| s.active)
                            && let Some(address) = &self.server_address
                        {
                            ui.label(RichText::new(format!("Adresse élève : {address} • Code : {}",self.quiz_session_code)).strong().color(GREEN));
                            if self.qr_texture.is_none(){self.qr_texture=draw_qr(ui.ctx(),address);}
                            if let Some(qr)=&self.qr_texture{ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(120.0)));}
                        }
                        if let Some(error) = &self.server_error {
                            ui.label(RichText::new(error).color(Color32::from_rgb(190, 67, 67)));
                        }
                        if let Some(session)=quiz.sessions.iter().rev().find(|s|s.code==self.quiz_session_code) {
                            ui.label(RichText::new(format!("Résultats reçus : {} / {}",session.results.len(),quiz_students)).strong().color(BLUE));
                            ui.horizontal_wrapped(|ui|{for result in &session.results{ui.label(format!("{} : {}/{}",result.student,result.score,quiz.questions.len()));}});
                            if !session.results.is_empty() && ui.button("Importer les notes au carnet").clicked(){self.push_undo_snapshot();self.import_quiz_results(i);}
                            for (question_index,counts) in session.question_stats.iter().enumerate(){let total=counts.iter().sum::<usize>();let correct=quiz.questions.get(question_index).map(|q|if q.correct_answers.is_empty(){vec![q.correct]}else{q.correct_answers.clone()}).unwrap_or_default();let correct_count=correct.iter().filter_map(|choice|counts.get(*choice)).sum::<usize>();ui.label(format!("Q{} : {} réponse(s), {} correcte(s)",question_index+1,total,correct_count));}
                        }
                        });
                    });
                    });
                    if quiz.sessions.iter().any(|s|s.active) {
                        ui.separator();
                        ui.label(RichText::new("📡 Session élève active").strong().color(GREEN));
                        ui.label(RichText::new(format!("À communiquer à la classe : {}", self.server_address.as_deref().unwrap_or("URL locale indisponible"))).size(13.0).color(INK));
                        ui.label(RichText::new(format!("Code d’accès : {}", quiz.sessions.iter().find(|s|s.active).map(|s|s.code.as_str()).unwrap_or("—"))).size(18.0).strong().color(BLUE));
                        ui.label(RichText::new("Les élèves ouvrent l’adresse dans leur navigateur, sur le même réseau que cet ordinateur.").size(12.0).color(MUTED));
                    }
                    if self.selected_quiz == Some(i) {
                        ui.separator();
                        if let Some((score, total)) = self.quiz_result {
                            ui.label(
                                RichText::new(format!(
                                    "Résultat : {score} bonne(s) réponse(s) sur {total}."
                                ))
                                .size(16.0)
                                .strong()
                                .color(GREEN),
                            );
                            if ui.button("Recommencer l’aperçu").clicked() {
                                preview_quiz = Some(i);
                            }
                        } else if let Some(q) = quiz.questions.get(self.quiz_answer) {
                            ui.label(
                                RichText::new(format!(
                                    "Question {} sur {}",
                                    self.quiz_answer + 1,
                                    quiz.questions.len()
                                ))
                                .color(BLUE),
                            );
                            ui.label(RichText::new(&q.prompt).size(16.0).strong().color(INK));
                            for (choice, text) in q.choices.iter().enumerate() {
                                if q.correct_answers.len()>1 {let mut selected=self.quiz_preview_answers.get(self.quiz_answer).cloned().unwrap_or_default();let mut value=selected.contains(&choice);if ui.checkbox(&mut value,text).changed(){if value{selected.push(choice);}else{selected.retain(|n|*n!=choice);}if self.quiz_preview_answers.len()<=self.quiz_answer{self.quiz_preview_answers.resize(self.quiz_answer+1,vec![]);}self.quiz_preview_answers[self.quiz_answer]=selected;}}
                                else {ui.radio_value(&mut self.quiz_selected_answer,Some(choice),text);}
                            }
                            if ui
                                .add_enabled(
                                    self.quiz_selected_answer.is_some() || q.correct_answers.len()>1 && !self.quiz_preview_answers.get(self.quiz_answer).is_none_or(|selected|selected.is_empty()),
                                    egui::Button::new("Valider la réponse  →")
                                        .fill(BLUE)
                                        .corner_radius(9),
                                )
                                .clicked()
                            {
                                if q.correct_answers.len()==1{self.quiz_preview_answers.push(vec![self.quiz_selected_answer.unwrap_or(usize::MAX)]);}
                                self.quiz_answer += 1;
                                if self.quiz_answer >= quiz.questions.len() {
                                    let score = quiz
                                        .questions
                                        .iter()
                                        .enumerate()
                                        .filter(|(n, q)| {
                                            let mut selected=self.quiz_preview_answers.get(*n).cloned().unwrap_or_default();let mut expected=if q.correct_answers.is_empty(){vec![q.correct]}else{q.correct_answers.clone()};selected.sort_unstable();expected.sort_unstable();selected==expected
                                        })
                                        .count();
                                    self.quiz_result = Some((score, quiz.questions.len()));
                                } else {
                                    self.quiz_selected_answer = None;
                                }
                            }
                        }
                    }
                });
                ui.add_space(8.0);
            }
        });
        if let Some(i) = self.delete_quiz.take() {
            self.push_undo_snapshot();
            let active_code = self
                .current()
                .and_then(|c| c.quizzes.get(i))
                .and_then(|q| q.sessions.iter().find(|s| s.active))
                .map(|s| s.code.clone());
            if let Some(code) = active_code {
                self.stop_quiz_session(i, &code);
            }
            if let Some(c) = self.current_mut() {
                if i < c.quizzes.len() {
                    c.quizzes.remove(i);
                }
            }
            self.selected_quiz = None;
            save(&self.data);
            self.toast("QCM supprimé.");
        }
        if let Some(i) = export_quiz_file {
            if let Some(quiz) = self.current().and_then(|c| c.quizzes.get(i)) {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!("{}.json", quiz.title))
                    .add_filter("JSON", &["json"])
                    .save_file()
                {
                    if let Ok(text) = serde_json::to_string_pretty(quiz) {
                        let _ = fs::write(path, text);
                        self.toast("QCM exporté en JSON.");
                    }
                }
            }
        }
        if let Some(i) = import_quiz_file {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .pick_file()
            {
                if let Some(mut quiz) = fs::read_to_string(path)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Quiz>(&text).ok())
                {
                    quiz.sessions.clear();
                    quiz.responses.clear();
                    if quiz.questions.iter().any(|q| q.correct_answers.is_empty()) {
                        for q in &mut quiz.questions {
                            q.correct_answers = vec![q.correct];
                        }
                    }
                    self.push_undo_snapshot();
                    if let Some(c) = self.current_mut() {
                        if i < c.quizzes.len() {
                            quiz.folder = c.quizzes[i].folder.clone();
                            c.quizzes[i] = quiz;
                        }
                    }
                    save(&self.data);
                    self.toast("QCM remplacé depuis JSON.");
                } else {
                    self.toast("Fichier QCM JSON invalide.");
                }
            }
        }
        if let Some(i) = preview_quiz {
            self.selected_quiz = Some(i);
            self.quiz_answer = 0;
            self.quiz_selected_answer = None;
            self.quiz_preview_answers.clear();
            self.quiz_result = None;
        }
        ui.add_space(12.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("À propos de Classe Facile")
                    .strong()
                    .color(INK),
            );
            ui.label(RichText::new("Créez des QCM, partagez-les sur le réseau local avec vos élèves et importez les résultats dans le carnet de notes.").size(12.0).color(MUTED));
        });
    }
    fn wheel_page(&mut self, ui: &mut egui::Ui) {
        let class = self.current().cloned();
        let Some(class) = class else {
            Self::heading(
                ui,
                "Roulette des élèves",
                "Créez une classe pour tirer un élève au sort.",
            );
            return;
        };
        let students = class
            .students
            .iter()
            .filter(|student| !class.wheel_excluded_ids.contains(&student.id))
            .map(|student| {
                (
                    student.id,
                    format!("{} {}", student.first, student.last),
                    student.photo.clone(),
                )
            })
            .collect::<Vec<_>>();
        let winner = self
            .wheel_winner_id
            .and_then(|id| class.students.iter().find(|student| student.id == id));
        Self::heading(
            ui,
            "Roulette des élèves",
            &format!(
                "{} élève(s) dans la sélection • {}",
                students.len(),
                class.name
            ),
        );
        ui.label("Lancez la roulette pour choisir un élève au hasard. Le gagnant est retiré du prochain tirage, jusqu’à la réinitialisation.");
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !students.is_empty() && self.wheel_spin.is_none(),
                    egui::Button::new("🎡 Lancer la roulette")
                        .fill(BLUE)
                        .corner_radius(10),
                )
                .clicked()
            {
                let mut random = [0u8; 8];
                if getrandom::fill(&mut random).is_ok() {
                    let start = self.wheel_spin.map(|(_, _, angle, _)| angle).unwrap_or(0.0);
                    let value = u64::from_ne_bytes(random);
                    let selected_index = (value % students.len() as u64) as usize;
                    let slice = std::f32::consts::TAU / students.len() as f32;
                    let desired =
                        (-(selected_index as f32 + 0.5) * slice).rem_euclid(std::f32::consts::TAU);
                    let alignment = (desired - start.rem_euclid(std::f32::consts::TAU))
                        .rem_euclid(std::f32::consts::TAU);
                    let turns = 7.0 + (value.rotate_left(17) % 4) as f32;
                    let travel = turns * std::f32::consts::TAU + alignment;
                    self.wheel_spin = Some((
                        std::time::Instant::now(),
                        start,
                        travel,
                        students[selected_index].0,
                    ));
                    self.wheel_winner_id = None;
                }
            }
            if ui.button("↻ Réinitialiser les tirages").clicked() {
                self.push_undo_snapshot();
                if let Some(class) = self.current_mut() {
                    class.wheel_excluded_ids.clear();
                }
                self.wheel_elapsed_ids.clear();
                self.wheel_winner_id = None;
                save(&self.data);
            }
            if let Some(winner) = winner {
                ui.label(
                    RichText::new(format!("Dernier tirage : {} {}", winner.first, winner.last))
                        .strong()
                        .color(GREEN),
                );
            }
        });
        let mut angle = self
            .wheel_spin
            .map(|(_, start, travel, _)| start + travel)
            .unwrap_or(0.0);
        let mut finished = None;
        if let Some((started, start, travel, selected_id)) = self.wheel_spin {
            let progress = (started.elapsed().as_secs_f32() / 4.2).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - progress).powi(4);
            angle = start + travel * eased;
            if progress >= 1.0 {
                finished = Some((selected_id, selected_id));
                self.wheel_spin = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
        let choices = students
            .iter()
            .map(|(id, label, path)| wheel::WheelChoice {
                id: *id,
                label: label.clone(),
                photo: path
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path)),
            })
            .collect::<Vec<_>>();
        ui.vertical_centered(|ui| {
            wheel::draw(ui, &choices, angle, self.wheel_winner_id);
            if students.is_empty() {
                ui.label("Tous les élèves ont été tirés. Réinitialisez pour recommencer.");
            }
        });
        if let Some((seed, id)) = finished {
            let winner_name = class
                .students
                .iter()
                .find(|student| student.id == id)
                .map(|student| format!("{} {}", student.first, student.last))
                .unwrap_or_else(|| "Élève".into());
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                class.wheel_excluded_ids.push(id);
            }
            self.wheel_winner_id = Some(id);
            self.wheel_elapsed_ids.push(seed);
            save(&self.data);
            self.toast(format!("La roulette a choisi {winner_name} !"));
        }
    }
    fn load_photo_texture(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| saved == path) {
            return Some(texture.clone());
        }
        let bytes = fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes)
            .ok()?
            .thumbnail(128, 128)
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(path.to_owned(), pixels, Default::default());
        self.textures.push((path.to_owned(), texture.clone()));
        Some(texture)
    }
    fn seating_page(&mut self, ui: &mut egui::Ui) {
        let (name, students, plans, active_plan) = self
            .current()
            .map(|class| {
                (
                    class.name.clone(),
                    class
                        .students
                        .iter()
                        .map(|student| {
                            (
                                student.id,
                                format!("{} {}", student.first, student.last),
                                student.photo.clone(),
                            )
                        })
                        .collect::<Vec<_>>(),
                    class.plans.clone(),
                    class.current_plan,
                )
            })
            .unwrap_or_default();
        let rows = plans.get(active_plan).map(|p| p.rows).unwrap_or(4);
        let columns = plans.get(active_plan).map(|p| p.columns).unwrap_or(6);
        let mut desk_positions = plans
            .get(active_plan)
            .map(|plan| {
                if plan.desk_positions.is_empty() && !students.is_empty() {
                    students
                        .iter()
                        .enumerate()
                        .map(|(index, student)| DeskPosition {
                            id: index as u64 + 1,
                            student_id: student.0,
                            x: 0.08 + (index % 4) as f32 * 0.21,
                            y: 0.15 + (index / 4) as f32 * 0.20,
                        })
                        .collect()
                } else {
                    plan.desk_positions.clone()
                }
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "Plan de classe",
            &format!("Disposez les bureaux librement et déposez-y les photos des élèves • {name}"),
        );
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label("Plan enregistré");
            let mut plan_index = active_plan;
            egui::ComboBox::from_id_salt("seating_plan_select")
                .selected_text(
                    plans
                        .get(active_plan)
                        .map(|p| p.name.as_str())
                        .unwrap_or("Plan principal"),
                )
                .show_ui(ui, |ui| {
                    for (i, plan) in plans.iter().enumerate() {
                        ui.selectable_value(&mut plan_index, i, &plan.name);
                    }
                });
            if plan_index != active_plan {
                self.push_undo_snapshot();
                if let Some(c) = self.current_mut() {
                    c.current_plan = plan_index;
                    save(&self.data);
                }
                return;
            }
            ui.label("Taille des bureaux");
            ui.label(RichText::new("Glissez les cartes photo et placez-les librement. Les positions sont sauvegardées.").size(12.0).color(MUTED));
            if ui.button("＋ Ajouter un bureau").clicked() {
                let count = desk_positions.len();
                self.push_undo_snapshot();
                if let Some(class) = self.current_mut() {
                    let id = class.next_desk_id;
                    class.next_desk_id = class.next_desk_id.saturating_add(1);
                    if let Some(plan) = class.plans.get_mut(active_plan) {
                        plan.desk_positions.push(DeskPosition { id, student_id: 0, x: 0.22 + (count % 4) as f32 * 0.18, y: 0.22 + (count / 4) as f32 * 0.18 });
                        plan.desk_positions_initialized = true;
                    }
                }
                save(&self.data);
            }
            if ui.button("Grille classique…").clicked() {
                self.notice = Some("Utilisez les commandes de grille ci-dessous pour remettre les bureaux en grille.".into());
            }
            if self.seating_synced_plan != Some((self.data.active_class, active_plan)) {
                self.seating_rows = rows.to_string();
                self.seating_columns = columns.to_string();
                self.seating_synced_plan = Some((self.data.active_class, active_plan));
            }
            ui.collapsing("Options de grille", |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.seating_rows).desired_width(48.0));
                    ui.label("×");
                    ui.add(egui::TextEdit::singleline(&mut self.seating_columns).desired_width(48.0));
                    if ui.button("Appliquer").clicked() {
                        if let (Ok(rows), Ok(columns)) = (self.seating_rows.parse::<usize>(), self.seating_columns.parse::<usize>()) {
                            if rows > 0 && columns > 0 && rows * columns <= 200 {
                                self.push_undo_snapshot();
                                if let Some(class) = self.current_mut() {
                                    if let Some(plan) = class.plans.get_mut(class.current_plan) {
                                        plan.rows = rows;
                                        plan.columns = columns;
                                        plan.seats.resize(rows * columns, None);
                                        class.seats = plan.seats.clone();
                                    }
                                }
                                save(&self.data);
                                self.toast("Dimensions du plan enregistrées.");
                            } else { self.toast("La grille doit contenir entre 1 et 200 places."); }
                        }
                    }
                });
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.plan_name)
                    .hint_text("Nom du nouveau plan")
                    .desired_width(150.0),
            );
            if ui.button("＋ Nouveau plan").clicked() {
                let name = self.plan_name.trim().to_owned();
                if !name.is_empty() {
                    self.push_undo_snapshot();
                    if let Some(c) = self.current_mut() {
                        let rows = plans.get(active_plan).map(|p| p.rows).unwrap_or(4);
                        let columns = plans.get(active_plan).map(|p| p.columns).unwrap_or(6);
                        c.plans.push(SeatingPlan {
                            name,
                            rows,
                            columns,
                            seats: vec![None; rows * columns],
                            student_ids: vec![None; rows * columns],
                            desk_positions: vec![],
                            desk_positions_initialized: true,
                        });
                        c.current_plan = c.plans.len() - 1;
                    }
                    self.plan_name.clear();
                    self.seating_synced_plan = None;
                    save(&self.data);
                    self.toast("Nouveau plan créé.");
                }
            }
        });
        let board_size = Vec2::new(ui.available_width().max(300.0), 560.0);
        let board_rect = ui.allocate_space(board_size).1;
        let layout = egui::Layout::default();
        let board = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("free_seating_board", active_plan))
                .max_rect(board_rect)
                .layout(layout),
        );
        let board_bg = if ui.visuals().dark_mode {
            Color32::from_rgb(38, 49, 66)
        } else {
            Color32::from_rgb(248, 250, 253)
        };
        board.painter().rect_filled(board_rect, 16.0, board_bg);
        board.painter().rect_stroke(
            board_rect,
            16.0,
            Stroke::new(1.0, Color32::from_rgb(218, 225, 238)),
            egui::StrokeKind::Inside,
        );
        board.painter().text(
            board_rect.center_top() + Vec2::new(0.0, 18.0),
            egui::Align2::CENTER_TOP,
            "ESPACE DE LA CLASSE — déposez les élèves ici",
            egui::FontId::proportional(13.0),
            MUTED,
        );
        let mut board_dirty = false;
        let mut board_dragged = false;
        let desk_size = Vec2::new(172.0, 112.0);
        let mut assignments = Vec::new();
        let mut changed_positions = Vec::new();
        let desks = plans
            .get(active_plan)
            .map(|plan| plan.desk_positions.clone())
            .unwrap_or_default();
        let pointer_released = ui.input(|input| input.pointer.any_released());
        let mut current_pointer = None;
        let mut active_dragged_student = None;
        for desk in &desks {
            let rect = egui::Rect::from_min_size(
                Pos2::new(
                    board_rect.left() + desk.x * board_rect.width(),
                    board_rect.top() + desk.y * board_rect.height(),
                ),
                Vec2::new(172.0, 112.0),
            );
            let seat = ui.interact(
                rect,
                egui::Id::new(("desk_drop", active_plan, desk.id)),
                egui::Sense::click_and_drag(),
            );
            let dragged_student =
                egui::DragAndDrop::payload::<u64>(ui.ctx()).map(|payload| *payload);
            if dragged_student.is_some() {
                active_dragged_student = dragged_student;
                current_pointer = ui.input(|input| input.pointer.interact_pos());
            }
            if pointer_released
                && seat.contains_pointer()
                && let Some(student_id) = dragged_student
            {
                assignments.push((desk.id, student_id));
            }
            let hovered = seat.hovered();
            let occupant = students.iter().find(|student| student.0 == desk.student_id);
            let fill = if hovered {
                Color32::from_rgb(221, 235, 255)
            } else {
                Color32::WHITE
            };
            ui.painter().rect_filled(rect, 12.0, fill);
            ui.painter().rect_stroke(
                rect,
                12.0,
                Stroke::new(
                    2.0,
                    if hovered {
                        BLUE
                    } else {
                        Color32::from_rgb(203, 213, 228)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    rect.left_top() + Vec2::new(8.0, 8.0),
                    Vec2::new(30.0, 30.0),
                ),
                6.0,
                Color32::from_rgb(235, 241, 255),
            );
            ui.painter().text(
                rect.left_top() + Vec2::new(23.0, 23.0),
                egui::Align2::CENTER_CENTER,
                "▦",
                egui::FontId::proportional(18.0),
                BLUE,
            );
            if let Some(student) = occupant {
                let photo_rect = egui::Rect::from_min_size(
                    rect.left_top() + Vec2::new(10.0, 48.0),
                    Vec2::splat(46.0),
                );
                if let Some(photo) = student
                    .2
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path))
                {
                    ui.painter().image(
                        photo.id(),
                        photo_rect,
                        egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter()
                        .circle_filled(photo_rect.center(), 22.0, PALE_BLUE);
                    ui.painter().text(
                        photo_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "👤",
                        egui::FontId::proportional(20.0),
                        BLUE,
                    );
                }
                ui.painter().text(
                    rect.left_top() + Vec2::new(65.0, 60.0),
                    egui::Align2::LEFT_CENTER,
                    &student.1,
                    egui::FontId::proportional(13.0),
                    INK,
                );
                ui.painter().text(
                    rect.left_top() + Vec2::new(65.0, 83.0),
                    egui::Align2::LEFT_CENTER,
                    "Élève · bureau",
                    egui::FontId::proportional(10.0),
                    MUTED,
                );
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Bureau libre",
                    egui::FontId::proportional(12.0),
                    MUTED,
                );
            }
            if seat.dragged()
                && let Some(pointer) = seat.interact_pointer_pos()
            {
                changed_positions.push((
                    desk.id,
                    ((pointer.x - board_rect.left() - rect.width() * 0.5) / board_rect.width())
                        .clamp(0.0, 1.0 - rect.width() / board_rect.width()),
                    ((pointer.y - board_rect.top() - rect.height() * 0.5) / board_rect.height())
                        .clamp(0.08, 1.0 - rect.height() / board_rect.height()),
                ));
                board_dirty = true;
                board_dragged = true;
            }
            if seat.clicked() && !board_dragged && dragged_student.is_none() {
                if let Some(index) = self
                    .selected_student
                    .filter(|index| *index < students.len())
                {
                    let student_id = students[index].0;
                    if let Some(class) = self.current_mut()
                        && let Some(plan) = class.plans.get_mut(active_plan)
                    {
                        plan.desk_positions_initialized = true;
                        if let Some(old) = plan
                            .desk_positions
                            .iter_mut()
                            .find(|item| item.student_id == student_id)
                        {
                            old.x = desk.x;
                            old.y = desk.y;
                        } else {
                            let id = class.next_desk_id;
                            class.next_desk_id = class.next_desk_id.saturating_add(1);
                            plan.desk_positions.push(DeskPosition {
                                id,
                                student_id,
                                x: desk.x,
                                y: desk.y,
                            });
                        }
                    }
                    self.selected_student = None;
                    board_dirty = true;
                }
            }
        }
        let available_students = students.clone();
        ui.add_space(12.0);
        ui.label(RichText::new("Élèves à placer — faites glisser leur photo vers un bureau existant, ou sur l’espace pour en créer un.").strong().color(INK));
        ui.horizontal_wrapped(|ui| {
            for (index, student) in available_students.iter().enumerate() {
                let texture = student
                    .2
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path));
                let response = ui.dnd_drag_source(
                    egui::Id::new(("free_student", student.0)),
                    student.0,
                    |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(texture) = &texture {
                                ui.add(
                                    egui::Image::new(texture)
                                        .fit_to_exact_size(Vec2::splat(58.0))
                                        .corner_radius(10.0),
                                );
                            } else {
                                ui.add_sized(
                                    [58.0, 58.0],
                                    egui::Label::new(RichText::new("👤").size(28.0)),
                                );
                            }
                            ui.label(RichText::new(&student.1).size(11.0));
                        });
                    },
                );
                let _ = (response, index);
            }
        });
        if pointer_released
            && let (Some(pointer), Some(id)) = (current_pointer, active_dragged_student)
            && board_rect.contains(pointer)
        {
            let over_desk = desks.iter().any(|desk| {
                egui::Rect::from_min_size(
                    Pos2::new(
                        board_rect.left() + desk.x * board_rect.width(),
                        board_rect.top() + desk.y * board_rect.height(),
                    ),
                    desk_size,
                )
                .contains(pointer)
            });
            if !over_desk {
                let id_desk = self.current().map(|class| class.next_desk_id).unwrap_or(1);
                desk_positions.push(DeskPosition {
                    id: id_desk,
                    student_id: id,
                    x: ((pointer.x - board_rect.left() - desk_size.x * 0.5) / board_rect.width())
                        .clamp(0.0, 1.0 - desk_size.x / board_rect.width()),
                    y: ((pointer.y - board_rect.top() - desk_size.y * 0.5) / board_rect.height())
                        .clamp(0.08, 1.0 - desk_size.y / board_rect.height()),
                });
                board_dirty = true;
            }
            egui::DragAndDrop::clear_payload(ui.ctx());
        }
        if !assignments.is_empty() || !changed_positions.is_empty() || board_dirty {
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut()
                && let Some(plan) = class.plans.get_mut(active_plan)
            {
                plan.desk_positions_initialized = true;
                for (id, x, y) in changed_positions {
                    if let Some(desk) = plan.desk_positions.iter_mut().find(|desk| desk.id == id) {
                        desk.x = x;
                        desk.y = y;
                    }
                }
                for (desk_id, student_id) in assignments {
                    let occupied_id = plan
                        .desk_positions
                        .iter()
                        .find(|desk| desk.id == desk_id)
                        .map(|desk| desk.student_id)
                        .unwrap_or_default();
                    if let Some(old_desk) = plan
                        .desk_positions
                        .iter_mut()
                        .find(|desk| desk.student_id == student_id)
                    {
                        old_desk.student_id = occupied_id;
                    }
                    if let Some(target_desk) = plan
                        .desk_positions
                        .iter_mut()
                        .find(|desk| desk.id == desk_id)
                    {
                        target_desk.student_id = student_id;
                    }
                }
                plan.desk_positions = desk_positions;
            }
            save(&self.data);
        }
    }
}
impl eframe::App for ClasseFacileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui, _frame);
    }
}
impl ClasseFacileApp {
    fn draw(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.sync_from_server();
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            self.undo();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) {
            self.redo();
        }
        theme::apply(&ctx, self.dark_theme);
        // egui clears unpainted panel gaps with the renderer's black clear color.
        // Paint the whole client area first so stale panel geometry cannot leave a black strip.
        let client_rect = ctx.content_rect();
        let background = if self.dark_theme {
            Color32::from_rgb(23, 31, 44)
        } else {
            BACKGROUND
        };
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            client_rect,
            CornerRadius::ZERO,
            background,
        );
        self.top_bar(root_ui);
        self.sidebar(root_ui);
        if self.settings_open {
            egui::Window::new("Paramètres et protection des données").collapsible(false).resizable(true).show(&ctx,|ui|{ui.checkbox(&mut self.dark_theme,"Thème sombre");ui.separator();ui.label(RichText::new("Chiffrement optionnel du fichier de données").strong());if secure_store_exists(){ui.label("La sauvegarde chiffrée est active; un mot de passe sera demandé au prochain démarrage.");ui.label("⚠ Perdre ce mot de passe rendra les données irrécupérables.");ui.add(egui::TextEdit::singleline(&mut self.password_disable_confirm).password(true).hint_text("Mot de passe actuel pour désactiver"));if ui.button("Désactiver le chiffrement (créer une copie JSON)").clicked(){let encrypted=fs::read(secure_store_path()).ok();let has_password=store_password().lock().ok().is_some_and(|p|p.is_some());if let Some(bytes)=encrypted.filter(|_|has_password){if let Some(plain)=decrypt_store(&bytes,self.password_disable_confirm.as_bytes()){let temp=data_path().with_extension("json.tmp");if fs::write(&temp,plain).is_ok()&&fs::rename(temp,data_path()).is_ok(){let _=fs::remove_file(secure_store_path());if let Ok(mut saved)=store_password().lock(){*saved=None;}self.password_disable_confirm.clear();self.encryption_enabled=false;self.secure_message="Une copie JSON non chiffrée est maintenant active.".into();}else{self.secure_message="Impossible d’écrire le fichier JSON en clair.".into();}}else{self.secure_message="Mot de passe incorrect.".into();}}else{self.secure_message="Mot de passe incorrect ou fichier indisponible.".into();}}}else{ui.label("Le mot de passe ne peut pas être récupéré. Conservez-le avant activation.");ui.add(egui::TextEdit::singleline(&mut self.password_first).password(true).hint_text("Mot de passe (10 caractères minimum)"));ui.add(egui::TextEdit::singleline(&mut self.password_confirm).password(true).hint_text("Confirmer le mot de passe"));if ui.button("Activer le chiffrement").clicked(){self.save_encrypted();}}
            ui.separator();ui.label(RichText::new("Effacer les données personnelles d’un élève").strong());let names=self.current().map(|c|c.students.iter().map(|s|format!("{} {}",s.first,s.last)).collect::<Vec<_>>()).unwrap_or_default();if let Some(index)=self.erase_student_pending{ui.label(format!("Confirmez l’effacement complet de {} ?",names.get(index).map(String::as_str).unwrap_or("cet élève")));ui.horizontal(|ui|{if ui.button("Annuler").clicked(){self.erase_student_pending=None;}if ui.button("Effacer définitivement").clicked(){self.student_erase_confirmed=true;}});if self.student_erase_confirmed{self.erase_student_personal_data(index);}}else{egui::ComboBox::from_id_salt("erase_student").selected_text("Choisir un élève à effacer…").show_ui(ui,|ui|{for (i,name) in names.iter().enumerate(){if ui.selectable_label(false,name).clicked(){self.erase_student_pending=Some(i);}}});}
            if !self.secure_message.is_empty(){ui.colored_label(GREEN,&self.secure_message);}
        });
        }
        if self.class_manager_open {
            egui::Window::new("Gérer les classes")
                .collapsible(false)
                .resizable(true)
                .show(&ctx, |ui| {
                    ui.label("Renommez ou supprimez une classe. La suppression retire aussi les élèves, notes, plans et QCM de cette classe.");
                    ui.separator();
                    let classes = self.data.classes.iter().enumerate().map(|(index, class)| (index, class.name.clone(), class.icon.clone())).collect::<Vec<_>>();
                    for (index, name, icon) in classes {
                        ui.horizontal(|ui| {
                            ui.label(format!("{icon}  {name}"));
                            if self.class_edit_index == Some(index) {
                                ui.add(egui::TextEdit::singleline(&mut self.class_edit_name).desired_width(180.0));
                                if ui.button("Enregistrer").clicked() {
                                    let renamed = self.class_edit_name.trim().to_owned();
                                    if !renamed.is_empty() {
                                        self.push_undo_snapshot();
                                        if let Some(class) = self.data.classes.get_mut(index) { class.name = renamed; }
                                        save(&self.data);
                                        self.class_edit_index = None;
                                    }
                                }
                                if ui.button("Annuler").clicked() { self.class_edit_index = None; }
                            } else {
                                if ui.button("✎ Renommer").clicked() {
                                    self.class_edit_name = name.clone();
                                    self.class_edit_index = Some(index);
                                }
                                if ui.button("🗑 Supprimer").clicked() { self.class_delete_pending = Some(name.clone()); }
                            }
                        });
                        if self.class_delete_pending.as_deref() == Some(name.as_str()) {
                            ui.horizontal(|ui| {
                                ui.colored_label(Color32::from_rgb(180, 55, 55), format!("Supprimer « {name} » et toutes ses données ?"));
                                if ui.button("Confirmer").clicked() {
                                    if self.server.is_some() {
                                        self.toast("Arrêtez d’abord le serveur QCM avant de supprimer une classe.");
                                    } else {
                                        self.push_undo_snapshot();
                                        let remove_index = self.data.classes.iter().position(|class| class.name == name);
                                        if let Some(remove_index) = remove_index {
                                            self.data.classes.remove(remove_index);
                                            if self.data.classes.is_empty() { self.data.active_class = 0; }
                                            else if self.data.active_class > remove_index { self.data.active_class -= 1; }
                                            else if self.data.active_class == remove_index { self.data.active_class = remove_index.min(self.data.classes.len() - 1); }
                                        }
                                        self.page = Page::Accueil;
                                        self.selected_student = None;
                                        save(&self.data);
                                        self.class_delete_pending = None;
                                    }
                                }
                                if ui.button("Garder").clicked() { self.class_delete_pending = None; }
                            });
                        }
                    }
                    ui.separator();
                    if ui.button("Fermer").clicked() { self.class_manager_open = false; }
                });
        }
        if self.new_class_dialog {
            egui::Window::new("Créer une classe")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.label("Nom de la classe");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_class_name)
                            .hint_text("Ex. 6e A")
                            .desired_width(300.0),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Icône");
                        egui::ComboBox::from_id_salt("new_class_icon")
                            .selected_text(&self.class_icon)
                            .show_ui(ui, |ui| {
                                for icon in
                                    ["📘", "🧪", "🎨", "🌍", "📐", "🧬", "🎵", "⭐", "⚽", "💻"]
                                {
                                    ui.selectable_value(&mut self.class_icon, icon.into(), icon);
                                }
                            });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Créer la classe")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(BLUE)
                                .corner_radius(10),
                            )
                            .clicked()
                        {
                            let name = self.new_class_name.trim().to_owned();
                            if !name.is_empty() {
                                self.push_undo_snapshot();
                                let mut class = Classroom::new(name);
                                class.icon = self.class_icon.clone();
                                self.data.classes.push(class);
                                self.data.active_class = self.data.classes.len() - 1;
                                self.page = Page::Accueil;
                                save(&self.data);
                                self.toast("Votre classe est prête !");
                                self.new_class_dialog = false;
                            }
                        }
                        if ui.button("Annuler").clicked() {
                            self.new_class_dialog = false;
                        }
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(if self.dark_theme {
                        Color32::from_rgb(23, 31, 44)
                    } else {
                        BACKGROUND
                    })
                    .inner_margin(egui::Margin::symmetric(32, 30)),
            )
            .show(root_ui, |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| match self.page {
                        Page::Accueil => self.home(ui),
                        Page::Eleves => self.students_page(ui),
                        Page::Notes => self.grades_page(ui),
                        Page::Plan => self.seating_page(ui),
                        Page::Roulette => self.wheel_page(ui),
                        Page::Qcm => self.quiz_page(ui),
                    });
            });
        if let Some(message) = self.notice.clone() {
            if !message.starts_with("seat:") && !message.starts_with("student:") {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-24.0, -20.0])
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(28, 47, 75))
                            .corner_radius(12)
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.label(RichText::new(message).color(Color32::WHITE));
                            });
                    });
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_assigns_stable_student_ids_and_preserves_grade_values() {
        let mut data = Data {
            classes: vec![Classroom {
                students: vec![Student {
                    id: 0,
                    first: "Ada".into(),
                    last: "Lovelace".into(),
                    photo: None,
                }],
                grades: vec![Grade {
                    title: "Test".into(),
                    scores: vec![Some(17.0)],
                    ..Grade::default()
                }],
                ..Classroom::default()
            }],
            ..Data::default()
        };
        migrate_data(&mut data);
        let class = &data.classes[0];
        let id = class.students[0].id;
        assert_ne!(id, 0);
        assert_eq!(
            class.grades[0].scores_by_student_id.get(&id),
            Some(&Some(17.0))
        );
        assert_eq!(class.grades[0].scores, vec![Some(17.0)]);
        let next_id = data.next_student_id;
        migrate_data(&mut data);
        assert_eq!(data.classes[0].students[0].id, id);
        assert_eq!(data.next_student_id, next_id);
    }

    #[test]
    fn ambiguous_legacy_quiz_names_are_not_linked_to_an_arbitrary_student() {
        let mut data = Data {
            classes: vec![Classroom {
                students: vec![
                    Student {
                        first: "Sam".into(),
                        last: "Lee".into(),
                        ..Student::default()
                    },
                    Student {
                        first: "Sam".into(),
                        last: "Lee".into(),
                        ..Student::default()
                    },
                ],
                quizzes: vec![Quiz {
                    sessions: vec![QuizSession {
                        results: vec![QuizResult {
                            student: "Sam Lee".into(),
                            ..QuizResult::default()
                        }],
                        ..QuizSession::default()
                    }],
                    ..Quiz::default()
                }],
                ..Classroom::default()
            }],
            ..Data::default()
        };
        migrate_data(&mut data);
        assert_eq!(
            data.classes[0].quizzes[0].sessions[0].results[0].student_id,
            None
        );
    }

    #[test]
    fn backup_path_preserves_destination_name() {
        assert_eq!(
            backup_path(std::path::Path::new("/tmp/.classe-facile.json"), 1),
            PathBuf::from("/tmp/.classe-facile.json.bak")
        );
        assert_eq!(
            backup_path(std::path::Path::new("/tmp/.classe-facile.secure"), 2),
            PathBuf::from("/tmp/.classe-facile.secure.bak.1")
        );
    }

    #[test]
    fn encrypt_and_decrypt_store_roundtrip() {
        let plain = br#"{"classes":[]}"#;
        let encrypted = encrypt_store(plain, b"mot-de-passe-long").unwrap();
        assert!(encrypted.starts_with(b"CFENC1"));
        assert_eq!(
            decrypt_store(&encrypted, b"mot-de-passe-long").as_deref(),
            Some(plain.as_slice())
        );
        assert!(decrypt_store(&encrypted, b"mauvais-mot-de-passe").is_none());
    }

    #[test]
    fn remove_student_records_updates_appreciations_desks_and_exclusions() {
        let mut class = Classroom::new("6e A".into());
        class.students = vec![
            Student {
                id: 10,
                first: "Ada".into(),
                last: "Lovelace".into(),
                photo: Some("/tmp/ada.png".into()),
            },
            Student {
                id: 11,
                first: "Alan".into(),
                last: "Turing".into(),
                photo: None,
            },
        ];
        class.appreciations = vec![
            Appreciation {
                student: 0,
                student_id: 10,
                period: "Trimestre 1".into(),
                text: "Très bien".into(),
            },
            Appreciation {
                student: 1,
                student_id: 11,
                period: "Trimestre 1".into(),
                text: "Excellent".into(),
            },
        ];
        class.wheel_excluded_ids = vec![10, 11];
        class.plans[0].desk_positions = vec![
            DeskPosition {
                id: 1,
                student_id: 10,
                x: 0.1,
                y: 0.1,
            },
            DeskPosition {
                id: 2,
                student_id: 11,
                x: 0.4,
                y: 0.1,
            },
        ];
        let removed_photo = remove_student_records(&mut class, 0, true);
        assert_eq!(removed_photo.as_deref(), Some("/tmp/ada.png"));
        assert_eq!(class.students.len(), 1);
        assert_eq!(class.students[0].id, 11);
        assert_eq!(class.appreciations.len(), 1);
        assert_eq!(class.appreciations[0].student, 0);
        assert_eq!(class.appreciations[0].student_id, 11);
        assert_eq!(class.wheel_excluded_ids, vec![11]);
        assert_eq!(class.plans[0].desk_positions[0].student_id, 0);
        assert_eq!(class.plans[0].desk_positions[1].student_id, 11);
    }
}

fn main() -> eframe::Result<()> {
    let _instance_lock = match acquire_instance_lock() {
        Ok(Some(lock)) => lock,
        Ok(None) => return Ok(()),
        Err(error) => {
            eprintln!("Impossible de vérifier si Classe Facile est déjà ouvert : {error}");
            return Ok(());
        }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([850.0, 600.0])
            .with_title("Classe Facile"),
        ..Default::default()
    };
    eframe::run_native(
        "Classe Facile",
        options,
        Box::new(|_| Ok(Box::new(ClasseFacileApp::default()))),
    )
}
