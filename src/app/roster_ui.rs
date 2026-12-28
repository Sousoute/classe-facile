//! Fenêtre « Liste du collège » : le dossier partagé, le nom du professeur,
//! ses classes à cocher, et l'import des listes Pronote par le référent. Les
//! règles sont dans `crate::roster`.

use super::*;
use std::path::Path;

use crate::roster::{self, Changes, Directory, Match, Teacher};

/// Le dossier partagé est relu à ce rythme.
const EVERY: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Default)]
pub(crate) struct RosterUi {
    pub(super) open: bool,
    list: Directory,
    error: Option<String>,
    teachers: Vec<Teacher>,
    /// Date et taille du fichier lu : il n'est relu que s'il change.
    stamp: Option<(std::time::SystemTime, u64)>,
    checked: Option<std::time::Instant>,
    picked: Vec<String>,
    /// Import lu, qui attend l'accord du référent.
    pending: Option<(Directory, Changes)>,
    import_error: Option<String>,
    /// Classes déjà dans le carnet, à rapprocher une par une.
    matching: Vec<(String, Match)>,
}

impl RosterUi {
    /// « 3A001 » pour un élève relié à la liste.
    pub(crate) fn code(&self, student: &Student) -> Option<&str> {
        self.list
            .get(&student.uid)
            .map(|e| e.code.as_str())
            .filter(|c| !c.is_empty())
    }

    pub(crate) fn has_left(&self, class: &Classroom, student: &Student) -> bool {
        roster::has_left(&self.list, class, student)
    }
}

/// « 3 élèves arrivent : Léa, Tom, Inès… »
fn few(names: &[String]) -> String {
    let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    match names.len() {
        n if n > 3 => format!("{shown} et {} autres", n - 3),
        _ => shown,
    }
}

fn students(n: usize) -> String {
    format!("{n} élève{}", if n > 1 { "s" } else { "" })
}

impl ClasseFacileApp {
    fn shared_folder(&self) -> Option<PathBuf> {
        self.data.roster_folder.as_ref().map(PathBuf::from)
    }

    /// Relit la liste si elle a changé et ajoute les nouveaux élèves dans les
    /// classes reliées.
    pub(crate) fn roster_tick(&mut self, ctx: &egui::Context) {
        if self.data.roster_folder.is_some() {
            // À redemander à chaque image, sinon l'application s'endort.
            let waited = self.roster.checked.map_or(EVERY, |at| at.elapsed());
            ctx.request_repaint_after(EVERY.saturating_sub(waited));
        }
        if self.roster.checked.is_some_and(|at| at.elapsed() < EVERY) {
            return;
        }
        let first = self.roster.checked.is_none();
        self.roster.checked = Some(std::time::Instant::now());
        let Some(folder) = self.shared_folder() else {
            if first {
                self.roster.list = self.data.directory.clone().unwrap_or_default();
            }
            return;
        };
        let stamp = fs::metadata(folder.join(roster::FILE))
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        if first || self.roster.open {
            self.roster.teachers = roster::teachers(&folder);
        }
        if !first && self.roster.error.is_none() && stamp == self.roster.stamp {
            return;
        }
        self.roster.stamp = stamp;
        match roster::read(&folder) {
            Ok(list) => {
                self.roster.error = None;
                self.use_list(list.unwrap_or_default());
            }
            // La dernière liste lue reste affichée.
            Err(error) => self.roster.error = Some(error),
        }
    }

    fn use_list(&mut self, list: Directory) {
        self.roster.list = list;
        let before = serde_json::to_vec(&self.data.classes).ok();
        let news = roster::sync(&mut self.data, &self.roster.list);
        if serde_json::to_vec(&self.data.classes).ok() != before {
            save(&self.data);
        }
        if !news.is_empty() {
            let verb = if news.len() > 1 { "arrivent" } else { "arrive" };
            self.toast(format!(
                "Liste du collège : {} {verb}, {}.",
                students(news.len()),
                few(&news)
            ));
        }
    }

