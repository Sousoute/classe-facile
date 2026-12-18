//! Passation : chronomètre d'une minute, mots mal lus, dernier mot lu, score.

use super::*;
use crate::fluency::SECONDS;
use std::time::Duration;

const ERROR: Color32 = Color32::from_rgb(214, 76, 72);
/// Au-delà, une lecture à voix haute est invraisemblable : erreur de saisie.
const IMPLAUSIBLE: u32 = 250;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Ready,
    Running,
    Stopped,
}

impl Passation {
    fn phase(&self) -> Phase {
        match (self.started, self.stopped) {
            (_, Some(_)) => Phase::Stopped,
            (Some(_), None) => Phase::Running,
            (None, None) => Phase::Ready,
        }
    }

    fn elapsed(&self) -> f32 {
        self.started
            .map_or(0.0, |t| t.elapsed().as_secs_f32())
            .min(SECONDS as f32)
    }

    fn toggle_error(&mut self, word: usize) {
        if !self.errors.remove(&word) {
            self.errors.insert(word);
        }
    }
}

fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl ClasseFacileApp {
    pub(super) fn fluency_reading(&mut self, ui: &mut egui::Ui) {
        let Some(mut p) = self.fluency.passation.take() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        // L'élève a pu être supprimé entre-temps (ou défait par « Annuler »).
        let Some((name, existing)) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == p.student))
            .map(|s| {
                (
                    s.display_name(order),
                    fluency::find(&s.fluency, p.period).cloned(),
                )
            })
        else {
            return;
        };
        // La minute est écoulée : le chronomètre s'arrête seul.
        if p.phase() == Phase::Running {
            if p.elapsed() >= SECONDS as f32 {
                p.stopped = Some(SECONDS);
                p.marking_last = true;
                if self.data.timer_sound {
                    self.music.chime();
                }
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        }
        let phase = p.phase();
        let words = p.text.word_count();
        let run = match (p.stopped, p.last) {
            (Some(seconds), Some(last)) => Some(Run::new(
                p.period,
                &crate::library::today(),
                &p.text,
                last,
                &p.errors,
                seconds,
            )),
            _ => None,
        };
        // « Annuler » a pu retirer le score enregistré : on peut le refaire.
        if p.saved && existing.as_ref() != run.as_ref() {
            p.saved = false;
        }
        let (mut close, mut restart, mut save_run, mut next) = (false, false, false, false);

        ui.horizontal(|ui| {
            close = ui.button("← Fluence de lecture").clicked();
            ui.add_space(8.0);
            ui.label(
                RichText::new(&name)
                    .size(22.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(format!(
                    "{} • « {} » • {words} mots",
                    p.period, p.text.title
                ))
                .color(theme::muted(dark)),
            );
        });
        ui.add_space(10.0);

        // Chronomètre, commandes, consigne et score : une hauteur fixe, pour
        // que le texte ne bouge pas sous le doigt.
        let (hint, warn) = match (phase, &run) {
            (Phase::Ready, _) => (
                "Donnez le texte imprimé à l'élève, puis démarrez. Pendant la lecture, touchez \
                 chaque mot mal lu (touchez-le de nouveau pour annuler)."
                    .to_owned(),
                false,
            ),
            (Phase::Running, _) => (
                "Touchez les mots mal lus. Le chronomètre s'arrête seul au bout d'une minute."
                    .to_owned(),
                false,
            ),
            (Phase::Stopped, None) => ("Touchez le dernier mot lu par l'élève.".to_owned(), true),
            (Phase::Stopped, Some(run)) => (
                format!(
                    "{} mots lus − {} erreur{} = {} mots correctement lus en {} s • précision {} %",
                    run.words_read,
                    run.errors,
                    if run.errors > 1 { "s" } else { "" },
                    run.correct(),
                    run.seconds,
                    run.accuracy()
                ),
                false,
            ),
        };
        let mut warnings = Vec::new();
        if let Some(run) = run.as_ref().filter(|r| r.wcpm() > IMPLAUSIBLE) {
            warnings.push(format!(
                "{} mots/min à voix haute, c'est inhabituel : vérifiez le dernier mot lu et la durée.",
                run.wcpm()
            ));
        }
        if let Some(old) = existing.as_ref().filter(|_| run.is_some() && !p.saved) {
            warnings.push(format!(
                "Remplacera le score du {} : {} mots/min.",
                p.period,
                old.wcpm()
            ));
        }
        Self::card(ui, |ui| {
            ui.set_min_height(96.0);
            let full = ui.available_width();
            ui.set_min_width(full);
            let score_width = if run.is_some() { 260.0 } else { 0.0 };
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((full - score_width).max(240.0));
                    ui.horizontal(|ui| {
                        controls(ui, &mut p, phase, dark, &mut restart);
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(hint).color(if warn {
                        theme::warn_text(dark)
                    } else {
                        theme::muted(dark)
                    }));
                    for warning in &warnings {
                        ui.label(RichText::new(warning).color(theme::warn_text(dark)));
                    }
                });
                let Some(run) = &run else {
                    return;
                };
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(run.wcpm().to_string())
                                .size(36.0)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        ui.label(RichText::new("mots/min").color(theme::muted(dark)));
                    });
                    if p.saved {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("✓ Enregistré").color(GREEN));
                            next =
                                widgets::filled_button(ui, "Élève suivant", None, 36.0).clicked();
                        });
                    } else {
                        save_run = widgets::filled_button(
                            ui,
                            &format!("Enregistrer pour le {}", p.period),
                            None,
                            36.0,
                        )
                        .clicked();
                    }
                });
            });
        });
        ui.add_space(10.0);

        if let Some(word) = text_view(ui, &p, dark) {
            match phase {
                Phase::Ready => {}
                Phase::Running => p.toggle_error(word),
                Phase::Stopped if p.marking_last => {
                    p.last = Some(word);
                    p.marking_last = false;
                    p.saved = false;
                }
                Phase::Stopped => {
                    if p.last.is_none_or(|last| word <= last) {
                        p.toggle_error(word);
                        p.saved = false;
                    }
                }
            }
        }

        if save_run && let Some(run) = run {
            self.push_undo_snapshot();
            if let Some(student) = self
                .current_mut()
                .and_then(|c| c.students.iter_mut().find(|s| s.id == p.student))
            {
                fluency::record(&mut student.fluency, run);
            }
            save(&self.data);
            p.saved = true;
            self.toast(format!("Score de {name} enregistré pour le {}.", p.period));
        }
        if restart {
            p = Passation::new(p.student, p.period, p.text.clone());
        }
        if next {
            match self.next_reader(p.student, p.period) {
                Some(id) => p = Passation::new(id, p.period, p.text.clone()),
                None => {
                    close = true;
                    self.toast(format!("Toute la classe a un score pour le {}.", p.period));
                }
            }
        }
        if !close {
            self.fluency.passation = Some(p);
        }
    }

    /// L'élève suivant dans l'ordre de la classe qui n'a pas encore de score
    /// pour ce trimestre.
    fn next_reader(&self, after: u64, period: &str) -> Option<u64> {
        let students = &self.current()?.students;
        let from = students.iter().position(|s| s.id == after)?;
        (1..students.len())
            .map(|k| &students[(from + k) % students.len()])
            .find(|s| fluency::find(&s.fluency, period).is_none())
            .map(|s| s.id)
    }
}

