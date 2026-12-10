//! Contenu pédagogique : catalogue des points, exercices et cartes.
//!
//! Le serveur relit les mêmes fichiers JSON que le navigateur : il corrige
//! lui-même chaque réponse reçue, pour que le suivi de l'enseignant ne dépende
//! pas de ce que l'appareil de l'élève prétend.

use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Deserialize, Clone, Debug, serde::Serialize)]
pub struct EntreeCatalogue {
    pub id: String,
    pub niveau: String,
    pub numero: String,
    pub titre: String,
    #[serde(default)]
    pub disponible: bool,
}

#[derive(Deserialize)]
struct Catalogue {
    points: Vec<EntreeCatalogue>,
}

#[derive(Deserialize)]
struct FichierPoint {
    id: String,
    #[serde(default)]
    listes: HashMap<String, Vec<String>>,
    #[serde(default)]
    lecon: Option<Value>,
    #[serde(default)]
    cartes: Vec<CarteBrute>,
    #[serde(default)]
    exercices: Vec<ItemBrut>,
}

#[derive(Deserialize)]
struct CarteBrute {
    id: String,
    recto: String,
    verso: String,
}

#[derive(Deserialize)]
struct ItemBrut {
    id: String,
    #[serde(rename = "type")]
    genre: String,
    #[serde(default)]
    explication: String,
    #[serde(default)]
    questions: Vec<QuestionBrute>,
    #[serde(default)]
    mots: Vec<String>,
    #[serde(default)]
    reponses: Vec<usize>,
}

#[derive(Deserialize)]
struct QuestionBrute {
    #[serde(default)]
    intitule: String,
    options: Value,
    reponse: usize,
}

/// Réponse attendue pour un exercice.
#[derive(Debug, Clone, PartialEq)]
pub enum Attendu {
    /// Un indice d'option par question, dans l'ordre des questions.
    Choix(Vec<usize>),
    /// Les indices des mots à toucher, triés.
    Cible(Vec<usize>),
}

#[derive(Debug, Clone)]
pub struct Item {
    pub point: String,
    pub attendu: Attendu,
}

pub struct Contenu {
    pub catalogue: Vec<EntreeCatalogue>,
    pub items: HashMap<String, Item>,
    /// Carte → point auquel elle appartient.
    pub cartes: HashMap<String, String>,
}

/// Un « mot » qui n'est que ponctuation ne peut pas être une cible.
pub fn est_ponctuation(mot: &str) -> bool {
    !mot.is_empty() && mot.chars().all(|c| !c.is_alphanumeric())
}

impl Contenu {
    /// Charge `catalogue.json` et le fichier de chaque point disponible.
    /// Toutes les incohérences sont rassemblées, pour pouvoir les corriger d'un coup.
    pub fn charger(dossier: &Path) -> Result<Contenu, Vec<String>> {
        let mut erreurs = Vec::new();
        let catalogue: Catalogue = match lire_json(&dossier.join("catalogue.json")) {
            Ok(c) => c,
            Err(e) => return Err(vec![e]),
        };
        let mut contenu = Contenu {
            catalogue: catalogue.points,
            items: HashMap::new(),
            cartes: HashMap::new(),
        };
        let mut ids_points = HashSet::new();
        for entree in &contenu.catalogue {
            if !ids_points.insert(entree.id.clone()) {
                erreurs.push(format!(
                    "catalogue : le point {} apparaît deux fois",
                    entree.id
                ));
            }
            if !matches!(entree.niveau.as_str(), "6e" | "5e" | "4e" | "3e") {
                erreurs.push(format!("catalogue : niveau inconnu pour {}", entree.id));
            }
        }
        let disponibles: Vec<String> = contenu
            .catalogue
            .iter()
            .filter(|e| e.disponible)
            .map(|e| e.id.clone())
            .collect();
        for id in disponibles {
            let chemin = dossier.join(format!("{id}.json"));
            match lire_json::<FichierPoint>(&chemin) {
                Ok(point) => contenu.ajouter_point(&id, point, &mut erreurs),
                Err(e) => erreurs.push(e),
            }
        }
        if erreurs.is_empty() {
            Ok(contenu)
        } else {
            Err(erreurs)
        }
    }

