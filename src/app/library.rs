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

/// Livres affichés : tous, ceux d'une étiquette, ou ceux sans étiquette.
#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) enum TagFilter {
    #[default]
    All,
    Untagged,
    Tag(String),
}

/// Couleur stable d'une étiquette, tirée de son nom.
fn tag_color(tag: &str) -> Color32 {
    const PALETTE: [Color32; 8] = [
        Color32::from_rgb(52, 120, 220),
        Color32::from_rgb(214, 96, 40),
        Color32::from_rgb(46, 150, 84),
        Color32::from_rgb(168, 72, 170),
        Color32::from_rgb(200, 60, 80),
        Color32::from_rgb(20, 140, 150),
        Color32::from_rgb(170, 130, 20),
        Color32::from_rgb(96, 100, 200),
    ];
    let hash = library::normalize(tag)
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    PALETTE[(hash % PALETTE.len() as u32) as usize]
}

/// Pastille cliquable d'étiquette.
fn tag_chip(ui: &mut egui::Ui, text: &str, color: Color32, on: bool) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(13.0)
                .family(theme::bold())
                .color(if on { Color32::WHITE } else { color }),
        )
        .fill(if on {
            color
        } else {
            color.gamma_multiply(0.12)
        })
        .stroke(Stroke::new(1.2, color))
        .corner_radius(12),
    )
}

