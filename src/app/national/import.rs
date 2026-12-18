//! Import des fiches scannées : lecture, vérification, enregistrement.
use super::*;

impl ClasseFacileApp {
    pub(super) fn national_pick_files(&mut self) {
        // Essais automatisés (compilation de mise au point seulement).
        #[cfg(debug_assertions)]
        let picked = std::env::var("CF_PICK")
            .ok()
            .map(|p| vec![PathBuf::from(p)]);
        #[cfg(not(debug_assertions))]
        let picked = None;
        let Some(files) = picked.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("PDF", &["pdf", "PDF"])
                .pick_files()
        }) else {
            return;
        };
        let students: Vec<(u64, String, String)> = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| (s.id, s.first.clone(), s.last.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut items = Vec::new();
        let mut errors = Vec::new();
        for source in files {
            let file = source
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let pages = std::fs::read(&source)
                .map_err(|e| e.to_string())
                .and_then(|bytes| crate::national::read_pdf(&bytes));
            match pages {
                Ok(pages) => {
                    for reading in pages {
                        let student = crate::national::find_student(
                            &reading.text,
                            students
                                .iter()
                                .map(|(id, f, l)| (*id, f.as_str(), l.as_str())),
                        );
                        items.push(ImportItem {
                            include: reading.readable(),
                            student,
                            source: source.clone(),
                            reading,
                        });
                    }
                }
                Err(error) => errors.push(format!("{file} : {error}")),
            }
        }
        if !errors.is_empty() {
            self.toast(format!("Fichier refusé : {}.", errors.join(" ; ")));
        }
        if !items.is_empty() {
            self.national.import = Some(items);
        }
    }

    /// Vérification des fiches lues avant de les enregistrer.
    pub(super) fn national_import_window(&mut self, ctx: &egui::Context) {
        let Some(mut items) = self.national.import.take() else {
            return;
        };
        let dark = self.dark_theme;
        let order = self.data.student_order;
        let class = self.current();
        let students: Vec<(u64, String)> = class
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| (s.id, s.display_name(order)))
                    .collect()
            })
            .unwrap_or_default();
        let existing: Vec<(u64, Subject)> = class
            .map(|c| {
                c.students
                    .iter()
                    .flat_map(|s| s.national.iter().map(move |e| (s.id, e.subject)))
                    .collect()
            })
            .unwrap_or_default();
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("Vérifier la lecture des fiches")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(860.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_width(860.0);
                ui.label(
                    RichText::new(
                        "Comparez avec les fiches : vert = ✓ satisfaisant, orange = « ~ » fragile, \
                         rouge = ✗ à besoins. Une erreur se corrige ensuite dans la fiche de \
                         l’élève.",
                    )
                    .color(theme::muted(dark)),
                );
                ui.add_space(8.0);
                let picks: Vec<crate::national::Pick> =
                    items.iter().map(ImportItem::pick).collect();
                egui::ScrollArea::vertical()
                    .max_height(440.0)
                    .show(ui, |ui| {
                        for (index, item) in items.iter_mut().enumerate() {
                            egui::Frame::new()
                                .fill(theme::subtle_fill(dark))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        toggle(ui, &mut item.include, "");
                                        let file = item
                                            .source
                                            .file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .unwrap_or_default();
                                        ui.label(
                                            RichText::new(format!(
                                                "{file} • page {}",
                                                item.reading.page
                                            ))
                                            .color(theme::muted(dark)),
                                        );
                                        let label = item
                                            .student
                                            .and_then(|id| students.iter().find(|s| s.0 == id))
                                            .map(|s| s.1.clone())
                                            .unwrap_or_else(|| "Choisir l’élève…".into());
                                        egui::ComboBox::from_id_salt(("national_student", index))
                                            .width(200.0)
                                            .selected_text(label)
                                            .show_ui(ui, |ui| {
                                                for (id, name) in &students {
                                                    ui.selectable_value(
                                                        &mut item.student,
                                                        Some(*id),
                                                        name,
                                                    );
                                                }
                                            });
                                        let before = item.reading.subject;
                                        egui::ComboBox::from_id_salt(("national_subject", index))
                                            .width(130.0)
                                            .selected_text(
                                                item.reading
                                                    .subject
                                                    .map_or("Matière ?", Subject::label),
                                            )
                                            .show_ui(ui, |ui| {
                                                for s in Subject::ALL {
                                                    ui.selectable_value(
                                                        &mut item.reading.subject,
                                                        Some(s),
                                                        s.label(),
                                                    );
                                                }
                                            });
                                        if let Some(s) = item.reading.subject
                                            && item.reading.subject != before
                                        {
                                            item.reading.set_subject(s);
                                        }
                                    });
                                    let subject = item.reading.subject.unwrap_or_default();
                                    ui.spacing_mut().interact_size.y = 0.0;
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_space(28.0);
                                        for (i, d) in item.reading.domains.iter().enumerate() {
                                            let mut text = subject.short(i, &d.name);
                                            if item.reading.doubtful.contains(&i) {
                                                text.push_str(" ?");
                                            }
                                            let color = level_color(d.level, dark);
                                            crate::app::meeting::badge(
                                                ui,
                                                &text,
                                                color,
                                                d.level.is_some(),
                                                12.0,
                                            );
                                        }
                                    });
                                    let notes = crate::national::import_notes(
                                        &item.reading,
                                        item.pick(),
                                        &picks,
                                        &existing,
                                    );
                                    for note in notes {
                                        ui.horizontal(|ui| {
                                            ui.add_space(28.0);
                                            ui.label(
                                                RichText::new(note)
                                                    .size(12.5)
                                                    .color(theme::warn_text(dark)),
                                            );
                                        });
                                    }
                                });
                            ui.add_space(6.0);
                        }
                    });
                ui.add_space(10.0);
                let ready = items.iter().filter(|i| i.pick().ready()).count();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(ready > 0, |ui| {
                        if Self::accent_button(
                            ui,
                            &format!(
                                "Enregistrer {ready} fiche{}",
                                if ready > 1 { "s" } else { "" }
                            ),
                        ) {
                            confirm = true;
                        }
                    });
                    if ui.button("Annuler").clicked() {
                        cancel = true;
                    }
                });
            });
        if confirm {
            self.national_save_import(items);
        } else if open && !cancel {
            self.national.import = Some(items);
        }
    }

    pub(super) fn national_save_import(&mut self, items: Vec<ImportItem>) {
        let year = crate::national::school_year(&crate::library::today());
        let mut copies: HashMap<PathBuf, String> = HashMap::new();
        let mut saved = 0;
        self.push_undo_snapshot();
        for item in items.into_iter().filter(|i| i.include) {
            let (Some(id), Some(subject)) = (item.student, item.reading.subject) else {
                continue;
            };
            let path = copies
                .entry(item.source.clone())
                .or_insert_with(|| crate::media::store_national(&item.source).unwrap_or_default())
                .clone();
            let eval = NationalEval {
                subject,
                year: if item.reading.year.is_empty() {
                    year.clone()
                } else {
                    item.reading.year.clone()
                },
                domains: item.reading.domains,
                path,
                page: item.reading.page,
            };
            if let Some(student) = self
                .current_mut()
                .and_then(|c| c.students.iter_mut().find(|s| s.id == id))
            {
                crate::national::attach(&mut student.national, eval);
                saved += 1;
            }
        }
        save(&self.data);
        self.toast(format!(
            "{saved} fiche{} enregistrée{}.",
            if saved > 1 { "s" } else { "" },
            if saved > 1 { "s" } else { "" }
        ));
    }
}
