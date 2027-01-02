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

mod backdrop;
mod backups_ui;
mod bank;
mod classes;
mod diagnostic;
mod fluency;
mod gradebook;
mod grades;
mod home;
mod layout;
mod library;
mod meeting;
mod national;
mod navbar;
mod podium;
mod portal_ui;
mod pronote_ui;
mod quiz;
mod quiz_media;
mod roster_ui;
mod roulette;
mod rubrics;
mod seating;
mod settings;
mod students;
mod term;
mod textures;
mod timer;
#[cfg(target_os = "linux")]
mod titlebar;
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
    Fluence,
    Diagnostic,
    Reunion,
    Podium,
}
impl Page {
    /// Page du module Français : absente quand il est éteint.
    pub(crate) fn is_french(self) -> bool {
        matches!(
            self,
            Page::Bibliotheque | Page::Evaluations | Page::Fluence | Page::Diagnostic
        )
    }
}
pub(crate) struct ClasseFacileApp {
    data: Data,
    server: Option<Arc<Mutex<ServerState>>>,
    server_results: Option<mpsc::Receiver<QuizResult>>,
    server_address: Option<String>,
    server_error: Option<String>,
    session_started: Option<std::time::Instant>,
    lan_ip: String,
    students: students::Students,
    quiz_session_code: String,
    page: Page,
    nav: navbar::Nav,
    /// Page affichée et début de son apparition (fondu).
    shown_page: Page,
    page_since: std::time::Instant,
    grades: grades::Grades,
    selected_period: String,
    dark_theme: bool,
    undo_stack: Vec<Data>,
    redo_stack: Vec<Data>,
    encryption_enabled: bool,
    password_first: String,
    password_disable_confirm: String,
    password_confirm: String,
    secure_message: String,
    /// Élève (identifiant) dont l'effacement attend confirmation.
    erase_student_pending: Option<u64>,
    transfer: transfer::Transfer,
    backups: backups_ui::Backups,
    roster: roster_ui::RosterUi,
    pronote_grade: Option<usize>,
    pronote_on_20: bool,
    gradebook_compact: bool,
    classes: classes::Classes,
    qr_texture: Option<egui::TextureHandle>,
    seating: seating::Seating,
    /// Écran Bibliothèque : onglet, recherche, fiche ouverte, prêt en cours…
    shelf: library::Shelf,
    /// Écran Banque : onglet, sélection, élève ouvert…
    bank_ui: bank::BankUi,
    meeting: meeting::Meeting,
    term: term::TermView,
    podium: podium::PodiumUi,
    /// Musique de l'onglet Banque.
    music: crate::music::Music,
    /// Minuteur de séance (continue de tourner sur les autres pages).
    timer: timer::Timer,
    /// Évaluation par grille ouverte : (évaluation, élève).
    rubric_eval: Option<(usize, u64)>,
    /// Réunion parents : élève affiché, trimestres tracés, moyenne de classe,
    /// commentaire privé montré, correction des moyennes en cours.
    /// Tableau du carnet : case en saisie, tri, onglet en cours de nommage.
    sheet: gradebook::Sheet,
    rubric_editor: Option<rubrics::RubricEditor>,
    show_rubrics: bool,
    settings_open: bool,
    student_erase_confirmed: bool,
    notice: Option<String>,
    /// Moment où la notification courante est apparue.
    notice_at: std::time::Instant,
    storage_alert: Option<String>,
    portal: Option<crate::portal::PortalHandle>,
    portal_results: Option<mpsc::Receiver<crate::portal::PortalEvent>>,
    portal_error: Option<String>,
    portal_qr: Option<egui::TextureHandle>,
    portal_last_sync: Option<std::time::Instant>,
    portal_codes_open: bool,
    portal_qr_open: bool,
    /// Écran « QCM & rallye » : formulaire, aperçu, filtres, dossiers.
    rallye: quiz::Rallye,
    /// Réunion parents : retraits de la banque montrés.
    national: national::NationalUi,
    fluency: fluency::FluencyUi,
    diagnostic: diagnostic::DiagnosticUi,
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
            students: students::Students::default(),
            quiz_session_code: String::new(),
            page: Page::Accueil,
            nav: Default::default(),
            shown_page: Page::Accueil,
            page_since: std::time::Instant::now(),
            grades: Default::default(),
            selected_period: gradebook::ALL_TABS.into(),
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
            roster: Default::default(),
            pronote_grade: None,
            pronote_on_20: false,
            gradebook_compact: false,
            classes: Default::default(),
            qr_texture: None,
            seating: Default::default(),
            shelf: Default::default(),
            bank_ui: Default::default(),
            meeting: Default::default(),
            term: Default::default(),
            podium: Default::default(),
            music: Default::default(),
            timer: Default::default(),
            rubric_eval: None,
            sheet: Default::default(),
            rubric_editor: None,
            show_rubrics: false,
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
            rallye: Default::default(),
            national: Default::default(),
            fluency: Default::default(),
            diagnostic: Default::default(),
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
        app.selected_period = gradebook::opening_period(app.current(), &crate::library::today());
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
/// Des réglages, pas des actions : « Annuler » n'y touche pas.
fn keep_settings(from: &Data, to: &mut Data) {
    to.french = from.french;
    to.roster_folder = from.roster_folder.clone();
    to.directory = from.directory.clone();
    to.teacher = from.teacher.clone();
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

    /// La classe affichée change (ou les données sont remplacées) : les
    /// brouillons qui désignent une évaluation ou un élève par leur rang dans
    /// l'ancienne classe sont abandonnés.
    pub(crate) fn class_changed(&mut self) {
        self.classes.forget_class();
        self.grades.forget_class();
        self.fluency.forget_class();
        self.diagnostic.forget_class();
        self.sheet.forget_class();
        self.rallye.forget_class();
        self.shelf.forget_class();
        self.bank_ui.forget_class();
        self.meeting.forget_class();
        self.term.forget_class();
        self.national.forget_class();
        self.students.forget_class();
        self.erase_student_pending = None;
        self.student_erase_confirmed = false;
        self.pronote_grade = None;
        self.rubric_eval = None;
        if self
            .rubric_editor
            .as_ref()
            .is_some_and(|e| e.is_for_grade())
        {
            self.rubric_editor = None;
        }
        // Une période propre à l'ancienne classe laisserait un tableau vide.
        self.selected_period = gradebook::opening_period(self.current(), &crate::library::today());
    }
    /// Allume ou éteint le module Français, et le fait savoir au portail.
    pub(crate) fn set_french(&mut self, on: bool) {
        self.data.set_french(on);
        save(&self.data);
        self.sync_portal(true);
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
            keep_settings(&self.data, &mut previous);
            carry_portal_attempts(&self.data, &mut previous, &period);
            crate::diagnostic::carry_results(&self.data, &mut previous);
            self.redo_stack.push(self.data.clone());
            let same_class = (self.data.active_class, self.data.classes.len())
                == (previous.active_class, previous.classes.len());
            self.data = previous;
            if !same_class {
                self.class_changed();
            }
            self.sheet.close_card();
            self.grades.reload();
            save(&self.data);
            self.toast("Modification annulée.");
        }
    }
    pub(crate) fn redo(&mut self) {
        if let Some(mut next) = self.redo_stack.pop() {
            let period = self.portal_period();
            keep_settings(&self.data, &mut next);
            carry_portal_attempts(&self.data, &mut next, &period);
            crate::diagnostic::carry_results(&self.data, &mut next);
            self.undo_stack.push(self.data.clone());
            let same_class = (self.data.active_class, self.data.classes.len())
                == (next.active_class, next.classes.len());
            self.data = next;
            if !same_class {
                self.class_changed();
            }
            self.sheet.close_card();
            self.grades.reload();
            save(&self.data);
            self.toast("Modification rétablie.");
        }
    }
    pub(crate) fn erase_student_personal_data(&mut self, student_id: u64) {
        self.push_undo_snapshot();
        let photo = self.current_mut().and_then(|class| {
            let index = class.students.iter().position(|s| s.id == student_id)?;
            remove_student_records(class, index, true)
        });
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
            self.account_follows_encryption();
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
    /// Titre d'une page, et une phrase qui dit à quoi elle sert.
    pub(crate) fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
        let dark = ui.visuals().dark_mode;
        ui.label(widgets::title_job(title, 36.0, theme::text(dark)));
        ui.label(RichText::new(sub).size(15.0).color(theme::muted(dark)));
    }
    /// Carte blanche cernée d'un filet, à peine en relief.
    pub(crate) fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let dark = ui.visuals().dark_mode;
        egui::Frame::new()
            .fill(theme::card_fill(dark))
            .stroke(Stroke::new(1.0, theme::border(dark)))
            .shadow(theme::card_shadow(dark))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(20))
            .show(ui, add)
            .inner
    }
    /// Bouton d’action principale à largeur naturelle (barres d’outils, bandeaux).
    pub(crate) fn accent_button(ui: &mut egui::Ui, text: &str) -> bool {
        widgets::filled_button(ui, text, None, 34.0).clicked()
    }
    /// Bouton discret : texte d'accent, sans fond ni filet.
    pub(crate) fn quiet_button(ui: &mut egui::Ui, text: &str) -> bool {
        let dark = ui.visuals().dark_mode;
        ui.add(
            egui::Button::new(
                RichText::new(text)
                    .family(theme::bold())
                    .color(theme::accent_text(dark)),
            )
            .frame(false),
        )
        .clicked()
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
