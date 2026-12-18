//! Onglets du carnet : un par période, plus « Tout » ; créer, renommer,
//! supprimer un onglet.

use super::*;

/// Où placer le curseur quand le champ du nom d'onglet le reprend.
#[derive(Clone, Copy)]
pub(super) enum TabFocus {
    /// Champ qui s'ouvre : l'ancien nom est sélectionné, on tape le nouveau.
    SelectAll,
    /// Nom refusé : curseur à la fin, pour le corriger sans tout retaper.
    End,
}

/// Demande faite depuis un onglet (menu du clic droit).
enum TabAction {
    Rename(String),
    Remove(String),
}

impl ClasseFacileApp {
    /// Onglets du carnet : un par période, plus « Tout ».
    pub(crate) fn gradebook_tabs(&mut self, ui: &mut egui::Ui) {
        let Some((periods, counts)) = self.current().map(|c| {
            let counts = c
                .periods
                .iter()
                .map(|p| c.grades.iter().filter(|g| &g.period == p).count())
                .collect::<Vec<_>>();
            (c.periods.clone(), counts)
        }) else {
            return;
        };
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.all_tab_button(ui);
            for (i, period) in periods.iter().enumerate() {
                action = self.tab_button(ui, i, period, counts[i]).or(action.take());
            }
            if ui
                .add(egui::Button::new(RichText::new("+").size(18.0)).min_size(Vec2::splat(32.0)))
                .on_hover_text("Nouvel onglet (Grammaire T1, Fluence, Écriture…)")
                .clicked()
            {
                self.sheet.tab_draft = Some((None, String::new()));
                self.sheet.tab_focus = Some(TabFocus::SelectAll);
            }
        });
        match action {
            Some(TabAction::Rename(old)) => {
                self.sheet.tab_draft = Some((Some(old.clone()), old));
                self.sheet.tab_focus = Some(TabFocus::SelectAll);
            }
            Some(TabAction::Remove(name)) => self.remove_tab(&name),
            None => {}
        }
        self.tab_editor(ui, &periods);
    }

    fn all_tab_button(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let all = self.selected_period == ALL_TABS;
        if ui
            .add(
                egui::Button::new(RichText::new("Tout").family(theme::bold()).color(if all {
                    Color32::WHITE
                } else {
                    theme::text(dark)
                }))
                .fill(if all { INK } else { theme::subtle_fill(dark) })
                .corner_radius(8)
                .min_size(Vec2::new(0.0, 32.0)),
            )
            .on_hover_text("Toutes les évaluations de l'année")
            .clicked()
        {
            self.selected_period = ALL_TABS.into();
        }
    }

    /// Onglet coloré d'une période ; clic droit pour le renommer ou le supprimer.
    fn tab_button(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        period: &str,
        count: usize,
    ) -> Option<TabAction> {
        let fill = tab_color(index);
        let selected = self.selected_period == period;
        let response = ui
            .add(
                egui::Button::new(
                    RichText::new(period)
                        .family(theme::bold())
                        .color(text_on(fill)),
                )
                .fill(fill)
                .stroke(if selected {
                    Stroke::new(2.5, theme::text(ui.visuals().dark_mode))
                } else {
                    Stroke::NONE
                })
                .corner_radius(8)
                .min_size(Vec2::new(0.0, 32.0)),
            )
            .on_hover_text(format!(
                "{count} évaluation{} — clic droit pour renommer",
                if count > 1 { "s" } else { "" }
            ));
        if response.clicked() {
            self.selected_period = period.to_owned();
            self.grades.tab_chosen(period);
        }
        let mut action = None;
        response.context_menu(|ui| {
            if ui.button("Renommer l'onglet").clicked() {
                action = Some(TabAction::Rename(period.to_owned()));
                ui.close();
            }
            if ui
                .add_enabled(count == 0, egui::Button::new("Supprimer l'onglet"))
                .on_disabled_hover_text("Seul un onglet sans évaluation peut être supprimé.")
                .clicked()
            {
                action = Some(TabAction::Remove(period.to_owned()));
                ui.close();
            }
        });
        action
    }

    fn remove_tab(&mut self, name: &str) {
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            class.remove_period(name);
        }
        if self.selected_period == name {
            self.selected_period = ALL_TABS.into();
        }
        save(&self.data);
    }

    /// Champ « Nom de l'onglet » (création) ou « Nouveau nom » (renommage).
    /// Le champ prend le curseur dès qu'il s'ouvre (en renommage, l'ancien nom
    /// est sélectionné : on tape directement le nouveau) ; Échap annule.
    fn tab_editor(&mut self, ui: &mut egui::Ui, periods: &[String]) {
        let focus = std::mem::take(&mut self.sheet.tab_focus);
        let Some((old, text)) = &mut self.sheet.tab_draft else {
            return;
        };
        let old = old.clone();
        let (mut submit, mut close) = (false, false);
        ui.horizontal(|ui| {
            ui.label(if old.is_some() {
                "Nouveau nom"
            } else {
                "Nom de l'onglet"
            });
            let mut output = egui::TextEdit::singleline(text)
                .hint_text("Ex. Grammaire T1")
                .desired_width(200.0)
                .show(ui);
            let response = output.response.clone();
            if let Some(focus) = focus {
                response.request_focus();
                let len = text.chars().count();
                let start = match focus {
                    TabFocus::SelectAll => 0,
                    TabFocus::End => len,
                };
                output
                    .state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(start),
                        egui::text::CCursor::new(len),
                    )));
                output.state.store(ui.ctx(), response.id);
            }
            let left = response.lost_focus();
            submit = left && ui.input(|i| i.key_pressed(egui::Key::Enter));
            close = left && ui.input(|i| i.key_pressed(egui::Key::Escape));
            submit |= ui.button("Valider").clicked();
            close |= ui.button("Annuler").clicked();
        });
        let name = text.trim().to_owned();
        if submit {
            let taken = periods.contains(&name) && old.as_deref() != Some(name.as_str());
            if name.is_empty() || taken {
                self.toast("Choisissez un nom d'onglet qui n'existe pas déjà.");
                self.sheet.tab_focus = Some(TabFocus::End);
            } else {
                self.save_tab(old.as_deref(), &name);
                close = true;
            }
        }
        if close {
            self.sheet.tab_draft = None;
        }
    }

    /// Crée l'onglet (`old` vide) ou le renomme, évaluations comprises.
    fn save_tab(&mut self, old: Option<&str>, name: &str) {
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            match old {
                Some(old) => {
                    class.rename_period(old, name);
                }
                None => class.periods.push(name.to_owned()),
            }
        }
        if old.is_none() || old == Some(self.selected_period.as_str()) {
            self.selected_period = name.to_owned();
        }
        self.grades.period_renamed(old, name);
        save(&self.data);
    }
}
