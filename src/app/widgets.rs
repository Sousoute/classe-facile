//! Contrôles dessinés à la main, façon macOS : boutons pleins qui réagissent
//! au survol et à l'appui, interrupteurs animés, notifications qui glissent.

use super::*;

/// Bouton plein de couleur d'accent. `height` : 34 dans les barres d'outils,
/// 40 pour l'action principale d'un écran.
pub(crate) fn filled_button(
    ui: &mut egui::Ui,
    text: &str,
    width: Option<f32>,
    height: f32,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::bold_font(14.0),
        theme::on_accent(dark),
    );
    let size = Vec2::new(
        width
            .unwrap_or(galley.size().x + 32.0)
            .max(galley.size().x + 24.0),
        height,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            response.hovered() && enabled,
            theme::motion(0.12),
        );
        let pressed = response.is_pointer_button_down_on();
        let base = theme::accent(dark);
        let mut fill = theme::mix(base, Color32::WHITE, 0.10 * hover);
        if pressed {
            fill = theme::mix(base, Color32::BLACK, 0.15);
        }
        if !enabled {
            fill = theme::mix(base, theme::card_fill(dark), 0.55);
        }
        ui.painter().rect_filled(rect, 8, fill);
        ui.painter().galley(
            rect.center() - galley.size() / 2.0,
            galley,
            theme::on_accent(dark),
        );
        if enabled && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    response
}

/// Interrupteur animé, avec son libellé : remplace la case à cocher.
pub(crate) fn toggle(
    ui: &mut egui::Ui,
    on: &mut bool,
    label: impl Into<egui::WidgetText>,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let label: egui::WidgetText = label.into();
    let galley = label.into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let switch = Vec2::new(34.0, 20.0);
    let gap = if galley.size().x > 0.0 { 8.0 } else { 0.0 };
    let size = Vec2::new(
        switch.x + gap + galley.size().x,
        switch.y.max(galley.size().y).max(22.0),
    );
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() && ui.is_enabled() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            *on,
            galley.text(),
        )
    });
    if ui.is_rect_visible(rect) {
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id, *on, theme::motion(0.16));
        let t = theme::ease_out(t);
        let track = egui::Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - switch.y / 2.0),
            switch,
        );
        let painter = ui.painter();
        let off = if dark {
            Color32::from_rgb(72, 72, 78)
        } else {
            Color32::from_rgb(214, 214, 220)
        };
        let mut fill = theme::mix(off, theme::accent(dark), t);
        if !ui.is_enabled() {
            fill = fill.gamma_multiply(0.5);
        }
        painter.rect_filled(track, switch.y / 2.0, fill);
        let radius = switch.y / 2.0 - 2.0;
        let x = egui::lerp(
            (track.left() + radius + 2.0)..=(track.right() - radius - 2.0),
            t,
        );
        let knob = Pos2::new(x, track.center().y);
        painter.add(
            egui::epaint::Shadow {
                offset: [0, 1],
                blur: 3,
                spread: 0,
                color: Color32::from_black_alpha(50),
            }
            .as_shape(
                egui::Rect::from_center_size(knob, Vec2::splat(radius * 2.0)),
                radius,
            ),
        );
        painter.circle_filled(knob, radius, Color32::WHITE);
        let text_color = if ui.is_enabled() {
            theme::text(dark)
        } else {
            theme::muted(dark)
        };
        painter.galley(
            Pos2::new(track.right() + gap, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
        if response.hovered() && ui.is_enabled() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    response
}

/// Progression d'une animation lancée à `since` (0 → 1, adoucie).
pub(crate) fn progress(ctx: &egui::Context, since: std::time::Instant, seconds: f32) -> f32 {
    let duration = theme::motion(seconds);
    if duration <= 0.0 {
        return 1.0;
    }
    let t = since.elapsed().as_secs_f32() / duration;
    if t < 1.0 {
        ctx.request_repaint();
    }
    theme::ease_out(t)
}

/// Sélecteur segmenté : une piste grise, l'option choisie posée sur une
/// pastille blanche. Renvoie l'option cliquée.
pub(crate) fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let dark = ui.visuals().dark_mode;
    let (pad, height, inset) = (16.0, 32.0, 3.0);
    let galleys: Vec<_> = labels
        .iter()
        .map(|l| {
            ui.painter().layout_no_wrap(
                (*l).to_owned(),
                theme::bold_font(13.5),
                Color32::PLACEHOLDER,
            )
        })
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 2.0 * pad).collect();
    let total = widths.iter().sum::<f32>() + 2.0 * inset;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(total, height), egui::Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 9, theme::control_fill(dark));
    let mut clicked = None;
    let mut x = rect.left() + inset;
    for (i, (galley, width)) in galleys.into_iter().zip(widths).enumerate() {
        let segment = egui::Rect::from_min_size(
            Pos2::new(x, rect.top() + inset),
            Vec2::new(width, height - 2.0 * inset),
        );
        x += width;
        let item = ui.interact(segment, response.id.with(i), egui::Sense::click());
        let on = i == selected;
        if on {
            painter.add(theme::card_shadow(dark).as_shape(segment, 7));
            painter.rect_filled(segment, 7, theme::card_fill(dark));
        }
        let color = if on || item.hovered() {
            theme::text(dark)
        } else {
            theme::muted(dark)
        };
        painter.galley(segment.center() - galley.size() / 2.0, galley, color);
        if item.hovered() && !on {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if item.clicked() && !on {
            clicked = Some(i);
        }
    }
    clicked
}

/// Un onglet souligné : texte gris, en gras et souligné d'accent s'il est
/// choisi. À poser dans `tab_row`.
pub(crate) fn tab_item(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let font = if selected {
        theme::bold_font(14.0)
    } else {
        FontId::proportional(14.0)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let size = Vec2::new(galley.size().x + 24.0, 40.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let color = if selected || response.hovered() {
        theme::text(dark)
    } else {
        theme::muted(dark)
    };
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                Pos2::new(rect.left() + 8.0, rect.bottom() - 2.0),
                Pos2::new(rect.right() - 8.0, rect.bottom()),
            ),
            1,
            theme::accent(dark),
        );
    }
    if response.hovered() && !selected {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Rangée d'onglets soulignés, posée sur un filet qui court sur toute la
/// largeur.
pub(crate) fn tab_row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let dark = ui.visuals().dark_mode;
    let left = ui.max_rect().left();
    let right = ui.max_rect().right();
    let inner = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        add(ui)
    });
    let y = inner.response.rect.bottom() - 0.5;
    ui.painter().line_segment(
        [Pos2::new(left, y), Pos2::new(right, y)],
        Stroke::new(1.0, theme::border(dark)),
    );
    inner.inner
}
