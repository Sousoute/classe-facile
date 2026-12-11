//! Réunion parents-professeurs : les moyennes des bulletins de l'élève en
//! graphique « araignée », trimestre par trimestre, face à la classe.

use super::*;
use crate::bulletin::{Bulletin, PERIODS, SubjectAverage};
use std::path::Path;

const SERIES: [Color32; 3] = [
    Color32::from_rgb(52, 120, 220),
    Color32::from_rgb(232, 128, 36),
    Color32::from_rgb(46, 150, 84),
];
const CLASS: Color32 = Color32::from_rgb(120, 126, 136);

/// Saisie ou correction des moyennes d'un bulletin.
pub(crate) struct BulletinDraft {
    student: u64,
    period: String,
    rows: Vec<(String, String, String)>,
    general: String,
    class_general: String,
    summary: String,
    mention: String,
    attendance: String,
    error: String,
}

fn text_of(value: Option<f32>) -> String {
    value.map(crate::model::format_score).unwrap_or_default()
}

/// Vide : pas de moyenne ; sinon un nombre de 0 à 20.
fn parse_optional(text: &str) -> Result<Option<f32>, ()> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    match parse_decimal(text) {
        Some(v) if (0.0..=20.0).contains(&v) => Ok(Some(v)),
        _ => Err(()),
    }
}

struct Series {
    label: String,
    color: Color32,
    values: Vec<Option<f32>>,
    dashed: bool,
}

