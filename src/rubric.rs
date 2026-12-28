//! Grilles d'évaluation critériées (« rubriques ») : des critères pondérés,
//! des niveaux de maîtrise, et la note qui se calcule à partir des cases
//! cochées pour chaque élève.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Rubric {
    pub(crate) name: String,
    /// Du meilleur niveau au plus faible.
    pub(crate) levels: Vec<RubricLevel>,
    pub(crate) criteria: Vec<Criterion>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct RubricLevel {
    pub(crate) label: String,
    /// Part des points du critère accordée à ce niveau, de 0 à 1.
    pub(crate) value: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Criterion {
    pub(crate) name: String,
    /// Poids relatif ; affiché en pourcentage du total des poids.
    pub(crate) weight: f32,
    /// Un descripteur par niveau, dans l'ordre de `levels`.
    #[serde(default)]
    pub(crate) descriptors: Vec<String>,
}

/// Choix d'un élève : pour chaque critère, l'indice du niveau retenu.
pub(crate) type Choices = Vec<Option<usize>>;

pub(crate) const MAX_LEVELS: usize = 5;

impl Rubric {
    pub(crate) fn total_weight(&self) -> f32 {
        self.criteria.iter().map(|c| c.weight.max(0.0)).sum()
    }

    /// Poids du critère en pourcentage du total.
    pub(crate) fn weight_percent(&self, criterion: usize) -> f32 {
        let total = self.total_weight();
        match self.criteria.get(criterion) {
            Some(c) if total > 0.0 => c.weight.max(0.0) / total * 100.0,
            _ => 0.0,
        }
    }

    /// Note sur `max`, calculée sur les critères déjà évalués (les autres ne
    /// comptent ni pour ni contre). `None` tant qu'aucun critère n'est coché.
    pub(crate) fn score(&self, choices: &[Option<usize>], max: f32) -> Option<f32> {
        let mut earned = 0.0;
        let mut weight = 0.0;
        for (criterion, choice) in self.criteria.iter().zip(choices) {
            let Some(level) = choice.and_then(|i| self.levels.get(i)) else {
                continue;
            };
            let w = criterion.weight.max(0.0);
            earned += w * level.value.clamp(0.0, 1.0);
            weight += w;
        }
        (weight > 0.0).then(|| (earned / weight * max * 100.0).round() / 100.0)
    }

    pub(crate) fn evaluated(&self, choices: &[Option<usize>]) -> usize {
        choices
            .iter()
            .take(self.criteria.len())
            .filter(|c| c.is_some_and(|i| i < self.levels.len()))
            .count()
    }

    /// Nombre de critères placés à chaque niveau.
    pub(crate) fn level_counts(&self, choices: &[Option<usize>]) -> Vec<usize> {
        let mut counts = vec![0; self.levels.len()];
        for choice in choices.iter().take(self.criteria.len()).flatten() {
            if let Some(count) = counts.get_mut(*choice) {
                *count += 1;
            }
        }
        counts
    }

    /// Remet chaque critère au bon nombre de descripteurs.
    pub(crate) fn normalize(&mut self) {
        let levels = self.levels.len();
        for criterion in &mut self.criteria {
            criterion.descriptors.resize(levels, String::new());
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Donnez un nom à la grille.".into());
        }
        if self.levels.is_empty() || self.levels.len() > MAX_LEVELS {
            return Err(format!("Prévoyez de 1 à {MAX_LEVELS} niveaux."));
        }
        if self.levels.iter().any(|l| l.label.trim().is_empty()) {
            return Err("Chaque niveau doit avoir un nom.".into());
        }
        if self.criteria.is_empty() {
            return Err("Ajoutez au moins un critère.".into());
        }
        if self.criteria.iter().any(|c| c.name.trim().is_empty()) {
            return Err("Chaque critère doit avoir un nom.".into());
        }
        if self.total_weight() <= 0.0 {
            return Err("Au moins un critère doit avoir un poids positif.".into());
        }
        Ok(())
    }

    /// Grille vide prête à remplir : trois niveaux, un critère.
    pub(crate) fn blank() -> Self {
        let mut rubric = Rubric {
            name: String::new(),
            levels: three_levels(),
            criteria: vec![Criterion {
                name: String::new(),
                weight: 1.0,
                descriptors: Vec::new(),
            }],
        };
        rubric.normalize();
        rubric
    }
}

fn three_levels() -> Vec<RubricLevel> {
    vec![
        RubricLevel {
            label: "Validé".into(),
            value: 1.0,
        },
        RubricLevel {
            label: "En cours d'acquisition".into(),
            value: 0.5,
        },
        RubricLevel {
            label: "À retravailler".into(),
            value: 0.0,
        },
    ]
}

fn criterion(name: &str, weight: f32, descriptors: [&str; 3]) -> Criterion {
    Criterion {
        name: name.into(),
        weight,
        descriptors: descriptors.iter().map(|d| d.to_string()).collect(),
    }
}

/// Grille proposée au premier lancement, quelle que soit la matière.
pub(crate) fn universal_rubrics() -> Vec<Rubric> {
    vec![Rubric {
        name: "Exposé oral".into(),
        levels: three_levels(),
        criteria: vec![
            criterion(
                "Contenu",
                40.0,
                [
                    "Sujet maîtrisé, informations exactes",
                    "Sujet compris, quelques manques ou erreurs",
                    "Sujet mal compris ou à peine traité",
                ],
            ),
            criterion(
                "Organisation",
                20.0,
                [
                    "Plan clair, idées bien enchaînées",
                    "Plan présent, enchaînement parfois confus",
                    "Pas de plan repérable",
                ],
            ),
            criterion(
                "Expression orale",
                25.0,
                [
                    "Voix claire, sans lire ses notes",
                    "Voix audible, notes souvent lues",
                    "Voix trop faible ou texte entièrement lu",
                ],
            ),
            criterion(
                "Support et échange",
                15.0,
                [
                    "Support utile, réponses précises aux questions",
                    "Support présent, réponses incomplètes",
                    "Support absent ou inadapté, pas de réponse",
                ],
            ),
        ],
    }]
}

/// Grilles du module Français ; modifiables ou supprimables.
pub(crate) fn default_rubrics() -> Vec<Rubric> {
    vec![
        Rubric {
            name: "Récitation".into(),
            levels: three_levels(),
            criteria: vec![
                criterion(
                    "Apprentissage du texte",
                    40.0,
                    [
                        "Texte su parfaitement sans oubli",
                        "Texte globalement su, quelques hésitations",
                        "Texte non su, nombreux oublis",
                    ],
                ),
                criterion(
                    "Respect du texte",
                    30.0,
                    [
                        "Texte respecté (mots et ordre)",
                        "Quelques erreurs sans gêner la compréhension",
                        "Nombreuses erreurs, ordre non respecté",
                    ],
                ),
                criterion(
                    "Articulation et volume",
                    15.0,
                    [
                        "Voix claire, articulation soignée",
                        "Voix audible, articulation parfois imprécise",
                        "Voix trop faible ou articulation difficile",
                    ],
                ),
                criterion(
                    "Expression et intonation",
                    10.0,
                    [
                        "Récitation expressive et vivante",
                        "Intonation présente mais irrégulière",
                        "Récitation monotone, peu expressive",
                    ],
                ),
                criterion(
                    "Attitude et posture",
                    5.0,
                    [
                        "Posture assurée, regard vers le public",
                        "Attitude correcte mais peu assurée",
                        "Posture inadaptée, regard fuyant",
                    ],
                ),
            ],
        },
        Rubric {
            name: "Lecture à voix haute".into(),
            levels: three_levels(),
            criteria: vec![
                criterion(
                    "Fluidité",
                    35.0,
                    [
                        "Lecture fluide, sans hésitation",
                        "Quelques hésitations ou reprises",
                        "Lecture hachée, mot à mot",
                    ],
                ),
                criterion(
                    "Exactitude",
                    25.0,
                    [
                        "Aucune erreur de déchiffrage",
                        "Quelques erreurs, sens préservé",
                        "Erreurs nombreuses qui gênent le sens",
                    ],
                ),
                criterion(
                    "Ponctuation et groupes de souffle",
                    20.0,
                    [
                        "Pauses respectées, phrases bien découpées",
                        "Ponctuation parfois ignorée",
                        "Ponctuation non prise en compte",
                    ],
                ),
                criterion(
                    "Expressivité",
                    20.0,
                    [
                        "Ton adapté au texte et aux personnages",
                        "Ton présent mais irrégulier",
                        "Lecture monotone",
                    ],
                ),
            ],
        },
    ]
}

/// Retrouve la grille modèle qu'on était en train de modifier. Son rang a pu
/// changer entre-temps (une autre grille dupliquée ou supprimée au-dessus,
/// « Annuler ») : on la reconnaît à son contenu d'origine, au rang attendu
/// d'abord. `None` si elle n'existe plus telle quelle.
pub(crate) fn find_template(rubrics: &[Rubric], index: usize, original: &Rubric) -> Option<usize> {
    if rubrics.get(index) == Some(original) {
        return Some(index);
    }
    rubrics.iter().position(|r| r == original)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recitation_example_gives_15_50() {
        let rubric = &default_rubrics()[0];
        // Validé, En cours, Validé, En cours, En cours.
        let choices = vec![Some(0), Some(1), Some(0), Some(1), Some(1)];
        assert_eq!(rubric.score(&choices, 20.0), Some(15.5));
        assert_eq!(rubric.level_counts(&choices), vec![2, 3, 0]);
        assert_eq!(rubric.evaluated(&choices), 5);
        assert!((rubric.weight_percent(0) - 40.0).abs() < 1e-4);
    }

    #[test]
    fn unevaluated_criteria_do_not_count() {
        let rubric = &default_rubrics()[0];
        assert_eq!(rubric.score(&[], 20.0), None);
        assert_eq!(rubric.score(&[None, None], 20.0), None);
        // Seul « Apprentissage » coché, au niveau « En cours » : 10/20.
        assert_eq!(rubric.score(&[Some(1)], 20.0), Some(10.0));
        // Indice de niveau hors grille : ignoré.
        assert_eq!(rubric.score(&[Some(7)], 20.0), None);
        assert_eq!(rubric.score(&[Some(0); 5], 10.0), Some(10.0));
        assert_eq!(rubric.score(&[Some(2); 5], 20.0), Some(0.0));
    }

    #[test]
    fn check_and_normalize() {
        let mut rubric = Rubric::blank();
        assert!(rubric.check().is_err());
        rubric.name = "Oral".into();
        rubric.criteria[0].name = "Voix".into();
        assert!(rubric.check().is_ok());
        assert_eq!(rubric.criteria[0].descriptors.len(), 3);
        rubric.levels.pop();
        rubric.normalize();
        assert_eq!(rubric.criteria[0].descriptors.len(), 2);
        rubric.criteria[0].weight = 0.0;
        assert!(rubric.check().is_err());
    }

    #[test]
    fn une_grille_modifiee_est_retrouvee_meme_si_son_rang_a_change() {
        let mut rubrics = default_rubrics();
        let edited = rubrics[1].clone();
        assert_eq!(find_template(&rubrics, 1, &edited), Some(1));
        // Une autre grille dupliquée au-dessus : la grille modifiée descend.
        let mut copy = rubrics[0].clone();
        copy.name.push_str(" (copie)");
        rubrics.insert(1, copy);
        assert_eq!(find_template(&rubrics, 1, &edited), Some(2));
        // Supprimée entre-temps : rien à écraser.
        rubrics.remove(2);
        assert_eq!(find_template(&rubrics, 1, &edited), None);
    }
}
