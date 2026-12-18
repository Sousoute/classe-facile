//! Tentative en cours : une question à la fois, chronométrée par le portail.
use super::*;

/// Tentative en cours, cadencée par le portail : l’élève ne reçoit qu’une
/// question à la fois et c’est le portail qui chronomètre.
pub(super) struct OpenAttempt {
    pub(super) student: u64,
    pub(super) quiz: u64,
    pub(super) opened: Instant,
    pub(super) plan: PublicQuiz,
    /// Question affichée (dans l’ordre présenté à l’élève).
    pub(super) index: usize,
    pub(super) question_started: Instant,
    /// Choix d’origine retenus, dans l’ordre présenté.
    pub(super) answers: Vec<Vec<usize>>,
    /// Questions passées faute de temps (réponse vide), dans l’ordre présenté.
    pub(super) timed_out: Vec<usize>,
}
impl OpenAttempt {
    /// Question d'origine de la question affichée.
    pub(super) fn current_question<'q>(
        &self,
        quiz: &'q Quiz,
    ) -> Option<&'q crate::model::Question> {
        let shown = self.plan.questions.get(self.index)?;
        quiz.questions.get(shown.original_index)
    }
    /// Le temps d'écoute de l'enregistrement s'ajoute au temps de la question.
    pub(super) fn question_deadline(&self, quiz: &Quiz) -> Option<Instant> {
        let listening = self.current_question(quiz).map_or(0, |q| q.audio_seconds);
        (quiz.question_seconds > 0).then(|| {
            self.question_started
                + Duration::from_secs(u64::from(quiz.question_seconds + listening))
        })
    }
    pub(super) fn total_deadline(&self, quiz: &Quiz) -> Option<Instant> {
        (quiz.timer_seconds > 0)
            .then(|| self.opened + Duration::from_secs(quiz.timer_seconds.into()))
    }
    pub(super) fn finished(&self) -> bool {
        self.index >= self.plan.questions.len()
    }
    /// Passe les questions dont le temps est écoulé (réponse vide).
    pub(super) fn catch_up(&mut self, quiz: &Quiz, now: Instant) {
        while !self.finished() {
            if self.total_deadline(quiz).is_some_and(|d| now > d + GRACE) {
                self.timed_out.extend(self.index..self.plan.questions.len());
                self.answers.resize(self.plan.questions.len(), Vec::new());
                self.index = self.plan.questions.len();
                return;
            }
            match self.question_deadline(quiz) {
                Some(deadline) if now > deadline + GRACE => {
                    self.timed_out.push(self.index);
                    self.answers.push(Vec::new());
                    self.index += 1;
                    self.question_started = deadline + GRACE;
                }
                _ => return,
            }
        }
    }
    /// Une réponse à la question `index` qui n’a pas été comptée : passée faute
    /// de temps. Une question déjà répondue (réponse renvoyée après une coupure
    /// du réseau) ne l’est pas.
    pub(super) fn missed(&self, index: usize) -> bool {
        index >= self.index || self.timed_out.contains(&index)
    }
    pub(super) fn view(&self, quiz: &Quiz, now: Instant) -> Option<QuestionView> {
        let question = self.plan.questions.get(self.index)?;
        let left = |deadline: Option<Instant>| {
            deadline.map(|d| {
                let rest = d.saturating_duration_since(now);
                rest.as_secs() + u64::from(rest.subsec_nanos() > 0)
            })
        };
        Some(QuestionView {
            index: self.index,
            prompt: question.prompt.clone(),
            choices: question.choices.clone(),
            is_multi: question.is_multi,
            audio: self
                .current_question(quiz)
                .and_then(|q| q.audio.as_deref())
                .is_some_and(|path| std::path::Path::new(path).is_file()),
            question_left: left(self.question_deadline(quiz)),
            total_left: left(self.total_deadline(quiz)),
        })
    }
}