impl ClasseFacileApp {
    pub(crate) fn meeting_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        let Some(class) = self.current() else {
            return;
        };
        let class_name = class.name.clone();
        let students = class
            .students
            .iter()
            .map(|s| {
                (
                    s.id,
                    s.display_name(order),
                    s.photo.clone(),
                    s.bulletins.clone(),
                    s.comment.clone(),
                    s.lsu.last().map(|f| f.path.clone()),
                )
            })
            .collect::<Vec<_>>();
        Self::heading(
            ui,
            "Réunion parents-professeurs",
            &format!("Bulletins et moyennes • {class_name}"),
        );
        ui.add_space(12.0);
        if students.is_empty() {
            Self::card(ui, |ui| {
                ui.label("Ajoutez des élèves pour préparer la réunion.");
            });
            return;
        }
        let position = self
            .meeting_student
            .and_then(|id| students.iter().position(|s| s.0 == id))
            .unwrap_or(0);
        let (student_id, name, photo, bulletins, comment, lsu) = students[position].clone();
        self.meeting_student = Some(student_id);
        let go = |offset: isize| {
            let len = students.len() as isize;
            students[((position as isize + offset).rem_euclid(len)) as usize].0
        };
        let mut next = None;
        let mut attach: Option<&'static str> = None;

        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(RichText::new("◀").size(18.0)).min_size(Vec2::splat(40.0)))
                .on_hover_text("Élève précédent")
                .clicked()
            {
                next = Some(go(-1));
            }
            self.show_photo(ui, photo.as_deref(), 44.0);
            let mut picked = student_id;
            egui::ComboBox::from_id_salt("meeting_student")
                .width(240.0)
                .selected_text(RichText::new(&name).size(18.0).family(theme::bold()))
                .show_ui(ui, |ui| {
                    for (id, n, _, b, _, _) in &students {
                        let label = if b.is_empty() {
                            n.clone()
                        } else {
                            format!(
                                "{n}  •  {} bulletin{}",
                                b.len(),
                                if b.len() > 1 { "s" } else { "" }
                            )
                        };
                        ui.selectable_value(&mut picked, *id, label);
                    }
                });
            if picked != student_id {
                next = Some(picked);
            }
            if ui
                .add(egui::Button::new(RichText::new("▶").size(18.0)).min_size(Vec2::splat(40.0)))
                .on_hover_text("Élève suivant")
                .clicked()
            {
                next = Some(go(1));
            }
            ui.label(
                RichText::new(format!("{} / {}", position + 1, students.len()))
                    .color(theme::muted(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Joindre un bulletin…", |ui| {
                    for period in PERIODS {
                        let has = crate::bulletin::find(&bulletins, period).is_some();
                        if ui
                            .button(if has {
                                format!("Remplacer le bulletin du {period}")
                            } else {
                                format!("Bulletin du {period}")
                            })
                            .clicked()
                        {
                            attach = Some(period);
                            ui.close();
                        }
                    }
                });
                if let Some(path) = &lsu
                    && ui
                        .button("Ouvrir le LSU")
                        .on_hover_text("Le livret scolaire depuis le CP")
                        .clicked()
                {
                    crate::desktop::open_with_system(path);
                }
            });
        });
        ui.add_space(10.0);

        if bulletins.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Aucun bulletin pour cet élève.")
                        .size(16.0)
                        .family(theme::bold()),
                );
                ui.label(
                    RichText::new(
                        "Joignez le PDF de ses bulletins (exporté de Pronote, ÉcoleDirecte…) : \
                         les moyennes de chaque matière sont lues et dessinées en araignée.",
                    )
                    .color(theme::muted(dark)),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for period in PERIODS {
                        if ui
                            .button(format!("Joindre le bulletin du {period}…"))
                            .clicked()
                        {
                            attach = Some(period);
                        }
                    }
                });
                self.meeting_bank(ui, student_id);
                self.meeting_national(ui, student_id);
            });
        } else {
            self.meeting_body(ui, student_id, &bulletins, &comment);
        }

        if let Some(period) = attach
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf", "PDF"])
                .pick_file()
        {
            let period = crate::bulletin::guess_period(
                &path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            )
            .filter(|guess| *guess == period)
            .unwrap_or(period);
            match self.read_bulletin(&path, student_id, period) {
                Ok(bulletin) => {
                    let summary = students::bulletin_summary(&bulletin);
                    let empty = bulletin.subjects.is_empty();
                    self.push_undo_snapshot();
                    if let Some(student) = self
                        .current_mut()
                        .and_then(|c| c.students.iter_mut().find(|s| s.id == student_id))
                    {
                        crate::bulletin::attach(&mut student.bulletins, bulletin);
                    }
                    save(&self.data);
                    self.toast(summary);
                    if empty {
                        self.open_bulletin_editor(student_id, period);
                    }
                }
                Err(error) => self.toast(format!("PDF refusé : {error}.")),
            }
        }
        if let Some(id) = next {
            self.meeting_student = Some(id);
            if self
                .bulletin_draft
                .as_ref()
                .is_some_and(|d| d.student != id)
            {
                self.bulletin_draft = None;
            }
        }
    }

    fn meeting_body(
        &mut self,
        ui: &mut egui::Ui,
        student_id: u64,
        bulletins: &[Bulletin],
        comment: &str,
    ) {
        let dark = ui.visuals().dark_mode;
        let axes = crate::bulletin::subject_names(bulletins);
        let value = |b: &Bulletin, name: &str, class: bool| {
            b.subjects
                .iter()
                .find(|s| s.name == name)
                .and_then(|s| if class { s.class } else { s.student })
        };
        let mut series = Vec::new();
        let mut last_shown = None;
        for (i, period) in PERIODS.iter().enumerate() {
            if let Some(b) = crate::bulletin::find(bulletins, period)
                && self.meeting_shown[i]
            {
                series.push(Series {
                    label: period.replace("Trimestre ", "T"),
                    color: SERIES[i],
                    values: axes.iter().map(|a| value(b, a, false)).collect(),
                    dashed: false,
                });
                last_shown = Some(b);
            }
        }
        if self.meeting_class
            && let Some(b) = last_shown
        {
            series.insert(
                0,
                Series {
                    label: format!("Classe ({})", b.period.replace("Trimestre ", "T")),
                    color: CLASS,
                    values: axes.iter().map(|a| value(b, a, true)).collect(),
                    dashed: true,
                },
            );
        }

        let wide = ui.available_width() >= 840.0;
        let chart = if wide {
            (ui.available_width() * 0.5).min(560.0)
        } else {
            ui.available_width().min(560.0)
        };
        let layout = |ui: &mut egui::Ui, this: &mut Self| {
            Self::card(ui, |ui| {
                ui.set_width(chart - 40.0);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i, period) in PERIODS.iter().enumerate() {
                            if crate::bulletin::find(bulletins, period).is_none() {
                                continue;
                            }
                            let on = this.meeting_shown[i];
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(*period)
                                            .color(if on { Color32::WHITE } else { SERIES[i] })
                                            .family(theme::bold()),
                                    )
                                    .fill(if on {
                                        SERIES[i]
                                    } else {
                                        theme::card_fill(dark)
                                    })
                                    .stroke(Stroke::new(1.5, SERIES[i]))
                                    .corner_radius(14),
                                )
                                .clicked()
                            {
                                this.meeting_shown[i] = !on;
                            }
                        }
                        toggle(ui, &mut this.meeting_class, "Moyenne de la classe");
                    });
                    ui.add_space(6.0);
                    if axes.len() < 3 {
                        ui.label(
                            RichText::new(
                                "Il faut au moins 3 matières pour dessiner le graphique : \
                             corrigez les moyennes ci-contre.",
                            )
                            .color(theme::muted(dark)),
                        );
                    } else {
                        paint_radar(ui, chart - 40.0, &axes, &series);
                    }
                    this.meeting_synthesis(ui, student_id, bulletins);
                });
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                layout(ui, self);
                ui.add_space(12.0);
                ui.vertical(|ui| self.meeting_table(ui, student_id, bulletins, &axes, comment));
            });
        } else {
            layout(ui, self);
            ui.add_space(12.0);
            self.meeting_table(ui, student_id, bulletins, &axes, comment);
        }
    }

    fn meeting_table(
        &mut self,
        ui: &mut egui::Ui,
        student_id: u64,
        bulletins: &[Bulletin],
        axes: &[String],
        comment: &str,
    ) {
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let present = PERIODS
            .iter()
            .enumerate()
            .filter_map(|(i, p)| crate::bulletin::find(bulletins, p).map(|b| (i, b)))
            .collect::<Vec<_>>();
        let latest = present.last().map(|(_, b)| *b);
        let mut edit = None;
        let mut remove = None;
        Self::card(ui, |ui| {
            egui::Grid::new("meeting_table")
                .striped(true)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Matière").family(theme::bold()));
                    for (i, b) in &present {
                        ui.label(
                            RichText::new(b.period.replace("Trimestre ", "T"))
                                .family(theme::bold())
                                .color(SERIES[*i]),
                        );
                    }
                    ui.label(RichText::new("Classe").family(theme::bold()).color(muted));
                    ui.label(RichText::new("Évolution").family(theme::bold()));
                    ui.end_row();
                    let row = |ui: &mut egui::Ui,
                               label: &str,
                               values: Vec<Option<f32>>,
                               class: Option<f32>,
                               bold: bool| {
                        let text = |s: String| {
                            let r = RichText::new(s);
                            if bold { r.family(theme::bold()) } else { r }
                        };
                        ui.label(text(label.to_owned()));
                        for v in &values {
                            ui.label(text(
                                v.map(crate::model::format_score)
                                    .unwrap_or_else(|| "—".into()),
                            ));
                        }
                        ui.label(
                            RichText::new(
                                class
                                    .map(crate::model::format_score)
                                    .unwrap_or_else(|| "—".into()),
                            )
                            .color(muted),
                        );
                        let known = values.iter().flatten().collect::<Vec<_>>();
                        if known.len() >= 2 {
                            let delta = *known[known.len() - 1] - *known[0];
                            let (arrow, color) = if delta >= 0.5 {
                                ("▲", GREEN)
                            } else if delta <= -0.5 {
                                ("▼", Color32::from_rgb(200, 60, 50))
                            } else {
                                (if delta == 0.0 { "=" } else { "≈" }, muted)
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{arrow} {}{}",
                                    if delta > 0.0 { "+" } else { "" },
                                    crate::model::format_score(delta)
                                ))
                                .color(color),
                            );
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    };
                    for axis in axes {
                        let values = present
                            .iter()
                            .map(|(_, b)| {
                                b.subjects
                                    .iter()
                                    .find(|s| &s.name == axis)
                                    .and_then(|s| s.student)
                            })
                            .collect();
                        let class = latest.and_then(|b| {
                            b.subjects
                                .iter()
                                .find(|s| &s.name == axis)
                                .and_then(|s| s.class)
                        });
                        row(ui, axis, values, class, false);
                    }
                    row(
                        ui,
                        "Moyenne générale",
                        present.iter().map(|(_, b)| b.general).collect(),
                        latest.and_then(|b| b.class_general),
                        true,
                    );
                });
            ui.add_space(8.0);
            for (_, b) in &present {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&b.period).color(muted));
                    let exists = Path::new(&b.path).is_file();
                    if ui
                        .add_enabled(exists, egui::Button::new("PDF"))
                        .on_disabled_hover_text("Fichier introuvable sur cet ordinateur.")
                        .clicked()
                    {
                        crate::desktop::open_with_system(&b.path);
                    }
                    if ui
                        .button("Corriger")
                        .on_hover_text("Vérifier ce qui a été lu dans le PDF")
                        .clicked()
                    {
                        edit = Some(b.period.clone());
                    }
                    if ui.button("Retirer").clicked() {
                        remove = Some(b.period.clone());
                    }
                });
            }
        });
        if let Some(period) = edit {
            self.open_bulletin_editor(student_id, &period);
        }
        if let Some(period) = remove {
            self.push_undo_snapshot();
            if let Some(student) = self
                .current_mut()
                .and_then(|c| c.students.iter_mut().find(|s| s.id == student_id))
            {
                student.bulletins.retain(|b| b.period != period);
            }
            save(&self.data);
            self.toast(format!(
                "Bulletin du {period} retiré (Annuler pour le récupérer)."
            ));
        }
        if self.bulletin_draft.is_some() {
            ui.add_space(10.0);
            self.bulletin_editor(ui);
        }

        // Ce que Classe Facile sait de l'élève dans votre matière.
        ui.add_space(10.0);
        let mine = self
            .current()
            .map(|class| {
                class
                    .periods
                    .iter()
                    .filter_map(|period| {
                        let grades = class
                            .grades
                            .iter()
                            .filter(|g| &g.period == period)
                            .collect::<Vec<_>>();
                        if grades.is_empty() {
                            return None;
                        }
                        let average = |id: u64| {
                            weighted_average_20(
                                grades
                                    .iter()
                                    .map(|g| (g.score_for(id), g.max, g.coefficient)),
                            )
                        };
                        let all = class
                            .students
                            .iter()
                            .filter_map(|s| average(s.id))
                            .collect::<Vec<_>>();
                        let class_mean =
                            (!all.is_empty()).then(|| all.iter().sum::<f32>() / all.len() as f32);
                        Some((
                            period.clone(),
                            average(student_id),
                            class_mean,
                            grades.len(),
                        ))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Dans mon carnet de notes")
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            if mine.is_empty() {
                ui.label(RichText::new("Pas encore de notes.").color(muted));
            }
            egui::Grid::new("meeting_mine")
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for (period, own, class, count) in &mine {
                        ui.label(period);
                        ui.label(
                            RichText::new(
                                own.map(|v| {
                                    format!(
                                        "{}/20",
                                        crate::model::format_score((v * 100.0).round() / 100.0)
                                    )
                                })
                                .unwrap_or_else(|| "—".into()),
                            )
                            .family(theme::bold()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "classe {} • {count} évaluation{}",
                                class
                                    .map(|v| crate::model::format_score(
                                        (v * 100.0).round() / 100.0
                                    ))
                                    .unwrap_or_else(|| "—".into()),
                                if *count > 1 { "s" } else { "" }
                            ))
                            .color(muted),
                        );
                        ui.end_row();
                    }
                });
            if !comment.trim().is_empty() {
                ui.add_space(6.0);
                toggle(
                    ui,
                    &mut self.meeting_comment,
                    "Afficher mon commentaire privé",
                );
                if self.meeting_comment {
                    ui.label(RichText::new(comment).color(theme::text(dark)));
                }
            }
            self.meeting_bank(ui, student_id);
            self.meeting_national(ui, student_id);
        });
    }

    /// Banque de la classe : ce que l'élève a gagné, et pourquoi. Les retraits
    /// restent masqués tant qu'on ne les demande pas : la réunion n'est pas un
    /// réquisitoire.
    fn meeting_bank(&mut self, ui: &mut egui::Ui, student_id: u64) {
        let Some(bank) = self.current().map(|c| c.bank.clone()) else {
            return;
        };
        let counts = bank.motive_counts(student_id);
        let all = bank.summary(student_id, None);
        if counts.is_empty() && all.spent == 0 && all.given == 0 {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let red = Color32::from_rgb(214, 84, 84);
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Banque de la classe")
                .size(15.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        let mut line = format!(
            "{} € gagnés depuis le début · solde {} €",
            all.gained,
            bank.balance(student_id)
        );
        if all.spent > 0 {
            line.push_str(&format!(" · {} € de récompenses", all.spent));
        }
        if all.given > 0 {
            line.push_str(&format!(" · {} € donnés au coffre", all.given));
        }
        ui.label(RichText::new(line).color(theme::muted(dark)));
        let gains: Vec<_> = counts.iter().filter(|c| c.1).collect();
        let losses: Vec<_> = counts.iter().filter(|c| !c.1).collect();
        if gains.is_empty() {
            ui.label(RichText::new("Aucun gain pour l’instant.").color(theme::muted(dark)));
        } else {
            ui.horizontal_wrapped(|ui| {
                for (label, _, n) in gains.iter().take(8) {
                    badge(
                        ui,
                        &format!("{label} × {n}"),
                        theme::accent(dark),
                        false,
                        12.0,
                    );
                }
            });
        }
        if !losses.is_empty() {
            ui.add_space(4.0);
            // Case propre à l'élève : en passant au suivant, les retraits sont de nouveau masqués.
            let mut shown = self.meeting_bank_losses == Some(student_id);
            if ui
                .checkbox(
                    &mut shown,
                    format!("Afficher aussi les retraits ({} €)", all.lost),
                )
                .changed()
            {
                self.meeting_bank_losses = shown.then_some(student_id);
            }
            if shown {
                ui.horizontal_wrapped(|ui| {
                    for (label, _, n) in losses.iter().take(8) {
                        badge(ui, &format!("{label} × {n}"), red, false, 12.0);
                    }
                });
            }
        }
    }

    /// Sous l'araignée : appréciation globale, mention et assiduité des
    /// trimestres affichés, le plus récent en entier.
    fn meeting_synthesis(&mut self, ui: &mut egui::Ui, student_id: u64, bulletins: &[Bulletin]) {
        let dark = ui.visuals().dark_mode;
        let shown = PERIODS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.meeting_shown[*i])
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
    fn reread_synthesis(&mut self, student_id: u64, period: &str) {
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

    fn open_bulletin_editor(&mut self, student_id: u64, period: &str) {
        let bulletin = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == student_id))
            .and_then(|s| crate::bulletin::find(&s.bulletins, period))
            .cloned()
            .unwrap_or_default();
        let mut rows = bulletin
            .subjects
            .iter()
            .map(|s| (s.name.clone(), text_of(s.student), text_of(s.class)))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            rows = [
                "Français",
                "Mathématiques",
                "Histoire-Géo-EMC",
                "Anglais",
                "SVT",
                "Physique-Chimie",
                "EPS",
            ]
            .iter()
            .map(|n| (n.to_string(), String::new(), String::new()))
            .collect();
        }
        self.bulletin_draft = Some(BulletinDraft {
            student: student_id,
            period: period.to_owned(),
            rows,
            general: text_of(bulletin.general),
            class_general: text_of(bulletin.class_general),
            summary: bulletin.summary.clone(),
            mention: bulletin.mention.clone(),
            attendance: bulletin.attendance.clone(),
            error: String::new(),
        });
    }

    fn bulletin_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut draft) = self.bulletin_draft.take() else {
            return;
        };
        let mut close = false;
        let mut submit = false;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new(format!("Bulletin du {}", draft.period))
                    .size(16.0)
                    .family(theme::bold()),
            );
            ui.label(
                RichText::new(
                    "Vérifiez avec le PDF. Case vide : pas de moyenne (absent, non noté).",
                )
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
            );
            ui.add_space(6.0);
            let mut remove = None;
            egui::Grid::new("bulletin_editor")
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Matière").family(theme::bold()));
                    ui.label(RichText::new("Élève").family(theme::bold()));
                    ui.label(RichText::new("Classe").family(theme::bold()));
                    ui.label("");
                    ui.end_row();
                    for (i, (name, own, class)) in draft.rows.iter_mut().enumerate() {
                        ui.add_sized([180.0, 24.0], egui::TextEdit::singleline(name));
                        ui.add_sized([66.0, 24.0], egui::TextEdit::singleline(own).hint_text("—"));
                        ui.add_sized(
                            [66.0, 24.0],
                            egui::TextEdit::singleline(class).hint_text("—"),
                        );
                        if ui
                            .small_button("×")
                            .on_hover_text("Retirer cette matière")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                    ui.label(RichText::new("Moyenne générale").family(theme::bold()));
                    ui.add_sized(
                        [66.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.general).hint_text("—"),
                    );
                    ui.add_sized(
                        [66.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.class_general).hint_text("—"),
                    );
                    ui.end_row();
                });
            if let Some(i) = remove {
                draft.rows.remove(i);
            }
            if ui.small_button("+ Matière").clicked() {
                draft
                    .rows
                    .push((String::new(), String::new(), String::new()));
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Synthèse du trimestre").family(theme::bold()));
            let width = ui.available_width().min(520.0);
            ui.add(
                egui::TextEdit::multiline(&mut draft.summary)
                    .hint_text("Appréciation globale du conseil de classe")
                    .desired_rows(3)
                    .desired_width(width),
            );
            egui::Grid::new("bulletin_synthesis")
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Mention");
                    ui.add_sized(
                        [width - 90.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.mention)
                            .hint_text("Compliments, Encouragements…"),
                    );
                    ui.end_row();
                    ui.label("Assiduité");
                    ui.add_sized(
                        [width - 90.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.attendance)
                            .hint_text("Absences, retards"),
                    );
                    ui.end_row();
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if Self::accent_button(ui, "Enregistrer") {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    close = true;
                }
            });
            if !draft.error.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &draft.error);
            }
        });
        if submit {
            let mut subjects = Vec::new();
            let mut error = None;
            for (name, own, class) in &draft.rows {
                let name = name.trim();
                if name.is_empty() {
                    continue;
                }
                match (parse_optional(own), parse_optional(class)) {
                    (Ok(student), Ok(class)) => subjects.push(SubjectAverage {
                        name: name.to_owned(),
                        student,
                        class,
                    }),
                    _ => {
                        error = Some(format!("{name} : une moyenne de 0 à 20, ou vide."));
                        break;
                    }
                }
            }
            let general = parse_optional(&draft.general);
            let class_general = parse_optional(&draft.class_general);
            match (error, general, class_general) {
                (Some(e), _, _) => draft.error = e,
                (None, Ok(general), Ok(class_general)) => {
                    self.push_undo_snapshot();
                    if let Some(student) = self
                        .current_mut()
                        .and_then(|c| c.students.iter_mut().find(|s| s.id == draft.student))
                    {
                        if let Some(b) = student
                            .bulletins
                            .iter_mut()
                            .find(|b| b.period == draft.period)
                        {
                            b.subjects = subjects;
                            b.general = general;
                            b.class_general = class_general;
                            b.summary = draft.summary.trim().to_owned();
                            b.mention = draft.mention.trim().to_owned();
                            b.attendance = draft.attendance.trim().to_owned();
                        }
                    }
                    save(&self.data);
                    self.toast("Bulletin enregistré.");
                    close = true;
                }
                _ => draft.error = "Moyenne générale : un nombre de 0 à 20, ou vide.".into(),
            }
        }
        if !close {
            self.bulletin_draft = Some(draft);
        }
    }
}

