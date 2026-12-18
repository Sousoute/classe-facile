//! La salle (fond, tableau, bureaux) et la liste « À placer », avec les
//! glisser-déposer d'élèves et de bureaux.

use super::*;

/// Géométrie de la salle à l'écran pour cette image.
#[derive(Clone, Copy)]
struct Room {
    /// Salle + liste, pour le peintre.
    area: egui::Rect,
    room: egui::Rect,
    /// Liste « À placer », à droite de la salle.
    side: egui::Rect,
    desk_px: Vec2,
}

impl Room {
    const SIDE_W: f32 = 200.0;
    const GAP: f32 = 14.0;

    fn allocate(ui: &mut egui::Ui, scale: f32) -> Self {
        let room_w = (ui.available_width() - Self::SIDE_W - Self::GAP).max(420.0);
        let room_h = room_w * plan::ASPECT;
        let (area, _) = ui.allocate_exact_size(
            Vec2::new(room_w + Self::GAP + Self::SIDE_W, room_h),
            egui::Sense::hover(),
        );
        let room = egui::Rect::from_min_size(area.min, Vec2::new(room_w, room_h));
        let side =
            egui::Rect::from_min_max(Pos2::new(room.right() + Self::GAP, area.top()), area.max);
        let (dw, dh) = plan::desk_size(scale);
        Self {
            area,
            room,
            side,
            desk_px: Vec2::new(dw * room_w, dh * room_h),
        }
    }

    fn to_screen(self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.room.left() + x * self.room.width(),
            self.room.top() + y * self.room.height(),
        )
    }

    /// Point de l'écran en coordonnées de la salle (0..1).
    fn normalized(&self, p: Pos2) -> (f32, f32) {
        (
            (p.x - self.room.left()) / self.room.width(),
            (p.y - self.room.top()) / self.room.height(),
        )
    }

    fn desk_rect(&self, desk: &DeskPosition) -> egui::Rect {
        egui::Rect::from_min_size(self.to_screen(desk.x, desk.y), self.desk_px)
    }

    /// Un élève lâché tout près d'un bureau (dans l'allée, à cheval sur le
    /// bord) va sur le bureau le plus proche : on ne vise pas au pixel près.
    fn drop_target(&self, view: &View, pointer: Pos2) -> Option<u64> {
        plan::drop_target(
            &view.desks,
            self.normalized(pointer),
            view.scale,
            (self.room.width(), self.room.height()),
            self.desk_px.min_elem() * 0.6,
        )
    }
}

impl ClasseFacileApp {
    pub(super) fn seating_room(&mut self, ui: &mut egui::Ui, view: &View) {
        let geometry = Room::allocate(ui, view.scale);
        let painter = ui.painter_at(geometry.area);
        let dark = ui.visuals().dark_mode;
        paint_floor(&painter, &geometry, dark);

        let pointer = ui.input(|i| i.pointer.latest_pos());
        let drop_desk = self
            .dragged_student()
            .and(pointer)
            .and_then(|p| geometry.drop_target(view, p));

        self.seating_desks(ui, &painter, view, &geometry, pointer, drop_desk);
        if view.desks.is_empty() {
            painter.text(
                geometry.room.center(),
                egui::Align2::CENTER_CENTER,
                "Salle vide : choisissez « Disposition… » pour poser un bureau par élève,\n\
                 ou « + Bureau » pour les poser un par un.",
                FontId::proportional(14.0),
                theme::muted(dark),
            );
        }
        self.waiting_list(ui, &painter, view, &geometry, pointer);
        self.student_drag(ui, view, &geometry, pointer, drop_desk);
        if let Some(SeatDrag::Desk { .. }) = self.seating.drag
            && !ui.input(|i| i.pointer.any_down())
        {
            // Sécurité : relâché hors de la fenêtre.
            self.seating.drag = None;
            save(&self.data);
        }
    }

    fn dragged_student(&self) -> Option<u64> {
        match self.seating.drag {
            Some(SeatDrag::Student { id, .. }) => Some(id),
            _ => None,
        }
    }

