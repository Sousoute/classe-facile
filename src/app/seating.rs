use super::*;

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
    pub(crate) fn seating_page(&mut self, ui: &mut egui::Ui) {
        let (name, students, plans, active_plan) = self
            .current()
            .map(|class| {
                (
                    class.name.clone(),
                    class
                        .students
                        .iter()
                        .map(|student| {
                            (
                                student.id,
                                format!("{} {}", student.first, student.last),
                                student.photo.clone(),
                            )
                        })
                        .collect::<Vec<_>>(),
                    class.plans.clone(),
                    class.current_plan,
                )
            })
            .unwrap_or_default();
        let rows = plans.get(active_plan).map(|p| p.rows).unwrap_or(4);
        let columns = plans.get(active_plan).map(|p| p.columns).unwrap_or(6);
        let mut desk_positions = plans
            .get(active_plan)
            .map(|plan| {
                if plan.desk_positions.is_empty() && !students.is_empty() {
                    students
                        .iter()
                        .enumerate()
                        .map(|(index, student)| DeskPosition {
                            id: index as u64 + 1,
                            student_id: student.0,
                            x: 0.08 + (index % 4) as f32 * 0.21,
                            y: 0.15 + (index / 4) as f32 * 0.20,
                        })
                        .collect()
                } else {
                    plan.desk_positions.clone()
                }
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "Plan de classe",
            &format!("Disposez les bureaux librement et déposez-y les photos des élèves • {name}"),
        );
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label("Plan enregistré");
            let mut plan_index = active_plan;
            egui::ComboBox::from_id_salt("seating_plan_select")
                .selected_text(
                    plans
                        .get(active_plan)
                        .map(|p| p.name.as_str())
                        .unwrap_or("Plan principal"),
                )
                .show_ui(ui, |ui| {
                    for (i, plan) in plans.iter().enumerate() {
                        ui.selectable_value(&mut plan_index, i, &plan.name);
                    }
                });
            if plan_index != active_plan {
                self.push_undo_snapshot();
                if let Some(c) = self.current_mut() {
                    c.current_plan = plan_index;
                    save(&self.data);
                }
                return;
            }
            ui.label("Taille des bureaux");
            ui.label(RichText::new("Glissez les cartes photo et placez-les librement. Les positions sont sauvegardées.").size(12.0).color(MUTED));
            if ui.button("+ Ajouter un bureau").clicked() {
                let count = desk_positions.len();
                self.push_undo_snapshot();
                if let Some(class) = self.current_mut() {
                    let id = class.next_desk_id;
                    class.next_desk_id = class.next_desk_id.saturating_add(1);
                    if let Some(plan) = class.plans.get_mut(active_plan) {
                        plan.desk_positions.push(DeskPosition { id, student_id: 0, x: 0.22 + (count % 4) as f32 * 0.18, y: 0.22 + (count / 4) as f32 * 0.18 });
                        plan.desk_positions_initialized = true;
                    }
                }
                save(&self.data);
            }
            if ui.button("Grille classique…").clicked() {
                self.notice = Some("Utilisez les commandes de grille ci-dessous pour remettre les bureaux en grille.".into());
            }
            if self.seating_synced_plan != Some((self.data.active_class, active_plan)) {
                self.seating_rows = rows.to_string();
                self.seating_columns = columns.to_string();
                self.seating_synced_plan = Some((self.data.active_class, active_plan));
            }
            ui.collapsing("Options de grille", |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.seating_rows).desired_width(48.0));
                    ui.label("×");
                    ui.add(egui::TextEdit::singleline(&mut self.seating_columns).desired_width(48.0));
                    if ui.button("Appliquer").clicked() {
                        if let (Ok(rows), Ok(columns)) = (self.seating_rows.parse::<usize>(), self.seating_columns.parse::<usize>()) {
                            if rows > 0 && columns > 0 && rows * columns <= 200 {
                                self.push_undo_snapshot();
                                if let Some(class) = self.current_mut() {
                                    if let Some(plan) = class.plans.get_mut(class.current_plan) {
                                        plan.rows = rows;
                                        plan.columns = columns;
                                        plan.student_ids.resize(rows * columns, None);
                                    }
                                }
                                save(&self.data);
                                self.toast("Dimensions du plan enregistrées.");
                            } else { self.toast("La grille doit contenir entre 1 et 200 places."); }
                        }
                    }
                });
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.plan_name)
                    .hint_text("Nom du nouveau plan")
                    .desired_width(150.0),
            );
            if ui.button("+ Nouveau plan").clicked() {
                let name = self.plan_name.trim().to_owned();
                if !name.is_empty() {
                    self.push_undo_snapshot();
                    if let Some(c) = self.current_mut() {
                        let rows = plans.get(active_plan).map(|p| p.rows).unwrap_or(4);
                        let columns = plans.get(active_plan).map(|p| p.columns).unwrap_or(6);
                        c.plans.push(SeatingPlan {
                            name,
                            rows,
                            columns,
                            legacy_seats: vec![],
                            student_ids: vec![None; rows * columns],
                            desk_positions: vec![],
                            desk_positions_initialized: true,
                        });
                        c.current_plan = c.plans.len() - 1;
                    }
                    self.plan_name.clear();
                    self.seating_synced_plan = None;
                    save(&self.data);
                    self.toast("Nouveau plan créé.");
                }
            }
        });
        let board_size = Vec2::new(ui.available_width().max(300.0), 560.0);
        let board_rect = ui.allocate_space(board_size).1;
        let layout = egui::Layout::default();
        let board = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("free_seating_board", active_plan))
                .max_rect(board_rect)
                .layout(layout),
        );
        let board_bg = if ui.visuals().dark_mode {
            Color32::from_rgb(38, 49, 66)
        } else {
            Color32::from_rgb(248, 250, 253)
        };
        board.painter().rect_filled(board_rect, 16.0, board_bg);
        board.painter().rect_stroke(
            board_rect,
            16.0,
            Stroke::new(1.0, Color32::from_rgb(218, 225, 238)),
            egui::StrokeKind::Inside,
        );
        board.painter().text(
            board_rect.center_top() + Vec2::new(0.0, 18.0),
            egui::Align2::CENTER_TOP,
            "ESPACE DE LA CLASSE — déposez les élèves ici",
            egui::FontId::proportional(13.0),
            MUTED,
        );
        let mut board_dirty = false;
        let mut board_dragged = false;
        let desk_size = Vec2::new(172.0, 112.0);
        let mut assignments = Vec::new();
        let mut changed_positions = Vec::new();
        let desks = plans
            .get(active_plan)
            .map(|plan| plan.desk_positions.clone())
            .unwrap_or_default();
        let pointer_released = ui.input(|input| input.pointer.any_released());
        let mut current_pointer = None;
        let mut active_dragged_student = None;
        for desk in &desks {
            let rect = egui::Rect::from_min_size(
                Pos2::new(
                    board_rect.left() + desk.x * board_rect.width(),
                    board_rect.top() + desk.y * board_rect.height(),
                ),
                Vec2::new(172.0, 112.0),
            );
            let seat = ui.interact(
                rect,
                egui::Id::new(("desk_drop", active_plan, desk.id)),
                egui::Sense::click_and_drag(),
            );
            let dragged_student =
                egui::DragAndDrop::payload::<u64>(ui.ctx()).map(|payload| *payload);
            if dragged_student.is_some() {
                active_dragged_student = dragged_student;
                current_pointer = ui.input(|input| input.pointer.interact_pos());
            }
            if pointer_released
                && seat.contains_pointer()
                && let Some(student_id) = dragged_student
            {
                assignments.push((desk.id, student_id));
            }
            let hovered = seat.hovered();
            let occupant = students.iter().find(|student| student.0 == desk.student_id);
            let fill = if hovered {
                Color32::from_rgb(221, 235, 255)
            } else {
                Color32::WHITE
            };
            ui.painter().rect_filled(rect, 12.0, fill);
            ui.painter().rect_stroke(
                rect,
                12.0,
                Stroke::new(
                    2.0,
                    if hovered {
                        ACCENT
                    } else {
                        Color32::from_rgb(203, 213, 228)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    rect.left_top() + Vec2::new(8.0, 8.0),
                    Vec2::new(30.0, 30.0),
                ),
                6.0,
                Color32::from_rgb(235, 241, 255),
            );
            ui.painter().text(
                rect.left_top() + Vec2::new(23.0, 23.0),
                egui::Align2::CENTER_CENTER,
                "",
                egui::FontId::proportional(18.0),
                ACCENT,
            );
            if let Some(student) = occupant {
                let photo_rect = egui::Rect::from_min_size(
                    rect.left_top() + Vec2::new(10.0, 48.0),
                    Vec2::splat(46.0),
                );
                if let Some(photo) = student
                    .2
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path))
                {
                    ui.painter().image(
                        photo.id(),
                        photo_rect,
                        egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter()
                        .circle_filled(photo_rect.center(), 22.0, ACCENT_WASH);
                    ui.painter().text(
                        photo_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "👤",
                        egui::FontId::proportional(20.0),
                        ACCENT,
                    );
                }
                ui.painter().text(
                    rect.left_top() + Vec2::new(65.0, 60.0),
                    egui::Align2::LEFT_CENTER,
                    &student.1,
                    egui::FontId::proportional(13.0),
                    INK,
                );
                ui.painter().text(
                    rect.left_top() + Vec2::new(65.0, 83.0),
                    egui::Align2::LEFT_CENTER,
                    "Élève · bureau",
                    egui::FontId::proportional(10.0),
                    MUTED,
                );
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Bureau libre",
                    egui::FontId::proportional(12.0),
                    MUTED,
                );
            }
            if seat.dragged()
                && let Some(pointer) = seat.interact_pointer_pos()
            {
                changed_positions.push((
                    desk.id,
                    ((pointer.x - board_rect.left() - rect.width() * 0.5) / board_rect.width())
                        .clamp(0.0, 1.0 - rect.width() / board_rect.width()),
                    ((pointer.y - board_rect.top() - rect.height() * 0.5) / board_rect.height())
                        .clamp(0.08, 1.0 - rect.height() / board_rect.height()),
                ));
                board_dirty = true;
                board_dragged = true;
            }
            if seat.clicked() && !board_dragged && dragged_student.is_none() {
                if let Some(index) = self
                    .selected_student
                    .filter(|index| *index < students.len())
                {
                    let student_id = students[index].0;
                    if let Some(class) = self.current_mut()
                        && let Some(plan) = class.plans.get_mut(active_plan)
                    {
                        plan.desk_positions_initialized = true;
                        if let Some(old) = plan
                            .desk_positions
                            .iter_mut()
                            .find(|item| item.student_id == student_id)
                        {
                            old.x = desk.x;
                            old.y = desk.y;
                        } else {
                            let id = class.next_desk_id;
                            class.next_desk_id = class.next_desk_id.saturating_add(1);
                            plan.desk_positions.push(DeskPosition {
                                id,
                                student_id,
                                x: desk.x,
                                y: desk.y,
                            });
                        }
                    }
                    self.selected_student = None;
                    board_dirty = true;
                }
            }
        }
        let available_students = students.clone();
        ui.add_space(12.0);
        ui.label(RichText::new("Élèves à placer — faites glisser leur photo vers un bureau existant, ou sur l’espace pour en créer un.").family(theme::bold()).color(INK));
        ui.horizontal_wrapped(|ui| {
            for (index, student) in available_students.iter().enumerate() {
                let texture = student
                    .2
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path));
                let response = ui.dnd_drag_source(
                    egui::Id::new(("free_student", student.0)),
                    student.0,
                    |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(texture) = &texture {
                                ui.add(
                                    egui::Image::new(texture)
                                        .fit_to_exact_size(Vec2::splat(58.0))
                                        .corner_radius(10.0),
                                );
                            } else {
                                ui.add_sized(
                                    [58.0, 58.0],
                                    egui::Label::new(RichText::new("👤").size(28.0)),
                                );
                            }
                            ui.label(RichText::new(&student.1).size(11.0));
                        });
                    },
                );
                let _ = (response, index);
            }
        });
        if pointer_released
            && let (Some(pointer), Some(id)) = (current_pointer, active_dragged_student)
            && board_rect.contains(pointer)
        {
            let over_desk = desks.iter().any(|desk| {
                egui::Rect::from_min_size(
                    Pos2::new(
                        board_rect.left() + desk.x * board_rect.width(),
                        board_rect.top() + desk.y * board_rect.height(),
                    ),
                    desk_size,
                )
                .contains(pointer)
            });
            if !over_desk {
                let id_desk = self.current().map(|class| class.next_desk_id).unwrap_or(1);
                desk_positions.push(DeskPosition {
                    id: id_desk,
                    student_id: id,
                    x: ((pointer.x - board_rect.left() - desk_size.x * 0.5) / board_rect.width())
                        .clamp(0.0, 1.0 - desk_size.x / board_rect.width()),
                    y: ((pointer.y - board_rect.top() - desk_size.y * 0.5) / board_rect.height())
                        .clamp(0.08, 1.0 - desk_size.y / board_rect.height()),
                });
                board_dirty = true;
            }
            egui::DragAndDrop::clear_payload(ui.ctx());
        }
        if !assignments.is_empty() || !changed_positions.is_empty() || board_dirty {
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut()
                && let Some(plan) = class.plans.get_mut(active_plan)
            {
                plan.desk_positions_initialized = true;
                for (id, x, y) in changed_positions {
                    if let Some(desk) = plan.desk_positions.iter_mut().find(|desk| desk.id == id) {
                        desk.x = x;
                        desk.y = y;
                    }
                }
                for (desk_id, student_id) in assignments {
                    let occupied_id = plan
                        .desk_positions
                        .iter()
                        .find(|desk| desk.id == desk_id)
                        .map(|desk| desk.student_id)
                        .unwrap_or_default();
                    if let Some(old_desk) = plan
                        .desk_positions
                        .iter_mut()
                        .find(|desk| desk.student_id == student_id)
                    {
                        old_desk.student_id = occupied_id;
                    }
                    if let Some(target_desk) = plan
                        .desk_positions
                        .iter_mut()
                        .find(|desk| desk.id == desk_id)
                    {
                        target_desk.student_id = student_id;
                    }
                }
                plan.desk_positions = desk_positions;
            }
            save(&self.data);
        }
    }
}
