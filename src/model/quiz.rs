use super::*;

impl Quiz {
    /// Copie partageable : sans résultats d’élèves ni réglages propres à ce fichier.
    pub(crate) fn shareable(&self) -> Quiz {
        Quiz {
            sessions: vec![],
            responses: vec![],
            attempts: vec![],
            id: 0,
            portal: false,
            ..self.clone()
        }
    }
    pub(crate) fn attempt_of(&self, student_id: u64) -> Option<&PortalAttempt> {
        self.attempts.iter().find(|a| a.student_id == student_id)
    }
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Quiz {
    pub(crate) title: String,
    pub(crate) questions: Vec<Question>,
    #[serde(default)]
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
    /// Temps total du QCM en secondes (0 = sans limite).
    #[serde(default)]
    pub(crate) timer_seconds: u32,
    /// Temps accordé à chaque question en secondes (0 = sans limite).
    #[serde(default)]
    pub(crate) question_seconds: u32,
    /// Identifiant stable, unique dans tout le fichier (0 = pas encore attribué).
    #[serde(default)]
    pub(crate) id: u64,
    /// Disponible en permanence sur le portail QCM.
    #[serde(default)]
    pub(crate) portal: bool,
    /// Une tentative au plus par élève sur le portail.
    #[serde(default)]
    pub(crate) attempts: Vec<PortalAttempt>,
    /// Couverture du livre (image locale), affichée aux élèves sur le portail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cover: Option<String>,
}
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub(crate) struct PortalAttempt {
    pub(crate) student_id: u64,
    pub(crate) score: usize,
    pub(crate) total: usize,
    #[serde(default)]
    pub(crate) answers: Vec<Vec<usize>>,
    /// Secondes depuis l’époque Unix.
    #[serde(default)]
    pub(crate) submitted_at: u64,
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
    #[serde(default)]
    pub(crate) correct: usize,
    #[serde(default)]
    pub(crate) correct_answers: Vec<usize>,
    /// Enregistrement de la question lue par l'enseignant (fichier local).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio: Option<String>,
    /// Durée de l'enregistrement, ajoutée au temps accordé pour la question.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) audio_seconds: u32,
}
fn is_zero(value: &u32) -> bool {
    *value == 0
}
/// Lit un fichier d’import : un QCM seul ou une liste de QCM. Chaque QCM est
/// vérifié (titre, au moins une question, deux choix, bonnes réponses valides) et
/// rendu « partageable » : ni identifiant, ni résultats, fermé aux élèves.
pub(crate) fn parse_quiz_file(text: &str) -> Result<Vec<Quiz>, String> {
    let quizzes = serde_json::from_str::<Vec<Quiz>>(text)
        .or_else(|_| serde_json::from_str::<Quiz>(text).map(|quiz| vec![quiz]))
        .map_err(|_| "fichier JSON de QCM illisible".to_owned())?;
    if quizzes.is_empty() {
        return Err("aucun QCM dans le fichier".into());
    }
    quizzes
        .into_iter()
        .map(|quiz| {
            let mut quiz = quiz.shareable();
            quiz.title = quiz.title.trim().to_owned();
            if quiz.title.is_empty() {
                return Err("un QCM n’a pas de titre".to_owned());
            }
            if quiz.questions.is_empty() {
                return Err(format!("« {} » n’a aucune question", quiz.title));
            }
            for (n, question) in quiz.questions.iter_mut().enumerate() {
                if question.correct_answers.is_empty() {
                    question.correct_answers = vec![question.correct];
                }
                question.correct_answers.sort_unstable();
                question.correct_answers.dedup();
                let choices = question.choices.len();
                if question.prompt.trim().is_empty()
                    || choices < 2
                    || question.correct_answers.iter().any(|&c| c >= choices)
                {
                    return Err(format!("« {} », question {} invalide", quiz.title, n + 1));
                }
                question.correct = question.correct_answers[0];
                // Fichier venu d'un autre ordinateur : l'enregistrement n'est pas là.
                if question
                    .audio
                    .as_deref()
                    .is_some_and(|path| !std::path::Path::new(path).is_file())
                {
                    question.audio = None;
                    question.audio_seconds = 0;
                }
            }
            if quiz
                .cover
                .as_deref()
                .is_some_and(|path| !std::path::Path::new(path).is_file())
            {
                quiz.cover = None;
            }
            quiz.responses = vec![];
            Ok(quiz)
        })
        .collect()
}
