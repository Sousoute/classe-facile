//! Préparation d'une épreuve : textes, questions, enregistrements de la voix
//! de l'enseignant, points évalués de la dictée, grille de l'écrit.
//! On travaille sur une copie, enregistrée d'un coup (ou à chaque
//! enregistrement au micro, pour ne pas perdre la prise).
use super::*;

enum Action {
    Save,
    Close,
    Reset,
    Record(Slot),
    Stop,
    Import(Slot),
    Clear(Slot),
    Play(String),
}

/// Couleur d'un point évalué de la dictée.
pub(super) fn skill_color(skill: Skill) -> Color32 {
    match skill {
        Skill::Lexical => Color32::from_rgb(52, 120, 198),
        Skill::NounAgreement => Color32::from_rgb(140, 82, 190),
        Skill::VerbAgreement => Color32::from_rgb(214, 120, 30),
        Skill::VerbForms => Color32::from_rgb(28, 140, 128),
        Skill::Homophones => Color32::from_rgb(200, 70, 120),
        _ => Color32::GRAY,
    }
}

/// Étiquette suivante au clic sur un mot de la dictée.
fn next_tag(tag: Option<Skill>) -> Option<Skill> {
    let order = TaskKind::Dictation.skills();
    match tag.and_then(|t| order.iter().position(|s| *s == t)) {
        None => order.first().copied(),
        Some(i) => order.get(i + 1).copied(),
    }
}

fn set_audio(task: &mut Task, slot: Slot, audio: Option<String>) {
    match slot {
        Slot::Support => task.audio = audio,
        Slot::Item(i) => {
            if let Some(item) = task.items.get_mut(i) {
                item.audio = audio;
            }
        }
        Slot::Segment(i) => {
            if let Some(segment) = task.segments.get_mut(i) {
                segment.audio = audio;
            }
        }
    }
}

/// Ligne d'enregistrement : écouter, refaire, importer un fichier.
fn audio_row(
    ui: &mut egui::Ui,
    path: Option<&String>,
    slot: Slot,
    label: &str,
    recording: Option<(Slot, u64)>,
    action: &mut Option<Action>,
) {
    let dark = ui.visuals().dark_mode;
    let path = path.cloned();
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(if path.is_some() {
            theme::text(dark)
        } else {
            theme::warn_text(dark)
        }));
        if let Some((_, elapsed)) = recording.filter(|(s, _)| *s == slot) {
            let stop = egui::Button::new(
                RichText::new(format!("Arrêter · {elapsed} s")).color(Color32::WHITE),
            )
            .fill(Color32::from_rgb(190, 50, 40));
            if ui.add(stop).clicked() {
                *action = Some(Action::Stop);
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        let busy = recording.is_some();
        if let Some(path) = &path {
            ui.label(RichText::new("✓ enregistré").color(theme::accent_text(dark)));
            if ui.button("Écouter").clicked() {
                *action = Some(Action::Play(path.clone()));
            }
        }
        let record = ui
            .add_enabled(
                !busy && media::CAN_RECORD,
                egui::Button::new(if path.is_some() {
                    "Refaire"
                } else {
                    "Enregistrer"
                }),
            )
            .on_disabled_hover_text(
                "Enregistrez-vous avec l’application de votre ordinateur (Magnétophone sous Windows, Dictaphone sur Mac), puis « Importer… ».",
            );
        if record.clicked() {
            *action = Some(Action::Record(slot));
        }
        if ui
            .add_enabled(!busy, egui::Button::new("Importer…"))
            .clicked()
        {
            *action = Some(Action::Import(slot));
        }
        if path.is_some()
            && ui
                .add_enabled(!busy, egui::Button::new("Retirer"))
                .clicked()
        {
            *action = Some(Action::Clear(slot));
        }
    });
}

fn multiline(ui: &mut egui::Ui, text: &mut String, rows: usize, enabled: bool) {
    ui.add_enabled(
        enabled,
        egui::TextEdit::multiline(text)
            .margin(widgets::FIELD)
            .desired_rows(rows)
            .desired_width(f32::INFINITY),
    );
}

fn field_title(ui: &mut egui::Ui, title: &str, hint: &str) {
    let dark = ui.visuals().dark_mode;
    ui.add_space(8.0);
    ui.label(
        RichText::new(title)
            .family(theme::bold())
            .color(theme::text(dark)),
    );
    if !hint.is_empty() {
        ui.label(RichText::new(hint).size(12.0).color(theme::muted(dark)));
    }
    ui.add_space(2.0);
}

impl ClasseFacileApp {
    /// Copies reçues pour une épreuve, toutes classes confondues.
    fn copies_of(&self, kind: TaskKind) -> usize {
        self.data
            .classes
            .iter()
            .flat_map(|c| &c.students)
            .filter(|s| diagnostic::result_of(&s.diagnostic, kind).is_some())
            .count()
    }

