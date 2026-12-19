//! Réunion parents-professeurs : les moyennes des bulletins de l'élève en
//! graphique « araignée », trimestre par trimestre, face à la classe.

use super::*;
use crate::bulletin::{Bulletin, PERIODS};
use crate::meeting::{Draft, short_period};
use std::path::Path;

mod body;
mod diagnostic;
mod editor;
mod fluency;
mod radar;
mod synthesis;

use radar::{Series, paint_radar};

const SERIES: [Color32; 3] = [
    Color32::from_rgb(52, 120, 220),
    Color32::from_rgb(232, 128, 36),
    Color32::from_rgb(46, 150, 84),
];
const CLASS: Color32 = Color32::from_rgb(120, 126, 136);

/// État de l'écran Réunion.
pub(crate) struct Meeting {
    /// Élève affiché.
    student: Option<u64>,
    /// Trimestres dessinés sur l'araignée.
    shown: [bool; 3],
    /// Moyenne de la classe dessinée en pointillés.
    class: bool,
    /// Élève dont le commentaire privé est affiché : en passant au suivant,
    /// il est de nouveau masqué (les parents regardent l'écran).
    comment: Option<u64>,
    /// Élève dont les retraits de la banque sont affichés (même raison).
    bank_losses: Option<u64>,
    /// Bulletin en cours de correction.
    draft: Option<Draft>,
}

impl Default for Meeting {
    fn default() -> Self {
        Self {
            student: None,
            shown: [true; 3],
            class: true,
            comment: None,
            bank_losses: None,
            draft: None,
        }
    }
}

impl Meeting {
    /// Oublie l'élève de la classe quittée et sa saisie en cours ; les
    /// trimestres affichés restent.
    pub(crate) fn forget_class(&mut self) {
        *self = Self {
            shown: self.shown,
            class: self.class,
            ..Self::default()
        };
    }
}

/// Une ligne d'élève dans la liste de la réunion.
#[derive(Clone)]
struct Row {
    id: u64,
    name: String,
    photo: Option<String>,
    bulletins: Vec<Bulletin>,
    comment: String,
    lsu: Option<String>,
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

impl ClasseFacileApp {
    pub(crate) fn meeting_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        let Some(class) = self.current() else {
            return;
        };
        let class_name = class.name.clone();
        let students: Vec<Row> = class
            .students
            .iter()
            .map(|s| Row {
                id: s.id,
                name: s.display_name(order),
                photo: s.photo.clone(),
                bulletins: s.bulletins.clone(),
                comment: s.comment.clone(),
                lsu: s.lsu.last().map(|f| f.path.clone()),
            })
            .collect();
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
            .meeting
            .student
            .and_then(|id| students.iter().position(|s| s.id == id))
            .unwrap_or(0);
        let Row {
            id: student_id,
            name,
            photo,
            bulletins,
            comment,
            lsu,
        } = students[position].clone();
        self.meeting_select(student_id);
        let go =
            |offset: isize| students[crate::meeting::step(position, students.len(), offset)].id;
        let mut next = None;
        let mut attach: Option<&'static str> = None;
        let mut keepsake: Option<(&'static str, bool)> = None;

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
                    for row in &students {
                        let n = row.bulletins.len();
                        let label = if n == 0 {
                            row.name.clone()
                        } else {
                            format!(
                                "{}  •  {n} bulletin{}",
                                row.name,
                                if n > 1 { "s" } else { "" }
                            )
                        };
                        ui.selectable_value(&mut picked, row.id, label);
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
                let with_bulletin = |period: &str| {
                    students
                        .iter()
                        .filter(|s| crate::bulletin::find(&s.bulletins, period).is_some())
                        .count()
                };
                let periods: Vec<&'static str> = PERIODS
                    .into_iter()
                    .filter(|p| with_bulletin(p) > 0)
                    .collect();
                if !periods.is_empty() {
                    ui.menu_button("Bulletin souvenir (PDF)…", |ui| {
                        for period in periods {
                            let own = crate::bulletin::find(&bulletins, period).is_some();
                            if ui
                                .add_enabled(own, egui::Button::new(format!("{name} — {period}")))
                                .on_disabled_hover_text("Pas de bulletin joint pour ce trimestre")
                                .clicked()
                            {
                                keepsake = Some((period, false));
                                ui.close();
                            }
                            let n = with_bulletin(period);
                            if ui
                                .button(format!(
                                    "Toute la classe — {period} ({n} élève{})",
                                    if n > 1 { "s" } else { "" }
                                ))
                                .clicked()
                            {
                                keepsake = Some((period, true));
                                ui.close();
                            }
                            ui.separator();
                        }
                        ui.label(
                            RichText::new("Le nom du collège se règle dans Paramètres.")
                                .size(12.0)
                                .color(theme::muted(dark)),
                        );
                    });
                }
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
                self.meeting_fluency(ui, student_id);
                self.meeting_diagnostic(ui, student_id);
                self.meeting_bank(ui, student_id);
                self.meeting_national(ui, student_id);
            });
        } else {
            self.meeting_body(ui, student_id, &bulletins, &comment);
        }

