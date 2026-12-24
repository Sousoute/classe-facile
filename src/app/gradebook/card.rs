//! Fiche d'une évaluation : nom, date, coefficient, barème, période. Elle
//! s'ouvre sous l'en-tête cliqué et s'applique aussitôt : la colonne Moyenne
//! se recalcule pendant qu'on tape. La même fiche crée une évaluation.

use super::*;

const WIDTH: f32 = 284.0;
/// Marge intérieure de la fiche.
const MARGIN: i8 = 18;
/// Coefficients courants, à un clic.
const COEFFICIENTS: [&str; 5] = ["0,5", "1", "2", "3", "4"];
/// Case d'un jour du calendrier.
const DAY: Vec2 = Vec2::new(WIDTH / 7.0, 26.0);

pub(super) struct Card {
    /// Évaluation modifiée ; `None` : évaluation à créer.
    grade: Option<usize>,
    form: grading::Form,
    /// Grille choisie pour l'évaluation à créer.
    rubric: Option<usize>,
    /// Champ qui prend le curseur à la prochaine image.
    focus: Option<Field>,
    /// Mois montré par le calendrier, s'il est ouvert.
    month: Option<(i64, i64)>,
    /// En-tête ou bouton cliqué, sous lequel la fiche se place.
    anchor: egui::Rect,
    /// Champ sur lequel elle a été ouverte.
    opened_on: Field,
    /// Première image : le clic qui vient de l'ouvrir ne la referme pas.
    fresh: bool,
    /// L'instantané qui permet d'annuler est déjà pris pour cette fiche.
    recorded: bool,
    /// L'évaluation a changé depuis le dernier enregistrement sur le disque.
    dirty: bool,
    /// Dernière saisie refusée : champ et explication.
    error: Option<(Field, String)>,
}

impl Card {
    pub(super) fn edits(&self, grade: usize) -> bool {
        self.grade == Some(grade)
    }
}

/// Ce que demande la fiche en fin d'image.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Close,
    Create,
    Sort,
    Pronote,
    Evaluate,
    Delete,
}

impl ClasseFacileApp {
    /// Ouvre la fiche d'une évaluation (ou d'une nouvelle) sous `anchor`, le
    /// curseur dans `field`.
    pub(super) fn open_card(&mut self, grade: Option<usize>, field: Field, anchor: egui::Rect) {
        // Un second clic au même endroit referme la fiche. L'appui vient de le
        // faire, sauf s'il arrive dans la même image que le relâchement (pavé
        // tactile).
        if self.sheet.dismissed.take() == Some((grade, field)) {
            return;
        }
        if let Some(mut card) = self.sheet.card.take() {
            self.leave_card(&mut card);
            if (card.grade, card.opened_on) == (grade, field) {
                return;
            }
        }
        // La fiche prend le clavier : la case ouverte est enregistrée d'abord.
        self.commit_cell();
        self.sheet.edit = None;
        let today = today();
        let form = match grade {
            Some(index) => {
                let Some(grade) = self.current().and_then(|c| c.grades.get(index)) else {
                    return;
                };
                grading::Form::of(grade)
            }
            None => self.sheet.parked.take().unwrap_or_else(|| grading::Form {
                date: dates::write(today),
                coefficient: "1".into(),
                max: "20".into(),
                period: self.period_for_new_grade(),
                ..Default::default()
            }),
        };
        let shown = dates::read(&form.date, today).unwrap_or(today);
        self.sheet.card = Some(Card {
            grade,
            form,
            rubric: None,
            focus: Some(field),
            month: (field == Field::Date).then(|| dates::year_month(shown)),
            anchor,
            opened_on: field,
            fresh: true,
            recorded: false,
            dirty: false,
            error: None,
        });
    }

    /// « Ajouter une évaluation », ouvert sous son bouton.
    pub(crate) fn open_new_grade(&mut self, anchor: egui::Rect) {
        self.open_card(None, Field::Title, anchor);
    }

