//! Dessin du tableau : les élèves et leur moyenne restent en place, les
//! évaluations défilent entre les deux. Des filets, pas de cases : on lit des
//! lignes.

use super::*;
use std::sync::Arc;

/// Tranche horizontale du tableau : `y`, `height`, sur la largeur de `part`.
fn band(part: egui::Rect, y: f32, height: f32) -> egui::Rect {
    egui::Rect::from_min_size(Pos2::new(part.left(), y), Vec2::new(part.width(), height))
}

/// Milieu de la ligne `k` de l'en-tête (date, coefficient…).
fn detail_y(view: &View, head: egui::Rect, k: usize) -> f32 {
    head.top() + view.title + LINE * (k as f32 + 0.5) + 1.0
}

/// Fond, filet et éclairage d'une ligne d'élève.
fn row_ground(ui: &egui::Ui, painter: &egui::Painter, rect: egui::Rect, hovered: bool) {
    let dark = ui.visuals().dark_mode;
    if hovered {
        painter.rect_filled(rect, 0.0, theme::subtle_fill(dark));
    }
    painter.hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, theme::border(dark)),
    );
}

/// Fond opaque de l'en-tête ou de la ligne de la classe, qui passent devant
/// les lignes quand la page défile. Il retient aussi les clics.
fn cover(ui: &egui::Ui, painter: &egui::Painter, rect: egui::Rect, name: &str) -> egui::Response {
    painter.rect_filled(rect, 0.0, theme::canvas(ui.visuals().dark_mode));
    ui.interact(rect, ui.id().with(name), egui::Sense::click())
}

/// Filet sous l'en-tête : celui de la première ligne, qu'il remplace quand les
/// lignes passent dessous.
fn head_line(painter: &egui::Painter, head: egui::Rect, dark: bool) {
    painter.hline(
        head.x_range(),
        head.bottom() + 0.5,
        Stroke::new(1.0, theme::border(dark)),
    );
}

