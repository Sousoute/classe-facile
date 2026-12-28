//! Fenêtres « Nouvelle classe » et « Gérer les classes » : créer, renommer,
//! changer d'icône, supprimer.

use super::*;

const ICONS: [&str; 10] = ["📘", "📚", "🎨", "🌍", "📐", "🔬", "🎵", "⭐", "⚽", "💻"];

#[derive(Default)]
pub(crate) struct Classes {
    /// Nom de la classe à créer, ici ou sur la page de bienvenue.
    pub(super) new_name: String,
    /// Icône choisie dans la fenêtre « Nouvelle classe », si elle est ouverte.
    creating: Option<String>,
    managing: bool,
    /// Classe qu'on renomme et nom en cours de frappe.
    renamed: Option<(usize, String)>,
    /// Classe dont la suppression attend confirmation.
    delete_pending: Option<usize>,
    /// Le champ qui vient de s'ouvrir doit prendre le curseur.
    focus: bool,
}

impl Classes {
    pub(super) fn open_new(&mut self) {
        *self = Self {
            creating: Some(ICONS[0].into()),
            focus: true,
            ..Default::default()
        };
    }

    pub(super) fn open_manager(&mut self) {
        *self = Self {
            managing: true,
            ..Default::default()
        };
    }

    /// Les classes ont changé de place : ne rien garder qui en désigne une.
    pub(super) fn forget_class(&mut self) {
        self.renamed = None;
        self.delete_pending = None;
    }
}

impl ClasseFacileApp {
    pub(super) fn class_windows(&mut self, ctx: &egui::Context) {
        if self.classes.managing {
            self.class_manager(ctx);
        }
        if self.classes.creating.is_some() {
            self.new_class_window(ctx);
        }
        self.confirm_class_delete(ctx);
    }

    /// Crée la classe et l'ouvre.
    pub(super) fn create_class(&mut self, name: &str, icon: &str) {
        self.push_undo_snapshot();
        let mut class = Classroom::new(name.trim().to_owned());
        class.icon = icon.to_owned();
        class.bank.rewards = crate::bank::rewards_for(self.data.french);
        self.data.classes.push(class);
        self.data.active_class = self.data.classes.len() - 1;
        self.class_changed();
        self.page = Page::Accueil;
        save(&self.data);
    }

    fn new_class_window(&mut self, ctx: &egui::Context) {
        let Some(mut icon) = self.classes.creating.take() else {
            return;
        };
        let (mut open, mut create, mut cancel) = (true, false, false);
        window("Nouvelle classe", &mut open).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label("Nom de la classe");
            ui.horizontal(|ui| {
                icon_choice(ui, "new_class_icon", &mut icon);
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.classes.new_name)
                        .margin(widgets::FIELD)
                        .hint_text("Par exemple 6e A")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut self.classes.focus) {
                    field.request_focus();
                }
                create = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                cancel = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                create |= Self::accent_button(ui, "Créer la classe");
                cancel |= ui.button("Annuler").clicked();
            });
        });
        let name = self.classes.new_name.trim().to_owned();
        if create && !name.is_empty() {
            self.create_class(&name, &icon);
            self.toast("Votre classe est prête !");
        } else if open && !cancel {
            self.classes.creating = Some(icon);
        }
    }

    fn class_manager(&mut self, ctx: &egui::Context) {
        let mut open = true;
        window("Gérer les classes", &mut open).show(ctx, |ui| {
            ui.set_width(460.0);
            egui::ScrollArea::vertical()
                .max_height(ctx.content_rect().height() - navbar::HEIGHT - 130.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for index in 0..self.data.classes.len() {
                        if index > 0 {
                            ui.add(egui::Separator::default().spacing(1.0));
                        }
                        self.class_row(ui, index);
                    }
                });
        });
        self.classes.managing = open && !self.data.classes.is_empty();
    }

    /// Une classe : son icône, son nom, son effectif et ce qu'on peut en faire.
    fn class_row(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(class) = self.data.classes.get(index) else {
            return;
        };
        let (name, count) = (class.name.clone(), class.students.len());
        let mut icon = class.icon.clone();
        let dark = ui.visuals().dark_mode;
        let row = Vec2::new(ui.available_width(), 52.0);
        let from_left = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(row, from_left, |ui| {
            if icon_choice(ui, ("class_icon", index), &mut icon) {
                self.push_undo_snapshot();
                if let Some(class) = self.data.classes.get_mut(index) {
                    class.icon = icon;
                }
                save(&self.data);
            }
            if matches!(&self.classes.renamed, Some((renamed, _)) if *renamed == index) {
                self.class_name_editor(ui, index);
                return;
            }
            let from_right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(from_right, |ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let ink = theme::muted(dark);
                if widgets::text_button(ui, "Supprimer…", 14.0, ink, 0.0).clicked() {
                    self.classes.delete_pending = Some(index);
                }
                let ink = theme::accent_text(dark);
                if widgets::text_button(ui, "Renommer", 14.0, ink, 0.0).clicked() {
                    self.classes.renamed = Some((index, name.clone()));
                    self.classes.focus = true;
                }
                ui.with_layout(from_left, |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let title = RichText::new(name)
                        .size(16.0)
                        .family(theme::bold())
                        .color(theme::text(dark));
                    ui.add(egui::Label::new(title).truncate());
                    let count = format!("{count} élève{}", if count > 1 { "s" } else { "" });
                    ui.add(
                        egui::Label::new(RichText::new(count).color(theme::muted(dark))).extend(),
                    );
                });
            });
        });
    }

    /// Champ du nouveau nom : Entrée enregistre, Échap abandonne.
    fn class_name_editor(&mut self, ui: &mut egui::Ui, index: usize) {
        let focus = std::mem::take(&mut self.classes.focus);
        let Some((_, name)) = &mut self.classes.renamed else {
            return;
        };
        let mut output = egui::TextEdit::singleline(name)
            .margin(widgets::FIELD)
            .desired_width(190.0)
            .show(ui);
        if focus {
            output.response.request_focus();
            let len = name.chars().count();
            widgets::select_all(ui.ctx(), &mut output, len);
        }
        let left = output.response.lost_focus();
        let mut keep = left && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut cancel = left && ui.input(|i| i.key_pressed(egui::Key::Escape));
        keep |= Self::accent_button(ui, "Enregistrer");
        cancel |= ui.button("Annuler").clicked();
        let name = name.trim().to_owned();
        if keep && !name.is_empty() {
            self.push_undo_snapshot();
            if let Some(class) = self.data.classes.get_mut(index) {
                class.name = name;
            }
            save(&self.data);
            self.classes.renamed = None;
        }
        if cancel {
            self.classes.renamed = None;
        }
    }

    fn confirm_class_delete(&mut self, ctx: &egui::Context) {
        let Some(index) = self.classes.delete_pending else {
            return;
        };
        let Some(class) = self.data.classes.get(index) else {
            self.classes.delete_pending = None;
            return;
        };
        let title = format!("Supprimer «\u{a0}{}\u{a0}» ?", class.name);
        let text = "Ses élèves, ses notes, ses plans et ses QCM seront supprimés avec elle. \
                    Ctrl+Z permet de revenir en arrière.";
        let answer = widgets::confirm(ctx, &title, text, "Supprimer");
        if answer.is_some() {
            self.classes.delete_pending = None;
        }
        if answer != Some(true) {
            return;
        }
        if self.server.is_some() {
            self.toast("Arrêtez d’abord le serveur QCM avant de supprimer une classe.");
            return;
        }
        self.push_undo_snapshot();
        remove_class(&mut self.data, index);
        self.class_changed();
        self.page = Page::Accueil;
        save(&self.data);
        self.toast("Classe supprimée.");
    }
}

