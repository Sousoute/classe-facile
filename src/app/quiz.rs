use super::*;

impl ClasseFacileApp {
    pub(crate) fn quiz_page(&mut self, ui: &mut egui::Ui) {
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
        self.portal_card(ui);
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
                                    id: 0,
                                    portal: false,
                                    attempts: vec![],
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
                        .map(|quiz| quiz.shareable())
                    {
                        Some(mut quiz) => {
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
        ui.vertical(|ui| {
            for (i, quiz) in quizzes.iter().enumerate().rev().filter(|(_, quiz)| folder_filter == "Tous les QCM" || quiz.folder.as_deref() == Some(folder_filter.as_str())) {
                Self::card(ui, |ui| {
                    ui.vertical(|ui| {
                    ui.vertical(|ui| {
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
                        ui.horizontal_wrapped(|ui| {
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
                    ui.separator();
                    self.portal_quiz_controls(ui, i, quiz);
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
}