impl ClasseFacileApp {
    /// Partie figée à gauche : les élèves.
    pub(super) fn names_part(&mut self, ui: &mut egui::Ui, view: &View, place: &Place) {
        let dark = ui.visuals().dark_mode;
        let (part, _) = ui.allocate_exact_size(
            Vec2::new(view.name_width, view.total_height()),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(part);
        for (line, &r) in view.order.iter().enumerate() {
            let rect = place.line(view, part, line);
            if !place.window(view).intersects(rect.y_range()) {
                continue;
            }
            row_ground(ui, &painter, rect, place.hovered == Some(line));
            let mut job = egui::text::LayoutJob::simple_singleline(
                view.rows[r].name.clone(),
                FontId::proportional(16.0),
                theme::text(dark),
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(part.width() - PAD);
            let name = painter.layout_job(job);
            let at = Pos2::new(rect.left(), rect.center().y - name.size().y / 2.0);
            painter.galley(at, name, theme::text(dark));
        }
        let head = band(part, place.head, view.head());
        self.names_header(ui, &painter, view, head);
        head_line(&painter, head, dark);
        let foot = band(part, place.foot, FOOT);
        cover(ui, &painter, foot, "names_foot");
        foot_line(&painter, foot, dark);
        painter.text(
            foot.left_center(),
            egui::Align2::LEFT_CENTER,
            "La classe",
            FontId::proportional(16.0),
            theme::muted(dark),
        );
    }

    /// « 26 élèves », puis ce que disent les lignes de l'en-tête. Un clic trie
    /// par nom, un autre revient à la liste.
    fn names_header(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        view: &View,
        head: egui::Rect,
    ) {
        let muted = theme::muted(ui.visuals().dark_mode);
        let count = view.rows.len();
        let clicked = cover(ui, painter, head, "names_head")
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Trier : ordre de la liste ou de A à Z")
            .clicked();
        if clicked {
            self.sheet.sort = toggle(self.sheet.sort, SheetSort::Name);
        }
        painter.text(
            Pos2::new(head.left(), head.top() + view.title - 4.0),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "{count} élève{}{}",
                if count > 1 { "s" } else { "" },
                if self.sheet.sort == SheetSort::Name {
                    ", de A à Z"
                } else {
                    ""
                }
            ),
            FontId::proportional(14.0),
            muted,
        );
        for (k, detail) in view.details.iter().enumerate() {
            painter.text(
                Pos2::new(head.left(), detail_y(view, head, k)),
                egui::Align2::LEFT_CENTER,
                detail.label(),
                FontId::proportional(13.0),
                muted,
            );
        }
    }

    /// Partie figée à droite : la moyenne, coefficients compris.
    pub(super) fn averages_part(&mut self, ui: &mut egui::Ui, view: &View, place: &Place) {
        let dark = ui.visuals().dark_mode;
        let (part, _) =
            ui.allocate_exact_size(Vec2::new(AVG, view.total_height()), egui::Sense::hover());
        let painter = ui.painter_at(part);
        for (line, &r) in view.order.iter().enumerate() {
            let rect = place.line(view, part, line);
            let window = place.window(view);
            if !window.intersects(rect.y_range()) {
                continue;
            }
            row_ground(ui, &painter, rect, place.hovered == Some(line));
            let student = view.rows[r].id;
            let Some(average) = view.averages[r] else {
                painter.text(
                    rect.right_center(),
                    egui::Align2::RIGHT_CENTER,
                    "–",
                    FontId::proportional(16.0),
                    theme::muted(dark),
                );
                continue;
            };
            let mut ink = theme::text(dark);
            if view.colors {
                let fill = rect
                    .shrink2(Vec2::new(0.0, 4.0))
                    .with_min_x(rect.right() - 76.0);
                painter.rect_filled(fill, 7.0, sheet_color(average));
                ink = INK;
            }
            painter.text(
                rect.right_center() - Vec2::new(if view.colors { PAD } else { 0.0 }, 0.0),
                egui::Align2::RIGHT_CENTER,
                fmt2(average),
                theme::bold_font(16.0),
                ink,
            );
            let seen = rect.intersect(egui::Rect::from_x_y_ranges(rect.x_range(), window));
            let response = ui
                .interact(
                    seen,
                    ui.id().with(("average", student)),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_ui(|ui| self.average_detail(ui, view, student));
            if response.clicked() {
                self.open_term(student);
            }
        }
        let head = band(part, place.head, view.head());
        self.averages_header(ui, &painter, view, head);
        head_line(&painter, head, dark);
        let foot = band(part, place.foot, FOOT);
        cover(ui, &painter, foot, "averages_foot");
        foot_line(&painter, foot, dark);
        if let Some(mean) = grading::mean(view.averages.iter().flatten().copied()) {
            painter.text(
                foot.right_center() - Vec2::new(if view.colors { PAD } else { 0.0 }, 0.0),
                egui::Align2::RIGHT_CENTER,
                fmt2(mean),
                FontId::proportional(16.0),
                theme::muted(dark),
            );
        }
    }

    /// « Moyenne » et la somme des coefficients ; un clic trie.
    fn averages_header(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        view: &View,
        head: egui::Rect,
    ) {
        let dark = ui.visuals().dark_mode;
        let sorted = self.sheet.sort == SheetSort::Average;
        let clicked = cover(ui, painter, head, "averages_head")
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Trier : de la meilleure moyenne à la plus basse")
            .clicked();
        if clicked {
            self.sheet.sort = toggle(self.sheet.sort, SheetSort::Average);
        }
        painter.text(
            Pos2::new(head.right(), head.top() + view.title - 4.0),
            egui::Align2::RIGHT_BOTTOM,
            if sorted { "Moyenne ↓" } else { "Moyenne" },
            theme::bold_font(14.0),
            theme::text(dark),
        );
        for (k, detail) in view.details.iter().enumerate() {
            let text = match detail {
                Detail::Max => "20".to_owned(),
                Detail::Coefficient if !view.columns.is_empty() => {
                    let total = view.columns.iter().map(|c| c.coefficient).sum();
                    format!("total {}", format_score(total))
                }
                _ => continue,
            };
            painter.text(
                Pos2::new(head.right(), detail_y(view, head, k)),
                egui::Align2::RIGHT_CENTER,
                text,
                FontId::proportional(13.0),
                theme::muted(dark),
            );
        }
    }

    /// Le calcul d'une moyenne, au survol : chaque note sur 20 et ce qu'elle
    /// pèse, la somme, la division.
    fn average_detail(&self, ui: &mut egui::Ui, view: &View, student: u64) {
        let Some(detail) = self.current().and_then(|class| {
            let shown = |g: &&Grade| view.tab == ALL_TABS || g.period == view.tab;
            grading::breakdown(class.grades.iter().filter(shown), student)
        }) else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let (text, muted) = (theme::text(dark), theme::muted(dark));
        let line = |content: String, ink: Color32| {
            let font = FontId::proportional(14.0);
            ui.painter().layout_no_wrap(content, font, ink)
        };
        // Évaluation, note, coefficient, produit.
        let rows: Vec<[Arc<egui::Galley>; 4]> = detail
            .shares
            .iter()
            .map(|share| {
                let ink = if share.on_20.is_some() { text } else { muted };
                let (written, weight, part) = match share.on_20 {
                    Some(on_20) => {
                        let score = format_score(on_20);
                        (
                            if share.written == score {
                                score
                            } else {
                                format!("{} soit {score}", share.written)
                            },
                            format!("× {}", format_score(share.coefficient)),
                            format_score(on_20 * share.coefficient),
                        )
                    }
                    None => (share.written.clone(), String::new(), "ne compte pas".into()),
                };
                [share.title.clone(), written, weight, part].map(|content| line(content, ink))
            })
            .collect();
        let total = ui.painter().layout_no_wrap(
            format!(
                "{} ÷ {} = {}",
                format_score(detail.sum),
                format_score(detail.coefficients),
                fmt2(detail.average)
            ),
            theme::bold_font(14.0),
            text,
        );
        let gaps = [22.0, 8.0, 22.0, 0.0];
        let widths: [f32; 4] =
            std::array::from_fn(|k| rows.iter().map(|r| r[k].size().x).fold(0.0, f32::max));
        let width = widths
            .iter()
            .chain(&gaps[..3])
            .sum::<f32>()
            .max(total.size().x + 130.0);
        let height = 24.0 * rows.len() as f32;
        let (area, _) =
            ui.allocate_exact_size(Vec2::new(width + 20.0, height + 50.0), egui::Sense::hover());
        let area = area.shrink(10.0);
        let mut left = area.left();
        for (k, column) in widths.iter().enumerate() {
            // Les nombres s'alignent à droite, les mots à gauche.
            let on_right = k == 1 || k == 3;
            let (from, to) = if k == 3 {
                (area.right() - column, area.right())
            } else {
                (left, left + column)
            };
            for (r, row) in rows.iter().enumerate() {
                let galley = row[k].clone();
                let x = if on_right { to - galley.size().x } else { from };
                let y = area.top() + 24.0 * (r as f32 + 0.5) - galley.size().y / 2.0;
                ui.painter().galley(Pos2::new(x, y), galley, text);
            }
            left = to + gaps[k];
        }
        let y = area.top() + height + 5.0;
        ui.painter()
            .hline(area.x_range(), y, Stroke::new(1.0, theme::border(dark)));
        let at = Pos2::new(
            area.right() - total.size().x,
            area.bottom() - total.size().y,
        );
        ui.painter().galley(at, total, text);
        ui.painter().text(
            area.left_bottom(),
            egui::Align2::LEFT_BOTTOM,
            "Cliquez : sa courbe",
            FontId::proportional(12.5),
            muted,
        );
    }

    /// Les évaluations, qui défilent horizontalement si la place manque.
    pub(super) fn grade_columns(
        &mut self,
        ui: &mut egui::Ui,
        view: &View,
        place: &Place,
        events: &mut Events,
    ) {
        let width = (ui.available_width() - AVG).max(0.0);
        let output = egui::ScrollArea::horizontal()
            .id_salt(("sheet_columns", &view.tab))
            .max_width(width)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let dark = ui.visuals().dark_mode;
                let size = Vec2::new(
                    (view.column_width * view.columns.len() as f32).max(width),
                    view.total_height(),
                );
                let (part, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let painter = ui.painter_at(part);
                for (line, &r) in view.order.iter().enumerate() {
                    let rect = place.line(view, part, line);
                    let student = view.rows[r].id;
                    let edited = self
                        .sheet
                        .edit
                        .as_ref()
                        .is_some_and(|e| e.student == student);
                    // La case en saisie est toujours dessinée, sinon elle
                    // perdrait le curseur en sortant de l'écran.
                    if !edited && !place.window(view).intersects(rect.y_range()) {
                        continue;
                    }
                    row_ground(ui, &painter, rect, place.hovered == Some(line));
                    for (c, column) in view.columns.iter().enumerate() {
                        let cell = egui::Rect::from_min_size(
                            rect.min + Vec2::new(c as f32 * view.column_width, 0.0),
                            Vec2::new(view.column_width, ROW),
                        );
                        self.grade_cell(ui, view, place, column, (r, student), cell, events);
                    }
                }
                let head = band(part, place.head, view.head());
                let foot = band(part, place.foot, FOOT);
                cover(ui, &painter, head, "columns_head");
                cover(ui, &painter, foot, "columns_foot");
                head_line(&painter, head, dark);
                foot_line(&painter, foot, dark);
                for (c, column) in view.columns.iter().enumerate() {
                    let left = part.left() + c as f32 * view.column_width;
                    let x = egui::Rangef::new(left, left + view.column_width);
                    let head = egui::Rect::from_x_y_ranges(x, head.y_range());
                    self.column_header(ui, &painter, view, column, head);
                    if let Some(mean) = grading::mean(column.cells.iter().filter_map(|c| c.0)) {
                        painter.text(
                            Pos2::new(x.max - PAD, foot.center().y),
                            egui::Align2::RIGHT_CENTER,
                            fmt2(mean),
                            FontId::proportional(16.0),
                            theme::muted(dark),
                        );
                    }
                }
            });
        // Des évaluations sont cachées de ce côté : un filet marque le bord.
        let (offset, seen) = (output.state.offset.x, output.inner_rect);
        let hidden = output.content_size.x - seen.width() - offset;
        for (more, x) in [(offset, seen.left()), (hidden, seen.right())] {
            if more > 1.0 {
                let y = egui::Rangef::new(place.head + 12.0, place.foot + FOOT - 8.0);
                ui.painter().vline(
                    x,
                    y,
                    Stroke::new(1.0, theme::border(ui.visuals().dark_mode)),
                );
            }
        }
    }

    /// En-tête d'une évaluation : son nom, sa date, son coefficient. Un clic
    /// ouvre sa fiche, sur la ligne cliquée.
    fn column_header(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        view: &View,
        column: &Column,
        head: egui::Rect,
    ) {
        let dark = ui.visuals().dark_mode;
        let (text, muted) = (theme::text(dark), theme::muted(dark));
        let id = ui.id().with(("sheet_head", column.index));
        let response = ui
            .interact(head, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("Modifier l’évaluation {}", column.title),
            )
        });
        let open = self
            .sheet
            .card
            .as_ref()
            .is_some_and(|c| c.edits(column.index));
        // La ligne de l'en-tête visée par le pointeur ; au-dessus, le nom.
        let aimed = response
            .hover_pos()
            .filter(|_| response.hovered())
            .map(|p| ((p.y - head.top() - view.title) / LINE).floor())
            .and_then(|k| (k >= 0.0).then_some(k as usize))
            .filter(|k| *k < view.details.len());
        if response.hovered() || open {
            let lit = match aimed.filter(|_| !open) {
                Some(k) => egui::Rect::from_center_size(
                    Pos2::new(head.center().x, detail_y(view, head, k)),
                    Vec2::new(head.width() - 8.0, LINE),
                ),
                None => egui::Rect::from_min_max(
                    head.min + Vec2::new(4.0, 4.0),
                    head.max - Vec2::new(4.0, 4.0),
                ),
            };
            painter.rect_filled(lit, 7.0, theme::control_fill(dark));
        }
        if response.clicked() {
            let field = aimed.map_or(Field::Title, |k| view.details[k].field());
            self.open_card(Some(column.index), field, head);
        }

