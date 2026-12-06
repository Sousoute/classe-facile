//! Page « Bibliothèque » : livres, exemplaires et prêts aux élèves.
use super::*;
use crate::library::{self, Book, Borrower, Library, Loan};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LibraryTab {
    #[default]
    Books,
    Loans,
    History,
}

/// Fiche livre en cours de saisie (ajout ou modification).
#[derive(Clone, Default)]
pub(crate) struct BookDraft {
    /// `None` : nouveau livre.
    id: Option<u64>,
    title: String,
    author: String,
    isbn: String,
    cover: Option<String>,
    copies: u32,
    rally: bool,
    note: String,
}

const COVER: Vec2 = Vec2::new(112.0, 160.0);
const CARD_W: f32 = 150.0;

impl ClasseFacileApp {
    fn edit_library(&mut self, change: impl FnOnce(&mut Library)) {
        self.push_undo_snapshot();
        change(&mut self.data.library);
        save(&self.data);
    }

    /// Couverture en bonne définition (les photos d'élèves sont réduites à 128 px).
    fn cover_texture(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        let key = format!("cover://{path}");
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| *saved == key) {
            return Some(texture.clone());
        }
        let bytes = fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes)
            .ok()?
            .thumbnail(360, 360)
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(key.clone(), pixels, egui::TextureOptions::LINEAR);
        self.textures.push((key, texture.clone()));
        Some(texture)
    }

    /// Couverture recadrée à la taille donnée ; sans image, une couverture
    /// unie avec le titre.
    fn paint_cover(&mut self, ui: &mut egui::Ui, book: &Book, size: Vec2) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let texture = book
            .cover
            .as_deref()
            .and_then(|path| self.cover_texture(ui.ctx(), path));
        let radius = CornerRadius::same(if size.x > 60.0 { 6 } else { 3 });
        match texture {
            Some(texture) => {
                let [w, h] = texture.size().map(|v| v.max(1) as f32);
                let (want, have) = (size.x / size.y, w / h);
                let uv = if have > want {
                    let m = (1.0 - want / have) / 2.0;
                    egui::Rect::from_min_max(Pos2::new(m, 0.0), Pos2::new(1.0 - m, 1.0))
                } else {
                    let m = (1.0 - have / want) / 2.0;
                    egui::Rect::from_min_max(Pos2::new(0.0, m), Pos2::new(1.0, 1.0 - m))
                };
                egui::Image::new(&texture)
                    .uv(uv)
                    .corner_radius(radius)
                    .paint_at(ui, rect);
            }
            None => {
                let hue = [
                    Color32::from_rgb(27, 107, 95),
                    Color32::from_rgb(122, 78, 0),
                    Color32::from_rgb(64, 86, 160),
                    Color32::from_rgb(150, 60, 90),
                ][(book.id % 4) as usize];
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, radius, hue);
                if size.x > 60.0 {
                    let galley = painter.layout(
                        book.title.clone(),
                        theme::bold_font(13.0),
                        Color32::WHITE,
                        rect.width() - 16.0,
                    );
                    painter.galley(
                        rect.left_top() + Vec2::new(8.0, 12.0),
                        galley,
                        Color32::WHITE,
                    );
                }
            }
        }
        response
    }

    pub(crate) fn library_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let today = library::today();
        let lib = self.data.library.clone();
        let open: Vec<&Loan> = lib.loans.iter().filter(|l| l.is_open()).collect();
        let late = open.iter().filter(|l| l.days_late(&today) > 0).count();
        let copies: u32 = lib.books.iter().map(|b| b.copies).sum();
        Self::heading(
            ui,
            "Bibliothèque",
            &format!(
                "{} livre{} • {copies} exemplaire{} • {} prêté{} • {late} en retard",
                lib.books.len(),
                plural(lib.books.len()),
                plural(copies as usize),
                open.len(),
                plural(open.len()),
            ),
        );
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (tab, label) in [
                (LibraryTab::Books, "Livres".to_owned()),
                (
                    LibraryTab::Loans,
                    format!("Prêts en cours ({})", open.len()),
                ),
                (LibraryTab::History, "Historique".to_owned()),
            ] {
                if ui
                    .selectable_label(self.library_tab == tab, label)
                    .clicked()
                {
                    self.library_tab = tab;
                }
            }
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.library_search)
                    .hint_text("Rechercher un livre, un élève…")
                    .desired_width(220.0),
            );
            if Self::accent_button(ui, "+ Ajouter un livre") {
                self.book_draft = Some(BookDraft {
                    copies: 1,
                    ..Default::default()
                });
                self.library_tab = LibraryTab::Books;
            }
            let quizzes: Vec<(String, Option<String>)> = self
                .data
                .classes
                .iter()
                .flat_map(|c| c.quizzes.iter())
                .map(|q| (q.title.clone(), q.cover.clone()))
                .collect();
            if ui
                .add_enabled(
                    !quizzes.is_empty(),
                    egui::Button::new("Importer les livres du rallye"),
                )
                .on_hover_text(
                    "Crée une fiche pour chaque QCM du rallye (titre et couverture), sans doublon.",
                )
                .on_disabled_hover_text("Aucun QCM de rallye dans vos classes.")
                .clicked()
            {
                let mut added = 0;
                self.edit_library(|lib| {
                    added =
                        lib.import_rally(quizzes.iter().map(|(t, c)| (t.as_str(), c.as_deref())));
                });
                self.toast(if added == 0 {
                    "Tous les livres du rallye sont déjà dans la bibliothèque.".to_owned()
                } else {
                    format!(
                        "{added} livre{} du rallye ajouté{}.",
                        plural(added),
                        plural(added)
                    )
                });
            }
            ui.separator();
            ui.label(RichText::new("Durée d’un prêt").color(theme::muted(dark)));
            let mut weeks = (lib.loan_days / 7).clamp(1, 8);
            egui::ComboBox::from_id_salt("loan_weeks")
                .selected_text(format!("{weeks} semaine{}", plural(weeks as usize)))
                .show_ui(ui, |ui| {
                    for w in 1..=8 {
                        ui.selectable_value(
                            &mut weeks,
                            w,
                            format!("{w} semaine{}", plural(w as usize)),
                        );
                    }
                });
            if weeks * 7 != lib.loan_days {
                self.edit_library(|lib| lib.loan_days = weeks * 7);
            }
        });
        ui.add_space(12.0);
        match self.library_tab {
            LibraryTab::Books => self.library_books(ui, &lib, &today),
            LibraryTab::Loans => self.library_loans(ui, &lib, &today),
            LibraryTab::History => self.library_history(ui, &lib),
        }
    }

    fn matches_search(&self, book: &Book) -> bool {
        let q = library::normalize(&self.library_search);
        q.is_empty()
            || library::normalize(&format!("{} {} {}", book.title, book.author, book.isbn))
                .contains(&q)
    }

    fn library_books(&mut self, ui: &mut egui::Ui, lib: &Library, today: &str) {
        let dark = ui.visuals().dark_mode;
        if self.book_draft.is_some() {
            self.book_form(ui);
            ui.add_space(12.0);
        } else if let Some(book) = self.library_book.and_then(|id| lib.book(id)).cloned() {
            self.book_detail(ui, lib, &book, today);
            ui.add_space(12.0);
        }
        let mut books: Vec<&Book> = lib
            .books
            .iter()
            .filter(|b| self.matches_search(b))
            .collect();
        books.sort_by_key(|b| library::normalize(&b.title));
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
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
            for book in books {
                let available = lib.available(book.id);
                let selected = self.library_book == Some(book.id);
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
                        ui.vertical_centered(|ui| {
                            let cover = self.paint_cover(ui, book, COVER);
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
                            cover
                        })
                        .inner
                    });
                let card = inner.response.interact(egui::Sense::click());
                if card.clicked() || inner.inner.clicked() {
                    self.library_book = if selected { None } else { Some(book.id) };
                    self.lend_student = None;
                }
                if card.hovered() || inner.inner.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });
    }

    fn book_detail(&mut self, ui: &mut egui::Ui, lib: &Library, book: &Book, today: &str) {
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
                            self.book_draft = Some(BookDraft {
                                id: Some(book.id),
                                title: book.title.clone(),
                                author: book.author.clone(),
                                isbn: book.isbn.clone(),
                                cover: book.cover.clone(),
                                copies: book.copies,
                                rally: book.rally,
                                note: book.note.clone(),
                            });
                        }
                        if ui.button("Supprimer").clicked() {
                            let id = book.id;
                            let mut result = Ok(());
                            self.edit_library(|lib| result = lib.remove_book(id));
                            match result {
                                Ok(()) => {
                                    self.library_book = None;
                                    self.toast("Livre supprimé (« Annuler » pour le retrouver).");
                                }
                                Err(error) => {
                                    self.undo_stack.pop();
                                    self.toast(format!("Suppression impossible : {error}."));
                                }
                            }
                        }
                        if ui.button("Fermer").clicked() {
                            self.library_book = None;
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
                    let past: Vec<&Loan> = lib
                        .loans
                        .iter()
                        .filter(|l| l.book_id == book.id && !l.is_open())
                        .collect();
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
        if self.lend_class >= classes.len() {
            self.lend_class = self.data.active_class.min(classes.len() - 1);
        }
        let mut students: Vec<(u64, String)> = self.data.classes[self.lend_class]
            .students
            .iter()
            .map(|s| (s.id, format!("{} {}", s.first.trim(), s.last.trim())))
            .collect();
        students.sort_by_key(|(_, name)| library::normalize(name));
        let has_it: Vec<u64> = lib.open_loans(book.id).map(|l| l.student_id).collect();
        ui.horizontal_wrapped(|ui| {
            let before = self.lend_class;
            egui::ComboBox::from_id_salt("lend_class")
                .selected_text(&classes[self.lend_class])
                .show_ui(ui, |ui| {
                    for (i, name) in classes.iter().enumerate() {
                        ui.selectable_value(&mut self.lend_class, i, name);
                    }
                });
            if before != self.lend_class {
                self.lend_student = None;
            }
            let chosen = self
                .lend_student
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
                            ui.selectable_value(&mut self.lend_student, Some(*id), label);
                        });
                    }
                });
            let ready = available > 0 && self.lend_student.is_some();
            let button = ui.add_enabled(ready, egui::Button::new("Prêter"));
            let button = if available == 0 {
                button.on_disabled_hover_text("Tous les exemplaires sont prêtés.")
            } else {
                button.on_disabled_hover_text("Choisissez l’élève.")
            };
            if button.clicked()
                && let Some(student_id) = self.lend_student
                && let Some((_, name)) = students.iter().find(|(id, _)| *id == student_id)
            {
                let borrower = Borrower {
                    id: student_id,
                    name: name.clone(),
                    class_name: &classes[self.lend_class],
                };
                let today = library::today();
                let mut result = Err(String::new());
                self.edit_library(|lib| result = lib.lend(book.id, &borrower, &today));
                match result {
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
                        self.lend_student = None;
                    }
                    Err(error) => {
                        self.undo_stack.pop();
                        self.toast(format!("Prêt impossible : {error}."));
                    }
                }
            }
        });
    }

    /// Une ligne de prêt, cellule par cellule dans un `egui::Grid` : (couverture,
    /// titre,) élève, classe, dates, retard, bouton « Rendu ».
    fn loan_row(&mut self, ui: &mut egui::Ui, loan: &Loan, book: Option<&Book>, today: &str) {
        let dark = ui.visuals().dark_mode;
        {
            if let Some(book) = book {
                self.paint_cover(ui, book, Vec2::new(30.0, 43.0));
                ui.scope(|ui| {
                    ui.set_width(170.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&book.title)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&book.title);
                });
            }
            ui.label(RichText::new(&loan.student_name).color(theme::text(dark)));
            ui.label(
                RichText::new(&loan.class_name)
                    .size(12.0)
                    .color(theme::muted(dark)),
            );
            ui.label(
                RichText::new(format!("prêté le {}", library::display_date(&loan.out)))
                    .size(12.0)
                    .color(theme::muted(dark)),
            );
            let late = loan.days_late(today);
            if late > 0 {
                ui.label(
                    RichText::new(format!(
                        "à rendre le {} • {late} jour{} de retard",
                        library::display_date(&loan.due),
                        plural(late as usize)
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(180, 50, 40)),
                );
            } else {
                ui.label(
                    RichText::new(format!("à rendre le {}", library::display_date(&loan.due)))
                        .size(12.0)
                        .color(theme::muted(dark)),
                );
            }
            if ui.button("Rendu").clicked() {
                let id = loan.id;
                let today = library::today();
                self.edit_library(|lib| lib.give_back(id, &today));
                self.toast(format!("Retour enregistré : {}.", loan.student_name));
            }
            ui.end_row();
        }
    }

    fn library_loans(&mut self, ui: &mut egui::Ui, lib: &Library, today: &str) {
        let dark = ui.visuals().dark_mode;
        let q = library::normalize(&self.library_search);
        let mut loans: Vec<&Loan> = lib
            .loans
            .iter()
            .filter(|l| l.is_open())
            .filter(|l| {
                q.is_empty()
                    || library::normalize(&format!(
                        "{} {} {}",
                        l.student_name,
                        l.class_name,
                        lib.book(l.book_id).map_or("", |b| b.title.as_str())
                    ))
                    .contains(&q)
            })
            .collect();
        // Les retards d'abord, puis par date de retour.
        loans.sort_by(|a, b| a.due.cmp(&b.due));
        Self::card(ui, |ui| {
            if loans.is_empty() {
                ui.label(RichText::new("Aucun prêt en cours.").color(theme::muted(dark)));
            }
            egui::Grid::new("open_loans")
                .num_columns(7)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    for loan in loans {
                        let book = lib.book(loan.book_id).cloned();
                        self.loan_row(ui, loan, book.as_ref(), today);
                    }
                });
        });
    }

    fn library_history(&mut self, ui: &mut egui::Ui, lib: &Library) {
        let dark = ui.visuals().dark_mode;
        let q = library::normalize(&self.library_search);
        let mut past: Vec<&Loan> = lib
            .loans
            .iter()
            .filter(|l| !l.is_open())
            .filter(|l| {
                q.is_empty()
                    || library::normalize(&format!(
                        "{} {} {}",
                        l.student_name,
                        l.class_name,
                        lib.book(l.book_id).map_or("", |b| b.title.as_str())
                    ))
                    .contains(&q)
            })
            .collect();
        past.sort_by(|a, b| b.back.cmp(&a.back));
        Self::card(ui, |ui| {
            if past.is_empty() {
                ui.label(
                    RichText::new("Aucun livre rendu pour l’instant.").color(theme::muted(dark)),
                );
            }
            for loan in past {
                let title = lib
                    .book(loan.book_id)
                    .map_or("Livre supprimé", |b| b.title.as_str());
                ui.label(
                    RichText::new(format!(
                        "{title} — {} ({}) — du {} au {}",
                        loan.student_name,
                        loan.class_name,
                        library::display_date(&loan.out),
                        loan.back
                            .as_deref()
                            .map(library::display_date)
                            .unwrap_or_default()
                    ))
                    .size(13.0)
                    .color(theme::text(dark)),
                );
            }
        });
    }

    fn book_form(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some(mut draft) = self.book_draft.take() else {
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
                        ui.checkbox(&mut draft.rally, "Livre du rallye lecture");
                    });
                    ui.add_space(4.0);
                    ui.label("Note (facultatif)");
                    ui.add(
                        egui::TextEdit::multiline(&mut draft.note)
                            .hint_text("État, niveau de lecture, thème…")
                            .desired_rows(2)
                            .desired_width(width),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let title = draft.title.trim().to_owned();
                        if Self::accent_button(ui, "Enregistrer le livre") {
                            if title.is_empty() {
                                self.toast("Le titre est obligatoire.");
                            } else {
                                let out = draft.id.map_or(0, |id| {
                                    self.data.library.open_loans(id).count() as u32
                                });
                                let book = Book {
                                    id: draft.id.unwrap_or(0),
                                    title,
                                    author: draft.author.trim().to_owned(),
                                    isbn: draft.isbn.trim().to_owned(),
                                    cover: draft.cover.clone(),
                                    // On ne peut pas avoir moins d'exemplaires que de livres prêtés.
                                    copies: draft.copies.max(out).max(1),
                                    rally: draft.rally,
                                    note: draft.note.trim().to_owned(),
                                };
                                let mut id = book.id;
                                self.edit_library(|lib| {
                                    match lib
                                        .books
                                        .iter_mut()
                                        .find(|b| b.id == book.id && book.id != 0)
                                    {
                                        Some(existing) => *existing = book,
                                        None => id = lib.add_book(book),
                                    }
                                });
                                self.library_book = Some(id);
                                self.toast("Livre enregistré.");
                                close = true;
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
            self.book_draft = Some(draft);
        }
    }
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}
