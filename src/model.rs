use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Data {
    pub(crate) classes: Vec<Classroom>,
    pub(crate) active_class: usize,
    #[serde(default)]
    pub(crate) next_student_id: u64,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Classroom {
    pub(crate) name: String,
    pub(crate) students: Vec<Student>,
    pub(crate) grades: Vec<Grade>,
    /// Hérité (≤ 1.1, références par position). Lu seulement par `migrate_data`,
    /// puis vidé ; toujours écrit pour qu’une version antérieure relise le fichier.
    #[serde(default, rename = "seats")]
    pub(crate) legacy_seats: Vec<Option<usize>>,
    #[serde(default = "default_class_icon")]
    pub(crate) icon: String,
    #[serde(default)]
    pub(crate) quizzes: Vec<Quiz>,
    #[serde(default)]
    pub(crate) plans: Vec<SeatingPlan>,
    #[serde(default)]
    pub(crate) current_plan: usize,
    #[serde(default)]
    pub(crate) periods: Vec<String>,
    #[serde(default)]
    pub(crate) appreciations: Vec<Appreciation>,
    #[serde(default)]
    pub(crate) quiz_folders: Vec<String>,
    #[serde(default)]
    pub(crate) wheel_excluded_ids: Vec<u64>,
    #[serde(default = "default_desk_id")]
    pub(crate) next_desk_id: u64,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Student {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) first: String,
    pub(crate) last: String,
    #[serde(default)]
    pub(crate) photo: Option<String>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Grade {
    pub(crate) title: String,
    pub(crate) date: String,
    pub(crate) max: f32,
    /// Hérité (≤ 1.1, références par position). Lu seulement par `migrate_data`,
    /// puis vidé ; toujours écrit pour qu’une version antérieure relise le fichier.
    #[serde(default, rename = "scores")]
    pub(crate) legacy_scores: Vec<Option<f32>>,
    #[serde(default)]
    pub(crate) scores_by_student_id: std::collections::HashMap<u64, Option<f32>>,
    #[serde(default = "default_coefficient")]
    pub(crate) coefficient: f32,
    #[serde(default = "default_period")]
    pub(crate) period: String,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct SeatingPlan {
    pub(crate) name: String,
    pub(crate) rows: usize,
    pub(crate) columns: usize,
    /// Hérité (≤ 1.1, références par position). Lu seulement par `migrate_data`,
    /// puis vidé ; toujours écrit pour qu’une version antérieure relise le fichier.
    #[serde(default, rename = "seats")]
    pub(crate) legacy_seats: Vec<Option<usize>>,
    #[serde(default)]
    pub(crate) student_ids: Vec<Option<u64>>,
    #[serde(default)]
    pub(crate) desk_positions: Vec<DeskPosition>,
    #[serde(default)]
    pub(crate) desk_positions_initialized: bool,
}
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
pub(crate) struct DeskPosition {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) student_id: u64,
    pub(crate) x: f32,
    pub(crate) y: f32,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Appreciation {
    /// Hérité (≤ 1.1, références par position). Lu seulement par `migrate_data`,
    /// puis vidé ; toujours écrit pour qu’une version antérieure relise le fichier.
    #[serde(default, rename = "student")]
    pub(crate) legacy_student: usize,
    pub(crate) period: String,
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) student_id: u64,
}
impl Grade {
    /// Note d’un élève, identifié par son id stable (jamais par sa position).
    pub(crate) fn score_for(&self, student_id: u64) -> Option<f32> {
        self.scores_by_student_id
            .get(&student_id)
            .copied()
            .flatten()
    }
    /// Associe `scores[i]` à `students[i]`, en écrasant les notes précédentes.
    pub(crate) fn set_scores(&mut self, students: &[Student], scores: &[Option<f32>]) {
        self.scores_by_student_id = students
            .iter()
            .zip(scores)
            .map(|(student, score)| (student.id, *score))
            .collect();
    }
}
impl Classroom {
    pub(crate) fn appreciation_for(&self, student_id: u64, period: &str) -> Option<&Appreciation> {
        self.appreciations
            .iter()
            .find(|a| a.student_id == student_id && a.period == period)
    }
}
pub(crate) fn default_coefficient() -> f32 {
    1.0
}
pub(crate) fn default_period() -> String {
    "Trimestre 1".into()
}
pub(crate) fn default_class_icon() -> String {
    "📘".into()
}
pub(crate) fn default_desk_id() -> u64 {
    1
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Quiz {
    pub(crate) title: String,
    pub(crate) questions: Vec<Question>,
    pub(crate) responses: Vec<Option<usize>>,
    #[serde(default)]
    pub(crate) published: bool,
    #[serde(default)]
    pub(crate) sessions: Vec<QuizSession>,
    #[serde(default)]
    pub(crate) folder: Option<String>,
    #[serde(default)]
    pub(crate) shuffle_questions: bool,
    #[serde(default)]
    pub(crate) shuffle_answers: bool,
    #[serde(default)]
    pub(crate) timer_seconds: u32,
}
#[derive(Clone)]
pub(crate) struct ServerState {
    pub(crate) students: Vec<(u64, String)>,
    pub(crate) quiz: Quiz,
    pub(crate) session: QuizSession,
    pub(crate) public_quiz: crate::server::PublicQuiz,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct QuizSession {
    pub(crate) code: String,
    pub(crate) active: bool,
    pub(crate) results: Vec<QuizResult>,
    #[serde(default)]
    pub(crate) tokens: Vec<(String, String)>,
    #[serde(default)]
    pub(crate) question_stats: Vec<Vec<usize>>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct QuizResult {
    pub(crate) student: String,
    pub(crate) answers: Vec<usize>,
    #[serde(default)]
    pub(crate) student_id: Option<u64>,
    pub(crate) score: usize,
    #[serde(default)]
    pub(crate) multi_answers: Option<Vec<Vec<usize>>>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Question {
    pub(crate) prompt: String,
    pub(crate) choices: Vec<String>,
    pub(crate) correct: usize,
    #[serde(default)]
    pub(crate) correct_answers: Vec<usize>,
}
pub(crate) fn remove_student_records(
    class: &mut Classroom,
    index: usize,
    clear_all_tokens: bool,
) -> Option<String> {
    if index >= class.students.len() {
        return None;
    }
    let removed = class.students.remove(index);
    let student_id = removed.id;
    let student_name = format!("{} {}", removed.first, removed.last);
    for grade in &mut class.grades {
        grade.scores_by_student_id.remove(&student_id);
    }
    class
        .appreciations
        .retain(|appreciation| appreciation.student_id != student_id);
    class.wheel_excluded_ids.retain(|&id| id != student_id);
    for plan in &mut class.plans {
        for id in &mut plan.student_ids {
            if *id == Some(student_id) {
                *id = None;
            }
        }
        for desk in &mut plan.desk_positions {
            if desk.student_id == student_id {
                desk.student_id = 0;
            }
        }
    }
    for quiz in &mut class.quizzes {
        for session in &mut quiz.sessions {
            session.results.retain(|result| {
                result.student_id != Some(student_id)
                    && !result.student.eq_ignore_ascii_case(&student_name)
            });
            if clear_all_tokens {
                session.tokens.clear();
            } else {
                session
                    .tokens
                    .retain(|(name, _)| !name.eq_ignore_ascii_case(&student_name));
            }
        }
    }
    removed.photo
}

impl Classroom {
    pub(crate) fn new(name: String) -> Self {
        let primary_plan = SeatingPlan {
            name: "Plan principal".into(),
            rows: 4,
            columns: 6,
            legacy_seats: vec![],
            student_ids: vec![None; 24],
            desk_positions: vec![],
            desk_positions_initialized: true,
        };
        Self {
            name,
            students: vec![],
            grades: vec![],
            legacy_seats: vec![],
            icon: "📘".into(),
            quizzes: vec![],
            plans: vec![primary_plan],
            current_plan: 0,
            periods: vec![
                "Trimestre 1".into(),
                "Trimestre 2".into(),
                "Trimestre 3".into(),
            ],
            appreciations: vec![],
            quiz_folders: vec![],
            wheel_excluded_ids: vec![],
            next_desk_id: 1,
        }
    }
}
pub(crate) fn migrate_data(data: &mut Data) {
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
                plan.desk_positions = class
                    .students
                    .iter()
                    .enumerate()
                    .map(|(index, student)| DeskPosition {
                        id: index as u64 + 1,
                        student_id: student.id,
                        x: 0.08 + (index % 4) as f32 * 0.21,
                        y: 0.15 + (index / 4) as f32 * 0.20,
                    })
                    .collect();
                plan.desk_positions_initialized = true;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn student(id: u64, first: &str, last: &str) -> Student {
        Student {
            id,
            first: first.into(),
            last: last.into(),
            photo: None,
        }
    }

    #[test]
    fn migration_assigns_stable_student_ids_and_preserves_grade_values() {
        let mut data = Data {
            classes: vec![Classroom {
                students: vec![student(0, "Ada", "Lovelace")],
                grades: vec![Grade {
                    title: "Test".into(),
                    legacy_scores: vec![Some(17.0)],
                    ..Grade::default()
                }],
                ..Classroom::default()
            }],
            ..Data::default()
        };
        migrate_data(&mut data);
        let class = &data.classes[0];
        let id = class.students[0].id;
        assert_ne!(id, 0);
        assert_eq!(class.grades[0].score_for(id), Some(17.0));
        assert!(class.grades[0].legacy_scores.is_empty());
        let next_id = data.next_student_id;
        migrate_data(&mut data);
        assert_eq!(data.classes[0].students[0].id, id);
        assert_eq!(data.next_student_id, next_id);
        assert_eq!(data.classes[0].grades[0].score_for(id), Some(17.0));
    }

    #[test]
    fn ambiguous_legacy_quiz_names_are_not_linked_to_an_arbitrary_student() {
        let mut data = Data {
            classes: vec![Classroom {
                students: vec![student(0, "Sam", "Lee"), student(0, "Sam", "Lee")],
                quizzes: vec![Quiz {
                    sessions: vec![QuizSession {
                        results: vec![QuizResult {
                            student: "Sam Lee".into(),
                            ..QuizResult::default()
                        }],
                        ..QuizSession::default()
                    }],
                    ..Quiz::default()
                }],
                ..Classroom::default()
            }],
            ..Data::default()
        };
        migrate_data(&mut data);
        assert_eq!(
            data.classes[0].quizzes[0].sessions[0].results[0].student_id,
            None
        );
    }

    /// Fichier écrit par la version 1.0 : références uniquement par position.
    const LEGACY_FILE: &str = r#"{
        "active_class": 0,
        "classes": [{
            "name": "5e B",
            "students": [
                {"first": "Ada", "last": "Lovelace"},
                {"first": "Alan", "last": "Turing"}
            ],
            "grades": [{"title": "Dictée", "date": "", "max": 20.0, "scores": [null, 14.5]}],
            "seats": [1, null, 0],
            "appreciations": [
                {"student": 1, "period": "Trimestre 1", "text": "Sérieux"},
                {"student": 7, "period": "Trimestre 1", "text": "Orpheline"}
            ]
        }]
    }"#;

    #[test]
    fn legacy_index_based_file_is_migrated_to_stable_ids() {
        let mut data: Data = serde_json::from_str(LEGACY_FILE).unwrap();
        migrate_data(&mut data);
        let class = &data.classes[0];
        let (ada, alan) = (class.students[0].id, class.students[1].id);
        assert_ne!(ada, alan);
        assert_eq!(class.grades[0].score_for(ada), None);
        assert_eq!(class.grades[0].score_for(alan), Some(14.5));
        assert_eq!(class.grades[0].coefficient, 1.0);
        assert_eq!(class.plans.len(), 1);
        assert_eq!(
            &class.plans[0].student_ids[..3],
            &[Some(alan), None, Some(ada)]
        );
        assert_eq!(
            class.appreciations.len(),
            1,
            "l’appréciation orpheline est retirée"
        );
        assert_eq!(
            class.appreciation_for(alan, "Trimestre 1").unwrap().text,
            "Sérieux"
        );
        assert!(class.legacy_seats.is_empty());
        assert!(class.plans[0].legacy_seats.is_empty());
    }

    #[test]
    fn saved_file_keeps_legacy_keys_so_older_versions_can_still_read_it() {
        let mut data: Data = serde_json::from_str(LEGACY_FILE).unwrap();
        migrate_data(&mut data);
        let json = serde_json::to_value(&data).unwrap();
        let class = &json["classes"][0];
        assert_eq!(class["seats"], serde_json::json!([]));
        assert_eq!(class["grades"][0]["scores"], serde_json::json!([]));
        assert_eq!(class["plans"][0]["seats"], serde_json::json!([]));
        assert_eq!(class["appreciations"][0]["student"], 0);
        // Relu par la version courante, le fichier redonne les mêmes notes.
        let mut reloaded: Data = serde_json::from_value(json).unwrap();
        migrate_data(&mut reloaded);
        let alan = reloaded.classes[0].students[1].id;
        assert_eq!(reloaded.classes[0].grades[0].score_for(alan), Some(14.5));
    }

    #[test]
    fn removing_a_student_never_shifts_other_students_grades() {
        let mut class = Classroom::new("6e A".into());
        class.students = vec![
            student(1, "Ada", "Lovelace"),
            student(2, "Alan", "Turing"),
            student(3, "Grace", "Hopper"),
        ];
        let mut grade = Grade {
            max: 20.0,
            coefficient: 1.0,
            ..Grade::default()
        };
        grade.set_scores(&class.students, &[Some(8.0), Some(12.0), Some(16.0)]);
        class.grades.push(grade);
        remove_student_records(&mut class, 0, false);
        assert_eq!(class.grades[0].score_for(1), None);
        assert_eq!(class.grades[0].score_for(2), Some(12.0));
        assert_eq!(class.grades[0].score_for(3), Some(16.0));
        assert!(remove_student_records(&mut class, 9, false).is_none());
    }

    #[test]
    fn remove_student_records_updates_appreciations_desks_and_exclusions() {
        let mut class = Classroom::new("6e A".into());
        class.students = vec![
            Student {
                photo: Some("/tmp/ada.png".into()),
                ..student(10, "Ada", "Lovelace")
            },
            student(11, "Alan", "Turing"),
        ];
        class.appreciations = vec![
            Appreciation {
                legacy_student: 0,
                student_id: 10,
                period: "Trimestre 1".into(),
                text: "Très bien".into(),
            },
            Appreciation {
                legacy_student: 0,
                student_id: 11,
                period: "Trimestre 1".into(),
                text: "Excellent".into(),
            },
        ];
        class.wheel_excluded_ids = vec![10, 11];
        class.plans[0].desk_positions = vec![
            DeskPosition {
                id: 1,
                student_id: 10,
                x: 0.1,
                y: 0.1,
            },
            DeskPosition {
                id: 2,
                student_id: 11,
                x: 0.4,
                y: 0.1,
            },
        ];
        let removed_photo = remove_student_records(&mut class, 0, true);
        assert_eq!(removed_photo.as_deref(), Some("/tmp/ada.png"));
        assert_eq!(class.students.len(), 1);
        assert_eq!(class.students[0].id, 11);
        assert_eq!(class.appreciations.len(), 1);
        assert_eq!(class.appreciations[0].student_id, 11);
        assert_eq!(class.wheel_excluded_ids, vec![11]);
        assert_eq!(class.plans[0].desk_positions[0].student_id, 0);
        assert_eq!(class.plans[0].desk_positions[1].student_id, 11);
    }
}
