use super::*;

impl ClasseFacileApp {
    pub(crate) fn wheel_page(&mut self, ui: &mut egui::Ui) {
        let class = self.current().cloned();
        let Some(class) = class else {
            Self::heading(
                ui,
                "Roulette des élèves",
                "Créez une classe pour tirer un élève au sort.",
            );
            return;
        };
        let students = class
            .students
            .iter()
            .filter(|student| !class.wheel_excluded_ids.contains(&student.id))
            .map(|student| {
                (
                    student.id,
                    format!("{} {}", student.first, student.last),
                    student.photo.clone(),
                )
            })
            .collect::<Vec<_>>();
        let winner = self
            .wheel_winner_id
            .and_then(|id| class.students.iter().find(|student| student.id == id));
        Self::heading(
            ui,
            "Roulette des élèves",
            &format!(
                "{} élève(s) dans la sélection • {}",
                students.len(),
                class.name
            ),
        );
        ui.label("Lancez la roulette pour choisir un élève au hasard. Le gagnant est retiré du prochain tirage, jusqu’à la réinitialisation.");
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !students.is_empty() && self.wheel_spin.is_none(),
                    egui::Button::new("🎡 Lancer la roulette")
                        .fill(ACCENT)
                        .corner_radius(10),
                )
                .clicked()
            {
                let mut random = [0u8; 8];
                if getrandom::fill(&mut random).is_ok() {
                    let start = self.wheel_spin.map(|(_, _, angle, _)| angle).unwrap_or(0.0);
                    let value = u64::from_ne_bytes(random);
                    let selected_index = (value % students.len() as u64) as usize;
                    let slice = std::f32::consts::TAU / students.len() as f32;
                    let desired =
                        (-(selected_index as f32 + 0.5) * slice).rem_euclid(std::f32::consts::TAU);
                    let alignment = (desired - start.rem_euclid(std::f32::consts::TAU))
                        .rem_euclid(std::f32::consts::TAU);
                    let turns = 7.0 + (value.rotate_left(17) % 4) as f32;
                    let travel = turns * std::f32::consts::TAU + alignment;
                    self.wheel_spin = Some((
                        std::time::Instant::now(),
                        start,
                        travel,
                        students[selected_index].0,
                    ));
                    self.wheel_winner_id = None;
                }
            }
            if ui.button("↻ Réinitialiser les tirages").clicked() {
                self.push_undo_snapshot();
                if let Some(class) = self.current_mut() {
                    class.wheel_excluded_ids.clear();
                }
                self.wheel_elapsed_ids.clear();
                self.wheel_winner_id = None;
                save(&self.data);
            }
            if let Some(winner) = winner {
                ui.label(
                    RichText::new(format!("Dernier tirage : {} {}", winner.first, winner.last))
                        .family(theme::bold())
                        .color(GREEN),
                );
            }
        });
        let mut angle = self
            .wheel_spin
            .map(|(_, start, travel, _)| start + travel)
            .unwrap_or(0.0);
        let mut finished = None;
        if let Some((started, start, travel, selected_id)) = self.wheel_spin {
            let progress = (started.elapsed().as_secs_f32() / 4.2).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - progress).powi(4);
            angle = start + travel * eased;
            if progress >= 1.0 {
                finished = Some((selected_id, selected_id));
                self.wheel_spin = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
        let choices = students
            .iter()
            .map(|(id, label, path)| wheel::WheelChoice {
                id: *id,
                label: label.clone(),
                photo: path
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path)),
            })
            .collect::<Vec<_>>();
        ui.vertical_centered(|ui| {
            wheel::draw(ui, &choices, angle, self.wheel_winner_id);
            if students.is_empty() {
                ui.label("Tous les élèves ont été tirés. Réinitialisez pour recommencer.");
            }
        });
        if let Some((seed, id)) = finished {
            let winner_name = class
                .students
                .iter()
                .find(|student| student.id == id)
                .map(|student| format!("{} {}", student.first, student.last))
                .unwrap_or_else(|| "Élève".into());
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                class.wheel_excluded_ids.push(id);
            }
            self.wheel_winner_id = Some(id);
            self.wheel_elapsed_ids.push(seed);
            save(&self.data);
            self.toast(format!("La roulette a choisi {winner_name} !"));
        }
    }
}