/// Petite étiquette non cliquable, sur les fiches.
fn tag_label(ui: &mut egui::Ui, tag: &str) {
    super::meeting::badge(ui, tag, tag_color(tag), false, 11.0);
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
    tags: Vec<String>,
    tag_input: String,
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
                    .vertical_align(egui::Align::Center)
                    .margin(egui::Margin::symmetric(10, 4))
                    .desired_width(220.0),
            );
            if Self::accent_button(ui, "+ Ajouter un livre") {
                // Ajouté depuis le filtre « 6C » : déjà étiqueté 6C.
                let tags = match &self.library_filter {
                    TagFilter::Tag(tag) => vec![tag.clone()],
                    _ => vec![],
                };
                self.book_draft = Some(BookDraft {
                    copies: 1,
                    tags,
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
            || library::normalize(&format!(
                "{} {} {} {}",
                book.title,
                book.author,
                book.isbn,
                book.tags.join(" ")
            ))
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
        if let TagFilter::Tag(tag) = &self.library_filter
            && !tags
                .iter()
                .any(|(t, _)| library::normalize(t) == library::normalize(tag))
        {
            self.library_filter = TagFilter::All;
        }
        let mut books: Vec<&Book> = lib
            .books
            .iter()
            .filter(|b| self.matches_search(b))
            .filter(|b| match &self.library_filter {
                TagFilter::All => true,
                TagFilter::Untagged => b.tags.is_empty(),
                TagFilter::Tag(tag) => b.has_tag(tag),
            })
            .collect();
        books.sort_by_key(|b| library::normalize(&b.title));
        self.tag_bar(ui, lib, &tags);
        if self.library_selection.is_some() {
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
        if self.library_group
            && self.library_filter == TagFilter::All
            && self.library_selection.is_none()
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
            let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 22.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 3.0, color);
            ui.label(
                RichText::new(title)
                    .size(17.0)
                    .family(theme::bold())
                    .color(color),
            );
            ui.label(
                RichText::new(format!("{count} livre{}", plural(count)))
                    .color(theme::muted(ui.visuals().dark_mode)),
            );
        });
        ui.add_space(6.0);
    }

    /// Les étiquettes : un clic filtre, un clic droit renomme ou supprime.
    fn tag_bar(&mut self, ui: &mut egui::Ui, lib: &Library, tags: &[(String, usize)]) {
        let dark = ui.visuals().dark_mode;
        let untagged = lib.books.iter().filter(|b| b.tags.is_empty()).count();
        let mut action: Option<(String, bool)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            let all = self.library_filter == TagFilter::All;
            if tag_chip(
                ui,
                &format!("Tous ({})", lib.books.len()),
                theme::accent(dark),
                all,
            )
            .clicked()
            {
                self.library_filter = TagFilter::All;
            }
            for (tag, count) in tags {
                let on = matches!(&self.library_filter, TagFilter::Tag(t) if t == tag);
                let chip = tag_chip(ui, &format!("{tag} ({count})"), tag_color(tag), on)
                    .on_hover_text("Clic droit : renommer ou supprimer l’étiquette");
                if chip.clicked() {
                    self.library_filter = if on {
                        TagFilter::All
                    } else {
                        TagFilter::Tag(tag.clone())
                    };
                }
                chip.context_menu(|ui| {
                    if ui.button("Renommer…").clicked() {
                        action = Some((tag.clone(), false));
                        ui.close();
                    }
                    if ui.button("Supprimer l’étiquette").clicked() {
                        action = Some((tag.clone(), true));
                        ui.close();
                    }
                });
            }
            if !tags.is_empty() && untagged > 0 {
                let on = self.library_filter == TagFilter::Untagged;
                if tag_chip(
                    ui,
                    &format!("Sans étiquette ({untagged})"),
                    theme::muted(dark),
                    on,
                )
                .clicked()
                {
                    self.library_filter = if on {
                        TagFilter::All
                    } else {
                        TagFilter::Untagged
                    };
                }
            }
            ui.separator();
            if !tags.is_empty() {
                toggle(ui, &mut self.library_group, "Ranger par étiquette");
            }
            let selecting = self.library_selection.is_some();
            if ui
                .selectable_label(selecting, "Sélectionner")
                .on_hover_text("Cocher plusieurs livres pour leur poser une étiquette d’un coup")
                .clicked()
            {
                self.library_selection = if selecting { None } else { Some(vec![]) };
                self.library_book = None;
            }
        });
        match action {
            Some((tag, true)) => {
                let tag2 = tag.clone();
                self.edit_library(|lib| lib.remove_tag(&tag2));
                self.toast(format!(
                    "Étiquette « {tag} » retirée de tous les livres (« Annuler » pour la retrouver)."
                ));
            }
            Some((tag, false)) => self.tag_rename = Some((tag.clone(), tag)),
            None => {}
        }
        if let Some((old, mut new)) = self.tag_rename.take() {
            let mut keep = true;
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(format!("Renommer « {old} » en"));
                // Lue avant le champ, qui garde la touche pour lui.
                let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let edit = ui.add(egui::TextEdit::singleline(&mut new).desired_width(140.0));
                if ui.memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
                let enter = enter_pressed && (edit.has_focus() || edit.lost_focus());
                if Self::accent_button(ui, "Renommer") || enter {
                    let (old2, new2) = (old.clone(), new.clone());
                    if library::clean_tag(&new).is_empty() {
                        self.toast("Donnez un nom à l’étiquette.");
                    } else {
                        self.edit_library(|lib| lib.rename_tag(&old2, &new2));
                        if matches!(&self.library_filter, TagFilter::Tag(t) if *t == old) {
                            self.library_filter = TagFilter::Tag(library::clean_tag(&new));
                        }
                        self.toast(format!(
                            "« {old} » s’appelle maintenant « {} ».",
                            library::clean_tag(&new)
                        ));
                        keep = false;
                    }
                }
                if ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    keep = false;
                }
            });
            if keep {
                self.tag_rename = Some((old, new));
            }
        }
    }

    /// Barre du mode sélection : poser ou retirer une étiquette sur les livres cochés.
    fn selection_bar(&mut self, ui: &mut egui::Ui, tags: &[(String, usize)], visible: &[u64]) {
        let dark = ui.visuals().dark_mode;
        let count = self.library_selection.as_ref().map_or(0, Vec::len);
        ui.add_space(8.0);
        Self::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{count} livre{} sélectionné{}",
                        plural(count),
                        plural(count)
                    ))
                    .family(theme::bold())
                    .color(theme::text(dark)),
                );
                if ui.button("Tout sélectionner").clicked() {
                    self.library_selection = Some(visible.to_vec());
                }
                if ui.button("Aucun").clicked() {
                    self.library_selection = Some(vec![]);
                }
                ui.separator();
                ui.add(
                    egui::TextEdit::singleline(&mut self.library_bulk_tag)
                        .hint_text("Étiquette, ex. 6C")
                        .desired_width(130.0),
                );
                let tag = library::clean_tag(&self.library_bulk_tag);
                let ready = count > 0 && !tag.is_empty();
                for (on, label) in [
                    (true, "Ajouter l’étiquette"),
                    (false, "Retirer l’étiquette"),
                ] {
                    if ui
                        .add_enabled(ready, egui::Button::new(label))
                        .on_disabled_hover_text("Cochez des livres et choisissez l’étiquette.")
                        .clicked()
                    {
                        let ids = self.library_selection.clone().unwrap_or_default();
                        let mut changed = 0;
                        self.edit_library(|lib| changed = lib.tag_books(&ids, &tag, on));
                        self.toast(format!(
                            "« {tag} » {} {changed} livre{}.",
                            if on { "posée sur" } else { "retirée de" },
                            plural(changed)
                        ));
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(count > 0, egui::Button::new("Créer un second jeu…"))
                    .on_hover_text(
                        "Pour deux lots d’exemplaires séparés : chaque livre coché devient « — Jeu A », \
                         et une fiche « — Jeu B » est créée (même couverture, même nombre d’exemplaires).",
                    )
                    .on_disabled_hover_text("Cochez d’abord les livres à dédoubler.")
                    .clicked()
                {
                    self.set_split = Some(("Jeu A".into(), "Jeu B".into()));
                }
                if Self::accent_button(ui, "Terminer") {
                    self.library_selection = None;
                    self.set_split = None;
                }
            });

            // Les étiquettes existantes et les classes, en un clic.
            let suggestions = self.tag_suggestions(tags.iter().map(|(t, _)| t.as_str()));
            if !suggestions.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for tag in suggestions {
                        let on =
                            library::normalize(&tag) == library::normalize(&self.library_bulk_tag);
                        if tag_chip(ui, &tag, tag_color(&tag), on).clicked() {
                            self.library_bulk_tag = tag;
                        }
                    }
                });
            }
            if self.set_split.is_some() {
                self.set_split_form(ui, count);
            }
        });
    }

    /// Noms des deux jeux, puis dédoublement des livres cochés.
    fn set_split_form(&mut self, ui: &mut egui::Ui, count: usize) {
        let dark = ui.visuals().dark_mode;
        let Some((mut first, mut second)) = self.set_split.take() else {
            return;
        };
        let mut keep = true;
        ui.add_space(8.0);
        ui.separator();
        ui.label(
            RichText::new(format!(
                "Dédoubler {count} livre{} en deux jeux",
                plural(count)
            ))
            .family(theme::bold())
            .color(theme::text(dark)),
        );
        ui.label(
            RichText::new(
                "Les fiches cochées deviennent le premier jeu et gardent leurs prêts en cours. \
                 Le second jeu reçoit la même couverture, le même auteur et le même nombre \
                 d’exemplaires, mais pas les étiquettes de classe : posez-les ensuite.",
            )
            .size(12.5)
            .color(theme::muted(dark)),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Premier jeu");
            ui.add(egui::TextEdit::singleline(&mut first).desired_width(110.0));
            ui.label("Second jeu");
            ui.add(egui::TextEdit::singleline(&mut second).desired_width(110.0));
            let valid = !library::clean_tag(&first).is_empty()
                && !library::clean_tag(&second).is_empty()
                && library::normalize(&first) != library::normalize(&second);
            if ui
                .add_enabled(valid, egui::Button::new("Créer le second jeu"))
                .on_disabled_hover_text("Deux noms différents, par exemple Jeu A et Jeu B.")
                .clicked()
            {
                let ids = self.library_selection.clone().unwrap_or_default();
                let classes: Vec<String> = self
                    .data
                    .classes
                    .iter()
                    .map(|c| library::normalize(&c.name))
                    .collect();
                let mut created = Vec::new();
                self.edit_library(|lib| {
                    created = lib.split_sets(&ids, &first, &second, |tag| {
                        classes.contains(&library::normalize(tag))
                    });
                });
                let (a, b) = (library::clean_tag(&first), library::clean_tag(&second));
                if created.is_empty() {
                    self.undo_stack.pop();
                    self.toast("Ces livres ont déjà leurs deux jeux.");
                } else {
                    let n = created.len();
                    self.toast(format!(
                        "{n} livre{} dédoublé{} : « {a} » et « {b} ». Les fiches « {b} » sont \
                         cochées : posez-leur l’étiquette de leurs classes.",
                        plural(n),
                        plural(n)
                    ));
                    // Le second jeu, coché, prêt à recevoir ses classes.
                    self.library_selection = Some(created);
                    self.library_filter = TagFilter::All;
                }
                keep = false;
            }
            if ui.button("Annuler").clicked() {
                keep = false;
            }
        });
        if keep {
            self.set_split = Some((first, second));
        }
    }

    /// Étiquettes existantes, puis noms des classes qui n'en sont pas encore.
    fn tag_suggestions<'a>(&self, existing: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for tag in existing
            .into_iter()
            .map(str::to_owned)
            .chain(self.data.classes.iter().map(|c| c.name.clone()))
        {
            library::add_tag(&mut all, &tag);
        }
        all.sort_by(|a, b| library::tag_order(a, b));
        all
    }

    fn book_grid(&mut self, ui: &mut egui::Ui, lib: &Library, books: &[&Book]) {
        let dark = ui.visuals().dark_mode;
        let selection = self.library_selection.clone();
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
                        checked || (selection.is_none() && self.library_book == Some(book.id));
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
                        match self.library_selection.as_mut() {
                            Some(chosen) => {
                                if checked {
                                    chosen.retain(|id| *id != book.id);
                                } else {
                                    chosen.push(book.id);
                                }
                            }
                            None => {
                                let open = self.library_book == Some(book.id);
                                self.library_book = if open { None } else { Some(book.id) };
                                self.lend_student = None;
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
                            self.book_draft = Some(BookDraft {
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
        // Les classes dont le livre porte l'étiquette : son jeu leur est réservé.
        let own: Vec<usize> = classes
            .iter()
            .enumerate()
            .filter(|(_, name)| book.has_tag(name))
            .map(|(i, _)| i)
            .collect();
        // À l'ouverture d'une fiche, on propose sa classe ; ensuite, le choix
        // de l'enseignant est respecté.
        if self.lend_for != Some(book.id) {
            self.lend_for = Some(book.id);
            if let Some(&first) = own.first()
                && !own.contains(&self.lend_class)
            {
                self.lend_class = first;
                self.lend_student = None;
            }
        }
        // Dans l'ordre de la classe, celui choisi dans « Élèves ».
        let order = self.data.student_order;
        let students: Vec<(u64, String)> = self.data.classes[self.lend_class]
            .students
            .iter()
            .map(|s| (s.id, s.display_name(order)))
            .collect();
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
            if !own.is_empty() && !own.contains(&self.lend_class) {
                let names = own
                    .iter()
                    .map(|&i| classes[i].as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                ui.end_row();
                ui.label(
                    RichText::new(format!(
                        "⚠ Ce livre est du jeu de la {names} : vérifiez l’exemplaire avant de le prêter à un élève de {}.",
                        classes[self.lend_class]
                    ))
                    .size(12.5)
                    .color(theme::warn_text(dark)),
                );
            }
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
                                    tags: draft.tags.clone(),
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

/// Case à cocher dessinée sur la couverture, en mode sélection.
pub(crate) fn paint_check(ui: &egui::Ui, cover: egui::Rect, checked: bool, accent: Color32) {
    let center = cover.right_top() + Vec2::new(-16.0, 16.0);
    let painter = ui.painter();
    if checked {
        painter.circle_filled(center, 11.0, accent);
        painter.line(
            vec![
                center + Vec2::new(-5.0, 0.0),
                center + Vec2::new(-1.5, 4.0),
                center + Vec2::new(5.5, -4.5),
            ],
            Stroke::new(2.4, Color32::WHITE),
        );
    } else {
        painter.circle(
            center,
            11.0,
            Color32::from_black_alpha(90),
            Stroke::new(2.0, Color32::WHITE),
        );
    }
}
