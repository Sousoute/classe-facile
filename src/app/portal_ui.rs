use super::*;
use crate::portal::{self, PortalSnapshot};

impl ClasseFacileApp {
    /// Période donnée aux colonnes créées automatiquement par le portail.
    pub(crate) fn portal_period(&self) -> String {
        if self.selected_period != "Tous les trimestres" && !self.selected_period.is_empty() {
            return self.selected_period.clone();
        }
        self.current()
            .and_then(|c| c.periods.first().cloned())
            .unwrap_or_else(default_period)
    }

    pub(crate) fn start_portal(&mut self) {
        if self.portal.is_some() {
            return;
        }
        if ensure_portal_ids(&mut self.data) {
            save(&self.data);
        }
        let (sender, receiver) = mpsc::channel();
        match portal::start(
            self.data.portal_port,
            PortalSnapshot::from_data(&self.data),
            sender,
        ) {
            Ok(handle) => {
                self.portal = Some(handle);
                self.portal_results = Some(receiver);
                self.portal_error = None;
                self.portal_qr = None;
                self.portal_last_sync = Some(std::time::Instant::now());
                if !self.data.portal_enabled {
                    self.data.portal_enabled = true;
                    save(&self.data);
                }
            }
            Err(error) => self.portal_error = Some(error),
        }
    }

    pub(crate) fn stop_portal(&mut self) {
        // Récupère les dernières réponses avant de fermer.
        self.sync_portal(true);
        if let Some(handle) = self.portal.take() {
            handle.stop();
        }
        self.portal_results = None;
        self.portal_qr = None;
        self.data.portal_enabled = false;
        save(&self.data);
    }

    pub(crate) fn portal_address(&self) -> Option<String> {
        self.portal
            .as_ref()
            .map(|p| format!("http://{}:{}", self.lan_ip, p.port))
    }

    /// Appelé à chaque image : enregistre les réponses reçues et tient le portail
    /// à jour des QCM, élèves et codes (au plus une fois par seconde).
    pub(crate) fn sync_portal(&mut self, force: bool) {
        let Some(handle) = self.portal.as_ref() else {
            return;
        };
        let state = Arc::clone(&handle.state);
        let received = self
            .portal_results
            .as_ref()
            .map(|r| std::iter::from_fn(|| r.try_recv().ok()).collect::<Vec<_>>())
            .unwrap_or_default();
        let mut changed = false;
        if !received.is_empty() {
            let period = self.portal_period();
            for submission in received {
                let student = submission.attempt.student_id;
                if record_portal_attempt(
                    &mut self.data,
                    submission.quiz_id,
                    submission.attempt,
                    &period,
                ) {
                    changed = true;
                    let name = self
                        .data
                        .classes
                        .iter()
                        .flat_map(|c| &c.students)
                        .find(|s| s.id == student)
                        .map(|s| format!("{} {}", s.first, s.last))
                        .unwrap_or_default();
                    self.toast(format!("Rallye : réponse reçue de {name}."));
                }
            }
            save(&self.data);
        }
        if ensure_portal_ids(&mut self.data) {
            save(&self.data);
            changed = true;
        }
        let due = self
            .portal_last_sync
            .is_none_or(|at| at.elapsed() >= std::time::Duration::from_secs(1));
        if force || changed || due {
            let snapshot = PortalSnapshot::from_data(&self.data);
            if let Ok(mut state) = state.lock() {
                state.update_snapshot(snapshot);
            }
            self.portal_last_sync = Some(std::time::Instant::now());
        }
    }

    pub(crate) fn reset_attempt(&mut self, quiz_index: usize, student_id: u64) {
        let quiz_id = self
            .current()
            .and_then(|c| c.quizzes.get(quiz_index))
            .map(|q| q.id);
        if let Some(class) = self.current_mut() {
            reset_portal_attempt(class, quiz_index, student_id);
        }
        if let (Some(handle), Some(quiz_id)) = (self.portal.as_ref(), quiz_id) {
            if let Ok(mut state) = handle.state.lock() {
                state.forget_attempt(student_id, quiz_id);
            }
        }
        save(&self.data);
        self.sync_portal(true);
        self.toast("Nouvelle tentative autorisée.");
    }

