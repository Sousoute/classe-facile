use super::*;
use crate::model::{Classroom, Question, Student};

fn data() -> Data {
    let mut class = Classroom::new("6e A".into());
    class.students = vec![
        Student {
            id: 1,
            first: "Ada".into(),
            last: "Lovelace".into(),
            photo: None,
            access_code: "ABC23".into(),
            spoken: String::new(),
            ..Default::default()
        },
        Student {
            id: 2,
            first: "Alan".into(),
            last: "Turing".into(),
            photo: None,
            access_code: "XYZ45".into(),
            spoken: String::new(),
            ..Default::default()
        },
    ];
    let question = |correct| Question {
        prompt: "?".into(),
        choices: vec!["a".into(), "b".into(), "c".into()],
        correct,
        correct_answers: vec![correct],
        audio: None,
        audio_seconds: 0,
    };
    class.quizzes = vec![
        Quiz {
            id: 10,
            title: "Le Petit Prince".into(),
            portal: true,
            questions: vec![question(0), question(2)],
            ..Quiz::default()
        },
        Quiz {
            id: 11,
            title: "Brouillon".into(),
            portal: false,
            questions: vec![question(1)],
            ..Quiz::default()
        },
    ];
    let mut other = Classroom::new("5e B".into());
    other.students = vec![Student {
        id: 3,
        first: "Grace".into(),
        last: "Hopper".into(),
        photo: None,
        access_code: "QQQ77".into(),
        spoken: String::new(),
        ..Default::default()
    }];
    other.quizzes = vec![Quiz {
        id: 20,
        title: "Vendredi".into(),
        portal: true,
        questions: vec![question(1)],
        ..Quiz::default()
    }];
    Data {
        classes: vec![class, other],
        ..Data::default()
    }
}

fn code<T>(result: Result<T, PortalError>) -> u16 {
    result.err().expect("une erreur était attendue").0
}

fn state() -> PortalState {
    PortalState::new(PortalSnapshot::from_data(&data()))
}

#[test]
fn only_portal_quizzes_of_the_students_class_are_listed() {
    let mut state = state();
    let dashboard = state.login("10.0.0.2", 1, "abc-23").unwrap();
    assert_eq!(dashboard.name, "Ada Lovelace");
    let ids: Vec<u64> = dashboard.quizzes.iter().map(|q| q.id).collect();
    assert_eq!(ids, vec![10]);
    let token = dashboard.token;
    assert_eq!(code(state.start(&token, 11)), 404, "brouillon");
    assert_eq!(code(state.start(&token, 20)), 404, "autre classe");
}

#[test]
fn wrong_code_is_refused_and_repeated_failures_lock_the_student() {
    let mut state = state();
    assert_eq!(code(state.login("10.0.0.2", 1, "XYZ45")), 403);
    for i in 0..MAX_FAILURES {
        let _ = state.login(&format!("10.0.1.{i}"), 2, "NOPE1");
    }
    // Même le bon code est refusé pendant le verrouillage, depuis une autre machine.
    assert_eq!(code(state.login("10.0.9.9", 2, "XYZ45")), 429);
}

/// Répond à toutes les questions dans l’ordre, sans attendre.
fn finish(state: &mut PortalState, token: &str, quiz: u64, picks: &[usize]) -> StepView {
    let (mut step, _) = state.start(token, quiz).unwrap();
    let mut submission = None;
    for (index, pick) in picks.iter().enumerate() {
        let (next, sent) = state.answer(&step.attempt, index, &[*pick]).unwrap();
        step = next;
        submission = submission.or(sent);
    }
    assert!(submission.is_some(), "la note doit partir au carnet");
    step
}

fn timed(total: u32, per_question: u32) -> (PortalState, String) {
    let mut data = data();
    data.classes[0].quizzes[0].timer_seconds = total;
    data.classes[0].quizzes[0].question_seconds = per_question;
    let mut state = PortalState::new(PortalSnapshot::from_data(&data));
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    (state, token)
}

