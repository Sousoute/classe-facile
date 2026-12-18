//! Fiche dépliée d'un livre : limites de temps, couverture et audio, dossier,
//! mélange, session en classe et ses résultats, aperçu côté élève, réponses
//! reçues par le portail.

use super::*;

/// Aperçu côté élève : l'enseignant répond comme un élève, sans rien enregistrer.
pub(super) struct Preview {
    /// Rang du livre dans la classe.
    pub(super) quiz: usize,
    /// Question affichée.
    step: usize,
    /// Choix cochés, question par question.
    answers: Vec<Vec<usize>>,
    /// Bonnes réponses et nombre de questions, une fois l'aperçu fini.
    result: Option<(usize, usize)>,
}

impl Preview {
    pub(super) fn new(quiz: usize) -> Self {
        Self {
            quiz,
            step: 0,
            answers: vec![],
            result: None,
        }
    }

    fn current(&mut self) -> &mut Vec<usize> {
        if self.answers.len() <= self.step {
            self.answers.resize(self.step + 1, vec![]);
        }
        &mut self.answers[self.step]
    }

    /// Passe à la question suivante ; après la dernière, calcule le résultat.
    fn validate(&mut self, quiz: &Quiz) {
        self.step += 1;
        if self.step >= quiz.questions.len() {
            self.result = Some((
                rallye::preview_score(quiz, &self.answers),
                quiz.questions.len(),
            ));
        }
    }
}

