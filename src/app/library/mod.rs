//! Page « Bibliothèque » : livres, exemplaires et prêts aux élèves.
//!
//! En-tête, onglets et réglages (ce fichier) ; couvertures (`covers`) ;
//! rayons et grille (`books`) ; étiquettes, sélection et jeux (`tags`) ;
//! fiche ouverte et prêt (`detail`) ; prêts en cours et historique
//! (`loans`) ; fiche à remplir (`form`). Les règles sont dans
//! `crate::library`.

mod books;
mod covers;
mod detail;
mod form;
mod loans;
mod tags;

use super::*;
use crate::library::{self, Book, Borrower, Library, Loan, TagFilter};

pub(crate) use covers::paint_check;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum LibraryTab {
    #[default]
    Books,
    Loans,
    History,
}

/// État de l'écran, gardé d'une image à l'autre.
pub(crate) struct Shelf {
    tab: LibraryTab,
    search: String,
    /// Livre dont la fiche est ouverte.
    open: Option<u64>,
    /// Étiquette (classe) dont on affiche les livres.
    filter: TagFilter,
    /// Un rayon par étiquette.
    group: bool,
    /// Mode sélection : les livres cochés, pour leur poser une étiquette.
    selection: Option<Vec<u64>>,
    bulk_tag: String,
    /// Étiquette en cours de renommage : (ancien nom, nouveau nom).
    tag_rename: Option<(String, String)>,
    /// « Créer un second jeu » en cours : noms des deux jeux.
    set_split: Option<(String, String)>,
    /// Fiche livre en cours de saisie.
    draft: Option<form::BookDraft>,
    /// Classe choisie pour prêter (rang dans les classes).
    lend_class: usize,
    lend_student: Option<u64>,
    /// Livre pour lequel la classe du prêt a été choisie d'après ses étiquettes.
    lend_for: Option<u64>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            tab: LibraryTab::Books,
            search: String::new(),
            open: None,
            filter: TagFilter::All,
            group: true,
            selection: None,
            bulk_tag: String::new(),
            tag_rename: None,
            set_split: None,
            draft: None,
            lend_class: usize::MAX,
            lend_student: None,
            lend_for: None,
        }
    }
}