    /// Dessine la fiche ouverte, au-dessus de la page.
    pub(crate) fn evaluation_card(&mut self, ctx: &egui::Context) -> SheetRequests {
        let mut requests = SheetRequests::default();
        let released = !ctx.input(|i| i.pointer.any_down());
        let Some(mut card) = self.sheet.card.take() else {
            if released {
                self.sheet.dismissed = None;
            }
            return requests;
        };
        let rubric = match card.grade {
            Some(index) => match self.current().and_then(|c| c.grades.get(index)) {
                Some(grade) => grade.rubric.is_some(),
                None => return requests,
            },
            None => false,
        };
        let window = ctx.content_rect().shrink(10.0);
        let at = place(card.grade.is_some(), card.anchor, window);
        let mut ask = None;
        let area = egui::Area::new(egui::Id::new("evaluation_card"))
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain_to(window)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .corner_radius(14)
                    .inner_margin(MARGIN)
                    .show(ui, |ui| {
                        ui.set_width(WIDTH);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ask = self.card_content(ui, &mut card, rubric);
                    });
            });

        let pressed = ctx
            .input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()))
            .flatten()
            .filter(|_| !std::mem::take(&mut card.fresh));
        if pressed.is_some_and(|p| !area.response.rect.contains(p))
            && !egui::Popup::is_any_open(ctx)
        {
            ask = ask.or(Some(Ask::Close));
            self.sheet.dismissed = Some((card.grade, card.opened_on));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            ask = Some(Ask::Close);
        }
        if ask.is_some() {
            self.leave_card(&mut card);
        }
        match (ask, card.grade) {
            (None, _) => self.sheet.card = Some(card),
            (Some(Ask::Create), _) => self.create_grade(card),
            (Some(Ask::Close), None) => {
                if !card.form.title.trim().is_empty() {
                    self.sheet.parked = Some(card.form);
                }
            }
            (Some(Ask::Close), Some(_)) | (Some(_), None) => {}
            (Some(Ask::Sort), Some(index)) => {
                self.sheet.sort = sheet::toggle(self.sheet.sort, SheetSort::Column(index));
            }
            (Some(Ask::Pronote), Some(index)) => requests.pronote = Some(index),
            (Some(Ask::Evaluate), Some(index)) => requests.eval = Some((index, None)),
            (Some(Ask::Delete), Some(index)) => requests.delete = Some(index),
        }
        requests
    }

    /// La fiche se ferme : ce qui a changé s'écrit sur le disque, et une saisie
    /// refusée ne disparaît pas sans rien dire.
    fn leave_card(&mut self, card: &mut Card) {
        if std::mem::take(&mut card.dirty) {
            save(&self.data);
        }
        let Some(grade) = card
            .grade
            .and_then(|i| self.current().and_then(|c| c.grades.get(i)))
        else {
            return;
        };
        if let Err(message) = card.form.apply_all(&mut grade.clone(), today()) {
            self.toast(message);
        }
    }

    fn card_content(&mut self, ui: &mut egui::Ui, card: &mut Card, rubric: bool) -> Option<Ask> {
        let dark = ui.visuals().dark_mode;
        let periods = self
            .current()
            .map(|c| c.periods.clone())
            .unwrap_or_default();
        let mut ask = None;
        let mut enter = false;

        // Le nom, écrit comme un titre.
        let title = field(ui, card, Field::Title, WIDTH, "Nom de l’évaluation", 17.0);
        enter |= self.after_field(ui, card, Field::Title, &title);

        // La date : le calendrier s'ouvre avec le champ.
        label(ui, "Date");
        let mut picked = None;
        ui.horizontal(|ui| {
            let date = field(ui, card, Field::Date, 116.0, "JJ/MM/AAAA", 14.0);
            if date.gained_focus() && card.month.is_none() {
                let shown = dates::read(&card.form.date, today()).unwrap_or(today());
                card.month = Some(dates::year_month(shown));
            }
            enter |= self.after_field(ui, card, Field::Date, &date);
            if Self::quiet_button(ui, "Aujourd’hui") {
                picked = Some(today());
            }
        });
        if let Some(month) = &mut card.month {
            let chosen = dates::read(&card.form.date, today());
            picked = calendar(ui, month, chosen).or(picked);
        }
        if let Some(day) = picked {
            card.form.date = dates::write(day);
            if card.month.is_some() {
                card.month = Some(dates::year_month(day));
            }
            self.apply_field(card, Field::Date);
        }

        // Le coefficient : les plus courants à un clic, les autres au clavier.
        label(ui, "Coefficient");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let coefficient = field(ui, card, Field::Coefficient, 57.0, "1", 14.0);
            enter |= self.after_field(ui, card, Field::Coefficient, &coefficient);
            let current = COEFFICIENTS
                .iter()
                .position(|c| *c == card.form.coefficient.trim())
                .unwrap_or(usize::MAX);
            if let Some(k) = widgets::segmented(ui, &COEFFICIENTS, current) {
                card.form.coefficient = COEFFICIENTS[k].into();
                self.apply_field(card, Field::Coefficient);
            }
        });

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.vertical(|ui| {
                label(ui, "Noté sur");
                let max = field(ui, card, Field::Max, 56.0, "20", 14.0);
                enter |= self.after_field(ui, card, Field::Max, &max);
            });
            ui.vertical(|ui| {
                label(ui, "Période");
                let width = ui.available_width();
                if period_combo(ui, "card_period", &mut card.form.period, &periods, width) {
                    self.apply_field(card, Field::Period);
                }
            });
        });

        if let Some((_, message)) = &card.error {
            ui.label(RichText::new(message).size(13.0).color(theme::urgent(dark)));
        }
        if card.grade.is_none() {
            label(ui, "Notation");
            self.rubric_choice(ui, &mut card.rubric);
            ui.add_space(6.0);
            let text = if card.rubric.is_some() {
                "Créer et évaluer avec la grille"
            } else {
                "Créer et saisir les notes"
            };
            if widgets::filled_button(ui, text, Some(WIDTH), 40.0).clicked() || enter {
                return Some(Ask::Create);
            }
            return None;
        }

        ui.add_space(4.0);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let mut link = |ui: &mut egui::Ui, text: &str, tip: &str, wanted: Ask| {
                let color = if wanted == Ask::Delete {
                    theme::urgent(dark)
                } else {
                    theme::text(dark)
                };
                let button =
                    egui::Button::new(RichText::new(text).color(color)).frame_when_inactive(false);
                if ui.add(button).on_hover_text(tip).clicked() {
                    ask = Some(wanted);
                }
            };
            ui.spacing_mut().button_padding.x = 8.0;
            if rubric {
                link(
                    ui,
                    "Évaluer",
                    "Cocher la grille, élève par élève",
                    Ask::Evaluate,
                );
            }
            link(ui, "Trier", "Ranger la classe selon ces notes", Ask::Sort);
            link(
                ui,
                "Pronote…",
                "Copier ces notes pour Pronote",
                Ask::Pronote,
            );
            link(
                ui,
                "Supprimer…",
                "Supprimer l’évaluation et ses notes",
                Ask::Delete,
            );
        });
        ask.or(enter.then_some(Ask::Close))
    }

    /// Suite d'une saisie : appliquée dès qu'elle est valable ; en quittant le
    /// champ, une saisie refusée s'explique. Vrai si Entrée vient d'être tapée.
    fn after_field(
        &mut self,
        ui: &egui::Ui,
        card: &mut Card,
        field: Field,
        response: &egui::Response,
    ) -> bool {
        if response.changed() {
            // On ne réécrit ni ne critique ce qui est en train d'être tapé.
            let shown = card.form.clone();
            self.apply_field(card, field);
            card.error = None;
            card.form = shown;
            if field == Field::Date
                && let Some(day) = dates::read(&card.form.date, today())
                && card.month.is_some()
            {
                card.month = Some(dates::year_month(day));
            }
        }
        if !response.lost_focus() {
            return false;
        }
        self.apply_field(card, field);
        if std::mem::take(&mut card.dirty) {
            save(&self.data);
        }
        ui.input(|i| i.key_pressed(egui::Key::Enter)) && card.error.is_none()
    }

    /// Reporte un champ de la fiche dans l'évaluation. Une évaluation à créer
    /// est seulement vérifiée.
    fn apply_field(&mut self, card: &mut Card, field: Field) {
        let today = today();
        let before = match card.grade {
            Some(index) => self.current().and_then(|c| c.grades.get(index)).cloned(),
            None => None,
        };
        let mut grade = before.clone().unwrap_or_default();
        // Un nom vide n'est pas une erreur tant que l'évaluation n'existe pas.
        if card.grade.is_none() && field == Field::Title {
            return;
        }
        match card.form.apply(field, &mut grade, today) {
            Err(message) => {
                card.error = Some((field, message));
                return;
            }
            Ok(()) => {
                if card.error.as_ref().is_some_and(|e| e.0 == field) {
                    card.error = None;
                }
            }
        }
        let written = grading::Form::of(&grade);
        match field {
            Field::Title => card.form.title = written.title.clone(),
            Field::Date => card.form.date = written.date.clone(),
            Field::Coefficient => card.form.coefficient = written.coefficient.clone(),
            Field::Max => card.form.max = written.max.clone(),
            Field::Period => {}
        }
        let (Some(index), Some(before)) = (card.grade, before) else {
            return;
        };
        if written == grading::Form::of(&before) {
            return;
        }
        if !card.recorded {
            self.push_undo_snapshot();
            card.recorded = true;
        }
        let moved = field == Field::Period && self.selected_period != ALL_TABS;
        if moved && grade.period != self.selected_period {
            self.toast(format!("Évaluation rangée dans « {} ».", grade.period));
        }
        if let Some(slot) = self.current_mut().and_then(|c| c.grades.get_mut(index)) {
            *slot = grade;
        }
        card.dirty = true;
    }

    /// Crée l'évaluation de la fiche, puis ouvre sa première case.
    fn create_grade(&mut self, mut card: Card) {
        let rubric = card.rubric.and_then(|i| self.data.rubrics.get(i)).cloned();
        if let Some(rubric) = &rubric
            && card.form.title.trim().is_empty()
        {
            card.form.title = rubric.name.clone();
        }
        let mut grade = match card.form.create(today()) {
            Ok(grade) => grade,
            Err(message) => {
                card.error = Some((Field::Title, message));
                card.focus = Some(Field::Title);
                self.sheet.card = Some(card);
                return;
            }
        };
        grade.rubric = rubric;
        let period = grade.period.clone();
        self.push_undo_snapshot();
        let Some(class) = self.current_mut() else {
            return;
        };
        class.grades.push(grade);
        let index = class.grades.len() - 1;
        save(&self.data);
        self.grades.period_chosen(&period);
        if self.selected_period != ALL_TABS {
            self.selected_period = period;
        }
        self.start_marking(index);
    }

    /// Prépare la saisie des notes d'une évaluation : sa grille si elle en a
    /// une, sinon sa première case vide.
    pub(crate) fn start_marking(&mut self, index: usize) {
        let graded = self
            .current()
            .and_then(|c| c.grades.get(index))
            .is_some_and(|g| g.rubric.is_some());
        if graded {
            self.open_rubric_eval(index, None);
        } else if self.gradebook_compact {
            self.begin_edit_grade(index);
        } else {
            self.sheet.start_at = Some(index);
        }
    }

    /// Choix entre la saisie des notes et une grille de critères.
    fn rubric_choice(&mut self, ui: &mut egui::Ui, rubric: &mut Option<usize>) {
        *rubric = rubric.filter(|i| *i < self.data.rubrics.len());
        egui::ComboBox::from_id_salt("new_grade_rubric")
            .width(WIDTH)
            .truncate()
            .selected_text(match *rubric {
                Some(i) => format!("Grille : {}", self.data.rubrics[i].name),
                None => "Notes saisies au clavier".into(),
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(rubric, None, "Notes saisies au clavier");
                for (i, r) in self.data.rubrics.iter().enumerate() {
                    ui.selectable_value(rubric, Some(i), format!("Grille : {}", r.name));
                }
            });
    }
}