/// Nom court sur le graphique, où la place manque.
fn short_name(name: &str) -> &str {
    match name {
        "Mathématiques" => "Maths",
        "Histoire-Géo-EMC" => "Hist.-Géo",
        "Éducation musicale" => "Musique",
        "Arts plastiques" => "Arts plast.",
        "Physique-Chimie" => "Phys.-Chimie",
        "Sciences et technologie" => "Sciences",
        other => other,
    }
}

/// Graphique en araignée : un axe par matière, de 0 (centre) à 20.
fn paint_radar(ui: &mut egui::Ui, width: f32, axes: &[String], series: &[Series]) {
    let dark = ui.visuals().dark_mode;
    let height = width * 0.86;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = (height / 2.0 - 34.0).min(width / 2.0 - 70.0);
    let n = axes.len();
    let dir = |k: usize| {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / n as f32;
        Vec2::new(a.cos(), a.sin())
    };
    let at = |k: usize, v: f32| center + dir(k) * radius * (v.clamp(0.0, 20.0) / 20.0);
    let grid = theme::border(dark);
    let muted = theme::muted(dark);

    for ring in [5.0, 10.0, 15.0, 20.0] {
        let points = (0..n).map(|k| at(k, ring)).collect::<Vec<_>>();
        let stroke = if ring == 10.0 {
            Stroke::new(1.6, theme::muted(dark).gamma_multiply(0.6))
        } else {
            Stroke::new(1.0, grid)
        };
        painter.add(egui::Shape::closed_line(points, stroke));
        painter.text(
            at(0, ring) + Vec2::new(4.0, 0.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{ring:.0}"),
            FontId::proportional(10.0),
            muted,
        );
    }
    for (k, axis) in axes.iter().enumerate() {
        painter.line_segment([center, at(k, 20.0)], Stroke::new(1.0, grid));
        let d = dir(k);
        let anchor = egui::Align2([
            if d.x > 0.3 {
                egui::Align::Min
            } else if d.x < -0.3 {
                egui::Align::Max
            } else {
                egui::Align::Center
            },
            if d.y > 0.3 {
                egui::Align::Min
            } else if d.y < -0.3 {
                egui::Align::Max
            } else {
                egui::Align::Center
            },
        ]);
        painter.text(
            center + d * (radius + 10.0),
            anchor,
            short_name(axis),
            theme::bold_font(13.0),
            theme::text(dark),
        );
    }

    let hover = response.hover_pos();
    let mut tip: Option<(Pos2, String)> = None;
    for s in series {
        // Remplissage en éventail depuis le centre : juste même si la forme
        // n'est pas convexe ; un trou là où la moyenne manque.
        if !s.dashed {
            let mut mesh = egui::Mesh::default();
            let fill = s.color.gamma_multiply(0.16);
            for k in 0..n {
                let j = (k + 1) % n;
                if let (Some(a), Some(b)) = (s.values[k], s.values[j]) {
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(center, fill);
                    mesh.colored_vertex(at(k, a), fill);
                    mesh.colored_vertex(at(j, b), fill);
                    mesh.add_triangle(base, base + 1, base + 2);
                }
            }
            painter.add(mesh);
        }
        for k in 0..n {
            let j = (k + 1) % n;
            if let (Some(a), Some(b)) = (s.values[k], s.values[j]) {
                let segment = [at(k, a), at(j, b)];
                if s.dashed {
                    painter.extend(egui::Shape::dashed_line(
                        &segment,
                        Stroke::new(2.0, s.color),
                        6.0,
                        4.0,
                    ));
                } else {
                    painter.line_segment(segment, Stroke::new(2.5, s.color));
                }
            }
        }
        for (k, value) in s.values.iter().enumerate() {
            if let Some(v) = *value {
                let p = at(k, v);
                if s.dashed {
                    painter.circle_stroke(p, 3.0, Stroke::new(1.5, s.color));
                } else {
                    painter.circle_filled(p, 4.0, s.color);
                }
                if hover.is_some_and(|h| h.distance(p) < 9.0) {
                    tip = Some((
                        p,
                        format!(
                            "{} — {} : {}",
                            axes[k],
                            s.label,
                            crate::model::format_score(v)
                        ),
                    ));
                }
            }
        }
    }
    // Légende.
    let mut x = rect.left() + 4.0;
    for s in series {
        let y = rect.bottom() - 10.0;
        if s.dashed {
            painter.extend(egui::Shape::dashed_line(
                &[Pos2::new(x, y), Pos2::new(x + 22.0, y)],
                Stroke::new(2.0, s.color),
                5.0,
                3.0,
            ));
        } else {
            painter.line_segment(
                [Pos2::new(x, y), Pos2::new(x + 22.0, y)],
                Stroke::new(3.0, s.color),
            );
        }
        let galley = painter.layout_no_wrap(s.label.clone(), FontId::proportional(12.0), muted);
        let w = galley.size().x;
        painter.galley(
            Pos2::new(x + 28.0, y - galley.size().y / 2.0),
            galley,
            muted,
        );
        x += 28.0 + w + 18.0;
    }
    if let Some((p, text)) = tip {
        let galley = painter.layout_no_wrap(text, theme::bold_font(13.0), Color32::WHITE);
        let size = galley.size() + Vec2::new(12.0, 8.0);
        let mut min = p + Vec2::new(10.0, -size.y - 6.0);
        min.x = min.x.min(rect.right() - size.x);
        let bubble = egui::Rect::from_min_size(min, size);
        painter.rect_filled(bubble, 6.0, INK);
        painter.galley(bubble.min + Vec2::new(6.0, 4.0), galley, Color32::WHITE);
    }
}

enum SynthesisAction {
    Edit(String),
    Reread(String),
}

fn pill(ui: &mut egui::Ui, text: &str, color: Color32, filled: bool) {
    badge(ui, text, color, filled, 12.0);
}

/// Petite pastille de texte colorée, dessinée à la main : un label avec
/// couleur de fond prend une hauteur de ligne bien plus grande que le texte.
pub(crate) fn badge(ui: &mut egui::Ui, text: &str, color: Color32, filled: bool, size: f32) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::bold_font(size),
        if filled { Color32::WHITE } else { color },
    );
    let padding = Vec2::new(6.0, 2.0);
    let (rect, _) = ui.allocate_exact_size(galley.size() + padding * 2.0, egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        4.0,
        if filled {
            color
        } else {
            color.gamma_multiply(0.15)
        },
    );
    ui.painter()
        .galley(rect.min + padding, galley, Color32::WHITE);
}

fn synthesis_body(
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
