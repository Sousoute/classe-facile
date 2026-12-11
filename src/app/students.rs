use super::*;
use std::path::Path;

impl ClasseFacileApp {
    /// Change l'ordre des élèves (toutes les classes) et l'enregistre.
    pub(crate) fn set_student_order(&mut self, order: StudentOrder) {
        self.push_undo_snapshot();
        self.data.student_order = order;
        self.resort_students();
        save(&self.data);
    }

    /// Range les élèves selon l'ordre choisi. Les saisies en cours, rangées
    /// par position (notes d'une évaluation, appréciations), suivent leur
    /// élève ; les choix par position (fiche ouverte, suppression) sont
    /// abandonnés.
    pub(crate) fn resort_students(&mut self) {
        let ids = |app: &Self| -> Vec<u64> {
            app.current()
                .map(|c| c.students.iter().map(|s| s.id).collect())
                .unwrap_or_default()
        };
        let before = ids(self);
        self.data.sort_students();
        let after = ids(self);
        if before == after {
            return;
        }
        let follow = |buffer: &mut Vec<String>| {
            if buffer.len() == before.len() {
                let old = std::mem::take(buffer);
                *buffer = after
                    .iter()
                    .map(|id| {
                        before
                            .iter()
                            .position(|b| b == id)
                            .map(|i| old[i].clone())
                            .unwrap_or_default()
                    })
                    .collect();
            }
        };
        follow(&mut self.grade_scores);
        follow(&mut self.edit_grade_scores);
        follow(&mut self.appreciation_texts);
        self.appreciation_student = before
            .get(self.appreciation_student)
            .and_then(|id| after.iter().position(|a| a == id))
            .unwrap_or(0);
        self.edit_student = None;
        self.student_delete_pending = None;
        self.erase_student_pending = None;
        if self.selected_student != Some(usize::MAX) {
            self.selected_student = None;
        }
    }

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
                    .hint_text("Rechercher un élève…")
                    .vertical_align(egui::Align::Center)
                    .margin(egui::Margin::symmetric(10, 4)),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("+  Ajouter un élève")
                            .family(theme::bold())
                            .color(Color32::WHITE),
                    )
                    .fill(theme::accent(ui.visuals().dark_mode))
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
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Trier par").color(theme::muted(ui.visuals().dark_mode)));
            let current = self.data.student_order;
            let mut chosen = current;
            for (order, label, hint) in [
                (
                    StudentOrder::LastName,
                    "Nom",
                    "Par nom de famille : MARTIN Léa, comme dans Pronote",
                ),
                (StudentOrder::FirstName, "Prénom", "Par prénom : Léa Martin"),
                (
                    StudentOrder::Added,
                    "Ordre d’ajout",
                    "Dans l’ordre où les élèves ont été ajoutés",
                ),
            ] {
                if ui
                    .selectable_label(current == order, label)
                    .on_hover_text(hint)
                    .clicked()
                {
                    chosen = order;
                }
            }
            if chosen != current {
                self.set_student_order(chosen);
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
                    .color(theme::text(ui.visuals().dark_mode)),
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
                        .color(theme::muted(ui.visuals().dark_mode)),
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
                                .color(theme::text(ui.visuals().dark_mode)),
                        );
                        ui.label(
                            RichText::new("Stockée sur cet ordinateur.")
                                .size(12.0)
                                .color(theme::muted(ui.visuals().dark_mode)),
                        );
                        if ui.button("📷 Choisir une photo…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Images", &crate::media::IMAGE_EXTENSIONS)
                                .pick_file()
                            {
                                match crate::media::store_photo(&path) {
                                    Ok(stored) => {
                                        self.draft.photo = Some(stored);
                                        self.textures.clear();
                                    }
                                    Err(error) => self.toast(format!("Photo refusée : {error}.")),
                                }
                            }
                        }
                    });
                });
                ui.add_space(14.0);
                self.student_comment_and_lsu(ui);
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Enregistrer l’élève")
                                    .family(theme::bold())
                                    .color(Color32::WHITE),
                            )
                            .fill(theme::accent(ui.visuals().dark_mode))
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
                            let comment = self.draft.comment.trim().to_owned();
                            let lsu = self.draft.lsu.clone();
                            let bulletins = self.draft.bulletins.clone();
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
                                    student.comment = comment;
                                    student.lsu = lsu;
                                    student.bulletins = bulletins;
                                } else {
                                    c.students.push(Student {
                                        id: new_id,
                                        first,
                                        last,
                                        photo,
                                        access_code: generate_access_code(),
                                        spoken,
                                        comment,
                                        lsu,
                                        bulletins,
                                        national: Vec::new(),
                                    });
                                }
                            }
                            // Un élève ajouté ou renommé prend sa place dans l'ordre choisi.
                            self.resort_students();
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
                    .map(|(i, s)| (i, s.clone()))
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
                        .color(theme::text(ui.visuals().dark_mode)),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new("Ajoutez votre premier élève pour commencer.")
                            .color(theme::muted(ui.visuals().dark_mode)),
                    );
                });
            });
        }
        let order = self.data.student_order;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, student) in students {
                let student_id = student.id;
                let display = student.display_name(order);
                let Student {
                    first,
                    last,
                    photo,
                    spoken,
                    comment,
                    lsu,
                    bulletins,
                    ..
                } = student;
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        self.show_photo(ui, photo.as_deref(), 58.0);
                        ui.add_space(10.0);
                        // Place gardée à droite pour les boutons (Modifier, Supprimer, LSU).
                        let buttons = 230.0 + if lsu.is_empty() { 0.0 } else { 78.0 } + 130.0;
                        let text_width = (ui.available_width() - buttons).max(120.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(text_width);
                            ui.label(
                                RichText::new(&display)
                                    .size(16.0)
                                    .family(theme::bold())
                                    .color(theme::text(ui.visuals().dark_mode)),
                            );
                            let note = comment.lines().find(|l| !l.trim().is_empty());
                            match note {
                                Some(line) => {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line.trim())
                                                .size(12.5)
                                                .color(theme::muted(ui.visuals().dark_mode)),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&comment);
                                }
                                None => {
                                    ui.label(
                                        RichText::new("Pas de commentaire")
                                            .size(12.0)
                                            .color(theme::muted(ui.visuals().dark_mode)),
                                    );
                                }
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✏ Modifier").clicked() {
                                self.draft = StudentDraft {
                                    first: first.clone(),
                                    last: last.clone(),
                                    photo: photo.clone(),
                                    spoken: spoken.clone(),
                                    comment: comment.clone(),
                                    lsu: lsu.clone(),
                                    bulletins: bulletins.clone(),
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
                            let borrowed: Vec<String> = self
                                .data
                                .library
                                .loans_of_student(student_id)
                                .map(|loan| {
                                    let title = self
                                        .data
                                        .library
                                        .book(loan.book_id)
                                        .map_or("Livre", |b| b.title.as_str());
                                    format!(
                                        "{title} — à rendre le {}",
                                        crate::library::display_date(&loan.due)
                                    )
                                })
                                .collect();
                            if !borrowed.is_empty() {
                                let dark = ui.visuals().dark_mode;
                                let n = borrowed.len();
                                ui.label(
                                    RichText::new(format!(
                                        " {n} livre{} emprunté{} ",
                                        if n > 1 { "s" } else { "" },
                                        if n > 1 { "s" } else { "" }
                                    ))
                                    .size(12.0)
                                    .color(theme::warn_text(dark))
                                    .background_color(theme::warn_fill(dark)),
                                )
                                .on_hover_text(borrowed.join("\n"));
                            }
                            if let Some(file) = lsu.last() {
                                let exists = Path::new(&file.path).is_file();
                                let button = ui.add_enabled(
                                    exists,
                                    egui::Button::new(
                                        RichText::new("LSU")
                                            .color(theme::accent_text(ui.visuals().dark_mode)),
                                    )
                                    .fill(theme::selected_fill(ui.visuals().dark_mode)),
                                );
                                if button
                                    .on_hover_text(format!(
                                        "Ouvrir le livret scolaire « {} »",
                                        file.name
                                    ))
                                    .on_disabled_hover_text(
                                        "Fichier introuvable sur cet ordinateur.",
                                    )
                                    .clicked()
                                {
                                    crate::desktop::open_with_system(&file.path);
                                }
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

impl ClasseFacileApp {
    /// Fiche élève : commentaire libre et LSU joints (un PDF par période).
    fn student_comment_and_lsu(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Commentaire")
                .family(theme::bold())
                .color(theme::text(ui.visuals().dark_mode)),
        );
        ui.add(
            egui::TextEdit::multiline(&mut self.draft.comment)
                .hint_text("Points d’appui, besoins, aménagements, échanges avec la famille…")
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
        ui.label(
            RichText::new("Visible seulement ici, jamais sur le portail des élèves.")
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
        );
        ui.add_space(14.0);
        ui.label(
            RichText::new("Livret scolaire (LSU)")
                .family(theme::bold())
                .color(theme::text(ui.visuals().dark_mode)),
        );
        ui.label(
            RichText::new("Le dossier de tous ses bilans depuis le CP, en un seul PDF.")
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
        );
        let mut remove = None;
        for (index, file) in self.draft.lsu.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&file.name).color(theme::text(dark)));
                let exists = Path::new(&file.path).is_file();
                if ui
                    .add_enabled(exists, egui::Button::new("Ouvrir"))
                    .on_disabled_hover_text("Fichier introuvable sur cet ordinateur.")
                    .clicked()
                {
                    crate::desktop::open_with_system(&file.path);
                }
                if ui.button("Retirer").clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.draft.lsu.remove(index);
        }
        ui.horizontal(|ui| {
            let label = if self.draft.lsu.is_empty() {
                "Joindre le LSU (PDF)…"
            } else {
                "Remplacer le LSU…"
            };
            if ui.button(label).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf", "PDF"])
                    .pick_file()
            {
                let student_id = self
                    .edit_student
                    .and_then(|i| self.current().and_then(|c| c.students.get(i)))
                    .map_or(self.data.next_student_id, |s| s.id);
                match crate::media::store_lsu(&path, student_id) {
                    Ok(stored) => {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "LSU.pdf".into());
                        attach_lsu(
                            &mut self.draft.lsu,
                            LsuFile {
                                period: String::new(),
                                path: stored,
                                name,
                            },
                        );
                        self.toast("LSU joint : il sera gardé à l’enregistrement de la fiche.");
                    }
                    Err(error) => self.toast(format!("PDF refusé : {error}.")),
                }
            }
        });
        ui.label(
            RichText::new(
                "Le PDF est recopié dans le dossier de Classe Facile : vous pouvez supprimer ou déplacer l’original.",
            )
            .size(12.0)
            .color(theme::muted(ui.visuals().dark_mode)),
        );
        ui.add_space(14.0);
        self.student_bulletins(ui);
    }

    /// Les trois bulletins de l'année, dont les moyennes sont lues pour la
    /// page « Réunion parents ».
    fn student_bulletins(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Bulletins de l’année")
                .family(theme::bold())
                .color(theme::text(ui.visuals().dark_mode)),
        );
        ui.label(
            RichText::new(
                "Les moyennes de chaque matière sont lues dans le PDF pour le graphique de la page « Réunion parents ».",
            )
            .size(12.0)
            .color(theme::muted(ui.visuals().dark_mode)),
        );
        let student_id = self
            .edit_student
            .and_then(|i| self.current().and_then(|c| c.students.get(i)))
            .map_or(self.data.next_student_id, |s| s.id);
        let mut remove = None;
        let mut pick = None;
        egui::Grid::new("student_bulletins")
            .num_columns(4)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                for period in crate::bulletin::PERIODS {
                    ui.label(RichText::new(period).family(theme::bold()));
                    match crate::bulletin::find(&self.draft.bulletins, period) {
                        Some(b) => {
                            ui.label(
                                RichText::new(format!(
                                    "{} — {} matière{} lue{}",
                                    b.name,
                                    b.subjects.len(),
                                    if b.subjects.len() > 1 { "s" } else { "" },
                                    if b.subjects.len() > 1 { "s" } else { "" },
                                ))
                                .color(theme::text(dark)),
                            );
                            ui.horizontal(|ui| {
                                let exists = Path::new(&b.path).is_file();
                                if ui
                                    .add_enabled(exists, egui::Button::new("Ouvrir"))
                                    .on_disabled_hover_text(
                                        "Fichier introuvable sur cet ordinateur.",
                                    )
                                    .clicked()
                                {
                                    crate::desktop::open_with_system(&b.path);
                                }
                                if ui.button("Remplacer…").clicked() {
                                    pick = Some(period);
                                }
                                if ui.button("Retirer").clicked() {
                                    remove = Some(period);
                                }
                            });
                        }
                        None => {
                            ui.label(
                                RichText::new("—").color(theme::muted(ui.visuals().dark_mode)),
                            );
                            if ui.button("Joindre le bulletin (PDF)…").clicked() {
                                pick = Some(period);
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        if let Some(period) = remove {
            self.draft.bulletins.retain(|b| b.period != period);
        }
        if let Some(period) = pick
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf", "PDF"])
                .pick_file()
        {
            match self.read_bulletin(&path, student_id, period) {
                Ok(bulletin) => {
                    self.toast(bulletin_summary(&bulletin));
                    crate::bulletin::attach(&mut self.draft.bulletins, bulletin);
                }
                Err(error) => self.toast(format!("PDF refusé : {error}.")),
            }
        }
    }

    /// Recopie le PDF et lit ses moyennes. Un PDF sans texte est gardé quand
    /// même : les moyennes se saisissent alors à la main.
    pub(crate) fn read_bulletin(
        &mut self,
        path: &Path,
        student_id: u64,
        period: &str,
    ) -> Result<crate::bulletin::Bulletin, String> {
        let stored = crate::media::store_bulletin(path, student_id)?;
        let parsed = crate::bulletin::read_pdf(path).unwrap_or_default();
        Ok(crate::bulletin::Bulletin {
            period: period.to_owned(),
            path: stored,
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "bulletin.pdf".into()),
            subjects: parsed.subjects,
            general: parsed.general,
            class_general: parsed.class_general,
            summary: parsed.summary,
            mention: parsed.mention,
            attendance: parsed.attendance,
        })
    }
}

pub(crate) fn bulletin_summary(b: &crate::bulletin::Bulletin) -> String {
    match b.subjects.len() {
        0 => format!(
            "{} joint, mais aucune moyenne n’a pu y être lue (bulletin scanné ?) : saisissez-les dans « Réunion parents ».",
            b.period
        ),
        n => format!(
            "{} joint : {n} matières lues{}. Vérifiez-les dans « Réunion parents ».",
            b.period,
            b.general
                .map(|g| format!(", moyenne générale {}", crate::model::format_score(g)))
                .unwrap_or_default()
        ),
    }
}
