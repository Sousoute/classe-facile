//! Fiche ouverte d'un livre : description, actions, prêt à un élève, élèves
//! qui l'ont et qui l'ont lu.

use super::*;

impl ClasseFacileApp {
    pub(super) fn book_detail(
        &mut self,
        ui: &mut egui::Ui,
        lib: &Library,
        book: &Book,
        today: &str,
    ) {
        let dark = ui.visuals().dark_mode;
        let available = lib.available(book.id);
        Self::card(ui, |ui| {
            ui.horizontal_top(|ui| {
                self.paint_cover(ui, book, Vec2::new(140.0, 200.0));
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&book.title)
                                .size(20.0)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        if book.rally {
                            ui.label(
                                RichText::new(" Rallye ")
                                    .size(11.0)
                                    .color(theme::accent_text(dark))
                                    .background_color(theme::selected_fill(dark)),
                            );
                        }
                    });
                    if !book.author.is_empty() {
                        ui.label(RichText::new(&book.author).color(theme::muted(dark)));
                    }
                    if !book.tags.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for tag in &book.tags {
                                tag_label(ui, tag);
                            }
                        });
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} exemplaire{} • {available} disponible{}{}",
                            book.copies,
                            plural(book.copies as usize),
                            plural(available as usize),
                            if book.isbn.is_empty() {
                                String::new()
                            } else {
                                format!(" • ISBN {}", book.isbn)
                            }
                        ))
                        .size(12.5)
                        .color(theme::muted(dark)),
                    );
                    if !book.note.is_empty() {
                        ui.label(
                            RichText::new(&book.note)
                                .size(12.5)
                                .color(theme::text(dark)),
                        );
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Modifier la fiche").clicked() {
                            self.shelf.draft = Some(form::BookDraft::from_book(book));
                        }
                        if ui.button("Supprimer").clicked() {
                            let id = book.id;
                            match self.try_edit_library(|lib| lib.remove_book(id)) {
                                Ok(()) => {
                                    self.shelf.open = None;
                                    self.toast("Livre supprimé (« Annuler » pour le retrouver).");
                                }
                                Err(error) => {
                                    self.toast(format!("Suppression impossible : {error}."));
                                }
                            }
                        }
                        if ui.button("Fermer").clicked() {
                            self.shelf.open = None;
                        }
                    });
                    ui.add_space(10.0);
                    ui.separator();
                    self.lend_row(ui, lib, book, available);
                    ui.add_space(8.0);
                    let loans: Vec<&Loan> = lib.open_loans(book.id).collect();
                    if loans.is_empty() {
                        ui.label(
                            RichText::new("Aucun exemplaire prêté.")
                                .size(12.5)
                                .color(theme::muted(dark)),
                        );
                    } else {
                        ui.label(RichText::new("Prêté à").family(theme::bold()));
                        egui::Grid::new(("book_loans", book.id))
                            .num_columns(5)
                            .spacing([14.0, 6.0])
                            .show(ui, |ui| {
                                for loan in loans {
                                    self.loan_row(ui, loan, None, today);
                                }
                            });
                    }
                    let past = lib.past_loans(book.id);
                    if !past.is_empty() {
                        egui::CollapsingHeader::new(format!(
                            "Déjà lu par {} élève{}",
                            past.len(),
                            plural(past.len())
                        ))
                        .id_salt(("book_history", book.id))
                        .show(ui, |ui| {
                            for loan in past.iter().rev() {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({}) — du {} au {}",
                                        loan.student_name,
                                        loan.class_name,
                                        library::display_date(&loan.out),
                                        loan.back
                                            .as_deref()
                                            .map(library::display_date)
                                            .unwrap_or_default()
                                    ))
                                    .size(12.5),
                                );
                            }
                        });
                    }
                });
            });
        });
    }

    /// Choix de la classe et de l'élève, puis « Prêter ».
    fn lend_row(&mut self, ui: &mut egui::Ui, lib: &Library, book: &Book, available: u32) {
        let dark = ui.visuals().dark_mode;
        ui.label(RichText::new("Prêter ce livre").family(theme::bold()));
        let classes: Vec<String> = self.data.classes.iter().map(|c| c.name.clone()).collect();
        if classes.is_empty() {
            ui.label(RichText::new("Créez d’abord une classe.").color(theme::muted(dark)));
            return;
        }
        if self.shelf.lend_class >= classes.len() {
            self.shelf.lend_class = self.data.active_class.min(classes.len() - 1);
        }
        // Les classes dont le livre porte l'étiquette : son jeu leur est réservé.
        let own = library::reserved_classes(book, &classes);
        // À l'ouverture d'une fiche, on propose sa classe ; ensuite, le choix
        // de l'enseignant est respecté.
        if self.shelf.lend_for != Some(book.id) {
            self.shelf.lend_for = Some(book.id);
            if let Some(&first) = own.first()
                && !own.contains(&self.shelf.lend_class)
            {
                self.shelf.lend_class = first;
                self.shelf.lend_student = None;
            }
        }
        // Dans l'ordre de la classe, celui choisi dans « Élèves ».
        let order = self.data.student_order;
        let students: Vec<(u64, String)> = self.data.classes[self.shelf.lend_class]
            .students
            .iter()
            .map(|s| (s.id, s.display_name(order)))
            .collect();
        let has_it: Vec<u64> = lib.open_loans(book.id).map(|l| l.student_id).collect();
        ui.horizontal_wrapped(|ui| {
            let before = self.shelf.lend_class;
            egui::ComboBox::from_id_salt("lend_class")
                .selected_text(&classes[self.shelf.lend_class])
                .show_ui(ui, |ui| {
                    for (i, name) in classes.iter().enumerate() {
                        ui.selectable_value(&mut self.shelf.lend_class, i, name);
                    }
                });
            if before != self.shelf.lend_class {
                self.shelf.lend_student = None;
            }
            let chosen = self
                .shelf.lend_student
                .and_then(|id| students.iter().find(|(s, _)| *s == id))
                .map_or("Choisir un élève", |(_, n)| n.as_str());
            egui::ComboBox::from_id_salt("lend_student")
                .selected_text(chosen)
                .height(420.0)
                .show_ui(ui, |ui| {
                    for (id, name) in &students {
                        let label = if has_it.contains(id) {
                            format!("{name} (l’a déjà)")
                        } else {
                            name.clone()
                        };
                        ui.add_enabled_ui(!has_it.contains(id), |ui| {
                            ui.selectable_value(&mut self.shelf.lend_student, Some(*id), label);
                        });
                    }
                });
            let ready = available > 0 && self.shelf.lend_student.is_some();
            let button = ui.add_enabled(ready, egui::Button::new("Prêter"));
            let button = if available == 0 {
                button.on_disabled_hover_text("Tous les exemplaires sont prêtés.")
            } else {
                button.on_disabled_hover_text("Choisissez l’élève.")
            };
            if !own.is_empty() && !own.contains(&self.shelf.lend_class) {
                let names = own
                    .iter()
                    .map(|&i| classes[i].as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                ui.end_row();
                ui.label(
                    RichText::new(format!(
                        "⚠ Ce livre est du jeu de la {names} : vérifiez l’exemplaire avant de le prêter à un élève de {}.",
                        classes[self.shelf.lend_class]
                    ))
                    .size(12.5)
                    .color(theme::warn_text(dark)),
                );
            }
            if button.clicked()
                && let Some(student_id) = self.shelf.lend_student
                && let Some((_, name)) = students.iter().find(|(id, _)| *id == student_id)
            {
                let borrower = Borrower {
                    id: student_id,
                    name: name.clone(),
                    class_name: &classes[self.shelf.lend_class],
                };
                let today = library::today();
                match self.try_edit_library(|lib| lib.lend(book.id, &borrower, &today)) {
                    Ok(_) => {
                        let due = self
                            .data
                            .library
                            .loans
                            .last()
                            .map(|l| library::display_date(&l.due))
                            .unwrap_or_default();
                        self.toast(format!(
                            "« {} » prêté à {name}, à rendre le {due}.",
                            book.title
                        ));
                        self.shelf.lend_student = None;
                    }
                    Err(error) => {
                        self.toast(format!("Prêt impossible : {error}."));
                    }
                }
            }
        });
    }
}
