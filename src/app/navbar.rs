//! Barre du haut : la classe à gauche, les pages au centre, les boutons de la
//! fenêtre à droite. Les pages forment trois groupes ; seul celui de la page
//! ouverte est déplié, les deux autres tiennent en un mot.

use super::*;
use egui::text::LayoutJob;

pub(super) const HEIGHT: f32 = 64.0;
/// Hauteur d'un groupe, et marge de la pastille à l'intérieur.
const GROUP: f32 = 44.0;
const INSET: f32 = 4.0;

struct Entry {
    page: Page,
    label: &'static str,
    /// Libellé quand la fenêtre est étroite.
    short: &'static str,
}

const fn entry(page: Page, label: &'static str, short: &'static str) -> Entry {
    Entry { page, label, short }
}

const GROUPS: [(&str, &[Entry]); 3] = [
    (
        "Classe",
        &[
            entry(Page::Accueil, "Aujourd’hui", "Aujourd’hui"),
            entry(Page::Eleves, "Élèves", "Élèves"),
            entry(Page::Notes, "Carnet de notes", "Carnet"),
            entry(Page::Plan, "Plan de classe", "Plan"),
        ],
    ),
    (
        "En classe",
        &[
            entry(Page::Roulette, "Roulette", "Roulette"),
            entry(Page::Minuteur, "Minuteur", "Minuteur"),
            entry(Page::Banque, "Banque", "Banque"),
            entry(Page::Qcm, "QCM & rallye", "QCM"),
            entry(Page::Bibliotheque, "Bibliothèque", "Bibliothèque"),
        ],
    ),
    (
        "Suivi",
        &[
            entry(Page::Evaluations, "Évaluations nationales", "Nationales"),
            entry(Page::Fluence, "Fluence", "Fluence"),
            entry(Page::Diagnostic, "Diagnostic 6e", "Diagnostic"),
            entry(Page::Reunion, "Réunion parents", "Réunion"),
            entry(Page::Podium, "Podium", "Podium"),
        ],
    ),
];

fn group_of(page: Page) -> usize {
    GROUPS
        .iter()
        .position(|(_, entries)| entries.iter().any(|e| e.page == page))
        .unwrap_or(0)
}

/// Dernière page ouverte de chaque groupe : le rouvrir y ramène.
#[derive(Default)]
pub(crate) struct Nav {
    last: [Option<Page>; GROUPS.len()],
}

/// Trois façons de dessiner les groupes, de la plus aérée à la plus serrée.
struct Density {
    font: f32,
    /// De chaque côté d'une page, d'un titre de groupe ; entre deux groupes.
    pad: f32,
    title_pad: f32,
    gap: f32,
    short: bool,
}

const DENSITIES: [Density; 3] = [
    Density {
        font: 14.5,
        pad: 15.0,
        title_pad: 14.0,
        gap: 10.0,
        short: false,
    },
    Density {
        font: 13.5,
        pad: 11.0,
        title_pad: 10.0,
        gap: 4.0,
        short: false,
    },
    Density {
        font: 13.0,
        pad: 8.0,
        title_pad: 8.0,
        gap: 2.0,
        short: true,
    },
];

/// Largeurs d'un groupe : replié (son titre), déplié (chacune de ses pages).
struct Widths {
    title: f32,
    entries: Vec<f32>,
}

impl Widths {
    /// `open` : 0 replié, 1 déplié, entre les deux pendant l'animation.
    fn at(&self, open: f32) -> f32 {
        egui::lerp(
            self.title..=2.0 * INSET + self.entries.iter().sum::<f32>(),
            open,
        )
    }
}

/// Bord gauche de chaque groupe : l'ensemble est centré sur `center`, décalé
/// au besoin pour rester entre `left` et `right`.
fn place(center: f32, left: f32, right: f32, widths: &[f32], gap: f32) -> Vec<f32> {
    let total = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    let mut x = (center - total / 2.0).min(right - total).max(left);
    widths
        .iter()
        .map(|w| {
            let at = x;
            x += w + gap;
            at
        })
        .collect()
}

/// Le même texte, tous les chiffres à la largeur du zéro : la barre ne bouge
/// pas quand le temps restant défile.
fn steady(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect()
}

/// Un libellé, suivi du temps restant s'il y en a un.
fn job(label: &str, clock: Option<&str>, font: FontId, ink: Color32, accent: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let size = font.size;
    job.append(label, 0.0, egui::TextFormat::simple(font, ink));
    if let Some(clock) = clock {
        job.append(
            clock,
            6.0,
            egui::TextFormat::simple(theme::bold_font(size), accent),
        );
    }
    job
}

impl Entry {
    fn label(&self, short: bool, french: bool) -> &'static str {
        // Sans le module Français, pas de rallye lecture : des QCM.
        if short || (self.page == Page::Qcm && !french) {
            self.short
        } else {
            self.label
        }
    }
}

