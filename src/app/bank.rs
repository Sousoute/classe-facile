//! Page « Banque de la classe » : porte-monnaie des élèves, magasin de
//! récompenses, coffre-fort collectif et réglages des motifs.
use super::*;
use crate::bank::{self, Bank, Kind, Motive};
use crate::library::{display_date, parse_date, today};
use std::time::Instant;

const CARD_W: f32 = 200.0;
const GAP: f32 = 14.0;
/// Durée du « +1 € » qui s'envole d'une fiche.
const FLASH_SECONDS: f32 = 1.2;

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
    /// Dernière frappe dans un champ de la banque.
    typed: Option<Instant>,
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

type Edit = (bool, Box<dyn FnOnce(&mut Bank)>);

/// Modification tapée au clavier (regroupée pour l'annulation).
fn typed(f: impl FnOnce(&mut Bank) + 'static) -> Edit {
    (true, Box::new(f))
}

/// Modification par un clic (une étape d'annulation chacune).
fn clicked(f: impl FnOnce(&mut Bank) + 'static) -> Edit {
    (false, Box::new(f))
}

/// Petit titre en gras, lisible dans les deux thèmes.
fn title(text: &str, dark: bool) -> RichText {
    RichText::new(text)
        .family(theme::bold())
        .color(theme::text(dark))
}

fn euros(n: impl std::fmt::Display) -> String {
    format!("{n} €")
}

/// Motifs de gain (ou de retrait), plus « sans motif » en dernier.
fn motives(bank: &Bank, gains: bool) -> Vec<Motive> {
    let mut list: Vec<Motive> = bank
        .motives
        .iter()
        .filter(|m| (m.amount > 0) == gains && m.amount != 0)
        .cloned()
        .collect();
    list.push(Motive {
        label: String::new(),
        amount: if gains { 1 } else { -1 },
    });
    list
}

fn motive_text(m: &Motive) -> String {
    let label = if m.label.is_empty() {
        "Sans motif"
    } else {
        &m.label
    };
    if m.amount > 0 {
        format!("+{} €   {label}", m.amount)
    } else {
        format!("−{} €   {label}", m.amount.unsigned_abs())
    }
}

/// Menu de motifs ; renvoie le motif choisi.
fn motive_menu(ui: &mut egui::Ui, bank: &Bank, gains: bool) -> Option<Motive> {
    let mut chosen = None;
    for m in motives(bank, gains) {
        if ui.button(motive_text(&m)).clicked() {
            chosen = Some(m);
            ui.close();
        }
    }
    chosen
}