impl ClasseFacileApp {
    pub(super) fn quiz_details(
        &mut self,
        ui: &mut egui::Ui,
        (i, quiz): (usize, &Quiz),
        view: &View,
        requests: &mut Requests,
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
                        .add(
                            egui::Button::new("Aperçu côté élève").fill(theme::selected_fill(dark)),
                        )
                        .clicked()
                    {
                        requests.preview = Some(i);
                    }
                    self.quiz_folder_choice(ui, (i, quiz), &view.folders);
                    self.quiz_shuffles(ui, (i, quiz));
                    self.session_button(ui, (i, quiz));
                });
                self.session_results(ui, (i, quiz), view.students.len());
                if self.rallye.preview.as_ref().is_some_and(|p| p.quiz == i) {
                    ui.separator();
                    self.quiz_preview(ui, quiz, requests);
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
        let limit = |n: f64, unit: &str| {
            if n == 0.0 {
                "sans limite".to_owned()
            } else {
                format!("{n} {unit}")
            }
        };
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
                        .custom_formatter(|n, _| limit(n, "min")),
                )
                .on_hover_text("Glissez ou cliquez pour saisir. 0 = sans limite.")
                .changed();
            ui.label("Par question");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut per_question)
                        .range(0..=600)
                        .speed(0.5)
                        .custom_formatter(|n, _| limit(n, "s")),
                )
                .on_hover_text("Glissez ou cliquez pour saisir. 0 = sans limite.")
                .changed();
        });
        ui.label(
            RichText::new(rallye::timer_hint(minutes, per_question, quiz))
                .size(12.0)
                .color(theme::muted(dark)),
        );
        if changed {
            if let Some(target) = self.current_mut().and_then(|c| c.quizzes.get_mut(i)) {
                target.timer_seconds = minutes * 60;
                target.question_seconds = per_question;
            }
            save(&self.data);
            self.sync_portal(true);
        }
    }

    fn quiz_folder_choice(
        &mut self,
        ui: &mut egui::Ui,
        (i, quiz): (usize, &Quiz),
        folders: &[String],
    ) {
        let current = quiz
            .folder
            .clone()
            .unwrap_or_else(|| rallye::NO_FOLDER.into());
        let mut choice = current.clone();
        egui::ComboBox::from_id_salt(format!("quiz_folder_{i}"))
            .selected_text(format!("Dossier : {choice}"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, rallye::NO_FOLDER.into(), rallye::NO_FOLDER);
                for folder in folders {
                    ui.selectable_value(&mut choice, folder.clone(), folder);
                }
            });
        if choice == current {
            return;
        }
        self.push_undo_snapshot();
        if let Some(item) = self.current_mut().and_then(|c| c.quizzes.get_mut(i)) {
            item.folder = rallye::folder_choice(&choice);
        }
        save(&self.data);
        self.toast(format!("QCM déplacé dans « {choice} »."));
    }

    fn quiz_shuffles(&mut self, ui: &mut egui::Ui, (i, quiz): (usize, &Quiz)) {
        let mut questions = quiz.shuffle_questions;
        let mut answers = quiz.shuffle_answers;
        toggle(ui, &mut questions, "Mélanger questions");
        toggle(ui, &mut answers, "Mélanger réponses");
        if (questions, answers) == (quiz.shuffle_questions, quiz.shuffle_answers) {
            return;
        }
        self.push_undo_snapshot();
        if let Some(target) = self.current_mut().and_then(|c| c.quizzes.get_mut(i)) {
            target.shuffle_questions = questions;
            target.shuffle_answers = answers;
        }
        save(&self.data);
        self.sync_portal(true);
    }

    /// « Lancer en classe (session minutée) » ou « Terminer la session ».
    fn session_button(&mut self, ui: &mut egui::Ui, (i, quiz): (usize, &Quiz)) {
        let active = quiz.sessions.iter().find(|s| s.active);
        let label = if active.is_some() {
            "Terminer la session"
        } else {
            "Lancer en classe (session minutée)"
        };
        if !ui.button(label).clicked() {
            return;
        }
        if let Some(session) = active {
            self.quiz_session_code = session.code.clone();
            let code = session.code.clone();
            self.stop_quiz_session(i, &code);
            self.toast("Session fermée. Les résultats reçus sont conservés ci-dessous.");
        } else {
            self.server_error = None;
            self.qr_texture = None;
            match self.launch_quiz_server(i) {
                Ok(address) => self.toast(format!(
                    "Session lancée : {address} — Code {}",
                    self.quiz_session_code
                )),
                Err(message) => self.server_error = Some(message),
            }
        }
    }

    /// Adresse et code de la session en classe, résultats reçus, réussite par question.
    fn session_results(&mut self, ui: &mut egui::Ui, (i, quiz): (usize, &Quiz), students: usize) {
        let dark = ui.visuals().dark_mode;
        let active = quiz.sessions.iter().find(|s| s.active);
        if active.is_some()
            && let Some(address) = &self.server_address
        {
            ui.label(
                RichText::new(format!(
                    "Adresse élève : {address} • Code : {}",
                    self.quiz_session_code
                ))
                .family(theme::bold())
                .color(GREEN),
            );
            if self.qr_texture.is_none() {
                self.qr_texture = draw_qr(ui.ctx(), address);
            }
            if let Some(qr) = &self.qr_texture {
                ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(120.0)));
            }
        }
        if let Some(error) = &self.server_error {
            ui.label(RichText::new(error).color(Color32::from_rgb(190, 67, 67)));
        }
        if let Some(session) = quiz
            .sessions
            .iter()
            .rev()
            .find(|s| s.code == self.quiz_session_code)
        {
            ui.label(
                RichText::new(format!(
                    "Résultats reçus : {} / {students}",
                    session.results.len()
                ))
                .family(theme::bold())
                .color(theme::accent(dark)),
            );
            ui.horizontal_wrapped(|ui| {
                for result in &session.results {
                    ui.label(format!(
                        "{} : {}/{}",
                        result.student,
                        result.score,
                        quiz.questions.len()
                    ));
                }
            });
            if !session.results.is_empty() && ui.button("Importer les notes au carnet").clicked() {
                self.push_undo_snapshot();
                self.import_quiz_results(i);
            }
            for (n, counts) in session.question_stats.iter().enumerate() {
                let total = counts.iter().sum::<usize>();
                let correct = quiz
                    .questions
                    .get(n)
                    .map(rallye::expected_answers)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|choice| counts.get(*choice))
                    .sum::<usize>();
                ui.label(format!(
                    "Q{} : {total} réponse(s), {correct} correcte(s)",
                    n + 1
                ));
            }
        }
        if let Some(session) = active {
            ui.separator();
            ui.label(
                RichText::new("Session en classe active")
                    .family(theme::bold())
                    .color(GREEN),
            );
            ui.label(
                RichText::new(format!(
                    "À communiquer à la classe : {}",
                    self.server_address
                        .as_deref()
                        .unwrap_or("URL locale indisponible")
                ))
                .size(13.0)
                .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(format!("Code d’accès : {}", session.code))
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::accent(dark)),
            );
            ui.label(
                RichText::new(
                    "Les élèves ouvrent l’adresse dans leur navigateur, sur le même réseau que cet ordinateur.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
        }
    }

    /// Une question à la fois, comme l'élève la verra, puis le résultat.
    fn quiz_preview(&mut self, ui: &mut egui::Ui, quiz: &Quiz, requests: &mut Requests) {
        let dark = ui.visuals().dark_mode;
        let Some(preview) = self.rallye.preview.as_mut() else {
            return;
        };
        if let Some((score, total)) = preview.result {
            ui.label(
                RichText::new(format!(
                    "Résultat : {score} bonne(s) réponse(s) sur {total}."
                ))
                .size(16.0)
                .family(theme::bold())
                .color(GREEN),
            );
            if ui.button("Recommencer l’aperçu").clicked() {
                requests.preview = Some(preview.quiz);
            }
            return;
        }
        let Some(question) = quiz.questions.get(preview.step) else {
            return;
        };
        ui.label(
            RichText::new(format!(
                "Question {} sur {}",
                preview.step + 1,
                quiz.questions.len()
            ))
            .color(theme::accent(dark)),
        );
        ui.label(
            RichText::new(&question.prompt)
                .size(16.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        let multiple = rallye::expected_answers(question).len() > 1;
        let selected = preview.current();
        for (choice, text) in question.choices.iter().enumerate() {
            let mut on = selected.contains(&choice);
            if multiple {
                if toggle(ui, &mut on, text).changed() {
                    if on {
                        selected.push(choice);
                    } else {
                        selected.retain(|n| *n != choice);
                    }
                }
            } else if ui.radio(on, text).clicked() {
                *selected = vec![choice];
            }
        }
        let ready = !selected.is_empty();
        if ui
            .add_enabled(
                ready,
                egui::Button::new("Valider la réponse  →")
                    .fill(theme::accent(dark))
                    .corner_radius(9),
            )
            .clicked()
        {
            preview.validate(quiz);
        }
    }
}
