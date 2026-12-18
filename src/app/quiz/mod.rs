//! Écran « QCM & rallye » : page et actions de fin d'image (ce fichier),
//! en-tête, chiffres, session en réseau et dernières réponses (`header`),
//! formulaire de création (`form`), tableau des livres (`table`), fiche
//! dépliée et aperçu côté élève (`details`). Les règles sont dans
//! `crate::rallye`.

mod details;
mod form;
mod header;
mod table;

use super::*;
use crate::rallye;

/// État de l'écran, gardé d'une image à l'autre.
pub(crate) struct Rallye {
    /// Formulaire « Créer un QCM », s'il est ouvert.
    form: Option<form::QuizForm>,
    /// Aperçu côté élève en cours.
    preview: Option<details::Preview>,
    search: String,
    filter: rallye::Filter,
    /// Dossier affiché (`rallye::ALL_FOLDERS` pour tous).
    folder: String,
    /// Champ « Nom du dossier », ouvert pour créer ou renommer.
    folder_editor: Option<table::FolderEditor>,
    /// Livre dont la fiche est dépliée (identifiant).
    expanded: Option<u64>,
    /// Livre en cours de renommage : identifiant et texte saisi.
    renaming: Option<(u64, String)>,
}

impl Default for Rallye {
    fn default() -> Self {
        Self {
            form: None,
            preview: None,
            search: String::new(),
            filter: rallye::Filter::All,
            folder: rallye::ALL_FOLDERS.into(),
            folder_editor: None,
            expanded: None,
            renaming: None,
        }
    }
}

impl Rallye {
    /// Changement de classe : tout ce qui désigne un livre ou un dossier de
    /// l'ancienne classe est oublié. Le brouillon de QCM, lui, est conservé.
    pub(crate) fn forget_class(&mut self) {
        self.preview = None;
        self.folder = rallye::ALL_FOLDERS.into();
        self.folder_editor = None;
        self.expanded = None;
        self.renaming = None;
    }
}

/// Données de la classe, copiées en début d'image.
struct View {
    class_name: String,
    quizzes: Vec<Quiz>,
    students: Vec<(u64, String)>,
    folders: Vec<String>,
}

/// Actions demandées pendant le dessin, traitées en fin d'image.
#[derive(Default)]
struct Requests {
    preview: Option<usize>,
    replace: Option<usize>,
    export: Option<usize>,
    delete: Option<usize>,
}

/// « il y a 5 min », « il y a 3 j » : repère rapide pour le suivi des lectures.
fn ago(timestamp: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(timestamp);
    let seconds = now.saturating_sub(timestamp);
    match seconds {
        0..60 => "à l’instant".into(),
        60..3600 => format!("il y a {} min", seconds / 60),
        3600..86_400 => format!("il y a {} h", seconds / 3600),
        _ => format!("il y a {} j", seconds / 86_400),
    }
}

