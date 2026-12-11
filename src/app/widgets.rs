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
        let painter = ui.painter();
        painter.add(
            egui::epaint::Shadow {
                offset: [0, 1],
                blur: 6,
                spread: 0,
                color: Color32::from_black_alpha((20.0 + 20.0 * hover) as u8),
            }
            .as_shape(rect, 9),
        );
        painter.rect_filled(rect, 9, fill);
        painter.galley(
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

/// Tuile de l'accueil : pastille de couleur avec son icône, titre, détail.
/// Sans grand chiffre (`big`), c'est un raccourci cliquable qui se soulève
/// au survol ; avec, une simple tuile de statistique.
pub(crate) fn tile(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: Icon,
    color: Color32,
    title: &str,
    detail: &str,
    big: Option<&str>,
) -> egui::Response {
    let clickable = big.is_none();
    let dark = ui.visuals().dark_mode;
    let sense = if clickable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let lift = if clickable {
        theme::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with("lift"),
            response.hovered(),
            theme::motion(0.18),
        ))
    } else {
        0.0
    };
    let pressed = clickable && response.is_pointer_button_down_on();
    let card = rect.translate(Vec2::new(
        0.0,
        -2.0 * lift + if pressed { 1.0 } else { 0.0 },
    ));
    let painter = ui.painter();
    let mut shadow = theme::card_shadow(dark);
    shadow.blur = (shadow.blur as f32 + 12.0 * lift) as u8;
    shadow.offset = [0, (2.0 + 5.0 * lift) as i8];
    painter.add(shadow.as_shape(card, 14));
    painter.rect_filled(card, 14, theme::card_fill(dark));
    if dark {
        painter.rect_stroke(
            card,
            14,
            Stroke::new(1.0, theme::border(true).gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    }
    let badge = egui::Rect::from_min_size(card.min + Vec2::new(18.0, 18.0), Vec2::splat(34.0));
    painter.rect_filled(badge, 9, color);
    icons::paint(painter, badge.shrink(8.0), icon, Color32::WHITE);
    let text_left = card.left() + 18.0;
    match big {
        Some(value) => {
            painter.text(
                Pos2::new(badge.right() + 12.0, badge.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::proportional(14.0),
                theme::muted(dark),
            );
            painter.text(
                Pos2::new(text_left, card.bottom() - 40.0),
                egui::Align2::LEFT_BOTTOM,
                value,
                theme::bold_font(34.0),
                theme::text(dark),
            );
            painter.text(
                Pos2::new(text_left, card.bottom() - 18.0),
                egui::Align2::LEFT_BOTTOM,
                detail,
                FontId::proportional(12.5),
                theme::muted(dark),
            );
        }
        None => {
            painter.text(
                Pos2::new(text_left, card.bottom() - 38.0),
                egui::Align2::LEFT_BOTTOM,
                title,
                theme::bold_font(15.0),
                theme::text(dark),
            );
            painter.text(
                Pos2::new(text_left, card.bottom() - 18.0),
                egui::Align2::LEFT_BOTTOM,
                detail,
                FontId::proportional(12.5),
                theme::muted(dark),
            );
        }
    }
    if clickable && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}
