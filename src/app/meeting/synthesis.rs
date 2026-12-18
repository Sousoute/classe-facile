//! Synthèse des trimestres sous l'araignée.
use super::*;

impl ClasseFacileApp {
    /// Sous l'araignée : appréciation globale, mention et assiduité des
    /// trimestres affichés, le plus récent en entier.
    pub(super) fn meeting_synthesis(
        &mut self,
        ui: &mut egui::Ui,
        student_id: u64,
        bulletins: &[Bulletin],
    ) {
        let dark = ui.visuals().dark_mode;
        let shown = PERIODS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.meeting.shown[*i])
            .filter_map(|(i, p)| crate::bulletin::find(bulletins, p).map(|b| (i, b)))
            .collect::<Vec<_>>();
        let Some(((latest_i, latest), older)) = shown.split_last() else {
            return;
        };
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        let mut action = None;
        // Des lignes de texte, pas de boutons : pas de hauteur minimale de ligne.
        let row_height = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Synthèse du trimestre")
                    .size(15.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            pill(ui, &latest.period, SERIES[*latest_i], true);
        });
        ui.add_space(4.0);
        synthesis_body(ui, latest, dark, &mut action, row_height);
        for (i, b) in older.iter().rev() {
            let title = if b.mention.is_empty() {
                b.period.clone()
            } else {
                format!("{} • {}", b.period, b.mention)
            };
            egui::CollapsingHeader::new(RichText::new(title).color(SERIES[*i]))
                .id_salt(("synthesis", student_id, &b.period))
                .show(ui, |ui| {
                    synthesis_body(ui, b, dark, &mut action, row_height)
                });
        }
        ui.spacing_mut().interact_size.y = row_height;
        match action {
            Some(SynthesisAction::Edit(period)) => self.open_bulletin_editor(student_id, &period),
            Some(SynthesisAction::Reread(period)) => self.reread_synthesis(student_id, &period),
            None => {}
        }
    }

    /// Relit la synthèse dans le PDF, sans toucher aux moyennes (peut-être
    /// déjà corrigées à la main).
    pub(super) fn reread_synthesis(&mut self, student_id: u64, period: &str) {
        let Some(path) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == student_id))
            .and_then(|s| crate::bulletin::find(&s.bulletins, period))
            .map(|b| b.path.clone())
        else {
            return;
        };
        let parsed = match crate::bulletin::read_pdf(Path::new(&path)) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.toast(format!("Lecture impossible : {error}."));
                return;
            }
        };
        if parsed.summary.is_empty() && parsed.mention.is_empty() && parsed.attendance.is_empty() {
            self.toast("Aucune synthèse trouvée dans ce PDF : saisissez-la avec « Saisir ».");
            return;
        }
        self.push_undo_snapshot();
        if let Some(b) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == student_id))
            .and_then(|s| s.bulletins.iter_mut().find(|b| b.period == period))
        {
            b.summary = parsed.summary;
            b.mention = parsed.mention;
            b.attendance = parsed.attendance;
        }
        save(&self.data);
        self.toast(format!("Synthèse du {period} relue."));
    }
}

pub(super) enum SynthesisAction {
    Edit(String),
    Reread(String),
}

pub(super) fn synthesis_body(
    ui: &mut egui::Ui,
    b: &Bulletin,
    dark: bool,
    action: &mut Option<SynthesisAction>,
    row_height: f32,
) {
    if !b.has_synthesis() {
        ui.label(RichText::new("Pas de synthèse pour ce trimestre.").color(theme::muted(dark)));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = row_height;
            let exists = Path::new(&b.path).is_file();
            if ui
                .add_enabled(exists, egui::Button::new("Relire le PDF"))
                .on_hover_text("Chercher l’appréciation globale dans le bulletin")
                .on_disabled_hover_text("Fichier introuvable sur cet ordinateur.")
                .clicked()
            {
                *action = Some(SynthesisAction::Reread(b.period.clone()));
            }
            if ui.button("Saisir").clicked() {
                *action = Some(SynthesisAction::Edit(b.period.clone()));
            }
        });
        return;
    }
    if !b.mention.is_empty() || !b.attendance.is_empty() {
        ui.horizontal(|ui| {
            if !b.mention.is_empty() {
                pill(ui, &b.mention, theme::accent(dark), false);
            }
            if !b.attendance.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(&b.attendance)
                            .size(12.5)
                            .color(theme::muted(dark)),
                    )
                    .wrap(),
                );
            }
        });
        ui.add_space(2.0);
    }
    if !b.summary.is_empty() {
        ui.label(
            RichText::new(&b.summary)
                .size(14.5)
                .color(theme::text(dark)),
        );
    }
}
