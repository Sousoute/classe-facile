use super::*;

pub(crate) fn migrate_data(data: &mut Data) {
    migrate_records(data);
    ensure_portal_ids(data);
    crate::diagnostic::ensure_tasks(&mut data.diagnostic);
}
fn migrate_records(data: &mut Data) {
    data.next_student_id = data.next_student_id.max(1);
    for class in &mut data.classes {
        for student in &mut class.students {
            if student.id == 0 {
                student.id = data.next_student_id;
                data.next_student_id = data.next_student_id.saturating_add(1).max(1);
            } else {
                data.next_student_id = data.next_student_id.max(student.id.saturating_add(1));
            }
        }
        for grade in &mut class.grades {
            if grade.scores_by_student_id.is_empty() {
                grade.scores_by_student_id = class
                    .students
                    .iter()
                    .zip(&grade.legacy_scores)
                    .map(|(student, score)| (student.id, *score))
                    .collect();
            }
            grade.legacy_scores.clear();
        }
        for plan in &mut class.plans {
            for desk in &mut plan.desk_positions {
                if desk.id == 0 {
                    desk.id = data.next_student_id.saturating_add(class.next_desk_id);
                    class.next_desk_id = class.next_desk_id.saturating_add(1);
                }
                class.next_desk_id = class.next_desk_id.max(desk.id.saturating_add(1));
            }
            if !plan.desk_positions_initialized {
                let positions = crate::plan::Arrangement::Rows.positions(class.students.len(), 1.0);
                plan.desk_positions = class
                    .students
                    .iter()
                    .zip(positions)
                    .map(|(student, (x, y))| {
                        let id = class.next_desk_id;
                        class.next_desk_id = class.next_desk_id.saturating_add(1);
                        DeskPosition {
                            id,
                            student_id: student.id,
                            x,
                            y,
                        }
                    })
                    .collect();
                plan.desk_positions_initialized = true;
            }
            // Plans des versions ≤ 1.10 : au-delà de 20 élèves, des bureaux étaient
            // posés hors de la salle. On les remet en rangées, chacun à sa place.
            let scale = crate::plan::scale(plan);
            if plan
                .desk_positions
                .iter()
                .any(|desk| !crate::plan::inside(desk, scale))
            {
                let students = plan.desk_positions.len();
                crate::plan::arrange(
                    plan,
                    crate::plan::Arrangement::Rows,
                    students,
                    &mut class.next_desk_id,
                );
            }
            if plan.student_ids.is_empty() {
                plan.student_ids = plan
                    .legacy_seats
                    .iter()
                    .map(|seat| {
                        seat.and_then(|index| class.students.get(index).map(|student| student.id))
                    })
                    .collect();
            }
            plan.legacy_seats.clear();
        }
        for appreciation in &mut class.appreciations {
            if appreciation.student_id == 0 {
                appreciation.student_id = class
                    .students
                    .get(appreciation.legacy_student)
                    .map(|student| student.id)
                    .unwrap_or_default();
            }
            appreciation.legacy_student = 0;
        }
        let students = &class.students;
        class.appreciations.retain(|appreciation| {
            students
                .iter()
                .any(|student| student.id == appreciation.student_id)
        });
        for quiz in &mut class.quizzes {
            for session in &mut quiz.sessions {
                for result in &mut session.results {
                    if result.student_id.is_none() {
                        let mut matches = class.students.iter().filter(|student| {
                            format!("{} {}", student.first, student.last)
                                .eq_ignore_ascii_case(&result.student)
                        });
                        let found = matches.next().map(|student| student.id);
                        result.student_id = if matches.next().is_none() {
                            found
                        } else {
                            None
                        };
                    }
                }
            }
        }
        if class.periods.is_empty() {
            class.periods = vec![
                "Trimestre 1".into(),
                "Trimestre 2".into(),
                "Trimestre 3".into(),
            ];
        }
        if class.plans.is_empty() {
            let seats = if class.legacy_seats.is_empty() {
                vec![None; 24]
            } else {
                class.legacy_seats.clone()
            };
            let columns = 6;
            let rows = seats.len().div_ceil(columns).max(1);
            class.plans.push(SeatingPlan {
                name: "Plan principal".into(),
                rows,
                columns,
                student_ids: seats
                    .iter()
                    .map(|seat| {
                        seat.and_then(|index| class.students.get(index).map(|student| student.id))
                    })
                    .collect(),
                legacy_seats: vec![],
                desk_positions: vec![],
                desk_positions_initialized: false,
                desk_scale: None,
            });
            class.current_plan = 0;
        }
        class.legacy_seats.clear();
        class.current_plan = class.current_plan.min(class.plans.len().saturating_sub(1));
        for grade in &mut class.grades {
            if grade.period.is_empty() {
                grade.period = "Trimestre 1".into();
            }
        }
    }
    // Après la migration (les références par position sont alors des
    // identifiants) : les élèves dans l'ordre choisi.
    data.sort_students();
}
