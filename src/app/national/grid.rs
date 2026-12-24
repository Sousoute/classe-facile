//! Tableau élève par élève : une mini-barre par domaine.
use super::*;

impl ClasseFacileApp {
    pub(super) fn national_grid(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[Line],
        names: &[String],
        subject: Subject,
        dark: bool,
    ) {
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(card_title("Élève par élève", dark));
            ui.label(
                RichText::new(
                    "Cliquez sur un élève pour ouvrir sa fiche, la corriger ou la saisir.",
                )
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            let cell = ((ui.available_width() - 220.0) / names.len().max(1) as f32 - 8.0)
                .clamp(60.0, 120.0);
            ui.spacing_mut().interact_size.y = 0.0;
            egui::Grid::new("national_grid")
                .spacing(Vec2::new(8.0, 4.0))
                .show(ui, |ui| {
                    ui.label("");
                    for (i, name) in names.iter().enumerate() {
                        ui.add_sized(
                            [cell, 18.0],
                            egui::Label::new(
                                RichText::new(subject.short(i, name))
                                    .size(12.5)
                                    .color(theme::muted(dark)),
                            )
                            .truncate(),
                        )
                        .on_hover_text(name);
                    }
                    ui.end_row();
                    for Line { id, name, eval } in lines {
                        let row = left_label(
                            ui,
                            [212.0, 22.0],
                            egui::Label::new(RichText::new(*name).color(theme::text(dark)))
                                .truncate()
                                .selectable(false)
                                .sense(egui::Sense::click()),
                        );
                        if row.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let mut open = row.clicked();
                        for (i, domain_name) in names.iter().enumerate() {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::new(cell, 22.0), egui::Sense::click());
                            open |= response.clicked();
                            let domain = eval.and_then(|e| e.domains.get(i));
                            match domain {
                                Some(d) if d.level.is_some() => {
                                    let track = egui::Rect::from_center_size(
                                        rect.center(),
                                        Vec2::new(rect.width(), 10.0),
                                    );
                                    ui.painter().rect_filled(track, 5.0, theme::track(dark));
                                    let score =
                                        d.score.unwrap_or_else(|| d.level.unwrap().middle());
                                    let mut bar = track;
                                    bar.set_width((track.width() * score).max(8.0));
                                    ui.painter()
                                        .rect_filled(bar, 5.0, level_color(d.level, dark));
                                    response.on_hover_text(format!(
                                        "{} : {}",
                                        domain_name,
                                        d.level.unwrap().label()
                                    ));
                                }
                                Some(_) => {
                                    ui.painter().text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "pas d’éval.",
                                        FontId::proportional(11.5),
                                        theme::muted(dark),
                                    );
                                }
                                None => {
                                    ui.painter().text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "—",
                                        FontId::proportional(13.0),
                                        theme::muted(dark),
                                    );
                                }
                            }
                        }
                        if open {
                            self.national.student = Some(*id);
                        }
                        ui.end_row();
                    }
                });
        });
    }
}