    /// Fichier HTML imprimable : une carte par élève avec son code personnel.
    pub(crate) fn export_access_cards(&mut self) {
        if ensure_portal_ids(&mut self.data) {
            save(&self.data);
        }
        let Some(class) = self.current() else { return };
        let html = access_cards_html(class);
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("codes-rallye-{}.html", class.name))
            .add_filter("Page web", &["html"])
            .save_file()
        else {
            return;
        };
        match fs::write(&path, html) {
            Ok(()) => {
                crate::desktop::open_with_system(&path);
                self.toast("Cartes enregistrées : imprimez-les depuis le navigateur.");
            }
            Err(error) => self.toast(format!("Enregistrement impossible : {error}")),
        }
    }

    /// Bandeau du portail : état, adresse à projeter, QR et codes élèves.
    pub(crate) fn portal_card(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        let address = self.portal_address();
        Self::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 420.0).max(260.0));
                    if let Some(address) = &address {
                        ui.label(
                            RichText::new("Portail ouvert — les élèves peuvent répondre")
                                .size(15.0)
                                .family(theme::bold())
                                .color(theme::accent_text(dark)),
                        );
                        ui.label(
                            RichText::new(address.trim_start_matches("http://"))
                                .size(22.0)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        ui.label(
                            RichText::new(
                                "À taper dans le navigateur, sur le réseau du collège. Le portail se \
                                 rouvre seul au prochain démarrage.",
                            )
                            .size(12.0)
                            .color(theme::muted(dark)),
                        );
                    } else {
                        ui.label(
                            RichText::new("Portail fermé")
                                .size(15.0)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        ui.label(
                            RichText::new(
                                "Ouvrez-le pour que les élèves répondent aux livres ouverts, quand ils \
                                 veulent, avec leur code personnel. Chaque note arrive dans le carnet.",
                            )
                            .size(12.0)
                            .color(theme::muted(dark)),
                        );
                    }
                    if let Some(error) = &self.portal_error {
                        ui.colored_label(Color32::from_rgb(190, 67, 67), error);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if address.is_some() {
                        if ui.button("Fermer le portail").clicked() {
                            self.stop_portal();
                        }
                        if ui
                            .add(egui::Button::new("QR code au tableau").selected(self.portal_qr_open))
                            .clicked()
                        {
                            self.portal_qr_open = !self.portal_qr_open;
                        }
                    } else if Self::accent_button(ui, "Ouvrir le portail") {
                        self.start_portal();
                    }
                    if ui
                        .button("Imprimer les cartes")
                        .on_hover_text("Une carte par élève avec son code personnel")
                        .clicked()
                    {
                        self.export_access_cards();
                    }
                });
            });
            if let (Some(address), true) = (&address, self.portal_qr_open) {
                if self.portal_qr.is_none() {
                    self.portal_qr = draw_qr(ui.ctx(), address);
                }
                if let Some(qr) = &self.portal_qr {
                    ui.add_space(8.0);
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(240.0)));
                    });
                }
            }
            if self.portal_codes_open {
                ui.add_space(6.0);
                ui.separator();
                ui.label(
                    RichText::new("Codes personnels")
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                let students = self
                    .current()
                    .map(|c| {
                        c.students
                            .iter()
                            .map(|s| {
                                (
                                    s.id,
                                    format!("{} {}", s.first, s.last),
                                    s.access_code.clone(),
                                )
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let mut regenerate = None;
                let columns = ((ui.available_width() / 350.0).floor() as usize).max(1);
                egui::Grid::new("portal_codes")
                    .striped(true)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        for (n, (id, name, code)) in students.iter().enumerate() {
                            ui.label(name);
                            ui.label(RichText::new(code).monospace().size(15.0));
                            if ui
                                .small_button("Nouveau code")
                                .on_hover_text("En cas de code perdu ou divulgué")
                                .clicked()
                            {
                                regenerate = Some(*id);
                            }
                            if (n + 1) % columns == 0 {
                                ui.end_row();
                            }
                        }
                    });
                if let Some(id) = regenerate {
                    self.push_undo_snapshot();
                    if let Some(student) = self
                        .current_mut()
                        .and_then(|c| c.students.iter_mut().find(|s| s.id == id))
                    {
                        student.access_code = generate_access_code();
                    }
                    save(&self.data);
                    self.sync_portal(true);
                }
            }
        });
        ui.add_space(14.0);
    }

    /// Réponses élève par élève pour un livre, avec la remise à zéro d’une tentative.
    pub(crate) fn portal_results(&mut self, ui: &mut egui::Ui, index: usize, quiz: &Quiz) {
        let students = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| (s.id, format!("{} {}", s.first, s.last)))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut reset = None;
        let columns = ((ui.available_width() / 400.0).floor() as usize).max(1);
        egui::Grid::new(format!("portal_results_{}", quiz.id))
            .striped(true)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                for (n, (id, name)) in students.iter().enumerate() {
                    ui.label(name);
                    match quiz.attempt_of(*id) {
                        Some(attempt) => {
                            ui.label(
                                RichText::new(format!("{} / {}", attempt.score, attempt.total))
                                    .family(theme::bold())
                                    .color(score_color_text(attempt.score, attempt.total)),
                            );
                            if ui
                                .small_button("Nouvel essai")
                                .on_hover_text(
                                    "Efface cette réponse et sa note pour que l’élève recommence. Action définitive.",
                                )
                                .clicked()
                            {
                                reset = Some(*id);
                            }
                        }
                        None => {
                            ui.label(RichText::new("—").color(theme::muted(ui.visuals().dark_mode)));
                            ui.label("");
                        }
                    }
                    if (n + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(student) = reset {
            self.reset_attempt(index, student);
        }
    }
}