        let sorted = self.sheet.sort == SheetSort::Column(column.index);
        let title = title_galley(painter, &column.title, sorted, view.title_width(), text);
        if title.elided {
            response.on_hover_text(&column.title);
        }
        painter.galley(
            Pos2::new(
                head.right() - PAD,
                head.top() + view.title - 4.0 - title.size().y,
            ),
            title,
            text,
        );
        for (k, detail) in view.details.iter().enumerate() {
            let (label, font, ink) = match detail {
                Detail::Date if column.date.is_empty() => (
                    "Dater".to_owned(),
                    theme::bold_font(13.0),
                    theme::accent_text(dark),
                ),
                Detail::Date => (column.date.clone(), FontId::proportional(13.0), muted),
                Detail::Max => (format_score(column.max), FontId::proportional(13.0), muted),
                Detail::Period => (
                    crate::meeting::short_period(&column.period),
                    FontId::proportional(13.0),
                    muted,
                ),
                // Un coefficient qui pèse plus (ou moins) se remarque.
                Detail::Coefficient if column.coefficient == 1.0 => {
                    ("1".to_owned(), FontId::proportional(13.0), muted)
                }
                Detail::Coefficient => (
                    format_score(column.coefficient),
                    theme::bold_font(13.0),
                    text,
                ),
            };
            let mut job = egui::text::LayoutJob::simple_singleline(label, font, ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(head.width() - PAD - 4.0);
            let galley = painter.layout_job(job);
            painter.galley(
                Pos2::new(
                    head.right() - PAD - galley.size().x,
                    detail_y(view, head, k) - galley.size().y / 2.0,
                ),
                galley,
                ink,
            );
        }
    }

