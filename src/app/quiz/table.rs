//! Tableau des livres : recherche, filtres, dossiers, puis une ligne par
//! livre (titre renommable, réponses, moyenne, ouverture, menu « ··· »).

use super::*;

/// Largeurs des colonnes du tableau des livres.
struct Columns {
    title: f32,
    answers: f32,
    average: f32,
    open: f32,
}

impl Columns {
    fn for_width(width: f32) -> Self {
        let answers = 170.0;
        let average = 84.0;
        let open = 64.0;
        let menu = 44.0;
        Self {
            title: (width - answers - average - open - menu - 4.0 * 12.0).max(160.0),
            answers,
            average,
            open,
        }
    }
}

/// Champ « Nom du dossier » : création, ou renommage du dossier affiché.
pub(super) struct FolderEditor {
    name: String,
    renaming: bool,
}

impl ClasseFacileApp {
    pub(super) fn quiz_table(&mut self, ui: &mut egui::Ui, view: &View, requests: &mut Requests) {
        let dark = self.dark_theme;
        let french = self.data.french;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            self.quiz_toolbar(ui, &view.folders);
            if self.rallye.folder_editor.is_some() {
                self.folder_editor_row(ui);
            }
            ui.add_space(8.0);
            let columns = Columns::for_width(ui.available_width());
            let header = |ui: &mut egui::Ui, width: f32, text: &str| {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 18.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        ui.label(
                            RichText::new(text)
                                .size(11.0)
                                .family(theme::bold())
                                .color(theme::muted(dark)),
                        );
                    },
                );
            };
            ui.horizontal(|ui| {
                header(ui, columns.title, if french { "LIVRE" } else { "TITRE" });
                header(ui, columns.answers, "RÉPONSES");
                header(ui, columns.average, "MOYENNE");
                header(ui, columns.open, "OUVERT");
            });
            let shown = rallye::shown(
                &view.quizzes,
                &self.rallye.folder,
                self.rallye.filter,
                &self.rallye.search,
            );
            if shown.is_empty() {
                ui.separator();
                ui.add_space(10.0);
                ui.label(
                    RichText::new(if view.quizzes.is_empty() {
                        "Aucun QCM pour l’instant. Cliquez sur « Nouveau QCM » ou importez un fichier JSON."
                    } else if !french {
                        "Aucun QCM ne correspond à ce filtre."
                    } else {
                        "Aucun livre ne correspond à ce filtre."
                    })
                    .color(theme::muted(dark)),
                );
                ui.add_space(10.0);
            }
            for i in shown {
                let quiz = &view.quizzes[i];
                self.quiz_row(ui, &columns, (i, quiz), view, requests);
                if self.rallye.expanded == Some(quiz.id) {
                    self.quiz_details(ui, (i, quiz), view, requests);
                }
            }
        });
    }

    /// Recherche, filtres, choix du dossier, import, menu « Dossiers ».
    fn quiz_toolbar(&mut self, ui: &mut egui::Ui, folders: &[String]) {
        let dark = self.dark_theme;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.rallye.search)
                    .hint_text(if self.data.french {
                        "Chercher un livre"
                    } else {
                        "Chercher un QCM"
                    })
                    .vertical_align(egui::Align::Center)
                    .margin(egui::Margin::symmetric(10, 7))
                    .desired_width(200.0),
            );
            for (filter, label) in [
                (rallye::Filter::All, "Tous"),
                (rallye::Filter::Open, "Ouverts"),
                (rallye::Filter::Closed, "Fermés"),
            ] {
                let selected = self.rallye.filter == filter;
                let chip = egui::Button::new(RichText::new(label).size(13.0).color(if selected {
                    theme::card_fill(dark)
                } else {
                    theme::text(dark)
                }))
                .fill(if selected {
                    theme::text(dark)
                } else {
                    theme::card_fill(dark)
                })
                .stroke(if selected {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0, theme::border(dark))
                })
                .corner_radius(16)
                .min_size(Vec2::new(0.0, 32.0));
                if ui.add(chip).clicked() {
                    self.rallye.filter = filter;
                }
            }
            if !folders.is_empty() || self.rallye.folder != rallye::ALL_FOLDERS {
                egui::ComboBox::from_id_salt("quiz_folders")
                    .selected_text(format!("Dossier : {}", self.rallye.folder))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.rallye.folder,
                            rallye::ALL_FOLDERS.into(),
                            rallye::ALL_FOLDERS,
                        );
                        for folder in folders {
                            ui.selectable_value(&mut self.rallye.folder, folder.clone(), folder);
                        }
                    });
            }
            if ui
                .button("Importer un QCM (JSON)")
                .on_hover_text("Un fichier peut contenir un QCM ou une liste de QCM")
                .clicked()
            {
                self.import_quiz_json();
            }
            ui.menu_button("Dossiers", |ui| self.folders_menu(ui));
        });
    }

    fn folders_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Créer un dossier").clicked() {
            self.rallye.folder_editor = Some(FolderEditor {
                name: String::new(),
                renaming: false,
            });
        }
        if self.rallye.folder == rallye::ALL_FOLDERS {
            return;
        }
        if ui.button("Renommer le dossier").clicked() {
            self.rallye.folder_editor = Some(FolderEditor {
                name: self.rallye.folder.clone(),
                renaming: true,
            });
        }
        if ui.button("Supprimer le dossier").clicked() {
            let old = self.rallye.folder.clone();
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                rallye::delete_folder(&mut class.quiz_folders, &mut class.quizzes, &old);
            }
            self.rallye.folder = rallye::ALL_FOLDERS.into();
            save(&self.data);
            self.toast("Dossier supprimé. Les QCM ont été conservés dans « Sans dossier ».");
        }
    }

    fn folder_editor_row(&mut self, ui: &mut egui::Ui) {
        let Some(editor) = self.rallye.folder_editor.as_mut() else {
            return;
        };
        let (mut save_clicked, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.label(if editor.renaming {
                "Nouveau nom du dossier"
            } else {
                "Nom du nouveau dossier"
            });
            ui.text_edit_singleline(&mut editor.name);
            save_clicked = ui.button("Enregistrer").clicked();
            cancel = ui.button("Annuler").clicked();
        });
        if cancel {
            self.rallye.folder_editor = None;
            return;
        }
        let name = editor.name.trim().to_owned();
        if !save_clicked || name.is_empty() {
            return;
        }
        let renamed_from = editor.renaming.then(|| self.rallye.folder.clone());
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            rallye::save_folder(
                &mut class.quiz_folders,
                &mut class.quizzes,
                renamed_from.as_deref(),
                &name,
            );
        }
        self.rallye.folder = name.clone();
        self.rallye.folder_editor = None;
        save(&self.data);
        self.toast(format!("Dossier « {name} » enregistré."));
    }

    fn quiz_row(
        &mut self,
        ui: &mut egui::Ui,
        columns: &Columns,
        (i, quiz): (usize, &Quiz),
        view: &View,
        requests: &mut Requests,
    ) {
        let dark = self.dark_theme;
        let students = view.students.len();
        let stats = rallye::book_stats(quiz, &view.students);
        let question_count = quiz.questions.len();
        let expanded = self.rallye.expanded == Some(quiz.id);
        let line = ui.max_rect().x_range();
        let y = ui.cursor().top();
        ui.painter()
            .hline(line, y, Stroke::new(1.0, theme::border(dark)));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let title = ui
                .allocate_ui_with_layout(
                    Vec2::new(columns.title, 44.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(columns.title);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let title = self.quiz_title_cell(ui, columns.title, quiz);
                        ui.label(
                            RichText::new(rallye::meta_line(quiz))
                                .size(12.0)
                                .color(theme::muted(dark)),
                        );
                        title
                    },
                )
                .inner;
            let renaming = self
                .rallye
                .renaming
                .as_ref()
                .is_some_and(|r| r.0 == quiz.id);
            if !renaming {
                let title = title.on_hover_text(
                    "Afficher les réponses et les réglages · double-clic pour renommer",
                );
                if title.double_clicked() {
                    // Le premier clic a ouvert ou fermé la fiche : on revient comme avant.
                    self.rallye.expanded = if expanded { None } else { Some(quiz.id) };
                    self.rallye.renaming = Some((quiz.id, quiz.title.clone()));
                } else if title.clicked() {
                    self.rallye.expanded = if expanded { None } else { Some(quiz.id) };
                }
            }
            ui.allocate_ui_with_layout(
                Vec2::new(columns.answers, 44.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(columns.answers);
                    let ratio = if students == 0 {
                        0.0
                    } else {
                        stats.answered as f32 / students as f32
                    };
                    icons::progress(ui, 90.0, ratio, theme::accent(dark), theme::track(dark));
                    ui.label(
                        RichText::new(format!("{}/{students}", stats.answered))
                            .size(13.0)
                            .color(theme::text(dark)),
                    );
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(columns.average, 44.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(columns.average);
                    ui.label(match stats.average {
                        Some(value) => {
                            RichText::new(format!("{} / {question_count}", format_decimal(value)))
                                .family(theme::bold())
                                .color(theme::text(dark))
                        }
                        None => RichText::new("—").color(theme::muted(dark)),
                    });
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(columns.open, 44.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(columns.open);
                    let mut open = quiz.portal;
                    let hint = if open {
                        "Ouvert : les élèves peuvent répondre depuis le portail"
                    } else {
                        "Fermé : invisible pour les élèves"
                    };
                    if icons::toggle(ui, &mut open, theme::accent(dark), theme::track(dark))
                        .on_hover_text(hint)
                        .changed()
                    {
                        self.set_quiz_open(i, open);
                    }
                },
            );
            ui.menu_button(
                RichText::new("···").size(16.0).family(theme::bold()),
                |ui| self.quiz_menu(ui, (i, quiz), expanded, requests),
            );
        });
    }

    /// Titre du livre, ou champ de renommage (Entrée valide, Échap annule).
    fn quiz_title_cell(&mut self, ui: &mut egui::Ui, width: f32, quiz: &Quiz) -> egui::Response {
        let dark = self.dark_theme;
        let Some((_, text)) = self
            .rallye
            .renaming
            .as_mut()
            .filter(|(id, _)| *id == quiz.id)
        else {
            return ui.add(
                egui::Label::new(
                    RichText::new(&quiz.title)
                        .size(14.5)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                )
                .selectable(false)
                .sense(egui::Sense::click())
                .truncate(),
            );
        };
        // Entrée validée avant que le champ ne la consomme.
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut output = egui::TextEdit::singleline(text)
            .font(theme::bold_font(14.5))
            .desired_width(width - 8.0)
            .show(ui);
        let field = output.response.response.clone();
        if !field.has_focus() && !field.lost_focus() {
            // Ouverture : tout le titre est sélectionné, la frappe le remplace.
            field.request_focus();
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(text.chars().count()),
            );
            output.state.cursor.set_char_range(Some(all));
            output.state.store(ui.ctx(), field.id);
            ui.ctx().request_repaint();
        }
        let new_title = text.trim().to_owned();
        if escape {
            self.rallye.renaming = None;
        } else if enter || field.lost_focus() {
            self.rallye.renaming = None;
            if !new_title.is_empty() && new_title != quiz.title {
                self.rename_quiz(quiz.id, &new_title);
            }
        }
        field
    }

    fn rename_quiz(&mut self, id: u64, title: &str) {
        self.push_undo_snapshot();
        if let Some(q) = self
            .current_mut()
            .and_then(|c| c.quizzes.iter_mut().find(|q| q.id == id))
        {
            q.title = title.to_owned();
        }
        save(&self.data);
        self.sync_portal(true);
        self.toast(format!("QCM renommé : « {title} »."));
    }

    /// Menu « ··· » d'un livre.
    fn quiz_menu(
        &mut self,
        ui: &mut egui::Ui,
        (i, quiz): (usize, &Quiz),
        expanded: bool,
        requests: &mut Requests,
    ) {
        if ui
            .button(if expanded {
                "Masquer les détails"
            } else {
                "Réglages, couverture et audio"
            })
            .clicked()
        {
            self.rallye.expanded = if expanded { None } else { Some(quiz.id) };
        }
        if ui.button("Aperçu côté élève").clicked() {
            requests.preview = Some(i);
            self.rallye.expanded = Some(quiz.id);
        }
        if ui.button("Renommer").clicked() {
            self.rallye.renaming = Some((quiz.id, quiz.title.clone()));
        }
        ui.separator();
        if ui.button("Exporter en JSON").clicked() {
            requests.export = Some(i);
        }
        if ui
            .button("Remplacer depuis un JSON")
            .on_hover_text("Corrige les questions sans perdre les réponses déjà reçues")
            .clicked()
        {
            requests.replace = Some(i);
        }
        ui.separator();
        if ui
            .button(RichText::new("Supprimer").color(Color32::from_rgb(180, 55, 55)))
            .on_hover_text("Annulable avec Ctrl+Z")
            .clicked()
        {
            requests.delete = Some(i);
        }
    }

    fn set_quiz_open(&mut self, index: usize, open: bool) {
        self.push_undo_snapshot();
        if let Some(target) = self.current_mut().and_then(|c| c.quizzes.get_mut(index)) {
            target.portal = open;
        }
        save(&self.data);
        self.sync_portal(true);
        if open && self.portal.is_none() {
            let what = if self.data.french { "Livre" } else { "QCM" };
            self.toast(format!(
                "{what} ouvert. Ouvrez aussi le portail pour que les élèves y accèdent."
            ));
        }
    }
}
