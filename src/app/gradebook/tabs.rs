//! Période affichée par le carnet : un grand titre qui ouvre la liste des
//! périodes ; en créer, en renommer, en supprimer une.

use super::*;

/// Où placer le curseur quand le champ du nom de période le reprend.
#[derive(Clone, Copy)]
pub(super) enum TabFocus {
    /// Champ qui s'ouvre : l'ancien nom est sélectionné, on tape le nouveau.
    SelectAll,
    /// Nom refusé : curseur à la fin, pour le corriger sans tout retaper.
    End,
}

/// Nom d'une période, tel qu'il s'affiche.
fn shown(period: &str) -> &str {
    if period == ALL_TABS {
        "Toute l’année"
    } else {
        period
    }
}

impl ClasseFacileApp {
    /// Titre du carnet : la période, et le menu pour en changer.
    pub(crate) fn period_title(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some(periods) = self.current().map(|c| {
            let count = |p: &str| {
                c.grades
                    .iter()
                    .filter(|g| p == ALL_TABS || g.period == p)
                    .count()
            };
            std::iter::once(ALL_TABS)
                .chain(c.periods.iter().map(String::as_str))
                .map(|p| (p.to_owned(), count(p)))
                .collect::<Vec<_>>()
        }) else {
            return;
        };
        let current = self.selected_period.clone();
        let galley = {
            let mut job = widgets::title_job(shown(&current), 36.0, theme::text(dark));
            job.wrap = egui::text::TextWrapping::truncate_at_width(ui.available_width() - 330.0);
            ui.painter().layout_job(job)
        };
        let size = Vec2::new(galley.size().x + 40.0, galley.size().y.max(48.0));
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("Période : {}", shown(&current)),
            )
        });
        let end = rect.left() + galley.size().x;
        ui.painter().galley(
            Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0),
            galley,
            theme::text(dark),
        );
        let center = Pos2::new(end + 22.0, rect.center().y + 2.0);
        if response.hovered() {
            ui.painter()
                .circle_filled(center, 16.0, theme::control_fill(dark));
        }
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(center, Vec2::splat(22.0)),
            Icon::ChevronDown,
            theme::text(dark),
        );

        let (mut choose, mut draft, mut remove) = (None, None, false);
        widgets::menu(&response, 240.0, |ui| {
            for (period, count) in &periods {
                let row = egui::Button::selectable(*period == current, shown(period))
                    .shortcut_text(match count {
                        0 => String::new(),
                        n => n.to_string(),
                    });
                if ui.add(row).clicked() {
                    choose = Some(period.clone());
                }
            }
            ui.separator();
            if ui
                .button("Nouvelle période…")
                .on_hover_text("Par exemple : Grammaire T1, Fluence, Écriture")
                .clicked()
            {
                draft = Some((None, String::new()));
            }
            if current != ALL_TABS {
                if ui.button("Renommer…").clicked() {
                    draft = Some((Some(current.clone()), current.clone()));
                }
                let empty = periods
                    .iter()
                    .any(|(p, count)| *p == current && *count == 0);
                remove = ui
                    .add_enabled(empty, egui::Button::new("Supprimer"))
                    .on_disabled_hover_text(
                        "Seule une période sans évaluation peut être supprimée.",
                    )
                    .clicked();
            }
        });
        if let Some(period) = choose {
            if period != ALL_TABS {
                self.grades.period_chosen(&period);
            }
            self.sheet.edit = None;
            self.selected_period = period;
        }
        if draft.is_some() {
            self.sheet.tab_draft = draft;
            self.sheet.tab_focus = Some(TabFocus::SelectAll);
        }
        if remove {
            self.remove_tab(&current);
        }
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

    /// Champ « Nom de la période » (création) ou « Nouveau nom » (renommage).
    /// Le champ prend le curseur dès qu'il s'ouvre (en renommage, l'ancien nom
    /// est sélectionné : on tape directement le nouveau) ; Échap annule.
    pub(crate) fn period_editor(&mut self, ui: &mut egui::Ui) {
        let focus = std::mem::take(&mut self.sheet.tab_focus);
        let periods = self
            .current()
            .map(|c| c.periods.clone())
            .unwrap_or_default();
        let Some((old, text)) = &mut self.sheet.tab_draft else {
            return;
        };
        let old = old.clone();
        let (mut submit, mut close) = (false, false);
        ui.horizontal(|ui| {
            ui.label(if old.is_some() {
                "Nouveau nom"
            } else {
                "Nom de la période"
            });
            let mut output = egui::TextEdit::singleline(text)
                .margin(widgets::FIELD)
                .hint_text("Ex. Grammaire T1")
                .desired_width(200.0)
                .show(ui);
            let response = output.response.clone();
            if let Some(focus) = focus {
                response.request_focus();
                let len = text.chars().count();
                match focus {
                    TabFocus::SelectAll => widgets::select_all(ui.ctx(), &mut output, len),
                    TabFocus::End => widgets::select(ui.ctx(), &mut output, len, len),
                }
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
                self.toast("Choisissez un nom de période qui n’existe pas déjà.");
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

    /// Crée la période (`old` vide) ou la renomme, évaluations comprises.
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