/// Le chronomètre et les boutons de la passation.
fn controls(ui: &mut egui::Ui, p: &mut Passation, phase: Phase, dark: bool, restart: &mut bool) {
    let words = p.text.word_count();
    let (time, color) = match phase {
        Phase::Ready => (clock(SECONDS), theme::text(dark)),
        Phase::Running => {
            let left = (SECONDS as f32 - p.elapsed()).ceil() as u32;
            let color = if left <= 10 {
                ERROR
            } else {
                theme::accent_text(dark)
            };
            (clock(left), color)
        }
        Phase::Stopped => (
            format!("lu en {}", clock(p.stopped.unwrap_or(SECONDS))),
            theme::muted(dark),
        ),
    };
    ui.label(
        RichText::new(time)
            .size(if phase == Phase::Stopped { 22.0 } else { 40.0 })
            .family(theme::bold())
            .color(color),
    );
    ui.add_space(14.0);
    match phase {
        Phase::Ready => {
            if widgets::filled_button(ui, "▶  Démarrer la minute", None, 44.0).clicked() {
                p.started = Some(Instant::now());
            }
        }
        Phase::Running => {
            if ui
                .add(
                    egui::Button::new(RichText::new("■  Arrêter : texte fini").size(15.0))
                        .min_size(Vec2::new(0.0, 44.0)),
                )
                .on_hover_text("L'élève a lu tout le texte avant la fin de la minute")
                .clicked()
            {
                // Texte lu jusqu'au bout : le dernier mot est le dernier du texte.
                p.stopped = Some((p.elapsed().ceil() as u32).clamp(1, SECONDS));
                p.last = words.checked_sub(1);
            }
        }
        Phase::Stopped => {
            ui.selectable_value(&mut p.marking_last, true, "Dernier mot lu");
            ui.selectable_value(&mut p.marking_last, false, "Mots mal lus");
            if ui
                .small_button("Fin du texte")
                .on_hover_text("L'élève a lu le texte jusqu'au bout")
                .clicked()
            {
                p.last = words.checked_sub(1);
                p.marking_last = false;
                p.saved = false;
            }
            *restart = ui
                .small_button("Recommencer")
                .on_hover_text("Efface cette passation (rien n'est enregistré)")
                .clicked();
        }
    }
}

