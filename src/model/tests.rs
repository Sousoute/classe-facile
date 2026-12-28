use super::*;

/// Les QCM fournis dans `qcm/` doivent rester importables tels quels.
#[test]
fn bundled_quiz_files_are_importable() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qcm");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let text = std::fs::read_to_string(&path).unwrap();
            let quizzes =
                parse_quiz_file(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(quizzes.iter().all(|q| q.questions.len() == 20));
        }
    }
}

fn student(id: u64, first: &str, last: &str) -> Student {
    Student {
        id,
        first: first.into(),
        last: last.into(),
        photo: None,
        access_code: String::new(),
        spoken: String::new(),
        ..Default::default()
    }
}

#[test]
fn lsu_is_one_file_per_student_and_old_files_still_load() {
    let file = |period: &str, path: &str| LsuFile {
        period: period.into(),
        path: path.into(),
        name: "lsu.pdf".into(),
    };
    let mut files = vec![file("Trimestre 1", "/a.pdf"), file("Trimestre 2", "/b.pdf")];
    attach_lsu(&mut files, file("", "/c.pdf"));
    assert_eq!(files, vec![file("", "/c.pdf")]);
    // Un LSU des versions 1.11 à 1.14 (avec période) se relit…
    let old: LsuFile =
        serde_json::from_str(r#"{"period":"Trimestre 1","path":"/a.pdf","name":"a.pdf"}"#).unwrap();
    assert_eq!(old.path, "/a.pdf");
    // … et la période reste écrite, pour qu'elles relisent le nouveau.
    assert!(
        serde_json::to_string(&file("", "/c.pdf"))
            .unwrap()
            .contains("\"period\"")
    );
    // Fichier des versions précédentes : ni commentaire ni LSU.
    let old: Student = serde_json::from_str(r#"{"id":3,"first":"Léa","last":"Martin"}"#).unwrap();
    assert!(old.comment.is_empty() && old.lsu.is_empty());
    // Rien n'est écrit pour un élève sans commentaire ni LSU.
    let json = serde_json::to_string(&old).unwrap();
    assert!(!json.contains("comment") && !json.contains("lsu"));
}

#[test]
fn desks_left_outside_the_room_by_old_versions_are_put_back_in_rows() {
    let mut class = Classroom::new("5e B".into());
    class.students = (1..=28)
        .map(|id| Student {
            id,
            first: format!("Élève {id}"),
            ..Default::default()
        })
        .collect();
    // Disposition des versions ≤ 1.10 : 4 par ligne, la 6e ligne hors de la salle.
    class.plans[0].desk_positions = (0..28u64)
        .map(|i| DeskPosition {
            id: i + 1,
            student_id: i + 1,
            x: 0.08 + (i % 4) as f32 * 0.21,
            y: 0.15 + (i / 4) as f32 * 0.20,
        })
        .collect();
    let mut data = Data {
        classes: vec![class],
        ..Default::default()
    };
    migrate_data(&mut data);
    let plan = &data.classes[0].plans[0];
    assert_eq!(plan.desk_positions.len(), 28);
    assert!(
        plan.desk_positions
            .iter()
            .all(|d| crate::plan::inside(d, 1.0))
    );
    for id in 1..=28 {
        assert!(plan.desk_positions.iter().any(|d| d.student_id == id));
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
fn rubric_grade_scores_follow_clicks_and_scale() {
    let mut grade = Grade {
        title: "Récitation".into(),
        max: 20.0,
        rubric: Some(crate::rubric::default_rubrics().remove(0)),
        ..Grade::default()
    };
    for (criterion, level) in [(0, 0), (1, 1), (2, 0), (3, 1), (4, 1)] {
        grade.toggle_rubric_level(7, criterion, level);
    }
    assert_eq!(grade.score_for(7), Some(15.5));
    // Recliquer sur la même case la décoche.
    grade.toggle_rubric_level(7, 4, 1);
    assert_eq!(grade.rubric_choices_of(7)[4], None);
    grade.toggle_rubric_level(7, 4, 1);
    grade.max = 10.0;
    grade.refresh_rubric_scores();
    assert_eq!(grade.score_for(7), Some(7.75));
    // Hors grille : ignoré.
    grade.toggle_rubric_level(7, 9, 0);
    grade.toggle_rubric_level(7, 0, 9);
    assert_eq!(grade.score_for(7), Some(7.75));
    grade.clear_rubric(7);
    assert_eq!(grade.score_for(7), None);
    // Un ancien fichier sans grilles reçoit les modèles proposés.
    let data: Data = serde_json::from_str(r#"{"classes":[],"active_class":0}"#).unwrap();
    assert_eq!(data.rubrics.len(), 2);
    let empty: Data =
        serde_json::from_str(r#"{"classes":[],"active_class":0,"rubrics":[]}"#).unwrap();
    assert!(empty.rubrics.is_empty());
}

#[test]
fn cells_accept_scores_fractions_and_marks() {
    assert_eq!(parse_cell(" 12,5 ", 20.0), Some(CellValue::Score(12.5)));
    assert_eq!(parse_cell("7/10", 20.0), Some(CellValue::Score(14.0)));
    assert_eq!(parse_cell("ABS", 20.0), Some(CellValue::Mark(Mark::Abs)));
    assert_eq!(parse_cell("nr", 20.0), Some(CellValue::Mark(Mark::Nr)));
    assert_eq!(parse_cell("Disp", 20.0), Some(CellValue::Mark(Mark::Disp)));
    assert_eq!(parse_cell("", 20.0), Some(CellValue::Empty));
    assert_eq!(parse_cell("21", 20.0), None);
    assert_eq!(parse_cell("-1", 20.0), None);
    assert_eq!(parse_cell("12/10", 20.0), None);
    assert_eq!(parse_cell("douze", 20.0), None);
    let mut grade = Grade {
        max: 20.0,
        coefficient: 1.0,
        ..Grade::default()
    };
    grade.set_cell(1, CellValue::Mark(Mark::Abs));
    grade.set_cell(2, CellValue::Mark(Mark::Nr));
    grade.set_cell(3, CellValue::Score(15.0));
    assert_eq!(grade.score_for(1), None);
    assert_eq!(grade.score_for(2), Some(0.0));
    assert_eq!(grade.cell_text(1), "ABS");
    assert_eq!(grade.cell_text(2), "NR");
    assert_eq!(grade.cell_text(3), "15");
    // ABS ne compte pas, NR compte 0.
    let average = crate::stats::weighted_average_20(
        [1, 2, 3].map(|id| (grade.score_for(id), grade.max, grade.coefficient)),
    );
    assert_eq!(average, Some(7.5));
    // Une note posée par-dessus (ancienne version) masque la mention.
    grade.scores_by_student_id.insert(1, Some(9.0));
    assert_eq!(grade.mark_for(1), None);
    grade.set_cell(2, CellValue::Empty);
    assert_eq!(grade.cell_text(2), "");
    assert!(!grade.marks.contains_key(&2));
    assert_eq!(format_score(12.5), "12,5");
    assert_eq!(format_score(13.75), "13,75");
}

#[test]
fn renaming_a_tab_moves_its_grades_and_appreciations() {
    let mut class = Classroom::new("6e C".into());
    class.grades.push(Grade {
        title: "Dictée".into(),
        period: "Trimestre 1".into(),
        max: 20.0,
        ..Grade::default()
    });
    class.appreciations.push(Appreciation {
        legacy_student: 0,
        period: "Trimestre 1".into(),
        text: "Bien".into(),
        student_id: 1,
    });
    assert!(class.rename_period("Trimestre 1", "Premier trimestre"));
    assert_eq!(class.grades[0].period, "Premier trimestre");
    assert_eq!(class.appreciations[0].period, "Premier trimestre");
    assert!(!class.rename_period("Premier trimestre", "Trimestre 2"));
    assert!(!class.remove_period("Premier trimestre"));
    assert!(class.remove_period("Trimestre 3"));
    assert!(!class.periods.contains(&"Trimestre 3".to_owned()));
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

fn rally_data() -> Data {
    let mut class = Classroom::new("6e A".into());
    class.students = vec![student(1, "Ada", "Lovelace"), student(2, "Alan", "Turing")];
    class.quizzes = vec![Quiz {
        id: 7,
        title: "Le Petit Prince".into(),
        portal: true,
        questions: vec![Question::default(); 10],
        ..Quiz::default()
    }];
    Data {
        classes: vec![class],
        ..Data::default()
    }
}
fn attempt(student_id: u64, score: usize, at: u64) -> PortalAttempt {
    PortalAttempt {
        student_id,
        score,
        total: 10,
        answers: vec![],
        submitted_at: at,
    }
}

#[test]
fn portal_attempt_creates_one_gradebook_column_per_quiz() {
    let mut data = rally_data();
    data.set_french(true);
    assert!(record_portal_attempt(
        &mut data,
        7,
        attempt(1, 8, 100),
        "Trimestre 2"
    ));
    assert!(record_portal_attempt(
        &mut data,
        7,
        attempt(2, 5, 101),
        "Trimestre 2"
    ));
    let class = &data.classes[0];
    assert_eq!(class.grades.len(), 1);
    let grade = &class.grades[0];
    assert_eq!(grade.title, "Rallye — Le Petit Prince");
    assert_eq!((grade.max, grade.coefficient), (10.0, 1.0));
    assert_eq!(grade.period, "Trimestre 2");
    assert_eq!(grade.quiz_id, Some(7));
    assert_eq!(grade.score_for(1), Some(8.0));
    assert_eq!(grade.score_for(2), Some(5.0));
}

#[test]
fn portal_refuses_second_attempt_unknown_quiz_and_foreign_student() {
    let mut data = rally_data();
    assert!(record_portal_attempt(
        &mut data,
        7,
        attempt(1, 8, 100),
        "T1"
    ));
    assert!(!record_portal_attempt(
        &mut data,
        7,
        attempt(1, 10, 200),
        "T1"
    ));
    assert!(!record_portal_attempt(
        &mut data,
        99,
        attempt(1, 3, 200),
        "T1"
    ));
    assert!(!record_portal_attempt(
        &mut data,
        7,
        attempt(42, 3, 200),
        "T1"
    ));
    assert_eq!(data.classes[0].grades[0].score_for(1), Some(8.0));
}

#[test]
fn teacher_column_scale_is_respected_and_reset_clears_the_grade() {
    let mut data = rally_data();
    record_portal_attempt(&mut data, 7, attempt(1, 8, 100), "T1");
    // L'enseignant passe la colonne sur 20 : la note suit.
    data.classes[0].grades[0].max = 20.0;
    sync_portal_grade(&mut data.classes[0], 0, "T1");
    assert_eq!(data.classes[0].grades[0].score_for(1), Some(16.0));
    reset_portal_attempt(&mut data.classes[0], 0, 1);
    assert!(data.classes[0].quizzes[0].attempts.is_empty());
    assert_eq!(data.classes[0].grades[0].score_for(1), None);
    assert!(record_portal_attempt(
        &mut data,
        7,
        attempt(1, 9, 300),
        "T1"
    ));
    assert_eq!(data.classes[0].grades[0].score_for(1), Some(18.0));
}

#[test]
fn undo_never_loses_attempts_received_in_between() {
    let before = rally_data();
    let mut now = before.clone();
    record_portal_attempt(&mut now, 7, attempt(2, 6, 100), "T1");
    let mut restored = before.clone();
    carry_portal_attempts(&now, &mut restored, "T1");
    assert_eq!(restored.classes[0].quizzes[0].attempts.len(), 1);
    assert_eq!(restored.classes[0].grades[0].score_for(2), Some(6.0));
    // Un élève effacé puis restauré par l'annulation retrouve sa tentative.
    let mut erased = now.clone();
    remove_student_records(&mut erased.classes[0], 1, false);
    let mut back = now.clone();
    carry_portal_attempts(&erased, &mut back, "T1");
    assert_eq!(back.classes[0].quizzes[0].attempts.len(), 1);
}

#[test]
fn ensure_portal_ids_fixes_missing_and_duplicate_ids_and_codes() {
    let mut data = rally_data();
    let copy = data.classes[0].quizzes[0].clone();
    data.classes[0].quizzes.push(copy);
    data.classes[0].quizzes.push(Quiz::default());
    assert!(ensure_portal_ids(&mut data));
    let ids: Vec<u64> = data.classes[0].quizzes.iter().map(|q| q.id).collect();
    assert_eq!(ids[0], 7);
    assert!(ids[1] != 7 && ids[2] != 7 && ids[1] != ids[2] && ids[1] > 0 && ids[2] > 0);
    for s in &data.classes[0].students {
        assert_eq!(s.access_code.len(), ACCESS_CODE_LEN);
    }
    assert!(!ensure_portal_ids(&mut data), "idempotent");
}

#[test]
fn access_codes_avoid_ambiguous_characters_and_inputs_are_normalized() {
    for _ in 0..200 {
        let code = generate_access_code();
        assert!(code.chars().all(|c| !"01OIL".contains(c)), "{code}");
    }
    assert_eq!(normalize_access_code(" ab-c 23 "), "ABC23");
}

#[test]
fn shared_quiz_json_contains_no_student_data() {
    let mut data = rally_data();
    record_portal_attempt(&mut data, 7, attempt(1, 8, 100), "T1");
    data.classes[0].quizzes[0].sessions.push(QuizSession {
        results: vec![QuizResult {
            student: "Ada Lovelace".into(),
            ..QuizResult::default()
        }],
        ..QuizSession::default()
    });
    let json = serde_json::to_string(&data.classes[0].quizzes[0].shareable()).unwrap();
    assert!(!json.contains("Ada"));
    let shared: Quiz = serde_json::from_str(&json).unwrap();
    assert!(shared.attempts.is_empty() && shared.sessions.is_empty());
    assert_eq!((shared.id, shared.portal), (0, false));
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

#[test]
fn quiz_files_accept_one_quiz_or_a_list_and_reject_broken_questions() {
    let one = r#"{"title":" Matilda ","questions":[{"prompt":"Qui ?","choices":["a","b"],"correct":1}],"portal":true,"id":7}"#;
    let quizzes = parse_quiz_file(one).unwrap();
    assert_eq!(quizzes[0].title, "Matilda");
    assert_eq!(quizzes[0].questions[0].correct_answers, vec![1]);
    assert!(!quizzes[0].portal, "un QCM importé reste fermé");
    assert_eq!(quizzes[0].id, 0);
    let list = format!("[{one},{one}]");
    assert_eq!(parse_quiz_file(&list).unwrap().len(), 2);
    let broken = r#"{"title":"X","questions":[{"prompt":"?","choices":["a","b"],"correct":0,"correct_answers":[3]}],"responses":[]}"#;
    assert!(parse_quiz_file(broken).is_err());
    assert!(parse_quiz_file("[]").is_err());
    // Format minimal : seules les bonnes réponses multiples.
    let minimal = r#"{"title":"Lion","questions":[{"prompt":"Qui ?","choices":["a","b","c"],"correct_answers":[0,2]}]}"#;
    let quiz = &parse_quiz_file(minimal).unwrap()[0];
    assert_eq!(quiz.questions[0].correct, 0);
    assert!(parse_quiz_file("pas du json").is_err());
}

#[test]
fn students_sorted_by_last_or_first_name() {
    let student = |id: u64, first: &str, last: &str| Student {
        id,
        first: first.into(),
        last: last.into(),
        ..Default::default()
    };
    let mut class = Classroom {
        students: vec![
            student(1, "Zoé", "Abadie"),
            student(2, "Émile", "Martin"),
            student(3, "Léa", "Ébert"),
            student(4, "Adam", "martin"),
        ],
        ..Default::default()
    };
    let names = |c: &Classroom| c.students.iter().map(|s| s.id).collect::<Vec<_>>();
    // Accents et majuscules ignorés : Ébert avant Martin ; deux Martin
    // départagés par le prénom.
    class.sort_students(StudentOrder::LastName);
    assert_eq!(names(&class), [1, 3, 4, 2]);
    class.sort_students(StudentOrder::FirstName);
    assert_eq!(names(&class), [4, 2, 3, 1]);
    class.sort_students(StudentOrder::Added);
    assert_eq!(names(&class), [1, 2, 3, 4]);
    let lea = &class.students[2];
    assert_eq!(lea.display_name(StudentOrder::LastName), "ÉBERT Léa");
    assert_eq!(lea.display_name(StudentOrder::FirstName), "Léa Ébert");
    assert_eq!(lea.display_name(StudentOrder::Added), "Léa Ébert");
}

/// Une note saisie à la main dans la colonne du rallye (copie papier, NR,
/// correction de l'enseignant) ne doit pas être effacée par l'envoi d'un
/// autre élève.
#[test]
fn une_reponse_au_portail_ne_touche_pas_aux_notes_des_autres_eleves() {
    let mut data = rally_data();
    data.classes[0].students.push(student(3, "Grace", "Hopper"));
    assert!(record_portal_attempt(
        &mut data,
        7,
        attempt(1, 8, 100),
        "T1"
    ));
    let grade = &mut data.classes[0].grades[0];
    grade.set_cell(1, CellValue::Score(9.0)); // correction de l'enseignant
    grade.set_cell(2, CellValue::Score(7.0)); // QCM fait sur papier
    grade.set_cell(3, CellValue::Mark(Mark::Nr));
    data.classes[0]
        .students
        .push(student(4, "Katherine", "Johnson"));
    assert!(record_portal_attempt(
        &mut data,
        7,
        attempt(4, 6, 200),
        "T1"
    ));
    let grade = &data.classes[0].grades[0];
    assert_eq!(grade.cell_text(1), "9");
    assert_eq!(grade.cell_text(2), "7");
    assert_eq!(grade.cell_text(3), "NR");
    assert_eq!(grade.cell_text(4), "6");
}

#[test]
fn le_niveau_de_la_classe_se_lit_dans_son_nom() {
    for name in ["6e A", "6ème B", "6A", "601", "Sixième 2", " 6°3"] {
        assert_eq!(school_year(name), Some(6), "{name}");
    }
    assert_eq!(school_year("5e B"), Some(5));
    assert_eq!(school_year("302"), Some(3));
    for name in ["Atelier lecture", "2nde 4", "62", "1ère", ""] {
        assert_eq!(school_year(name), None, "{name}");
    }
}

#[test]
fn module_francais_garde_pour_un_ancien_fichier_absent_d_une_installation_neuve() {
    let fresh = Data::default();
    assert!(!fresh.french);
    assert_eq!(fresh.rubrics.len(), 1);
    // Un fichier écrit avant ce réglage ne perd aucun outil.
    let mut old = serde_json::to_value(&fresh).unwrap();
    old.as_object_mut().unwrap().remove("french");
    assert!(serde_json::from_value::<Data>(old).unwrap().french);
}

#[test]
fn allumer_puis_eteindre_le_module_francais_ne_perd_rien() {
    let mut data = Data::default();
    data.set_french(true);
    let names = |d: &Data| d.rubrics.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&data),
        ["Exposé oral", "Récitation", "Lecture à voix haute"]
    );
    data.set_french(false);
    data.set_french(true);
    assert_eq!(data.rubrics.len(), 3, "pas de doublon");
    assert_eq!(crate::bank::rewards_for(true).len(), 4);
    assert_eq!(crate::bank::rewards_for(false).len(), 2);
}