    pub(crate) fn open_roster(&mut self) {
        self.roster.open = true;
        self.roster.checked = None;
        self.settings_open = false;
    }

    /// Lien vers la liste sur la page de bienvenue.
    pub(crate) fn welcome_roster(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Votre collège partage sa liste d’élèves ?")
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new("Cochez vos classes : elles arrivent avec tous leurs élèves.")
                .color(theme::muted(dark)),
        );
        if ui.button("Choisir mes classes…").clicked() {
            self.open_roster();
        }
        ui.add_space(24.0);
    }

    pub(crate) fn roster_window(&mut self, ctx: &egui::Context) {
        if !self.roster.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Liste du collège")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, navbar::HEIGHT / 2.0])
            .show(ctx, |ui| {
                ui.set_width(520.0);
                let height = ctx.content_rect().height() - navbar::HEIGHT - 130.0;
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height.min(560.0))
                    .show(ui, |ui| {
                        if !self.roster.matching.is_empty() {
                            self.match_class(ui);
                        } else if self.roster.pending.is_some() {
                            self.confirm_list(ui);
                        } else {
                            self.roster_content(ui);
                        }
                    });
            });
        if !open {
            self.roster.open = false;
            self.roster.pending = None;
            self.roster.matching.clear();
        }
    }

    fn roster_content(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let muted = |text: &str| RichText::new(text).size(12.0).color(theme::muted(dark));
        Self::settings_section(ui, "Dossier partagé");
        Self::settings_group(ui, |ui| {
            match self.data.roster_folder.clone() {
                Some(folder) => {
                    ui.add(egui::Label::new(folder).truncate());
                    if ui.button("Changer de dossier…").clicked() {
                        self.pick_shared_folder();
                    }
                }
                None => {
                    if ui.button("Choisir le dossier…").clicked() {
                        self.pick_shared_folder();
                    }
                    ui.label(muted(
                        "Le dossier Nextcloud du collège, synchronisé sur cet ordinateur. Sans \
                         lui, la liste reste ici.",
                    ));
                }
            }
            if let Some(error) = &self.roster.error {
                ui.label(RichText::new(error).color(theme::warn_text(dark)));
            }
        });

        ui.add_space(10.0);
        Self::settings_section(ui, "Mes classes");
        Self::settings_group(ui, |ui| self.my_classes(ui));

        ui.add_space(10.0);
        Self::settings_section(ui, "Pour le référent");
        Self::settings_group(ui, |ui| {
            let ready = self.roster.error.is_none();
            let import = egui::Button::new("Importer des listes Pronote (PDF)…");
            if ui.add_enabled(ready, import).clicked() {
                self.pick_lists();
            }
            ui.label(muted(
                "Le PDF « Liste des élèves par classe », avec la date de naissance. Prenez \
                 toutes les classes ensemble : un élève qui change de classe est alors \
                 reconnu. Seuls le nom, le prénom et la classe sont gardés.",
            ));
            if let Some(error) = &self.roster.import_error {
                ui.label(RichText::new(error).color(theme::warn_text(dark)));
            }
        });
    }

    fn my_classes(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.horizontal(|ui| {
            ui.label("Votre nom");
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.data.teacher)
                    .margin(widgets::FIELD)
                    .hint_text("Madame Dupont")
                    .desired_width(220.0),
            );
            if field.lost_focus() {
                save(&self.data);
            }
            let teachers = self.roster.teachers.clone();
            if !teachers.is_empty() {
                egui::ComboBox::from_id_salt("known_teachers")
                    .selected_text("Déjà inscrits")
                    .show_ui(ui, |ui| {
                        for t in teachers {
                            if ui.button(&t.name).clicked() {
                                // Ses classes de l'an dernier ne sont plus les siennes.
                                self.roster.picked = if t.year == self.roster.list.year {
                                    t.classes
                                } else {
                                    Vec::new()
                                };
                                self.data.teacher = t.name;
                                save(&self.data);
                            }
                        }
                    });
            }
        });
        ui.add_space(6.0);
        let classes = self.roster.list.classes();
        if classes.is_empty() {
            ui.label(
                RichText::new("La liste est vide : le référent doit d’abord l’importer.")
                    .color(theme::muted(dark)),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            for (name, count) in &classes {
                let linked = roster::linked(&self.data, &self.roster.list, name);
                let on = linked || self.roster.picked.contains(name);
                let label = format!("{name} · {count}");
                let chip = ui
                    .add_enabled(
                        !linked,
                        egui::Button::new(label)
                            .selected(on)
                            .min_size(Vec2::new(72.0, 34.0)),
                    )
                    .on_disabled_hover_text("Déjà dans vos classes");
                if chip.clicked() {
                    if on {
                        self.roster.picked.retain(|p| p != name);
                    } else {
                        self.roster.picked.push(name.clone());
                    }
                }
            }
        });
        let chosen: Vec<String> = classes
            .into_iter()
            .map(|(name, _)| name)
            .filter(|n| self.roster.picked.contains(n))
            .filter(|n| !roster::linked(&self.data, &self.roster.list, n))
            .collect();
        ui.add_space(8.0);
        let label = match chosen.len() {
            0 => "Cochez vos classes".to_owned(),
            1 => "Ajouter cette classe".to_owned(),
            n => format!("Ajouter ces {n} classes"),
        };
        ui.add_enabled_ui(!chosen.is_empty(), |ui| {
            if widgets::filled_button(ui, &label, None, 34.0).clicked() {
                self.take_classes(&chosen);
            }
        });
    }

    /// Ajoute les classes choisies ; celles qui existent déjà dans le carnet
    /// passent d'abord par un rapprochement que le professeur valide.
    fn take_classes(&mut self, chosen: &[String]) {
        self.push_undo_snapshot();
        let empty = self.data.classes.is_empty();
        let mut added = 0;
        for name in chosen {
            match roster::same_name(&self.data, name) {
                Some(index) => {
                    let found = roster::compare(&self.roster.list, name, &self.data.classes[index]);
                    self.roster.matching.push((name.clone(), found));
                }
                None => {
                    roster::add_class(&mut self.data, &self.roster.list, name);
                    added += 1;
                }
            }
        }
        if empty && added > 0 {
            self.data.active_class = 0;
            self.class_changed();
        }
        save(&self.data);
        self.roster.picked.clear();
        if added > 0 {
            self.toast(if added > 1 {
                format!("{added} classes ajoutées, avec leurs élèves.")
            } else {
                "Classe ajoutée, avec ses élèves.".to_owned()
            });
        }
        self.classes_chosen();
    }

    /// Quand tout est relié : retient les classes sous le nom du professeur.
    fn classes_chosen(&mut self) {
        if !self.roster.matching.is_empty() {
            return;
        }
        let Some(folder) = self.shared_folder() else {
            return;
        };
        let year = self.roster.list.year.clone();
        let teacher = Teacher {
            name: self.data.teacher.trim().to_owned(),
            classes: self
                .data
                .classes
                .iter()
                .filter(|c| !c.roster.is_empty() && c.roster_year == year)
                .map(|c| c.roster.clone())
                .collect(),
            year,
        };
        if let Err(error) = roster::write_teacher(&folder, &teacher) {
            self.roster.error = Some(format!("Votre nom n’a pas pu être partagé : {error}."));
        }
    }

    /// Une classe du carnet face à celle de la liste : qui est reconnu, qui
    /// sera ajouté, et qui sont les autres.
    fn match_class(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some((name, mut found)) = self.roster.matching.first().cloned() else {
            return;
        };
        let Some(index) = roster::same_name(&self.data, &name) else {
            self.roster.matching.remove(0);
            return;
        };
        let class = &self.data.classes[index];
        let order = self.data.student_order;
        ui.label(
            RichText::new(format!("Vous avez déjà la classe {}", class.name))
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new(format!(
                "{} reconnu{} : notes, photos et commentaires ne bougent pas.",
                students(found.known.len()),
                if found.known.len() > 1 { "s" } else { "" },
            ))
            .color(theme::muted(dark)),
        );
        let taken: Vec<String> = found
            .alone
            .iter()
            .filter_map(|(_, id)| id.clone())
            .collect();
        if !found.alone.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new("Absents de la liste du collège").family(theme::bold()));
            ui.label(
                RichText::new(
                    "Un nom écrit autrement ? Dites qui c’est. Sinon, l’élève reste chez vous.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            let missing = found.missing.clone();
            for (id, choice) in &mut found.alone {
                let Some(student) = class.students.iter().find(|s| s.id == *id) else {
                    continue;
                };
                let label = |id: &String| {
                    self.roster
                        .list
                        .get(id)
                        .map(|e| e.label())
                        .unwrap_or_default()
                };
                ui.horizontal(|ui| {
                    let size = Vec2::new(220.0, 24.0);
                    let left = egui::Layout::left_to_right(egui::Align::Center);
                    ui.allocate_ui_with_layout(size, left, |ui| {
                        ui.set_min_width(size.x);
                        ui.add(egui::Label::new(student.display_name(order)).truncate());
                    });
                    egui::ComboBox::from_id_salt(("who", *id))
                        .width(230.0)
                        .selected_text(choice.as_ref().map_or("Garder à part".into(), label))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(choice, None, "Garder à part");
                            for m in missing.iter().filter(|m| !taken.contains(m)) {
                                ui.selectable_value(choice, Some(m.clone()), label(m));
                            }
                        });
                });
            }
        }
        let new: Vec<String> = found
            .missing
            .iter()
            .filter(|m| !found.alone.iter().any(|(_, id)| id.as_ref() == Some(m)))
            .filter_map(|m| Some(self.roster.list.get(m)?.label()))
            .collect();
        if !new.is_empty() {
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!("Ajoutés à votre classe : {}", students(new.len())))
                    .family(theme::bold()),
            );
            ui.label(RichText::new(new.join(", ")).color(theme::muted(dark)));
        }
        self.roster.matching[0].1 = found.clone();
        ui.add_space(14.0);
        let (mut keep, mut skip) = (false, false);
        ui.horizontal(|ui| {
            keep = widgets::filled_button(ui, "Relier la classe", None, 34.0).clicked();
            skip = ui.button("Pas maintenant").clicked();
        });
        if keep {
            self.push_undo_snapshot();
            roster::link(&mut self.data, &self.roster.list, &name, index, &found);
            save(&self.data);
            self.toast(format!("Classe {name} reliée à la liste du collège."));
        }
        if keep || skip {
            self.roster.matching.remove(0);
            self.classes_chosen();
        }
    }

    fn pick_shared_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Dossier partagé du collège")
            .pick_folder()
        else {
            return;
        };
        self.set_shared_folder(&folder);
    }

    /// Une liste gardée ici rejoint le dossier s'il n'en a pas ; s'il en a
    /// une, c'est elle qui fait foi et les classes sont à relier de nouveau.
    fn set_shared_folder(&mut self, folder: &Path) {
        let shared = match roster::read(folder) {
            Ok(shared) => shared,
            Err(error) => {
                self.roster.error = Some(error);
                return;
            }
        };
        let ours = Some(self.roster.list.clone()).filter(|l| !l.students.is_empty());
        let list = match (shared, ours) {
            (Some(shared), ours) => {
                if ours.is_some_and(|ours| ours != shared) {
                    self.forget_links(&shared);
                }
                shared
            }
            (None, Some(ours)) => {
                if let Err(error) = roster::write(folder, &ours) {
                    self.roster.error = Some(format!("Écriture impossible : {error}."));
                    return;
                }
                ours
            }
            (None, None) => Directory::default(),
        };
        self.data.roster_folder = Some(folder.to_string_lossy().into_owned());
        self.data.directory = None;
        self.roster.error = None;
        self.roster.checked = None;
        save(&self.data);
        self.use_list(list);
    }

    /// Classes reliées à une autre liste : les identifiants ne valent plus.
    fn forget_links(&mut self, list: &Directory) {
        for class in &mut self.data.classes {
            let foreign = class
                .students
                .iter()
                .any(|s| !s.uid.is_empty() && list.get(&s.uid).is_none());
            if foreign {
                class.roster.clear();
                class.roster_seen.clear();
                for s in &mut class.students {
                    s.uid.clear();
                }
            }
        }
    }

    fn pick_lists(&mut self) {
        let Some(files) = rfd::FileDialog::new()
            .set_title("Listes d’élèves imprimées par Pronote")
            .add_filter("PDF", &["pdf"])
            .pick_files()
        else {
            return;
        };
        self.read_lists(&files);
    }

    fn read_lists(&mut self, files: &[PathBuf]) {
        self.roster.import_error = None;
        let today = crate::library::today();
        let mut lists = Vec::new();
        for path in files {
            let read = fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| crate::pronote_list::read_pdf(&bytes, &today));
            match read {
                Ok(found) => lists.extend(found),
                Err(error) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.roster.import_error = Some(format!("{name} : {error}."));
                    return;
                }
            }
        }
        // La dernière version du dossier : un autre poste a pu l'écrire.
        let current = match self.shared_folder().map(|f| roster::read(&f)) {
            Some(Ok(list)) => list.unwrap_or_default(),
            Some(Err(error)) => {
                self.roster.import_error = Some(error);
                return;
            }
            None => self.roster.list.clone(),
        };
        let year = crate::national::school_year(&today);
        match current.import(&lists, &year, &today) {
            Ok(result) => self.roster.pending = Some(result),
            Err(error) => self.roster.import_error = Some(error),
        }
    }

    /// Ce que l'import va changer, avant de l'écrire pour tout le collège.
    fn confirm_list(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some((_, changes)) = &self.roster.pending else {
            return;
        };
        let total = changes.classes.iter().map(|(_, n)| n).sum();
        ui.label(
            RichText::new(format!(
                "{} dans {} classe{}",
                students(total),
                changes.classes.len(),
                if changes.classes.len() > 1 { "s" } else { "" }
            ))
            .size(17.0)
            .family(theme::bold())
            .color(theme::text(dark)),
        );
        let counts: Vec<String> = changes
            .classes
            .iter()
            .map(|(name, n)| format!("{name} · {n}"))
            .collect();
        ui.label(RichText::new(counts.join("   ")).color(theme::muted(dark)));
        ui.add_space(8.0);
        ui.label(format!(
            "{} nouveau{}",
            students(changes.added),
            if changes.added > 1 { "x" } else { "" }
        ));
        let block = |ui: &mut egui::Ui, title: &str, lines: &[String], ink: Color32| {
            if !lines.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(title).family(theme::bold()).color(ink));
                ui.label(RichText::new(lines.join("\n")).color(theme::muted(dark)));
            }
        };
        let ink = theme::text(dark);
        block(ui, "Changent de classe ou reviennent", &changes.moved, ink);
        block(ui, "Ne sont plus dans leur liste", &changes.gone, ink);
        block(
            ui,
            "À vérifier : homonyme, ou élève qui a changé de classe ? Dans ce cas, annulez et \
             importez aussi l’autre classe.",
            &changes.doubts,
            theme::warn_text(dark),
        );
        ui.add_space(14.0);
        let (mut write, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            write = widgets::filled_button(ui, "Enregistrer la liste", None, 34.0).clicked();
            cancel = ui.button("Annuler").clicked();
        });
        if cancel {
            self.roster.pending = None;
        }
        if write && let Some((list, _)) = self.roster.pending.take() {
            self.write_list(list);
        }
    }

    fn write_list(&mut self, list: Directory) {
        match self.shared_folder() {
            Some(folder) => {
                if let Err(error) = roster::write(&folder, &list) {
                    self.roster.import_error = Some(format!("Écriture impossible : {error}."));
                    return;
                }
            }
            None => {
                self.data.directory = Some(list.clone());
                save(&self.data);
            }
        }
        self.toast("Liste du collège enregistrée.");
        self.use_list(list);
    }
}