/// Le texte, mot par mot ; renvoie le mot touché.
fn text_view(ui: &mut egui::Ui, p: &Passation, dark: bool) -> Option<usize> {
    let mut clicked = None;
    let phase = p.phase();
    let paragraphs = fluency::paragraphs(&p.text.text);
    egui::ScrollArea::vertical()
        .id_salt("fluency_text")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(theme::card_fill(dark))
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(22, 18))
                .show(ui, |ui| {
                    for paragraph in &paragraphs {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 10.0);
                            ui.spacing_mut().button_padding = Vec2::new(3.0, 1.0);
                            for token in paragraph {
                                let rich = RichText::new(&token.text).size(22.0);
                                let Some(i) = token.word else {
                                    ui.label(rich.color(theme::text(dark)));
                                    continue;
                                };
                                let after = p.last.is_some_and(|last| i > last);
                                let button = if p.last == Some(i) {
                                    egui::Button::new(rich.color(Color32::WHITE))
                                        .fill(theme::accent(dark))
                                } else if p.errors.contains(&i) && !after {
                                    egui::Button::new(rich.color(Color32::WHITE).strikethrough())
                                        .fill(ERROR)
                                } else {
                                    let color = if after {
                                        theme::muted(dark)
                                    } else {
                                        theme::text(dark)
                                    };
                                    egui::Button::new(rich.color(color)).frame_when_inactive(false)
                                };
                                let clickable = match phase {
                                    Phase::Ready => false,
                                    Phase::Running => true,
                                    Phase::Stopped => p.marking_last || !after,
                                };
                                if !clickable {
                                    // Même marge que les mots actifs (le texte ne
                                    // bouge pas), mais aucun reflet au survol.
                                    let hovered = ui.visuals().widgets.hovered;
                                    let quiet = &mut ui.visuals_mut().widgets.hovered;
                                    quiet.weak_bg_fill = Color32::TRANSPARENT;
                                    quiet.bg_stroke = Stroke::NONE;
                                    quiet.expansion = 0.0;
                                    ui.add(button);
                                    ui.visuals_mut().widgets.hovered = hovered;
                                } else if ui
                                    .add(button)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    clicked = Some(i);
                                }
                            }
                        });
                        ui.add_space(16.0);
                    }
                });
        });
    clicked
}
