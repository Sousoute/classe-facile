//! Fiche dessinée comme celle du ministère.
use super::*;

/// Une fiche dessinée comme celle du ministère : une gélule par domaine, en
/// trois zones, la barre de l'élève et son niveau.
pub(super) fn paint_sheet(
    ui: &mut egui::Ui,
    eval: &NationalEval,
    editable: bool,
    dark: bool,
) -> Option<(usize, Change)> {
    ui.scope(|ui| sheet_rows(ui, eval, editable, dark)).inner
}

fn sheet_rows(
    ui: &mut egui::Ui,
    eval: &NationalEval,
    editable: bool,
    dark: bool,
) -> Option<(usize, Change)> {
    let (t1, t2) = crate::national::LIMITS;
    let mut change = None;
    // Dans la réunion parents, la fiche partage la largeur avec le reste :
    // tout se resserre au lieu de déborder.
    let available = ui.available_width();
    // Place réduite : noms courts des domaines (« Oral », « Écrit »), le nom
    // complet au survol ; un nom long tronqué deviendrait ambigu.
    let compact = available < 620.0;
    let label_w = if compact { 110.0 } else { 240.0 };
    let level_w = if editable { 130.0 } else { 96.0 };
    let bar_w = (available - label_w - level_w - 16.0).max(120.0);
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.spacing_mut().interact_size.y = 22.0;
    ui.spacing_mut().button_padding.y = 2.0;
    // Noms des zones au-dessus de la première gélule.
    ui.horizontal(|ui| {
        ui.add_space(label_w + 8.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 14.0), egui::Sense::hover());
        // Chaque nom est centré sur sa zone, sans chevaucher le précédent
        // (la zone « à besoins » est étroite).
        let mut right = rect.left();
        for (from, to, label) in [
            (0.0, t1, "À besoins"),
            (t1, t2, "Fragile"),
            (t2, 1.0, "Satisfaisant"),
        ] {
            let galley = ui.painter().layout_no_wrap(
                label.to_owned(),
                FontId::proportional(11.5),
                theme::muted(dark),
            );
            let center = rect.left() + rect.width() * (from + to) / 2.0;
            let left = (center - galley.size().x / 2.0).max(right);
            right = left + galley.size().x + 6.0;
            ui.painter().galley(
                Pos2::new(left, rect.center().y - galley.size().y / 2.0),
                galley,
                theme::muted(dark),
            );
        }
    });
    for (i, domain) in eval.domains.iter().enumerate() {
        ui.horizontal(|ui| {
            let name = if compact {
                eval.subject.short(i, &domain.name)
            } else {
                domain.name.clone()
            };
            left_label(
                ui,
                [label_w, 24.0],
                egui::Label::new(RichText::new(name).color(theme::text(dark))).truncate(),
            )
            .on_hover_text(&domain.name);
            let sense = if editable {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(Vec2::new(bar_w, 24.0), sense);
            let painter = ui.painter();
            let capsule = rect.shrink2(Vec2::new(0.0, 2.0));
            let r = (capsule.height() / 2.0) as u8;
            for (from, to, level) in [
                (0.0, t1, Level::ABesoins),
                (t1, t2, Level::Fragile),
                (t2, 1.0, Level::Satisfaisant),
            ] {
                let zone = egui::Rect::from_min_max(
                    Pos2::new(capsule.left() + capsule.width() * from, capsule.top()),
                    Pos2::new(capsule.left() + capsule.width() * to, capsule.bottom()),
                );
                let corners = CornerRadius {
                    nw: if from == 0.0 { r } else { 0 },
                    sw: if from == 0.0 { r } else { 0 },
                    ne: if to == 1.0 { r } else { 0 },
                    se: if to == 1.0 { r } else { 0 },
                };
                painter.rect_filled(
                    zone,
                    corners,
                    level_color(Some(level), dark).gamma_multiply(0.14),
                );
            }
            for t in [t1, t2] {
                let x = capsule.left() + capsule.width() * t;
                painter.line_segment(
                    [Pos2::new(x, capsule.top()), Pos2::new(x, capsule.bottom())],
                    Stroke::new(1.0, theme::border(dark)),
                );
            }
            painter.rect_stroke(
                capsule,
                r,
                Stroke::new(1.0, theme::border(dark)),
                egui::StrokeKind::Inside,
            );
            match (domain.score, domain.level) {
                (_, None) => {
                    painter.text(
                        capsule.center(),
                        egui::Align2::CENTER_CENTER,
                        if compact {
                            "Pas d’éval."
                        } else {
                            "Pas d’évaluation possible"
                        },
                        FontId::proportional(12.0),
                        theme::muted(dark),
                    );
                }
                (score, Some(level)) => {
                    let score = score.unwrap_or_else(|| level.middle());
                    let bar = egui::Rect::from_min_size(
                        Pos2::new(capsule.left() + 3.0, capsule.center().y - 6.0),
                        Vec2::new(((capsule.width() - 6.0) * score).max(10.0), 12.0),
                    );
                    painter.rect_filled(bar, 6.0, level_color(Some(level), dark));
                }
            }
            if editable {
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    let score = ((p.x - capsule.left()) / capsule.width()).clamp(0.0, 1.0);
                    change = Some((i, Change::Score(score)));
                }
                let mut level = domain.level;
                egui::ComboBox::from_id_salt(("national_level", eval.subject, i))
                    .width(level_w - 12.0)
                    .selected_text(
                        RichText::new(level.map_or("Pas d’éval.", Level::label))
                            .color(level_color(level, dark)),
                    )
                    .show_ui(ui, |ui| {
                        for l in Level::ALL {
                            ui.selectable_value(&mut level, Some(l), l.label());
                        }
                        ui.selectable_value(&mut level, None, "Pas d’évaluation");
                    });
                if level != domain.level {
                    change = Some((i, Change::Level(level)));
                }
            } else {
                ui.label(
                    RichText::new(domain.level.map_or("—", Level::label))
                        .family(theme::bold())
                        .color(level_color(domain.level, dark)),
                );
            }
        });
    }
    change
}