#[test]
fn one_attempt_per_student_and_quiz_is_graded_and_reported() {
    let mut state = state();
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let (first, _) = state.start(&token, 10).unwrap();
    assert_eq!(first.question.as_ref().unwrap().index, 0);
    assert_eq!(first.question.as_ref().unwrap().question_left, None);
    let (second, none) = state.answer(&first.attempt, 0, &[0]).unwrap();
    assert!(none.is_none());
    let (done, submission) = state.answer(&second.attempt, 1, &[1]).unwrap();
    assert_eq!(done.result, Some(SubmitView { score: 1, total: 2 }));
    let submission = submission.unwrap();
    assert_eq!(submission.quiz_id, 10);
    assert_eq!(submission.attempt.student_id, 1);
    assert_eq!(submission.attempt.answers, vec![vec![0], vec![1]]);
    // Rejouer la même tentative redonne la même note, sans nouvel envoi au
    // carnet (les réponses rejouées sont ignorées) ; en ouvrir une autre est
    // refusé.
    let (replay, none) = state.answer(&first.attempt, 1, &[2]).unwrap();
    assert_eq!((replay.result, none), (done.result, None));
    assert_eq!(code(state.start(&token, 10)), 409);
    assert!(state.dashboard(&token).unwrap().quizzes[0].done);
    // Tant que l'application n'a pas relu les données, la tentative reste bloquée.
    state.update_snapshot(PortalSnapshot::from_data(&data()));
    assert_eq!(code(state.start(&token, 10)), 409);
    // L'enseignant autorise une nouvelle tentative.
    state.forget_attempt(1, 10);
    assert_eq!(code(state.answer(&first.attempt, 1, &[2])), 403);
    assert!(state.start(&token, 10).is_ok());
}

#[test]
fn reloading_resumes_the_attempt_instead_of_restarting_it() {
    let mut state = state();
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let (first, _) = state.start(&token, 10).unwrap();
    state.answer(&first.attempt, 0, &[0]).unwrap();
    let (again, _) = state.start(&token, 10).unwrap();
    assert_eq!(again.attempt, first.attempt);
    assert_eq!(
        again.question.unwrap().index,
        1,
        "pas de retour à la question 1"
    );
}

#[test]
fn late_answer_to_a_timed_question_is_not_counted() {
    let (mut state, token) = timed(0, 30);
    let t0 = Instant::now();
    let (first, _) = state.start_at(&token, 10, t0).unwrap();
    assert_eq!(first.question.unwrap().question_left, Some(30));
    // Réponse juste (choix 0) mais 40 s plus tard : question 1 déjà fermée.
    let (step, _) = state
        .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(40))
        .unwrap();
    assert!(step.late);
    let question = step.question.unwrap();
    assert_eq!(question.index, 1);
    // La question 2 a démarré à la fermeture de la première (30 s + délai de grâce).
    assert_eq!(question.question_left, Some(30 - 5));
    let (done, _) = state
        .answer_at(&first.attempt, 1, &[2], t0 + Duration::from_secs(41))
        .unwrap();
    assert_eq!(done.result, Some(SubmitView { score: 1, total: 2 }));
}

#[test]
fn listening_time_is_added_and_only_the_current_recording_is_served() {
    let file = std::env::temp_dir().join(format!("cf-audio-{}.mp3", std::process::id()));
    std::fs::write(&file, b"son").unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut data = data();
    data.classes[0].quizzes[0].question_seconds = 30;
    data.classes[0].quizzes[0].cover = Some(path.clone());
    for question in &mut data.classes[0].quizzes[0].questions {
        question.audio = Some(path.clone());
        question.audio_seconds = 12;
    }
    let mut state = PortalState::new(PortalSnapshot::from_data(&data));
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    assert!(state.dashboard(&token).unwrap().quizzes[0].cover);
    assert_eq!(state.cover_path(10), Some(path.clone()));
    let t0 = Instant::now();
    let (first, _) = state.start_at(&token, 10, t0).unwrap();
    let question = first.question.unwrap();
    assert!(question.audio);
    assert_eq!(question.question_left, Some(42), "30 s + 12 s d'écoute");
    assert_eq!(state.audio_path(&first.attempt, 0), Some(path.clone()));
    assert_eq!(
        state.audio_path(&first.attempt, 1),
        None,
        "pas d'écoute à l'avance"
    );
    // 40 s : hors des 30 s, mais dans les 42 s.
    let (step, _) = state
        .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(40))
        .unwrap();
    assert!(!step.late);
    std::fs::remove_file(file).unwrap();
}

#[test]
fn answer_within_the_grace_delay_is_accepted() {
    let (mut state, token) = timed(0, 30);
    let t0 = Instant::now();
    let (first, _) = state.start_at(&token, 10, t0).unwrap();
    let (step, _) = state
        .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(33))
        .unwrap();
    assert!(!step.late);
    assert_eq!(step.question.unwrap().index, 1);
}

#[test]
fn total_time_limit_closes_the_quiz_and_keeps_answers_given() {
    let (mut state, token) = timed(60, 0);
    let t0 = Instant::now();
    let (first, _) = state.start_at(&token, 10, t0).unwrap();
    assert_eq!(first.question.unwrap().total_left, Some(60));
    let (second, _) = state
        .answer_at(&first.attempt, 0, &[0], t0 + Duration::from_secs(10))
        .unwrap();
    assert_eq!(second.question.unwrap().total_left, Some(50));
    // Même en revenant sur la page après la limite, le QCM est clos.
    let (done, submission) = state
        .start_at(&token, 10, t0 + Duration::from_secs(70))
        .unwrap();
    assert_eq!(done.result, Some(SubmitView { score: 1, total: 2 }));
    assert_eq!(submission.unwrap().attempt.answers, vec![vec![0], vec![]]);
}