/// La page a-t-elle sa place dans la barre ? L'évaluation diagnostique
/// n'existe que pour les classes de 6e.
fn visible(page: Page, french: bool, sixth: bool) -> bool {
    (french || !page.is_french()) && (page != Page::Diagnostic || sixth)
}

impl ClasseFacileApp {
    /// La barre du haut, puis les bords de la fenêtre. Pendant la projection
    /// du minuteur, tout s'efface.
    pub(crate) fn top_bar(&mut self, root_ui: &mut egui::Ui) {
        if self.timer.projection && self.page == Page::Minuteur {
            return;
        }
        let dark = self.dark_theme;
        egui::Panel::top("top_bar")
            .exact_size(HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::canvas(dark)))
            .show(root_ui, |ui| {
                let bar = ui.max_rect();
                #[cfg(target_os = "linux")]
                let controls = titlebar::controls(ui, bar);
                #[cfg(not(target_os = "linux"))]
                let controls = 0.0;
                let left = self.class_switcher(ui, bar);
                let gear = egui::Rect::from_center_size(
                    Pos2::new(bar.right() - controls - 26.0, bar.center().y),
                    Vec2::splat(36.0),
                );
                self.settings_button(ui, gear);
                self.page_groups(ui, bar, left + 8.0, gear.left() - 8.0);
            });
        #[cfg(target_os = "linux")]
        titlebar::edges(root_ui);
    }

    /// Roue dentée : ouvre ou ferme les Paramètres.
    fn settings_button(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let dark = ui.visuals().dark_mode;
        let response = ui
            .interact(rect, ui.id().with("settings"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Paramètres");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Paramètres")
        });
        if response.clicked() {
            self.settings_open = !self.settings_open;
        }
        let lit = response.hovered() || response.has_focus();
        if lit {
            ui.painter()
                .circle_filled(rect.center(), 18.0, theme::control_fill(dark));
        }
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
            Icon::Settings,
            if self.settings_open {
                theme::accent_text(dark)
            } else if lit {
                theme::text(dark)
            } else {
                theme::muted(dark)
            },
        );
    }

    /// Les trois groupes de pages, celui de la page ouverte déplié.
    fn page_groups(&mut self, ui: &mut egui::Ui, bar: egui::Rect, left: f32, right: f32) {
        let dark = ui.visuals().dark_mode;
        let id = ui.id().with("nav");
        let sixth = self.is_sixth_grade();
        let french = self.data.french;
        let clock = self.timer.is_running().then(|| self.timer.clock());
        let clock = clock.as_deref();
        let steady_clock = clock.map(steady);
        let groups: Vec<(&str, Vec<&Entry>)> = GROUPS
            .iter()
            .map(|(title, entries)| {
                let shown = entries
                    .iter()
                    .filter(|e| visible(e.page, french, sixth))
                    .collect();
                (*title, shown)
            })
            .collect();
        let open = group_of(self.page);
        self.nav.last[open] = Some(self.page);

        let clock_of = |page: Page| (page == Page::Minuteur).then_some(clock).flatten();
        let measure = |density: &Density, label: &str, with_clock: bool, pad: f32| {
            let text = job(
                label,
                steady_clock.as_deref().filter(|_| with_clock),
                theme::bold_font(density.font),
                Color32::PLACEHOLDER,
                Color32::PLACEHOLDER,
            );
            ui.painter().layout_job(text).size().x + 2.0 * pad
        };
        let widths_at = |density: &Density| -> Vec<Widths> {
            groups
                .iter()
                .enumerate()
                .map(|(g, (title, entries))| Widths {
                    title: measure(density, title, g == 1, density.title_pad),
                    entries: entries
                        .iter()
                        .map(|e| {
                            let label = e.label(density.short, french);
                            measure(density, label, e.page == Page::Minuteur, density.pad)
                        })
                        .collect(),
                })
                .collect()
        };
        let total = |density: &Density, widths: &[Widths]| {
            widths
                .iter()
                .enumerate()
                .map(|(g, w)| w.at(f32::from(u8::from(g == open))))
                .sum::<f32>()
                + density.gap * (widths.len() - 1) as f32
        };
        let (density, widths) = DENSITIES
            .iter()
            .map(|d| (d, widths_at(d)))
            .find(|(d, w)| d.short || total(d, w) <= right - left)
            .unwrap_or_else(|| (&DENSITIES[2], widths_at(&DENSITIES[2])));

        // Un groupe se déplie pendant que l'autre se replie : la largeur de
        // chacun glisse, et l'ensemble reste centré.
        let openness: Vec<f32> = (0..groups.len())
            .map(|g| {
                ui.ctx().animate_bool_with_time_and_easing(
                    id.with(("open", g)),
                    g == open,
                    theme::motion(0.24),
                    egui::emath::easing::cubic_in_out,
                )
            })
            .collect();
        let current: Vec<f32> = widths
            .iter()
            .zip(&openness)
            .map(|(w, t)| w.at(*t))
            .collect();
        let lefts = place(bar.center().x, left, right, &current, density.gap);

        let mut go = None;
        for (g, (title, entries)) in groups.iter().enumerate() {
            let t = openness[g];
            let rect = egui::Rect::from_min_size(
                Pos2::new(lefts[g], bar.center().y - GROUP / 2.0),
                Vec2::new(current[g], GROUP),
            );
            if g != open {
                let response = ui
                    .interact(rect, id.with(("group", g)), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *title)
                });
                if response.clicked() {
                    go = self.nav.last[g]
                        .filter(|p| entries.iter().any(|e| e.page == *p))
                        .or(entries.first().map(|e| e.page));
                }
                focus_ring(ui, &response, rect, GROUP / 2.0);
                let mut painter = ui.painter().with_clip_rect(rect.expand(2.0));
                painter.multiply_opacity(1.0 - t);
                let ink = if response.hovered() {
                    theme::text(dark)
                } else {
                    theme::muted(dark)
                };
                let text = job(
                    title,
                    clock.filter(|_| g == 1),
                    FontId::proportional(density.font),
                    ink,
                    theme::accent_text(dark),
                );
                let galley = painter.layout_job(text);
                painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
            }
            if t <= 0.0 {
                continue;
            }
            // Le groupe déplié : une piste grise, la page ouverte en pastille.
            let mut painter = ui.painter().with_clip_rect(rect);
            painter.multiply_opacity(t);
            painter.rect_filled(rect, GROUP / 2.0, theme::control_fill(dark));
            let mut x = INSET;
            let places: Vec<(f32, f32)> = widths[g]
                .entries
                .iter()
                .map(|w| {
                    let at = x;
                    x += w;
                    (at, *w)
                })
                .collect();
            let row = |at: f32, width: f32| {
                egui::Rect::from_min_size(
                    rect.min + Vec2::new(at, INSET),
                    Vec2::new(width, GROUP - 2.0 * INSET),
                )
            };
            let shown = if g == open {
                Some(self.page)
            } else {
                self.nav.last[g]
            };
            if let Some(k) = entries.iter().position(|e| Some(e.page) == shown) {
                let slide = |name: &str, value: f32| {
                    ui.ctx()
                        .animate_value_with_time(id.with((name, g)), value, theme::motion(0.2))
                };
                let pill = row(slide("x", places[k].0), slide("w", places[k].1));
                let radius = pill.height() / 2.0;
                painter.add(theme::pill_shadow().as_shape(pill, radius));
                painter.rect_filled(pill, radius, theme::pill(dark));
            }
            for (k, e) in entries.iter().enumerate() {
                let cell = row(places[k].0, places[k].1);
                let label = e.label(density.short, french);
                let on = Some(e.page) == shown;
                let mut ink = theme::mix(theme::text(dark), theme::muted(dark), 0.3);
                if g == open {
                    let mut response =
                        ui.interact(cell, id.with(("page", e.page as u8)), egui::Sense::click());
                    let full = e.label(false, french);
                    if label != full {
                        response = response.on_hover_text(full);
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            on,
                            full,
                        )
                    });
                    if response.clicked() {
                        go = Some(e.page);
                    }
                    if response.hovered() && !on {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        ink = theme::text(dark);
                    }
                    focus_ring(ui, &response, cell, cell.height() / 2.0);
                }
                let font = if on {
                    ink = theme::text(dark);
                    theme::bold_font(density.font)
                } else {
                    FontId::proportional(density.font)
                };
                let text = job(label, clock_of(e.page), font, ink, theme::accent_text(dark));
                let galley = painter.layout_job(text);
                painter.galley(cell.center() - galley.size() / 2.0, galley, ink);
            }
        }
        if let Some(page) = go {
            self.page = page;
        }
    }

    /// La classe ouverte et son menu : changer de classe, en créer une, gérer
    /// les classes, annuler et rétablir. Rend le bord droit du bouton.
    fn class_switcher(&mut self, ui: &mut egui::Ui, bar: egui::Rect) -> f32 {
        let dark = ui.visuals().dark_mode;
        let name = self
            .current()
            .map_or_else(|| "Aucune classe".to_owned(), |c| c.name.clone());
        let mut text =
            LayoutJob::simple_singleline(name.clone(), theme::bold_font(16.0), theme::text(dark));
        text.wrap = egui::text::TextWrapping::truncate_at_width(150.0);
        let galley = ui.painter().layout_job(text);
        let rect = egui::Rect::from_min_size(
            Pos2::new(bar.left() + 14.0, bar.center().y - GROUP / 2.0),
            Vec2::new(galley.size().x + 14.0 + 6.0 + 16.0 + 12.0, GROUP),
        );
        let response = ui
            .interact(rect, ui.id().with("class"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Classe : {name}"))
        });
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        if response.hovered() || open {
            ui.painter()
                .rect_filled(rect, GROUP / 2.0, theme::control_fill(dark));
        }
        focus_ring(ui, &response, rect, GROUP / 2.0);
        let end = rect.left() + 14.0 + galley.size().x;
        ui.painter().galley(
            Pos2::new(rect.left() + 14.0, rect.center().y - galley.size().y / 2.0),
            galley,
            theme::text(dark),
        );
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(
                Pos2::new(end + 14.0, rect.center().y + 0.5),
                Vec2::splat(16.0),
            ),
            Icon::ChevronDown,
            theme::text(dark),
        );

        let mut chosen = None;
        let (mut undo, mut redo) = (false, false);
        widgets::menu(&response, 260.0, |ui| {
            for (index, class) in self.data.classes.iter().enumerate() {
                let count = class.students.len();
                let row = egui::Button::selectable(
                    index == self.data.active_class,
                    format!("{}  {}", class.icon, class.name),
                )
                .shortcut_text(format!("{count} élève{}", if count > 1 { "s" } else { "" }));
                if ui.add(row).clicked() {
                    chosen = Some(index);
                }
            }
            if !self.data.classes.is_empty() {
                ui.separator();
            }
            if ui.button("Nouvelle classe…").clicked() {
                self.classes.open_new();
            }
            if ui.button("Gérer les classes…").clicked() {
                self.classes.open_manager();
            }
            if ui.button("Liste du collège…").clicked() {
                self.open_roster();
            }
            ui.separator();
            undo = ui
                .add_enabled(
                    !self.undo_stack.is_empty(),
                    egui::Button::new("Annuler").shortcut_text("Ctrl+Z"),
                )
                .clicked();
            redo = ui
                .add_enabled(
                    !self.redo_stack.is_empty(),
                    egui::Button::new("Rétablir").shortcut_text("Ctrl+Y"),
                )
                .clicked();
        });
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if let Some(active) = chosen.filter(|index| *index != self.data.active_class) {
            if self.server.is_some() {
                self.toast("Fermez d’abord la session QCM réseau avant de changer de classe.");
            } else {
                self.push_undo_snapshot();
                self.data.active_class = active;
                self.class_changed();
                self.page = Page::Accueil;
                save(&self.data);
            }
        }
        rect.right()
    }
}