impl ClasseFacileApp {
    fn edit_bank<R>(&mut self, f: impl FnOnce(&mut Bank) -> R) -> Option<R> {
        self.push_undo_snapshot();
        let result = self.current_mut().map(|c| f(&mut c.bank));
        save(&self.data);
        result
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
                (BankTab::Wallets, "Porte-monnaie".to_owned()),
                (BankTab::Shop, "Récompenses".to_owned()),
                (
                    BankTab::Safe,
                    if bank.goal_reached() {
                        "Coffre-fort ★".to_owned()
                    } else {
                        "Coffre-fort".to_owned()
                    },
                ),
                (BankTab::Settings, "Motifs et réglages".to_owned()),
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

    // ── Porte-monnaie ───────────────────────────────────────────────────────

    fn bank_wallets(&mut self, ui: &mut egui::Ui, class: &Classroom, day: &str, dark: bool) {
        let bank = &class.bank;
        let order = self.data.student_order;
        let absents = bank.absents_on(day).len();
        let present: Vec<u64> = class
            .students
            .iter()
            .map(|s| s.id)
            .filter(|&id| !bank.is_absent(id, day))
            .collect();
        let mut action = None;
        if class.students.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Ajoutez d’abord des élèves dans la page Élèves.")
                        .color(theme::muted(dark)),
                );
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let mode = self.bank_ui.mode;
            if ui
                .selectable_label(
                    mode == CardMode::Absent,
                    format!("Absents du jour ({absents})"),
                )
                .on_hover_text("Les absents ne reçoivent rien des gains collectifs. La liste se vide le lendemain.")
                .clicked()
            {
                self.bank_ui.mode = if mode == CardMode::Absent {
                    CardMode::Normal
                } else {
                    CardMode::Absent
                };
            }
            if ui
                .selectable_label(mode == CardMode::Select, "Choisir des élèves")
                .clicked()
            {
                self.bank_ui.mode = if mode == CardMode::Select {
                    CardMode::Normal
                } else {
                    CardMode::Select
                };
                self.bank_ui.selection.clear();
            }
            ui.separator();
            if mode == CardMode::Select {
                let n = self.bank_ui.selection.len();
                if ui.button("Tout sélectionner").clicked() {
                    self.bank_ui.selection = present.clone();
                }
                if ui.button("Aucun").clicked() {
                    self.bank_ui.selection.clear();
                }
                ui.add_enabled_ui(n > 0, |ui| {
                    ui.menu_button(format!("Gain pour {n} élève(s)…"), |ui| {
                        if let Some(m) = motive_menu(ui, bank, true) {
                            action = Some(Action::Apply(self.bank_ui.selection.clone(), m));
                        }
                    });
                });
            } else {
                ui.menu_button(
                    format!("Gain pour toute la classe ({})…", present.len()),
                    |ui| {
                        if let Some(m) = motive_menu(ui, bank, true) {
                            action = Some(Action::Apply(present.clone(), m));
                        }
                    },
                )
                .response
                .on_hover_text("Les absents du jour ne reçoivent rien.");
            }
        });
        ui.add_space(4.0);
        let hint = match self.bank_ui.mode {
            CardMode::Normal => {
                "« + » et « − » : choisir le motif. Cliquer sur un nom ouvre l’historique de l’élève."
            }
            CardMode::Select => "Cliquer sur les fiches des élèves à récompenser ensemble.",
            CardMode::Absent => {
                "Cliquer sur les élèves absents aujourd’hui, puis refermer « Absents du jour »."
            }
        };
        ui.label(RichText::new(hint).size(13.0).color(theme::muted(dark)));
        ui.add_space(12.0);

        self.bank_ui
            .flashes
            .retain(|(_, _, t)| t.elapsed().as_secs_f32() < FLASH_SECONDS);
        if !self.bank_ui.flashes.is_empty() {
            ui.ctx().request_repaint();
        }
        let students: Vec<&Student> = class.students.iter().collect();
        let per_row = (((ui.available_width() + GAP) / (CARD_W + GAP)) as usize).max(1);
        for (r, row) in students.chunks(per_row).enumerate() {
            if r > 0 {
                ui.add_space(GAP);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                for &student in row {
                    let card = ui.allocate_ui_with_layout(
                        Vec2::new(CARD_W, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.wallet_card(ui, bank, student, day, order, dark),
                    );
                    if let Some(a) = card.inner {
                        action = Some(a);
                    }
                }
            });
        }

        if let Some(action) = action {
            self.bank_action(class, action, day);
        }
    }

    fn wallet_card(
        &mut self,
        ui: &mut egui::Ui,
        bank: &Bank,
        student: &Student,
        day: &str,
        order: StudentOrder,
        dark: bool,
    ) -> Option<Action> {
        let id = student.id;
        let mode = self.bank_ui.mode;
        let absent = bank.is_absent(id, day);
        let selected = mode == CardMode::Select && self.bank_ui.selection.contains(&id);
        let balance = bank.balance(id);
        let mut action = None;
        let frame = egui::Frame::new()
            .fill(if selected {
                theme::selected_fill(dark)
            } else if absent {
                theme::subtle_fill(dark)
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
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(CARD_W - 24.0);
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                let faded = |c: Color32| if absent { c.gamma_multiply(0.5) } else { c };
                let name = ui.add(
                    egui::Label::new(
                        RichText::new(student.display_name(order))
                            .size(15.0)
                            .family(theme::bold())
                            .color(faded(theme::text(dark))),
                    )
                    .truncate()
                    .sense(egui::Sense::click()),
                );
                if mode == CardMode::Normal && name.on_hover_text("Voir l’historique").clicked() {
                    action = Some(Action::Open(id));
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(euros(balance))
                            .size(30.0)
                            .family(theme::bold())
                            .color(faded(theme::accent_text(dark))),
                    );
                    if absent {
                        crate::app::meeting::badge(ui, "Absent", theme::muted(dark), false, 11.0);
                    }
                });
                ui.label(
                    RichText::new(bank::split(balance))
                        .size(11.5)
                        .color(theme::muted(dark)),
                );
                ui.add_space(4.0);
                if mode == CardMode::Normal {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add_enabled_ui(!absent, |ui| {
                            ui.menu_button(RichText::new("  +  ").family(theme::bold()), |ui| {
                                if let Some(m) = motive_menu(ui, bank, true) {
                                    action = Some(Action::Apply(vec![id], m));
                                }
                            });
                        });
                        if bank.withdrawals {
                            ui.add_enabled_ui(balance > 0, |ui| {
                                ui.menu_button(
                                    RichText::new("  −  ").family(theme::bold()),
                                    |ui| {
                                        if let Some(m) = motive_menu(ui, bank, false) {
                                            action = Some(Action::Apply(vec![id], m));
                                        }
                                    },
                                );
                            });
                        }
                    });
                } else {
                    // Même hauteur de fiche quel que soit le mode.
                    ui.add_space(ui.spacing().interact_size.y);
                }
            });
        let rect = frame.response.rect;
        if mode != CardMode::Normal {
            let response = ui.interact(rect, ui.id().with(("bank-card", id)), egui::Sense::click());
            if response.clicked() {
                action = Some(if mode == CardMode::Absent {
                    Action::ToggleAbsent(id)
                } else {
                    Action::ToggleSelect(id)
                });
            }
            if mode == CardMode::Select && !absent {
                crate::app::library::paint_check(
                    ui,
                    rect.shrink(4.0),
                    selected,
                    theme::accent(dark),
                );
            }
        }
        // « +1 € » qui monte et s'efface au-dessus de la fiche.
        for (_, delta, started) in self.bank_ui.flashes.iter().filter(|f| f.0 == id) {
            let t = started.elapsed().as_secs_f32() / FLASH_SECONDS;
            let (text, color) = if *delta >= 0 {
                (format!("+{} €", delta), theme::accent_text(dark))
            } else {
                (
                    format!("−{} €", delta.unsigned_abs()),
                    Color32::from_rgb(214, 84, 84),
                )
            };
            ui.painter().text(
                Pos2::new(rect.right() - 40.0, rect.top() + 62.0 - 24.0 * t),
                egui::Align2::CENTER_CENTER,
                text,
                theme::bold_font(22.0),
                color.gamma_multiply(1.0 - t),
            );
        }
        action
    }

    fn bank_action(&mut self, class: &Classroom, action: Action, day: &str) {
        let order = self.data.student_order;
        match action {
            Action::Apply(ids, motive) => {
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
                let why = if motive.label.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", motive.label)
                };
                let message = if motive.amount >= 0 {
                    format!("+{} € pour {who}{why}", motive.amount)
                } else if moved.iter().all(|m| m.1 == 0) {
                    format!("{who} n’a plus rien dans son porte-monnaie.")
                } else {
                    format!("−{} € pour {who}{why}", -moved[0].1)
                };
                if ids.len() > 1 {
                    self.bank_ui.mode = CardMode::Normal;
                    self.bank_ui.selection.clear();
                }
                self.toast(message);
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
                let reward = class.bank.rewards.get(index).map(|r| r.name.clone());
                match self.edit_bank(|b| b.buy(id, index, day)) {
                    Some(Ok(left)) => {
                        self.bank_ui.flashes.push((
                            id,
                            -i64::from(class.bank.rewards[index].price),
                            Instant::now(),
                        ));
                        self.toast(format!(
                            "{} a acheté « {} ». Il reste {}.",
                            Self::student_name(class, id, order),
                            reward.unwrap_or_default(),
                            euros(left)
                        ));
                    }
                    Some(Err(e)) => {
                        // Rien n'a changé : l'annulation n'a rien à défaire.
                        self.undo_stack.pop();
                        self.toast(e);
                    }
                    None => {}
                }
            }
        }
    }

    /// Fenêtre d'un élève : solde, bilan de la semaine, motifs, historique.
    fn bank_student_window(&mut self, ctx: &egui::Context, class: &Classroom, day: &str) {
        let Some(id) = self.bank_ui.student else {
            return;
        };
        let Some(student) = class.students.iter().find(|s| s.id == id) else {
            self.bank_ui.student = None;
            return;
        };
        let bank = &class.bank;
        let order = self.data.student_order;
        let mut open = true;
        let week_start = parse_date(day).map(|d| {
            // Lundi de la semaine en cours (le 1er janvier 1970 était un jeudi).
            let monday = d - (d + 3).rem_euclid(7);
            crate::library::format_iso(monday)
        });
        egui::Window::new(format!("Porte-monnaie de {}", student.display_name(order)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                let dark = ui.visuals().dark_mode;
                ui.spacing_mut().interact_size.y = 0.0;
                let balance = bank.balance(id);
                ui.label(
                    RichText::new(euros(balance))
                        .size(30.0)
                        .family(theme::bold())
                        .color(theme::accent_text(dark)),
                );
                ui.label(RichText::new(bank::split(balance)).color(theme::muted(dark)));
                ui.add_space(8.0);
                let week = bank.summary(id, week_start.as_deref());
                let all = bank.summary(id, None);
                egui::Grid::new("bank-summary")
                    .num_columns(3)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("");
                        ui.label(title("Cette semaine", dark));
                        ui.label(title("Depuis le début", dark));
                        ui.end_row();
                        for (label, w, a) in [
                            ("Gagné", week.gained, all.gained),
                            ("Retiré", week.lost, all.lost),
                            ("Dépensé", week.spent, all.spent),
                            ("Donné au coffre", week.given, all.given),
                        ] {
                            ui.label(label);
                            ui.label(euros(w));
                            ui.label(euros(a));
                            ui.end_row();
                        }
                    });
                let counts = bank.motive_counts(id);
                if !counts.is_empty() {
                    ui.add_space(10.0);
                    ui.label(title("Motifs", dark));
                    ui.horizontal_wrapped(|ui| {
                        for (label, gain, n) in counts.iter().take(10) {
                            let color = if *gain {
                                theme::accent(dark)
                            } else {
                                Color32::from_rgb(214, 84, 84)
                            };
                            crate::app::meeting::badge(
                                ui,
                                &format!("{label} × {n}"),
                                color,
                                false,
                                12.0,
                            );
                        }
                    });
                }
                ui.add_space(10.0);
                ui.label(title("Derniers mouvements", dark));
                let entries: Vec<_> = bank
                    .history
                    .iter()
                    .rev()
                    .filter(|e| e.student_id == Some(id))
                    .take(40)
                    .collect();
                if entries.is_empty() {
                    ui.label(
                        RichText::new("Aucun mouvement pour l’instant.").color(theme::muted(dark)),
                    );
                }
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for e in entries {
                            let (sign, what) = match e.kind {
                                Kind::Gain => ("+", e.label.as_str()),
                                Kind::Retrait => ("−", e.label.as_str()),
                                Kind::Achat => ("−", e.label.as_str()),
                                Kind::Don => ("−", "Don au coffre"),
                                Kind::Coffre => ("", e.label.as_str()),
                            };
                            let what = match (e.kind, what.is_empty()) {
                                (Kind::Achat, _) => format!("Achat : {what}"),
                                (_, true) => "Sans motif".to_owned(),
                                _ => what.to_owned(),
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(display_date(&e.date))
                                        .size(12.0)
                                        .color(theme::muted(dark)),
                                );
                                ui.label(
                                    RichText::new(format!("{sign}{} €", e.amount))
                                        .family(theme::bold())
                                        .color(if sign == "+" {
                                            theme::accent_text(dark)
                                        } else {
                                            Color32::from_rgb(214, 84, 84)
                                        }),
                                );
                                ui.label(what);
                            });
                        }
                    });
            });
        if !open {
            self.bank_ui.student = None;
        }
    }

    // ── Magasin ─────────────────────────────────────────────────────────────

    fn bank_shop(&mut self, ui: &mut egui::Ui, class: &Classroom, day: &str, dark: bool) {
        let bank = &class.bank;
        let order = self.data.student_order;
        let mut action = None;
        let mut edit: Option<Edit> = None;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Magasin des récompenses")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new("Les noms et les prix se modifient directement. « Acheter » ne propose que les élèves qui ont assez.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
            ui.add_space(10.0);
            egui::Grid::new("bank-rewards")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    for (i, reward) in bank.rewards.iter().enumerate() {
                        let mut name = reward.name.clone();
                        let r = ui.add_sized([300.0, 30.0], egui::TextEdit::singleline(&mut name));
                        if r.changed() {
                            edit = Some(typed(move |b: &mut Bank| b.rewards[i].name = name));
                        }
                        let mut price = reward.price;
                        if ui
                            .add(egui::DragValue::new(&mut price).range(0..=999).suffix(" €"))
                            .changed()
                        {
                            edit = Some(typed(move |b: &mut Bank| b.rewards[i].price = price));
                        }
                        let buyers: Vec<&Student> = class
                            .students
                            .iter()
                            .filter(|s| {
                                bank.balance(s.id) >= reward.price && !bank.is_absent(s.id, day)
                            })
                            .collect();
                        ui.add_enabled_ui(!buyers.is_empty(), |ui| {
                            ui.menu_button(format!("Acheter ({})…", buyers.len()), |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(320.0)
                                    .show(ui, |ui| {
                                        for s in &buyers {
                                            if ui
                                                .button(format!(
                                                    "{}   {}",
                                                    s.display_name(order),
                                                    euros(bank.balance(s.id))
                                                ))
                                                .clicked()
                                            {
                                                action = Some(Action::Buy(s.id, i));
                                                ui.close();
                                            }
                                        }
                                    });
                            })
                            .response
                            .on_disabled_hover_text("Aucun élève présent n’a assez d’argent.");
                        });
                        if ui
                            .small_button("×")
                            .on_hover_text("Supprimer la récompense")
                            .clicked()
                        {
                            edit = Some(clicked(move |b: &mut Bank| {
                                b.rewards.remove(i);
                            }));
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            if ui.button("+ Ajouter une récompense").clicked() {
                edit = Some(clicked(|b: &mut Bank| {
                    b.rewards.push(bank::Reward {
                        name: "Nouvelle récompense".into(),
                        price: 5,
                    })
                }));
            }
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            ui.label(
                RichText::new("Derniers achats")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            let purchases: Vec<_> = bank
                .history
                .iter()
                .rev()
                .filter(|e| e.kind == Kind::Achat)
                .take(30)
                .collect();
            if purchases.is_empty() {
                ui.label(RichText::new("Aucun achat pour l’instant.").color(theme::muted(dark)));
            }
            for e in purchases {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(display_date(&e.date))
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                    ui.label(
                        RichText::new(Self::student_name(class, e.student_id.unwrap_or(0), order))
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    ui.label(format!("« {} » · {}", e.label, euros(e.amount)));
                });
            }
        });
        if let Some((typing, f)) = edit {
            self.bank_edit(typing, f);
        }
        if let Some(a) = action {
            self.bank_action(class, a, day);
        }
    }

    /// Applique une modification. Au clavier, les lettres tapées dans le même
    /// champ forment une seule étape d'annulation, pas une par lettre.
    fn bank_edit(&mut self, typing: bool, f: impl FnOnce(&mut Bank)) {
        let recent = self
            .bank_ui
            .typed
            .is_some_and(|t| t.elapsed().as_secs_f32() < 2.0);
        if !(typing && recent) {
            self.push_undo_snapshot();
        }
        if let Some(c) = self.current_mut() {
            f(&mut c.bank);
        }
        self.bank_ui.typed = typing.then(Instant::now);
        save(&self.data);
    }

    // ── Coffre-fort ─────────────────────────────────────────────────────────

    fn bank_safe(&mut self, ui: &mut egui::Ui, class: &Classroom, day: &str, dark: bool) {
        let bank = &class.bank;
        let order = self.data.student_order;
        let safe = &bank.safe;
        let mut edit: Option<Edit> = None;
        Self::card(ui, |ui| {
            let mut goal_name = safe.goal_name.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut goal_name)
                        .font(theme::bold_font(18.0))
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                edit = Some(typed(move |b: &mut Bank| b.safe.goal_name = goal_name));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Objectif");
                let mut goal = safe.goal;
                if ui
                    .add(egui::DragValue::new(&mut goal).range(1..=9999).suffix(" €"))
                    .changed()
                {
                    edit = Some(typed(move |b: &mut Bank| b.safe.goal = goal));
                }
            });
            ui.add_space(10.0);
            let progress = if safe.goal == 0 {
                0.0
            } else {
                (safe.total as f32 / safe.goal as f32).min(1.0)
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} / {}", euros(safe.total), euros(safe.goal)))
                        .size(28.0)
                        .family(theme::bold())
                        .color(theme::accent_text(dark)),
                );
                ui.label(RichText::new(bank::split(safe.total)).color(theme::muted(dark)));
            });
            ui.add(
                egui::ProgressBar::new(progress)
                    .desired_height(14.0)
                    .fill(theme::accent(dark)),
            );
            ui.add_space(6.0);
            if bank.goal_reached() {
                ui.label(
                    RichText::new("★ Objectif atteint ! La classe a gagné sa récompense.")
                        .size(16.0)
                        .family(theme::bold())
                        .color(theme::accent_text(dark)),
                );
                if ui.button("Récompense donnée : vider le coffre").clicked() {
                    let goal = safe.goal;
                    let name = safe.goal_name.clone();
                    edit = Some(clicked(move |b: &mut Bank| {
                        b.safe_change(-i64::from(goal), &format!("Récompense : {name}"), &today())
                    }));
                }
            } else {
                ui.label(
                    RichText::new(format!(
                        "Encore {} pour atteindre l’objectif.",
                        euros(safe.goal - safe.total)
                    ))
                    .color(theme::muted(dark)),
                );
            }
        });
        ui.add_space(14.0);
        let present: Vec<&Student> = class
            .students
            .iter()
            .filter(|s| !bank.is_absent(s.id, day))
            .collect();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let width = ((ui.available_width() - 36.0) / 3.0).max(220.0);
            let column = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        Self::card(ui, |ui| {
                            ui.set_width(width - 40.0);
                            add(ui)
                        })
                    },
                );
            };
            column(ui, &mut |ui| {
                ui.label(title("Euro collectif", dark));
                ui.label(
                    RichText::new("Pour la classe entière, sans toucher aux porte-monnaie.")
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                ui.horizontal(|ui| {
                    if Self::accent_button(ui, "+1 € pour la classe") {
                        edit = Some(clicked(|b: &mut Bank| {
                            b.safe_change(1, "Euro collectif", &today())
                        }));
                    }
                    if ui.button("−1 €").clicked() {
                        edit = Some(clicked(|b: &mut Bank| {
                            b.safe_change(-1, "Retrait du coffre", &today())
                        }));
                    }
                });
            });
            column(ui, &mut |ui| {
                ui.label(title("Don d’un élève", dark));
                ui.label(
                    RichText::new("L’argent passe du porte-monnaie au coffre.")
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                let donor = self.bank_ui.donor;
                let label = donor
                    .map(|id| Self::student_name(class, id, order))
                    .unwrap_or_else(|| "Choisir un élève".into());
                egui::ComboBox::from_id_salt("bank-donor")
                    .selected_text(label)
                    .width(width - 60.0)
                    .show_ui(ui, |ui| {
                        for s in &present {
                            let text = format!(
                                "{}   {}",
                                s.display_name(order),
                                euros(bank.balance(s.id))
                            );
                            ui.selectable_value(&mut self.bank_ui.donor, Some(s.id), text);
                        }
                    });
                ui.horizontal(|ui| {
                    if self.bank_ui.donation == 0 {
                        self.bank_ui.donation = 1;
                    }
                    ui.add(
                        egui::DragValue::new(&mut self.bank_ui.donation)
                            .range(1..=999)
                            .suffix(" €"),
                    );
                    if ui
                        .add_enabled(donor.is_some(), egui::Button::new("Déposer"))
                        .clicked()
                        && let Some(id) = donor
                    {
                        let amount = self.bank_ui.donation;
                        let name = Self::student_name(class, id, order);
                        match self.edit_bank(|b| b.donate(id, amount, &today())) {
                            Some(Ok(())) => self.toast(format!(
                                "{name} a déposé {} dans le coffre. Merci !",
                                euros(amount)
                            )),
                            Some(Err(e)) => {
                                self.undo_stack.pop();
                                self.toast(e);
                            }
                            None => {}
                        }
                    }
                });
            });
            column(ui, &mut |ui| {
                ui.label(title("Élève mystère", dark));
                ui.label(
                    RichText::new("Tirage parmi les présents ; rien n’est ajouté tout seul.")
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                let text = self
                    .bank_ui
                    .mystery
                    .map(|id| Self::student_name(class, id, order))
                    .unwrap_or_else(|| "Prêt pour un tirage…".into());
                ui.label(RichText::new(text).size(18.0).family(theme::bold()));
                if ui
                    .add_enabled(
                        !present.is_empty(),
                        egui::Button::new("Tirer un élève mystère"),
                    )
                    .clicked()
                {
                    let mut random = [0u8; 8];
                    if getrandom::fill(&mut random).is_ok() {
                        let i = (u64::from_ne_bytes(random) % present.len() as u64) as usize;
                        self.bank_ui.mystery = Some(present[i].id);
                    }
                }
            });
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            ui.label(
                RichText::new("Historique du coffre")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            let lines: Vec<_> = bank
                .history
                .iter()
                .rev()
                .filter(|e| matches!(e.kind, Kind::Coffre | Kind::Don))
                .take(30)
                .collect();
            if lines.is_empty() {
                ui.label(RichText::new("Le coffre est encore vide.").color(theme::muted(dark)));
            }
            for e in lines {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(display_date(&e.date))
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                    let out = e.kind == Kind::Coffre && e.label.starts_with('−');
                    ui.label(
                        RichText::new(format!("{}{} €", if out { "−" } else { "+" }, e.amount))
                            .family(theme::bold()),
                    );
                    if e.kind == Kind::Don {
                        ui.label(format!(
                            "Don de {}",
                            Self::student_name(class, e.student_id.unwrap_or(0), order)
                        ));
                    } else {
                        ui.label(e.label.trim_start_matches("− "));
                    }
                });
            }
        });
        if let Some((typing, f)) = edit {
            self.bank_edit(typing, f);
        }
    }

    // ── Réglages ────────────────────────────────────────────────────────────

    fn bank_settings(&mut self, ui: &mut egui::Ui, class: &Classroom, dark: bool) {
        let bank = &class.bank;
        let mut edit: Option<Edit> = None;
        self.bank_music_card(ui, dark);
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Motifs")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new("Un motif nomme un comportement observable. Montant positif : gain ; négatif : retrait.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            egui::Grid::new("bank-motives")
                .num_columns(3)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    for (i, m) in bank.motives.iter().enumerate() {
                        let mut label = m.label.clone();
                        if ui
                            .add_sized([280.0, 30.0], egui::TextEdit::singleline(&mut label))
                            .changed()
                        {
                            edit = Some(typed(move |b: &mut Bank| b.motives[i].label = label));
                        }
                        let mut amount = m.amount;
                        if ui
                            .add(
                                egui::DragValue::new(&mut amount)
                                    .range(-10..=10)
                                    .suffix(" €"),
                            )
                            .changed()
                            && amount != 0
                        {
                            edit = Some(typed(move |b: &mut Bank| b.motives[i].amount = amount));
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text("Supprimer le motif")
                            .clicked()
                        {
                            edit = Some(clicked(move |b: &mut Bank| {
                                b.motives.remove(i);
                            }));
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.bank_ui.new_motive)
                        .hint_text("Nouveau motif (ex. : Prise de parole)")
                        .desired_width(280.0),
                );
                if self.bank_ui.new_motive_amount == 0 {
                    self.bank_ui.new_motive_amount = 1;
                }
                ui.add(
                    egui::DragValue::new(&mut self.bank_ui.new_motive_amount)
                        .range(-10..=10)
                        .suffix(" €"),
                );
                let label = self.bank_ui.new_motive.trim().to_owned();
                let amount = self.bank_ui.new_motive_amount;
                if ui
                    .add_enabled(
                        !label.is_empty() && amount != 0,
                        egui::Button::new("Ajouter"),
                    )
                    .clicked()
                {
                    self.bank_ui.new_motive.clear();
                    edit = Some(clicked(move |b: &mut Bank| {
                        b.motives.push(Motive { label, amount })
                    }));
                }
            });
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            let mut withdrawals = bank.withdrawals;
            if ui
                .checkbox(
                    &mut withdrawals,
                    "Autoriser les retraits (bouton « − » sur les fiches)",
                )
                .changed()
            {
                edit = Some(clicked(move |b: &mut Bank| b.withdrawals = withdrawals));
            }
            ui.label(
                RichText::new("Sans retraits, la banque ne fait que reconnaître ce qui va bien.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Remise à zéro")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new("Vide les porte-monnaie, le coffre et l’historique de cette classe. Les motifs et le magasin sont gardés ; « Annuler » permet de revenir en arrière.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.bank_ui.confirm_reset, "Je confirme");
                if ui
                    .add_enabled(
                        self.bank_ui.confirm_reset,
                        egui::Button::new("Tout remettre à zéro"),
                    )
                    .clicked()
                {
                    self.bank_ui.confirm_reset = false;
                    self.edit_bank(Bank::reset_money);
                    self.toast(format!("Banque de la {} remise à zéro.", class.name));
                }
            });
        });
        if let Some((typing, f)) = edit {
            self.bank_edit(typing, f);
        }
    }
}

