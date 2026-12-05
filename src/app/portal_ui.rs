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
                let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
                self.toast("Cartes enregistrées : imprimez-les depuis le navigateur.");
            }
            Err(error) => self.toast(format!("Enregistrement impossible : {error}")),
        }
    }

    /// Bandeau du portail en tête de la page QCM.
    pub(crate) fn portal_card(&mut self, ui: &mut egui::Ui) {
        let address = self.portal_address();
        let (open_quizzes, class_quizzes) = self
            .current()
            .map(|c| {
                (
                    c.quizzes.iter().filter(|q| q.portal).count(),
                    c.quizzes.len(),
                )
            })
            .unwrap_or_default();
        Self::card(ui, |ui| {
            let text_width = (ui.available_width() - 150.0).max(260.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(text_width);
                    ui.label(
                        RichText::new("📚 Portail QCM permanent (rallye lecture)")
                            .size(17.0)
                            .strong()
                            .color(INK),
                    );
                    ui.label(
                        RichText::new(
                            "Les QCM cochés « Disponible en permanence » restent ouverts à toutes vos classes. \
                             Chaque élève s’identifie avec son code personnel, répond une fois, et sa note \
                             arrive dans le carnet (une colonne par QCM).",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{open_quizzes} QCM sur {class_quizzes} ouverts dans cette classe."
                        ))
                        .size(12.0)
                        .color(BLUE),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if address.is_some() {
                            if ui.button("⏹ Fermer le portail").clicked() {
                                self.stop_portal();
                            }
                        } else if Self::primary(ui, "▶ Ouvrir le portail") {
                            self.start_portal();
                        }
                        if ui.button("🪪 Imprimer les codes élèves").clicked() {
                            self.export_access_cards();
                        }
                        ui.toggle_value(&mut self.portal_codes_open, "👁 Voir les codes");
                    });
                    if let Some(address) = &address {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("Adresse pour les élèves : {address}"))
                                .strong()
                                .color(GREEN),
                        );
                        ui.label(
                            RichText::new(
                                "Le portail reste ouvert tant que l’application tourne, et se rouvre \
                                 tout seul au prochain démarrage. Les élèves doivent être sur le même réseau.",
                            )
                            .size(11.0)
                            .color(MUTED),
                        );
                    }
                    if let Some(error) = &self.portal_error {
                        ui.colored_label(Color32::from_rgb(190, 67, 67), error);
                    }
                });
                if let Some(address) = &address {
                    if self.portal_qr.is_none() {
                        self.portal_qr = draw_qr(ui.ctx(), address);
                    }
                    if let Some(qr) = &self.portal_qr {
                        ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(120.0)));
                    }
                }
            });
            if self.portal_codes_open {
                ui.separator();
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
                egui::Grid::new("portal_codes")
                    .striped(true)
                    .show(ui, |ui| {
                        for (id, name, code) in &students {
                            ui.label(name);
                            ui.label(RichText::new(code).monospace().strong());
                            if ui
                                .small_button("↻ Nouveau code")
                                .on_hover_text("En cas de code perdu ou divulgué")
                                .clicked()
                            {
                                regenerate = Some(*id);
                            }
                            ui.end_row();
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
        ui.add_space(10.0);
    }

    /// Réglages et résultats du portail dans la carte d'un QCM.
    pub(crate) fn portal_quiz_controls(&mut self, ui: &mut egui::Ui, index: usize, quiz: &Quiz) {
        let students = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| (s.id, format!("{} {}", s.first, s.last)))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            let mut open = quiz.portal;
            ui.checkbox(&mut open, "📚 Disponible en permanence (rallye)");
            if open != quiz.portal {
                self.push_undo_snapshot();
                if let Some(target) = self.current_mut().and_then(|c| c.quizzes.get_mut(index)) {
                    target.portal = open;
                }
                save(&self.data);
                self.sync_portal(true);
                if open && self.portal.is_none() {
                    self.toast("QCM ouvert. Pensez à ouvrir le portail en haut de la page.");
                }
            }
            let answered = quiz
                .attempts
                .iter()
                .filter(|a| students.iter().any(|s| s.0 == a.student_id))
                .count();
            if quiz.portal || answered > 0 {
                let expanded = self.portal_detail == Some(quiz.id);
                if ui
                    .selectable_label(
                        expanded,
                        format!("👥 {answered} / {} ont répondu", students.len()),
                    )
                    .clicked()
                {
                    self.portal_detail = if expanded { None } else { Some(quiz.id) };
                }
            }
        });
        if self.portal_detail != Some(quiz.id) {
            return;
        }
        let mut reset = None;
        egui::Grid::new(format!("portal_results_{}", quiz.id))
            .striped(true)
            .show(ui, |ui| {
                for (id, name) in &students {
                    ui.label(name);
                    match quiz.attempt_of(*id) {
                        Some(attempt) => {
                            ui.label(
                                RichText::new(format!("{} / {}", attempt.score, attempt.total))
                                    .strong()
                                    .color(score_color_text(attempt.score, attempt.total)),
                            );
                            if ui
                                .small_button("↺ Autoriser un nouvel essai")
                                .on_hover_text(
                                    "Efface cette réponse et sa note. Action définitive.",
                                )
                                .clicked()
                            {
                                reset = Some(*id);
                            }
                        }
                        None => {
                            ui.label(RichText::new("—").color(MUTED));
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        if let Some(student) = reset {
            self.reset_attempt(index, student);
        }
    }
}

fn score_color_text(score: usize, total: usize) -> Color32 {
    let percent = if total > 0 {
        score as f32 / total as f32 * 100.0
    } else {
        0.0
    };
    if percent >= 75.0 {
        GREEN
    } else if percent >= 50.0 {
        Color32::from_rgb(176, 120, 20)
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
        }];
        let html = access_cards_html(&class);
        assert!(html.contains("K7M2P"));
        assert!(html.contains("O'Brien &amp; Cie"));
        assert!(html.contains("6e &lt;A&gt;"));
        assert!(!html.contains("<A>"));
    }
}