pub(crate) fn score_color_text(score: usize, total: usize) -> Color32 {
    let percent = if total > 0 {
        score as f32 / total as f32 * 100.0
    } else {
        0.0
    };
    if percent >= 75.0 {
        GREEN
    } else if percent >= 50.0 {
        theme::AMBER
    } else {
        Color32::from_rgb(190, 67, 67)
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn access_cards_html(class: &Classroom) -> String {
    let mut students = class.students.iter().collect::<Vec<_>>();
    students.sort_by_key(|s| (s.last.to_lowercase(), s.first.to_lowercase()));
    let cards = students
        .iter()
        .map(|s| {
            format!(
                "<div class=\"card\"><div class=\"cls\">{class}</div><div class=\"name\">{first} {last}</div>\
                 <div class=\"lbl\">Mon code personnel</div><div class=\"code\">{code}</div>\
                 <div class=\"url\">Adresse : affichée par ton professeur</div></div>",
                class = escape_html(&class.name),
                first = escape_html(&s.first),
                last = escape_html(&s.last),
                code = escape_html(&s.access_code),
            )
        })
        .collect::<String>();
    format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>Codes rallye — {title}</title>\
         <style>body{{font-family:system-ui,sans-serif;margin:12mm}}h1{{font-size:16px}}\
         .grid{{display:grid;grid-template-columns:repeat(3,1fr);gap:6mm}}\
         .card{{border:1px dashed #888;border-radius:4mm;padding:5mm;break-inside:avoid}}\
         .cls{{font-size:11px;color:#555}}.name{{font-size:16px;font-weight:700;margin:2mm 0}}\
         .lbl{{font-size:11px;color:#555}}.code{{font-family:monospace;font-size:26px;font-weight:700;letter-spacing:3px}}\
         .url{{font-size:10px;color:#555;margin-top:2mm}}@media print{{h1{{display:none}}}}</style></head>\
         <body><h1>Rallye lecture — {title} : découpez les cartes et donnez-les aux élèves.</h1>\
         <div class=\"grid\">{cards}</div></body></html>",
        title = escape_html(&class.name),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_cards_list_every_student_with_escaped_names() {
        let mut class = Classroom::new("6e <A>".into());
        class.students = vec![Student {
            id: 1,
            first: "Zoé".into(),
            last: "O'Brien & Cie".into(),
            photo: None,
            access_code: "K7M2P".into(),
            spoken: String::new(),
            ..Default::default()
        }];
        let html = access_cards_html(&class);
        assert!(html.contains("K7M2P"));
        assert!(html.contains("O'Brien &amp; Cie"));
        assert!(html.contains("6e &lt;A&gt;"));
        assert!(!html.contains("<A>"));
    }
}
