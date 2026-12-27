//! La cérémonie, en plein écran : la troisième place, la deuxième, puis la
//! première, chacune après un roulement de tambour ; musique et feux
//! d'artifice pour finir.

use super::stage::{self, Scene, Seen};
use super::*;
use crate::fanfare::{self, LONG_ROLL, SHORT_ROLL};
use std::time::{Duration, Instant};

/// Combien de temps « Quitter » reste affiché après un mouvement de souris.
const SHOWN: f32 = 2.5;

pub(super) struct Show {
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) winners: Vec<Winner>,
    pub(super) faces: Vec<Option<egui::TextureHandle>>,
    /// Places à dévoiler, de la dernière à la première.
    order: Vec<u8>,
    /// Places dévoilées, dans l'ordre, et quand.
    revealed: Vec<Instant>,
    /// Roulement en cours pour la place suivante.
    roll: Option<Instant>,
    /// Fusées lancées à la souris : instant et endroit.
    fired: Vec<(Instant, Pos2)>,
    started: Instant,
}

impl Show {
    pub(super) fn new(
        title: String,
        subtitle: String,
        winners: Vec<Winner>,
        faces: Vec<Option<egui::TextureHandle>>,
    ) -> Self {
        let order = [3, 2, 1]
            .into_iter()
            .filter(|rank| winners.iter().any(|w| w.rank == *rank))
            .collect();
        Self {
            title,
            subtitle,
            winners,
            faces,
            order,
            revealed: Vec::new(),
            roll: None,
            fired: Vec::new(),
            started: Instant::now(),
        }
    }

    /// Place en train d'être annoncée, ou prochaine à l'être.
    fn next(&self) -> Option<u8> {
        self.order.get(self.revealed.len()).copied()
    }

    fn seen(&self, rank: u8) -> Seen {
        self.order
            .iter()
            .position(|r| *r == rank)
            .and_then(|i| self.revealed.get(i))
            .map_or(Seen::Empty, |at| Seen::Shown(at.elapsed().as_secs_f32()))
    }

    /// Le premier est connu depuis tant de secondes.
    pub(super) fn finale(&self) -> Option<f32> {
        (self.next().is_none())
            .then(|| self.revealed.last())
            .flatten()
            .map(|at| at.elapsed().as_secs_f32())
    }
}

fn roll_seconds(rank: u8) -> f32 {
    if rank == 1 { LONG_ROLL } else { SHORT_ROLL }
}