    pub(super) fn diag_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut draft) = self.diagnostic.draft.take() else {
            return;
        };
        let dark = self.dark_theme;
        let saved = self.diag_task(draft.kind).cloned();
        let copies = self.copies_of(draft.kind);
        let locked = copies > 0;
        let recording = self
            .diagnostic
            .recording
            .as_ref()
            .map(|(slot, _, started)| (*slot, started.elapsed().as_secs()));
        let mut action = None;
        let changed = saved.as_ref() != Some(&draft);

        ui.horizontal(|ui| {
            if ui.button("← Épreuves").clicked() {
                action = Some(if changed { Action::Save } else { Action::Close });
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(draft.kind.label())
                    .size(24.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if changed {
                    if Self::accent_button(ui, "Enregistrer") {
                        action = Some(Action::Save);
                    }
                    if ui.button("Annuler les modifications").clicked() {
                        action = Some(Action::Close);
                    }
                } else if !locked
                    && ui
                        .button("Contenu par défaut")
                        .on_hover_text(
                            "Remet les textes et questions proposés (Ctrl+Z pour revenir).",
                        )
                        .clicked()
                {
                    action = Some(Action::Reset);
                }
            });
        });
        if locked {
            ui.label(
                RichText::new(format!(
                    "{copies} cop{} déjà reçue{} : on ne peut plus ajouter ni retirer de questions \
                     ou de morceaux (les réponses seraient décalées). Corriger un énoncé ou la bonne \
                     réponse reste possible : les scores sont recalculés.",
                    if copies > 1 { "ies" } else { "ie" },
                    if copies > 1 { "s" } else { "" }
                ))
                .size(12.5)
                .color(theme::warn_text(dark)),
            );
        }
        ui.add_space(10.0);

        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            field_title(
                ui,
                "Titre",
                "Pour vous repérer ; l'élève voit le nom de l'épreuve.",
            );
            ui.add(
                egui::TextEdit::singleline(&mut draft.title)
                    .margin(widgets::FIELD)
                    .desired_width(f32::INFINITY),
            );
            field_title(ui, "Consigne", "Affichée à l'élève avant de commencer.");
            multiline(ui, &mut draft.instructions, 3, true);
        });
        ui.add_space(10.0);

        match draft.kind {
            TaskKind::Oral => {
                Self::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    field_title(
                        ui,
                        "Texte lu par vous",
                        "Jamais affiché aux élèves. Lisez-le à vitesse normale, de façon expressive, \
                         sans vous presser (2 à 3 minutes). Les élèves pourront l'écouter deux fois.",
                    );
                    multiline(ui, &mut draft.text, 10, true);
                    ui.add_space(6.0);
                    audio_row(
                        ui,
                        draft.audio.as_ref(),
                        Slot::Support,
                        "Enregistrement du texte",
                        recording,
                        &mut action,
                    );
                });
            }
            TaskKind::Reading => {
                Self::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    field_title(
                        ui,
                        "Texte à lire",
                        "Première ligne : le titre. Le texte reste visible pendant les questions.",
                    );
                    multiline(ui, &mut draft.text, 12, true);
                });
            }
            TaskKind::Writing => {
                Self::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    field_title(ui, "Sujet", "");
                    multiline(ui, &mut draft.text, 4, true);
                    ui.horizontal(|ui| {
                        ui.label("Longueur attendue (indication pour l'élève)");
                        ui.add(
                            egui::DragValue::new(&mut draft.min_words)
                                .range(0..=600)
                                .suffix(" mots"),
                        );
                    });
                    field_title(
                        ui,
                        "Grille de correction",
                        "Trois niveaux par critère : à besoins, fragile, satisfaisant.",
                    );
                    let mut remove = None;
                    for (i, criterion) in draft.criteria.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut criterion.name)
                                    .margin(widgets::FIELD)
                                    .desired_width(220.0),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut criterion.detail)
                                    .margin(widgets::FIELD)
                                    .desired_width((ui.available_width() - 60.0).max(120.0)),
                            );
                            if !locked
                                && ui
                                    .small_button("✕")
                                    .on_hover_text("Retirer ce critère")
                                    .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        draft.criteria.remove(i);
                    }
                    if !locked && ui.button("Ajouter un critère").clicked() {
                        draft.criteria.push(diagnostic::Criterion {
                            name: "Nouveau critère".to_owned(),
                            detail: String::new(),
                        });
                    }
                });
            }
            TaskKind::Dictation => {
                self.dictation_editor(ui, &mut draft, locked, recording, &mut action)
            }
            _ => {}
        }
        if draft.kind.is_quiz() {
            self.items_editor(ui, &mut draft, locked, recording, &mut action);
        }

        self.diagnostic.draft = Some(draft);
        match action {
            Some(Action::Save) => {
                self.commit_draft();
                self.diagnostic.draft = None;
                self.toast("Épreuve enregistrée.");
            }
            Some(Action::Close) => {
                if let Some((_, recording, _)) = self.diagnostic.recording.take() {
                    let _ = recording.stop();
                }
                self.diagnostic.draft = None;
            }
            Some(Action::Reset) => {
                let kind = self.diagnostic.draft.as_ref().map(|d| d.kind);
                if let Some(task) = diagnostic::default_tasks()
                    .into_iter()
                    .find(|t| Some(t.kind) == kind)
                {
                    self.diagnostic.draft = Some(task);
                    self.commit_draft();
                    self.toast("Contenu par défaut remis (Ctrl+Z pour revenir).");
                }
            }
            Some(Action::Record(slot)) => match media::start_recording() {
                Ok(recording) => {
                    self.diagnostic.recording = Some((slot, recording, std::time::Instant::now()));
                }
                Err(error) => self.toast(format!("Micro : {error}.")),
            },
            Some(Action::Stop) => {
                if let Some((slot, recording, _)) = self.diagnostic.recording.take() {
                    match recording.stop() {
                        Ok((path, _)) => self.set_draft_audio(slot, Some(path)),
                        Err(error) => self.toast(format!("Enregistrement : {error}.")),
                    }
                }
            }
            Some(Action::Import(slot)) => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Enregistrements", &media::AUDIO_EXTENSIONS)
                    .pick_file()
                {
                    match media::store_audio(&path) {
                        Ok((stored, _)) => self.set_draft_audio(slot, Some(stored)),
                        Err(error) => self.toast(format!("Fichier refusé : {error}.")),
                    }
                }
            }
            Some(Action::Clear(slot)) => self.set_draft_audio(slot, None),
            Some(Action::Play(path)) => media::play(&path),
            None => {}
        }
    }

    /// Range la copie de travail dans les données (annulable).
    fn commit_draft(&mut self) {
        let Some(draft) = self.diagnostic.draft.clone() else {
            return;
        };
        self.push_undo_snapshot();
        match self
            .data
            .diagnostic
            .iter_mut()
            .find(|t| t.kind == draft.kind)
        {
            Some(task) => *task = draft,
            None => self.data.diagnostic.push(draft),
        }
        diagnostic::ensure_tasks(&mut self.data.diagnostic);
        save(&self.data);
        self.sync_portal(true);
    }

    /// Un enregistrement est rangé tout de suite, avec le reste de l'épreuve.
    fn set_draft_audio(&mut self, slot: Slot, audio: Option<String>) {
        if let Some(draft) = &mut self.diagnostic.draft {
            // L'ancien fichier est conservé : « Annuler » doit pouvoir le retrouver.
            set_audio(draft, slot, audio);
        }
        self.commit_draft();
    }

    fn items_editor(
        &mut self,
        ui: &mut egui::Ui,
        draft: &mut Task,
        locked: bool,
        recording: Option<(Slot, u64)>,
        action: &mut Option<Action>,
    ) {
        let dark = self.dark_theme;
        let kind = draft.kind;
        let with_audio = draft.items.iter().filter(|i| i.audio.is_some()).count();
        ui.label(
            RichText::new(format!(
                "{} questions{}",
                draft.items.len(),
                if kind == TaskKind::Oral {
                    format!(" • {with_audio} lues par vous (conseillé : les élèves faibles lecteurs comprennent la question)")
                } else {
                    String::new()
                }
            ))
            .size(13.0)
            .color(theme::muted(dark)),
        );
        ui.label(
            RichText::new(
                "Cochez la bonne réponse. Les choix sont mélangés pour chaque élève ; « Je ne sais \
                 pas » est ajouté automatiquement.",
            )
            .size(12.0)
            .color(theme::muted(dark)),
        );
        ui.add_space(6.0);
        let mut remove = None;
        for (i, item) in draft.items.iter_mut().enumerate() {
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}.", i + 1))
                            .family(theme::bold())
                            .color(theme::muted(dark)),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut item.prompt)
                            .margin(widgets::FIELD)
                            .desired_width((ui.available_width() - 60.0).max(200.0)),
                    );
                    if !locked
                        && ui
                            .small_button("✕")
                            .on_hover_text("Retirer la question")
                            .clicked()
                    {
                        remove = Some(i);
                    }
                });
                let mut remove_choice = None;
                let choices = item.choices.len();
                for (c, choice) in item.choices.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        ui.radio_value(&mut item.correct, c, "");
                        ui.add(
                            egui::TextEdit::singleline(choice)
                                .margin(widgets::FIELD)
                                .desired_width(420.0),
                        );
                        if !locked
                            && choices > 2
                            && ui
                                .small_button("−")
                                .on_hover_text("Retirer ce choix")
                                .clicked()
                        {
                            remove_choice = Some(c);
                        }
                    });
                }
                if let Some(c) = remove_choice {
                    item.choices.remove(c);
                    if item.correct >= item.choices.len() || item.correct == c {
                        item.correct = 0;
                    } else if item.correct > c {
                        item.correct -= 1;
                    }
                }
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    if !locked && item.choices.len() < 5 && ui.small_button("＋ choix").clicked() {
                        item.choices.push(String::new());
                    }
                    ui.label(
                        RichText::new("Compétence")
                            .size(12.5)
                            .color(theme::muted(dark)),
                    );
                    egui::ComboBox::from_id_salt(("diag_skill", kind, i))
                        .selected_text(item.skill.label())
                        .width(320.0)
                        .show_ui(ui, |ui| {
                            for skill in kind.skills() {
                                ui.selectable_value(&mut item.skill, *skill, skill.label());
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    audio_row(
                        ui,
                        item.audio.as_ref(),
                        Slot::Item(i),
                        "Question lue",
                        recording,
                        action,
                    );
                });
            });
            ui.add_space(8.0);
        }
        if let Some(i) = remove {
            draft.items.remove(i);
        }
        if !locked && ui.button("Ajouter une question").clicked() {
            draft.items.push(diagnostic::Item {
                prompt: String::new(),
                choices: vec![String::new(); 4],
                correct: 0,
                skill: kind.skills()[0],
                audio: None,
            });
        }
    }

    fn dictation_editor(
        &mut self,
        ui: &mut egui::Ui,
        draft: &mut Task,
        locked: bool,
        recording: Option<(Slot, u64)>,
        action: &mut Option<Action>,
    ) {
        let dark = self.dark_theme;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            field_title(
                ui,
                "Lecture intégrale",
                "Lisez tout le texte d'un trait, sans dicter la ponctuation. Elle est jouée au \
                 début, puis une dernière fois pour la relecture.",
            );
            audio_row(
                ui,
                draft.audio.as_ref(),
                Slot::Support,
                "Texte entier",
                recording,
                action,
            );
            field_title(
                ui,
                "Morceaux dictés",
                "Un enregistrement par morceau, lu lentement, en marquant les liaisons comme en \
                 classe. L'élève peut écouter chaque morceau deux fois.",
            );
            // Pastilles sur deux lignes au besoin : sans hauteur minimale, les
            // lignes restent serrées.
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.y = 0.0;
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Points évalués (cliquez sur un mot) :")
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                    for skill in TaskKind::Dictation.skills() {
                        meeting::badge(ui, skill.label(), skill_color(*skill), true, 11.0);
                    }
                });
            });
            ui.label(
                RichText::new(
                    "Les mots sans couleur sont corrigés mais ne comptent pas dans les niveaux.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
        });
        ui.add_space(8.0);
        let mut remove = None;
        for (i, segment) in draft.segments.iter_mut().enumerate() {
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}.", i + 1))
                            .family(theme::bold())
                            .color(theme::muted(dark)),
                    );
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut segment.text)
                            .margin(widgets::FIELD)
                            .desired_width((ui.available_width() - 60.0).max(200.0)),
                    );
                    if response.changed() {
                        let len = diagnostic::words(&segment.text).len();
                        segment.tags.retain(|k, _| *k < len);
                    }
                    if !locked
                        && ui
                            .small_button("✕")
                            .on_hover_text("Retirer ce morceau")
                            .clicked()
                    {
                        remove = Some(i);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(22.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (w, word) in diagnostic::words(&segment.text).iter().enumerate() {
                        let tag = segment.tags.get(&w).copied();
                        let text = RichText::new(word).color(if tag.is_some() {
                            Color32::WHITE
                        } else {
                            theme::text(dark)
                        });
                        let mut button = egui::Button::new(text).corner_radius(6.0);
                        if let Some(skill) = tag {
                            button = button.fill(skill_color(skill));
                        }
                        let hover = tag.map_or("Non évalué", Skill::label);
                        if ui.add(button).on_hover_text(hover).clicked() {
                            match next_tag(tag) {
                                Some(next) => segment.tags.insert(w, next),
                                None => segment.tags.remove(&w),
                            };
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    let path = segment.audio.clone();
                    audio_row(
                        ui,
                        path.as_ref(),
                        Slot::Segment(i),
                        "Morceau lu",
                        recording,
                        action,
                    );
                });
            });
            ui.add_space(8.0);
        }
        if let Some(i) = remove {
            draft.segments.remove(i);
        }
        if !locked && ui.button("Ajouter un morceau").clicked() {
            draft.segments.push(diagnostic::Segment::default());
        }
    }
}
