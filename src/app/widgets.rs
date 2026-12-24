//! Contrôles dessinés à la main, façon macOS : boutons pleins qui réagissent
//! au survol et à l'appui, interrupteurs animés, notifications qui glissent.

use super::*;

/// Marge intérieure des champs d'une ligne : la hauteur d'un bouton.
pub(crate) const FIELD: egui::Margin = egui::Margin::symmetric(10, 7);

/// Bouton plein de couleur d'accent. `height` : 34 dans les barres d'outils,
/// 40 pour l'action principale d'un écran.
pub(crate) fn filled_button(
    ui: &mut egui::Ui,
    text: &str,
    width: Option<f32>,
    height: f32,
) -> egui::Response {
    filled(ui, text, 14.0, width.unwrap_or_default(), height, 8.0)
}

/// Le grand bouton d'un écran qui n'en a qu'un : une gélule. Sa largeur
/// minimale évite qu'il change de taille avec son libellé.
pub(crate) fn pill_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    filled(ui, text, 16.5, 132.0, 48.0, 24.0)
}

fn filled(
    ui: &mut egui::Ui,
    text: &str,
    font: f32,
    min_width: f32,
    height: f32,
    radius: f32,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::bold_font(font),
        theme::on_accent(dark),
    );
    let size = Vec2::new((galley.size().x + 32.0).max(min_width), height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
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
        ui.painter().rect_filled(rect, radius, fill);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(3.0),
                radius + 3.0,
                Stroke::new(2.0, theme::accent(dark)),
                egui::StrokeKind::Middle,
            );
        }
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

/// Rangée d'éléments centrée sur la largeur disponible. Leur largeur totale
/// n'est connue qu'une fois dessinés : celle de l'image d'avant sert à les
/// placer, et l'image est refaite aussitôt si elle a changé.
pub(crate) fn centered_row<R>(
    ui: &mut egui::Ui,
    key: &str,
    height: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let id = ui.id().with(("centered_row", key));
    let known: f32 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let left = (area.center().x - known / 2.0).max(area.left());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(area.with_min_x(left))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let result = add(&mut row);
    let used = row.min_rect().width();
    if (used - known).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_discard("rangée centrée");
    }
    result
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
            painter.add(theme::pill_shadow().as_shape(segment, 7));
            painter.rect_filled(segment, 7, theme::pill(dark));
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

/// Action écrite en couleur d'accent, sans fond : il apparaît au survol et
/// déborde un peu, le texte reste aligné sur ce qui l'entoure.
pub(crate) fn text_action(ui: &mut egui::Ui, text: &str, size: f32) -> egui::Response {
    let ink = theme::accent_text(ui.visuals().dark_mode);
    text_button(ui, text, size, ink, 0.0)
}

/// Bouton réduit à son texte, d'encre `ink` et large d'au moins `min_width`.
pub(crate) fn text_button(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    ink: Color32,
    min_width: f32,
) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::bold_font(size), ink);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(
            galley.size().x.max(min_width),
            (galley.size().y + 12.0).max(32.0),
        ),
        egui::Sense::click(),
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
    let around = egui::Rect::from_center_size(
        rect.center(),
        Vec2::new(galley.size().x + 24.0, rect.height()),
    );
    if response.hovered() || response.has_focus() {
        let fill = theme::control_fill(ui.visuals().dark_mode);
        ui.painter().rect_filled(around, rect.height() / 2.0, fill);
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, ink);
    response
}

/// Bouton rond réduit à son icône ; `tip` dit ce qu'il fait.
pub(crate) fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::click());
    let enabled = ui.is_enabled();
    let lit = enabled && (response.hovered() || response.has_focus());
    if lit {
        ui.painter()
            .circle_filled(rect.center(), 17.0, theme::control_fill(dark));
    }
    let ink = if enabled {
        theme::text(dark)
    } else {
        theme::control_stroke(dark)
    };
    icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
        icon,
        ink,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tip));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
}

