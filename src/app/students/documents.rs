//! Fiche élève : commentaire, livret scolaire (LSU) et bulletins joints.

use super::*;

impl ClasseFacileApp {
    /// Fiche élève : commentaire libre et livret scolaire (un seul PDF).
    pub(super) fn student_comment_and_lsu(&mut self, ui: &mut egui::Ui, form: &mut StudentForm) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Commentaire")
                .family(theme::bold())
                .color(theme::text(ui.visuals().dark_mode)),
        );
        ui.add(
            egui::TextEdit::multiline(&mut form.draft.comment)
                .margin(widgets::FIELD)
                .hint_text("Points d’appui, besoins, aménagements, échanges avec la famille…")
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
        ui.label(
            RichText::new("Visible seulement ici, jamais sur le portail des élèves.")
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
        );
        ui.add_space(14.0);
        ui.label(
            RichText::new("Livret scolaire (LSU)")
                .family(theme::bold())
                .color(theme::text(ui.visuals().dark_mode)),
        );
        ui.label(
            RichText::new("Le dossier de tous ses bilans depuis le CP, en un seul PDF.")
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
        );
        let mut remove = None;
        for (index, file) in form.draft.lsu.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&file.name).color(theme::text(dark)));
                let exists = Path::new(&file.path).is_file();
                if ui
                    .add_enabled(exists, egui::Button::new("Ouvrir"))
                    .on_disabled_hover_text("Fichier introuvable sur cet ordinateur.")
                    .clicked()
                {
                    crate::desktop::open_with_system(&file.path);
                }
                if ui.button("Retirer").clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            form.draft.lsu.remove(index);
        }
        ui.horizontal(|ui| {
            let label = if form.draft.lsu.is_empty() {
                "Joindre le LSU (PDF)…"
            } else {
                "Remplacer le LSU…"
            };
            if ui.button(label).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf", "PDF"])
                    .pick_file()
            {
                let student_id = self.draft_student_id(form.editing);
                match crate::media::store_lsu(&path, student_id) {
                    Ok(stored) => {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "LSU.pdf".into());
                        attach_lsu(
                            &mut form.draft.lsu,
                            LsuFile {
                                period: String::new(),
                                path: stored,
                                name,
                            },
                        );
                        self.toast("LSU joint : il sera gardé à l’enregistrement de la fiche.");
                    }
                    Err(error) => self.toast(format!("PDF refusé : {error}.")),
                }
            }
        });
        ui.label(
            RichText::new(
                "Le PDF est recopié dans le dossier de Classe Facile : vous pouvez supprimer ou déplacer l’original.",
            )
            .size(12.0)
            .color(theme::muted(ui.visuals().dark_mode)),
        );
        ui.add_space(14.0);
        self.student_bulletins(ui, form);
    }

    /// Les trois bulletins de l'année, dont les moyennes sont lues pour la
    /// page « Réunion parents ».
    fn student_bulletins(&mut self, ui: &mut egui::Ui, form: &mut StudentForm) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Bulletins de l’année")
                .family(theme::bold())
                .color(theme::text(ui.visuals().dark_mode)),
        );
        ui.label(
            RichText::new(
                "Les moyennes de chaque matière sont lues dans le PDF pour le graphique de la page « Réunion parents ».",
            )
            .size(12.0)
            .color(theme::muted(ui.visuals().dark_mode)),
        );
        let student_id = self.draft_student_id(form.editing);
        let mut remove = None;
        let mut pick = None;
        egui::Grid::new("student_bulletins")
            .num_columns(4)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                for period in crate::bulletin::PERIODS {
                    ui.label(RichText::new(period).family(theme::bold()));
                    match crate::bulletin::find(&form.draft.bulletins, period) {
                        Some(b) => {
                            ui.label(
                                RichText::new(format!(
                                    "{} — {} matière{} lue{}",
                                    b.name,
                                    b.subjects.len(),
                                    if b.subjects.len() > 1 { "s" } else { "" },
                                    if b.subjects.len() > 1 { "s" } else { "" },
                                ))
                                .color(theme::text(dark)),
                            );
                            ui.horizontal(|ui| {
                                let exists = Path::new(&b.path).is_file();
                                if ui
                                    .add_enabled(exists, egui::Button::new("Ouvrir"))
                                    .on_disabled_hover_text(
                                        "Fichier introuvable sur cet ordinateur.",
                                    )
                                    .clicked()
                                {
                                    crate::desktop::open_with_system(&b.path);
                                }
                                if ui.button("Remplacer…").clicked() {
                                    pick = Some(period);
                                }
                                if ui.button("Retirer").clicked() {
                                    remove = Some(period);
                                }
                            });
                        }
                        None => {
                            ui.label(
                                RichText::new("—").color(theme::muted(ui.visuals().dark_mode)),
                            );
                            if ui.button("Joindre le bulletin (PDF)…").clicked() {
                                pick = Some(period);
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        if let Some(period) = remove {
            form.draft.bulletins.retain(|b| b.period != period);
        }
        if let Some(period) = pick
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf", "PDF"])
                .pick_file()
        {
            match self.read_bulletin(&path, student_id, period) {
                Ok(bulletin) => {
                    self.toast(bulletin_summary(&bulletin));
                    crate::bulletin::attach(&mut form.draft.bulletins, bulletin);
                }
                Err(error) => self.toast(format!("PDF refusé : {error}.")),
            }
        }
    }

    /// Recopie le PDF et lit ses moyennes. Un PDF sans texte est gardé quand
    /// même : les moyennes se saisissent alors à la main.
    pub(crate) fn read_bulletin(
        &mut self,
        path: &Path,
        student_id: u64,
        period: &str,
    ) -> Result<crate::bulletin::Bulletin, String> {
        let stored = crate::media::store_bulletin(path, student_id)?;
        let parsed = crate::bulletin::read_pdf(path).unwrap_or_default();
        Ok(crate::bulletin::Bulletin {
            period: period.to_owned(),
            path: stored,
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "bulletin.pdf".into()),
            subjects: parsed.subjects,
            general: parsed.general,
            class_general: parsed.class_general,
            summary: parsed.summary,
            mention: parsed.mention,
            attendance: parsed.attendance,
        })
    }
}

pub(crate) fn bulletin_summary(b: &crate::bulletin::Bulletin) -> String {
    match b.subjects.len() {
        0 => format!(
            "{} joint, mais aucune moyenne n’a pu y être lue (bulletin scanné ?) : saisissez-les dans « Réunion parents ».",
            b.period
        ),
        n => format!(
            "{} joint : {n} matières lues{}. Vérifiez-les dans « Réunion parents ».",
            b.period,
            b.general
                .map(|g| format!(", moyenne générale {}", crate::model::format_score(g)))
                .unwrap_or_default()
        ),
    }
}
