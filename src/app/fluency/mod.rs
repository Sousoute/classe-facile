//! Écran « Fluence de lecture » : textes à lire, tableau des scores par
//! trimestre, et passation chronométrée d'un élève.

use super::*;
use crate::fluency::{self, FluencyText, PERIODS, Run};
use std::collections::BTreeSet;
use std::time::Instant;

mod reading;
mod texts;

/// Texte en cours de saisie ou de correction.
struct TextEditor {
    id: Option<u64>,
    title: String,
    text: String,
    error: String,
}

/// Passation en cours. L'élève est désigné par son identifiant.
struct Passation {
    student: u64,
    period: &'static str,
    text: FluencyText,
    started: Option<Instant>,
    /// Durée de lecture, une fois le chronomètre arrêté.
    stopped: Option<u32>,
    errors: BTreeSet<usize>,
    last: Option<usize>,
    /// Après l'arrêt : un clic désigne le dernier mot lu (sinon une erreur).
    marking_last: bool,
    saved: bool,
}

impl Passation {
    fn new(student: u64, period: &'static str, text: FluencyText) -> Self {
        Self {
            student,
            period,
            text,
            started: None,
            stopped: None,
            errors: BTreeSet::new(),
            last: None,
            marking_last: false,
            saved: false,
        }
    }
}

/// État de l'écran, gardé d'une image à l'autre.
#[derive(Default)]
pub(crate) struct FluencyUi {
    /// Trimestre choisi (`None` : d'après la date du jour).
    period: Option<&'static str>,
    /// Texte choisi pour les passations (`None` : le premier).
    text: Option<u64>,
    editor: Option<TextEditor>,
    passation: Option<Passation>,
}

impl FluencyUi {
    /// La passation ouverte concernait un élève de l'autre classe.
    pub(crate) fn forget_class(&mut self) {
        self.passation = None;
    }
}

