use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Data {
    pub(crate) classes: Vec<Classroom>,
    pub(crate) active_class: usize,
    #[serde(default)]
    pub(crate) next_student_id: u64,
    #[serde(default = "default_quiz_id")]
    pub(crate) next_quiz_id: u64,
    /// Relance le portail QCM au démarrage s’il était ouvert à la fermeture.
    #[serde(default)]
    pub(crate) portal_enabled: bool,
    #[serde(default = "default_portal_port")]
    pub(crate) portal_port: u16,
    /// Voix d'accueil et annonce du prénom tiré par la roulette.
    #[serde(default = "default_true")]
    pub(crate) voice_enabled: bool,
    /// Phrase prononcée à l'ouverture (« Bienvenue, Madame Dupont »).
    #[serde(default = "default_welcome")]
    pub(crate) welcome_text: String,
    /// Bibliothèque commune à toutes les classes : livres et prêts.
    #[serde(default)]
    pub(crate) library: crate::library::Library,
    /// Modèles de grilles d'évaluation, communs à toutes les classes.
    #[serde(default = "crate::rubric::default_rubrics")]
    pub(crate) rubrics: Vec<crate::rubric::Rubric>,
    /// Ordre des élèves dans toutes les classes.
    #[serde(default)]
    pub(crate) student_order: StudentOrder,
    /// Thème sombre, gardé d'une séance à l'autre.
    #[serde(default)]
    pub(crate) dark_theme: bool,
    /// Couleur d'accent choisie (index dans `theme::ACCENTS`).
    #[serde(default)]
    pub(crate) accent: usize,
    /// Animations réduites (préférence d'accessibilité).
    #[serde(default)]
    pub(crate) reduce_motion: bool,
    /// Musique jouée en boucle dans l'onglet Banque (copie locale du fichier).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bank_music: Option<String>,
    #[serde(default = "default_true")]
    pub(crate) bank_music_on: bool,
    #[serde(default = "default_music_volume")]
    pub(crate) bank_music_volume: f32,
    /// Dernière durée choisie pour le minuteur, en secondes.
    #[serde(default = "default_timer_seconds")]
    pub(crate) timer_seconds: u32,
    /// Petit carillon quand le minuteur arrive à zéro.
    #[serde(default = "default_true")]
    pub(crate) timer_sound: bool,
    /// Dossier où déposer chaque jour un profil complet (clé USB, dossier
    /// synchronisé). Propre à cet ordinateur : vidé à l'import d'un profil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) backup_folder: Option<String>,
    /// Version de Classe Facile qui a écrit le fichier (renseignée à
    /// l'enregistrement) : une version plus ancienne refuse de l'écraser.
    #[serde(default)]
    pub(crate) version: String,
}

fn default_timer_seconds() -> u32 {
    300
}

fn default_music_volume() -> f32 {
    0.5
}

/// Ordre des élèves : par nom de famille, par prénom, ou dans l'ordre où ils
/// ont été ajoutés.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum StudentOrder {
    #[default]
    Added,
    LastName,
    FirstName,
}