/// Où poser la fiche. Celle d'une évaluation se met à côté de sa colonne, de
/// préférence à gauche : l'en-tête, les notes et la moyenne restent visibles.
/// Une évaluation à créer s'ouvre sous son bouton.
fn place(existing: bool, anchor: egui::Rect, window: egui::Rect) -> Pos2 {
    let width = WIDTH + 2.0 * f32::from(MARGIN);
    if !existing {
        return Pos2::new(anchor.right() - width, anchor.bottom() + 8.0);
    }
    let left = anchor.left() - width - 4.0;
    let x = if left >= window.left() {
        left
    } else {
        anchor.right() + 4.0
    };
    Pos2::new(x, anchor.top())
}

/// Libellé d'un champ.
fn label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text)
            .size(13.0)
            .color(theme::muted(ui.visuals().dark_mode)),
    );
}

/// Champ de la fiche. S'il doit prendre le curseur, tout y est sélectionné :
/// on tape directement la nouvelle valeur.
fn field(
    ui: &mut egui::Ui,
    card: &mut Card,
    which: Field,
    width: f32,
    hint: &str,
    size: f32,
) -> egui::Response {
    let refused = card.error.as_ref().is_some_and(|e| e.0 == which);
    let text = match which {
        Field::Title => &mut card.form.title,
        Field::Date => &mut card.form.date,
        Field::Coefficient => &mut card.form.coefficient,
        Field::Max | Field::Period => &mut card.form.max,
    };
    let font = if which == Field::Title {
        theme::bold_font(size)
    } else {
        FontId::proportional(size)
    };
    let mut output = egui::TextEdit::singleline(text)
        .id(egui::Id::new(("grade_card", card.grade, which)))
        .font(font)
        .hint_text(hint)
        .desired_width(width)
        .margin(widgets::FIELD)
        .show(ui);
    let len = text.chars().count();
    if card.focus == Some(which) {
        card.focus = None;
        output.response.request_focus();
        widgets::select_all(ui.ctx(), &mut output, len);
    }
    if refused {
        ui.painter().rect_stroke(
            output.response.rect,
            8.0,
            Stroke::new(1.5, theme::urgent(ui.visuals().dark_mode)),
            egui::StrokeKind::Inside,
        );
    }
    output.response.response
}

