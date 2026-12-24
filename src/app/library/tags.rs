//! Étiquettes : barre de filtres, renommage, mode sélection et dédoublement
//! en deux jeux.

use super::*;

impl ClasseFacileApp {
    /// Les étiquettes : un clic filtre, un clic droit renomme ou supprime.
    pub(super) fn tag_bar(&mut self, ui: &mut egui::Ui, lib: &Library, tags: &[(String, usize)]) {
        let dark = ui.visuals().dark_mode;
        let untagged = lib.untagged();
        let mut action: Option<(String, bool)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            let all = self.shelf.filter == TagFilter::All;
            if tag_chip(
                ui,
                &format!("Tous ({})", lib.books.len()),
                theme::accent(dark),
                all,
            )
            .clicked()
            {
                self.shelf.filter = TagFilter::All;
            }
            for (tag, count) in tags {
                let on = matches!(&self.shelf.filter, TagFilter::Tag(t) if t == tag);
                let chip = tag_chip(ui, &format!("{tag} ({count})"), tag_color(tag), on)
                    .on_hover_text("Clic droit : renommer ou supprimer l’étiquette");
                if chip.clicked() {
                    self.shelf.filter = if on {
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
                let on = self.shelf.filter == TagFilter::Untagged;
                if tag_chip(
                    ui,
                    &format!("Sans étiquette ({untagged})"),
                    theme::muted(dark),
                    on,
                )
                .clicked()
                {
                    self.shelf.filter = if on {
                        TagFilter::All
                    } else {
                        TagFilter::Untagged
                    };
                }
            }
            ui.separator();
            if !tags.is_empty() {
                toggle(ui, &mut self.shelf.group, "Ranger par étiquette");
            }
            let selecting = self.shelf.selection.is_some();
            if ui
                .selectable_label(selecting, "Sélectionner")
                .on_hover_text("Cocher plusieurs livres pour leur poser une étiquette d’un coup")
                .clicked()
            {
                self.shelf.selection = if selecting { None } else { Some(vec![]) };
                self.shelf.open = None;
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
            Some((tag, false)) => self.shelf.tag_rename = Some((tag.clone(), tag)),
            None => {}
        }
        if let Some((old, mut new)) = self.shelf.tag_rename.take() {
            let mut keep = true;
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(format!("Renommer « {old} » en"));
                // Lue avant le champ, qui garde la touche pour lui.
                let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut new)
                        .margin(widgets::FIELD)
                        .desired_width(140.0),
                );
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
                        if matches!(&self.shelf.filter, TagFilter::Tag(t) if *t == old) {
                            self.shelf.filter = TagFilter::Tag(library::clean_tag(&new));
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
                self.shelf.tag_rename = Some((old, new));
            }
        }
    }

    /// Barre du mode sélection : poser ou retirer une étiquette sur les livres cochés.
    pub(super) fn selection_bar(
        &mut self,
        ui: &mut egui::Ui,
        tags: &[(String, usize)],
        visible: &[u64],
    ) {
        let dark = ui.visuals().dark_mode;
        let count = self.shelf.selection.as_ref().map_or(0, Vec::len);
        ui.add_space(8.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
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
                    self.shelf.selection = Some(visible.to_vec());
                }
                if ui.button("Aucun").clicked() {
                    self.shelf.selection = Some(vec![]);
                }
                ui.separator();
                ui.add(
                    egui::TextEdit::singleline(&mut self.shelf.bulk_tag).margin(widgets::FIELD)
                        .hint_text("Étiquette, ex. 6C")
                        .desired_width(130.0),
                );
                let tag = library::clean_tag(&self.shelf.bulk_tag);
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
                        let ids = self.shelf.selection.clone().unwrap_or_default();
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
                    self.shelf.set_split = Some(("Jeu A".into(), "Jeu B".into()));
                }
                if Self::accent_button(ui, "Terminer") {
                    self.shelf.selection = None;
                    self.shelf.set_split = None;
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
                            library::normalize(&tag) == library::normalize(&self.shelf.bulk_tag);
                        if tag_chip(ui, &tag, tag_color(&tag), on).clicked() {
                            self.shelf.bulk_tag = tag;
                        }
                    }
                });
            }
            if self.shelf.set_split.is_some() {
                self.set_split_form(ui, count);
            }
        });
    }

    /// Noms des deux jeux, puis dédoublement des livres cochés.
    fn set_split_form(&mut self, ui: &mut egui::Ui, count: usize) {
        let dark = ui.visuals().dark_mode;
        let Some((mut first, mut second)) = self.shelf.set_split.take() else {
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
            ui.add(
                egui::TextEdit::singleline(&mut first)
                    .margin(widgets::FIELD)
                    .desired_width(110.0),
            );
            ui.label("Second jeu");
            ui.add(
                egui::TextEdit::singleline(&mut second)
                    .margin(widgets::FIELD)
                    .desired_width(110.0),
            );
            let valid = !library::clean_tag(&first).is_empty()
                && !library::clean_tag(&second).is_empty()
                && library::normalize(&first) != library::normalize(&second);
            if ui
                .add_enabled(valid, egui::Button::new("Créer le second jeu"))
                .on_disabled_hover_text("Deux noms différents, par exemple Jeu A et Jeu B.")
                .clicked()
            {
                let ids = self.shelf.selection.clone().unwrap_or_default();
                let classes: Vec<String> = self
                    .data
                    .classes
                    .iter()
                    .map(|c| library::normalize(&c.name))
                    .collect();
                let result = self.try_edit_library(|lib| {
                    let created = lib.split_sets(&ids, &first, &second, |tag| {
                        classes.contains(&library::normalize(tag))
                    });
                    if created.is_empty() {
                        Err(())
                    } else {
                        Ok(created)
                    }
                });
                let (a, b) = (library::clean_tag(&first), library::clean_tag(&second));
                if let Ok(created) = result {
                    let n = created.len();
                    self.toast(format!(
                        "{n} livre{} dédoublé{} : « {a} » et « {b} ». Les fiches « {b} » sont \
                         cochées : posez-leur l’étiquette de leurs classes.",
                        plural(n),
                        plural(n)
                    ));
                    // Le second jeu, coché, prêt à recevoir ses classes.
                    self.shelf.selection = Some(created);
                    self.shelf.filter = TagFilter::All;
                } else {
                    self.toast("Ces livres ont déjà leurs deux jeux.");
                }
                keep = false;
            }
            if ui.button("Annuler").clicked() {
                keep = false;
            }
        });
        if keep {
            self.shelf.set_split = Some((first, second));
        }
    }
}
