use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};
mod server;

const INK: Color32 = Color32::from_rgb(30, 41, 59);
const MUTED: Color32 = Color32::from_rgb(100, 116, 139);
const BLUE: Color32 = Color32::from_rgb(59, 108, 245);
const PALE_BLUE: Color32 = Color32::from_rgb(235, 241, 255);
const GREEN: Color32 = Color32::from_rgb(24, 154, 112);
const BACKGROUND: Color32 = Color32::from_rgb(246, 248, 252);

#[derive(Serialize, Deserialize, Default, Clone)]
struct Data {
    classes: Vec<Classroom>,
    active_class: usize,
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
    quiz_folders: Vec<String>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Student {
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
    #[serde(default = "default_coefficient")]
    coefficient: f32,
}
fn default_coefficient() -> f32 {
    1.0
}
fn default_class_icon() -> String {
    "📘".into()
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
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct QuizSession {
    code: String,
    active: bool,
    results: Vec<QuizResult>,
    #[serde(default)]
    tokens: Vec<(String, String)>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct QuizResult {
    student: String,
    answers: Vec<usize>,
    score: usize,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Question {
    prompt: String,
    choices: Vec<String>,
    correct: usize,
}
impl Classroom {
    fn new(name: String) -> Self {
        Self {
            name,
            students: vec![],
            grades: vec![],
            seats: vec![None; 24],
            icon: "📘".into(),
            quizzes: vec![],
            quiz_folders: vec![],
        }
    }
}
struct InstanceLock {
    path: PathBuf,
}
impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
fn acquire_instance_lock() -> std::io::Result<Option<InstanceLock>> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let folder = home.join(".local/share/classe-facile");
    fs::create_dir_all(&folder)?;
    let path = folder.join("app.lock");
    for _ in 0..2 {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                use std::io::Write;
                writeln!(file, "{}", std::process::id())?;
                return Ok(Some(InstanceLock { path }));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let pid = fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok());
                let running = pid.is_some_and(|pid| {
                    fs::read(format!("/proc/{pid}/cmdline"))
                        .ok()
                        .is_some_and(|cmd| String::from_utf8_lossy(&cmd).contains("classe-facile"))
                });
                if running {
                    return Ok(None);
                }
                let _ = fs::remove_file(&path);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}
fn data_path() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".classe-facile.json")
}
fn load() -> Data {
    fs::read_to_string(data_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn save(data: &Data) {
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let path = data_path();
        let temp = path.with_extension("json.tmp");
        if fs::write(&temp, json).is_ok() {
            let _ = fs::rename(temp, path);
        }
    }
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
    if score >= 15.0 {
        Color32::from_rgb(220, 247, 235)
    } else if score >= 10.0 {
        Color32::from_rgb(255, 247, 214)
    } else {
        Color32::from_rgb(255, 231, 229)
    }
}
fn copy_student_photo(source: &str) -> Option<String> {
    let source = PathBuf::from(source);
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("img");
    let folder = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".local/share/classe-facile/photos");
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
}
#[derive(Default)]
struct StudentDraft {
    first: String,
    last: String,
    photo: Option<String>,
}
struct ClasseFacileApp {
    data: Data,
    server: Option<Arc<Mutex<Data>>>,
    server_address: Option<String>,
    server_error: Option<String>,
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
    grade_max: String,
    grade_coefficient: String,
    grade_scores: Vec<String>,
    grade_message: String,
    edit_grade: Option<usize>,
    edit_grade_scores: Vec<String>,
    edit_grade_coefficient: String,
    gradebook_compact: bool,
    new_class_name: String,
    class_icon: String,
    selected_quiz: Option<usize>,
    quiz_title: String,
    quiz_question: String,
    quiz_choices: [String; 4],
    quiz_correct: usize,
    quiz_draft_questions: Vec<Question>,
    quiz_answer: usize,
    quiz_selected_answer: Option<usize>,
    quiz_preview_answers: Vec<usize>,
    quiz_result: Option<(usize, usize)>,
    new_class_dialog: bool,
    notice: Option<String>,
    textures: Vec<(String, egui::TextureHandle)>,
}
impl Default for ClasseFacileApp {
    fn default() -> Self {
        Self {
            data: load(),
            server: None,
            server_address: None,
            server_error: None,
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
            grade_max: "20".into(),
            grade_coefficient: "1".into(),
            grade_scores: vec![],
            grade_message: String::new(),
            edit_grade: None,
            edit_grade_scores: vec![],
            edit_grade_coefficient: "1".into(),
            gradebook_compact: false,
            new_class_name: String::new(),
            class_icon: "📘".into(),
            selected_quiz: None,
            quiz_title: String::new(),
            quiz_question: String::new(),
            quiz_choices: Default::default(),
            quiz_correct: 0,
            quiz_draft_questions: vec![],
            quiz_answer: 0,
            quiz_selected_answer: None,
            quiz_preview_answers: vec![],
            quiz_result: None,
            new_class_dialog: false,
            notice: None,
            textures: vec![],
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
        let mut code = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| format!("{:06}", d.as_secs() % 1_000_000))
            .unwrap_or_else(|_| "123456".into());
        while self
            .data
            .classes
            .iter()
            .flat_map(|c| &c.quizzes)
            .flat_map(|q| &q.sessions)
            .any(|s| s.code == code && s.active)
        {
            code = format!(
                "{:06}",
                (code.parse::<u32>().unwrap_or(0) + 7919) % 1_000_000
            );
        }
        self.data.classes[class_index].quizzes[quiz_index]
            .sessions
            .push(QuizSession {
                code: code.clone(),
                active: true,
                results: vec![],
                tokens: vec![],
            });
        save(&self.data);
        let shared = Arc::new(Mutex::new(self.data.clone()));
        let session_code = code.clone();
        let worker_data = Arc::clone(&shared);
        thread::spawn(move || server::serve(listener, worker_data, class_index, quiz_index, code));
        self.server = Some(shared);
        self.server_address = Some(address.clone());
        self.quiz_session_code = session_code;
        Ok(self.server_address.clone().unwrap_or_default())
    }
    fn sync_from_server(&mut self) {
        if let Some(shared) = &self.server {
            let snapshot = shared.lock().ok().map(|data| data.clone());
            if let Some(data) = snapshot {
                self.data = data;
                save(&self.data);
            }
        }
    }
    fn sync_to_server(&mut self) {
        if let Some(shared) = &self.server {
            if let Ok(mut data) = shared.lock() {
                *data = self.data.clone();
                save(&data);
            }
        }
    }
    fn stop_quiz_session(&mut self, quiz_index: usize, code: &str) {
        if let Some(shared) = self.server.as_ref() {
            if let Ok(mut data) = shared.lock() {
                if let Some(session) = data
                    .classes
                    .get_mut(self.data.active_class)
                    .and_then(|c| c.quizzes.get_mut(quiz_index))
                    .and_then(|q| q.sessions.iter_mut().find(|s| s.code == code))
                {
                    session.active = false;
                }
                self.data = data.clone();
                save(&data);
            }
        } else {
            if let Some(session) = self
                .current_mut()
                .and_then(|c| c.quizzes.get_mut(quiz_index))
                .and_then(|q| q.sessions.iter_mut().find(|s| s.code == code))
            {
                session.active = false;
            }
            save(&self.data);
        }
        self.server = None;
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
            .flat_map(|s| s.results.iter())
            .cloned()
            .collect::<Vec<_>>();
        if results.is_empty() {
            self.toast("Aucun résultat à importer.");
            return;
        }
        let title = format!("QCM — {}", quiz.title);
        let max = quiz.questions.len() as f32;
        let scores = class
            .students
            .iter()
            .map(|student| {
                let name = format!("{} {}", student.first, student.last);
                results
                    .iter()
                    .find(|result| result.student.eq_ignore_ascii_case(&name))
                    .map(|result| result.score as f32)
            })
            .collect::<Vec<_>>();
        if let Some(class) = self.current_mut() {
            class.grades.push(Grade {
                title,
                date: String::new(),
                max,
                scores,
                coefficient: 1.0,
            });
        }
        save(&self.data);
        self.sync_to_server();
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
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(231, 235, 243)))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(egui::Margin::same(18))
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
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(24, 14))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(231, 235, 243))),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("✦  Classe Facile")
                            .size(21.0)
                            .strong()
                            .color(BLUE),
                    );
                    ui.label(
                        RichText::new("VERSION PROFESSEUR")
                            .size(9.0)
                            .strong()
                            .color(GREEN),
                    );
                    ui.add_space(18.0);
                    if self.current().is_some() {
                        ui.label(RichText::new("CLASSE").size(10.0).strong().color(MUTED));
                    }
                    if !self.data.classes.is_empty() {
                        let mut active = self.data.active_class;
                        egui::ComboBox::from_id_salt("select_class")
                            .selected_text(
                                self.data
                                    .classes
                                    .get(active)
                                    .map(|c| format!("{}  {}", c.icon, c.name))
                                    .unwrap_or_else(|| "Choisir une classe".into()),
                            )
                            .show_ui(ui, |ui| {
                                for (i, c) in self.data.classes.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut active,
                                        i,
                                        format!("{}  {}", c.icon, c.name),
                                    );
                                }
                            });
                        if active != self.data.active_class {
                            self.data.active_class = active;
                            self.selected_student = None;
                            self.page = Page::Accueil;
                            save(&self.data);
                        }
                        let mut icon = self
                            .current()
                            .map(|c| c.icon.clone())
                            .unwrap_or_else(|| "📘".into());
                        egui::ComboBox::from_id_salt("class_icon")
                            .selected_text(format!("Icône {icon}"))
                            .show_ui(ui, |ui| {
                                for option in
                                    ["📘", "🧪", "🎨", "🌍", "📐", "🧬", "🎵", "⭐", "⚽", "💻"]
                                {
                                    ui.selectable_value(&mut icon, option.into(), option);
                                }
                            });
                        if self.current().is_some_and(|c| c.icon != icon) {
                            if let Some(c) = self.current_mut() {
                                c.icon = icon;
                            }
                            save(&self.data);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("●  Données enregistrées sur cet ordinateur")
                                .size(12.0)
                                .color(GREEN),
                        );
                    });
                });
            });
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(218.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(14, 20))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(231, 235, 243))),
            )
            .show(ctx, |ui| {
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
                    (Page::Qcm, "☷", "QCM en ligne"),
                ] {
                    let selected = self.page == page;
                    let button = egui::Button::new(
                        RichText::new(format!("{icon}     {label}"))
                            .size(14.0)
                            .color(if selected { BLUE } else { INK }),
                    )
                    .fill(if selected {
                        PALE_BLUE
                    } else {
                        Color32::TRANSPARENT
                    })
                    .corner_radius(10)
                    .stroke(Stroke::NONE);
                    if ui.add_sized([ui.available_width(), 42.0], button).clicked() {
                        self.page = page;
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(12.0);
                if Self::primary(ui, "＋  Nouvelle classe") {
                    self.new_class_name.clear();
                    self.class_icon = "📘".into();
                    self.new_class_dialog = true;
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        RichText::new("Version 0.6.0 • conçue pour les enseignants")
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
        ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label("Prénom");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.draft.first).hint_text("Prénom"),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.label("Nom");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.draft.last)
                                .hint_text("Nom de famille"),
                        );
                    });
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let draft_photo = self.draft.photo.clone();
                    self.show_photo(ui, draft_photo.as_deref(), 80.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Photo de l’élève").strong().color(INK));
                        ui.label(
                            RichText::new("Les images sont stockées sur cet ordinateur.")
                                .size(12.0)
                                .color(MUTED),
                        );
                        if ui.button("📷  Choisir une photo…").clicked() {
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
                ui.horizontal(|ui| {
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
                            let photo = self.draft.photo.clone();
                            let edit_index = self.edit_student;
                            if let Some(c) = self.current_mut() {
                                if let Some(index) = edit_index.filter(|i| *i < c.students.len()) {
                                    c.students[index] = Student { first, last, photo };
                                } else {
                                    c.students.push(Student { first, last, photo });
                                    c.seats.resize(c.students.len().max(24), None);
                                }
                            }
                            save(&self.data);
                            self.sync_to_server();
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
                let deleted_name = self
                    .current()
                    .and_then(|c| c.students.get(id))
                    .map(|s| format!("{} {}", s.first, s.last))
                    .unwrap_or_default();
                if let Some(c) = self.current_mut() {
                    if id < c.students.len() {
                        c.students.remove(id);
                        for grade in &mut c.grades {
                            if id < grade.scores.len() {
                                grade.scores.remove(id);
                            }
                        }
                        for quiz in &mut c.quizzes {
                            for session in &mut quiz.sessions {
                                session.results.retain(|r| r.student != deleted_name);
                                session.tokens.retain(|(name, _)| name != &deleted_name);
                            }
                        }
                        for seat in &mut c.seats {
                            if let Some(s) = seat {
                                if *s == id {
                                    *seat = None
                                } else if *s > id {
                                    *s -= 1;
                                }
                            }
                        }
                    }
                }
                save(&self.data);
                self.sync_to_server();
                self.delete_student_confirmed = false;
                self.toast("Fiche élève supprimée, notes conservées pour les autres élèves.");
            }
        }
    }
    fn grades_page(&mut self, ui: &mut egui::Ui) {
        let (class_name, grades, students) = self
            .current()
            .map(|c| {
                (
                    c.name.clone(),
                    c.grades
                        .iter()
                        .map(|g| {
                            (
                                g.title.clone(),
                                g.date.clone(),
                                g.max,
                                g.scores.clone(),
                                g.coefficient,
                            )
                        })
                        .collect::<Vec<_>>(),
                    c.students
                        .iter()
                        .map(|s| (s.first.clone(), s.last.clone(), s.photo.clone()))
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "Carnet de notes",
            &format!("Évaluations et résultats • {class_name}"),
        );
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Affichage").strong().color(MUTED));
            ui.selectable_value(&mut self.gradebook_compact, false, "▥ Tableau visuel");
            ui.selectable_value(&mut self.gradebook_compact, true, "☷ Vue par évaluation");
        });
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
                        for (i, (first, last, _photo)) in students.iter().enumerate() {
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
                        let scores = self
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
                        if let Some(c) = self.current_mut() {
                            c.grades.push(Grade {
                                title,
                                date,
                                max,
                                scores,
                                coefficient,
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
        if !grades.is_empty() && !students.is_empty() {
            let weighted = students
                .iter()
                .enumerate()
                .map(|(student, _)| {
                    let (sum, total) =
                        grades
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
                        students[student].0.clone(),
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
        if grades.is_empty() {
            Self::card(ui, |ui| {
                ui.label(RichText::new("Aucune évaluation pour le moment.").color(MUTED));
            });
        }
        if !self.gradebook_compact && !grades.is_empty() && !students.is_empty() {
            ui.label(RichText::new("Chaque colonne représente une évaluation. Cliquez sur ✎ pour modifier les notes.").size(12.0).color(MUTED));
            ui.add_space(8.0);
            let mut requested_edit = None;
            Self::card(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("gradebook_matrix")
                    .show(ui, |ui| {
                        egui::Grid::new("gradebook_visual_matrix")
                            .striped(true)
                            .min_col_width(116.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("ÉLÈVES").size(11.0).strong().color(MUTED));
                                for (grade_index, (title, date, max, _, coefficient)) in
                                    grades.iter().enumerate()
                                {
                                    ui.vertical_centered(|ui| {
                                        ui.label(RichText::new(title).strong().color(INK));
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
                                        if ui
                                            .small_button("✎")
                                            .on_hover_text("Modifier cette évaluation")
                                            .clicked()
                                        {
                                            requested_edit = Some(grade_index);
                                        }
                                    });
                                }
                                ui.label(RichText::new("MOYENNE").strong().color(BLUE));
                                ui.end_row();
                                for (student_index, (first, last, photo)) in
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
                                    for (grade_index, (_, _, max, scores, coefficient)) in
                                        grades.iter().enumerate()
                                    {
                                        let value = if self.edit_grade == Some(grade_index) {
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
                                        let fill = value
                                            .map(|n| {
                                                score_color(if *max > 0.0 {
                                                    n / *max * 20.0
                                                } else {
                                                    n
                                                })
                                            })
                                            .unwrap_or(Color32::from_rgb(246, 248, 252));
                                        egui::Frame::new()
                                            .fill(fill)
                                            .corner_radius(8)
                                            .inner_margin(egui::Margin::symmetric(5, 4))
                                            .show(ui, |ui| {
                                                if self.edit_grade == Some(grade_index) {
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
                                for (_, _, max, scores, _) in &grades {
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
            if let Some(index) = requested_edit {
                self.edit_grade = Some(index);
                self.edit_grade_coefficient = grades[index].4.to_string();
                self.edit_grade_scores = students
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        grades[index]
                            .3
                            .get(i)
                            .copied()
                            .flatten()
                            .map(|n| n.to_string())
                            .unwrap_or_default()
                    })
                    .collect();
            }
            if let Some(index) = self.edit_grade {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Coefficient :");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.edit_grade_coefficient)
                            .desired_width(70.0),
                    );
                    if ui.button("Enregistrer les modifications").clicked() {
                        let coefficient = self
                            .edit_grade_coefficient
                            .replace(',', ".")
                            .parse::<f32>()
                            .unwrap_or(0.0);
                        let scores = self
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
                        let max = grades.get(index).map(|grade| grade.2).unwrap_or(20.0);
                        let scores_valid = self.edit_grade_scores.iter().all(|s| s.trim().is_empty() || s.replace(',', ".").parse::<f32>().is_ok_and(|n| n >= 0.0 && n <= max));
                        if coefficient > 0.0 && scores_valid {
                            if let Some(class) = self.current_mut() {
                                if let Some(grade) = class.grades.get_mut(index) {
                                    grade.coefficient = coefficient;
                                    grade.scores = scores;
                                }
                            }
                            save(&self.data);
                            self.sync_to_server();
                            self.edit_grade = None;
                            self.toast("Notes enregistrées.");
                        } else {
                            self.toast("Vérifiez le coefficient (> 0) et les notes (dans l’intervalle autorisé).");
                        }
                    }
                    if ui.button("Annuler").clicked() {
                        self.edit_grade = None;
                    }
                });
            }
        }
        if self.gradebook_compact {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (title, date, max, scores, coefficient) in grades.iter().rev() {
                    Self::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(title).size(17.0).strong().color(INK));
                                ui.label(
                                    RichText::new(format!(
                                        "{}  •  Sur {max}  •  Coef. {coefficient}",
                                        if date.is_empty() { "Sans date" } else { date }
                                    ))
                                    .size(12.0)
                                    .color(MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let graded = scores.iter().filter(|s| s.is_some()).count();
                                    ui.label(
                                        RichText::new(format!("{graded}/{} notés", students.len()))
                                            .color(BLUE),
                                    );
                                },
                            );
                        });
                        ui.add_space(8.0);
                        egui::Grid::new(format!("grade_{title}_{date}"))
                            .striped(true)
                            .show(ui, |ui| {
                                for (i, (first, last, _photo)) in students.iter().enumerate() {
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
            ui.label(
                RichText::new(if active {
                    "● Le serveur élève est actif"
                } else {
                    "○ Aucune session en cours"
                })
                .strong()
                .color(if active { GREEN } else { MUTED }),
            );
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
                for i in 0..4 {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.quiz_correct, i, "");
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
                        let correct = self.quiz_correct;
                        if !prompt.is_empty() && choices.iter().all(|c| !c.is_empty()) {
                            self.quiz_draft_questions.push(Question {
                                prompt,
                                choices,
                                correct,
                            });
                            self.quiz_question.clear();
                            self.quiz_choices = Default::default();
                            self.quiz_correct = 0;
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
                            let questions = self.quiz_draft_questions.clone();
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
        ui.add_space(14.0);
        let folder_filter = self.selected_quiz_folder.clone();
        let mut preview_quiz = None;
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
                                let target=if folder_selection=="Sans dossier"{None}else{Some(folder_selection.clone())};
                                if let Some(class)=self.current_mut(){if let Some(item)=class.quizzes.get_mut(i){item.folder=target;}}
                                save(&self.data);self.toast(format!("QCM déplacé dans « {folder_selection} »."));
                            }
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
                        if let Some(address) = &self.server_address {
                            ui.label(
                                RichText::new(format!(
                                    "Adresse élève : {address}  •  Code : {}",
                                    self.quiz_session_code
                                ))
                                .strong()
                                .color(GREEN),
                            );
                        }
                        if let Some(error) = &self.server_error {
                            ui.label(RichText::new(error).color(Color32::from_rgb(190, 67, 67)));
                        }
                        if let Some(session)=quiz.sessions.iter().rev().find(|s|s.code==self.quiz_session_code) {
                            ui.label(RichText::new(format!("Résultats reçus : {} / {}",session.results.len(),quiz_students)).strong().color(BLUE));
                            ui.horizontal_wrapped(|ui|{for result in &session.results{ui.label(format!("{} : {}/{}",result.student,result.score,quiz.questions.len()));}});
                            if !session.results.is_empty() && ui.button("Importer les notes au carnet").clicked(){self.import_quiz_results(i);}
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
                                ui.radio_value(&mut self.quiz_selected_answer, Some(choice), text);
                            }
                            if ui
                                .add_enabled(
                                    self.quiz_selected_answer.is_some(),
                                    egui::Button::new("Valider la réponse  →")
                                        .fill(BLUE)
                                        .corner_radius(9),
                                )
                                .clicked()
                            {
                                self.quiz_preview_answers
                                    .push(self.quiz_selected_answer.unwrap_or(usize::MAX));
                                self.quiz_answer += 1;
                                if self.quiz_answer >= quiz.questions.len() {
                                    let score = quiz
                                        .questions
                                        .iter()
                                        .enumerate()
                                        .filter(|(n, q)| {
                                            self.quiz_preview_answers.get(*n) == Some(&q.correct)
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
                RichText::new("À propos de cette première version")
                    .strong()
                    .color(INK),
            );
            ui.label(RichText::new("Les QCM peuvent être créés et testés dans l’application. L’envoi sur les ordinateurs des élèves et la correction collective en réseau viendront dans une prochaine étape.").size(12.0).color(MUTED));
        });
    }
    fn seating_page(&mut self, ui: &mut egui::Ui) {
        let (name, seats, students) = self
            .current()
            .map(|c| {
                (
                    c.name.clone(),
                    c.seats.clone(),
                    c.students
                        .iter()
                        .map(|s| format!("{} {}", s.first, s.last))
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "Plan de classe",
            &format!("Glissez un élève ou sa carte jusqu’à la place souhaitée • {name}"),
        );
        ui.add_space(14.0);
        ui.columns(2, |cols| {
            Self::card(&mut cols[0], |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("TABLEAU").size(12.0).strong().color(MUTED));
                    ui.add_space(16.0);
                    ui.add_sized(
                        [ui.available_width().min(480.0), 8.0],
                        egui::Label::new(
                            RichText::new(" ").background_color(Color32::from_rgb(205, 216, 236)),
                        ),
                    );
                    ui.add_space(18.0);
                    for row in 0..4 {
                        ui.horizontal(|ui| {
                            for col in 0..6 {
                                let pos = row * 6 + col;
                                let occupant = seats
                                    .get(pos)
                                    .and_then(|s| *s)
                                    .and_then(|s| students.get(s))
                                    .cloned();
                                let label = occupant.clone().unwrap_or_else(|| "＋\nLibre".into());
                                let fill = if occupant.is_some() {
                                    PALE_BLUE
                                } else {
                                    Color32::from_rgb(248, 250, 253)
                                };
                                let color = if occupant.is_some() { BLUE } else { MUTED };
                                let (response, dropped) = ui.dnd_drop_zone::<usize, _>(
                                    egui::Frame::new()
                                        .fill(fill)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if occupant.is_some() {
                                                Color32::from_rgb(204, 218, 255)
                                            } else {
                                                Color32::from_rgb(231, 235, 243)
                                            },
                                        ))
                                        .corner_radius(10),
                                    |ui| {
                                        ui.set_min_size(Vec2::new(
                                            (ui.available_width() / 6.0 - 4.0).max(54.0),
                                            63.0,
                                        ));
                                        ui.centered_and_justified(|ui| {
                                            ui.label(RichText::new(&label).size(11.0).color(color));
                                        });
                                    },
                                );
                                if let Some(student) = dropped {
                                    self.notice = Some(format!("drop:{}:{pos}", *student));
                                }
                                if response.response.clicked() {
                                    if let Some(student) =
                                        self.selected_student.filter(|i| *i < students.len())
                                    {
                                        self.notice = Some(format!("drop:{student}:{pos}"));
                                    }
                                }
                            }
                        });
                        ui.add_space(7.0);
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("24 places • Vue depuis le fond de la salle")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
            });
            Self::card(&mut cols[1], |ui| {
                ui.label(
                    RichText::new("Placer un élève")
                        .size(17.0)
                        .strong()
                        .color(INK),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Choisissez d’abord un élève, puis cliquez sur une place.")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(12.0);
                if students.is_empty() {
                    ui.label("Ajoutez des élèves pour les placer ici.");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(420.0)
                        .show(ui, |ui| {
                            for (i, s) in students.iter().enumerate() {
                                let placed =
                                    seats.iter().position(|p| *p == Some(i)).map(|p| p + 1);
                                let text = if let Some(n) = placed {
                                    format!("✓  {s}  ·  place {n}")
                                } else {
                                    format!("＋  {s}")
                                };
                                let drag =
                                    ui.dnd_drag_source(
                                        egui::Id::new(format!("student_drag_{i}")),
                                        i,
                                        |ui| {
                                            ui.add_sized(
                                                [ui.available_width(), 38.0],
                                                egui::Button::new(RichText::new(text).color(
                                                    if placed.is_some() { GREEN } else { INK },
                                                ))
                                                .fill(if placed.is_some() {
                                                    Color32::from_rgb(235, 250, 245)
                                                } else {
                                                    Color32::WHITE
                                                })
                                                .corner_radius(9),
                                            );
                                        },
                                    );
                                if drag.response.clicked() {
                                    self.selected_student = Some(i);
                                }
                            }
                        });
                    if let Some(i) = self.selected_student.filter(|i| *i < students.len()) {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("Sélectionné : {}", students[i]))
                                .strong()
                                .color(BLUE),
                        );
                        ui.label(
                            RichText::new("Cliquez sur la place souhaitée pour l’installer.")
                                .size(12.0)
                                .color(MUTED),
                        );
                    }
                }
            });
        });
        if let Some(msg) = self.notice.clone() {
            if let Some(v) = msg.strip_prefix("drop:") {
                let mut parts = v.split(':');
                if let (Some(student), Some(seat)) = (
                    parts.next().and_then(|n| n.parse::<usize>().ok()),
                    parts.next().and_then(|n| n.parse::<usize>().ok()),
                ) {
                    if student < students.len() && seat < 24 {
                        if let Some(c) = self.current_mut() {
                            c.seats.resize(24, None);
                            let occupant = c.seats[seat];
                            for p in &mut c.seats {
                                if *p == Some(student) {
                                    *p = None;
                                }
                            }
                            c.seats[seat] = Some(student);
                            if let Some(occupant) = occupant.filter(|old| *old != student) {
                                if let Some(slot) = c.seats.iter_mut().find(|s| s.is_none()) {
                                    *slot = Some(occupant);
                                }
                            }
                        }
                        save(&self.data);
                        self.selected_student = None;
                        self.notice = None;
                    }
                }
            }
        }
    }
}
impl eframe::App for ClasseFacileApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_from_server();
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.window_fill = Color32::WHITE;
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.0));
        ctx.set_style(style);
        self.top_bar(ctx);
        self.sidebar(ctx);
        if self.new_class_dialog {
            egui::Window::new("Créer une classe")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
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
                    .fill(BACKGROUND)
                    .inner_margin(egui::Margin::same(28)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    Page::Accueil => self.home(ui),
                    Page::Eleves => self.students_page(ui),
                    Page::Notes => self.grades_page(ui),
                    Page::Plan => self.seating_page(ui),
                    Page::Qcm => self.quiz_page(ui),
                });
            });
        if let Some(message) = self.notice.clone() {
            if !message.starts_with("seat:") && !message.starts_with("student:") {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-24.0, -20.0])
                    .show(ctx, |ui| {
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