impl ClasseFacileApp {
    fn fluency_period(&self) -> &'static str {
        self.fluency
            .period
            .unwrap_or_else(|| fluency::period_of(&crate::library::today()))
    }

    /// Le texte des passations : celui choisi, sinon celui que la classe a
    /// déjà lu ce trimestre, sinon le premier.
    fn fluency_text(&self) -> Option<&FluencyText> {
        let texts = &self.data.fluency_texts;
        let period = self.fluency_period();
        let class_text = || {
            let students = &self.current()?.students;
            fluency::usual_text(
                students
                    .iter()
                    .filter_map(|s| fluency::find(&s.fluency, period)),
            )
        };
        self.fluency
            .text
            .or_else(class_text)
            .and_then(|id| texts.iter().find(|t| t.id == id))
            .or(texts.first())
    }

    pub(crate) fn fluency_page(&mut self, ui: &mut egui::Ui) {
        if self.fluency.passation.is_some() {
            self.fluency_reading(ui);
            return;
        }
        let class_name = self.current().map(|c| c.name.clone()).unwrap_or_default();
        Self::heading(
            ui,
            "Fluence de lecture",
            &format!("Mots correctement lus en une minute • {class_name}"),
        );
        ui.add_space(14.0);
        egui::ScrollArea::vertical()
            .id_salt("fluency_page")
            .show(ui, |ui| {
                self.fluency_texts_card(ui);
                ui.add_space(12.0);
                self.fluency_students_card(ui);
            });
    }

    fn fluency_students_card(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let period = self.fluency_period();
        let order = self.data.student_order;
        let year = self.current().and_then(Classroom::school_year);
        let rows: Vec<(u64, String, Vec<Run>)> = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| (s.id, s.display_name(order), s.fluency.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let text = self.fluency_text().map(|t| t.title.clone());
        let text_id = self.fluency_text().map(|t| t.id);
        // Élèves qui ont lu un autre texte ce trimestre.
        let others = rows
            .iter()
            .filter(|(_, _, runs)| {
                fluency::find(runs, period).is_some_and(|r| Some(r.text_id) != text_id)
            })
            .count();
        let mut start = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Passations")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(
                    "Une passation par trimestre : l'élève lit le texte pendant une minute, \
                     vous touchez les mots mal lus. Les scores paraissent dans « Réunion parents ».",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.label(
                RichText::new(format!(
                    "Repères du programme : {} mots/min en fin de CM2, {} en fin de 6e. Les scores \
                     en couleur sont {}.",
                    fluency::END_OF_CM2,
                    fluency::END_OF_SIXTH,
                    if year == Some(6) {
                        "sous le repère de fin de CM2"
                    } else {
                        "sous l'objectif de fin de 6e"
                    }
                ))
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let selected = PERIODS.iter().position(|p| *p == period).unwrap_or(0);
                if let Some(i) = widgets::segmented(ui, &PERIODS, selected) {
                    self.fluency.period = Some(PERIODS[i]);
                }
                ui.add_space(8.0);
                match &text {
                    Some(title) => {
                        ui.label(
                            RichText::new(format!("Texte lu : « {title} »"))
                                .color(theme::text(dark)),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new("Ajoutez d'abord un texte ci-dessus.")
                                .color(theme::warn_text(dark)),
                        );
                    }
                }
            });
            if others > 0 && text.is_some() {
                ui.label(
                    RichText::new(format!(
                        "{others} élève{} déjà lu un autre texte au {period} : pour comparer les \
                         élèves entre eux, faites lire le même texte à toute la classe.",
                        if others > 1 { "s ont" } else { " a" }
                    ))
                    .color(theme::warn_text(dark)),
                );
            }
            ui.add_space(8.0);
            if rows.is_empty() {
                ui.label(
                    RichText::new("Ajoutez des élèves à la classe.").color(theme::muted(dark)),
                );
                return;
            }
            egui::Grid::new("fluency_students")
                .striped(true)
                .num_columns(5)
                .spacing([22.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Élève").family(theme::bold()));
                    for p in PERIODS {
                        let head = RichText::new(crate::meeting::short_period(p)).family(theme::bold());
                        ui.label(if p == period {
                            head.color(theme::accent_text(dark))
                        } else {
                            head
                        })
                        .on_hover_text(format!("{p} : mots correctement lus par minute"));
                    }
                    ui.label("");
                    ui.end_row();
                    for (id, name, runs) in &rows {
                        ui.label(RichText::new(name).color(theme::text(dark)));
                        for p in PERIODS {
                            score_cell(ui, fluency::find(runs, p), year, dark);
                        }
                        // L'élève qui n'a pas lu a un bouton ; refaire lire reste
                        // possible, en simple lien (pas de mur de boutons verts
                        // en début de trimestre).
                        let done = fluency::find(runs, period).is_some();
                        let clicked = ui
                            .add_enabled_ui(text.is_some(), |ui| {
                                if done {
                                    Self::quiet_button(ui, "Refaire lire")
                                } else {
                                    ui.button("Faire lire").clicked()
                                }
                            })
                            .inner;
                        if clicked {
                            start = Some(*id);
                        }
                        ui.end_row();
                    }
                    ui.label(
                        RichText::new("Médiane de la classe")
                            .family(theme::bold())
                            .color(theme::muted(dark)),
                    );
                    for p in PERIODS {
                        let values = rows
                            .iter()
                            .filter_map(|(_, _, runs)| fluency::find(runs, p).map(Run::wcpm))
                            .collect::<Vec<_>>();
                        let n = values.len();
                        match fluency::median(values) {
                            Some(m) => ui
                                .label(RichText::new(m.to_string()).color(theme::muted(dark)))
                                .on_hover_text(format!(
                                    "Médiane de {n} élève{} : la moitié lit plus vite, l'autre moins.",
                                    if n > 1 { "s" } else { "" }
                                )),
                            None => ui.label(RichText::new("—").color(theme::muted(dark))),
                        };
                    }
                    ui.label("");
                    ui.end_row();
                });
        });
        if let Some(id) = start {
            self.start_passation(id);
        }
    }

    fn start_passation(&mut self, student: u64) {
        let period = self.fluency_period();
        if let Some(text) = self.fluency_text().cloned() {
            self.fluency.passation = Some(Passation::new(student, period, text));
        }
    }
}

/// Score d'un trimestre dans le tableau, détail au survol.
fn score_cell(ui: &mut egui::Ui, run: Option<&Run>, year: Option<u8>, dark: bool) {
    match run {
        Some(run) => {
            let status = fluency::Benchmark::of(run.wcpm(), year);
            ui.label(
                RichText::new(run.wcpm().to_string())
                    .family(theme::bold())
                    .color(if status.is_alert() {
                        theme::warn_text(dark)
                    } else {
                        theme::text(dark)
                    }),
            )
            .on_hover_text(format!("{}\n{}", run_details(run), status.sentence()));
        }
        None => {
            ui.label(RichText::new("—").color(theme::muted(dark)));
        }
    }
}

/// « 112 mots lus, 5 erreurs en 60 s (précision 96 %) — « Le phare », le 05/10/2026 ».
pub(crate) fn run_details(run: &Run) -> String {
    let mut text = format!(
        "{} mots lus, {} erreur{} en {} s (précision {} %)\n« {} », le {}",
        run.words_read,
        run.errors,
        if run.errors > 1 { "s" } else { "" },
        run.seconds,
        run.accuracy(),
        run.text_title,
        crate::library::display_date(&run.date)
    );
    if !run.misread.is_empty() {
        text.push_str(&format!("\nMots mal lus : {}", run.misread.join(", ")));
    }
    text
}
