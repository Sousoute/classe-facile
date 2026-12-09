//! Évaluations nationales : la classe domaine par domaine, les groupes de
//! besoin qui en sortent, et la fiche de chaque élève, dessinée comme celle du
//! ministère pour que les parents la reconnaissent.

use super::*;
use crate::national::{Level, NationalEval, PageReading, Subject};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const RED: Color32 = Color32::from_rgb(214, 84, 84);
const ORANGE: Color32 = Color32::from_rgb(226, 146, 40);
const GREEN: Color32 = Color32::from_rgb(46, 150, 84);

pub(crate) fn level_color(level: Option<Level>, dark: bool) -> Color32 {
    match level {
        Some(Level::ABesoins) => RED,
        Some(Level::Fragile) => ORANGE,
        Some(Level::Satisfaisant) => GREEN,
        None => theme::muted(dark),
    }
}

#[derive(Default)]
pub(crate) struct NationalUi {
    subject: Subject,
    /// Groupe affiché : domaine et niveau (`None` : non évalués).
    filter: Option<(usize, Option<Level>)>,
    /// Élève dont la fiche est ouverte.
    student: Option<u64>,
    /// Fiches lues, en attente de vérification.
    import: Option<Vec<ImportItem>>,
}

pub(crate) struct ImportItem {
    include: bool,
    student: Option<u64>,
    source: PathBuf,
    reading: PageReading,
}

/// Libellé calé à gauche dans une case de largeur fixe.
fn left_label(ui: &mut egui::Ui, size: [f32; 2], label: egui::Label) -> egui::Response {
    ui.allocate_ui_with_layout(
        Vec2::from(size),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(Vec2::from(size));
            ui.add(label)
        },
    )
    .inner
}

/// Modification d'un domaine depuis la fiche dessinée.
enum Change {
    Score(f32),
    Level(Option<Level>),
}