    /// Une case : la note, ou la zone de saisie si elle est ouverte.
    /// `at` : (rang de l'élève dans la classe, son identifiant).
    #[allow(clippy::too_many_arguments)]
    fn grade_cell(
        &mut self,
        ui: &mut egui::Ui,
        view: &View,
        place: &Place,
        column: &Column,
        (r, student): (usize, u64),
        cell: egui::Rect,
        events: &mut Events,
    ) {
        let editing = self
            .sheet
            .edit
            .as_ref()
            .is_some_and(|e| e.grade == column.index && e.student == student);
        if editing {
            self.cell_editor(ui, view, cell, events);
            return;
        }
        let dark = ui.visuals().dark_mode;
        let window = place.window(view);
        let seen = cell.intersect(egui::Rect::from_x_y_ranges(cell.x_range(), window));
        if !seen.is_positive() {
            return;
        }
        let (score, mark) = column.cells[r];
        let id = ui.id().with(("sheet_cell", column.index, student));
        let response =
            ui.interact(seen, id, egui::Sense::click())
                .on_hover_cursor(if column.rubric {
                    egui::CursorIcon::PointingHand
                } else {
                    egui::CursorIcon::Text
                });
        let inner = cell.shrink2(Vec2::new(4.0, 4.0));
        let painter = ui.painter();
        let mut ink = theme::text(dark);
        if view.colors
            && let Some(score) = score.filter(|_| column.max > 0.0)
        {
            painter.rect_filled(inner, 7.0, sheet_color(score / column.max * 20.0));
            ink = INK;
        }
        if response.hovered() {
            painter.rect_stroke(
                inner,
                7.0,
                Stroke::new(1.5, theme::control_stroke(dark)),
                egui::StrokeKind::Inside,
            );
        }
        let muted = theme::muted(dark);
        let empty = if column.rubric { "Évaluer" } else { "Noter" };
        let regular = FontId::proportional(16.0);
        let (label, font, color) = match (mark, score) {
            // ABS et DISP ne comptent pas, NR compte 0 : il se remarque.
            (Some(Mark::Abs), _) => ("abs.".to_owned(), regular, muted),
            (Some(Mark::Disp), _) => ("disp.".to_owned(), regular, muted),
            (Some(Mark::Nr), _) if view.colors => ("NR".to_owned(), theme::bold_font(16.0), INK),
            (Some(Mark::Nr), _) => ("NR".to_owned(), theme::bold_font(16.0), theme::urgent(dark)),
            (None, Some(score)) => (format_score(score), regular, ink),
            (None, None) if column.started || response.hovered() => (
                empty.to_owned(),
                theme::bold_font(15.0),
                theme::accent_text(dark),
            ),
            (None, None) => ("–".to_owned(), regular, muted),
        };
        painter.text(
            cell.right_center() - Vec2::new(PAD, 0.0),
            egui::Align2::RIGHT_CENTER,
            label,
            font,
            color,
        );
        if response.clicked() {
            if column.rubric {
                events.requests.eval = Some((column.index, Some(student)));
            } else {
                events.clicked = Some((column.index, student));
            }
        }
    }
}