#[test]
fn snapshot_with_recorded_attempt_shows_score_and_clears_pending() {
    let mut data = data();
    let mut state = PortalState::new(PortalSnapshot::from_data(&data));
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let (first, _) = state.start(&token, 10).unwrap();
    state.answer(&first.attempt, 0, &[0]).unwrap();
    let (_, submission) = state.answer(&first.attempt, 1, &[2]).unwrap();
    let submission = submission.unwrap();
    assert!(crate::model::record_portal_attempt(
        &mut data,
        submission.quiz_id,
        submission.attempt,
        "Trimestre 1"
    ));
    state.update_snapshot(PortalSnapshot::from_data(&data));
    assert!(state.pending.is_empty());
    let quiz = &state.dashboard(&token).unwrap().quizzes[0];
    assert_eq!(
        (quiz.done, quiz.score, quiz.total),
        (true, Some(2), Some(2))
    );
}

#[test]
fn shuffled_choices_are_mapped_back_before_grading() {
    let mut data = data();
    data.classes[0].quizzes[0].shuffle_answers = true;
    data.classes[0].quizzes[0].shuffle_questions = true;
    let mut state = PortalState::new(PortalSnapshot::from_data(&data));
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let (mut step, _) = state.start(&token, 10).unwrap();
    let attempt = step.attempt.clone();
    let plan_correct = |state: &PortalState, shown: usize| {
        let open = &state.open_attempts[&attempt];
        let original = open.plan.order[shown];
        let correct = [0usize, 2][original];
        open.plan.questions[shown]
            .choice_map
            .iter()
            .position(|&c| c == correct)
            .unwrap()
    };
    for shown in 0..2 {
        let pick = plan_correct(&state, shown);
        step = state.answer(&attempt, shown, &[pick]).unwrap().0;
    }
    assert_eq!(step.result, Some(SubmitView { score: 2, total: 2 }));
}

#[test]
fn invalid_sessions_and_answers_are_rejected() {
    let mut state = state();
    assert_eq!(code(state.dashboard("faux")), 401);
    assert_eq!(code(state.start("faux", 10)), 401);
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    assert_eq!(code(state.answer("faux", 0, &[0])), 403);
    let _ = finish(&mut state, &token, 10, &[0, 2]);
    assert_eq!(code(state.students(9)), 404);
    assert_eq!(state.classes().len(), 2);
}

#[test]
fn une_reponse_renvoyee_apres_une_coupure_reste_comptee() {
    let mut state = state();
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let t0 = Instant::now();
    let attempt = state.start_at(&token, 10, t0).unwrap().0.attempt;
    // La réponse à la question 0 arrive, mais celle du portail se perd :
    // l'élève renvoie la même réponse.
    state.answer_at(&attempt, 0, &[0], t0).unwrap();
    let (again, submission) = state.answer_at(&attempt, 0, &[0], t0).unwrap();
    assert!(!again.late, "la réponse a bien été comptée");
    assert_eq!(again.question.unwrap().index, 1);
    assert!(submission.is_none());
    // Dernière question : la note est renvoyée telle quelle, sans seconde copie.
    let (done, submission) = state.answer_at(&attempt, 1, &[0], t0).unwrap();
    assert!(submission.is_some());
    let (again, submission) = state.answer_at(&attempt, 1, &[0], t0).unwrap();
    assert_eq!((again.result, again.late), (done.result, false));
    assert!(submission.is_none());
}

fn diag_data() -> Data {
    use crate::diagnostic::TaskKind;
    let mut data = data();
    data.set_french(true);
    data.classes[0].quizzes.clear();
    // L'oral n'est pas enregistré : il ne peut pas être proposé.
    data.classes[0].diagnostic_open = vec![TaskKind::Reading, TaskKind::Oral, TaskKind::Dictation];
    for segment in &mut data.diagnostic[4].segments {
        segment.audio = Some("/nulle/part.wav".into());
    }
    data.diagnostic[4].audio = Some("/nulle/part.wav".into());
    data
}

#[test]
fn le_diagnostic_ouvre_le_portail_meme_sans_qcm() {
    use crate::diagnostic::TaskKind;
    let mut state = PortalState::new(PortalSnapshot::from_data(&diag_data()));
    assert_eq!(state.classes().len(), 2);
    let dashboard = state.login("10.0.0.2", 1, "ABC23").unwrap();
    assert_eq!(dashboard.diagnostic, 2);
    let home = state.diag_home(&dashboard.token).unwrap();
    let kinds = home.tasks.iter().map(|t| t.kind).collect::<Vec<_>>();
    assert_eq!(kinds, [TaskKind::Reading, TaskKind::Dictation]);
    assert_eq!(code(state.diag_task(&dashboard.token, TaskKind::Oral)), 404);
    // Autre classe : rien d'ouvert.
    let other = state.login("10.0.0.3", 3, "QQQ77").unwrap();
    assert_eq!(other.diagnostic, 0);
    assert_eq!(code(state.diag_task(&other.token, TaskKind::Reading)), 404);
}