impl ClasseFacileApp {
    pub(crate) fn national_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        let Some(class) = self.current() else {
            return;
        };
        let class_name = class.name.clone();
        let students: Vec<(u64, String, Vec<NationalEval>)> = class
            .students
            .iter()
            .map(|s| (s.id, s.display_name(order), s.national.clone()))
            .collect();
        let subject = self.national.subject;
        let with = students.iter().filter(|s| !s.2.is_empty()).count();
        Self::heading(
            ui,
            "Évaluations nationales",
            &format!(
                "{class_name} • début de 6e • {with} élève{} sur {} avec des résultats",
                if with > 1 { "s" } else { "" },
                students.len()
            ),
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            for s in Subject::ALL {
                if ui
                    .selectable_label(subject == s, RichText::new(s.label()).size(15.0))
                    .clicked()
                {
                    self.national.subject = s;
                    self.national.filter = None;
                }
            }
            ui.separator();
            if Self::accent_button(ui, "Importer des fiches (PDF)…") {
                self.national_pick_files();
            }
        });
        ui.add_space(10.0);
        if students.is_empty() {
            Self::card(ui, |ui| {
                ui.label("Ajoutez des élèves pour saisir leurs résultats.");
            });
            return;
        }
        if with == 0 {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Aucun résultat pour l’instant.")
                        .size(16.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(
                    RichText::new(
                        "Scannez les fiches individuelles (avec l’appareil photo ou le scanner du \
                         téléphone) et importez les PDF : un fichier par élève ou toute la classe \
                         dans un seul fichier, une fiche par page. Les barres sont mesurées sur \
                         l’image et l’élève est retrouvé grâce à son nom. Vous vérifiez avant \
                         d’enregistrer. Sans scan, cliquez sur un élève ci-dessous pour saisir \
                         ses résultats à la main.",
                    )
                    .color(theme::muted(dark)),
                );
            });
            ui.add_space(12.0);
        }

        let results: Vec<(u64, &str, Option<&NationalEval>)> = students
            .iter()
            .map(|(id, name, evals)| (*id, name.as_str(), crate::national::latest(evals, subject)))
            .collect();
        let names: Vec<String> = results
            .iter()
            .find_map(|r| r.2)
            .map(|e| e.domains.iter().map(|d| d.name.clone()).collect())
            .unwrap_or_else(|| subject.domains().iter().map(|d| d.to_string()).collect());
        let level_of = |eval: &NationalEval, i: usize| eval.domains.get(i).and_then(|d| d.level);
        let evaluated = results.iter().filter(|r| r.2.is_some()).count();

        if evaluated > 0 {
            let mut clicked = None;
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(format!("La classe en {}", subject.label().to_lowercase()))
                        .size(17.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(
                    RichText::new(format!(
                        "{evaluated} élève{} • cliquez sur une couleur pour voir le groupe",
                        if evaluated > 1 { "s" } else { "" }
                    ))
                    .color(theme::muted(dark)),
                );
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (i, name) in names.iter().enumerate() {
                    let counts: Vec<(Option<Level>, usize)> = [
                        Some(Level::ABesoins),
                        Some(Level::Fragile),
                        Some(Level::Satisfaisant),
                        None,
                    ]
                    .into_iter()
                    .map(|level| {
                        let n = results
                            .iter()
                            .filter_map(|r| r.2)
                            .filter(|e| level_of(e, i) == level)
                            .count();
                        (level, n)
                    })
                    .collect();
                    ui.horizontal(|ui| {
                        left_label(
                            ui,
                            [250.0, 26.0],
                            egui::Label::new(RichText::new(name).color(theme::text(dark)))
                                .truncate(),
                        );
                        let width = ui.available_width().max(200.0);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(width, 26.0), egui::Sense::click());
                        let total: usize = counts.iter().map(|c| c.1).sum();
                        let mut x = rect.left();
                        for (level, n) in &counts {
                            if *n == 0 {
                                continue;
                            }
                            let w = rect.width() * *n as f32 / total.max(1) as f32;
                            let seg = egui::Rect::from_min_size(
                                Pos2::new(x, rect.top()),
                                Vec2::new(w, rect.height()),
                            );
                            let selected = self.national.filter == Some((i, *level));
                            let mut fill = level_color(*level, dark);
                            if level.is_none() {
                                fill = theme::track(dark);
                            }
                            let hovered = response.hover_pos().is_some_and(|p| seg.contains(p));
                            if !(selected || hovered) && self.national.filter.is_some() {
                                fill = fill.gamma_multiply(0.55);
                            }
                            ui.painter()
                                .rect_filled(seg.shrink2(Vec2::new(1.0, 0.0)), 5.0, fill);
                            if selected {
                                ui.painter().rect_stroke(
                                    seg.shrink(1.0),
                                    5.0,
                                    Stroke::new(2.0, theme::text(dark)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if w > 22.0 {
                                ui.painter().text(
                                    seg.center(),
                                    egui::Align2::CENTER_CENTER,
                                    n.to_string(),
                                    theme::bold_font(13.0),
                                    if level.is_none() {
                                        theme::text(dark)
                                    } else {
                                        Color32::WHITE
                                    },
                                );
                            }
                            if response.clicked()
                                && response
                                    .interact_pointer_pos()
                                    .is_some_and(|p| seg.contains(p))
                            {
                                clicked = Some((i, *level));
                            }
                            x += w;
                        }
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(254.0);
                    for (level, label) in [
                        (Some(Level::ABesoins), "À besoins"),
                        (Some(Level::Fragile), "Fragile"),
                        (Some(Level::Satisfaisant), "Satisfaisant"),
                        (None, "Pas d’évaluation"),
                    ] {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                        let fill = if level.is_none() {
                            theme::track(dark)
                        } else {
                            level_color(level, dark)
                        };
                        ui.painter().rect_filled(r, 3.0, fill);
                        ui.label(RichText::new(label).size(12.5).color(theme::muted(dark)));
                        ui.add_space(8.0);
                    }
                });
            });
            if let Some(pick) = clicked {
                self.national.filter = if self.national.filter == Some(pick) {
                    None
                } else {
                    Some(pick)
                };
            }

            if let Some((domain, level)) = self.national.filter {
                let group: Vec<(u64, &str)> = results
                    .iter()
                    .filter(|r| r.2.is_some_and(|e| level_of(e, domain) == level))
                    .map(|r| (r.0, r.1))
                    .collect();
                ui.add_space(12.0);
                let mut close = false;
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} • {} ({})",
                                names.get(domain).map(String::as_str).unwrap_or(""),
                                level.map_or("Pas d’évaluation", Level::label),
                                group.len()
                            ))
                            .size(16.0)
                            .family(theme::bold())
                            .color(level_color(level, dark)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Fermer").clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (id, name) in &group {
                            if ui.button(*name).clicked() {
                                self.national.student = Some(*id);
                            }
                        }
                    });
                });
                if close {
                    self.national.filter = None;
                }
            }
            ui.add_space(12.0);
        }

        // Tableau : un élève par ligne, une mini-barre par domaine.
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Élève par élève")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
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
                    for (id, name, eval) in &results {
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

        let ctx = ui.ctx().clone();
        self.national_student_window(&ctx);
        self.national_import_window(&ctx);
    }

    /// Fiche d'un élève : les deux matières, modifiables.
    fn national_student_window(&mut self, ctx: &egui::Context) {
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
                                ui.label(
                                    RichText::new(subject.label())
                                        .size(17.0)
                                        .family(theme::bold())
                                        .color(theme::text(dark)),
                                );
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
        self.push_undo_snapshot();
        if let Some(student) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == id))
        {
            if let Some(subject) = create {
                crate::national::attach(&mut student.national, NationalEval::blank(subject, &year));
            }
            if let Some(subject) = remove {
                student.national.retain(|e| e.subject != subject);
            }
            for (subject, i, change) in changes {
                let latest_year =
                    crate::national::latest(&student.national, subject).map(|e| e.year.clone());
                let Some(eval) = student
                    .national
                    .iter_mut()
                    .find(|e| e.subject == subject && Some(&e.year) == latest_year.as_ref())
                else {
                    continue;
                };
                if let Some(domain) = eval.domains.get_mut(i) {
                    match change {
                        Change::Score(score) => {
                            domain.score = Some(score);
                            domain.level = Some(Level::of_score(score, crate::national::LIMITS));
                        }
                        Change::Level(level) => {
                            domain.level = level;
                            domain.score = level.map(|l| match domain.score {
                                Some(s) if Level::of_score(s, crate::national::LIMITS) == l => s,
                                _ => l.middle(),
                            });
                        }
                    }
                }
            }
        }
        save(&self.data);
    }

    fn national_pick_files(&mut self) {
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
                            include: reading.subject.is_some()
                                && reading.domains.iter().any(|d| d.level.is_some()),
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
    fn national_import_window(&mut self, ctx: &egui::Context) {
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
                let snapshot: Vec<(bool, Option<u64>, Option<Subject>)> = items
                    .iter()
                    .map(|i| (i.include, i.student, i.reading.subject))
                    .collect();
                egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                    for (index, item) in items.iter_mut().enumerate() {
                        egui::Frame::new()
                            .fill(theme::subtle_fill(dark))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut item.include, "");
                                    let file = item
                                        .source
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    ui.label(
                                        RichText::new(format!("{file} • page {}", item.reading.page))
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
                                                ui.selectable_value(&mut item.student, Some(*id), name);
                                            }
                                        });
                                    let before = item.reading.subject;
                                    egui::ComboBox::from_id_salt(("national_subject", index))
                                        .width(130.0)
                                        .selected_text(
                                            item.reading.subject.map_or("Matière ?", Subject::label),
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
                                    if item.reading.subject != before
                                        && let Some(s) = item.reading.subject
                                    {
                                        let names = s.domains();
                                        if names.len() == item.reading.domains.len() {
                                            for (d, n) in item.reading.domains.iter_mut().zip(names) {
                                                d.name = n.to_string();
                                            }
                                        } else {
                                            item.reading.domains =
                                                NationalEval::blank(s, "").domains;
                                        }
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
                                        super::meeting::badge(ui, &text, color, d.level.is_some(), 12.0);
                                    }
                                });
                                let mut notes = Vec::new();
                                if let Some(problem) = &item.reading.problem {
                                    notes.push(format!("Lecture : {problem}."));
                                }
                                if !item.reading.doubtful.is_empty() {
                                    notes.push(
                                        "« ? » : barre tout près d’une limite, vérifiez le symbole."
                                            .into(),
                                    );
                                }
                                if item.include {
                                    match (item.student, item.reading.subject) {
                                        (None, _) => notes.push("Élève non reconnu : choisissez-le.".into()),
                                        (_, None) => notes.push("Matière non reconnue : choisissez-la.".into()),
                                        (Some(id), Some(s)) => {
                                            let twice = snapshot
                                                .iter()
                                                .filter(|(inc, st, su)| *inc && *st == Some(id) && *su == Some(s))
                                                .count();
                                            if twice > 1 {
                                                notes.push("Deux fiches de la même matière pour cet élève : la dernière l’emporte.".into());
                                            } else if existing.contains(&(id, s)) {
                                                notes.push("Remplacera les résultats déjà saisis.".into());
                                            }
                                        }
                                    }
                                }
                                for note in notes {
                                    ui.horizontal(|ui| {
                                        ui.add_space(28.0);
                                        ui.label(RichText::new(note).size(12.5).color(theme::warn_text(dark)));
                                    });
                                }
                            });
                        ui.add_space(6.0);
                    }
                });
                ui.add_space(10.0);
                let ready = items
                    .iter()
                    .filter(|i| i.include && i.student.is_some() && i.reading.subject.is_some())
                    .count();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(ready > 0, |ui| {
                        if Self::accent_button(
                            ui,
                            &format!("Enregistrer {ready} fiche{}", if ready > 1 { "s" } else { "" }),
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

    fn national_save_import(&mut self, items: Vec<ImportItem>) {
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

/// Une fiche dessinée comme celle du ministère : une gélule par domaine, en
/// trois zones, la barre de l'élève et son niveau.
fn paint_sheet(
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
    let label_w = 240.0;
    let level_w = 130.0;
    let bar_w = (ui.available_width() - label_w - level_w - 16.0).max(180.0);
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.spacing_mut().interact_size.y = 22.0;
    ui.spacing_mut().button_padding.y = 2.0;
    // Noms des zones au-dessus de la première gélule.
    ui.horizontal(|ui| {
        ui.add_space(label_w + 8.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 14.0), egui::Sense::hover());
        for (from, to, label) in [
            (0.0, t1, "À besoins"),
            (t1, t2, "Fragile"),
            (t2, 1.0, "Satisfaisant"),
        ] {
            ui.painter().text(
                Pos2::new(
                    rect.left() + rect.width() * (from + to) / 2.0,
                    rect.center().y,
                ),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(11.5),
                theme::muted(dark),
            );
        }
    });
    for (i, domain) in eval.domains.iter().enumerate() {
        ui.horizontal(|ui| {
            left_label(
                ui,
                [label_w, 24.0],
                egui::Label::new(RichText::new(&domain.name).color(theme::text(dark))).truncate(),
            );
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
                        "Pas d’évaluation possible",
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