impl Data {
    /// Range les élèves de toutes les classes selon `student_order`.
    pub(crate) fn sort_students(&mut self) {
        let order = self.student_order;
        for class in &mut self.classes {
            class.sort_students(order);
        }
    }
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
    /// Banque de la classe : porte-monnaie, magasin, coffre.
    #[serde(default)]
    pub(crate) bank: crate::bank::Bank,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Student {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) first: String,
    pub(crate) last: String,
    #[serde(default)]
    pub(crate) photo: Option<String>,
    /// Code personnel saisi par l’élève sur le portail QCM.
    #[serde(default)]
    pub(crate) access_code: String,
    /// Prénom tel qu'il doit être prononcé par la voix (vide : le prénom écrit).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) spoken: String,
    /// Commentaire libre de l'enseignant (jamais montré aux élèves).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) comment: String,
    /// Livret scolaire (LSU) en PDF : le dossier de tous les bilans de
    /// l'élève depuis le CP. Un seul en principe ; les fichiers joints par
    /// période dans les versions 1.11 à 1.14 restent listés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lsu: Vec<LsuFile>,
    /// Bulletins trimestriels de l'année, avec les moyennes lues dedans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) bulletins: Vec<crate::bulletin::Bulletin>,
    /// Évaluations nationales (début de 6e) : français et mathématiques.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) national: Vec<crate::national::NationalEval>,
}
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub(crate) struct LsuFile {
    /// Hérité (1.11 à 1.14 : un LSU par période). Toujours écrit, vide,
    /// pour qu'une version antérieure relise le fichier.
    #[serde(default)]
    pub(crate) period: String,
    /// Copie du PDF gardée par l'application.
    pub(crate) path: String,
    /// Nom du fichier d'origine, pour l'afficher.
    pub(crate) name: String,
}
/// Joint le LSU de l'élève : il remplace le(s) précédent(s).
pub(crate) fn attach_lsu(files: &mut Vec<LsuFile>, file: LsuFile) {
    files.clear();
    files.push(file);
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
    /// Taille des bureaux (1 = normale).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) desk_scale: Option<f32>,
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

impl Student {
    /// Nom affiché : « MARTIN Léa » quand la classe est rangée par nom de
    /// famille (comme dans Pronote), « Léa Martin » sinon. Les deux parties
    /// sont rendues à part pour les écrans qui les affichent séparément.
    pub(crate) fn name_parts(&self, order: StudentOrder) -> (String, String) {
        let (first, last) = (self.first.trim(), self.last.trim());
        match order {
            StudentOrder::LastName => (last.to_uppercase(), first.to_owned()),
            _ => (first.to_owned(), last.to_owned()),
        }
    }

    pub(crate) fn display_name(&self, order: StudentOrder) -> String {
        let (a, b) = self.name_parts(order);
        format!("{a} {b}").trim().to_owned()
    }
}

impl Classroom {
    /// Range les élèves. Tri stable, sans tenir compte des accents ni des
    /// majuscules ; « Ordre d'ajout » retrouve l'ordre de création.
    pub(crate) fn sort_students(&mut self, order: StudentOrder) {
        let key = |s: &str| crate::library::normalize(s);
        match order {
            StudentOrder::Added => self.students.sort_by_key(|s| s.id),
            StudentOrder::LastName => self
                .students
                .sort_by_cached_key(|s| (key(&s.last), key(&s.first), s.id)),
            StudentOrder::FirstName => self
                .students
                .sort_by_cached_key(|s| (key(&s.first), key(&s.last), s.id)),
        }
    }

    /// Renomme un onglet (période) partout : évaluations et appréciations.
    pub(crate) fn rename_period(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || old == new || self.periods.iter().any(|p| p == new) {
            return false;
        }
        for period in &mut self.periods {
            if period == old {
                *period = new.to_owned();
            }
        }
        for grade in &mut self.grades {
            if grade.period == old {
                grade.period = new.to_owned();
            }
        }
        for appreciation in &mut self.appreciations {
            if appreciation.period == old {
                appreciation.period = new.to_owned();
            }
        }
        true
    }
    /// Supprime un onglet vide (sans évaluation).
    pub(crate) fn remove_period(&mut self, name: &str) -> bool {
        if self.grades.iter().any(|g| g.period == name) {
            return false;
        }
        self.periods.retain(|p| p != name);
        self.appreciations.retain(|a| a.period != name);
        true
    }
    pub(crate) fn appreciation_for(&self, student_id: u64, period: &str) -> Option<&Appreciation> {
        self.appreciations
            .iter()
            .find(|a| a.student_id == student_id && a.period == period)
    }
}
impl Default for Data {
    fn default() -> Self {
        Self {
            classes: vec![],
            active_class: 0,
            next_student_id: 1,
            next_quiz_id: default_quiz_id(),
            portal_enabled: false,
            portal_port: default_portal_port(),
            voice_enabled: true,
            welcome_text: default_welcome(),
            library: Default::default(),
            rubrics: crate::rubric::default_rubrics(),
            student_order: StudentOrder::Added,
            dark_theme: false,
            accent: 0,
            reduce_motion: false,
            bank_music: None,
            bank_music_on: true,
            bank_music_volume: default_music_volume(),
            timer_seconds: default_timer_seconds(),
            timer_sound: true,
            backup_folder: None,
            version: String::new(),
        }
    }
}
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
pub(crate) fn default_quiz_id() -> u64 {
    1
}
pub(crate) fn default_true() -> bool {
    true
}
pub(crate) fn default_welcome() -> String {
    "Bienvenue.".into()
}
pub(crate) fn default_portal_port() -> u16 {
    8765
}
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
/// Recopie la note d’un QCM du portail dans sa colonne du carnet (créée au besoin).
/// La note est ramenée au barème de la colonne si le QCM a changé de longueur.
pub(crate) fn sync_portal_grade(class: &mut Classroom, quiz_index: usize, period: &str) {
    let Some(quiz) = class.quizzes.get(quiz_index) else {
        return;
    };
    let (quiz_id, title, questions) = (quiz.id, quiz.title.clone(), quiz.questions.len());
    let attempts = quiz.attempts.clone();
    let grade_index = match class.grades.iter().position(|g| g.quiz_id == Some(quiz_id)) {
        Some(index) => index,
        None => {
            if attempts.is_empty() {
                return;
            }
            class.grades.push(Grade {
                title: format!("Rallye — {title}"),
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
    for student in &class.students {
        let score = attempts
            .iter()
            .find(|a| a.student_id == student.id)
            .filter(|a| a.total > 0)
            .map(|a| a.score as f32 * grade.max / a.total as f32);
        grade.scores_by_student_id.insert(student.id, score);
    }
}
/// Enregistre une tentative reçue du portail. Refuse un doublon (une seule tentative).
pub(crate) fn record_portal_attempt(
    data: &mut Data,
    quiz_id: u64,
    attempt: PortalAttempt,
    period: &str,
) -> bool {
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
        class.quizzes[quiz_index].attempts.push(attempt);
        sync_portal_grade(class, quiz_index, period);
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
            let mut changed = false;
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
                        changed = true;
                    }
                    Some(_) => {}
                    None => {
                        attempts.push(attempt.clone());
                        changed = true;
                    }
                }
            }
            if changed {
                sync_portal_grade(class, index, period);
            }
        }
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
        grade.rubric_choices.remove(&student_id);
        grade.marks.remove(&student_id);
    }
    for quiz in &mut class.quizzes {
        quiz.attempts
            .retain(|attempt| attempt.student_id != student_id);
    }
    class
        .appreciations
        .retain(|appreciation| appreciation.student_id != student_id);
    class.wheel_excluded_ids.retain(|&id| id != student_id);
    class.bank.forget_student(student_id);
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
            desk_scale: None,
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
            bank: Default::default(),
        }
    }
}
pub(crate) fn migrate_data(data: &mut Data) {
    migrate_records(data);
    ensure_portal_ids(data);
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

#[cfg(test)]
mod tests {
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
            serde_json::from_str(r#"{"period":"Trimestre 1","path":"/a.pdf","name":"a.pdf"}"#)
                .unwrap();
        assert_eq!(old.path, "/a.pdf");
        // … et la période reste écrite, pour qu'elles relisent le nouveau.
        assert!(
            serde_json::to_string(&file("", "/c.pdf"))
                .unwrap()
                .contains("\"period\"")
        );
        // Fichier des versions précédentes : ni commentaire ni LSU.
        let old: Student =
            serde_json::from_str(r#"{"id":3,"first":"Léa","last":"Martin"}"#).unwrap();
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
}
