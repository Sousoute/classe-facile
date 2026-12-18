use super::*;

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
    /// Colonne alimentée automatiquement par les réponses au portail QCM.
    #[serde(default)]
    pub(crate) quiz_id: Option<u64>,
    /// Évaluation par grille : copie de la grille au moment de la création
    /// (modifier le modèle ensuite ne change pas les notes déjà données).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rubric: Option<crate::rubric::Rubric>,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub(crate) rubric_choices: std::collections::HashMap<u64, crate::rubric::Choices>,
    /// Absent, dispensé, non rendu. Une version antérieure qui ignore ce champ
    /// voit une case vide (ABS, DISP) ou un 0 (NR) : la moyenne reste juste.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub(crate) marks: std::collections::HashMap<u64, Mark>,
}

/// Mention à la place d'une note.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mark {
    /// Absent : ne compte pas dans la moyenne.
    Abs,
    /// Dispensé : ne compte pas dans la moyenne.
    Disp,
    /// Non rendu : compte 0.
    Nr,
}

impl Mark {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Mark::Abs => "ABS",
            Mark::Disp => "DISP",
            Mark::Nr => "NR",
        }
    }
}

/// Ce qu'on peut saisir dans une case du carnet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum CellValue {
    Empty,
    Score(f32),
    Mark(Mark),
}

/// Lit une saisie de case : « 12,5 », « 7/10 » (ramené au barème), « abs »,
/// « disp », « nr » ; vide efface. `None` si la saisie est invalide.
pub(crate) fn parse_cell(text: &str, max: f32) -> Option<CellValue> {
    let text = text.trim().to_lowercase();
    match text.as_str() {
        "" => return Some(CellValue::Empty),
        "a" | "abs" | "absent" | "absente" => return Some(CellValue::Mark(Mark::Abs)),
        "d" | "disp" | "dispense" | "dispensé" | "dispensée" => {
            return Some(CellValue::Mark(Mark::Disp));
        }
        "nr" | "n" | "non rendu" => return Some(CellValue::Mark(Mark::Nr)),
        _ => {}
    }
    let score = match text.split_once('/') {
        Some((score, scale)) => {
            let score = crate::stats::parse_decimal(score)?;
            let scale = crate::stats::parse_decimal(scale)?;
            if scale <= 0.0 || score > scale {
                return None;
            }
            (score / scale * max * 100.0).round() / 100.0
        }
        None => crate::stats::parse_decimal(&text)?,
    };
    (0.0..=max)
        .contains(&score)
        .then_some(CellValue::Score(score))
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
    /// Mention affichée, seulement si elle est cohérente avec la note
    /// (une note saisie depuis une ancienne version l'emporte).
    pub(crate) fn mark_for(&self, student_id: u64) -> Option<Mark> {
        let mark = *self.marks.get(&student_id)?;
        let score = self.score_for(student_id);
        match mark {
            Mark::Abs | Mark::Disp if score.is_none() => Some(mark),
            Mark::Nr if score == Some(0.0) => Some(mark),
            _ => None,
        }
    }
    pub(crate) fn set_cell(&mut self, student_id: u64, value: CellValue) {
        self.marks.remove(&student_id);
        match value {
            CellValue::Empty => {
                self.scores_by_student_id.remove(&student_id);
            }
            CellValue::Score(score) => {
                self.scores_by_student_id.insert(student_id, Some(score));
            }
            CellValue::Mark(mark) => {
                let score = (mark == Mark::Nr).then_some(0.0);
                self.scores_by_student_id.insert(student_id, score);
                self.marks.insert(student_id, mark);
            }
        }
    }
    /// Texte d'une case, tel qu'on le retape pour le modifier.
    pub(crate) fn cell_text(&self, student_id: u64) -> String {
        match (self.mark_for(student_id), self.score_for(student_id)) {
            (Some(mark), _) => mark.label().to_owned(),
            (None, Some(score)) => format_score(score),
            (None, None) => String::new(),
        }
    }
    /// Coche (ou décoche, si déjà coché) un niveau pour un critère, puis
    /// recalcule la note de l'élève.
    pub(crate) fn toggle_rubric_level(&mut self, student_id: u64, criterion: usize, level: usize) {
        let Some(rubric) = &self.rubric else { return };
        if criterion >= rubric.criteria.len() || level >= rubric.levels.len() {
            return;
        }
        let choices = self.rubric_choices.entry(student_id).or_default();
        if choices.len() < rubric.criteria.len() {
            choices.resize(rubric.criteria.len(), None);
        }
        choices[criterion] = if choices[criterion] == Some(level) {
            None
        } else {
            Some(level)
        };
        self.refresh_rubric_score(student_id);
    }
    pub(crate) fn clear_rubric(&mut self, student_id: u64) {
        self.rubric_choices.remove(&student_id);
        self.scores_by_student_id.remove(&student_id);
    }
    pub(crate) fn rubric_choices_of(&self, student_id: u64) -> &[Option<usize>] {
        self.rubric_choices
            .get(&student_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
    fn refresh_rubric_score(&mut self, student_id: u64) {
        let Some(rubric) = &self.rubric else { return };
        let score = rubric.score(self.rubric_choices_of(student_id), self.max);
        if score.is_none() {
            self.rubric_choices.remove(&student_id);
        }
        self.scores_by_student_id.insert(student_id, score);
    }
    /// Après un changement de barème ou de grille : toutes les notes issues
    /// de la grille sont recalculées.
    pub(crate) fn refresh_rubric_scores(&mut self) {
        let ids = self.rubric_choices.keys().copied().collect::<Vec<_>>();
        for id in ids {
            self.refresh_rubric_score(id);
        }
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
/// Note sans zéros inutiles, avec une virgule : 12, 12,5, 12,25.
pub(crate) fn format_score(score: f32) -> String {
    let rounded = (score * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', ",")
}