        if let Some(period) = attach {
            self.attach_bulletin(student_id, period);
        }
        if let Some((period, whole_class)) = keepsake {
            self.export_keepsake(period, (!whole_class).then_some(student_id));
        }
        if let Some(id) = next {
            self.meeting_select(id);
        }
    }

    /// Affiche un élève. Une saisie ouverte pour un autre élève (ou une autre
    /// classe) est abandonnée : elle ne s'affiche que sous son propre élève.
    fn meeting_select(&mut self, id: u64) {
        self.meeting.student = Some(id);
        if self.meeting.draft.as_ref().is_some_and(|d| d.student != id) {
            self.meeting.draft = None;
        }
    }

    fn attach_bulletin(&mut self, student_id: u64, period: &'static str) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf", "PDF"])
            .pick_file()
        else {
            return;
        };
        // Le menu décide ; un nom de fichier qui dit autre chose est signalé.
        let named = path
            .file_name()
            .and_then(|n| crate::bulletin::guess_period(&n.to_string_lossy()))
            .filter(|guess| *guess != period);
        match self.read_bulletin(&path, student_id, period) {
            Ok(bulletin) => {
                let mut summary = students::bulletin_summary(&bulletin);
                if let Some(named) = named {
                    summary.push_str(&format!(
                        " Attention : le nom du fichier indique le {named}, il est rangé au {period}."
                    ));
                }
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

    /// Bulletins souvenirs en PDF (modèle « moderne ») pour un trimestre :
    /// d'un élève, ou de tous ceux qui ont un bulletin pour ce trimestre.
    fn export_keepsake(&mut self, period: &str, only: Option<u64>) {
        let Some(class) = self.current() else {
            return;
        };
        let year = crate::national::school_year(&crate::library::today());
        let reports: Vec<crate::report_pdf::Report> = class
            .students
            .iter()
            .filter(|s| only.is_none_or(|id| s.id == id))
            .filter_map(|s| {
                let bulletin = crate::bulletin::find(&s.bulletins, period)?.clone();
                let fluency = PERIODS.map(|p| {
                    crate::fluency::find(&s.fluency, p).map(|run| (run.wcpm(), run.accuracy()))
                });
                Some(crate::report_pdf::Report {
                    name: format!("{} {}", s.first.trim(), s.last.trim())
                        .trim()
                        .to_owned(),
                    class_name: class.name.clone(),
                    school: self.data.school_name.clone(),
                    year: year.clone(),
                    period: period.to_owned(),
                    bulletin,
                    fluency,
                    school_year: class.school_year(),
                })
            })
            .collect();
        let Some(first) = reports.first() else {
            self.toast("Aucun bulletin pour ce trimestre.");
            return;
        };
        let short = short_period(period);
        let file = match &reports[..] {
            [one] => format!("Bulletin {short} - {}.pdf", one.name),
            _ => format!("Bulletins {short} - {}.pdf", first.class_name),
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(file.replace(['/', '\\', ':'], "-"))
            .save_file()
        else {
            return;
        };
        let bytes = crate::report_pdf::reports_pdf(&reports, crate::report_pdf::NAVY);
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                let n = reports.len();
                self.toast(if n == 1 {
                    "Bulletin souvenir enregistré.".to_owned()
                } else {
                    format!("{n} bulletins souvenirs enregistrés.")
                });
                crate::desktop::open_with_system(&path);
            }
            Err(error) => self.toast(format!("Enregistrement impossible : {error}.")),
        }
    }
}