/// Contour d'accent autour de l'élément choisi au clavier (Tab).
fn focus_ring(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(2.0, theme::accent(ui.visuals().dark_mode)),
            egui::StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groupes_centres_puis_decales_faute_de_place() {
        // Centrés : 300 de large autour de 500.
        assert_eq!(
            place(500.0, 100.0, 900.0, &[100.0, 150.0, 30.0], 10.0),
            vec![350.0, 460.0, 620.0]
        );
        // Trop à droite : on recule jusqu'à finir au bord des boutons.
        assert_eq!(place(500.0, 100.0, 600.0, &[300.0], 0.0), vec![300.0]);
        // Rien ne tient : le nom de la classe n'est jamais recouvert.
        assert_eq!(place(200.0, 150.0, 300.0, &[400.0], 0.0), vec![150.0]);
    }

    #[test]
    fn chaque_page_est_dans_un_seul_groupe() {
        let pages: Vec<u8> = GROUPS
            .iter()
            .flat_map(|(_, entries)| entries.iter().map(|e| e.page as u8))
            .collect();
        let mut unique = pages.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), pages.len());
        assert_eq!(
            pages.len(),
            Page::Podium as usize + 1,
            "aucune page oubliée"
        );
        assert_eq!(group_of(Page::Minuteur), 1);
        assert_eq!(group_of(Page::Reunion), 2);
    }

    #[test]
    fn sans_module_francais_les_autres_outils_restent() {
        let shown = |french| -> Vec<&str> {
            GROUPS
                .iter()
                .flat_map(|(_, entries)| entries.iter())
                .filter(|e| visible(e.page, french, true))
                .map(|e| e.label(false, french))
                .collect()
        };
        assert_eq!(
            shown(false),
            [
                "Aujourd’hui",
                "Élèves",
                "Carnet de notes",
                "Plan de classe",
                "Roulette",
                "Minuteur",
                "Banque",
                "QCM",
                "Réunion parents",
                "Podium"
            ]
        );
        assert_eq!(shown(true).len(), 14);
        assert!(shown(true).contains(&"QCM & rallye"));
    }

    #[test]
    fn le_temps_restant_ne_fait_pas_bouger_la_barre() {
        assert_eq!(steady("4:11"), steady("4:58"));
        assert_ne!(steady("9:59"), steady("10:00"));
    }
}
