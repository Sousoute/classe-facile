use super::*;
use crate::media;

/// Enregistrement au micro en cours : (identifiant du QCM, question, enregistrement).
pub(crate) type ActiveRecording = (u64, usize, media::Recording, std::time::Instant);

fn shorten(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

impl ClasseFacileApp {
    fn with_quiz(&mut self, i: usize, change: impl FnOnce(&mut Quiz)) {
        self.push_undo_snapshot();
        if let Some(quiz) = self.current_mut().and_then(|c| c.quizzes.get_mut(i)) {
            change(quiz);
        }
        save(&self.data);
        self.sync_portal(true);
    }

    fn set_question_audio(
        &mut self,
        i: usize,
        question: usize,
        audio: Option<(String, Option<f32>)>,
    ) {
        // L'ancien fichier est conservé : « Annuler » doit pouvoir le retrouver.
        self.with_quiz(i, |quiz| {
            if let Some(q) = quiz.questions.get_mut(question) {
                q.audio_seconds = audio.as_ref().map_or(0, |(_, s)| media::extra_seconds(*s));
                q.audio = audio.map(|(path, _)| path);
            }
        });
    }

    /// Couverture du livre et questions lues par l'enseignant.
    pub(crate) fn quiz_media(&mut self, ui: &mut egui::Ui, i: usize, quiz: &Quiz) {
        let dark = self.dark_theme;
        ui.horizontal(|ui| {
            let size = Vec2::new(64.0, 92.0);
            let texture = quiz
                .cover
                .as_deref()
                .and_then(|path| self.load_photo_texture(ui.ctx(), path));
            match texture {
                Some(texture) => {
                    ui.add(
                        egui::Image::new(&texture)
                            .fit_to_exact_size(size)
                            .corner_radius(4),
                    );
                }
                None => {
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    ui.painter().rect(
                        rect,
                        4.0,
                        theme::track(dark),
                        Stroke::new(1.0, theme::border(dark)),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Couverture",
                        FontId::proportional(11.0),
                        theme::muted(dark),
                    );
                }
            }
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Couverture")
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(
                    RichText::new("Montrée aux élèves dans leur liste et avant de commencer.")
                        .size(12.5)
                        .color(theme::muted(dark)),
                );
                ui.horizontal(|ui| {
                    let label = if quiz.cover.is_some() {
                        "Changer…"
                    } else {
                        "Choisir une image…"
                    };
                    if ui.button(label).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Images", &media::IMAGE_EXTENSIONS)
                            .pick_file()
                    {
                        match media::store_cover(&path) {
                            Ok(stored) => {
                                self.with_quiz(i, |q| q.cover = Some(stored));
                                self.toast("Couverture ajoutée.");
                            }
                            Err(error) => self.toast(format!("Couverture refusée : {error}.")),
                        }
                    }
                    if quiz.cover.is_some() && ui.button("Retirer").clicked() {
                        self.with_quiz(i, |q| q.cover = None);
                    }
                });
            });
        });
        ui.add_space(8.0);

        let with_audio = quiz.questions.iter().filter(|q| q.audio.is_some()).count();
        egui::CollapsingHeader::new(
            RichText::new(format!(
                "Questions lues à voix haute ({with_audio} sur {})",
                quiz.questions.len()
            ))
            .family(theme::bold())
            .color(theme::text(dark)),
        )
        .id_salt(("quiz_audio", quiz.id, i))
        .show(ui, |ui| {
            ui.label(
                RichText::new(
                    "Enregistrez-vous au micro, ou importez un fichier (MP3, M4A, WAV…) enregistré sur votre téléphone. \
                     Sur le portail, l’enregistrement démarre avec la question et la durée d’écoute s’ajoute au temps accordé. \
                     Prévoyez des écouteurs.",
                )
                .size(12.5)
                .color(theme::muted(dark)),
            );
            ui.add_space(4.0);
            let recording_here = self
                .recording
                .as_ref()
                .filter(|(quiz_id, ..)| *quiz_id == quiz.id)
                .map(|(_, question, _, started)| (*question, started.elapsed().as_secs()));
            let busy = self.recording.is_some();
            for (n, question) in quiz.questions.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}.", n + 1))
                            .family(theme::bold())
                            .color(theme::muted(dark)),
                    );
                    ui.label(shorten(&question.prompt, 70))
                        .on_hover_text(&question.prompt);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((_, elapsed)) = recording_here.filter(|(q, _)| *q == n) {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!("Arrêter · {elapsed} s"))
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(190, 50, 40)),
                                )
                                .clicked()
                                && let Some((_, _, recording, _)) = self.recording.take()
                            {
                                match recording.stop() {
                                    Ok(audio) => self.set_question_audio(i, n, Some(audio)),
                                    Err(error) => self.toast(format!("Enregistrement : {error}.")),
                                }
                            }
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                            return;
                        }
                        if let Some(path) = &question.audio {
                            if ui.add_enabled(!busy, egui::Button::new("Supprimer")).clicked() {
                                self.set_question_audio(i, n, None);
                            }
                            if ui.button("Écouter").clicked() {
                                media::play(path);
                            }
                            let duration = if question.audio_seconds > 0 {
                                format!("{} s", question.audio_seconds)
                            } else {
                                "durée inconnue".to_owned()
                            };
                            ui.label(
                                RichText::new(duration)
                                    .size(12.5)
                                    .color(theme::accent_text(dark)),
                            )
                            .on_hover_text(if question.audio_seconds > 0 {
                                "Ajoutée au temps de la question sur le portail."
                            } else {
                                "Durée illisible : elle ne sera pas ajoutée au temps de la question."
                            });
                        } else {
                            if ui.add_enabled(!busy, egui::Button::new("Importer…")).clicked()
                                && let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Enregistrements", &media::AUDIO_EXTENSIONS)
                                    .pick_file()
                            {
                                match media::store_audio(&path) {
                                    Ok(audio) => self.set_question_audio(i, n, Some(audio)),
                                    Err(error) => self.toast(format!("Fichier refusé : {error}.")),
                                }
                            }
                            let mut record = ui.add_enabled(
                                !busy && media::CAN_RECORD,
                                egui::Button::new("Enregistrer"),
                            );
                            if !media::CAN_RECORD {
                                record = record.on_disabled_hover_text(
                                    "Enregistrez-vous avec l’application de votre ordinateur (Magnétophone sous Windows, Dictaphone sur Mac), puis « Importer… ».",
                                );
                            }
                            if record.clicked() {
                                match media::start_recording() {
                                    Ok(recording) => {
                                        self.recording =
                                            Some((quiz.id, n, recording, std::time::Instant::now()));
                                    }
                                    Err(error) => self.toast(format!("Micro : {error}.")),
                                }
                            }
                        }
                    });
                });
            }
        });
    }
}