    fn seating_desks(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        view: &View,
        geometry: &Room,
        pointer: Option<Pos2>,
        drop_desk: Option<u64>,
    ) {
        let dark = ui.visuals().dark_mode;
        let mut delete_desk = None;
        for desk in &view.desks {
            let rect = geometry.desk_rect(desk);
            let response = ui.interact(
                rect,
                egui::Id::new(("desk", view.active, desk.id)),
                egui::Sense::click_and_drag(),
            );
            let occupant = view.student(desk.student_id);
            // Un bureau vide se déplace dans les deux modes ; un bureau occupé
            // seulement en mode « Déplacer les bureaux ».
            let movable = self.seating.mode == SeatMode::Desks || occupant.is_none();

            self.desk_drag(&response, view, geometry, desk, movable);
            self.desk_click(&response, desk);
            response.context_menu(|ui| {
                if let Some(student) = occupant
                    && ui
                        .button(format!("Libérer le bureau ({})", student.first))
                        .clicked()
                {
                    let id = student.id;
                    self.edit_plan(|plan, _| plan::unseat(plan, id));
                    ui.close();
                }
                if ui.button("Supprimer le bureau").clicked() {
                    let id = desk.id;
                    self.edit_plan(|plan, _| plan::remove_desk(plan, id));
                    ui.close();
                }
            });
            if response.hovered() && self.seating.drag.is_none() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }

            // Croix de suppression au survol, sur les bureaux qu'on peut déplacer.
            let badge = (movable
                && self.seating.drag.is_none()
                && pointer.is_some_and(|p| rect.expand(4.0).contains(p)))
            .then(|| {
                let size = (geometry.desk_px.min_elem() * 0.36).clamp(16.0, 22.0);
                let rect = egui::Rect::from_center_size(
                    rect.right_top() + Vec2::new(-size * 0.25, size * 0.25),
                    Vec2::splat(size),
                );
                let response = ui
                    .interact(
                        rect,
                        egui::Id::new(("desk_delete", view.active, desk.id)),
                        egui::Sense::click(),
                    )
                    .on_hover_text("Supprimer ce bureau");
                (rect, response)
            });
            if badge.as_ref().is_some_and(|(_, r)| r.clicked()) {
                delete_desk = Some(desk.id);
            }

            let target =
                drop_desk == Some(desk.id) || (self.seating.pick.is_some() && response.hovered());
            self.paint_desk(ui, painter, rect, desk, occupant, target);
            if let Some((rect, response)) = &badge {
                paint_delete_badge(ui, painter, *rect, response.hovered(), dark);
            }
        }
        if let Some(id) = delete_desk {
            self.edit_plan(|plan, _| plan::remove_desk(plan, id));
            self.toast("Bureau supprimé. « Annuler » le remet en place.".to_owned());
        }
    }

    /// Glisser un bureau le déplace (aimanté sur ses voisins) ; glisser depuis
    /// un bureau occupé, en mode « Placer les élèves », emporte l'élève.
    fn desk_drag(
        &mut self,
        response: &egui::Response,
        view: &View,
        geometry: &Room,
        desk: &DeskPosition,
        movable: bool,
    ) {
        if response.drag_started() {
            if movable {
                self.push_undo_snapshot();
                self.seating.drag = Some(SeatDrag::Desk {
                    id: desk.id,
                    raw: (desk.x, desk.y),
                });
            } else if desk.student_id != 0 {
                self.seating.drag = Some(SeatDrag::Student {
                    id: desk.student_id,
                    from_desk: Some(desk.id),
                });
            }
            self.seating.pick = None;
        }
        if response.dragged()
            && let Some(SeatDrag::Desk { id, raw }) = &mut self.seating.drag
            && *id == desk.id
        {
            let delta = response.drag_delta();
            raw.0 += delta.x / geometry.room.width();
            raw.1 += delta.y / geometry.room.height();
            let others: Vec<(f32, f32)> = view
                .desks
                .iter()
                .filter(|d| d.id != desk.id)
                .map(|d| (d.x, d.y))
                .collect();
            let (x, y) = plan::snap(raw.0, raw.1, &others, view.scale);
            self.touch_plan(|plan| plan::move_desk(plan, desk.id, x, y));
        }
        if response.drag_stopped()
            && matches!(self.seating.drag, Some(SeatDrag::Desk { id, .. }) if id == desk.id)
        {
            self.seating.drag = None;
            self.touch_plan(|plan| plan::bring_to_front(plan, desk.id));
            save(&self.data);
        }
    }

    /// Cliquer : asseoir l'élève choisi, ou choisir l'élève assis.
    fn desk_click(&mut self, response: &egui::Response, desk: &DeskPosition) {
        if !response.clicked() || self.seating.mode != SeatMode::Students {
            return;
        }
        match self.seating.pick {
            Some(id) if id == desk.student_id => self.seating.pick = None,
            Some(id) => {
                self.edit_plan(|plan, _| plan::seat(plan, desk.id, id));
                self.seating.pick = None;
            }
            None if desk.student_id != 0 => self.seating.pick = Some(desk.student_id),
            None => {}
        }
    }

    fn paint_desk(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        desk: &DeskPosition,
        occupant: Option<&SeatStudent>,
        target: bool,
    ) {
        let dark = ui.visuals().dark_mode;
        let being_moved =
            matches!(self.seating.drag, Some(SeatDrag::Desk { id, .. }) if id == desk.id);
        let lifted = matches!(self.seating.drag, Some(SeatDrag::Student { from_desk: Some(id), .. }) if id == desk.id);
        let picked = self.seating.pick.is_some() && self.seating.pick == Some(desk.student_id);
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
            Some(student) if !lifted => self.paint_student(ui, painter, rect, student, dark),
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
    }

    fn waiting_list(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        view: &View,
        geometry: &Room,
        pointer: Option<Pos2>,
    ) {
        let dark = ui.visuals().dark_mode;
        let side = geometry.side;
        let dragging = self.dragged_student();
        let over = dragging.is_some() && pointer.is_some_and(|p| side.contains(p));
        painter.rect(
            side,
            14.0,
            if over {
                theme::selected_fill(dark)
            } else {
                theme::card_fill(dark)
            },
            if over {
                Stroke::new(2.0, theme::accent(dark))
            } else {
                Stroke::new(1.0, theme::border(dark))
            },
            egui::StrokeKind::Inside,
        );
        let waiting = view.waiting();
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
                RichText::new(if view.students.is_empty() {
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
                    self.waiting_row(ui, student, dragging == Some(student.id), dark);
                }
            });
    }

    fn waiting_row(&mut self, ui: &mut egui::Ui, student: &SeatStudent, lifted: bool, dark: bool) {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 34.0),
            egui::Sense::click_and_drag(),
        );
        if response.drag_started() {
            self.seating.drag = Some(SeatDrag::Student {
                id: student.id,
                from_desk: None,
            });
            self.seating.pick = None;
        }
        if response.clicked() {
            self.seating.pick = if self.seating.pick == Some(student.id) {
                None
            } else {
                Some(student.id)
            };
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let fill = if self.seating.pick == Some(student.id) {
            theme::selected_fill(dark)
        } else if response.hovered() {
            theme::hover_fill(dark)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 8.0, fill);
        if lifted {
            return;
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

    /// Élève en cours de déplacement : il suit le pointeur, puis se pose au lâcher.
    fn student_drag(
        &mut self,
        ui: &egui::Ui,
        view: &View,
        geometry: &Room,
        pointer: Option<Pos2>,
        drop_desk: Option<u64>,
    ) {
        let Some(SeatDrag::Student { id, from_desk }) = self.seating.drag else {
            return;
        };
        if !ui.input(|i| i.pointer.any_down()) {
            self.seating.drag = None;
            let Some(p) = pointer else {
                return;
            };
            let over_list = geometry.side.contains(p);
            let in_room = geometry.room.contains(p);
            match plan::resolve_drop(from_desk, drop_desk, over_list, in_room) {
                plan::Drop::Seat(desk) => self.edit_plan(|plan, _| plan::seat(plan, desk, id)),
                plan::Drop::Unseat => self.edit_plan(|plan, _| plan::unseat(plan, id)),
                plan::Drop::NewDesk => {
                    let (dw, dh) = plan::desk_size(view.scale);
                    let (px, py) = geometry.normalized(p);
                    let (x, y) = plan::clamp(px - dw / 2.0, py - dh / 2.0, view.scale);
                    self.edit_plan(|plan, next| {
                        plan::add_desk(plan, x, y, id, next);
                    });
                }
                plan::Drop::Stay => {}
            }
            return;
        }
        let (Some(p), Some(student)) = (pointer, view.student(id)) else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let ghost = egui::Rect::from_center_size(p, geometry.desk_px.max(Vec2::new(96.0, 58.0)));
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

/// Sol de la salle et tableau.
fn paint_floor(painter: &egui::Painter, geometry: &Room, dark: bool) {
    let room = geometry.room;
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
        geometry.to_screen(0.3, 0.018),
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
}

/// Pastille « × » en haut à droite d'un bureau, rouge au survol.
fn paint_delete_badge(
    ui: &egui::Ui,
    painter: &egui::Painter,
    badge: egui::Rect,
    hovered: bool,
    dark: bool,
) {
    let fill = if hovered {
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
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}
