//! Fiche d'un élève (modifiable) et sa version en lecture seule pour la réunion parents.
use super::*;

impl ClasseFacileApp {
    /// Fiche d'un élève : les deux matières, modifiables.
    pub(super) fn national_student_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.national.student else {
            return;
        };
        let order = self.data.student_order;
        let Some(student) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == id))
        else {
            self.national.student = None;
            return;
        };
        let name = student.display_name(order);
        let evals = student.national.clone();
        let dark = self.dark_theme;
        let mut open = true;
        let mut changes: Vec<(Subject, usize, Change)> = Vec::new();
        let mut create = None;
        let mut remove = None;
        egui::Window::new(format!("{name} • évaluations nationales"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(780.0)
            .default_height(ctx.content_rect().height() - 80.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(780.0);
                let max_height = ctx.content_rect().height() - 150.0;
                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .show(ui, |ui| {
                        ui.label(
                    RichText::new(
                        "Cliquez dans une barre pour la corriger : la zone donne le niveau.",
                    )
                    .color(theme::muted(dark)),
                );
                        for subject in Subject::ALL {
                            ui.add_space(8.0);
                            let eval = crate::national::latest(&evals, subject);
                            ui.horizontal(|ui| {
                                ui.label(card_title(subject.label(), dark));
                                if let Some(e) = eval {
                                    ui.label(RichText::new(&e.year).color(theme::muted(dark)));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("Effacer").clicked() {
                                                remove = Some(subject);
                                            }
                                            if !e.path.is_empty()
                                                && ui
                                                    .button(format!(
                                                        "Ouvrir la fiche (page {})",
                                                        e.page
                                                    ))
                                                    .clicked()
                                            {
                                                crate::desktop::open_with_system(Path::new(
                                                    &e.path,
                                                ));
                                            }
                                        },
                                    );
                                }
                            });
                            match eval {
                                Some(e) => {
                                    if let Some((i, change)) = paint_sheet(ui, e, true, dark) {
                                        changes.push((subject, i, change));
                                    }
                                }
                                None => {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Pas de résultats.")
                                                .color(theme::muted(dark)),
                                        );
                                        if ui.button("Saisir à la main").clicked() {
                                            create = Some(subject);
                                        }
                                    });
                                }
                            }
                        }
                    });
            });
        if !open {
            self.national.student = None;
        }
        if changes.is_empty() && create.is_none() && remove.is_none() {
            return;
        }
        let year = crate::national::school_year(&crate::library::today());
        let Some(before) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == id))
            .map(|s| s.national.clone())
        else {
            return;
        };
        let mut evals = before.clone();
        if let Some(subject) = create {
            crate::national::attach(&mut evals, NationalEval::blank(subject, &year));
        }
        if let Some(subject) = remove {
            evals.retain(|e| e.subject != subject);
        }
        for (subject, i, change) in changes {
            crate::national::change_latest(&mut evals, subject, i, change);
        }
        // Un niveau choisi à l'identique ne crée pas d'étape d'annulation.
        if evals == before {
            return;
        }
        self.push_undo_snapshot();
        if let Some(student) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == id))
        {
            student.national = evals;
        }
        save(&self.data);
    }

    /// Réunion parents : les fiches de l'élève, en lecture seule.
    pub(crate) fn meeting_national(&mut self, ui: &mut egui::Ui, student_id: u64) {
        let Some(evals) = self.current().and_then(|c| {
            c.students
                .iter()
                .find(|s| s.id == student_id)
                .map(|s| s.national.clone())
        }) else {
            return;
        };
        if evals.is_empty() {
            return;
        }
        let dark = ui.visuals().dark_mode;
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Évaluations nationales (début de 6e)")
                .size(15.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        for subject in Subject::ALL {
            if let Some(eval) = crate::national::latest(&evals, subject) {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{} • {}", subject.label(), eval.year))
                        .family(theme::bold())
                        .color(theme::muted(dark)),
                );
                paint_sheet(ui, eval, false, dark);
            }
        }
    }
}