fn format_decimal(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

impl ClasseFacileApp {
    pub(crate) fn quiz_page(&mut self, ui: &mut egui::Ui) {
        let view = self
            .current()
            .map(|c| View {
                class_name: c.name.clone(),
                quizzes: c.quizzes.clone(),
                students: c
                    .students
                    .iter()
                    .map(|s| (s.id, format!("{} {}", s.first, s.last)))
                    .collect(),
                folders: rallye::folders(&c.quiz_folders, &c.quizzes),
            })
            .unwrap_or(View {
                class_name: String::new(),
                quizzes: vec![],
                students: vec![],
                folders: vec![],
            });
        self.rallye_header(ui, &view);
        ui.add_space(18.0);
        self.rallye_kpis(ui, &view);
        ui.add_space(14.0);
        self.portal_card(ui);
        if self.server.is_some() || self.server_error.is_some() {
            self.live_session_card(ui, &view.quizzes);
            ui.add_space(14.0);
        }
        if self.rallye.form.is_some() {
            ui.add_space(12.0);
            self.quiz_form_card(ui);
        }
        let mut requests = Requests::default();
        if ui.available_width() >= 1020.0 {
            ui.horizontal_top(|ui| {
                let table_width = ui.available_width() - 300.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(table_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(table_width);
                        self.quiz_table(ui, &view, &mut requests);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.recent_answers(ui, &view),
                );
            });
        } else {
            self.quiz_table(ui, &view, &mut requests);
            ui.add_space(14.0);
            self.recent_answers(ui, &view);
        }
        self.handle_quiz_requests(requests);
    }

    fn handle_quiz_requests(&mut self, requests: Requests) {
        if let Some(i) = requests.delete {
            self.delete_quiz(i);
        }
        if let Some(i) = requests.export {
            self.export_quiz(i);
        }
        if let Some(i) = requests.replace {
            self.replace_quiz(i);
        }
        if let Some(i) = requests.preview {
            self.rallye.preview = Some(details::Preview::new(i));
        }
    }

    fn delete_quiz(&mut self, i: usize) {
        self.push_undo_snapshot();
        let active_code = self
            .current()
            .and_then(|c| c.quizzes.get(i))
            .and_then(|q| q.sessions.iter().find(|s| s.active))
            .map(|s| s.code.clone());
        if let Some(code) = active_code {
            self.stop_quiz_session(i, &code);
        }
        if let Some(c) = self.current_mut()
            && i < c.quizzes.len()
        {
            c.quizzes.remove(i);
        }
        self.rallye.preview = None;
        save(&self.data);
        self.toast("QCM supprimé.");
    }

    fn export_quiz(&mut self, i: usize) {
        let Some(quiz) = self.current().and_then(|c| c.quizzes.get(i)) else {
            return;
        };
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{}.json", quiz.title))
            .add_filter("JSON", &["json"])
            .save_file()
            && let Ok(text) = serde_json::to_string_pretty(&quiz.shareable())
        {
            let _ = fs::write(path, text);
            self.toast("QCM exporté en JSON.");
        }
    }

    /// « Remplacer depuis un JSON » : nouvelles questions, même livre.
    fn replace_quiz(&mut self, i: usize) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        let quiz = fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| rallye::replacement(&text));
        let mut quiz = match quiz {
            Ok(quiz) => quiz,
            Err(reason) => {
                self.toast(format!("Fichier QCM JSON invalide : {reason}."));
                return;
            }
        };
        self.push_undo_snapshot();
        if let Some(c) = self.current_mut()
            && let Some(previous) = c.quizzes.get(i)
        {
            rallye::keep_tracking(&mut quiz, previous);
            c.quizzes[i] = quiz;
        }
        ensure_portal_ids(&mut self.data);
        if self.rallye.preview.as_ref().is_some_and(|p| p.quiz == i) {
            self.rallye.preview = None;
        }
        save(&self.data);
        self.sync_portal(true);
        self.toast("QCM remplacé depuis JSON.");
    }

    /// Importe un ou plusieurs fichiers JSON ; chacun peut contenir un QCM ou une liste de QCM.
    fn import_quiz_json(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("QCM JSON", &["json"])
            .pick_files()
        else {
            return;
        };
        let mut imported = Vec::new();
        let mut rejected = Vec::new();
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| parse_quiz_file(&text))
            {
                Ok(quizzes) => imported.extend(quizzes),
                Err(reason) => rejected.push(format!("{name} : {reason}")),
            }
        }
        let count = imported.len();
        if count > 0 {
            self.push_undo_snapshot();
            if let Some(c) = self.current_mut() {
                for mut quiz in imported {
                    quiz.title = rallye::import_title(&quiz.title, &c.quizzes);
                    c.quizzes.push(quiz);
                }
            }
            // Chaque livre a son identifiant dès l'import : la fiche dépliée
            // et le renommage en dépendent.
            ensure_portal_ids(&mut self.data);
            save(&self.data);
        }
        let mut message = match count {
            0 => "Aucun QCM importé.".to_owned(),
            1 => "1 QCM importé (fermé aux élèves tant que vous ne l’ouvrez pas).".to_owned(),
            n => format!("{n} QCM importés (fermés aux élèves tant que vous ne les ouvrez pas)."),
        };
        if !rejected.is_empty() {
            message.push_str(&format!(" Ignoré : {}", rejected.join(" ; ")));
        }
        self.toast(message);
    }
}