impl Shelf {
    /// Changement, ajout ou suppression de classe : le prêt repart de la
    /// classe active (les rangs des classes ont pu changer).
    pub(crate) fn forget_class(&mut self) {
        self.lend_class = usize::MAX;
        self.lend_student = None;
        self.lend_for = None;
    }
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

/// Pastille cliquable d'étiquette : neutre, sa teinte réduite à un point ;
/// en accent quand elle est choisie. Une seule couleur forte à l'écran.
fn tag_chip(ui: &mut egui::Ui, text: &str, color: Color32, on: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let ink = if on {
        theme::on_accent(dark)
    } else {
        theme::text(dark)
    };
    let dot = RichText::new("●")
        .size(9.0)
        .color(if on { ink } else { color });
    let button = egui::Button::new((dot, RichText::new(text).size(13.0).color(ink)))
        .corner_radius(12)
        .min_size(Vec2::new(0.0, 28.0));
    ui.add(if on {
        button.fill(theme::accent(dark)).stroke(Stroke::NONE)
    } else {
        button
    })
}

/// Petite étiquette non cliquable, sur les fiches : grise.
fn tag_label(ui: &mut egui::Ui, tag: &str) {
    let dark = ui.visuals().dark_mode;
    super::meeting::badge(ui, tag, theme::muted(dark), false, 11.0);
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

const COVER: Vec2 = Vec2::new(112.0, 160.0);
const CARD_W: f32 = 150.0;

impl ClasseFacileApp {
    fn edit_library(&mut self, change: impl FnOnce(&mut Library)) {
        self.push_undo_snapshot();
        change(&mut self.data.library);
        save(&self.data);
    }

    /// Modification qui peut être refusée : rien n'est enregistré ni ajouté
    /// à l'historique « Annuler » en cas de refus (« Rétablir » reste possible).
    fn try_edit_library<T, E>(
        &mut self,
        change: impl FnOnce(&mut Library) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut library = self.data.library.clone();
        let result = change(&mut library)?;
        self.push_undo_snapshot();
        self.data.library = library;
        save(&self.data);
        Ok(result)
    }

    /// Étiquettes existantes, puis noms des classes qui n'en sont pas encore.
    fn tag_suggestions<'a>(&self, existing: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let existing: Vec<&str> = existing.into_iter().collect();
        library::tag_suggestions(existing, self.data.classes.iter().map(|c| c.name.as_str()))
    }

    pub(crate) fn library_page(&mut self, ui: &mut egui::Ui) {
        let today = library::today();
        let lib = self.data.library.clone();
        let open = lib.loans.iter().filter(|l| l.is_open()).count();
        let late = lib.loans.iter().filter(|l| l.days_late(&today) > 0).count();
        let copies: u32 = lib.books.iter().map(|b| b.copies).sum();
        Self::heading(
            ui,
            "Bibliothèque",
            &format!(
                "{} livre{} • {copies} exemplaire{} • {open} prêté{} • {late} en retard",
                lib.books.len(),
                plural(lib.books.len()),
                plural(copies as usize),
                plural(open),
            ),
        );
        ui.add_space(14.0);
        self.library_toolbar(ui, &lib, open);
        ui.add_space(12.0);
        match self.shelf.tab {
            LibraryTab::Books => self.library_books(ui, &lib, &today),
            LibraryTab::Loans => self.library_loans(ui, &lib, &today),
            LibraryTab::History => self.library_history(ui, &lib),
        }
    }

    /// Onglets, recherche, ajout, import du rallye, durée des prêts.
    fn library_toolbar(&mut self, ui: &mut egui::Ui, lib: &Library, open: usize) {
        let dark = ui.visuals().dark_mode;
        widgets::tab_row(ui, |ui| {
            for (tab, label) in [
                (LibraryTab::Books, "Livres".to_owned()),
                (LibraryTab::Loans, format!("Prêts en cours ({open})")),
                (LibraryTab::History, "Historique".to_owned()),
            ] {
                if widgets::tab_item(ui, &label, self.shelf.tab == tab).clicked() {
                    self.shelf.tab = tab;
                }
            }
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add(
                egui::TextEdit::singleline(&mut self.shelf.search)
                    .hint_text("Rechercher un livre, un élève…")
                    .vertical_align(egui::Align::Center)
                    .margin(egui::Margin::symmetric(10, 4))
                    .desired_width(220.0),
            );
            if Self::accent_button(ui, "+ Ajouter un livre") {
                // Ajouté depuis le filtre « 6C » : déjà étiqueté 6C.
                let tags = match &self.shelf.filter {
                    TagFilter::Tag(tag) => vec![tag.clone()],
                    _ => vec![],
                };
                self.shelf.draft = Some(form::BookDraft::new(tags));
                self.shelf.tab = LibraryTab::Books;
            }
            self.import_rally_button(ui);
            ui.add_space(8.0);
            ui.label(RichText::new("Durée d’un prêt").color(theme::muted(dark)));
            let current = (lib.loan_days / 7).clamp(1, 8);
            let mut weeks = current;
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
            // Seulement sur un choix : une durée hors liste (fichier ancien ou
            // modifié à la main) n'est pas réécrite à chaque image.
            if weeks != current {
                self.edit_library(|lib| lib.loan_days = weeks * 7);
            }
        });
    }

    fn import_rally_button(&mut self, ui: &mut egui::Ui) {
        let quizzes: Vec<(String, Option<String>)> = self
            .data
            .classes
            .iter()
            .flat_map(|c| c.quizzes.iter())
            .map(|q| (q.title.clone(), q.cover.clone()))
            .collect();
        let clicked = ui
            .add_enabled(
                !quizzes.is_empty(),
                egui::Button::new("Importer les livres du rallye"),
            )
            .on_hover_text(
                "Crée une fiche pour chaque QCM du rallye (titre et couverture), sans doublon.",
            )
            .on_disabled_hover_text("Aucun QCM de rallye dans vos classes.")
            .clicked();
        if !clicked {
            return;
        }
        let mut added = 0;
        self.edit_library(|lib| {
            added = lib.import_rally(quizzes.iter().map(|(t, c)| (t.as_str(), c.as_deref())));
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
}
