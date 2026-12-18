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
                                .fill(theme::accent(ui.visuals().dark_mode))
                                .corner_radius(10),
                            )
                            .clicked()
                        {
                            let name = self.new_class_name.trim().to_owned();
                            if !name.is_empty() {
                                self.push_undo_snapshot();
                                self.data.classes.push(Classroom::new(name));
                                self.data.active_class = self.data.classes.len() - 1;
                                self.class_changed();
                                save(&self.data);
                                self.toast("Votre classe est prête !");
                            }
                        }
                    });
                });
            });
            ui.add_space(14.0);
            Self::card(ui, |ui| self.welcome_import(ui));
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
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new(crate::library::long_date(&today).to_uppercase())
                .size(12.5)
                .family(theme::bold())
                .color(theme::muted(dark)),
        );
        ui.add_space(2.0);
        Self::heading(
            ui,
            &format!("Bonjour, voici la {name}"),
            "Tout ce dont vous avez besoin pour préparer et suivre votre classe.",
        );
        ui.add_space(22.0);
        // Les chiffres montent jusqu'à leur valeur à l'ouverture de la page.
        let count = widgets::progress(ui.ctx(), self.page_since, 0.7);
        let counted = |n: usize| ((n as f32 * count).round() as usize).to_string();
        let gap = 14.0;
        let width = ((ui.available_width() - 2.0 * gap) / 3.0).max(180.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (icon, color, title, value, detail) in [
                (
                    Icon::Users,
                    theme::accent(dark),
                    "Élèves",
                    counted(students),
                    "dans la classe".to_owned(),
                ),
                (
                    Icon::Grades,
                    Color32::from_rgb(52, 170, 90),
                    "Évaluations",
                    counted(grades),
                    "dans le carnet".to_owned(),
                ),
                (
                    Icon::Library,
                    Color32::from_rgb(255, 149, 0),
                    "Livres prêtés",
                    counted(lent.len()),
                    late_text.clone(),
                ),
            ] {
                widgets::tile(
                    ui,
                    Vec2::new(width, 150.0),
                    icon,
                    color,
                    title,
                    &detail,
                    Some(&value),
                );
            }
        });
        ui.add_space(26.0);
        ui.label(
            RichText::new("Accès rapide")
                .size(19.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.add_space(10.0);
        let mut go = None;
        for row in [
            [
                (
                    Page::Eleves,
                    Icon::Users,
                    Color32::from_rgb(0, 122, 255),
                    "Élèves",
                    "Ajouter, consulter, photos",
                ),
                (
                    Page::Notes,
                    Icon::Grades,
                    Color32::from_rgb(52, 170, 90),
                    "Carnet de notes",
                    "Saisir une évaluation",
                ),
                (
                    Page::Plan,
                    Icon::Seating,
                    Color32::from_rgb(88, 86, 214),
                    "Plan de classe",
                    "Placer les élèves",
                ),
            ],
            [
                (
                    Page::Qcm,
                    Icon::Book,
                    Color32::from_rgb(255, 59, 48),
                    "QCM & rallye",
                    "Créer, lancer un QCM",
                ),
                (
                    Page::Minuteur,
                    Icon::Timer,
                    Color32::from_rgb(255, 149, 0),
                    "Minuteur",
                    "Projeter un temps de travail",
                ),
                (
                    Page::Roulette,
                    Icon::Wheel,
                    Color32::from_rgb(175, 82, 222),
                    "Roulette",
                    "Tirer un élève au sort",
                ),
            ],
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (page, icon, color, title, detail) in row {
                    if widgets::tile(
                        ui,
                        Vec2::new(width, 120.0),
                        icon,
                        color,
                        title,
                        detail,
                        None,
                    )
                    .clicked()
                    {
                        go = Some(page);
                    }
                }
            });
            ui.add_space(gap);
        }
        if let Some(page) = go {
            self.page = page;
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(
                    "Vos données restent chez vous : le carnet est enregistré sur cet ordinateur. \
                     Pensez à en garder une copie de sauvegarde.",
                )
                .size(12.5)
                .color(theme::muted(dark)),
            );
        });
    }
}
