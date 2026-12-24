//! Fiche « Nouveau livre » / « Modifier le livre ».

use super::*;

/// Fiche livre en cours de saisie (ajout ou modification).
#[derive(Clone, Default)]
pub(super) struct BookDraft {
    /// `None` : nouveau livre.
    id: Option<u64>,
    title: String,
    author: String,
    isbn: String,
    cover: Option<String>,
    copies: u32,
    rally: bool,
    note: String,
    tags: Vec<String>,
    tag_input: String,
}

impl BookDraft {
    /// Nouveau livre, un exemplaire, avec ces étiquettes.
    pub(super) fn new(tags: Vec<String>) -> Self {
        Self {
            copies: 1,
            tags,
            ..Default::default()
        }
    }

    pub(super) fn from_book(book: &Book) -> Self {
        Self {
            id: Some(book.id),
            title: book.title.clone(),
            author: book.author.clone(),
            isbn: book.isbn.clone(),
            cover: book.cover.clone(),
            copies: book.copies,
            rally: book.rally,
            note: book.note.clone(),
            tags: book.tags.clone(),
            tag_input: String::new(),
        }
    }

    /// Le livre à enregistrer, ou `None` sans titre.
    fn book(&self) -> Option<Book> {
        let title = self.title.trim().to_owned();
        (!title.is_empty()).then(|| Book {
            id: self.id.unwrap_or(0),
            title,
            author: self.author.trim().to_owned(),
            isbn: self.isbn.trim().to_owned(),
            cover: self.cover.clone(),
            copies: self.copies,
            rally: self.rally,
            note: self.note.trim().to_owned(),
            tags: self.tags.clone(),
        })
    }
}

impl ClasseFacileApp {
    pub(super) fn book_form(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some(mut draft) = self.shelf.draft.take() else {
            return;
        };
        let mut close = false;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new(if draft.id.is_some() {
                    "Modifier le livre"
                } else {
                    "Nouveau livre"
                })
                .size(18.0)
                .family(theme::bold())
                .color(theme::text(dark)),
            );
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    let preview = Book {
                        id: draft.id.unwrap_or(0),
                        title: draft.title.clone(),
                        cover: draft.cover.clone(),
                        ..Default::default()
                    };
                    self.paint_cover(ui, &preview, COVER);
                    let label = if draft.cover.is_some() {
                        "Changer…"
                    } else {
                        "Couverture…"
                    };
                    if ui.button(label).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Images", &crate::media::IMAGE_EXTENSIONS)
                            .pick_file()
                    {
                        match crate::media::store_cover(&path) {
                            Ok(stored) => draft.cover = Some(stored),
                            Err(error) => self.toast(format!("Couverture refusée : {error}.")),
                        }
                    }
                    if draft.cover.is_some() && ui.button("Retirer").clicked() {
                        draft.cover = None;
                    }
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    let width = ui.available_width().min(460.0);
                    for (label, value, hint) in [
                        ("Titre", &mut draft.title, "Ex. Contes du Japon"),
                        ("Auteur", &mut draft.author, "Ex. Fabienne Morel"),
                        (
                            "ISBN (facultatif)",
                            &mut draft.isbn,
                            "Au dos du livre, sous le code-barres",
                        ),
                    ] {
                        ui.label(label);
                        ui.add(
                            egui::TextEdit::singleline(value)
                                .margin(widgets::FIELD)
                                .hint_text(hint)
                                .desired_width(width),
                        );
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label("Exemplaires");
                        if ui
                            .add_enabled(draft.copies > 1, egui::Button::new(" − "))
                            .clicked()
                        {
                            draft.copies -= 1;
                        }
                        ui.label(RichText::new(draft.copies.to_string()).family(theme::bold()));
                        if ui
                            .add_enabled(draft.copies < 99, egui::Button::new(" + "))
                            .clicked()
                        {
                            draft.copies += 1;
                        }
                        ui.add_space(16.0);
                        toggle(ui, &mut draft.rally, "Livre du rallye lecture");
                    });
                    ui.add_space(6.0);
                    ui.label("Étiquettes (classes)");
                    let existing: Vec<String> = self
                        .data
                        .library
                        .tags()
                        .into_iter()
                        .map(|(t, _)| t)
                        .collect();
                    let suggestions = self.tag_suggestions(
                        existing
                            .iter()
                            .map(String::as_str)
                            .chain(draft.tags.iter().map(String::as_str)),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(width);
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for tag in &suggestions {
                            let key = library::normalize(tag);
                            let on = draft.tags.iter().any(|t| library::normalize(t) == key);
                            if tag_chip(ui, tag, tag_color(tag), on).clicked() {
                                if on {
                                    draft.tags.retain(|t| library::normalize(t) != key);
                                } else {
                                    library::add_tag(&mut draft.tags, tag);
                                }
                            }
                        }
                        let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut draft.tag_input)
                                .margin(widgets::FIELD)
                                .hint_text("Autre étiquette")
                                .desired_width(120.0),
                        );
                        let enter = enter_pressed && (edit.has_focus() || edit.lost_focus());
                        if (ui.button("Ajouter").clicked() || enter)
                            && library::add_tag(&mut draft.tags, &draft.tag_input)
                        {
                            draft.tag_input.clear();
                        }
                    });
                    ui.add_space(4.0);
                    ui.label("Note (facultatif)");
                    ui.add(
                        egui::TextEdit::multiline(&mut draft.note)
                            .margin(widgets::FIELD)
                            .hint_text("État, niveau de lecture, thème…")
                            .desired_rows(2)
                            .desired_width(width),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if Self::accent_button(ui, "Enregistrer le livre") {
                            match draft.book() {
                                None => self.toast("Le titre est obligatoire."),
                                Some(book) => {
                                    let mut id = 0;
                                    self.edit_library(|lib| id = lib.save_book(book));
                                    self.shelf.open = Some(id);
                                    self.toast("Livre enregistré.");
                                    close = true;
                                }
                            }
                        }
                        if ui.button("Annuler").clicked() {
                            close = true;
                        }
                    });
                });
            });
        });
        if !close {
            self.shelf.draft = Some(draft);
        }
    }
}