/// Un mois, du lundi au dimanche. Rend le jour cliqué.
fn calendar(
    ui: &mut egui::Ui,
    month: &mut (i64, i64),
    chosen: Option<dates::Day>,
) -> Option<dates::Day> {
    let dark = ui.visuals().dark_mode;
    let (text, muted) = (theme::text(dark), theme::muted(dark));
    // Six semaines au plus : la fiche garde sa hauteur d'un mois à l'autre.
    let (area, _) =
        ui.allocate_exact_size(Vec2::new(WIDTH, 32.0 + 7.0 * DAY.y), egui::Sense::hover());
    let id = ui.id().with("calendar");
    let painter = ui.painter_at(area);
    // À la souris seulement : au clavier la date se tape, et Tab passerait par
    // les trente jours du mois.
    let button = |rect: egui::Rect, key: egui::Id, name: String| {
        let response = ui
            .interact(rect, key, egui::Sense::CLICK)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone())
        });
        if response.hovered() {
            painter.circle_filled(rect.center(), 14.0, theme::control_fill(dark));
        }
        response.clicked()
    };

    painter.text(
        Pos2::new(area.center().x, area.top() + 16.0),
        egui::Align2::CENTER_CENTER,
        dates::month_title(*month),
        theme::bold_font(14.0),
        text,
    );
    for (delta, x, icon, name) in [
        (
            -1,
            area.left() + DAY.x / 2.0,
            Icon::ChevronLeft,
            "Mois précédent",
        ),
        (
            1,
            area.right() - DAY.x / 2.0,
            Icon::ChevronRight,
            "Mois suivant",
        ),
    ] {
        let rect =
            egui::Rect::from_center_size(Pos2::new(x, area.top() + 16.0), Vec2::new(DAY.x, 32.0));
        if button(rect, id.with(delta), name.to_owned()) {
            *month = dates::month_after(*month, delta);
        }
        let glyph = egui::Rect::from_center_size(rect.center(), Vec2::splat(16.0));
        icons::paint(&painter, glyph, icon, text);
    }

    let cell = |row: usize, column: usize| {
        egui::Rect::from_min_size(
            area.min + Vec2::new(column as f32 * DAY.x, 32.0 + row as f32 * DAY.y),
            DAY,
        )
    };
    for (column, name) in ["lu", "ma", "me", "je", "ve", "sa", "di"]
        .iter()
        .enumerate()
    {
        painter.text(
            cell(0, column).center(),
            egui::Align2::CENTER_CENTER,
            name,
            FontId::proportional(12.0),
            muted,
        );
    }
    let today = today();
    let mut picked = None;
    for (row, week) in dates::weeks(*month).iter().enumerate() {
        for (column, day) in week.iter().enumerate() {
            let Some(day) = *day else { continue };
            let rect = cell(row + 1, column);
            let written = dates::write(day);
            if button(rect, id.with(("day", day)), written.clone()) {
                picked = Some(day);
            }
            let on = chosen == Some(day);
            if on {
                painter.circle_filled(rect.center(), 14.0, theme::accent(dark));
            }
            let (font, ink) = match () {
                () if on => (theme::bold_font(14.0), theme::on_accent(dark)),
                () if day == today => (theme::bold_font(14.0), theme::accent_text(dark)),
                () if column >= 5 => (FontId::proportional(14.0), muted),
                () => (FontId::proportional(14.0), text),
            };
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                written[..2].trim_start_matches('0'),
                font,
                ink,
            );
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fiche_laisse_voir_sa_colonne() {
        let window = egui::Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(1170.0, 750.0));
        let width = WIDTH + 2.0 * f32::from(MARGIN);
        let column =
            |left: f32| egui::Rect::from_min_size(Pos2::new(left, 160.0), Vec2::new(134.0, 82.0));
        // De la place à gauche : la colonne et la moyenne se voient.
        let at = place(true, column(810.0), window);
        assert!(at.x >= window.left() && at.x + width < 810.0);
        assert_eq!(at.y, 160.0);
        // Première colonne d'un carnet chargé : à droite.
        let at = place(true, column(222.0), window);
        assert!(at.x > 222.0 + 134.0);
        // Nouvelle évaluation : sous le bouton, alignée sur lui.
        let button = egui::Rect::from_min_max(Pos2::new(897.0, 100.0), Pos2::new(1060.0, 132.0));
        let at = place(false, button, window);
        assert_eq!((at.x + width, at.y), (1060.0, 140.0));
    }
}
