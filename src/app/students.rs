use super::*;

impl ClasseFacileApp {
    pub(crate) fn students_page(&mut self, ui: &mut egui::Ui) {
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
                    .hint_text("Rechercher un élève…"),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("+  Ajouter un élève")
                            .family(theme::bold())
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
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
                    .family(theme::bold())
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
                    ui.add_space(8.0);
                    ui.label("Prononciation du prénom (facultatif)");
                    ui.horizontal(|ui| {
                        let listen = 96.0;
                        ui.add_sized(
                            [ui.available_width() - listen - 8.0, 38.0],
                            egui::TextEdit::singleline(&mut self.draft.spoken)
                                .hint_text("Écrire le prénom comme il se dit, ex. « Soukaïna »"),
                        );
                        let text = voice::spoken_name(&self.draft.first, &self.draft.spoken);
                        if ui
                            .add_enabled(
                                self.voice.available() && !text.is_empty(),
                                egui::Button::new("Écouter").min_size(Vec2::new(listen, 38.0)),
                            )
                            .on_disabled_hover_text("La voix n’est pas disponible sur cet ordinateur.")
                            .clicked()
                        {
                            self.voice.say(&text);
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Si la voix écorche le prénom, écrivez-le ici tel qu’il se prononce. Ce n’est jamais affiché.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let draft_photo = self.draft.photo.clone();
                    self.show_photo(ui, draft_photo.as_deref(), 64.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Photo de l’élève")
                                .family(theme::bold())
                                .color(INK),
                        );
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
                                    .family(theme::bold())
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT)
                            .corner_radius(10),
                        )
                        .clicked()
                    {
                        let first = self.draft.first.trim().to_owned();
                        let last = self.draft.last.trim().to_owned();
                        if !first.is_empty() && !last.is_empty() {
                            self.push_undo_snapshot();
                            let photo = self.draft.photo.clone();
                            let spoken = self.draft.spoken.trim().to_owned();
                            let edit_index = self.edit_student;
                            let new_id = self.data.next_student_id;
                            self.data.next_student_id = self.data.next_student_id.saturating_add(1);
                            if let Some(c) = self.current_mut() {
                                if let Some(index) = edit_index.filter(|i| *i < c.students.len()) {
                                    let student = &mut c.students[index];
                                    student.first = first;
                                    student.last = last;
                                    student.photo = photo;
                                    student.spoken = spoken;
                                } else {
                                    c.students.push(Student {
                                        id: new_id,
                                        first,
                                        last,
                                        photo,
                                        access_code: generate_access_code(),
                                        spoken,
                                    });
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
                    .map(|(i, s)| {
                        (
                            i,
                            s.first.clone(),
                            s.last.clone(),
                            s.photo.clone(),
                            s.spoken.clone(),
                        )
                    })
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
                        .family(theme::bold())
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
            for (id, first, last, photo, spoken) in students {
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        self.show_photo(ui, photo.as_deref(), 58.0);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("{first} {last}"))
                                    .size(16.0)
                                    .family(theme::bold())
                                    .color(INK),
                            );
                            ui.label(RichText::new("Élève").size(12.0).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✏ Modifier").clicked() {
                                self.draft = StudentDraft {
                                    first: first.clone(),
                                    last: last.clone(),
                                    photo: photo.clone(),
                                    spoken: spoken.clone(),
                                };
                                self.edit_student = Some(id);
                                self.student_form_edit = true;
                                self.grade_message.clear();
                                self.selected_student = Some(usize::MAX);
                            }
                            if ui
                                .button("×  Supprimer")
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
}
