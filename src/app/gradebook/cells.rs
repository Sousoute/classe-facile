//! Saisie d'une case au clavier : ouvrir, enregistrer, passer à la suivante.

use super::*;
use crate::grading::Move;

/// Case en cours de saisie.
pub(super) struct CellEdit {
    pub(super) grade: usize,
    pub(super) student: u64,
    pub(super) text: String,
    original: String,
    /// Première image : prendre le focus et tout sélectionner.
    pub(super) fresh: bool,
}

/// Touche qui termine ou déplace la saisie.
#[derive(Clone, Copy)]
pub(super) enum Key {
    Move(Move),
    Cancel,
}

/// Prend la touche avant la zone de texte (sinon Entrée et Tab y restent).
pub(super) fn take_key(ui: &mut egui::Ui) -> Option<Key> {
    ui.input_mut(|i| {
        use egui::{Key as K, Modifiers as M};
        if i.consume_key(M::NONE, K::Enter) || i.consume_key(M::NONE, K::ArrowDown) {
            Some(Key::Move(Move::Down))
        } else if i.consume_key(M::NONE, K::ArrowUp) || i.consume_key(M::SHIFT, K::Enter) {
            Some(Key::Move(Move::Up))
        } else if i.consume_key(M::NONE, K::Tab) {
            Some(Key::Move(Move::Right))
        } else if i.consume_key(M::SHIFT, K::Tab) {
            Some(Key::Move(Move::Left))
        } else if i.consume_key(M::NONE, K::Escape) {
            Some(Key::Cancel)
        } else {
            None
        }
    })
}

impl ClasseFacileApp {
    /// Suite donnée, après le dessin, à ce qui a été tapé ou cliqué.
    pub(super) fn after_sheet(&mut self, view: &View, key: Option<Key>, events: &Events) {
        match key {
            Some(Key::Cancel) => self.sheet.edit = None,
            Some(Key::Move(direction)) => {
                if self.commit_cell() {
                    self.move_cell(view, direction);
                }
            }
            None => {
                if let Some((grade, student)) = events.clicked {
                    if self.sheet.edit.is_none() || self.commit_cell() {
                        self.begin_cell(grade, student);
                    }
                } else if events.lost_focus && self.commit_cell() {
                    self.sheet.edit = None;
                }
            }
        }
    }

    /// Ferme la case enregistrée et ouvre la suivante dans cette direction.
    fn move_cell(&mut self, view: &View, direction: Move) {
        let Some(edit) = self.sheet.edit.take() else {
            return;
        };
        let col = view.columns.iter().position(|c| c.index == edit.grade);
        let line = view
            .order
            .iter()
            .position(|&r| view.rows[r].id == edit.student);
        let (Some(col), Some(line)) = (col, line) else {
            return;
        };
        let skip: Vec<bool> = view.columns.iter().map(|c| c.rubric).collect();
        if let Some((col, line)) =
            grading::next_cell(&skip, view.order.len(), (col, line), direction)
        {
            let student = view.rows[view.order[line]].id;
            self.begin_cell(view.columns[col].index, student);
        }
    }

    pub(super) fn begin_cell(&mut self, grade: usize, student: u64) {
        let text = self
            .current()
            .and_then(|c| c.grades.get(grade))
            .map(|g| g.cell_text(student))
            .unwrap_or_default();
        self.sheet.edit = Some(CellEdit {
            grade,
            student,
            original: text.clone(),
            text,
            fresh: true,
        });
    }

    /// Enregistre la case en cours. `false` si la saisie est invalide : la
    /// case reste ouverte pour être corrigée.
    fn commit_cell(&mut self) -> bool {
        let Some(edit) = &self.sheet.edit else {
            return true;
        };
        if edit.text.trim() == edit.original.trim() {
            return true;
        }
        let (grade_index, student, text) = (edit.grade, edit.student, edit.text.clone());
        let Some(max) = self
            .current()
            .and_then(|c| c.grades.get(grade_index))
            .map(|g| g.max)
        else {
            return true;
        };
        let Some(value) = parse_cell(&text, max) else {
            self.toast(format!(
                "« {} » : tapez une note de 0 à {}, ABS (absent), DISP (dispensé) ou NR (non rendu).",
                text.trim(),
                format_score(max)
            ));
            if let Some(edit) = &mut self.sheet.edit {
                edit.fresh = true;
            }
            return false;
        };
        self.push_undo_snapshot();
        if let Some(grade) = self
            .current_mut()
            .and_then(|c| c.grades.get_mut(grade_index))
        {
            grade.set_cell(student, value);
        }
        save(&self.data);
        if let Some(edit) = &mut self.sheet.edit {
            edit.original = edit.text.clone();
        }
        true
    }

    /// Zone de texte de la case en saisie.
    pub(super) fn cell_editor(&mut self, ui: &mut egui::Ui, cell: egui::Rect, events: &mut Events) {
        let Some(edit) = self.sheet.edit.as_mut() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let fresh = std::mem::take(&mut edit.fresh);
        ui.painter().rect(
            cell,
            0.0,
            theme::card_fill(dark),
            Stroke::new(2.0, theme::accent(dark)),
            egui::StrokeKind::Inside,
        );
        let mut output = ui
            .scope_builder(egui::UiBuilder::new().max_rect(cell.shrink(4.0)), |ui| {
                egui::TextEdit::singleline(&mut edit.text)
                    .horizontal_align(egui::Align::Center)
                    .font(theme::bold_font(16.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(cell.width() - 8.0)
                    .show(ui)
            })
            .inner;
        if fresh {
            output.response.request_focus();
            let len = edit.text.chars().count();
            output
                .state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(len),
                )));
            output.state.store(ui.ctx(), output.response.id);
        } else if output.response.lost_focus() {
            events.lost_focus = true;
        }
    }
}