impl ClasseFacileApp {
    /// Lance la musique en entrant dans l'onglet Banque, l'arrête en sortant.
    pub(crate) fn update_music(&mut self) {
        let wanted = (self.page == Page::Banque && self.data.bank_music_on)
            .then(|| self.data.bank_music.clone())
            .flatten();
        match wanted {
            Some(path) => {
                let volume = self.data.bank_music_volume.clamp(0.0, 1.0);
                if let Some(error) = self.music.play_loop(std::path::Path::new(&path), volume) {
                    self.toast(format!("Musique de la banque : {error}."));
                }
            }
            None => self.music.stop(),
        }
    }

    fn bank_music_card(&mut self, ui: &mut egui::Ui, dark: bool) {
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Musique de la banque")
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(
                    "Jouée en boucle tant que l’onglet Banque est ouvert. Le fichier est recopié sur cet ordinateur.",
                )
                .size(13.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if self.data.bank_music.is_some() {
                    "Changer de musique…"
                } else {
                    "Choisir une musique…"
                };
                if ui.button(label).clicked()
                    && let Some(source) = rfd::FileDialog::new()
                        .add_filter("Musique", &crate::media::MUSIC_EXTENSIONS)
                        .pick_file()
                {
                    match crate::media::store_music(&source) {
                        Ok(path) => {
                            if let Some(old) = self.data.bank_music.replace(path) {
                                let _ = fs::remove_file(old);
                            }
                            self.data.bank_music_on = true;
                            self.music.reset_failure();
                            save(&self.data);
                            self.toast("Musique enregistrée : elle joue dans l’onglet Banque.");
                        }
                        Err(error) => self.toast(format!("Musique non ajoutée : {error}.")),
                    }
                }
                if self.data.bank_music.is_some() && ui.button("Retirer la musique").clicked() {
                    if let Some(old) = self.data.bank_music.take() {
                        let _ = fs::remove_file(old);
                    }
                    save(&self.data);
                }
            });
            if self.data.bank_music.is_some() {
                ui.add_space(6.0);
                let mut on = self.data.bank_music_on;
                if ui.checkbox(&mut on, "Jouer la musique").changed() {
                    self.data.bank_music_on = on;
                    save(&self.data);
                }
                ui.horizontal(|ui| {
                    ui.label("Volume");
                    let mut volume = (self.data.bank_music_volume * 100.0).round();
                    let slider = ui.add(egui::Slider::new(&mut volume, 0.0..=100.0).suffix(" %"));
                    if slider.changed() {
                        self.data.bank_music_volume = volume / 100.0;
                    }
                    if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                        save(&self.data);
                    }
                });
            }
        });
    }
}