/// Nom d'une évaluation, aligné à droite, sur deux lignes au plus. Un mot trop
/// long pour la colonne rapetisse au lieu d'être coupé en deux.
pub(super) fn title_galley(
    painter: &egui::Painter,
    title: &str,
    sorted: bool,
    width: f32,
    ink: Color32,
) -> Arc<egui::Galley> {
    let mut title = title.trim().to_owned();
    if sorted {
        title.push_str(" ↓");
    }
    let widest_word = |size: f32| {
        let font = theme::bold_font(size);
        title
            .split_whitespace()
            .map(|word| {
                let word = word.to_owned();
                painter.layout_no_wrap(word, font.clone(), ink).size().x
            })
            .fold(0.0, f32::max)
    };
    let size = [14.0, 13.0, 12.0]
        .into_iter()
        .find(|size| widest_word(*size) <= width)
        .unwrap_or(11.0);
    let mut job = egui::text::LayoutJob::simple(title, theme::bold_font(size), ink, width);
    job.halign = egui::Align::RIGHT;
    job.wrap.max_rows = 2;
    painter.layout_job(job)
}

/// Trait au-dessus de la ligne de la classe.
fn foot_line(painter: &egui::Painter, foot: egui::Rect, dark: bool) {
    painter.hline(
        foot.x_range(),
        foot.top() + 0.5,
        Stroke::new(1.0, theme::muted(dark)),
    );
}

/// Un clic sur un en-tête active ce tri, un second revient à la liste.
pub(super) fn toggle(current: SheetSort, wanted: SheetSort) -> SheetSort {
    if current == wanted {
        SheetSort::Class
    } else {
        wanted
    }
}
