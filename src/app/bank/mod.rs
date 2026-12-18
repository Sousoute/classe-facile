//! Page « Banque de la classe » : porte-monnaie des élèves, magasin de
//! récompenses, coffre-fort collectif et réglages des motifs.
use super::*;
use crate::bank::{self, Bank, Kind, Motive};
use crate::library::{display_date, today};
use std::time::Instant;

mod safe;
mod settings;
mod shop;
mod student;
mod wallets;

const CARD_W: f32 = 200.0;
const GAP: f32 = 14.0;
/// Durée du « +1 € » qui s'envole d'une fiche.
const FLASH_SECONDS: f32 = 1.2;
/// Frappes plus rapprochées que ce délai : une seule étape d'annulation.
const TYPING_SECONDS: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BankTab {
    #[default]
    Wallets,
    Shop,
    Safe,
    Settings,
}

/// Ce que fait un clic sur une fiche d'élève.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum CardMode {
    #[default]
    Normal,
    Select,
    Absent,
}

/// Champ de la banque tapé au clavier : sa sorte et sa ligne.
type Field = (&'static str, usize);

/// Dernière frappe : quel champ, quand, et la profondeur de la pile
/// d'annulation juste après (une annulation entre-temps la change).
struct Typing {
    field: Field,
    at: Instant,
    depth: usize,
}

#[derive(Default)]
pub(crate) struct BankUi {
    tab: BankTab,
    mode: CardMode,
    selection: Vec<u64>,
    /// Fiche ouverte (historique d'un élève).
    student: Option<u64>,
    donor: Option<u64>,
    donation: u32,
    mystery: Option<u64>,
    confirm_reset: bool,
    new_motive: String,
    new_motive_amount: i32,
    flashes: Vec<(u64, i64, Instant)>,
    typing: Option<Typing>,
}

impl BankUi {
    /// Oublie ce qui ne vaut que pour la classe quittée : sélection, fiche
    /// ouverte, donateur, tirage, confirmation de remise à zéro. L'onglet et
    /// les brouillons de motif restent.
    pub(crate) fn forget_class(&mut self) {
        *self = Self {
            tab: self.tab,
            new_motive: std::mem::take(&mut self.new_motive),
            new_motive_amount: self.new_motive_amount,
            ..Self::default()
        };
    }
}

/// Action décidée pendant l'affichage, appliquée ensuite (le dessin lit une
/// copie de la classe).
enum Action {
    Apply(Vec<u64>, Motive),
    ToggleAbsent(u64),
    ToggleSelect(u64),
    Open(u64),
    Buy(u64, usize),
}

/// Modification de la banque ; `Some(champ)` si elle vient du clavier.
type Edit = (Option<Field>, Box<dyn FnOnce(&mut Bank)>);

/// Modification tapée au clavier (regroupée pour l'annulation).
fn typed(field: Field, f: impl FnOnce(&mut Bank) + 'static) -> Edit {
    (Some(field), Box::new(f))
}

/// Modification par un clic (une étape d'annulation chacune).
fn clicked(f: impl FnOnce(&mut Bank) + 'static) -> Edit {
    (None, Box::new(f))
}

/// Petit titre en gras, lisible dans les deux thèmes.
fn title(text: &str, dark: bool) -> RichText {
    RichText::new(text)
        .family(theme::bold())
        .color(theme::text(dark))
}

/// Titre d'une carte.
fn card_title(text: &str, dark: bool) -> RichText {
    title(text, dark).size(18.0)
}

fn euros(n: impl std::fmt::Display) -> String {
    format!("{n} €")
}

/// Menu de motifs ; renvoie le motif choisi.
fn motive_menu(ui: &mut egui::Ui, bank: &Bank, gains: bool) -> Option<Motive> {
    let mut chosen = None;
    for m in bank.motive_choices(gains) {
        if ui.button(m.text()).clicked() {
            chosen = Some(m);
            ui.close();
        }
    }
    chosen
}

impl ClasseFacileApp {
    fn edit_bank<R>(&mut self, f: impl FnOnce(&mut Bank) -> R) -> Option<R> {
        self.push_undo_snapshot();
        self.bank_ui.typing = None;
        let result = self.current_mut().map(|c| f(&mut c.bank));
        save(&self.data);
        result
    }

    /// Comme `edit_bank`, mais un refus ne touche à rien : ni la banque, ni
    /// les piles « Annuler » et « Rétablir ».
    fn try_edit_bank<T, E>(
        &mut self,
        f: impl FnOnce(&mut Bank) -> Result<T, E>,
    ) -> Option<Result<T, E>> {
        let mut bank = self.current()?.bank.clone();
        let result = f(&mut bank);
        if result.is_ok() {
            self.edit_bank(|b| *b = bank);
        }
        Some(result)
    }

    /// Applique une modification. Au clavier, les lettres tapées dans le même
    /// champ forment une seule étape d'annulation, pas une par lettre.
    fn bank_edit(&mut self, (field, f): Edit) {
        let same_field = match (&self.bank_ui.typing, field) {
            (Some(t), Some(field)) => {
                t.field == field
                    && t.at.elapsed().as_secs_f32() < TYPING_SECONDS
                    && t.depth == self.undo_stack.len()
                    && self.redo_stack.is_empty()
            }
            _ => false,
        };
        if !same_field {
            self.push_undo_snapshot();
        }
        if let Some(c) = self.current_mut() {
            f(&mut c.bank);
        }
        self.bank_ui.typing = field.map(|field| Typing {
            field,
            at: Instant::now(),
            depth: self.undo_stack.len(),
        });
        save(&self.data);
    }

    fn student_name(class: &Classroom, id: u64, order: StudentOrder) -> String {
        class
            .students
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.display_name(order))
            .unwrap_or_else(|| "Élève supprimé".into())
    }

    pub(crate) fn bank_page(&mut self, ui: &mut egui::Ui) {
        let Some(class) = self.current().cloned() else {
            Self::heading(
                ui,
                "Banque de la classe",
                "Créez une classe pour ouvrir sa banque.",
            );
            return;
        };
        let dark = ui.visuals().dark_mode;
        let day = today();
        let bank = &class.bank;
        let total: u32 = class.students.iter().map(|s| bank.balance(s.id)).sum();
        Self::heading(
            ui,
            "Banque de la classe",
            &format!(
                "{} · {} dans les porte-monnaie · {} dans le coffre",
                class.name,
                euros(total),
                euros(bank.safe.total)
            ),
        );
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (tab, label) in [
                (BankTab::Wallets, "Porte-monnaie"),
                (BankTab::Shop, "Récompenses"),
                (
                    BankTab::Safe,
                    if bank.goal_reached() {
                        "Coffre-fort ★"
                    } else {
                        "Coffre-fort"
                    },
                ),
                (BankTab::Settings, "Motifs et réglages"),
            ] {
                if ui
                    .selectable_label(self.bank_ui.tab == tab, label)
                    .clicked()
                {
                    self.bank_ui.tab = tab;
                }
            }
            if self.data.bank_music.is_some() {
                ui.separator();
                let mut on = self.data.bank_music_on;
                if ui
                    .checkbox(&mut on, "Musique")
                    .on_hover_text("Couper ou remettre la musique de la banque")
                    .changed()
                {
                    self.data.bank_music_on = on;
                    save(&self.data);
                }
            }
        });
        ui.add_space(12.0);
        match self.bank_ui.tab {
            BankTab::Wallets => self.bank_wallets(ui, &class, &day, dark),
            BankTab::Shop => self.bank_shop(ui, &class, &day, dark),
            BankTab::Safe => self.bank_safe(ui, &class, &day, dark),
            BankTab::Settings => self.bank_settings(ui, &class, dark),
        }
        self.bank_student_window(ui.ctx(), &class, &day);
    }

    fn bank_action(&mut self, class: &Classroom, action: Action, day: &str) {
        let order = self.data.student_order;
        match action {
            Action::Apply(ids, motive) => {
                // Seuls les élèves de la classe affichée reçoivent quelque chose.
                let ids: Vec<u64> = ids
                    .into_iter()
                    .filter(|id| class.students.iter().any(|s| s.id == *id))
                    .collect();
                if ids.is_empty() {
                    return;
                }
                let moved = self
                    .edit_bank(|b| {
                        ids.iter()
                            .map(|&id| (id, b.apply(id, &motive, day)))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let now = Instant::now();
                for &(id, delta) in &moved {
                    if delta != 0 {
                        self.bank_ui.flashes.push((id, delta, now));
                    }
                }
                let who = if ids.len() == 1 {
                    Self::student_name(class, ids[0], order)
                } else {
                    format!("{} élèves", ids.len())
                };
                if ids.len() > 1 {
                    self.bank_ui.mode = CardMode::Normal;
                    self.bank_ui.selection.clear();
                }
                self.toast(bank::apply_message(&who, &motive, &moved));
            }
            Action::ToggleAbsent(id) => {
                self.edit_bank(|b| b.toggle_absent(id, day));
            }
            Action::ToggleSelect(id) => {
                if class.bank.is_absent(id, day) {
                    return;
                }
                let sel = &mut self.bank_ui.selection;
                if let Some(pos) = sel.iter().position(|&s| s == id) {
                    sel.remove(pos);
                } else {
                    sel.push(id);
                }
            }
            Action::Open(id) => self.bank_ui.student = Some(id),
            Action::Buy(id, index) => {
                let Some(reward) = class.bank.rewards.get(index).cloned() else {
                    return;
                };
                match self.try_edit_bank(|b| b.buy(id, index, day)) {
                    Some(Ok(left)) => {
                        self.bank_ui
                            .flashes
                            .push((id, -i64::from(reward.price), Instant::now()));
                        self.toast(format!(
                            "{} a acheté « {} ». Il reste {}.",
                            Self::student_name(class, id, order),
                            reward.name,
                            euros(left)
                        ));
                    }
                    Some(Err(e)) => self.toast(e),
                    None => {}
                }
            }
        }
    }
}
