use super::*;
use crate::plan;

impl ClasseFacileApp {
    pub(crate) fn load_photo_texture(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| saved == path) {
            return Some(texture.clone());
        }
        let bytes = fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes)
            .ok()?
            .thumbnail(128, 128)
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(path.to_owned(), pixels, Default::default());
        self.textures.push((path.to_owned(), texture.clone()));
        Some(texture)
    }
    /// Logo de l'application, décodé une fois puis gardé en mémoire.
    pub(crate) fn logo_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        const KEY: &str = "logo://classe-facile";
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| saved == KEY) {
            return texture.clone();
        }
        let decoded = image::load_from_memory(crate::desktop::icon_png(128))
            .map(|image| image.to_rgba8())
            .unwrap_or_default();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(KEY, pixels, egui::TextureOptions::LINEAR);
        self.textures.push((KEY.to_owned(), texture.clone()));
        texture
    }

    /// Modifie le plan affiché (avec « Annuler » possible), puis enregistre.
    fn edit_plan(&mut self, change: impl FnOnce(&mut SeatingPlan, &mut u64)) {
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            let index = class.current_plan;
            if let Some(plan) = class.plans.get_mut(index) {
                change(plan, &mut class.next_desk_id);
                plan.desk_positions_initialized = true;
            }
        }
        save(&self.data);
    }

    pub(crate) fn seating_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some(class) = self.current() else {
            return;
        };
        let class_name = class.name.clone();
        let mut students: Vec<SeatStudent> = class
            .students
            .iter()
            .map(|s| SeatStudent {
                id: s.id,
                first: s.first.trim().to_owned(),
                last: s.last.trim().to_owned(),
                photo: s.photo.clone(),
            })
            .collect();
        students.sort_by_key(|s| (s.last.to_lowercase(), s.first.to_lowercase()));
        let plans: Vec<String> = class.plans.iter().map(|p| p.name.clone()).collect();
        let active = class.current_plan;
        let plan = class.plans.get(active).cloned().unwrap_or_default();
        let scale = plan::scale(&plan);
        let mut desks = plan.desk_positions.clone();
        // Le bureau en cours de déplacement passe au-dessus des autres.
        if let Some(SeatDrag::Desk { id, .. }) = self.seating_drag
            && let Some(index) = desks.iter().position(|d| d.id == id)
        {
            let moved = desks.remove(index);
            desks.push(moved);
        }
        let seated: Vec<u64> = desks
            .iter()
            .map(|d| d.student_id)
            .filter(|id| *id != 0)
            .collect();
        let waiting: Vec<&SeatStudent> = students
            .iter()
            .filter(|s| !seated.contains(&s.id))
            .collect();

        Self::heading(
            ui,
            "Plan de classe",
            &format!(
                "{class_name} • {} bureaux • {} élève{} placé{} sur {}",
                desks.len(),
                seated.len(),
                plural(seated.len()),
                plural(seated.len()),
                students.len()
            ),
        );
        ui.add_space(12.0);

        // ── Barre d'outils ────────────────────────────────────────────────
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let mut chosen = active;
            egui::ComboBox::from_id_salt("seating_plan_select")
                .selected_text(plans.get(active).map_or("Plan principal", |p| p.as_str()))
                .show_ui(ui, |ui| {
                    for (i, name) in plans.iter().enumerate() {
                        ui.selectable_value(&mut chosen, i, name);
                    }
                });
            if chosen != active {
                if let Some(class) = self.current_mut() {
                    class.current_plan = chosen;
                }
                self.seating_pick = None;
                save(&self.data);
            }
            sticky_menu(ui, "Plans…", |ui| {
                ui.label(
                    RichText::new("Le plan affiché s’enregistre tout seul à chaque modification.")
                        .size(12.0)
                        .color(theme::muted(dark)),
                );
                ui.add_space(4.0);
                // Renommer le plan affiché.
                if self
                    .seating_rename
                    .as_ref()
                    .is_none_or(|(i, _)| *i != active)
                {
                    let current = plans.get(active).cloned().unwrap_or_default();
                    self.seating_rename = Some((active, current));
                }
                let mut renamed = None;
                if let Some((_, name)) = &mut self.seating_rename {
                    ui.label(RichText::new("Nom de ce plan").family(theme::bold()));
                    ui.horizontal(|ui| {
                        let field = ui.add(
                            egui::TextEdit::singleline(name)
                                .background_color(theme::track(dark))
                                .desired_width(170.0)
                                .hint_text("Ex. Plan d’octobre"),
                        );
                        let enter =
                            field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let clean = name.trim().to_owned();
                        let changed = !clean.is_empty() && plans.get(active) != Some(&clean);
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
                ui.separator();
                // Nouveau plan.
                ui.label(RichText::new("Nouveau plan").family(theme::bold()));
                ui.add(
                    egui::TextEdit::singleline(&mut self.plan_name)
                        .background_color(theme::track(dark))
                        .hint_text("Nom du nouveau plan")
                        .desired_width(240.0),
                );
                let name = self.plan_name.trim().to_owned();
                let mut created = None;
                if ui
                    .add_enabled(
                        !name.is_empty(),
                        egui::Button::new("Enregistrer une copie de ce plan (avec les élèves)"),
                    )
                    .clicked()
                {
                    created = Some(true);
                }
                if ui
                    .add_enabled(
                        !name.is_empty(),
                        egui::Button::new("Nouveau plan, même salle, élèves à placer"),
                    )
                    .clicked()
                {
                    created = Some(false);
                }
                if let Some(keep_students) = created {
                    self.push_undo_snapshot();
                    if let Some(class) = self.current_mut() {
                        let mut copy = plan.clone();
                        copy.name = name.clone();
                        // Sinon, au prochain démarrage, la migration y remettrait
                        // toute la classe en rangées.
                        copy.desk_positions_initialized = true;
                        for desk in &mut copy.desk_positions {
                            desk.id = class.next_desk_id;
                            class.next_desk_id += 1;
                            if !keep_students {
                                desk.student_id = 0;
                            }
                        }
                        class.plans.push(copy);
                        class.current_plan = class.plans.len() - 1;
                    }
                    self.plan_name.clear();
                    save(&self.data);
                    self.toast(format!(
                        "Plan « {name} » enregistré. Retrouvez les autres dans la liste à gauche."
                    ));
                    ui.close();
                }
                ui.separator();
                if ui
                    .add_enabled(plans.len() > 1, egui::Button::new("Supprimer ce plan"))
                    .clicked()
                {
                    self.push_undo_snapshot();
                    if let Some(class) = self.current_mut() {
                        class.plans.remove(active);
                        class.current_plan = active.min(class.plans.len() - 1);
                    }
                    save(&self.data);
                    self.toast("Plan supprimé (« Annuler » pour le retrouver).");
                    ui.close();
                }
            });
            ui.separator();
            for (mode, label) in [
                (SeatMode::Students, "Placer les élèves"),
                (SeatMode::Desks, "Déplacer les bureaux"),
            ] {
                if ui
                    .selectable_label(self.seating_mode == mode, label)
                    .clicked()
                {
                    self.seating_mode = mode;
                    self.seating_pick = None;
                }
            }
            ui.separator();
            sticky_menu(ui, "Disposition…", |ui| {
                ui.label(
                    RichText::new("Salle en colonnes de tables doubles")
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                let (mut columns, mut ranks) = self.seating_grid;
                ui.horizontal(|ui| {
                    stepper(ui, &mut columns, 1..=4);
                    ui.label("colonnes ×");
                    stepper(ui, &mut ranks, 1..=7);
                    ui.label("rangs");
                });
                self.seating_grid = (columns, ranks);
                let room = plan::Arrangement::Columns { columns, ranks };
                let places = room.capacity().unwrap_or_default();
                let occupied = seated.len();
                let fits = plan::grid_fits(columns, ranks, scale);
                ui.label(
                    RichText::new(format!(
                        "{places} places pour {} élève{}",
                        students.len(),
                        plural(students.len())
                    ))
                    .size(12.0)
                    .color(if places < students.len() {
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
                    self.toast(if places < students.len() {
                        format!(
                            "Salle disposée : {places} places, {} élèves resteront sans bureau.",
                            students.len() - places
                        )
                    } else {
                        "Salle disposée : chaque élève déjà assis garde son bureau.".to_owned()
                    });
                    ui.close();
                }
                ui.separator();
                ui.label(
                    RichText::new(format!("Un bureau par élève ({})", students.len().max(1)))
                        .size(12.0)
                        .color(theme::muted(dark)),
                );
                for arrangement in plan::Arrangement::FOR_CLASS {
                    if ui.button(arrangement.label()).clicked() {
                        let n = students.len();
                        self.edit_plan(|plan, next| plan::arrange(plan, arrangement, n, next));
                        self.toast("Disposition appliquée : chaque élève garde son bureau.");
                        ui.close();
                    }
                }
            });
            if ui.button("+ Bureau").clicked() {
                let (x, y) = plan::clamp(0.5 - plan::desk_size(scale).0 / 2.0, 0.45, scale);
                self.edit_plan(|plan, next| {
                    plan.desk_positions.push(DeskPosition {
                        id: *next,
                        student_id: 0,
                        x,
                        y,
                    });
                    *next += 1;
                    plan.desk_positions_initialized = true;
                });
            }
            ui.menu_button("Élèves…", |ui| {
                let alphabetical: Vec<u64> = students.iter().map(|s| s.id).collect();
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
                    let mut ids = alphabetical.clone();
                    plan::shuffle(&mut ids);
                    let mut left = 0;
                    self.edit_plan(|plan, _| {
                        for desk in &mut plan.desk_positions {
                            desk.student_id = 0;
                        }
                        left = plan::fill(plan, &ids);
                    });
                    self.report_fill(left);
                    ui.close();
                }
                ui.separator();
                if ui.button("Retirer tous les élèves des bureaux").clicked() {
                    self.edit_plan(|plan, _| {
                        for desk in &mut plan.desk_positions {
                            desk.student_id = 0;
                        }
                    });
                    ui.close();
                }
            });
            ui.separator();
            ui.label(RichText::new("Taille").color(theme::muted(dark)));
            let mut size = scale;
            let slider = ui.add(
                egui::Slider::new(&mut size, 0.7..=1.3)
                    .show_value(false)
                    .clamping(egui::SliderClamping::Always),
            );
            if slider.drag_started() || (slider.changed() && !slider.dragged()) {
                self.push_undo_snapshot();
            }
            if slider.changed()
                && let Some(class) = self.current_mut()
                && let Some(plan) = class.plans.get_mut(active)
            {
                plan.desk_scale = Some(size);
                for desk in &mut plan.desk_positions {
                    (desk.x, desk.y) = plan::clamp(desk.x, desk.y, size);
                }
            }
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                save(&self.data);
            }
        });
        ui.add_space(4.0);
        let hint = match (self.seating_mode, self.seating_pick) {
            (_, Some(id)) => format!(
                "{} est sélectionné·e : cliquez sur un bureau pour l’y asseoir (Échap pour annuler).",
                students.iter().find(|s| s.id == id).map_or("L’élève", |s| s.first.as_str())
            ),
            (SeatMode::Students, None) => "Glissez un élève de la liste vers un bureau, ou d’un bureau à un autre pour échanger deux élèves. \
                 Vous pouvez aussi cliquer sur un élève puis sur un bureau. Un bureau vide se déplace en le glissant ; la croix au survol le supprime."
                .into(),
            (SeatMode::Desks, None) => "Glissez les bureaux où vous voulez : ils s’alignent d’eux-mêmes sur leurs voisins. \
                 L’élève assis suit son bureau. Pour supprimer un bureau : la croix qui apparaît au survol, ou clic droit."
                .into(),
        };
        ui.label(RichText::new(hint).size(12.5).color(theme::muted(dark)));
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.seating_pick = None;
        }
        ui.add_space(8.0);

        // ── Salle + liste des élèves à placer ─────────────────────────────
        let side_w = 200.0;
        let gap = 14.0;
        let room_w = (ui.available_width() - side_w - gap).max(420.0);
        let room_h = room_w * plan::ASPECT;
        let (area, _) = ui.allocate_exact_size(
            Vec2::new(room_w + gap + side_w, room_h),
            egui::Sense::hover(),
        );
        let room = egui::Rect::from_min_size(area.min, Vec2::new(room_w, room_h));
        let side = egui::Rect::from_min_max(Pos2::new(room.right() + gap, area.top()), area.max);
        let to_screen = |x: f32, y: f32| {
            Pos2::new(
                room.left() + x * room.width(),
                room.top() + y * room.height(),
            )
        };
        let (dw, dh) = plan::desk_size(scale);
        let desk_px = Vec2::new(dw * room.width(), dh * room.height());
        let desk_rect = |d: &DeskPosition| egui::Rect::from_min_size(to_screen(d.x, d.y), desk_px);

        let painter = ui.painter_at(area);
        let floor = if dark {
            Color32::from_rgb(30, 38, 41)
        } else {
            Color32::from_rgb(250, 249, 245)
        };
        painter.rect(
            room,
            14.0,
            floor,
            Stroke::new(1.0, theme::border(dark)),
            egui::StrokeKind::Inside,
        );
        let board = egui::Rect::from_min_size(
            to_screen(0.3, 0.018),
            Vec2::new(0.4 * room.width(), (plan::FRONT - 0.04) * room.height()),
        );
        painter.rect_filled(board, 4.0, Color32::from_rgb(38, 70, 58));
        painter.text(
            board.center(),
            egui::Align2::CENTER_CENTER,
            "TABLEAU",
            theme::bold_font((board.height() * 0.5).clamp(9.0, 13.0)),
            Color32::from_rgb(220, 235, 225),
        );

        let pointer = ui.input(|i| i.pointer.latest_pos());
        let dragging_student = match self.seating_drag {
            Some(SeatDrag::Student { id, .. }) => Some(id),
            _ => None,
        };
        // Un élève lâché tout près d'un bureau (dans l'allée, à cheval sur le
        // bord) va sur le bureau le plus proche : on ne vise pas au pixel près.
        let reach = desk_px.min_elem() * 0.6;
        let drop_desk = dragging_student.and(pointer).and_then(|p| {
            desks
                .iter()
                .rev()
                .find(|d| desk_rect(d).contains(p))
                .or_else(|| {
                    desks
                        .iter()
                        .map(|d| (d, desk_rect(d).distance_to_pos(p)))
                        .filter(|(_, dist)| *dist <= reach)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(d, _)| d)
                })
                .map(|d| d.id)
        });
        let mut delete_desk = None;

        for desk in &desks {
            let rect = desk_rect(desk);
            let response = ui.interact(
                rect,
                egui::Id::new(("desk", active, desk.id)),
                egui::Sense::click_and_drag(),
            );
            let occupant = students.iter().find(|s| s.id == desk.student_id);
            let moves_desk = self.seating_mode == SeatMode::Desks || occupant.is_none();

            // Glisser.
            if response.drag_started() {
                if moves_desk {
                    self.push_undo_snapshot();
                    self.seating_drag = Some(SeatDrag::Desk {
                        id: desk.id,
                        raw: (desk.x, desk.y),
                    });
                } else if let Some(student) = occupant {
                    self.seating_drag = Some(SeatDrag::Student {
                        id: student.id,
                        from_desk: Some(desk.id),
                    });
                }
                self.seating_pick = None;
            }
            if response.dragged()
                && let Some(SeatDrag::Desk { id, raw }) = &mut self.seating_drag
                && *id == desk.id
            {
                let delta = response.drag_delta();
                raw.0 += delta.x / room.width();
                raw.1 += delta.y / room.height();
                let others: Vec<(f32, f32)> = desks
                    .iter()
                    .filter(|d| d.id != desk.id)
                    .map(|d| (d.x, d.y))
                    .collect();
                let (x, y) = plan::snap(raw.0, raw.1, &others, scale);
                if let Some(class) = self.current_mut()
                    && let Some(plan) = class.plans.get_mut(active)
                    && let Some(d) = plan.desk_positions.iter_mut().find(|d| d.id == desk.id)
                {
                    (d.x, d.y) = (x, y);
                    plan.desk_positions_initialized = true;
                }
            }
            if response.drag_stopped()
                && matches!(self.seating_drag, Some(SeatDrag::Desk { id, .. }) if id == desk.id)
            {
                self.seating_drag = None;
                if let Some(class) = self.current_mut()
                    && let Some(plan) = class.plans.get_mut(active)
                    && let Some(index) = plan.desk_positions.iter().position(|d| d.id == desk.id)
                {
                    let moved = plan.desk_positions.remove(index);
                    plan.desk_positions.push(moved);
                }
                save(&self.data);
            }

            // Cliquer : asseoir l'élève choisi, ou choisir l'élève assis.
            if response.clicked() && self.seating_mode == SeatMode::Students {
                match self.seating_pick {
                    Some(id) if id == desk.student_id => self.seating_pick = None,
                    Some(id) => {
                        self.edit_plan(|plan, _| plan::seat(plan, desk.id, id));
                        self.seating_pick = None;
                    }
                    None if desk.student_id != 0 => self.seating_pick = Some(desk.student_id),
                    None => {}
                }
            }
            response.context_menu(|ui| {
                if let Some(student) = occupant {
                    if ui
                        .button(format!("Libérer le bureau ({})", student.first))
                        .clicked()
                    {
                        let id = student.id;
                        self.edit_plan(|plan, _| plan::unseat(plan, id));
                        ui.close();
                    }
                }
                if ui.button("Supprimer le bureau").clicked() {
                    let id = desk.id;
                    self.edit_plan(|plan, _| plan.desk_positions.retain(|d| d.id != id));
                    ui.close();
                }
            });
            if response.hovered() && self.seating_drag.is_none() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            // Croix de suppression au survol : sur tous les bureaux en mode
            // « Déplacer les bureaux », sur les bureaux vides sinon.
            let removable = self.seating_mode == SeatMode::Desks || occupant.is_none();
            let delete_badge = (removable
                && self.seating_drag.is_none()
                && pointer.is_some_and(|p| rect.expand(4.0).contains(p)))
            .then(|| {
                let size = (desk_px.min_elem() * 0.36).clamp(16.0, 22.0);
                egui::Rect::from_center_size(
                    rect.right_top() + Vec2::new(-size * 0.25, size * 0.25),
                    Vec2::splat(size),
                )
            });
            let badge_response = delete_badge.map(|badge| {
                ui.interact(
                    badge,
                    egui::Id::new(("desk_delete", active, desk.id)),
                    egui::Sense::click(),
                )
                .on_hover_text("Supprimer ce bureau")
            });
            if badge_response.as_ref().is_some_and(|r| r.clicked()) {
                delete_desk = Some(desk.id);
            }

            // Dessin.
            let being_moved =
                matches!(self.seating_drag, Some(SeatDrag::Desk { id, .. }) if id == desk.id);
            let lifted = matches!(self.seating_drag, Some(SeatDrag::Student { from_desk: Some(id), .. }) if id == desk.id);
            let target =
                drop_desk == Some(desk.id) || (self.seating_pick.is_some() && response.hovered());
            let picked = self.seating_pick.is_some() && self.seating_pick == Some(desk.student_id);
            let wood = if dark {
                Color32::from_rgb(58, 52, 44)
            } else {
                Color32::from_rgb(244, 233, 214)
            };
            let fill = if target {
                theme::selected_fill(dark)
            } else {
                wood
            };
            let stroke = if target || picked {
                Stroke::new(2.0, theme::accent(dark))
            } else if being_moved {
                Stroke::new(1.5, theme::accent(dark))
            } else {
                Stroke::new(
                    1.0,
                    if dark {
                        Color32::from_rgb(98, 88, 74)
                    } else {
                        Color32::from_rgb(208, 190, 160)
                    },
                )
            };
            if being_moved {
                painter.rect_filled(
                    rect.translate(Vec2::new(2.0, 3.0)),
                    6.0,
                    Color32::from_black_alpha(40),
                );
            }
            painter.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
            match occupant {
                Some(student) if !lifted => {
                    self.paint_student(ui, &painter, rect, student, dark);
                }
                _ => {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "libre",
                        FontId::proportional((rect.height() * 0.2).clamp(9.0, 12.0)),
                        theme::muted(dark),
                    );
                }
            }
            if let (Some(badge), Some(r)) = (delete_badge, &badge_response) {
                let fill = if r.hovered() {
                    Color32::from_rgb(255, 59, 48)
                } else {
                    Color32::from_gray(if dark { 120 } else { 110 })
                };
                painter.circle_filled(
                    badge.center(),
                    badge.width() / 2.0 + 1.5,
                    theme::card_fill(dark),
                );
                painter.circle_filled(badge.center(), badge.width() / 2.0, fill);
                let arm = badge.width() * 0.2;
                let c = badge.center();
                for (a, b) in [
                    (Vec2::new(-arm, -arm), Vec2::new(arm, arm)),
                    (Vec2::new(-arm, arm), Vec2::new(arm, -arm)),
                ] {
                    painter.line_segment([c + a, c + b], Stroke::new(1.8, Color32::WHITE));
                }
                if r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
        if let Some(id) = delete_desk {
            self.edit_plan(|plan, _| plan.desk_positions.retain(|d| d.id != id));
            self.toast("Bureau supprimé. « Annuler » le remet en place.".to_owned());
        }
        if desks.is_empty() {
            painter.text(
                room.center(),
                egui::Align2::CENTER_CENTER,
                "Salle vide : choisissez « Disposition… » pour poser un bureau par élève,\n\
                 ou « + Bureau » pour les poser un par un.",
                FontId::proportional(14.0),
                theme::muted(dark),
            );
        }

        // ── Élèves à placer ───────────────────────────────────────────────
        let over_side = dragging_student.is_some() && pointer.is_some_and(|p| side.contains(p));
        painter.rect(
            side,
            14.0,
            if over_side {
                theme::selected_fill(dark)
            } else {
                theme::card_fill(dark)
            },
            Stroke::new(
                if over_side { 2.0 } else { 1.0 },
                if over_side {
                    theme::accent(dark)
                } else {
                    theme::border(dark)
                },
            ),
            egui::StrokeKind::Inside,
        );
        let mut side_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("seating_waiting")
                .max_rect(side.shrink(10.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        side_ui.label(
            RichText::new(format!("À placer ({})", waiting.len()))
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        side_ui.add_space(4.0);
        if waiting.is_empty() {
            side_ui.label(
                RichText::new(if students.is_empty() {
                    "Ajoutez d’abord des élèves dans l’onglet Élèves."
                } else {
                    "Tous les élèves sont placés. Déposez ici un élève pour le retirer de son bureau."
                })
                .size(12.0)
                .color(theme::muted(dark)),
            );
        }
        egui::ScrollArea::vertical()
            .id_salt("seating_waiting_scroll")
            .auto_shrink([false, false])
            .show(&mut side_ui, |ui| {
                for student in &waiting {
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 34.0),
                        egui::Sense::click_and_drag(),
                    );
                    if response.drag_started() {
                        self.seating_drag = Some(SeatDrag::Student {
                            id: student.id,
                            from_desk: None,
                        });
                        self.seating_pick = None;
                    }
                    if response.clicked() {
                        self.seating_pick = if self.seating_pick == Some(student.id) {
                            None
                        } else {
                            Some(student.id)
                        };
                    }
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    let lifted = dragging_student == Some(student.id);
                    let picked = self.seating_pick == Some(student.id);
                    let fill = if picked {
                        theme::selected_fill(dark)
                    } else if response.hovered() {
                        theme::hover_fill(dark)
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, 8.0, fill);
                    if lifted {
                        continue;
                    }
                    let avatar = egui::Rect::from_center_size(
                        Pos2::new(rect.left() + 17.0, rect.center().y),
                        Vec2::splat(26.0),
                    );
                    self.paint_avatar(ui, ui.painter(), avatar, student, dark);
                    ui.painter().text(
                        Pos2::new(avatar.right() + 8.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("{} {}", student.first, student.last),
                        FontId::proportional(13.0),
                        theme::text(dark),
                    );
                }
            });

        // ── Élève en cours de déplacement : il suit le pointeur ───────────
        if let Some(SeatDrag::Student { id, from_desk }) = self.seating_drag {
            let released = !ui.input(|i| i.pointer.any_down());
            if released {
                self.seating_drag = None;
                if let Some(p) = pointer {
                    if let Some(target) = drop_desk {
                        if from_desk != Some(target) {
                            self.edit_plan(|plan, _| plan::seat(plan, target, id));
                        }
                    } else if side.contains(p) {
                        if from_desk.is_some() {
                            self.edit_plan(|plan, _| plan::unseat(plan, id));
                        }
                    } else if from_desk.is_none() && room.contains(p) {
                        // Seul un élève qui n'avait pas de place reçoit un nouveau
                        // bureau sous le pointeur ; venu d'un bureau, il y retourne.
                        let (x, y) = plan::clamp(
                            (p.x - room.left()) / room.width() - dw / 2.0,
                            (p.y - room.top()) / room.height() - dh / 2.0,
                            scale,
                        );
                        self.edit_plan(|plan, next| {
                            plan::unseat(plan, id);
                            plan.desk_positions.push(DeskPosition {
                                id: *next,
                                student_id: id,
                                x,
                                y,
                            });
                            *next += 1;
                            plan.desk_positions_initialized = true;
                        });
                    }
                }
            } else if let (Some(p), Some(student)) = (pointer, students.iter().find(|s| s.id == id))
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                let ghost = egui::Rect::from_center_size(p, desk_px.max(Vec2::new(96.0, 58.0)));
                let layer = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::new("seat_ghost"),
                ));
                layer.rect_filled(
                    ghost.translate(Vec2::new(3.0, 4.0)),
                    6.0,
                    Color32::from_black_alpha(50),
                );
                layer.rect(
                    ghost,
                    6.0,
                    theme::card_fill(dark),
                    Stroke::new(2.0, theme::accent(dark)),
                    egui::StrokeKind::Inside,
                );
                self.paint_student(ui, &layer, ghost, student, dark);
                ui.ctx().request_repaint();
            }
        }
        if let Some(SeatDrag::Desk { .. }) = self.seating_drag
            && !ui.input(|i| i.pointer.any_down())
        {
            // Sécurité : relâché hors de la fenêtre.
            self.seating_drag = None;
            save(&self.data);
        }
    }

    fn report_fill(&mut self, left: usize) {
        if left > 0 {
            self.toast(format!(
                "Il manque {left} bureau{} : ajoutez-en ou choisissez une disposition.",
                if left > 1 { "x" } else { "" }
            ));
        }
    }

    /// Photo de l'élève, ou ses initiales sur une pastille de couleur.
    fn paint_avatar(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        student: &SeatStudent,
        dark: bool,
    ) {
        if let Some(texture) = student
            .photo
            .as_deref()
            .and_then(|path| self.load_photo_texture(ui.ctx(), path))
        {
            egui::Image::new(&texture)
                .corner_radius(rect.width() / 2.0)
                .paint_at(ui, rect);
            let _ = painter;
            return;
        }
        const HUES: [(u8, u8, u8); 6] = [
            (27, 107, 95),
            (122, 78, 0),
            (64, 86, 160),
            (150, 60, 90),
            (70, 110, 50),
            (110, 70, 140),
        ];
        let (r, g, b) = HUES[(student.id % HUES.len() as u64) as usize];
        painter.circle_filled(
            rect.center(),
            rect.width() / 2.0,
            Color32::from_rgb(r, g, b),
        );
        let initials: String = student
            .first
            .chars()
            .take(1)
            .chain(student.last.chars().take(1))
            .collect::<String>()
            .to_uppercase();
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initials,
            theme::bold_font(rect.width() * 0.4),
            if dark {
                Color32::from_gray(240)
            } else {
                Color32::WHITE
            },
        );
    }

    /// Contenu d'un bureau occupé : avatar puis prénom et initiale du nom.
    fn paint_student(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        student: &SeatStudent,
        dark: bool,
    ) {
        let avatar_size = (rect.height() * 0.46).min(rect.width() * 0.5);
        let avatar = egui::Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + 4.0 + avatar_size / 2.0),
            Vec2::splat(avatar_size),
        );
        self.paint_avatar(ui, painter, avatar, student, dark);
        let initial = student
            .last
            .chars()
            .next()
            .map(|c| format!(" {c}."))
            .unwrap_or_default();
        let size = (rect.height() * 0.2).clamp(9.0, 14.0);
        let max_w = rect.width() - 6.0;
        let mut text = format!("{}{initial}", student.first);
        let mut galley =
            painter.layout_no_wrap(text.clone(), theme::bold_font(size), theme::text(dark));
        while galley.size().x > max_w && text.chars().count() > 2 {
            let mut chars: Vec<char> = text.trim_end_matches('…').chars().collect();
            chars.pop();
            text = chars.into_iter().collect::<String>() + "…";
            galley =
                painter.layout_no_wrap(text.clone(), theme::bold_font(size), theme::text(dark));
        }
        let top = avatar.bottom() + (rect.bottom() - avatar.bottom() - galley.size().y) / 2.0;
        painter.galley(
            Pos2::new(rect.center().x - galley.size().x / 2.0, top),
            galley,
            theme::text(dark),
        );
    }
}