    fn ajouter_point(&mut self, id: &str, point: FichierPoint, erreurs: &mut Vec<String>) {
        if point.id != id {
            erreurs.push(format!("{id}.json : son champ id vaut « {} »", point.id));
        }
        if point.lecon.is_none() {
            erreurs.push(format!("{id} : la leçon manque"));
        }
        if point.exercices.is_empty() {
            erreurs.push(format!("{id} : aucun exercice"));
        }
        for carte in point.cartes {
            if carte.recto.trim().is_empty() || carte.verso.trim().is_empty() {
                erreurs.push(format!("{id} / carte {} : recto ou verso vide", carte.id));
            }
            if self
                .cartes
                .insert(carte.id.clone(), id.to_owned())
                .is_some()
                || self.items.contains_key(&carte.id)
            {
                erreurs.push(format!("{id} : l'identifiant {} est déjà pris", carte.id));
            }
        }
        for item in point.exercices {
            let lieu = format!("{id} / exercice {}", item.id);
            if item.explication.trim().is_empty() {
                erreurs.push(format!("{lieu} : explication manquante"));
            }
            let attendu = match item.genre.as_str() {
                "choix" => {
                    if item.questions.is_empty() {
                        erreurs.push(format!("{lieu} : aucune question"));
                    }
                    let mut attendu = Vec::new();
                    for (n, q) in item.questions.iter().enumerate() {
                        if q.intitule.trim().is_empty() {
                            erreurs.push(format!("{lieu} : question {} sans intitulé", n + 1));
                        }
                        match options(&q.options, &point.listes) {
                            Some(opts) if opts.len() >= 2 => {
                                if q.reponse >= opts.len() {
                                    erreurs.push(format!(
                                        "{lieu} : la réponse de la question {} n'existe pas",
                                        n + 1
                                    ));
                                }
                                let uniques: HashSet<&String> = opts.iter().collect();
                                if uniques.len() != opts.len() {
                                    erreurs.push(format!("{lieu} : options en double"));
                                }
                            }
                            _ => erreurs.push(format!(
                                "{lieu} : options illisibles à la question {}",
                                n + 1
                            )),
                        }
                        attendu.push(q.reponse);
                    }
                    Attendu::Choix(attendu)
                }
                "cible" => {
                    if item.mots.is_empty() || item.reponses.is_empty() {
                        erreurs.push(format!("{lieu} : mots ou réponses manquants"));
                    }
                    for &r in &item.reponses {
                        match item.mots.get(r) {
                            None => erreurs.push(format!("{lieu} : le mot n°{r} n'existe pas")),
                            Some(m) if est_ponctuation(m) => {
                                erreurs.push(format!("{lieu} : « {m} » ne peut pas être une cible"))
                            }
                            _ => {}
                        }
                    }
                    let mut r = item.reponses.clone();
                    r.sort_unstable();
                    r.dedup();
                    Attendu::Cible(r)
                }
                autre => {
                    erreurs.push(format!("{lieu} : type « {autre} » inconnu"));
                    continue;
                }
            };
            if self.items.contains_key(&item.id) || self.cartes.contains_key(&item.id) {
                erreurs.push(format!("{lieu} : identifiant déjà pris"));
            }
            self.items.insert(
                item.id,
                Item {
                    point: id.to_owned(),
                    attendu,
                },
            );
        }
    }

    /// Nombre d'exercices d'un point.
    pub fn nb_items(&self, point: &str) -> usize {
        self.items.values().filter(|i| i.point == point).count()
    }
}

/// Une liste d'options est soit écrite en entier, soit le nom d'une liste du fichier.
fn options(valeur: &Value, listes: &HashMap<String, Vec<String>>) -> Option<Vec<String>> {
    match valeur {
        Value::String(nom) => listes.get(nom).cloned(),
        Value::Array(a) => a.iter().map(|v| v.as_str().map(str::to_owned)).collect(),
        _ => None,
    }
}

fn lire_json<T: serde::de::DeserializeOwned>(chemin: &Path) -> Result<T, String> {
    let texte = std::fs::read_to_string(chemin)
        .map_err(|e| format!("{} : lecture impossible ({e})", chemin.display()))?;
    serde_json::from_str(&texte).map_err(|e| format!("{} : JSON invalide ({e})", chemin.display()))
}

/// Corrige une réponse. `None` si elle n'a pas la forme attendue.
pub fn corriger(attendu: &Attendu, reponse: &Value) -> Option<bool> {
    let indices: Vec<usize> = reponse
        .as_array()?
        .iter()
        .map(|v| v.as_u64().map(|n| n as usize))
        .collect::<Option<_>>()?;
    Some(match attendu {
        Attendu::Choix(a) => indices == *a,
        Attendu::Cible(a) => {
            let mut r = indices;
            r.sort_unstable();
            r.dedup();
            r == *a
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn le_contenu_livre_est_coherent() {
        let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/contenu");
        match Contenu::charger(&dossier) {
            Ok(c) => {
                assert!(c.catalogue.iter().any(|p| p.disponible));
                assert!(!c.items.is_empty());
            }
            Err(erreurs) => panic!("contenu incohérent :\n{}", erreurs.join("\n")),
        }
    }

    #[test]
    fn correction_des_choix_et_des_cibles() {
        let choix = Attendu::Choix(vec![2, 0]);
        assert_eq!(corriger(&choix, &json!([2, 0])), Some(true));
        assert_eq!(corriger(&choix, &json!([2, 1])), Some(false));
        assert_eq!(corriger(&choix, &json!([2])), Some(false));
        assert_eq!(corriger(&choix, &json!("2")), None);
        let cible = Attendu::Cible(vec![1, 4]);
        assert_eq!(corriger(&cible, &json!([4, 1])), Some(true));
        assert_eq!(corriger(&cible, &json!([1, 4, 4])), Some(true));
        assert_eq!(corriger(&cible, &json!([1])), Some(false));
        assert_eq!(corriger(&cible, &json!([1, 4, 5])), Some(false));
    }

    #[test]
    fn la_ponctuation_ne_peut_pas_etre_ciblee() {
        assert!(est_ponctuation(","));
        assert!(est_ponctuation("…"));
        assert!(!est_ponctuation("l'"));
        assert!(!est_ponctuation("Ulysse"));
    }
}
