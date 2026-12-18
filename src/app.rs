use crate::icons::{self, Icon};
use crate::model::*;
use crate::stats::*;
use crate::storage::*;
use crate::theme::{self, GREEN, INK};
use crate::{server, voice, wheel};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, RichText, Stroke, Vec2};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
};

mod backups_ui;
mod bank;
mod gradebook;
mod grades;
mod home;
mod layout;
mod library;
mod meeting;
mod national;
mod portal_ui;
mod pronote_ui;
mod quiz;
mod quiz_media;
mod roulette;
mod rubrics;
mod seating;
mod settings;
mod students;
mod timer;
mod transfer;
mod widgets;
use widgets::toggle;

pub(crate) fn discover_lan_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .ok()
        .and_then(|socket| {
            socket.connect("192.0.2.1:80").ok()?;
            socket.local_addr().ok().map(|addr| addr.ip().to_string())
        })
        .unwrap_or_else(|| "127.0.0.1".into())
}
pub(crate) fn draw_qr(ctx: &egui::Context, text: &str) -> Option<egui::TextureHandle> {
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
/// Filtre du tableau des livres du rallye.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuizFilter {
    All,
    Open,
    Draft,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Page {
    Accueil,
    Eleves,
    Notes,
    Plan,
    Qcm,
    Roulette,
    Bibliotheque,
    Banque,
    Minuteur,
    Evaluations,
    Reunion,
}
#[derive(Default)]
pub(crate) struct StudentDraft {
    first: String,
    last: String,
    photo: Option<String>,
    spoken: String,
    comment: String,
    lsu: Vec<LsuFile>,
    bulletins: Vec<crate::bulletin::Bulletin>,
}
pub(crate) struct ClasseFacileApp {
    data: Data,
    server: Option<Arc<Mutex<ServerState>>>,
    server_results: Option<mpsc::Receiver<QuizResult>>,
    server_address: Option<String>,
    server_error: Option<String>,
    session_started: Option<std::time::Instant>,
    lan_ip: String,
    edit_student: Option<usize>,
    student_form_edit: bool,
    /// Période choisie pour le prochain LSU joint.
    student_delete_pending: Option<usize>,
    delete_student_confirmed: bool,
    delete_quiz: Option<usize>,
    quiz_session_code: String,
    selected_quiz_folder: String,
    new_quiz_folder: String,
    show_new_quiz_folder: bool,
    renaming_quiz_folder: bool,
    page: Page,
    /// Page affichée et début de son apparition (fondu).
    shown_page: Page,
    page_since: std::time::Instant,
    student_search: String,
    selected_student: Option<usize>,
    draft: StudentDraft,
    new_grade: bool,
    grade_title: String,
    grade_date: String,
    grade_period: String,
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
    transfer: transfer::Transfer,
    backups: backups_ui::Backups,
    pronote_grade: Option<usize>,
    pronote_on_20: bool,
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
    quiz_question_timer: String,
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
    seating_drag: Option<seating::SeatDrag>,
    seating_mode: seating::SeatMode,
    /// Élève choisi d'un clic, à poser d'un second clic sur un bureau.
    seating_pick: Option<u64>,
    library_tab: library::LibraryTab,
    library_search: String,
    /// Livre dont la fiche est ouverte.
    library_book: Option<u64>,
    /// Étiquette (classe) dont on affiche les livres.
    library_filter: library::TagFilter,
    library_group: bool,
    /// Mode sélection : les livres cochés, pour leur poser une étiquette.
    library_selection: Option<Vec<u64>>,
    library_bulk_tag: String,
    /// Étiquette en cours de renommage : (ancien nom, nouveau nom).
    tag_rename: Option<(String, String)>,
    /// « Créer un second jeu » en cours : noms des deux jeux.
    set_split: Option<(String, String)>,
    book_draft: Option<library::BookDraft>,
    lend_class: usize,
    lend_student: Option<u64>,
    /// Livre pour lequel la classe du prêt a été choisie d'après ses étiquettes.
    lend_for: Option<u64>,
    /// Écran Banque : onglet, sélection, élève ouvert…
    bank_ui: bank::BankUi,
    /// Musique de l'onglet Banque.
    music: crate::music::Music,
    /// Minuteur de séance (continue de tourner sur les autres pages).
    timer: timer::Timer,
    /// Évaluation par grille ouverte : (évaluation, élève).
    rubric_eval: Option<(usize, u64)>,
    /// Réunion parents : élève affiché, trimestres tracés, moyenne de classe,
    /// commentaire privé montré, correction des moyennes en cours.
    meeting_student: Option<u64>,
    meeting_shown: [bool; 3],
    meeting_class: bool,
    meeting_comment: bool,
    bulletin_draft: Option<meeting::BulletinDraft>,
    /// Case du carnet en cours de saisie.
    sheet_edit: Option<gradebook::CellEdit>,
    sheet_sort: gradebook::SheetSort,
    /// Onglet en cours de création (None) ou de renommage (Some(ancien nom)).
    tab_draft: Option<(Option<String>, String)>,
    rubric_editor: Option<rubrics::RubricEditor>,
    show_rubrics: bool,
    /// Grille choisie pour la nouvelle évaluation (None : saisie des notes).
    grade_rubric: Option<usize>,
    /// Salle en colonnes : (colonnes de tables doubles, rangs).
    seating_grid: (u8, u8),
    /// Champ « Nom de ce plan » : (plan concerné, texte en cours de saisie).
    seating_rename: Option<(usize, String)>,
    plan_name: String,
    settings_open: bool,
    student_erase_confirmed: bool,
    notice: Option<String>,
    /// Moment où la notification courante est apparue.
    notice_at: std::time::Instant,
    storage_alert: Option<String>,
    portal: Option<crate::portal::PortalHandle>,
    portal_results: Option<mpsc::Receiver<crate::portal::PortalSubmission>>,
    portal_error: Option<String>,
    portal_qr: Option<egui::TextureHandle>,
    portal_last_sync: Option<std::time::Instant>,
    portal_codes_open: bool,
    portal_qr_open: bool,
    quiz_search: String,
    quiz_filter: QuizFilter,
    quiz_expanded: Option<u64>,
    /// QCM en cours de renommage : (identifiant, nouveau titre).
    quiz_renaming: Option<(u64, String)>,
    /// Réunion parents : retraits de la banque montrés.
    meeting_bank_losses: Option<u64>,
    national: national::NationalUi,
    textures: Vec<(String, egui::TextureHandle)>,
    wheel_spin: Option<(std::time::Instant, f32, f32, u64)>,
    wheel_winner_id: Option<u64>,
    wheel_angle: f32,
    wheel_elapsed_ids: Vec<u64>,
    voice: voice::Voice,
    recording: Option<quiz_media::ActiveRecording>,
}
impl Default for ClasseFacileApp {
    fn default() -> Self {
        let encryption_enabled = secure_store_exists();
        let mut app = Self {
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
            shown_page: Page::Accueil,
            page_since: std::time::Instant::now(),
            student_search: String::new(),
            selected_student: None,
            draft: StudentDraft::default(),
            new_grade: false,
            grade_title: String::new(),
            grade_date: String::new(),
            grade_period: "Trimestre 1".into(),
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
            transfer: Default::default(),
            backups: Default::default(),
            pronote_grade: None,
            pronote_on_20: false,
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
            quiz_question_timer: "0".into(),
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
            seating_drag: None,
            seating_mode: seating::SeatMode::Students,
            seating_pick: None,
            library_tab: Default::default(),
            library_search: String::new(),
            library_book: None,
            library_filter: Default::default(),
            library_group: true,
            library_selection: None,
            library_bulk_tag: String::new(),
            tag_rename: None,
            set_split: None,
            book_draft: None,
            lend_class: usize::MAX,
            lend_student: None,
            lend_for: None,
            bank_ui: Default::default(),
            music: Default::default(),
            timer: Default::default(),
            rubric_eval: None,
            meeting_student: None,
            meeting_shown: [true; 3],
            meeting_class: true,
            meeting_comment: false,
            bulletin_draft: None,
            sheet_edit: None,
            sheet_sort: Default::default(),
            tab_draft: None,
            rubric_editor: None,
            show_rubrics: false,
            grade_rubric: None,
            seating_grid: (3, 5),
            seating_rename: None,
            plan_name: String::new(),
            settings_open: false,
            student_erase_confirmed: false,
            notice: None,
            notice_at: std::time::Instant::now(),
            storage_alert: None,
            portal: None,
            portal_results: None,
            portal_error: None,
            portal_qr: None,
            portal_last_sync: None,
            portal_codes_open: false,
            portal_qr_open: false,
            quiz_search: String::new(),
            quiz_filter: QuizFilter::All,
            quiz_expanded: None,
            quiz_renaming: None,
            meeting_bank_losses: None,
            national: Default::default(),
            textures: vec![],
            wheel_spin: None,
            wheel_winner_id: None,
            wheel_angle: 0.0,
            wheel_elapsed_ids: vec![],
            voice: voice::Voice::start(),
            recording: None,
        };
        // Le thème choisi est gardé d'une séance à l'autre.
        app.dark_theme = app.data.dark_theme;
        theme::set_accent(app.data.accent);
        theme::set_reduce_motion(app.data.reduce_motion);
        if app.data.portal_enabled {
            app.start_portal();
        }
        if app.data.voice_enabled {
            app.voice
                .say(&voice::welcome_with_pause(&app.data.welcome_text));
        }
        app
    }
}
impl ClasseFacileApp {
    pub(crate) fn launch_quiz_server(&mut self, quiz_index: usize) -> Result<String, String> {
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
    pub(crate) fn sync_from_server(&mut self) {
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

    pub(crate) fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(self.data.clone());
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }
    pub(crate) fn undo(&mut self) {
        if let Some(mut previous) = self.undo_stack.pop() {
            let period = self.portal_period();
            carry_portal_attempts(&self.data, &mut previous, &period);
            self.redo_stack.push(self.data.clone());
            self.data = previous;
            save(&self.data);
            self.toast("Modification annulée.");
        }
    }
    pub(crate) fn redo(&mut self) {
        if let Some(mut next) = self.redo_stack.pop() {
            let period = self.portal_period();
            carry_portal_attempts(&self.data, &mut next, &period);
            self.undo_stack.push(self.data.clone());
            self.data = next;
            save(&self.data);
            self.toast("Modification rétablie.");
        }
    }
    pub(crate) fn erase_student_personal_data(&mut self, index: usize) {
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
    pub(crate) fn save_encrypted(&mut self) {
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
    pub(crate) fn stop_quiz_session(&mut self, quiz_index: usize, code: &str) {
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
    pub(crate) fn import_quiz_results(&mut self, quiz_index: usize) {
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
            let mut grade = Grade {
                title,
                max,
                coefficient: 1.0,
                period,
                ..Grade::default()
            };
            grade.set_scores(&class.students, &scores);
            class.grades.push(grade);
        }
        save(&self.data);
        self.toast("Résultats importés dans le carnet de notes.");
    }
    pub(crate) fn current(&self) -> Option<&Classroom> {
        self.data.classes.get(self.data.active_class)
    }
    pub(crate) fn current_mut(&mut self) -> Option<&mut Classroom> {
        self.data.classes.get_mut(self.data.active_class)
    }
    pub(crate) fn toast(&mut self, message: impl Into<String>) {
        self.notice = Some(message.into());
        self.notice_at = std::time::Instant::now();
    }
    pub(crate) fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new(title)
                .size(28.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.add_space(2.0);
        ui.label(RichText::new(sub).size(14.0).color(theme::muted(dark)));
    }
    /// Carte blanche portée par une ombre douce, sans bordure (thème clair).
    pub(crate) fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let dark = ui.visuals().dark_mode;
        egui::Frame::new()
            .fill(theme::card_fill(dark))
            .stroke(if dark {
                Stroke::new(1.0, theme::border(true).gamma_multiply(0.6))
            } else {
                Stroke::NONE
            })
            .shadow(theme::card_shadow(dark))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(20))
            .show(ui, add)
            .inner
    }
    /// Bouton d’action principale à largeur naturelle (barres d’outils, bandeaux).
    pub(crate) fn accent_button(ui: &mut egui::Ui, text: &str) -> bool {
        widgets::filled_button(ui, text, None, 34.0).clicked()
    }
    pub(crate) fn primary(ui: &mut egui::Ui, text: &str) -> bool {
        let width = ui.available_width().min(260.0);
        widgets::filled_button(ui, text, Some(width), 40.0).clicked()
    }
    pub(crate) fn photo_bytes(&mut self, path: &str) -> Option<Vec<u8>> {
        if self.textures.iter().any(|(p, _)| p == path) {
            return None;
        }
        fs::read(path).ok()
    }
    /// Élève sans photo : silhouette dessinée dans un carré arrondi de la même
    /// taille qu'une photo, bien centrée et sans déborder.
    pub(crate) fn photo_placeholder(ui: &mut egui::Ui, size: f32) {
        let dark = ui.visuals().dark_mode;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let wash = if dark {
            Color32::from_rgb(30, 59, 55)
        } else {
            theme::selected_fill(ui.visuals().dark_mode)
        };
        let ink = theme::accent(dark).gamma_multiply(0.75);
        painter.rect_filled(rect, CornerRadius::same(12), wash);
        let c = rect.center();
        painter.circle_filled(Pos2::new(c.x, c.y - size * 0.10), size * 0.17, ink);
        // Épaules : un disque dont seul le haut dépasse du bas du carré.
        painter.circle_filled(Pos2::new(c.x, c.y + size * 0.50), size * 0.33, ink);
    }

    pub(crate) fn show_photo(&mut self, ui: &mut egui::Ui, path: Option<&str>, size: f32) {
        let Some(path) = path else {
            Self::photo_placeholder(ui, size);
            return;
        };
        let texture = match self.textures.iter().find(|(p, _)| p == path) {
            Some((_, texture)) => Some(texture.clone()),
            None => self
                .photo_bytes(path)
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|image| {
                    let image = image.thumbnail(500, 500).to_rgba8();
                    let size_px = [image.width() as usize, image.height() as usize];
                    let color = egui::ColorImage::from_rgba_unmultiplied(size_px, image.as_raw());
                    let texture = ui
                        .ctx()
                        .load_texture(path.to_owned(), color, Default::default());
                    self.textures.push((path.to_owned(), texture.clone()));
                    texture
                }),
        };
        let Some(texture) = texture else {
            Self::photo_placeholder(ui, size);
            return;
        };
        // Recadrage carré au centre : une photo en portrait ou en paysage occupe
        // exactement la même place qu'une autre.
        let [w, h] = texture.size().map(|v| v.max(1) as f32);
        let uv = if w > h {
            let margin = (1.0 - h / w) / 2.0;
            egui::Rect::from_min_max(Pos2::new(margin, 0.0), Pos2::new(1.0 - margin, 1.0))
        } else {
            let margin = (1.0 - w / h) / 2.0;
            egui::Rect::from_min_max(Pos2::new(0.0, margin), Pos2::new(1.0, 1.0 - margin))
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        egui::Image::new(&texture)
            .uv(uv)
            .corner_radius(CornerRadius::same(12))
            .paint_at(ui, rect);
    }
}
