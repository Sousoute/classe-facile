//! Onglet « Livres » : rayons par étiquette et grille des fiches.

use super::*;

impl ClasseFacileApp {
    pub(super) fn library_books(&mut self, ui: &mut egui::Ui, lib: &Library, today: &str) {
        let dark = ui.visuals().dark_mode;
        if self.shelf.draft.is_some() {
            self.book_form(ui);
            ui.add_space(12.0);
        } else if let Some(book) = self.shelf.open.and_then(|id| lib.book(id)).cloned() {
            self.book_detail(ui, lib, &book, today);
            ui.add_space(12.0);
        }
        if lib.books.is_empty() {
            Self::card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Aucun livre pour l’instant")
                            .size(18.0)
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "« + Ajouter un livre », ou « Importer les livres du rallye » pour partir de vos QCM.",
                        )
                        .color(theme::muted(dark)),
                    );
                });
            });
            return;
        }
        let tags = lib.tags();
        if let TagFilter::Tag(tag) = &self.shelf.filter
            && !tags
                .iter()
                .any(|(t, _)| library::normalize(t) == library::normalize(tag))
        {
            self.shelf.filter = TagFilter::All;
        }
        let books = lib.shown_books(&self.shelf.search, &self.shelf.filter);
        self.tag_bar(ui, lib, &tags);
        if self.shelf.selection.is_some() {
            let visible: Vec<u64> = books.iter().map(|b| b.id).collect();
            self.selection_bar(ui, &tags, &visible);
        }
        ui.add_space(8.0);
        if books.is_empty() {
            ui.label(RichText::new("Aucun livre ne correspond.").color(theme::muted(dark)));
            return;
        }
        // En mode sélection, une liste simple : un livre de deux classes
        // n'apparaît qu'une fois.
        if self.shelf.group
            && self.shelf.filter == TagFilter::All
            && self.shelf.selection.is_none()
            && !tags.is_empty()
        {
            // Un rayon par classe ; un livre de plusieurs classes est dans chacun.
            for (tag, _) in &tags {
                let shelf: Vec<&Book> = books.iter().copied().filter(|b| b.has_tag(tag)).collect();
                if !shelf.is_empty() {
                    self.shelf_heading(ui, tag, tag_color(tag), shelf.len());
                    self.book_grid(ui, lib, &shelf);
                }
            }
            let rest: Vec<&Book> = books
                .iter()
                .copied()
                .filter(|b| b.tags.is_empty())
                .collect();
            if !rest.is_empty() {
                self.shelf_heading(ui, "Sans étiquette", theme::muted(dark), rest.len());
                self.book_grid(ui, lib, &rest);
            }
        } else {
            self.book_grid(ui, lib, &books);
        }
    }

    fn shelf_heading(&self, ui: &mut egui::Ui, title: &str, color: Color32, count: usize) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            // La teinte de l'étiquette en simple point : le titre reste neutre.
            let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 22.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 4.0, color);
            ui.label(
                RichText::new(title)
                    .size(16.0)
                    .family(theme::bold())
                    .color(theme::text(ui.visuals().dark_mode)),
            );
            ui.label(
                RichText::new(format!("{count} livre{}", plural(count)))
                    .color(theme::muted(ui.visuals().dark_mode)),
            );
        });
        ui.add_space(6.0);
    }

    fn book_grid(&mut self, ui: &mut egui::Ui, lib: &Library, books: &[&Book]) {
        let dark = ui.visuals().dark_mode;
        let selection = self.shelf.selection.clone();
        // Rangées calculées à la main : le retour à la ligne automatique
        // d'egui ne se fait pas avec ces fiches.
        const GAP: f32 = 14.0;
        let per_row = (((ui.available_width() + GAP) / (CARD_W + GAP)) as usize).max(1);
        for (r, row) in books.chunks(per_row).enumerate() {
            if r > 0 {
                ui.add_space(GAP);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                for &book in row {
                    let available = lib.available(book.id);
                    let checked = selection.as_ref().is_some_and(|s| s.contains(&book.id));
                    let selected =
                        checked || (selection.is_none() && self.shelf.open == Some(book.id));
                    let inner = egui::Frame::new()
                        .fill(if selected {
                            theme::selected_fill(dark)
                        } else {
                            theme::card_fill(dark)
                        })
                        .stroke(Stroke::new(
                            if selected { 2.0 } else { 1.0 },
                            if selected {
                                theme::accent(dark)
                            } else {
                                theme::border(dark)
                            },
                        ))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(CARD_W - 20.0);
                            // L'espacement de la grille ne vaut pas à l'intérieur des fiches.
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                            ui.vertical_centered(|ui| {
                                let cover = self.paint_cover(ui, book, COVER);
                                if selection.is_some() {
                                    paint_check(ui, cover.rect, checked, theme::accent(dark));
                                }
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&book.title)
                                            .family(theme::bold())
                                            .color(theme::text(dark)),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&book.title);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if book.author.is_empty() {
                                            "—"
                                        } else {
                                            book.author.as_str()
                                        })
                                        .size(12.0)
                                        .color(theme::muted(dark)),
                                    )
                                    .truncate(),
                                );
                                let (text, color) = if available == 0 {
                                    ("Tout est prêté".to_owned(), theme::warn_text(dark))
                                } else {
                                    (
                                        format!(
                                            "{available} / {} disponible{}",
                                            book.copies,
                                            plural(available as usize)
                                        ),
                                        theme::accent_text(dark),
                                    )
                                };
                                ui.label(RichText::new(text).size(12.0).color(color));
                                if !book.tags.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                        let mut sorted = book.tags.clone();
                                        sorted.sort_by(|a, b| library::tag_order(a, b));
                                        for tag in sorted.iter().take(3) {
                                            tag_label(ui, tag);
                                        }
                                        if book.tags.len() > 3 {
                                            ui.label(
                                                RichText::new(format!("+{}", book.tags.len() - 3))
                                                    .size(11.0)
                                                    .color(theme::muted(dark)),
                                            );
                                        }
                                    });
                                }
                                cover
                            })
                            .inner
                        });
                    let card = inner.response.interact(egui::Sense::click());
                    if card.clicked() || inner.inner.clicked() {
                        match self.shelf.selection.as_mut() {
                            Some(chosen) => {
                                if checked {
                                    chosen.retain(|id| *id != book.id);
                                } else {
                                    chosen.push(book.id);
                                }
                            }
                            None => {
                                let open = self.shelf.open == Some(book.id);
                                self.shelf.open = if open { None } else { Some(book.id) };
                                self.shelf.lend_student = None;
                            }
                        }
                    }
                    if card.hovered() || inner.inner.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
            });
        }
    }
}
