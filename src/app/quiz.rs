use super::*;
use crate::app::portal_ui::score_color_text;
use std::cmp::Reverse;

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
        let (class_name, quizzes, students, saved_folders) = self
            .current()
            .map(|c| {
                (
                    c.name.clone(),
                    c.quizzes.clone(),
                    c.students
                        .iter()
                        .map(|s| (s.id, format!("{} {}", s.first, s.last)))
                        .collect::<Vec<_>>(),
                    c.quiz_folders.clone(),
                )
            })
            .unwrap_or_default();
        self.rallye_header(ui, &class_name, &quizzes);
        ui.add_space(18.0);
        self.rallye_kpis(ui, &quizzes, &students);
        ui.add_space(14.0);
        self.portal_card(ui);
        if self.server.is_some() || self.server_error.is_some() {
            self.live_session_card(ui, &quizzes);
            ui.add_space(14.0);
        }
        let mut folders = saved_folders;
        folders.extend(
            quizzes
                .iter()
                .filter_map(|quiz| quiz.folder.clone())
                .filter(|name| !name.trim().is_empty()),
        );
        folders.sort_by_key(|name| name.to_lowercase());
        folders.dedup();
        if self.selected_quiz == Some(usize::MAX) {
            ui.add_space(12.0);
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Créer un QCM")
                        .size(18.0)
                        .family(theme::bold())
                        .color(theme::text(ui.visuals().dark_mode)),
                );
                ui.add_space(8.0);
                ui.label("Titre du questionnaire");
                ui.add(
                    egui::TextEdit::singleline(&mut self.quiz_title)
                        .hint_text("Ex. Révision sur les fractions"),
                );
                ui.horizontal(|ui| {
                    toggle(
                        ui,
                        &mut self.quiz_shuffle_questions,
                        "Mélanger l’ordre des questions",
                    );
                    toggle(ui, &mut self.quiz_shuffle_answers, "Mélanger les réponses");
                    ui.label("Temps total (min)");
                    ui.add(egui::TextEdit::singleline(&mut self.quiz_timer).desired_width(48.0))
                        .on_hover_text("0 = sans limite");
                    ui.label("Par question (s)");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.quiz_question_timer)
                            .desired_width(48.0),
                    )
                    .on_hover_text("0 = sans limite");
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Questions ajoutées : {}",
                            self.quiz_draft_questions.len()
                        ))
                        .family(theme::bold())
                        .color(theme::accent(ui.visuals().dark_mode)),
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
                        toggle(ui, &mut self.quiz_correct_answers[i], "Bonne réponse");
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
                                audio: None,
                                audio_seconds: 0,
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
                                    .family(theme::bold())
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
                            let timer_seconds = parse_decimal(&self.quiz_timer)
                                .map(|minutes| (minutes.max(0.0) * 60.0).round() as u32)
                                .unwrap_or(0);
                            let question_seconds =
                                self.quiz_question_timer.trim().parse::<u32>().unwrap_or(0);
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
                                    question_seconds,
                                    id: 0,
                                    portal: false,
                                    attempts: vec![],
                                    cover: None,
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
        let mut preview_quiz = None;
        let mut import_quiz_file = None;
        let mut export_quiz_file = None;
        if ui.available_width() >= 1020.0 {
            ui.horizontal_top(|ui| {
                let table_width = ui.available_width() - 300.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(table_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(table_width);
                        self.quiz_table(
                            ui,
                            &quizzes,
                            &folders,
                            &students,
                            (
                                &mut preview_quiz,
                                &mut import_quiz_file,
                                &mut export_quiz_file,
                            ),
                        );
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.recent_answers(ui, &quizzes, &students),
                );
            });
        } else {
            self.quiz_table(
                ui,
                &quizzes,
                &folders,
                &students,
                (
                    &mut preview_quiz,
                    &mut import_quiz_file,
                    &mut export_quiz_file,
                ),
            );
            ui.add_space(14.0);
            self.recent_answers(ui, &quizzes, &students);
        }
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
                    if let Ok(text) = serde_json::to_string_pretty(&quiz.shareable()) {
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
                if let Some(quiz) = fs::read_to_string(path)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Quiz>(&text).ok())
                {
                    let mut quiz = quiz.shareable();
                    if quiz.questions.iter().any(|q| q.correct_answers.is_empty()) {
                        for q in &mut quiz.questions {
                            q.correct_answers = vec![q.correct];
                        }
                    }
                    self.push_undo_snapshot();
                    if let Some(c) = self.current_mut() {
                        if i < c.quizzes.len() {
                            // Même livre, questions corrigées : on garde le suivi du portail.
                            let previous = &c.quizzes[i];
                            quiz.folder = previous.folder.clone();
                            quiz.id = previous.id;
                            quiz.portal = previous.portal;
                            quiz.attempts = previous.attempts.clone();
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
    }

    fn begin_new_quiz(&mut self) {
        self.quiz_title.clear();
        self.quiz_question.clear();
        self.quiz_choices = Default::default();
        self.quiz_correct = 0;
        self.quiz_correct_answers = [false; 4];
        self.quiz_shuffle_questions = false;
        self.quiz_shuffle_answers = false;
        self.quiz_timer = "0".into();
        self.quiz_question_timer = "0".into();
        self.quiz_draft_questions.clear();
        self.selected_quiz = Some(usize::MAX);
        self.quiz_result = None;
        self.quiz_preview_answers.clear();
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
                    if c.quizzes
                        .iter()
                        .any(|existing| existing.title.eq_ignore_ascii_case(&quiz.title))
                    {
                        quiz.title = format!("{} (importé)", quiz.title);
                    }
                    c.quizzes.push(quiz);
                }
            }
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

    fn rallye_header(&mut self, ui: &mut egui::Ui, class_name: &str, quizzes: &[Quiz]) {
        let dark = self.dark_theme;
        let open = quizzes.iter().filter(|q| q.portal).count();
        let total = quizzes.len();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Rallye lecture")
                        .size(28.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(
                    RichText::new(format!(
                        "{class_name} · {total} livre{} · {open} ouvert{} · une tentative par élève",
                        if total > 1 { "s" } else { "" },
                        if open > 1 { "s" } else { "" },
                    ))
                    .color(theme::muted(dark)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+  Nouveau QCM")
                                .family(theme::bold())
                                .color(theme::on_accent(dark)),
                        )
                        .fill(theme::accent(dark))
                        .corner_radius(10)
                        .min_size(Vec2::new(0.0, 40.0)),
                    )
                    .clicked()
                {
                    self.begin_new_quiz();
                }
                if ui
                    .add(
                        egui::Button::new("Codes élèves")
                            .selected(self.portal_codes_open)
                            .min_size(Vec2::new(0.0, 40.0)),
                    )
                    .clicked()
                {
                    self.portal_codes_open = !self.portal_codes_open;
                }
                let (fill, color, label) = match self.portal_address() {
                    Some(address) => (
                        theme::selected_fill(dark),
                        theme::accent_text(dark),
                        format!("Portail ouvert · {}", address.trim_start_matches("http://")),
                    ),
                    None => (
                        theme::subtle_fill(dark),
                        theme::muted(dark),
                        "Portail fermé".to_owned(),
                    ),
                };
                egui::Frame::new()
                    .fill(fill)
                    .corner_radius(CornerRadius::same(20))
                    .inner_margin(egui::Margin::symmetric(14, 1))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            // Mise en page de droite à gauche : le texte d’abord, la pastille ensuite.
                            ui.label(RichText::new(label).family(theme::bold()).color(color));
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, color);
                        });
                    });
            });
        });
    }

    fn rallye_kpis(&mut self, ui: &mut egui::Ui, quizzes: &[Quiz], students: &[(u64, String)]) {
        let dark = self.dark_theme;
        let in_class = |id: u64| students.iter().any(|s| s.0 == id);
        let attempts = quizzes
            .iter()
            .flat_map(|q| &q.attempts)
            .filter(|a| in_class(a.student_id))
            .collect::<Vec<_>>();
        let scored = attempts
            .iter()
            .filter(|a| a.total > 0)
            .map(|a| a.score as f32 / a.total as f32 * 20.0)
            .collect::<Vec<_>>();
        let average =
            (!scored.is_empty()).then(|| scored.iter().sum::<f32>() / scored.len() as f32);
        let idle = students
            .iter()
            .filter(|s| !attempts.iter().any(|a| a.student_id == s.0))
            .map(|s| s.1.clone())
            .collect::<Vec<_>>();
        let open = quizzes.iter().filter(|q| q.portal).count();
        let kpi = |ui: &mut egui::Ui, label: &str, value: String, suffix: &str, warn: bool| {
            let (fill, stroke, label_color, value_color) = if warn {
                (
                    theme::warn_fill(dark),
                    theme::warn_fill(dark),
                    theme::warn_text(dark),
                    theme::warn_text(dark),
                )
            } else {
                (
                    theme::card_fill(dark),
                    theme::border(dark),
                    theme::muted(dark),
                    theme::text(dark),
                )
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0, stroke))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(18, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(label).size(13.0).color(label_color));
                    let width = ui.available_width();
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 34.0),
                        egui::Layout::left_to_right(egui::Align::Max),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                RichText::new(value)
                                    .size(26.0)
                                    .family(theme::bold())
                                    .color(value_color),
                            );
                            ui.label(RichText::new(suffix).size(15.0).color(label_color));
                        },
                    );
                })
                .response
        };
        ui.columns(4, |cols| {
            kpi(
                &mut cols[0],
                "Livres ouverts",
                open.to_string(),
                &format!("/ {}", quizzes.len()),
                false,
            );
            kpi(
                &mut cols[1],
                "Réponses reçues",
                attempts.len().to_string(),
                "",
                false,
            );
            kpi(
                &mut cols[2],
                "Moyenne de la classe",
                average.map(format_decimal).unwrap_or_else(|| "—".into()),
                if average.is_some() { "/ 20" } else { "" },
                false,
            );
            let response = kpi(
                &mut cols[3],
                "Aucun livre lu",
                idle.len().to_string(),
                if idle.len() > 1 {
                    "élèves"
                } else {
                    "élève"
                },
                !idle.is_empty() && !students.is_empty(),
            );
            if !idle.is_empty() {
                response.on_hover_text(idle.join("\n"));
            }
        });
    }

    fn live_session_card(&mut self, ui: &mut egui::Ui, quizzes: &[Quiz]) {
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("QCM en réseau — démarrage rapide")
                    .family(theme::bold())
                    .color(theme::text(ui.visuals().dark_mode)),
            );
            ui.label(RichText::new("1. Cliquez sur « Nouveau QCM ».  2. Ajoutez vos questions et enregistrez.  3. Démarrez le QCM en réseau et communiquez l’adresse et le code aux élèves.").size(12.0).color(theme::muted(ui.visuals().dark_mode)));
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
                            .family(theme::bold())
                            .color(if left < 30 {
                                Color32::from_rgb(200, 50, 50)
                            } else {
                                theme::accent(ui.visuals().dark_mode)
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
                .family(theme::bold())
                .color(if active {
                    GREEN
                } else {
                    theme::muted(ui.visuals().dark_mode)
                }),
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
                        .family(theme::bold())
                        .color(theme::accent(ui.visuals().dark_mode)),
                );
                ui.label(
                    RichText::new(format!("Code à communiquer : {}", self.quiz_session_code))
                        .size(18.0)
                        .family(theme::bold())
                        .color(theme::accent(ui.visuals().dark_mode)),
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
                        .color(theme::muted(ui.visuals().dark_mode)),
                );
            }
        });
    }

    fn quiz_table(
        &mut self,
        ui: &mut egui::Ui,
        quizzes: &[Quiz],
        folders: &[String],
        students: &[(u64, String)],
        actions: (&mut Option<usize>, &mut Option<usize>, &mut Option<usize>),
    ) {
        let (preview_quiz, import_quiz_file, export_quiz_file) = actions;
        let dark = self.dark_theme;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.quiz_search)
                        .hint_text("Chercher un livre")
                        .vertical_align(egui::Align::Center)
                        .margin(egui::Margin::symmetric(10, 4))
                        .margin(egui::Margin::symmetric(10, 7))
                        .desired_width(200.0),
                );
                for (filter, label) in [
                    (QuizFilter::All, "Tous"),
                    (QuizFilter::Open, "Ouverts"),
                    (QuizFilter::Draft, "Fermés"),
                ] {
                    let selected = self.quiz_filter == filter;
                    let chip =
                        egui::Button::new(RichText::new(label).size(13.0).color(if selected {
                            theme::card_fill(dark)
                        } else {
                            theme::nav_text(dark)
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
                        self.quiz_filter = filter;
                    }
                }
                if !folders.is_empty() || self.selected_quiz_folder != "Tous les QCM" {
                    egui::ComboBox::from_id_salt("quiz_folders")
                        .selected_text(format!("Dossier : {}", self.selected_quiz_folder))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.selected_quiz_folder,
                                "Tous les QCM".into(),
                                "Tous les QCM",
                            );
                            for folder in folders {
                                ui.selectable_value(
                                    &mut self.selected_quiz_folder,
                                    folder.clone(),
                                    folder,
                                );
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
                ui.menu_button("Dossiers", |ui| {
                    if ui.button("Créer un dossier").clicked() {
                        self.new_quiz_folder.clear();
                        self.show_new_quiz_folder = true;
                    }
                    if self.selected_quiz_folder != "Tous les QCM"
                        && ui.button("Renommer le dossier").clicked()
                    {
                        self.new_quiz_folder = self.selected_quiz_folder.clone();
                        self.renaming_quiz_folder = true;
                        self.show_new_quiz_folder = true;
                    }
                    if self.selected_quiz_folder != "Tous les QCM"
                        && ui.button("Supprimer le dossier").clicked()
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
                        self.toast(
                            "Dossier supprimé. Les QCM ont été conservés dans « Sans dossier ».",
                        );
                    }
                });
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
                header(ui, columns.title, "LIVRE");
                header(ui, columns.answers, "RÉPONSES");
                header(ui, columns.average, "MOYENNE");
                header(ui, columns.open, "OUVERT");
            });
            let search = self.quiz_search.trim().to_lowercase();
            let folder_filter = self.selected_quiz_folder.clone();
            let shown = quizzes
                .iter()
                .enumerate()
                .filter(|(_, quiz)| {
                    folder_filter == "Tous les QCM"
                        || quiz.folder.as_deref() == Some(folder_filter.as_str())
                })
                .filter(|(_, quiz)| match self.quiz_filter {
                    QuizFilter::All => true,
                    QuizFilter::Open => quiz.portal,
                    QuizFilter::Draft => !quiz.portal,
                })
                .filter(|(_, quiz)| {
                    search.is_empty() || quiz.title.to_lowercase().contains(&search)
                })
                .collect::<Vec<_>>();
            if shown.is_empty() {
                ui.separator();
                ui.add_space(10.0);
                ui.label(
                    RichText::new(if quizzes.is_empty() {
                        "Aucun QCM pour l’instant. Cliquez sur « Nouveau QCM » ou importez un fichier JSON."
                    } else {
                        "Aucun livre ne correspond à ce filtre."
                    })
                    .color(theme::muted(dark)),
                );
                ui.add_space(10.0);
            }
            for (i, quiz) in shown {
                let answered = quiz
                    .attempts
                    .iter()
                    .filter(|a| students.iter().any(|s| s.0 == a.student_id))
                    .collect::<Vec<_>>();
                let question_count = quiz.questions.len();
                let average = (!answered.is_empty()).then(|| {
                    answered
                        .iter()
                        .map(|a| {
                            if a.total > 0 {
                                a.score as f32 / a.total as f32 * question_count as f32
                            } else {
                                0.0
                            }
                        })
                        .sum::<f32>()
                        / answered.len() as f32
                });
                let expanded = self.quiz_expanded == Some(quiz.id);
                let live = quiz.sessions.iter().any(|s| s.active);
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
                                let title = if let Some((id, text)) =
                                    self.quiz_renaming.as_mut().filter(|(id, _)| *id == quiz.id)
                                {
                                    let id = *id;
                                    // Entrée validée avant que le champ ne la consomme.
                                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                    let mut output = egui::TextEdit::singleline(text)
                                        .font(theme::bold_font(14.5))
                                        .desired_width(columns.title - 8.0)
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
                                        self.quiz_renaming = None;
                                    } else if enter || field.lost_focus() {
                                        self.quiz_renaming = None;
                                        if !new_title.is_empty() && new_title != quiz.title {
                                            self.push_undo_snapshot();
                                            if let Some(q) = self.current_mut().and_then(|c| {
                                                c.quizzes.iter_mut().find(|q| q.id == id)
                                            }) {
                                                q.title = new_title.clone();
                                            }
                                            save(&self.data);
                                            self.toast(format!("QCM renommé : « {new_title} »."));
                                        }
                                    }
                                    field
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&quiz.title)
                                                .size(14.5)
                                                .family(theme::bold())
                                                .color(theme::text(dark)),
                                        )
                                        .selectable(false)
                                        .sense(egui::Sense::click())
                                        .truncate(),
                                    )
                                };
                                let mut meta = format!(
                                    "{question_count} question{}",
                                    if question_count > 1 { "s" } else { "" }
                                );
                                if quiz.question_seconds > 0 {
                                    meta.push_str(&format!(
                                        " · {} s/question",
                                        quiz.question_seconds
                                    ));
                                }
                                if quiz.timer_seconds > 0 {
                                    meta.push_str(&format!(
                                        " · {} min",
                                        quiz.timer_seconds.div_ceil(60)
                                    ));
                                }
                                if let Some(folder) = &quiz.folder {
                                    meta.push_str(&format!(" · {folder}"));
                                }
                                if live {
                                    meta.push_str(" · session en classe");
                                }
                                ui.label(RichText::new(meta).size(12.0).color(theme::muted(dark)));
                                title
                            },
                        )
                        .inner;
                    let renaming = self.quiz_renaming.as_ref().is_some_and(|r| r.0 == quiz.id);
                    let title = if renaming {
                        title
                    } else {
                        title.on_hover_text(
                            "Afficher les réponses et les réglages · double-clic pour renommer",
                        )
                    };
                    if !renaming && title.double_clicked() {
                        // Le premier clic a ouvert ou fermé la fiche : on revient comme avant.
                        self.quiz_expanded = if expanded { None } else { Some(quiz.id) };
                        self.quiz_renaming = Some((quiz.id, quiz.title.clone()));
                    } else if !renaming && title.clicked() {
                        self.quiz_expanded = if expanded { None } else { Some(quiz.id) };
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new(columns.answers, 44.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(columns.answers);
                            let ratio = if students.is_empty() {
                                0.0
                            } else {
                                answered.len() as f32 / students.len() as f32
                            };
                            icons::progress(
                                ui,
                                90.0,
                                ratio,
                                theme::accent(dark),
                                theme::track(dark),
                            );
                            ui.label(
                                RichText::new(format!("{}/{}", answered.len(), students.len()))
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
                            ui.label(match average {
                                Some(value) => RichText::new(format!(
                                    "{} / {question_count}",
                                    format_decimal(value)
                                ))
                                .family(theme::bold())
                                .color(theme::text(dark)),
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
                        |ui| {
                            if ui
                                .button(if expanded {
                                    "Masquer les détails"
                                } else {
                                    "Réglages, couverture et audio"
                                })
                                .clicked()
                            {
                                self.quiz_expanded = if expanded { None } else { Some(quiz.id) };
                            }
                            if ui.button("Aperçu côté élève").clicked() {
                                *preview_quiz = Some(i);
                                self.quiz_expanded = Some(quiz.id);
                            }
                            if ui.button("Renommer").clicked() {
                                self.quiz_renaming = Some((quiz.id, quiz.title.clone()));
                            }
                            ui.separator();
                            if ui.button("Exporter en JSON").clicked() {
                                *export_quiz_file = Some(i);
                            }
                            if ui
                                .button("Remplacer depuis un JSON")
                                .on_hover_text(
                                    "Corrige les questions sans perdre les réponses déjà reçues",
                                )
                                .clicked()
                            {
                                *import_quiz_file = Some(i);
                            }
                            ui.separator();
                            if ui
                                .button(
                                    RichText::new("Supprimer")
                                        .color(Color32::from_rgb(180, 55, 55)),
                                )
                                .on_hover_text("Annulable avec Ctrl+Z")
                                .clicked()
                            {
                                self.delete_quiz = Some(i);
                            }
                        },
                    );
                });
                if expanded {
                    self.quiz_details(ui, i, quiz, folders, students.len(), preview_quiz);
                }
            }
        });
    }

    fn set_quiz_open(&mut self, index: usize, open: bool) {
        self.push_undo_snapshot();
        if let Some(target) = self.current_mut().and_then(|c| c.quizzes.get_mut(index)) {
            target.portal = open;
        }
        save(&self.data);
        self.sync_portal(true);
        if open && self.portal.is_none() {
            self.toast("Livre ouvert. Ouvrez aussi le portail pour que les élèves y accèdent.");
        }
    }

    fn quiz_details(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        quiz: &Quiz,
        folders: &[String],
        quiz_students: usize,
        preview_quiz: &mut Option<usize>,
    ) {
        let dark = self.dark_theme;
        egui::Frame::new()
            .fill(theme::subtle_fill(dark))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.quiz_timers(ui, i, quiz);
                ui.add_space(8.0);
                self.quiz_media(ui, i, quiz);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(egui::Button::new("Aperçu côté élève").fill(theme::selected_fill(dark)))
                        .clicked()
                    {
                        *preview_quiz = Some(i);
                    }
                    let mut folder_selection=quiz.folder.clone().unwrap_or_else(||"Sans dossier".into());
                    egui::ComboBox::from_id_salt(format!("quiz_folder_{i}")).selected_text(format!("Dossier : {}",folder_selection)).show_ui(ui,|ui|{
                        ui.selectable_value(&mut folder_selection,"Sans dossier".into(),"Sans dossier");
                        for folder in folders {ui.selectable_value(&mut folder_selection,folder.clone(),folder);}
                    });
                    if folder_selection!=quiz.folder.clone().unwrap_or_else(||"Sans dossier".into()) {
                        self.push_undo_snapshot();
                        let target=if folder_selection=="Sans dossier"{None}else{Some(folder_selection.clone())};
                        if let Some(class)=self.current_mut(){if let Some(item)=class.quizzes.get_mut(i){item.folder=target;}}
                        save(&self.data);self.toast(format!("QCM déplacé dans « {folder_selection} »."));
                    }
                    let mut shuffle_questions = quiz.shuffle_questions;
                    let mut shuffle_answers = quiz.shuffle_answers;
                    toggle(ui, &mut shuffle_questions, "Mélanger questions");
                    toggle(ui, &mut shuffle_answers, "Mélanger réponses");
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
                            "Terminer la session"
                        } else {
                            "Lancer en classe (session minutée)"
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
                    ui.label(RichText::new(format!("Adresse élève : {address} • Code : {}",self.quiz_session_code)).family(theme::bold()).color(GREEN));
                    if self.qr_texture.is_none(){self.qr_texture=draw_qr(ui.ctx(),address);}
                    if let Some(qr)=&self.qr_texture{ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(120.0)));}
                }
                if let Some(error) = &self.server_error {
                    ui.label(RichText::new(error).color(Color32::from_rgb(190, 67, 67)));
                }
                if let Some(session)=quiz.sessions.iter().rev().find(|s|s.code==self.quiz_session_code) {
                    ui.label(RichText::new(format!("Résultats reçus : {} / {}",session.results.len(),quiz_students)).family(theme::bold()).color(theme::accent(ui.visuals().dark_mode)));
                    ui.horizontal_wrapped(|ui|{for result in &session.results{ui.label(format!("{} : {}/{}",result.student,result.score,quiz.questions.len()));}});
                    if !session.results.is_empty() && ui.button("Importer les notes au carnet").clicked(){self.push_undo_snapshot();self.import_quiz_results(i);}
                    for (question_index,counts) in session.question_stats.iter().enumerate(){let total=counts.iter().sum::<usize>();let correct=quiz.questions.get(question_index).map(|q|if q.correct_answers.is_empty(){vec![q.correct]}else{q.correct_answers.clone()}).unwrap_or_default();let correct_count=correct.iter().filter_map(|choice|counts.get(*choice)).sum::<usize>();ui.label(format!("Q{} : {} réponse(s), {} correcte(s)",question_index+1,total,correct_count));}
                }
                if quiz.sessions.iter().any(|s|s.active) {
                    ui.separator();
                    ui.label(RichText::new("Session en classe active").family(theme::bold()).color(GREEN));
                    ui.label(RichText::new(format!("À communiquer à la classe : {}", self.server_address.as_deref().unwrap_or("URL locale indisponible"))).size(13.0).color(theme::text(ui.visuals().dark_mode)));
                    ui.label(RichText::new(format!("Code d’accès : {}", quiz.sessions.iter().find(|s|s.active).map(|s|s.code.as_str()).unwrap_or("—"))).size(18.0).family(theme::bold()).color(theme::accent(ui.visuals().dark_mode)));
                    ui.label(RichText::new("Les élèves ouvrent l’adresse dans leur navigateur, sur le même réseau que cet ordinateur.").size(12.0).color(theme::muted(ui.visuals().dark_mode)));
                }
                if self.selected_quiz == Some(i) {
                    ui.separator();
                    if let Some((score, total)) = self.quiz_result {
                        ui.label(
                            RichText::new(format!(
                                "Résultat : {score} bonne(s) réponse(s) sur {total}."
                            ))
                            .size(16.0)
                            .family(theme::bold())
                            .color(GREEN),
                        );
                        if ui.button("Recommencer l’aperçu").clicked() {
                            *preview_quiz = Some(i);
                        }
                    } else if let Some(q) = quiz.questions.get(self.quiz_answer) {
                        ui.label(
                            RichText::new(format!(
                                "Question {} sur {}",
                                self.quiz_answer + 1,
                                quiz.questions.len()
                            ))
                            .color(theme::accent(ui.visuals().dark_mode)),
                        );
                        ui.label(RichText::new(&q.prompt).size(16.0).family(theme::bold()).color(theme::text(ui.visuals().dark_mode)));
                        for (choice, text) in q.choices.iter().enumerate() {
                            if q.correct_answers.len()>1 {let mut selected=self.quiz_preview_answers.get(self.quiz_answer).cloned().unwrap_or_default();let mut value=selected.contains(&choice);if toggle(ui, &mut value,text).changed(){if value{selected.push(choice);}else{selected.retain(|n|*n!=choice);}if self.quiz_preview_answers.len()<=self.quiz_answer{self.quiz_preview_answers.resize(self.quiz_answer+1,vec![]);}self.quiz_preview_answers[self.quiz_answer]=selected;}}
                            else {ui.radio_value(&mut self.quiz_selected_answer,Some(choice),text);}
                        }
                        if ui
                            .add_enabled(
                                self.quiz_selected_answer.is_some() || q.correct_answers.len()>1 && !self.quiz_preview_answers.get(self.quiz_answer).is_none_or(|selected|selected.is_empty()),
                                egui::Button::new("Valider la réponse  →")
                                    .fill(theme::accent(ui.visuals().dark_mode))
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
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Réponses des élèves")
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                self.portal_results(ui, i, quiz);
            });
        ui.add_space(6.0);
    }

    /// Limites de temps d’un livre, appliquées par le portail (pas par le navigateur).
    fn quiz_timers(&mut self, ui: &mut egui::Ui, i: usize, quiz: &Quiz) {
        let dark = self.dark_theme;
        let mut minutes = quiz.timer_seconds.div_ceil(60);
        let mut per_question = quiz.question_seconds;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Limites de temps")
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label("Temps total");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut minutes)
                        .range(0..=180)
                        .speed(0.2)
                        .custom_formatter(|n, _| {
                            if n == 0.0 {
                                "sans limite".into()
                            } else {
                                format!("{n} min")
                            }
                        }),
                )
                .on_hover_text("Glissez ou cliquez pour saisir. 0 = sans limite.")
                .changed();
            ui.label("Par question");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut per_question)
                        .range(0..=600)
                        .speed(0.5)
                        .custom_formatter(|n, _| {
                            if n == 0.0 {
                                "sans limite".into()
                            } else {
                                format!("{n} s")
                            }
                        }),
                )
                .on_hover_text("Glissez ou cliquez pour saisir. 0 = sans limite.")
                .changed();
        });
        let questions = quiz.questions.len() as u32;
        let listening: u32 = quiz.questions.iter().map(|q| q.audio_seconds).sum();
        let hint = match (minutes, per_question) {
            (0, 0) => "Aucune limite : l’élève prend le temps qu’il veut.".to_owned(),
            (0, s) => format!(
                "Chaque question se ferme après {s} s (au plus {} min au total{}). Une question non validée à temps compte faux.",
                (s * questions + listening).div_ceil(60),
                if listening > 0 {
                    ", écoute comprise"
                } else {
                    ""
                }
            ),
            (m, 0) => {
                format!("Le QCM se ferme après {m} min ; les questions sans réponse comptent faux.")
            }
            (m, s) => format!("{s} s par question et {m} min au maximum pour l’ensemble."),
        };
        ui.label(RichText::new(hint).size(12.0).color(theme::muted(dark)));
        if changed {
            if let Some(target) = self.current_mut().and_then(|c| c.quizzes.get_mut(i)) {
                target.timer_seconds = minutes * 60;
                target.question_seconds = per_question;
            }
            save(&self.data);
            self.sync_portal(true);
        }
    }

    fn recent_answers(&self, ui: &mut egui::Ui, quizzes: &[Quiz], students: &[(u64, String)]) {
        let dark = self.dark_theme;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Dernières réponses")
                    .size(15.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            let mut recent = quizzes
                .iter()
                .flat_map(|q| q.attempts.iter().map(move |a| (q, a)))
                .filter_map(|(q, a)| {
                    students
                        .iter()
                        .find(|s| s.0 == a.student_id)
                        .map(|s| (q, a, s.1.as_str()))
                })
                .collect::<Vec<_>>();
            recent.sort_by_key(|(_, a, _)| Reverse(a.submitted_at));
            if recent.is_empty() {
                ui.label(
                    RichText::new(
                        "Les réponses apparaîtront ici dès qu’un élève aura rendu un QCM.",
                    )
                    .size(13.0)
                    .color(theme::muted(dark)),
                );
            }
            for (quiz, attempt, name) in recent.into_iter().take(8) {
                ui.horizontal(|ui| {
                    let width = ui.available_width() - 60.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 38.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(name)
                                        .size(13.5)
                                        .family(theme::bold())
                                        .color(theme::text(dark)),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} · {}",
                                        quiz.title,
                                        ago(attempt.submitted_at)
                                    ))
                                    .size(12.0)
                                    .color(theme::muted(dark)),
                                )
                                .truncate(),
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}/{}", attempt.score, attempt.total))
                                .family(theme::bold())
                                .color(score_color_text(attempt.score, attempt.total)),
                        );
                    });
                });
            }
        });
    }
}