/// Fenêtre centrée sous la barre du haut, qu'une croix ferme.
fn window<'a>(title: &'static str, open: &'a mut bool) -> egui::Window<'a> {
    egui::Window::new(title)
        .open(open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, navbar::HEIGHT / 2.0])
}

/// Liste des icônes ; vrai si on vient d'en choisir une autre.
fn icon_choice(ui: &mut egui::Ui, id: impl egui::AsIdSalt, icon: &mut String) -> bool {
    let before = icon.clone();
    egui::ComboBox::from_id_salt(id)
        .width(44.0)
        .selected_text(before.as_str())
        .show_ui(ui, |ui| {
            for option in ICONS {
                ui.selectable_value(icon, option.into(), option);
            }
        });
    *icon != before
}

/// Retire une classe. Celle qui était ouverte le reste ; si c'est elle qu'on
/// retire, la suivante prend sa place.
fn remove_class(data: &mut Data, index: usize) {
    if index >= data.classes.len() {
        return;
    }
    data.classes.remove(index);
    if data.active_class > index {
        data.active_class -= 1;
    }
    let last = data.classes.len().saturating_sub(1);
    data.active_class = data.active_class.min(last);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_after_removing(open: usize, removed: usize) -> (Vec<String>, usize) {
        let mut data = Data {
            classes: ["6e A", "5e B", "4e C"]
                .map(|name| Classroom::new(name.into()))
                .into(),
            active_class: open,
            ..Default::default()
        };
        remove_class(&mut data, removed);
        let names = data.classes.into_iter().map(|c| c.name).collect();
        (names, data.active_class)
    }

    #[test]
    fn la_classe_ouverte_le_reste_quand_une_autre_disparait() {
        assert_eq!(
            open_after_removing(2, 0),
            (vec!["5e B".into(), "4e C".into()], 1)
        );
        assert_eq!(
            open_after_removing(0, 1),
            (vec!["6e A".into(), "4e C".into()], 0)
        );
    }

    #[test]
    fn supprimer_la_classe_ouverte_passe_a_la_suivante() {
        assert_eq!(open_after_removing(1, 1).1, 1);
        assert_eq!(open_after_removing(2, 2).1, 1);
        let mut data = Data {
            classes: vec![Classroom::new("6e A".into())],
            ..Default::default()
        };
        remove_class(&mut data, 0);
        remove_class(&mut data, 0);
        assert_eq!((data.classes.len(), data.active_class), (0, 0));
    }
}