/// Demande de confirmation avant une suppression, le reste de l'écran grisé.
/// `Some(true)` : confirmée ; `Some(false)` : abandonnée (Annuler, Échap ou
/// clic à côté).
pub(crate) fn confirm(ctx: &egui::Context, title: &str, text: &str, action: &str) -> Option<bool> {
    let style = ctx.global_style();
    let frame = egui::Frame::window(&style).inner_margin(24.0);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::new("confirm"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(70))
        .show(ctx, |ui| {
            let dark = ui.visuals().dark_mode;
            ui.set_width(360.0);
            ui.label(
                RichText::new(title)
                    .size(18.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(RichText::new(text).size(15.0).color(theme::muted(dark)));
            ui.add_space(12.0);
            let row = Vec2::new(ui.available_width(), 34.0);
            let order = egui::Layout::right_to_left(egui::Align::Center);
            ui.allocate_ui_with_layout(row, order, |ui| {
                let delete = egui::Button::new(
                    RichText::new(action)
                        .family(theme::bold())
                        .color(Color32::WHITE),
                );
                if ui.add(delete.fill(theme::DANGER)).clicked() {
                    answer = Some(true);
                }
                if ui.button("Annuler").clicked() {
                    answer = Some(false);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    answer
}

/// Menu ouvert par `button`, large d'au moins `width`.
pub(crate) fn menu(button: &egui::Response, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::menu(button).gap(4.0).show(|ui| {
        ui.set_min_width(width);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.spacing_mut().button_padding = Vec2::new(10.0, 7.0);
        add(ui);
    });
}

/// Section repliée sous un filet : son titre, un résumé à droite, un chevron.
/// Un clic sur la ligne l'ouvre ou la referme.
pub(crate) fn fold(
    ui: &mut egui::Ui,
    key: &str,
    title: &str,
    hint: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    let dark = ui.visuals().dark_mode;
    let id = ui.id().with(("fold", key));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::CollapsingHeader,
            true,
            state.is_open(),
            title,
        )
    });
    if response.clicked() {
        state.toggle(ui);
    }
    let painter = ui.painter();
    painter.hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, theme::border(dark)),
    );
    if response.hovered() || response.has_focus() {
        painter.rect_filled(
            rect.with_min_y(rect.top() + 1.0),
            0.0,
            theme::subtle_fill(dark),
        );
    }
    painter.text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        title,
        theme::bold_font(16.0),
        theme::text(dark),
    );
    let chevron = egui::Rect::from_center_size(
        Pos2::new(rect.right() - 9.0, rect.center().y),
        Vec2::splat(18.0),
    );
    let icon = if state.is_open() {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icons::paint(painter, chevron, icon, theme::muted(dark));
    painter.text(
        Pos2::new(chevron.left() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        hint,
        FontId::proportional(15.0),
        theme::muted(dark),
    );
    state.show_body_unindented(ui, |ui| {
        ui.add_space(4.0);
        add(ui);
        ui.add_space(24.0);
    });
    state.store(ui.ctx());
}

/// Texte d'un grand titre : gras, les lettres un peu resserrées.
pub(crate) fn title_job(text: &str, size: f32, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: theme::bold_font(size),
            color,
            extra_letter_spacing: -size * 0.03,
            ..Default::default()
        },
    );
    job
}

/// Sélectionne le texte d'un champ, du caractère `from` au caractère `to`.
pub(crate) fn select(
    ctx: &egui::Context,
    output: &mut egui::text_edit::TextEditOutput,
    from: usize,
    to: usize,
) {
    let range =
        egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(to));
    output.state.cursor.set_char_range(Some(range));
    output.state.clone().store(ctx, output.response.id);
}

/// Sélectionne tout : on tape directement la nouvelle valeur.
pub(crate) fn select_all(
    ctx: &egui::Context,
    output: &mut egui::text_edit::TextEditOutput,
    len: usize,
) {
    select(ctx, output, 0, len);
}
