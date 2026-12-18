//! Fluence de lecture sur la fiche : un score par trimestre, face à la
//! médiane de la classe.
use super::*;
use crate::fluency::{Benchmark, END_OF_SIXTH, Run};

/// Mots mal lus montrés aux parents : quelques exemples suffisent.
const MISREAD_SHOWN: usize = 15;

impl ClasseFacileApp {
    /// À côté de l'araignée : les scores de fluence de l'élève. Rien si la
    /// classe n'a jamais passé l'épreuve.
    pub(super) fn meeting_fluency(&self, ui: &mut egui::Ui, student_id: u64) {
        let Some(class) = self.current() else {
            return;
        };
        if class.students.iter().all(|s| s.fluency.is_empty()) {
            return;
        }
        let Some(student) = class.students.iter().find(|s| s.id == student_id) else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let medians: Vec<Option<u32>> = PERIODS
            .iter()
            .map(|p| {
                crate::fluency::median(
                    class
                        .students
                        .iter()
                        .filter_map(|s| crate::fluency::find(&s.fluency, p))
                        .map(Run::wcpm)
                        .collect(),
                )
            })
            .collect();
        // Même échelle pour tous les élèves de la classe.
        let scale = class
            .students
            .iter()
            .flat_map(|s| s.fluency.iter().map(Run::wcpm))
            .max()
            .unwrap_or(0)
            .max(END_OF_SIXTH + 20) as f32;
        let goal = theme::warn_text(dark);
        let benchmark = |run: &Run| Benchmark::of(run.wcpm(), class.school_year());
        let runs: Vec<(usize, &Run)> = PERIODS
            .iter()
            .enumerate()
            .filter_map(|(i, p)| crate::fluency::find(&student.fluency, p).map(|r| (i, r)))
            .collect();

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Fluence de lecture")
                .size(15.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new("Mots correctement lus en une minute")
                .size(12.0)
                .color(muted),
        );
        let Some(&(last_i, last)) = runs.last() else {
            ui.label(RichText::new("Pas encore de passation pour cet élève.").color(muted));
            return;
        };
        // Des lignes de texte et des barres : pas de hauteur minimale de ligne.
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(4.0);
            for &(i, run) in &runs {
                let mut tip = super::super::fluency::run_details(run);
                if let Some(m) = medians[i] {
                    tip.push_str(&format!("\nMédiane de la classe : {m} mots/min"));
                }
                ui.horizontal(|ui| {
                    let label = ui.label(
                        RichText::new(short_period(PERIODS[i]))
                            .family(theme::bold())
                            .color(SERIES[i]),
                    );
                    // Les barres partent toutes du même point.
                    ui.add_space((22.0 - label.rect.width()).max(0.0));
                    let width = (ui.available_width() - 150.0).clamp(60.0, 280.0);
                    let (rect, bar) =
                        ui.allocate_exact_size(Vec2::new(width, 12.0), egui::Sense::hover());
                    let x = |v: u32| rect.left() + rect.width() * (v as f32 / scale).min(1.0);
                    let painter = ui.painter();
                    painter.rect_filled(rect, 6.0, theme::track(dark));
                    painter.rect_filled(
                        egui::Rect::from_min_max(rect.min, Pos2::new(x(run.wcpm()), rect.bottom())),
                        6.0,
                        SERIES[i],
                    );
                    if let Some(m) = medians[i] {
                        painter.line_segment(
                            [
                                Pos2::new(x(m), rect.top() - 3.0),
                                Pos2::new(x(m), rect.bottom() + 3.0),
                            ],
                            Stroke::new(2.0, CLASS),
                        );
                    }
                    painter.extend(egui::Shape::dashed_line(
                        &[
                            Pos2::new(x(END_OF_SIXTH), rect.top() - 4.0),
                            Pos2::new(x(END_OF_SIXTH), rect.bottom() + 4.0),
                        ],
                        Stroke::new(1.5, goal),
                        3.0,
                        2.0,
                    ));
                    bar.on_hover_text(&tip);
                    ui.label(
                        RichText::new(format!("{} mots/min", run.wcpm()))
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    )
                    .on_hover_text(&tip);
                    ui.label(RichText::new(format!("{} %", run.accuracy())).color(muted))
                        .on_hover_text("Précision : part des mots lus sans erreur");
                });
            }
            if let Some(&(first_i, first)) = runs.first().filter(|_| runs.len() > 1) {
                let delta = i64::from(last.wcpm()) - i64::from(first.wcpm());
                let since = short_period(PERIODS[first_i]);
                let (text, color) = match delta {
                    d if d > 0 => (format!("↑ +{d} mots/min depuis le {since}"), GREEN),
                    d if d < 0 => (
                        format!("↓ −{} mots/min depuis le {since}", -d),
                        theme::warn_text(dark),
                    ),
                    _ => (format!("= stable depuis le {since}"), muted),
                };
                ui.label(RichText::new(text).family(theme::bold()).color(color));
            }
            ui.horizontal(|ui| {
                if medians.iter().any(Option::is_some) {
                    legend_tick(ui, CLASS, false);
                    ui.label(RichText::new("médiane de la classe").size(12.0).color(CLASS));
                    ui.add_space(10.0);
                }
                legend_tick(ui, goal, true);
                ui.label(
                    RichText::new(format!("objectif de fin de 6e : {END_OF_SIXTH}"))
                        .size(12.0)
                        .color(goal),
                )
                .on_hover_text(
                    "Programme de français du cycle 3 : lire correctement en ciblant 110 mots \
                     par minute en moyenne en fin de CM1, 120 en fin de CM2, 130 en fin de 6e.",
                );
            });
            let status = benchmark(last);
            ui.label(
                RichText::new(format!(
                    "{} : {}",
                    short_period(PERIODS[last_i]),
                    status.sentence()
                ))
                .color(match status {
                    Benchmark::Reached => GREEN,
                    s if s.is_alert() => theme::warn_text(dark),
                    _ => theme::text(dark),
                }),
            );
            let texts: std::collections::BTreeSet<_> =
                runs.iter().map(|(_, r)| &r.text_title).collect();
            if texts.len() > 1 {
                ui.label(
                    RichText::new(
                        "Textes différents d'un trimestre à l'autre : un écart peut tenir au texte.",
                    )
                    .size(12.0)
                    .color(muted),
                );
            }
            if !last.misread.is_empty() {
                let mut words = last.misread[..last.misread.len().min(MISREAD_SHOWN)].join(", ");
                if last.misread.len() > MISREAD_SHOWN {
                    words.push_str(", …");
                }
                ui.label(
                    RichText::new(format!(
                        "Mots mal lus ({}) : {words}",
                        short_period(PERIODS[last_i])
                    ))
                    .size(12.0)
                    .color(muted),
                );
            }
        });
    }
}

/// Le trait d'une légende, comme sur les barres (la police n'a pas « │ »).
fn legend_tick(ui: &mut egui::Ui, color: Color32, dashed: bool) {
    let (tick, _) = ui.allocate_exact_size(Vec2::new(6.0, 14.0), egui::Sense::hover());
    let points = [tick.center_top(), tick.center_bottom()];
    if dashed {
        ui.painter().extend(egui::Shape::dashed_line(
            &points,
            Stroke::new(1.5, color),
            3.0,
            2.0,
        ));
    } else {
        ui.painter().line_segment(points, Stroke::new(2.0, color));
    }
}
