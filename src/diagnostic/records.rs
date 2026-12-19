//! Copies reçues du portail : rangées chez l'élève, une par épreuve.
use super::*;
use crate::model::Data;

/// Range une copie reçue. Refuse une deuxième copie pour la même épreuve
/// (l'enseignant doit d'abord effacer la première).
pub(crate) fn record_result(data: &mut Data, student_id: u64, result: TaskResult) -> bool {
    let Some(student) = data
        .classes
        .iter_mut()
        .flat_map(|c| &mut c.students)
        .find(|s| s.id == student_id)
    else {
        return false;
    };
    if result_of(&student.diagnostic, result.kind).is_some() {
        return false;
    }
    student.diagnostic.push(result);
    student.diagnostic.sort_by_key(|r| r.kind);
    true
}

/// Après une annulation (Ctrl+Z) : réintègre les copies reçues entre-temps.
/// Une copie d'élève ne doit jamais disparaître par une annulation ; pour
/// une même épreuve, la plus récente l'emporte.
pub(crate) fn carry_results(from: &Data, to: &mut Data) {
    for source in from.classes.iter().flat_map(|c| &c.students) {
        let Some(target) = to
            .classes
            .iter_mut()
            .flat_map(|c| &mut c.students)
            .find(|s| s.id == source.id)
        else {
            continue;
        };
        for result in &source.diagnostic {
            match target.diagnostic.iter_mut().find(|r| r.kind == result.kind) {
                Some(existing) if existing.submitted_at < result.submitted_at => {
                    *existing = result.clone();
                }
                Some(_) => {}
                None => {
                    target.diagnostic.push(result.clone());
                    target.diagnostic.sort_by_key(|r| r.kind);
                }
            }
        }
    }
}