#[test]
fn une_copie_diagnostique_est_remise_dans_l_ordre_d_origine_et_rendue_une_fois() {
    use crate::diagnostic::{TaskKind, choice_order};
    let data = diag_data();
    let mut state = PortalState::new(PortalSnapshot::from_data(&data));
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let view = state.diag_task(&token, TaskKind::Reading).unwrap();
    let task = &data.diagnostic[1];
    // L'élève coche la bonne réponse partout, sauf « Je ne sais pas » à la fin.
    let mut picks = Vec::new();
    for (i, item) in task.items.iter().enumerate() {
        let order = choice_order(1, TaskKind::Reading, i, 4);
        let shown = order.iter().position(|&o| o == item.correct).unwrap();
        assert_eq!(view.items[i].choices[shown], item.choices[item.correct]);
        picks.push(Some(shown));
    }
    *picks.last_mut().unwrap() = None;
    let answers = serde_json::to_string(&picks).unwrap();
    assert_eq!(
        code(state.diag_submit(&token, TaskKind::Reading, "[1,2]", "", 60)),
        400
    );
    let event = state
        .diag_submit(&token, TaskKind::Reading, &answers, "", 600)
        .unwrap();
    let PortalEvent::Diagnostic { student_id, result } = event else {
        panic!("copie diagnostique attendue");
    };
    assert_eq!(student_id, 1);
    assert_eq!(result.seconds, 600);
    assert_eq!(result.choices[..11], vec![Some(0); 11]);
    assert_eq!(result.choices[11], None);
    // Une seule copie, même avant que l'application l'ait rangée.
    assert_eq!(
        code(state.diag_submit(&token, TaskKind::Reading, &answers, "", 1)),
        409
    );
    assert_eq!(code(state.diag_task(&token, TaskKind::Reading)), 409);
    assert!(state.diag_home(&token).unwrap().tasks[0].done);
    // L'application range la copie ; l'enseignant l'efface : l'élève peut recommencer.
    let mut saved = data.clone();
    assert!(crate::diagnostic::record_result(&mut saved, 1, result));
    state.update_snapshot(PortalSnapshot::from_data(&saved));
    assert_eq!(code(state.diag_task(&token, TaskKind::Reading)), 409);
    state.forget_diagnostic(1, TaskKind::Reading);
    state.update_snapshot(PortalSnapshot::from_data(&data));
    assert!(state.diag_task(&token, TaskKind::Reading).is_ok());
}

#[test]
fn la_dictee_tapee_est_recue_segment_par_segment() {
    use crate::diagnostic::TaskKind;
    let mut state = PortalState::new(PortalSnapshot::from_data(&diag_data()));
    let token = state.login("10.0.0.2", 1, "ABC23").unwrap().token;
    let view = state.diag_task(&token, TaskKind::Dictation).unwrap();
    assert!(view.items.is_empty());
    // Le fichier n'existe pas : la page saura qu'il n'y a rien à écouter.
    assert!(
        state
            .diag_audio(&token, TaskKind::Dictation, "segment-3")
            .is_some()
    );
    assert!(
        state
            .diag_audio(&token, TaskKind::Dictation, "segment-30")
            .is_none()
    );
    let short = serde_json::to_string(&["le soir"]).unwrap();
    assert_eq!(
        code(state.diag_submit(&token, TaskKind::Dictation, &short, "", 1)),
        400
    );
    let typed = serde_json::to_string(&vec![" le soir tombait "; 9]).unwrap();
    let PortalEvent::Diagnostic { result, .. } = state
        .diag_submit(&token, TaskKind::Dictation, &typed, "", 1)
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(result.segments[0], "le soir tombait");
    // Plus d'écoute une fois la copie rendue.
    assert!(
        state
            .diag_audio(&token, TaskKind::Dictation, "support")
            .is_none()
    );
}

#[test]
fn page_eleve_neutre_sans_module_francais() {
    let mut data = data();
    data.set_french(false);
    let page = PortalState::new(PortalSnapshot::from_data(&data)).home_page();
    assert!(page.contains("const RALLYE=false;"));
    assert!(page.contains("<title>QCM — Classe Facile</title>"));
    assert!(!page.contains(r#"<span class="brand">Rallye lecture</span>"#));
    data.set_french(true);
    let page = PortalState::new(PortalSnapshot::from_data(&data)).home_page();
    assert!(page.contains("const RALLYE=true;"));
}
