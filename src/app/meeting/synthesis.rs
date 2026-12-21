//! Synthèse des trimestres sous l'araignée.
use super::*;

impl ClasseFacileApp {
    /// Relit la synthèse dans le PDF, sans toucher aux moyennes (peut-être
    /// déjà corrigées à la main).
    pub(super) fn reread_synthesis(&mut self, student_id: u64, period: &str) {
        let Some(path) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == student_id))
            .and_then(|s| crate::bulletin::find(&s.bulletins, period))
            .map(|b| b.path.clone())
        else {
            return;
        };
        let parsed = match crate::bulletin::read_pdf(Path::new(&path)) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.toast(format!("Lecture impossible : {error}."));
                return;
            }
        };
        if parsed.summary.is_empty() && parsed.mention.is_empty() && parsed.attendance.is_empty() {
            self.toast("Aucune synthèse trouvée dans ce PDF : saisissez-la avec « Saisir ».");
            return;
        }
        self.push_undo_snapshot();
        if let Some(b) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == student_id))
            .and_then(|s| s.bulletins.iter_mut().find(|b| b.period == period))
        {
            b.summary = parsed.summary;
            b.mention = parsed.mention;
            b.attendance = parsed.attendance;
        }
        save(&self.data);
        self.toast(format!("Synthèse du {period} relue."));
    }
}

pub(super) enum SynthesisAction {
    Edit(String),
    Reread(String),
}

/// Sous les matières : mention, assiduité et appréciation globale du
/// trimestre affiché ; s'il n'y en a pas, de quoi la relire ou la saisir.
pub(super) fn synthesis(ui: &mut egui::Ui, b: &Bulletin, dark: bool) -> Option<SynthesisAction> {
    let muted = theme::muted(dark);
    if !b.has_synthesis() {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Pas de synthèse pour ce trimestre.").color(muted));
            if Path::new(&b.path).is_file() && ClasseFacileApp::quiet_button(ui, "Relire le PDF") {
                action = Some(SynthesisAction::Reread(b.period.clone()));
            }
            if ClasseFacileApp::quiet_button(ui, "Saisir") {
                action = Some(SynthesisAction::Edit(b.period.clone()));
            }
        });
        return action;
    }
    if !b.summary.is_empty() {
        let mut job = egui::text::LayoutJob::default();
        let style = ui.style();
        RichText::new("Synthèse : ")
            .family(theme::bold())
            .color(theme::text(dark))
            .append_to(
                &mut job,
                style,
                egui::FontSelection::Default,
                egui::Align::Min,
            );
        RichText::new(&b.summary)
            .color(theme::text(dark))
            .append_to(
                &mut job,
                style,
                egui::FontSelection::Default,
                egui::Align::Min,
            );
        ui.add(egui::Label::new(job).wrap());
    }
    if !b.attendance.is_empty() {
        ui.add(egui::Label::new(RichText::new(&b.attendance).size(12.5).color(muted)).wrap());
    }
    None
}
