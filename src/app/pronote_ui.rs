//! Fenêtre « Copier pour Pronote » : la colonne de notes d'une évaluation,
//! vérifiable ligne à ligne avant de la coller dans un devoir Pronote.

use super::*;
use crate::pronote;

impl ClasseFacileApp {
    pub(crate) fn pronote_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.pronote_grade else {
            return;
        };
        let Some(class) = self.current() else {
            self.pronote_grade = None;
            return;
        };
        let Some(grade) = class.grades.get(index) else {
            self.pronote_grade = None;
            return;
        };
        let max = grade.max;
        let on_20 = self.pronote_on_20 && (max - 20.0).abs() > f32::EPSILON;
        let lines = pronote::column(class, grade, on_20.then_some(20.0));
        let title = grade.title.clone();
        let scale = if on_20 { 20.0 } else { max };
        let filled = lines.iter().filter(|l| !l.value.is_empty()).count();
        let mac = cfg!(target_os = "macos");

        let mut open = true;
        let mut copy = false;
        egui::Window::new("Copier pour Pronote")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, navbar::HEIGHT / 2.0])
            .show(ctx, |ui| {
                let dark = ui.visuals().dark_mode;
                ui.set_width(460.0);
                ui.spacing_mut().interact_size.y = 20.0;
                ui.label(
                    RichText::new(&title)
                        .size(17.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.add_space(4.0);
                if (max - 20.0).abs() > f32::EPSILON {
                    ui.horizontal(|ui| {
                        ui.label("Barème dans Pronote");
                        ui.selectable_value(
                            &mut self.pronote_on_20,
                            false,
                            format!("sur {}", format_score(max)),
                        );
                        ui.selectable_value(&mut self.pronote_on_20, true, "sur 20");
                    });
                }
                ui.add_space(4.0);
                let steps = [
                    format!(
                        "Dans Pronote, créez le devoir « {title} », noté sur {}.",
                        format_score(scale)
                    ),
                    "Cliquez « Copier les notes » ci-dessous.".to_owned(),
                    format!(
                        "Dans Pronote, cliquez la case du premier élève de la colonne du devoir, \
                         puis collez ({}).",
                        if mac { "⌘V" } else { "Ctrl+V" }
                    ),
                ];
                for (n, step) in steps.iter().enumerate() {
                    ui.label(format!("{}. {step}", n + 1));
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Avant de coller, vérifiez que Pronote liste les mêmes {} élèves, dans \
                         cet ordre : un élève de plus ou de moins décale toutes les notes.",
                        lines.len()
                    ))
                    .color(theme::warn_text(dark)),
                );
                ui.label(
                    RichText::new(
                        "Codes Pronote : A absent, D dispensé, W non rendu (compte 0). \
                         Case vide : pas de note.",
                    )
                    .size(12.0)
                    .color(theme::muted(dark)),
                );
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(theme::subtle_fill(dark))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .max_height((ctx.content_rect().height() - 510.0).max(120.0))
                            .show(ui, |ui| {
                                egui::Grid::new("pronote_preview")
                                    .num_columns(3)
                                    .spacing([14.0, 2.0])
                                    .show(ui, |ui| {
                                        for (n, line) in lines.iter().enumerate() {
                                            ui.label(
                                                RichText::new(format!("{}", n + 1))
                                                    .color(theme::muted(dark)),
                                            );
                                            ui.label(format!(
                                                "{} {}",
                                                line.last.to_uppercase(),
                                                line.first
                                            ));
                                            ui.label(
                                                RichText::new(if line.value.is_empty() {
                                                    "—"
                                                } else {
                                                    &line.value
                                                })
                                                .family(theme::bold())
                                                .color(if line.value.is_empty() {
                                                    theme::muted(dark)
                                                } else {
                                                    theme::text(dark)
                                                }),
                                            );
                                            ui.end_row();
                                        }
                                    });
                            });
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if widgets::filled_button(ui, "Copier les notes", None, 34.0).clicked() {
                        copy = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{filled} valeur{} sur {} lignes",
                            if filled > 1 { "s" } else { "" },
                            lines.len()
                        ))
                        .color(theme::muted(dark)),
                    );
                });
            });
        if copy {
            ctx.copy_text(pronote::clipboard(&lines));
            self.toast(format!(
                "{} lignes copiées : collez-les dans Pronote ({}).",
                lines.len(),
                if mac { "⌘V" } else { "Ctrl+V" }
            ));
        }
        if !open {
            self.pronote_grade = None;
        }
    }
}