/// Menu qui ne se ferme pas quand on clique à l'intérieur (champs de texte,
/// nombres) ; seulement en cliquant ailleurs, ou par un bouton qui le ferme.
fn sticky_menu(ui: &mut egui::Ui, label: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::containers::menu::MenuButton::new(label)
        .config(
            egui::containers::menu::MenuConfig::new()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        )
        .ui(ui, content);
}

/// Nombre réglable avec deux boutons « − » et « + ».
fn stepper(ui: &mut egui::Ui, value: &mut u8, range: std::ops::RangeInclusive<u8>) {
    if ui
        .add_enabled(*value > *range.start(), egui::Button::new(" − "))
        .clicked()
    {
        *value -= 1;
    }
    ui.label(RichText::new(value.to_string()).family(theme::bold()));
    if ui
        .add_enabled(*value < *range.end(), egui::Button::new(" + "))
        .clicked()
    {
        *value += 1;
    }
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

pub(crate) struct SeatStudent {
    id: u64,
    first: String,
    last: String,
    photo: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeatMode {
    /// Glisser un élève l'assoit ; un bureau vide se déplace.
    Students,
    /// Glisser un bureau le déplace, avec l'élève assis.
    Desks,
}

/// Ce qui suit le pointeur pendant un glisser-déposer.
#[derive(Clone, Copy)]
pub(crate) enum SeatDrag {
    Student {
        id: u64,
        from_desk: Option<u64>,
    },
    /// `raw` : position non aimantée, pour que le bureau ne reste pas « collé ».
    Desk {
        id: u64,
        raw: (f32, f32),
    },
}
