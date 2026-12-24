//! Formulaire « Créer un QCM » : titre, réglages, questions ajoutées une à une.

use super::*;

pub(super) struct QuizForm {
    title: String,
    shuffle_questions: bool,
    shuffle_answers: bool,
    /// Temps total, en minutes (virgule acceptée).
    timer: String,
    /// Temps par question, en secondes.
    question_timer: String,
    /// Question en cours de saisie.
    prompt: String,
    choices: [String; 4],
    correct: [bool; 4],
    /// Questions déjà ajoutées au brouillon.
    questions: Vec<Question>,
}

impl Default for QuizForm {
    fn default() -> Self {
        Self {
            title: String::new(),
            shuffle_questions: false,
            shuffle_answers: false,
            timer: "0".into(),
            question_timer: "0".into(),
            prompt: String::new(),
            choices: Default::default(),
            correct: [false; 4],
            questions: vec![],
        }
    }
}

impl QuizForm {
    /// Ajoute la question saisie au brouillon et vide les champs.
    fn add_question(&mut self) -> bool {
        let Some(question) = rallye::draft_question(&self.prompt, &self.choices, self.correct)
        else {
            return false;
        };
        self.questions.push(question);
        self.prompt.clear();
        self.choices = Default::default();
        self.correct = [false; 4];
        true
    }

    /// Le QCM à enregistrer, fermé aux élèves, rangé dans `folder`.
    fn quiz(&self, folder: Option<String>, students: usize) -> Option<Quiz> {
        let title = self.title.trim().to_owned();
        if title.is_empty() || self.questions.is_empty() {
            return None;
        }
        Some(Quiz {
            title,
            questions: self.questions.clone(),
            responses: vec![None; students],
            folder,
            shuffle_questions: self.shuffle_questions,
            shuffle_answers: self.shuffle_answers,
            timer_seconds: rallye::minutes_to_seconds(&self.timer),
            question_seconds: self.question_timer.trim().parse::<u32>().unwrap_or(0),
            ..Default::default()
        })
    }
}

/// Boutons du formulaire.
enum FormAction {
    Add,
    RemoveLast,
    Save,
    Cancel,
}

impl ClasseFacileApp {
    pub(super) fn begin_new_quiz(&mut self) {
        self.rallye.form = Some(QuizForm::default());
    }

    pub(super) fn quiz_form_card(&mut self, ui: &mut egui::Ui) {
        let Some(form) = self.rallye.form.as_mut() else {
            return;
        };
        let mut action = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            let dark = ui.visuals().dark_mode;
            ui.label(
                RichText::new("Créer un QCM")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(8.0);
            ui.label("Titre du questionnaire");
            ui.add(
                egui::TextEdit::singleline(&mut form.title)
                    .margin(widgets::FIELD)
                    .hint_text("Ex. Révision sur les fractions"),
            );
            ui.horizontal(|ui| {
                toggle(
                    ui,
                    &mut form.shuffle_questions,
                    "Mélanger l’ordre des questions",
                );
                toggle(ui, &mut form.shuffle_answers, "Mélanger les réponses");
                ui.label("Temps total (min)");
                ui.add(
                    egui::TextEdit::singleline(&mut form.timer)
                        .margin(widgets::FIELD)
                        .desired_width(48.0),
                )
                .on_hover_text("0 = sans limite");
                ui.label("Par question (s)");
                ui.add(
                    egui::TextEdit::singleline(&mut form.question_timer)
                        .margin(widgets::FIELD)
                        .desired_width(48.0),
                )
                .on_hover_text("0 = sans limite");
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Questions ajoutées : {}", form.questions.len()))
                        .family(theme::bold())
                        .color(theme::accent(dark)),
                );
            });
            ui.separator();
            ui.label("Question");
            ui.add(
                egui::TextEdit::multiline(&mut form.prompt)
                    .margin(widgets::FIELD)
                    .hint_text("Écrivez votre question ici…")
                    .desired_rows(2),
            );
            for i in 0..4 {
                ui.horizontal(|ui| {
                    toggle(ui, &mut form.correct[i], "Bonne réponse");
                    ui.label(format!("Réponse {}", i + 1));
                    ui.add(
                        egui::TextEdit::singleline(&mut form.choices[i])
                            .margin(widgets::FIELD)
                            .hint_text("Proposition de réponse"),
                    );
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Ajouter cette question").clicked() {
                    action = Some(FormAction::Add);
                }
                if ui.button("Retirer la dernière question").clicked() {
                    action = Some(FormAction::RemoveLast);
                }
                let save = egui::Button::new(
                    RichText::new("Enregistrer le QCM")
                        .family(theme::bold())
                        .color(Color32::WHITE),
                )
                .fill(GREEN)
                .corner_radius(10);
                if ui.add(save).clicked() {
                    action = Some(FormAction::Save);
                }
                if ui.button("Annuler").clicked() {
                    action = Some(FormAction::Cancel);
                }
            });
            ui.add_space(8.0);
            for (i, q) in form.questions.iter().enumerate() {
                ui.label(format!("{}. {}", i + 1, q.prompt));
            }
        });
        match action {
            Some(FormAction::Add) => self.add_draft_question(),
            Some(FormAction::RemoveLast) => {
                if let Some(form) = self.rallye.form.as_mut() {
                    form.questions.pop();
                }
            }
            Some(FormAction::Save) => self.save_new_quiz(),
            Some(FormAction::Cancel) => self.rallye.form = None,
            None => {}
        }
    }

    fn add_draft_question(&mut self) {
        if self
            .rallye
            .form
            .as_mut()
            .is_some_and(QuizForm::add_question)
        {
            self.toast("Question ajoutée au brouillon.");
        } else {
            self.toast("Complétez la question et les quatre réponses, et cochez au moins une bonne réponse.");
        }
    }

    fn save_new_quiz(&mut self) {
        let folder = rallye::folder_choice(&self.rallye.folder);
        let students = self.current().map(|c| c.students.len()).unwrap_or(0);
        let Some(quiz) = self
            .rallye
            .form
            .as_ref()
            .and_then(|form| form.quiz(folder, students))
        else {
            self.toast("Ajoutez un titre et au moins une question.");
            return;
        };
        self.push_undo_snapshot();
        if let Some(c) = self.current_mut() {
            c.quizzes.push(quiz);
        }
        // Identifiant attribué tout de suite : deux QCM créés avant la
        // première ouverture du portail ne se confondent plus.
        ensure_portal_ids(&mut self.data);
        save(&self.data);
        self.rallye.form = None;
        self.toast("QCM enregistré. Vous pouvez le tester en mode aperçu.");
    }
}
