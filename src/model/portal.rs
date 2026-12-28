use super::*;

/// Alphabet sans caractères ambigus (0/O, 1/I/L) pour les codes imprimés.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub(crate) const ACCESS_CODE_LEN: usize = 5;
pub(crate) fn generate_access_code() -> String {
    let mut bytes = [0u8; ACCESS_CODE_LEN];
    if getrandom::fill(&mut bytes).is_err() {
        // Repli non cryptographique : le code reste modifiable par l’enseignant.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = (nanos >> (i * 8)) as u8;
        }
    }
    bytes
        .iter()
        .map(|b| CODE_ALPHABET[*b as usize % CODE_ALPHABET.len()] as char)
        .collect()
}
/// Normalise une saisie élève : majuscules, sans espaces ni tirets.
pub(crate) fn normalize_access_code(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}
/// Attribue les identifiants de QCM manquants ou dupliqués (QCM importés, copiés)
/// et les codes élèves manquants. Renvoie `true` si quelque chose a changé.
pub(crate) fn ensure_portal_ids(data: &mut Data) -> bool {
    let mut changed = false;
    data.next_quiz_id = data.next_quiz_id.max(1);
    for quiz in data.classes.iter().flat_map(|c| &c.quizzes) {
        data.next_quiz_id = data.next_quiz_id.max(quiz.id.saturating_add(1));
    }
    let mut seen = std::collections::HashSet::new();
    for class in &mut data.classes {
        for quiz in &mut class.quizzes {
            if quiz.id == 0 || !seen.insert(quiz.id) {
                quiz.id = data.next_quiz_id;
                data.next_quiz_id += 1;
                seen.insert(quiz.id);
                changed = true;
            }
        }
        for student in &mut class.students {
            if student.access_code.is_empty() {
                student.access_code = generate_access_code();
                changed = true;
            }
        }
    }
    changed
}
/// Recopie dans sa colonne du carnet (créée au besoin) la note de chaque
/// élève ayant une tentative pour ce QCM, ramenée au barème de la colonne.
/// Les autres cases (copie papier, ABS, NR) ne sont pas touchées.
#[cfg(test)]
pub(crate) fn sync_portal_grade(class: &mut Classroom, quiz_index: usize, period: &str) {
    let ids = class
        .quizzes
        .get(quiz_index)
        .map(|quiz| {
            quiz.attempts
                .iter()
                .map(|a| a.student_id)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    sync_portal_scores(class, quiz_index, period, &ids, true);
}
/// Recopie seulement la note des élèves `ids` : une tentative qui arrive ne
/// défait pas une note corrigée à la main pour un autre élève.
fn sync_portal_scores(
    class: &mut Classroom,
    quiz_index: usize,
    period: &str,
    ids: &[u64],
    french: bool,
) {
    let Some(quiz) = class.quizzes.get(quiz_index) else {
        return;
    };
    if quiz.attempts.is_empty() && !class.grades.iter().any(|g| g.quiz_id == Some(quiz.id)) {
        return;
    }
    let (quiz_id, title, questions) = (quiz.id, quiz.title.clone(), quiz.questions.len());
    let attempts = quiz.attempts.clone();
    let grade_index = match class.grades.iter().position(|g| g.quiz_id == Some(quiz_id)) {
        Some(index) => index,
        None => {
            class.grades.push(Grade {
                title: format!("{} — {title}", if french { "Rallye" } else { "QCM" }),
                max: questions.max(1) as f32,
                coefficient: 1.0,
                period: period.to_owned(),
                quiz_id: Some(quiz_id),
                ..Grade::default()
            });
            class.grades.len() - 1
        }
    };
    let grade = &mut class.grades[grade_index];
    for attempt in attempts.iter().filter(|a| ids.contains(&a.student_id)) {
        if !class.students.iter().any(|s| s.id == attempt.student_id) {
            continue;
        }
        let score =
            (attempt.total > 0).then_some(attempt.score as f32 * grade.max / attempt.total as f32);
        grade.marks.remove(&attempt.student_id);
        grade.scores_by_student_id.insert(attempt.student_id, score);
    }
}
/// Enregistre une tentative reçue du portail. Refuse un doublon (une seule tentative).
pub(crate) fn record_portal_attempt(
    data: &mut Data,
    quiz_id: u64,
    attempt: PortalAttempt,
    period: &str,
) -> bool {
    let french = data.french;
    for class in &mut data.classes {
        let Some(quiz_index) = class.quizzes.iter().position(|q| q.id == quiz_id) else {
            continue;
        };
        if !class.students.iter().any(|s| s.id == attempt.student_id)
            || class.quizzes[quiz_index]
                .attempt_of(attempt.student_id)
                .is_some()
        {
            return false;
        }
        let student_id = attempt.student_id;
        class.quizzes[quiz_index].attempts.push(attempt);
        sync_portal_scores(class, quiz_index, period, &[student_id], french);
        return true;
    }
    false
}
/// Autorise une nouvelle tentative : retire l’ancienne et sa note.
pub(crate) fn reset_portal_attempt(class: &mut Classroom, quiz_index: usize, student_id: u64) {
    if let Some(quiz) = class.quizzes.get_mut(quiz_index) {
        quiz.attempts.retain(|a| a.student_id != student_id);
        let quiz_id = quiz.id;
        if let Some(grade) = class.grades.iter_mut().find(|g| g.quiz_id == Some(quiz_id)) {
            grade.scores_by_student_id.insert(student_id, None);
        }
    }
}
/// Après une annulation (Ctrl+Z) : réintègre les tentatives reçues entre-temps.
/// Une réponse d’élève ne doit jamais disparaître du carnet par une annulation.
/// Pour un même élève, la tentative la plus récente l’emporte.
pub(crate) fn carry_portal_attempts(from: &Data, to: &mut Data, period: &str) {
    let french = from.french;
    let received: std::collections::HashMap<u64, &Vec<PortalAttempt>> = from
        .classes
        .iter()
        .flat_map(|c| &c.quizzes)
        .map(|q| (q.id, &q.attempts))
        .collect();
    for class in &mut to.classes {
        for index in 0..class.quizzes.len() {
            let Some(incoming) = received.get(&class.quizzes[index].id) else {
                continue;
            };
            let mut changed = Vec::new();
            for attempt in incoming.iter() {
                if !class.students.iter().any(|s| s.id == attempt.student_id) {
                    continue;
                }
                let attempts = &mut class.quizzes[index].attempts;
                match attempts
                    .iter_mut()
                    .find(|a| a.student_id == attempt.student_id)
                {
                    Some(existing) if existing.submitted_at < attempt.submitted_at => {
                        *existing = attempt.clone();
                        changed.push(attempt.student_id);
                    }
                    Some(_) => {}
                    None => {
                        attempts.push(attempt.clone());
                        changed.push(attempt.student_id);
                    }
                }
            }
            if !changed.is_empty() {
                sync_portal_scores(class, index, period, &changed, french);
            }
        }
    }
}
