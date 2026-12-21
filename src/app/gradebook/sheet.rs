//! Dessin du tableau : partie figée (numéros, élèves, moyenne) et colonnes
//! d'évaluations qui défilent horizontalement.

use super::*;

impl ClasseFacileApp {
    /// Partie figée : numéros, élèves, moyenne.
    pub(super) fn frozen_part(&mut self, ui: &mut egui::Ui, view: &View) {
        let (left, _) = ui.allocate_exact_size(
            Vec2::new(NUM + NAME + AVG, view.total_height()),
            egui::Sense::hover(),
        );
        self.names_header(ui, view, left);
        self.average_header(ui, view, left);
        for (line, &r) in view.order.iter().enumerate() {
            self.frozen_row(ui, view, left, line, r);
        }
        frozen_foot(ui, view, left);
    }

    /// En-tête « N élèves » : un clic trie par nom, un autre revient à la liste.
    fn names_header(&mut self, ui: &mut egui::Ui, view: &View, left: egui::Rect) {
        let rect = egui::Rect::from_min_size(left.min, Vec2::new(NUM + NAME, HEAD + SUB));
        if ui
            .interact(rect, ui.id().with("sheet_sort_names"), egui::Sense::click())
            .on_hover_text("Trier : liste de classe ↔ ordre alphabétique")
            .clicked()
        {
            self.sheet.sort = toggle(self.sheet.sort, SheetSort::Name);
        }
        let count = view.rows.len();
        ui.painter_at(left).text(
            rect.left_bottom() + Vec2::new(8.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            match self.sheet.sort {
                SheetSort::Name => format!("{count} élèves  •  A→Z"),
                _ => format!("{count} élèves"),
            },
            theme::bold_font(14.0),
            theme::text(ui.visuals().dark_mode),
        );
    }

    /// En-tête de la moyenne, à la couleur de l'onglet ; un clic trie.
    fn average_header(&mut self, ui: &mut egui::Ui, view: &View, left: egui::Rect) {
        let rect = egui::Rect::from_min_size(
            left.min + Vec2::new(NUM + NAME, 0.0),
            Vec2::new(AVG, HEAD + SUB),
        );
        let painter = ui.painter_at(left);
        let dark = ui.visuals().dark_mode;
        let ink = theme::accent_text(dark);
        painter.rect_filled(
            rect.shrink2(Vec2::new(2.0, 0.0)),
            egui::CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            },
            theme::selected_fill(dark),
        );
        let title = if view.tab == ALL_TABS {
            "Moyenne\nannuelle".to_owned()
        } else {
            format!("Moyenne\n{}", view.tab)
        };
        let galley = ui.fonts_mut(|f| {
            let mut job =
                egui::text::LayoutJob::simple(title, theme::bold_font(13.0), ink, AVG - 10.0);
            job.halign = egui::Align::Center;
            f.layout_job(job)
        });
        painter.galley(Pos2::new(rect.center().x, rect.top() + 12.0), galley, ink);
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 5.0),
            egui::Align2::CENTER_BOTTOM,
            if self.sheet.sort == SheetSort::Average {
                "/20  ▼"
            } else {
                "/20"
            },
            FontId::proportional(13.0),
            ink,
        );
        if ui
            .interact(rect, ui.id().with("sheet_sort_avg"), egui::Sense::click())
            .on_hover_text("Trier par moyenne (décroissante)")
            .clicked()
        {
            self.sheet.sort = toggle(self.sheet.sort, SheetSort::Average);
        }
    }

    /// Une ligne de la partie figée : numéro, photo, nom, moyenne.
    fn frozen_row(
        &mut self,
        ui: &mut egui::Ui,
        view: &View,
        left: egui::Rect,
        line: usize,
        r: usize,
    ) {
        let dark = ui.visuals().dark_mode;
        let row = &view.rows[r];
        let top = left.top() + View::line_top(line);
        let band =
            egui::Rect::from_min_size(Pos2::new(left.left(), top), Vec2::new(NUM + NAME, ROW));
        let painter = ui.painter_at(left);
        if line % 2 == 1 {
            painter.rect_filled(band, 0.0, theme::subtle_fill(dark));
        }
        painter.text(
            Pos2::new(left.left() + NUM - 6.0, band.center().y),
            egui::Align2::RIGHT_CENTER,
            row.number.to_string(),
            FontId::proportional(11.0),
            theme::muted(dark),
        );
        let photo = egui::Rect::from_center_size(
            Pos2::new(left.left() + NUM + 14.0, band.center().y),
            Vec2::splat(24.0),
        );
        // Enfant hors mise en page : ne décale pas le tableau.
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(photo));
        self.show_photo(&mut child, row.photo.as_deref(), 24.0);
        let text = theme::text(dark);
        let name = ui.fonts_mut(|f| {
            f.layout_job(egui::text::LayoutJob {
                wrap: egui::text::TextWrapping::truncate_at_width(NAME - 40.0),
                ..egui::text::LayoutJob::simple_singleline(
                    row.name.clone(),
                    FontId::proportional(15.0),
                    text,
                )
            })
        });
        painter.galley(
            Pos2::new(
                left.left() + NUM + 32.0,
                band.center().y - name.size().y / 2.0,
            ),
            name,
            text,
        );
        let cell = egui::Rect::from_min_size(
            Pos2::new(left.left() + NUM + NAME, top),
            Vec2::new(AVG, ROW),
        )
        .shrink2(Vec2::new(2.0, 1.0));
        match view.averages[r] {
            Some(avg) => {
                painter.rect_filled(cell, 0.0, sheet_color(avg));
                painter.text(
                    cell.center(),
                    egui::Align2::CENTER_CENTER,
                    fmt2(avg),
                    theme::bold_font(16.0),
                    INK,
                );
            }
            None => {
                painter.text(
                    cell.center(),
                    egui::Align2::CENTER_CENTER,
                    "—",
                    FontId::proportional(14.0),
                    theme::muted(dark),
                );
            }
        }
    }

    /// Colonnes d'évaluations : défilent horizontalement.
    pub(super) fn grade_columns(&mut self, ui: &mut egui::Ui, view: &View, events: &mut Events) {
        egui::ScrollArea::horizontal()
            .id_salt(("sheet_columns", &view.tab))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let dark = ui.visuals().dark_mode;
                let width = (COL * view.columns.len() as f32).max(ui.available_width());
                let (area, _) = ui.allocate_exact_size(
                    Vec2::new(width, view.total_height()),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(area);
                if view.columns.is_empty() {
                    painter.text(
                        area.left_top() + Vec2::new(24.0, HEAD),
                        egui::Align2::LEFT_CENTER,
                        "Aucune évaluation dans cet onglet : « + Évaluation » pour en créer une.",
                        FontId::proportional(14.0),
                        theme::muted(dark),
                    );
                }
                for line in (1..view.order.len()).step_by(2) {
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            Pos2::new(area.left(), area.top() + View::line_top(line)),
                            Vec2::new(width, ROW),
                        ),
                        0.0,
                        theme::subtle_fill(dark),
                    );
                }
                for (c, column) in view.columns.iter().enumerate() {
                    let x = area.left() + c as f32 * COL;
                    self.column_header(ui, &painter, column, x, area.top(), events);
                    for (line, &r) in view.order.iter().enumerate() {
                        let cell = egui::Rect::from_min_size(
                            Pos2::new(x, area.top() + View::line_top(line)),
                            Vec2::new(COL, ROW),
                        )
                        .shrink2(Vec2::new(1.0, 1.0));
                        let at = (r, view.rows[r].id);
                        self.grade_cell(ui, &painter, column, at, cell, events);
                    }
                    column_foot(&painter, view, column, x, area.top(), dark);
                }
            });
    }

    /// En-tête d'une évaluation : titre, coefficient, barème ; clic pour la
    /// modifier, clic droit pour les autres actions.
    fn column_header(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        column: &Column,
        x: f32,
        top: f32,
        events: &mut Events,
    ) {
        let dark = ui.visuals().dark_mode;
        let text = theme::text(dark);
        let head = egui::Rect::from_min_size(Pos2::new(x, top), Vec2::new(COL, HEAD));
        let title = ui.fonts_mut(|f| {
            let mut job = egui::text::LayoutJob::simple(
                column.title.clone(),
                theme::bold_font(13.0),
                text,
                COL - 10.0,
            );
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            f.layout_job(job)
        });
        painter.galley(Pos2::new(head.center().x, head.top() + 9.0), title, text);
        painter.text(
            Pos2::new(head.center().x, head.bottom() - 4.0),
            egui::Align2::CENTER_BOTTOM,
            match &column.period {
                Some(period) => format!("{period} · coef. {}", format_score(column.coefficient)),
                None => format!("Coef. {}", format_score(column.coefficient)),
            },
            FontId::proportional(11.0),
            theme::muted(dark),
        );
        let sub = egui::Rect::from_min_size(Pos2::new(x, top + HEAD), Vec2::new(COL, SUB));
        painter.text(
            sub.center(),
            egui::Align2::CENTER_CENTER,
            format!(
                "{} /{}{}",
                if column.rubric { "Grille" } else { "Note" },
                format_score(column.max),
                if self.sheet.sort == SheetSort::Column(column.index) {
                    " ▼"
                } else {
                    ""
                }
            ),
            FontId::proportional(13.0),
            text,
        );
        painter.line_segment(
            [sub.left_bottom(), sub.right_bottom()],
            Stroke::new(1.0, theme::border(dark)),
        );
        let date = if column.date.is_empty() {
            String::new()
        } else {
            format!(" — {}", column.date)
        };
        let header = ui
            .interact(
                head.union(sub),
                ui.id().with(("sheet_head", column.index)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}{date}\nClic : modifier • clic droit : plus d'options",
                column.title
            ));
        let requests = &mut events.requests;
        if header.clicked() {
            requests.edit = Some(column.index);
        }
        header.context_menu(|ui| {
            if ui.button("Modifier l'évaluation").clicked() {
                requests.edit = Some(column.index);
                ui.close();
            }
            if column.rubric && ui.button("Évaluer avec la grille").clicked() {
                requests.eval = Some((column.index, None));
                ui.close();
            }
            if ui.button("Copier pour Pronote…").clicked() {
                requests.pronote = Some(column.index);
                ui.close();
            }
            if ui.button("Trier par cette note").clicked() {
                self.sheet.sort = SheetSort::Column(column.index);
                ui.close();
            }
            ui.separator();
            if ui.button("Supprimer l'évaluation…").clicked() {
                requests.delete = Some(column.index);
                ui.close();
            }
        });
    }

    /// Une case : la note colorée, ou la zone de saisie si elle est ouverte.
    /// `at` : (rang de l'élève dans la classe, son identifiant).
    fn grade_cell(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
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
            self.cell_editor(ui, cell, events);
            return;
        }
        let dark = ui.visuals().dark_mode;
        let (score, mark) = column.cells[r];
        let response = ui
            .interact(
                cell,
                ui.id().with(("sheet_cell", column.index, student)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::Text);
        let fill = match (mark, score) {
            (Some(Mark::Disp), _) => Some(Color32::from_rgb(200, 204, 210)),
            (Some(_), _) => Some(sheet_color(0.0)),
            (None, Some(score)) if column.max > 0.0 => Some(sheet_color(score / column.max * 20.0)),
            _ => None,
        };
        if let Some(fill) = fill {
            painter.rect_filled(cell, 0.0, fill);
        }
        if response.hovered() {
            painter.rect_stroke(
                cell,
                0.0,
                Stroke::new(1.5, theme::accent(dark)),
                egui::StrokeKind::Inside,
            );
        }
        let (label, color) = match (mark, score) {
            (Some(Mark::Disp), _) => (Mark::Disp.label().to_owned(), INK),
            (Some(mark), _) => (mark.label().to_owned(), Color32::from_rgb(90, 0, 0)),
            (None, Some(score)) => (format_score(score), INK),
            (None, None) if column.rubric => ("Évaluer".to_owned(), theme::muted(dark)),
            (None, None) => (String::new(), theme::muted(dark)),
        };
        painter.text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(if score.is_some() || mark.is_some() {
                16.0
            } else {
                11.0
            }),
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

/// Un clic sur un en-tête active ce tri, un second revient à la liste.
fn toggle(current: SheetSort, wanted: SheetSort) -> SheetSort {
    if current == wanted {
        SheetSort::Class
    } else {
        wanted
    }
}

/// Bas de la partie figée : « Moyenne de la classe ».
fn frozen_foot(ui: &egui::Ui, view: &View, left: egui::Rect) {
    let dark = ui.visuals().dark_mode;
    let painter = ui.painter_at(left);
    let top = left.top() + view.foot_top();
    painter.line_segment(
        [Pos2::new(left.left(), top), Pos2::new(left.right(), top)],
        Stroke::new(1.5, theme::text(dark)),
    );
    painter.text(
        Pos2::new(left.left() + NUM + NAME - 8.0, top + FOOT / 2.0),
        egui::Align2::RIGHT_CENTER,
        "Moyenne de la classe",
        FontId::proportional(12.0),
        theme::muted(dark),
    );
    if let Some(class_mean) = grading::mean(view.averages.iter().flatten().copied()) {
        painter.text(
            Pos2::new(left.left() + NUM + NAME + AVG / 2.0, top + FOOT / 2.0),
            egui::Align2::CENTER_CENTER,
            fmt2(class_mean),
            theme::bold_font(17.0),
            theme::text(dark),
        );
    }
}

/// Bas d'une colonne : sa moyenne dans son barème, et le trait de séparation.
fn column_foot(
    painter: &egui::Painter,
    view: &View,
    column: &Column,
    x: f32,
    top: f32,
    dark: bool,
) {
    let text = theme::text(dark);
    let foot = egui::Rect::from_min_size(Pos2::new(x, top + view.foot_top()), Vec2::new(COL, FOOT));
    painter.line_segment([foot.left_top(), foot.right_top()], Stroke::new(1.5, text));
    if let Some(m) = grading::mean(column.cells.iter().filter_map(|c| c.0)) {
        painter.text(
            foot.center() - Vec2::new(0.0, 4.0),
            egui::Align2::CENTER_CENTER,
            fmt2(m),
            theme::bold_font(16.0),
            text,
        );
        painter.text(
            foot.center_bottom() - Vec2::new(0.0, 2.0),
            egui::Align2::CENTER_BOTTOM,
            "Moyenne",
            FontId::proportional(9.0),
            theme::muted(dark),
        );
    }
    painter.line_segment(
        [
            Pos2::new(x + COL - 0.5, top + 8.0),
            Pos2::new(x + COL - 0.5, top + view.total_height() - FOOT),
        ],
        Stroke::new(1.0, theme::border(dark)),
    );
}
