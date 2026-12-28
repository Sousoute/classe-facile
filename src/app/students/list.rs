//! Recherche, tri, liste des élèves et confirmation de suppression.

use super::*;

impl ClasseFacileApp {
    pub(super) fn students_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [ui.available_width().min(320.0), 38.0],
                egui::TextEdit::singleline(&mut self.students.search)
                    .hint_text("Rechercher un élève…")
                    .vertical_align(egui::Align::Center)
                    .margin(egui::Margin::symmetric(10, 4)),
            );
            if Self::accent_button(ui, "+  Ajouter un élève") {
                self.students.form = Some(StudentForm {
                    editing: None,
                    draft: StudentDraft::default(),
                    message: String::new(),
                });
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Trier par").color(theme::muted(ui.visuals().dark_mode)));
            let current = self.data.student_order;
            let mut chosen = current;
            let orders = [
                StudentOrder::LastName,
                StudentOrder::FirstName,
                StudentOrder::Added,
            ];
            let selected = orders.iter().position(|o| *o == current).unwrap_or(0);
            if let Some(i) = widgets::segmented(ui, &["Nom", "Prénom", "Ordre d’ajout"], selected)
            {
                chosen = orders[i];
            }
            if chosen != current {
                self.set_student_order(chosen);
            }
        });
    }

    pub(super) fn student_list(&mut self, ui: &mut egui::Ui) {
        let q = self.students.search.to_lowercase();
        let students = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .filter(|s| {
                        format!("{} {}", s.first, s.last)
                            .to_lowercase()
                            .contains(&q)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if students.is_empty() && self.students.form.is_none() {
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
        if students.is_empty() {
            return;
        }
        let dark = ui.visuals().dark_mode;
        ui.spacing_mut().item_spacing.y = 0.0;
        for student in &students {
            let (area, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), egui::Sense::hover());
            ui.painter().hline(
                area.x_range(),
                area.top() + 0.5,
                Stroke::new(1.0, theme::border(dark)),
            );
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(student.id)
                    .max_rect(area)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            self.student_row(&mut row, student, order);
        }
    }

    fn student_row(&mut self, ui: &mut egui::Ui, student: &Student, order: StudentOrder) {
        self.show_photo(ui, student.photo.as_deref(), 40.0);
        ui.add_space(6.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let more = widgets::icon_button(ui, Icon::More, "Autres actions");
            widgets::menu(&more, 200.0, |ui| {
                if ui
                    .button("Supprimer la fiche…")
                    .on_hover_text("Supprimer l’élève, ses notes et sa place")
                    .clicked()
                {
                    self.students.delete_pending = Some(student.id);
                }
            });
            if widgets::text_action(ui, "Modifier", 14.0).clicked() {
                self.students.form = Some(StudentForm {
                    editing: Some(student.id),
                    draft: StudentDraft::of(student),
                    message: String::new(),
                });
            }
            if self
                .current()
                .is_some_and(|c| self.roster.has_left(c, student))
            {
                ui.label(
                    RichText::new(" Plus dans la liste ")
                        .size(12.0)
                        .color(theme::warn_text(self.dark_theme))
                        .background_color(theme::warn_fill(self.dark_theme)),
                )
                .on_hover_text(
                    "La liste du collège ne le place plus dans cette classe. Ses notes \
                     restent ici tant que vous ne supprimez pas sa fiche.",
                );
            }
            if let Some(code) = self.roster.code(student) {
                ui.label(
                    RichText::new(code)
                        .size(13.0)
                        .color(theme::muted(self.dark_theme)),
                );
            }
            if self.data.french {
                self.borrowed_badge(ui, student.id);
            }
            if let Some(file) = student.lsu.last() {
                let exists = Path::new(&file.path).is_file();
                let button = ui.add_enabled(exists, egui::Button::new("LSU"));
                if button
                    .on_hover_text(format!("Ouvrir le livret scolaire « {} »", file.name))
                    .on_disabled_hover_text("Fichier introuvable sur cet ordinateur.")
                    .clicked()
                {
                    crate::desktop::open_with_system(&file.path);
                }
            }
            name_and_comment(ui, student, order);
        });
    }

    /// Pastille « 2 livres empruntés », titres et dates au survol.
    fn borrowed_badge(&self, ui: &mut egui::Ui, student_id: u64) {
        let library = &self.data.library;
        let borrowed: Vec<String> = library
            .loans_of_student(student_id)
            .map(|loan| {
                let title = library
                    .book(loan.book_id)
                    .map_or("Livre", |b| b.title.as_str());
                format!(
                    "{title} — à rendre le {}",
                    crate::library::display_date(&loan.due)
                )
            })
            .collect();
        if borrowed.is_empty() {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let n = borrowed.len();
        let s = if n > 1 { "s" } else { "" };
        ui.label(
            RichText::new(format!(" {n} livre{s} emprunté{s} "))
                .size(12.0)
                .color(theme::warn_text(dark))
                .background_color(theme::warn_fill(dark)),
        )
        .on_hover_text(borrowed.join("\n"));
    }

    /// Fenêtre de confirmation ; l'élève est retrouvé par son identifiant.
    pub(super) fn student_delete_window(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.students.delete_pending else {
            return;
        };
        let order = self.data.student_order;
        let Some(name) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == id))
            .map(|s| s.display_name(order))
        else {
            self.students.delete_pending = None;
            return;
        };
        let text = "Sa fiche, ses notes et sa place seront supprimées. \
                    Ctrl+Z permet de revenir en arrière.";
        let title = format!("Supprimer {name} ?");
        let answer = widgets::confirm(ui.ctx(), &title, text, "Supprimer");
        if answer == Some(false) {
            self.students.delete_pending = None;
        }
        if answer == Some(true) {
            self.students.delete_pending = None;
            self.push_undo_snapshot();
            if let Some(c) = self.current_mut()
                && let Some(index) = c.students.iter().position(|s| s.id == id)
            {
                remove_student_records(c, index, false);
            }
            if self
                .students
                .form
                .as_ref()
                .is_some_and(|f| f.editing == Some(id))
            {
                self.students.form = None;
            }
            save(&self.data);
            self.toast("Fiche élève supprimée, notes conservées pour les autres élèves.");
        }
    }
}

/// Le nom, et sous lui la première ligne de l'observation, centrés dans la
/// place que laissent les boutons.
fn name_and_comment(ui: &mut egui::Ui, student: &Student, order: StudentOrder) {
    let dark = ui.visuals().dark_mode;
    let width = ui.available_width();
    let line = |text: String, font: FontId, ink: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text, font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        ui.painter().layout_job(job)
    };
    let name = line(
        student.display_name(order),
        theme::bold_font(15.0),
        theme::text(dark),
    );
    let comment = student
        .comment
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| line(l.to_owned(), FontId::proportional(13.0), theme::muted(dark)));
    let (area, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let under = comment.as_ref().map_or(0.0, |c| c.size().y + 2.0);
    let top = area.center().y - (name.size().y + under) / 2.0;
    let below = Pos2::new(area.left(), top + name.size().y + 2.0);
    ui.painter()
        .galley(Pos2::new(area.left(), top), name, theme::text(dark));
    if let Some(comment) = comment {
        ui.painter().galley(below, comment, theme::muted(dark));
        response.on_hover_text(&student.comment);
    }
}