impl ClasseFacileApp {
    pub(crate) fn ceremony(&mut self, ui: &mut egui::Ui) {
        use egui::Key;
        let ctx = ui.ctx().clone();
        let (leave, next) = ctx.input(|i| {
            let next = [Key::Space, Key::Enter, Key::ArrowRight, Key::PageDown];
            (
                i.key_pressed(Key::Escape),
                next.iter().any(|k| i.key_pressed(*k)),
            )
        });
        if leave {
            self.leave_ceremony(&ctx);
            return;
        }
        *ui.visuals_mut() = egui::Visuals::dark();
        let rect = ctx.content_rect();
        let click = ui.interact(rect, ui.id().with("scene"), egui::Sense::click());
        let settings = self.data.podium.clone();
        let figures = settings.figures(self.podium.progress);
        let Some(show) = &mut self.podium.show else {
            return;
        };

        // Le roulement s'achève : la place est dévoilée.
        if let (Some(since), Some(rank)) = (show.roll, show.next())
            && since.elapsed().as_secs_f32() >= roll_seconds(rank)
        {
            show.revealed.push(Instant::now());
            show.roll = None;
        }
        if next || click.clicked() {
            match show.next() {
                Some(rank) if show.roll.is_none() => {
                    show.roll = Some(Instant::now());
                    if settings.music_on
                        && let Some(samples) = fanfare::ready_roll(rank == 1)
                    {
                        self.music.play_effect(samples, settings.volume);
                    }
                }
                Some(_) => {}
                // Tout est dévoilé : chaque clic lance une fusée.
                None => {
                    let at = click.interact_pointer_pos().unwrap_or(Pos2::new(
                        rect.left() + rect.width() * crate::podium::chance(show.fired.len() as u32),
                        rect.top() + rect.height() * 0.25,
                    ));
                    show.fired.push((Instant::now(), at));
                }
            }
        }

        let painter = ui.painter().clone();
        stage::backdrop(&painter, rect, 0.0);
        let moving = theme::motion(1.0) > 0.0;
        let clock = show.started.elapsed().as_secs_f32();
        if moving {
            if let Some(t) = show.finale() {
                fireworks::show(&painter, rect, t);
            } else if let Some(at) = show.revealed.last() {
                // Une fusée de chaque côté pour la troisième et la deuxième.
                let age = at.elapsed().as_secs_f32();
                for (k, x) in [0.14, 0.86].into_iter().enumerate() {
                    let target = rect.min + Vec2::new(rect.width() * x, rect.height() * 0.27);
                    let seed = show.revealed.len() as u32 * 13 + k as u32;
                    let age = age - 0.25 * k as f32;
                    fireworks::burst(&painter, target, rect.height() * 0.2, age, seed);
                }
            }
            for (k, (at, target)) in show.fired.iter().enumerate() {
                let age = at.elapsed().as_secs_f32();
                let radius = rect.height() * 0.22;
                let seed = 5000 + k as u32 * 7;
                fireworks::rocket(&painter, rect.bottom(), *target, radius, age, seed);
            }
            show.fired
                .retain(|(at, _)| at.elapsed().as_secs_f32() < 4.0);
        }
        match (show.roll, show.next()) {
            (Some(since), Some(rank)) => {
                let t = since.elapsed().as_secs_f32();
                let left = roll_seconds(rank) - t;
                let lock = if moving {
                    theme::ease_out(1.0 - left / 0.6)
                } else {
                    1.0
                };
                let t = if left < 0.6 {
                    roll_seconds(rank) - 0.6
                } else {
                    t
                };
                stage::beams(&painter, rect, &show.winners, rank, lock, t, 1.0);
            }
            _ => {
                if let Some(rank) = show.revealed.len().checked_sub(1) {
                    let rank = show.order[rank];
                    // Ils s'éteignent pour laisser la nuit aux feux d'artifice.
                    let strength = match show.finale() {
                        Some(t) if moving => 1.0 - ((t - 1.0) / 1.5).clamp(0.0, 1.0),
                        _ => 1.0,
                    };
                    stage::beams(&painter, rect, &show.winners, rank, 1.0, 0.0, strength);
                }
            }
        }
        let scene = Scene {
            title: &show.title,
            subtitle: &show.subtitle,
            winners: &show.winners,
            faces: &show.faces,
            figures,
        };
        stage::paint(&painter, rect, &scene, |rank| show.seen(rank));

        let waiting = show.revealed.is_empty() && show.roll.is_none();
        let animated = moving
            && (show.roll.is_some()
                || show.finale().is_some()
                || !show.fired.is_empty()
                || show
                    .revealed
                    .last()
                    .is_some_and(|at| at.elapsed().as_secs_f32() < 3.5));
        // Sans animation : assez souvent pour voir finir le roulement.
        if animated {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        let still = ctx.input(|i| i.pointer.time_since_last_movement());
        let awake = still < SHOWN || clock < SHOWN;
        if waiting {
            let at = Pos2::new(rect.center().x, rect.bottom() - 0.022 * rect.height());
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                "Clic ou barre d’espace pour dévoiler chaque place",
                FontId::proportional((rect.height() * 0.022).max(13.0)),
                Color32::from_white_alpha(170),
            );
        }
        if awake {
            let done = show.finale().is_some();
            let bar = egui::Rect::from_min_max(
                rect.left_top() + Vec2::new(28.0, 16.0),
                Pos2::new(rect.right() - 28.0, rect.top() + 56.0),
            );
            let mut corner = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(bar)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            corner.spacing_mut().item_spacing.x = 28.0;
            let ink = Color32::from_white_alpha(210);
            if widgets::text_button(&mut corner, "Quitter (Échap)", 15.0, ink, 0.0).clicked() {
                self.leave_ceremony(&ctx);
            } else if done
                && widgets::text_button(&mut corner, "Recommencer", 15.0, ink, 0.0).clicked()
            {
                self.music.stop();
                self.music.stop_effect();
                if let Some(show) = &mut self.podium.show {
                    show.revealed.clear();
                    show.fired.clear();
                }
            }
        } else {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
    }

    pub(super) fn leave_ceremony(&mut self, ctx: &egui::Context) {
        self.podium.show = None;
        self.music.stop();
        self.music.stop_effect();
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        // Le podium est connu : la page peut montrer les noms.
        self.podium.names = true;
    }
}
