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
        egui::ScrollArea::vertical().show(ui, |ui| {
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, student) in students.iter().enumerate() {
                    if i > 0 {
                        let y = ui.cursor().top();
                        let x = ui.max_rect().x_range();
                        ui.painter()
                            .hline(x, y, Stroke::new(1.0, theme::border(dark)));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| self.student_row(ui, student, order));
                    ui.add_space(6.0);
                }
            });
        });
    }

    fn student_row(&mut self, ui: &mut egui::Ui, student: &Student, order: StudentOrder) {
        let dark = ui.visuals().dark_mode;
        self.show_photo(ui, student.photo.as_deref(), 40.0);
        ui.add_space(6.0);
        // Place gardée à droite pour les boutons (Modifier, menu, LSU).
        let buttons = 150.0 + if student.lsu.is_empty() { 0.0 } else { 60.0 } + 130.0;
        let text_width = (ui.available_width() - buttons).max(120.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_width);
            ui.label(
                RichText::new(student.display_name(order))
                    .size(14.5)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            if let Some(line) = student.comment.lines().find(|l| !l.trim().is_empty()) {
                ui.add(
                    egui::Label::new(
                        RichText::new(line.trim())
                            .size(12.5)
                            .color(theme::muted(dark)),
                    )
                    .truncate(),
                )
                .on_hover_text(&student.comment);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("···", |ui| {
                if ui
                    .button("Supprimer la fiche…")
                    .on_hover_text("Supprimer l’élève, ses notes et sa place")
                    .clicked()
                {
                    self.students.delete_pending = Some(student.id);
                    ui.close();
                }
            });
            if ui.button("Modifier").clicked() {
                self.students.form = Some(StudentForm {
                    editing: Some(student.id),
                    draft: StudentDraft::of(student),
                    message: String::new(),
                });
            }
            self.borrowed_badge(ui, student.id);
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
        let (mut cancel, mut confirm) = (false, false);
        egui::Window::new("Confirmer la suppression")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(format!(
                    "Cette action supprimera la fiche de {name}, ses notes et sa place. Continuer ?"
                ));
                ui.horizontal(|ui| {
                    cancel = ui.button("Annuler").clicked();
                    confirm = ui
                        .add(
                            egui::Button::new("Supprimer définitivement")
                                .fill(Color32::from_rgb(190, 67, 67)),
                        )
                        .clicked();
                });
            });
        if cancel {
            self.students.delete_pending = None;
        }
        if confirm {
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
