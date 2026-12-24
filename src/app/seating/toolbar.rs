//! Barre d'outils du plan de classe : choix du plan, menus « Plans… »,
//! « Disposition… », « Élèves… », mode, ajout d'un bureau, taille.

use super::*;

impl ClasseFacileApp {
    pub(super) fn seating_toolbar(&mut self, ui: &mut egui::Ui, view: &View) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            self.plan_select(ui, view);
            sticky_menu(ui, "Plans…", |ui| self.plans_menu(ui, view));
            ui.add_space(8.0);
            self.mode_buttons(ui);
            ui.add_space(8.0);
            sticky_menu(ui, "Disposition…", |ui| self.layout_menu(ui, view));
            if self.seating.mode == SeatMode::Desks && ui.button("+ Bureau").clicked() {
                let (x, y) =
                    plan::clamp(0.5 - plan::desk_size(view.scale).0 / 2.0, 0.45, view.scale);
                self.edit_plan(|plan, next| {
                    plan::add_desk(plan, x, y, 0, next);
                });
            }
            if self.seating.mode == SeatMode::Students {
                ui.menu_button("Élèves…", |ui| self.students_menu(ui, view));
            }
            ui.add_space(8.0);
            self.size_slider(ui, view);
        });
    }

    fn plan_select(&mut self, ui: &mut egui::Ui, view: &View) {
        let mut chosen = view.active;
        egui::ComboBox::from_id_salt("seating_plan_select")
            .selected_text(
                view.plans
                    .get(view.active)
                    .map_or("Plan principal", |p| p.as_str()),
            )
            .show_ui(ui, |ui| {
                for (i, name) in view.plans.iter().enumerate() {
                    ui.selectable_value(&mut chosen, i, name);
                }
            });
        if chosen != view.active {
            if let Some(class) = self.current_mut() {
                class.current_plan = chosen;
            }
            self.seating.pick = None;
            save(&self.data);
        }
    }

    fn plans_menu(&mut self, ui: &mut egui::Ui, view: &View) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Le plan affiché s’enregistre tout seul à chaque modification.")
                .size(12.0)
                .color(theme::muted(dark)),
        );
        ui.add_space(4.0);
        self.rename_plan(ui, view);
        ui.separator();
        self.new_plan(ui, view);
        ui.separator();
        if ui
            .add_enabled(view.plans.len() > 1, egui::Button::new("Supprimer ce plan"))
            .clicked()
        {
            self.push_undo_snapshot();
            let active = view.active;
            if let Some(class) = self.current_mut() {
                class.plans.remove(active);
                class.current_plan = active.min(class.plans.len() - 1);
            }
            save(&self.data);
            self.toast("Plan supprimé (« Annuler » pour le retrouver).");
            ui.close();
        }
    }

    fn rename_plan(&mut self, ui: &mut egui::Ui, view: &View) {
        let dark = ui.visuals().dark_mode;
        let active = view.active;
        let current = view.plans.get(active);
        if self
            .seating
            .rename
            .as_ref()
            .is_none_or(|(i, _)| *i != active)
        {
            self.seating.rename = Some((active, current.cloned().unwrap_or_default()));
        }
        let mut renamed = None;
        if let Some((_, name)) = &mut self.seating.rename {
            ui.label(RichText::new("Nom de ce plan").family(theme::bold()));
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(name)
                        .margin(widgets::FIELD)
                        .background_color(theme::track(dark))
                        .desired_width(170.0)
                        .hint_text("Ex. Plan d’octobre"),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let clean = name.trim().to_owned();
                let changed = !clean.is_empty() && current != Some(&clean);
                if ui
                    .add_enabled(changed, egui::Button::new("Renommer"))
                    .clicked()
                    || (enter && changed)
                {
                    renamed = Some(clean);
                }
            });
        }
        if let Some(name) = renamed {
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut()
                && let Some(plan) = class.plans.get_mut(active)
            {
                plan.name = name.clone();
            }
            save(&self.data);
            self.toast(format!("Plan renommé : « {name} »."));
        }
    }

    fn new_plan(&mut self, ui: &mut egui::Ui, view: &View) {
        let dark = ui.visuals().dark_mode;
        ui.label(RichText::new("Nouveau plan").family(theme::bold()));
        ui.add(
            egui::TextEdit::singleline(&mut self.seating.new_plan_name)
                .margin(widgets::FIELD)
                .background_color(theme::track(dark))
                .hint_text("Nom du nouveau plan")
                .desired_width(240.0),
        );
        let name = self.seating.new_plan_name.trim().to_owned();
        let mut created = None;
        for (keep_students, label) in [
            (true, "Enregistrer une copie de ce plan (avec les élèves)"),
            (false, "Nouveau plan, même salle, élèves à placer"),
        ] {
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new(label))
                .clicked()
            {
                created = Some(keep_students);
            }
        }
        let Some(keep_students) = created else {
            return;
        };
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            let copy = plan::copy_plan(&view.plan, &name, keep_students, &mut class.next_desk_id);
            class.plans.push(copy);
            class.current_plan = class.plans.len() - 1;
        }
        self.seating.new_plan_name.clear();
        save(&self.data);
        self.toast(format!(
            "Plan « {name} » enregistré. Retrouvez les autres dans la liste à gauche."
        ));
        ui.close();
    }

    /// Le geste principal de l'écran : placer les élèves ou déplacer les
    /// bureaux. Les commandes propres à chaque mode n'apparaissent qu'avec lui.
    fn mode_buttons(&mut self, ui: &mut egui::Ui) {
        let modes = [SeatMode::Students, SeatMode::Desks];
        let selected = usize::from(self.seating.mode == SeatMode::Desks);
        if let Some(i) =
            widgets::segmented(ui, &["Placer les élèves", "Déplacer les bureaux"], selected)
        {
            self.seating.mode = modes[i];
            self.seating.pick = None;
        }
    }

    fn layout_menu(&mut self, ui: &mut egui::Ui, view: &View) {
        let dark = ui.visuals().dark_mode;
        let class_size = view.students.len();
        ui.label(
            RichText::new("Salle en colonnes de tables doubles")
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        let (mut columns, mut ranks) = self.seating.grid;
        ui.horizontal(|ui| {
            stepper(ui, &mut columns, 1..=4);
            ui.label("colonnes ×");
            stepper(ui, &mut ranks, 1..=7);
            ui.label("rangs");
        });
        self.seating.grid = (columns, ranks);
        let room = plan::Arrangement::Columns { columns, ranks };
        let places = room.capacity().unwrap_or_default();
        let occupied = view.seated.len();
        let fits = plan::grid_fits(columns, ranks, view.scale);
        ui.label(
            RichText::new(format!(
                "{places} places pour {class_size} élève{}",
                plural(class_size)
            ))
            .size(12.0)
            .color(if places < class_size {
                theme::warn_text(dark)
            } else {
                theme::muted(dark)
            }),
        );
        let button = ui.add_enabled(
            fits && places >= occupied,
            egui::Button::new(format!("Disposer en {columns} × {ranks}")),
        );
        let button = if !fits {
            button.on_disabled_hover_text(
                "Trop de bureaux pour la salle : réduisez la taille des bureaux.",
            )
        } else {
            button.on_disabled_hover_text(format!(
                "{occupied} élèves sont assis : retirez-en d’abord, ou ajoutez des rangs."
            ))
        };
        if button.clicked() {
            self.edit_plan(|plan, next| plan::arrange(plan, room, 0, next));
            self.toast(if places < class_size {
                format!(
                    "Salle disposée : {places} places, {} élèves resteront sans bureau.",
                    class_size - places
                )
            } else {
                "Salle disposée : chaque élève déjà assis garde son bureau.".to_owned()
            });
            ui.close();
        }
        ui.separator();
        ui.label(
            RichText::new(format!("Un bureau par élève ({})", class_size.max(1)))
                .size(12.0)
                .color(theme::muted(dark)),
        );
        for arrangement in plan::Arrangement::FOR_CLASS {
            if ui.button(arrangement.label()).clicked() {
                self.edit_plan(|plan, next| plan::arrange(plan, arrangement, class_size, next));
                self.toast("Disposition appliquée : chaque élève garde son bureau.");
                ui.close();
            }
        }
    }

    fn students_menu(&mut self, ui: &mut egui::Ui, view: &View) {
        let alphabetical: Vec<u64> = view.students.iter().map(|s| s.id).collect();
        if ui
            .button("Placer les autres par ordre alphabétique")
            .clicked()
        {
            let mut left = 0;
            self.edit_plan(|plan, _| left = plan::fill(plan, &alphabetical));
            self.report_fill(left);
            ui.close();
        }
        if ui.button("Tout replacer au hasard").clicked() {
            let mut ids = alphabetical;
            plan::shuffle(&mut ids);
            let mut left = 0;
            self.edit_plan(|plan, _| {
                plan::clear_students(plan);
                left = plan::fill(plan, &ids);
            });
            self.report_fill(left);
            ui.close();
        }
        ui.separator();
        if ui.button("Retirer tous les élèves des bureaux").clicked() {
            self.edit_plan(|plan, _| plan::clear_students(plan));
            ui.close();
        }
    }

    fn size_slider(&mut self, ui: &mut egui::Ui, view: &View) {
        ui.label(RichText::new("Taille").color(theme::muted(ui.visuals().dark_mode)));
        let mut size = view.scale;
        let slider = ui.add(
            egui::Slider::new(&mut size, 0.7..=1.3)
                .show_value(false)
                .clamping(egui::SliderClamping::Always),
        );
        // Un seul point d'annulation par geste ; enregistré au lâcher.
        let step = slider.changed() && !slider.dragged();
        if slider.drag_started() || step {
            self.push_undo_snapshot();
        }
        if slider.changed() {
            self.touch_plan(|plan| plan::rescale(plan, size));
        }
        if slider.drag_stopped() || step {
            save(&self.data);
        }
    }
}
