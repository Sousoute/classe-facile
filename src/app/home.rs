use super::*;

impl ClasseFacileApp {
    pub(crate) fn home(&mut self, ui: &mut egui::Ui) {
        let Some(class) = self.current() else {
            Self::heading(
                ui,
                "Bienvenue dans Classe Facile 👋",
                "Votre espace de classe, simple et privé.",
            );
            ui.add_space(24.0);
            Self::card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Commençons par créer votre classe")
                            .size(20.0)
                            .family(theme::bold())
                            .color(theme::text(ui.visuals().dark_mode)),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Ajoutez vos élèves, gérez les notes et dessinez votre plan de classe.",
                        )
                        .color(theme::muted(ui.visuals().dark_mode)),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.label("Nom de la classe");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_class_name)
                                .hint_text("Ex. 6e A")
                                .desired_width(220.0),
                        );
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Créer ma classe  →")
                                        .family(theme::bold())
                                        .color(Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .corner_radius(10),
                            )
                            .clicked()
                        {
                            let name = self.new_class_name.trim().to_owned();
                            if !name.is_empty() {
                                self.push_undo_snapshot();
                                self.data.classes.push(Classroom::new(name));
                                self.data.active_class = self.data.classes.len() - 1;
                                save(&self.data);
                                self.toast("Votre classe est prête !");
                            }
                        }
                    });
                });
            });
            return;
        };
        let (name, students, grades) =
            (class.name.clone(), class.students.len(), class.grades.len());
        let ids: Vec<u64> = class.students.iter().map(|s| s.id).collect();
        let today = crate::library::today();
        let lent: Vec<&crate::library::Loan> = self
            .data
            .library
            .loans
            .iter()
            .filter(|l| l.is_open() && ids.contains(&l.student_id))
            .collect();
        let late = lent.iter().filter(|l| l.days_late(&today) > 0).count();
        let late_text = match late {
            0 => "aucun retard".to_owned(),
            1 => "dont 1 en retard".to_owned(),
            n => format!("dont {n} en retard"),
        };
        Self::heading(
            ui,
            &format!("Bonjour, voici votre classe {name} 👋"),
            "Tout ce dont vous avez besoin pour préparer et suivre votre classe.",
        );
        ui.add_space(22.0);
        ui.columns(3, |cols| {
            for (i, (title, value, icon, color, desc)) in [
                (
                    "Élèves",
                    students.to_string(),
                    Icon::Users,
                    ACCENT,
                    "dans la classe",
                ),
                (
                    "Évaluations",
                    grades.to_string(),
                    Icon::Grades,
                    GREEN,
                    "dans le carnet",
                ),
                (
                    "Livres prêtés",
                    lent.len().to_string(),
                    Icon::Library,
                    Color32::from_rgb(237, 151, 62),
                    late_text.as_str(),
                ),
            ]
            .iter()
            .enumerate()
            {
                Self::card(&mut cols[i], |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                        icons::paint(ui.painter(), rect, *icon, *color);
                        ui.label(
                            RichText::new(*title)
                                .size(14.0)
                                .color(theme::muted(ui.visuals().dark_mode)),
                        );
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(value)
                            .size(32.0)
                            .family(theme::bold())
                            .color(theme::text(ui.visuals().dark_mode)),
                    );
                    ui.label(
                        RichText::new(*desc)
                            .size(12.0)
                            .color(theme::muted(ui.visuals().dark_mode)),
                    );
                });
            }
        });
        ui.add_space(20.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Accès rapide")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(ui.visuals().dark_mode)),
            );
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                for (page, text) in [
                    (Page::Eleves, "Ajouter ou consulter les élèves"),
                    (Page::Notes, "Saisir une évaluation"),
                    (Page::Plan, "Organiser le plan de classe"),
                    (Page::Qcm, "Créer un QCM"),
                ] {
                    if ui
                        .add(
                            egui::Button::new(text)
                                .fill(theme::selected_fill(ui.visuals().dark_mode))
                                .corner_radius(10)
                                .min_size(Vec2::new(210.0, 46.0)),
                        )
                        .clicked()
                    {
                        self.page = page;
                    }
                }
            });
        });
        ui.add_space(18.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Vos données restent chez vous")
                    .family(theme::bold())
                    .color(theme::text(ui.visuals().dark_mode)),
            );
            ui.label(RichText::new("Le carnet est enregistré sur cet ordinateur. Pensez à conserver une copie de sauvegarde.").size(13.0).color(theme::muted(ui.visuals().dark_mode)));
        });
    }
}
