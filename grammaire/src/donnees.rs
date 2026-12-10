//! Données du serveur : classes, élèves, journal des réponses.
//!
//! `etat.json` contient l'enseignant, les classes et les élèves ; il est réécrit
//! en entier (écriture dans un fichier temporaire puis renommage). Les réponses
//! sont ajoutées ligne à ligne dans `reponses.jsonl` : rien n'est réécrit à
//! chaque exercice, et la progression d'un élève (boîtes des cartes, maîtrise)
//! se recalcule toujours à partir de ce journal.

use crate::contenu::{self, Contenu};
use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Erreur = (u16, String);

fn erreur<T>(statut: u16, message: &str) -> Result<T, Erreur> {
    Err((statut, message.to_owned()))
}

/// Alphabet des codes élèves : ni I, O, 0 ni 1, qu'on confond à l'écrit.
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LONGUEUR_CODE: usize = 6;
/// Échecs tolérés par adresse avant blocage. Toute une classe sort souvent
/// par la même adresse (réseau du collège) : les élèves ont droit à plus de
/// fautes de frappe que l'enseignant. Avec 32^6 codes possibles, 40 essais
/// par 10 minutes rendent toute recherche au hasard vaine.
const ECHECS_MAX_ELEVE: u32 = 40;
const ECHECS_MAX_PROF: u32 = 8;
const BLOCAGE_SECONDES: u64 = 600;
const DUREE_SESSION_PROF: u64 = 12 * 3600;
const APPAREILS_PAR_ELEVE: usize = 6;
/// Intervalle avant le prochain passage d'une carte, en jours, selon sa boîte.
/// Boîte 1 : chaque jour ; boîte 2 : tous les 3 jours ; boîte 3 : chaque semaine.
const INTERVALLES: [u64; 4] = [0, 1, 3, 7];
/// Une réponse est « différée » si l'élève a vu cet exercice pour la première
/// fois au moins ce nombre de jours plus tôt : elle mesure la rétention, pas la
/// performance du moment.
const DELAI_DIFFERE: u64 = 2;

pub fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Numéro du jour, à l'heure de Paris (heure d'hiver, à une heure près l'été).
pub fn jour(t: u64) -> u64 {
    (t + 3600) / 86_400
}

fn aleatoire(n: usize) -> Vec<u8> {
    let mut octets = vec![0u8; n];
    getrandom::fill(&mut octets).expect("générateur aléatoire du système indisponible");
    octets
}

fn jeton() -> String {
    aleatoire(24).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hacher(mot_de_passe: &str) -> String {
    let sel = SaltString::encode_b64(&aleatoire(16)).expect("sel");
    Argon2::default()
        .hash_password(mot_de_passe.as_bytes(), &sel)
        .expect("hachage du mot de passe")
        .to_string()
}

fn verifier(mot_de_passe: &str, hache: &str) -> bool {
    PasswordHash::new(hache)
        .map(|h| {
            Argon2::default()
                .verify_password(mot_de_passe.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn normaliser_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[derive(Serialize, Deserialize, Default)]
pub struct Etat {
    #[serde(default)]
    pub hash_prof: String,
    #[serde(default)]
    pub classes: Vec<Classe>,
    #[serde(default)]
    pub eleves: Vec<Eleve>,
    #[serde(default)]
    pub prochain_id: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Classe {
    pub id: u64,
    pub nom: String,
    pub niveau: String,
    #[serde(default)]
    pub points_ouverts: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Eleve {
    pub id: u64,
    pub classe: u64,
    pub nom: String,
    pub code: String,
    #[serde(default)]
    pub jetons: Vec<String>,
}

/// Une ligne du journal.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Reponse {
    /// Identifiant unique donné par l'appareil : un envoi répété n'est compté qu'une fois.
    pub u: String,
    /// Élève.
    pub e: u64,
    /// Exercice ou carte.
    pub i: String,
    /// Point.
    pub p: String,
    /// Mode : exercice, revision, jeu, carte.
    pub m: String,
    /// Réponse donnée (indices, ou su / hesite / pas_su pour une carte).
    pub r: Value,
    pub ok: bool,
    /// Heure de la réponse, en secondes.
    pub t: u64,
}

/// Réponse telle qu'envoyée par l'appareil de l'élève.
#[derive(Deserialize)]
pub struct ReponseRecue {
    pub u: String,
    pub i: String,
    #[serde(default)]
    pub m: String,
    pub r: Value,
    #[serde(default)]
    pub t: u64,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct EtatCarte {
    pub boite: u8,
    pub prochaine: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Bilan {
    pub reponses: u32,
    /// Réussite sur les 20 dernières réponses.
    pub taux_recent: f32,
    pub reponses_differees: u32,
    pub taux_differe: f32,
    pub derniere: u64,
    pub statut: &'static str,
}

pub struct Base {
    dossier: PathBuf,
    pub etat: Etat,
    journal: HashMap<u64, Vec<Reponse>>,
    deja_vus: HashSet<String>,
    sessions_prof: HashMap<String, u64>,
    echecs: HashMap<String, (u32, u64)>,
}

impl Base {
    /// Ouvre (ou crée) le dossier de données. Renvoie aussi le mot de passe
    /// enseignant généré si c'est le premier démarrage.
    pub fn ouvrir(dossier: &Path) -> Result<(Base, Option<String>), String> {
        fs::create_dir_all(dossier)
            .map_err(|e| format!("Dossier {} inaccessible : {e}", dossier.display()))?;
        let chemin = dossier.join("etat.json");
        let etat: Etat = if chemin.exists() {
            let texte = fs::read_to_string(&chemin).map_err(|e| e.to_string())?;
            serde_json::from_str(&texte).map_err(|e| {
                format!(
                    "{} illisible : {e}. Rien n'a été modifié.",
                    chemin.display()
                )
            })?
        } else {
            Etat::default()
        };
        let mut base = Base {
            dossier: dossier.to_owned(),
            etat,
            journal: HashMap::new(),
            deja_vus: HashSet::new(),
            sessions_prof: HashMap::new(),
            echecs: HashMap::new(),
        };
        base.relire_journal()?;
        let mut initial = None;
        if base.etat.hash_prof.is_empty() {
            let mdp = code_aleatoire(12);
            base.etat.hash_prof = hacher(&mdp);
            base.enregistrer()?;
            initial = Some(mdp);
        }
        Ok((base, initial))
    }

    /// Remplace le mot de passe enseignant par un mot de passe tiré au
    /// hasard et le renvoie. À lancer serveur arrêté : sinon, le serveur
    /// réécrirait l'ancien à son prochain enregistrement.
    pub fn reinitialiser_mot_de_passe(&mut self) -> Result<String, String> {
        let mdp = code_aleatoire(12);
        self.etat.hash_prof = hacher(&mdp);
        self.enregistrer()?;
        Ok(mdp)
    }

    fn chemin_journal(&self) -> PathBuf {
        self.dossier.join("reponses.jsonl")
    }

    fn relire_journal(&mut self) -> Result<(), String> {
        let chemin = self.chemin_journal();
        let Ok(fichier) = fs::File::open(&chemin) else {
            return Ok(());
        };
        for (n, ligne) in BufReader::new(fichier).lines().enumerate() {
            let ligne = ligne.map_err(|e| e.to_string())?;
            if ligne.trim().is_empty() {
                continue;
            }
            // Une dernière ligne tronquée (coupure de courant) est ignorée, pas fatale.
            match serde_json::from_str::<Reponse>(&ligne) {
                Ok(r) => {
                    self.deja_vus.insert(r.u.clone());
                    self.journal.entry(r.e).or_default().push(r);
                }
                Err(e) => eprintln!("reponses.jsonl ligne {} ignorée : {e}", n + 1),
            }
        }
        for reponses in self.journal.values_mut() {
            reponses.sort_by_key(|r| r.t);
        }
        Ok(())
    }

    pub fn enregistrer(&self) -> Result<(), String> {
        let chemin = self.dossier.join("etat.json");
        let temporaire = self.dossier.join("etat.json.tmp");
        let texte = serde_json::to_string_pretty(&self.etat).map_err(|e| e.to_string())?;
        {
            let mut f = fs::File::create(&temporaire).map_err(|e| e.to_string())?;
            f.write_all(texte.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        if chemin.exists() {
            let _ = fs::copy(&chemin, self.dossier.join("etat.json.bak"));
        }
        fs::rename(&temporaire, &chemin).map_err(|e| e.to_string())
    }

    fn sauver(&self) -> Result<(), Erreur> {
        self.enregistrer()
            .map_err(|e| (500, format!("Enregistrement impossible : {e}")))
    }

    fn nouvel_id(&mut self) -> u64 {
        self.etat.prochain_id += 1;
        self.etat.prochain_id
    }

    // ---------- Limitation des essais ----------

    fn bloque(&self, cle: &str, max: u32, t: u64) -> bool {
        matches!(self.echecs.get(cle), Some(&(n, debut)) if n >= max && t < debut + BLOCAGE_SECONDES)
    }

    fn noter_echec(&mut self, cle: &str, t: u64) {
        let entree = self.echecs.entry(cle.to_owned()).or_insert((0, t));
        if t >= entree.1 + BLOCAGE_SECONDES {
            *entree = (0, t);
        }
        entree.0 += 1;
    }

    // ---------- Élèves ----------

    pub fn connexion_eleve(
        &mut self,
        ip: &str,
        code: &str,
        t: u64,
    ) -> Result<(String, u64), Erreur> {
        let cle = format!("eleve:{ip}");
        if self.bloque(&cle, ECHECS_MAX_ELEVE, t) {
            return erreur(
                429,
                "Trop d'essais. Attends 10 minutes avant de recommencer.",
            );
        }
        let code = normaliser_code(code);
        let Some(eleve) = self.etat.eleves.iter_mut().find(|e| e.code == code) else {
            self.noter_echec(&cle, t);
            return erreur(401, "Code inconnu. Vérifie-le sur ta carte.");
        };
        let nouveau = jeton();
        eleve.jetons.push(nouveau.clone());
        let surplus = eleve.jetons.len().saturating_sub(APPAREILS_PAR_ELEVE);
        eleve.jetons.drain(..surplus);
        let id = eleve.id;
        self.echecs.remove(&cle);
        self.sauver()?;
        Ok((nouveau, id))
    }

    pub fn eleve_par_jeton(&self, jeton: &str) -> Result<&Eleve, Erreur> {
        if jeton.is_empty() {
            return erreur(401, "Connecte-toi avec ton code.");
        }
        self.etat
            .eleves
            .iter()
            .find(|e| e.jetons.iter().any(|j| j == jeton))
            .map_or_else(
                || erreur(401, "Ta connexion a expiré : reconnecte-toi avec ton code."),
                Ok,
            )
    }

    pub fn deconnexion_eleve(&mut self, jeton: &str) -> Result<(), Erreur> {
        for eleve in &mut self.etat.eleves {
            eleve.jetons.retain(|j| j != jeton);
        }
        self.sauver()
    }

    pub fn classe(&self, id: u64) -> Option<&Classe> {
        self.etat.classes.iter().find(|c| c.id == id)
    }

    /// Corrige et enregistre les réponses d'un élève. Renvoie, dans l'ordre,
    /// le résultat de chaque réponse (`None` si elle a été refusée).
    pub fn ajouter_reponses(
        &mut self,
        eleve: u64,
        recues: Vec<ReponseRecue>,
        contenu: &Contenu,
        t: u64,
    ) -> Result<Vec<Option<bool>>, Erreur> {
        let Some(classe) = self
            .etat
            .eleves
            .iter()
            .find(|e| e.id == eleve)
            .and_then(|e| self.classe(e.classe))
        else {
            return erreur(404, "Élève inconnu.");
        };
        let ouverts: HashSet<String> = classe.points_ouverts.iter().cloned().collect();
        let mut resultats = Vec::with_capacity(recues.len());
        let mut nouvelles: Vec<Reponse> = Vec::new();
        let mut de_ce_lot: HashSet<String> = HashSet::new();
        for r in recues {
            if r.u.is_empty() || r.u.len() > 64 {
                resultats.push(None);
                continue;
            }
            // Heure donnée par l'appareil (réponses faites hors connexion), bornée à 30 jours.
            let quand = if r.t == 0 || r.t > t {
                t
            } else {
                r.t.max(t.saturating_sub(30 * 86_400))
            };
            let corrige = if let Some(item) = contenu.items.get(&r.i) {
                let mode = match r.m.as_str() {
                    "revision" | "jeu" => r.m.clone(),
                    _ => "exercice".to_owned(),
                };
                contenu::corriger(&item.attendu, &r.r).map(|ok| (item.point.clone(), mode, ok))
            } else if let Some(point) = contenu.cartes.get(&r.i) {
                match r.r.as_str() {
                    Some(note @ ("su" | "hesite" | "pas_su")) => {
                        Some((point.clone(), "carte".to_owned(), note == "su"))
                    }
                    _ => None,
                }
            } else {
                None
            };
            let Some((point, mode, ok)) = corrige.filter(|(p, _, _)| ouverts.contains(p)) else {
                resultats.push(None);
                continue;
            };
            resultats.push(Some(ok));
            if self.deja_vus.contains(&r.u) || !de_ce_lot.insert(r.u.clone()) {
                continue;
            }
            nouvelles.push(Reponse {
                u: r.u,
                e: eleve,
                i: r.i,
                p: point,
                m: mode,
                r: r.r,
                ok,
                t: quand,
            });
        }
        if !nouvelles.is_empty() {
            let mut lignes = String::new();
            for r in &nouvelles {
                lignes.push_str(&serde_json::to_string(r).map_err(|e| (500, e.to_string()))?);
                lignes.push('\n');
            }
            let mut fichier = OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.chemin_journal())
                .map_err(|e| (500, format!("Journal inaccessible : {e}")))?;
            fichier
                .write_all(lignes.as_bytes())
                .and_then(|_| fichier.sync_data())
                .map_err(|e| (500, format!("Écriture impossible : {e}")))?;
            let liste = self.journal.entry(eleve).or_default();
            for r in nouvelles {
                self.deja_vus.insert(r.u.clone());
                liste.push(r);
            }
            liste.sort_by_key(|r| r.t);
        }
        Ok(resultats)
    }

    pub fn reponses(&self, eleve: u64) -> &[Reponse] {
        self.journal.get(&eleve).map_or(&[], Vec::as_slice)
    }

    // ---------- Enseignant ----------

    pub fn connexion_prof(&mut self, ip: &str, mdp: &str, t: u64) -> Result<String, Erreur> {
        let cle = format!("prof:{ip}");
        if self.bloque(&cle, ECHECS_MAX_PROF, t) {
            return erreur(429, "Trop d'essais. Attendez 10 minutes.");
        }
        if !verifier(mdp, &self.etat.hash_prof) {
            self.noter_echec(&cle, t);
            return erreur(401, "Mot de passe incorrect.");
        }
        self.echecs.remove(&cle);
        self.sessions_prof.retain(|_, fin| *fin > t);
        let j = jeton();
        self.sessions_prof.insert(j.clone(), t + DUREE_SESSION_PROF);
        Ok(j)
    }

    pub fn verifier_prof(&self, jeton: &str, t: u64) -> Result<(), Erreur> {
        match self.sessions_prof.get(jeton) {
            Some(&fin) if fin > t => Ok(()),
            _ => erreur(401, "Session expirée : reconnectez-vous."),
        }
    }

    pub fn changer_mot_de_passe(&mut self, ancien: &str, nouveau: &str) -> Result<(), Erreur> {
        if !verifier(ancien, &self.etat.hash_prof) {
            return erreur(401, "Ancien mot de passe incorrect.");
        }
        if nouveau.chars().count() < 10 {
            return erreur(
                400,
                "Le nouveau mot de passe doit faire au moins 10 caractères.",
            );
        }
        self.etat.hash_prof = hacher(nouveau);
        self.sessions_prof.clear();
        self.sauver()
    }

    pub fn creer_classe(&mut self, nom: &str, niveau: &str) -> Result<u64, Erreur> {
        let nom = nom.trim();
        if nom.is_empty() || nom.chars().count() > 40 {
            return erreur(400, "Donnez un nom de classe (40 caractères au plus).");
        }
        if !matches!(niveau, "6e" | "5e" | "4e" | "3e") {
            return erreur(400, "Niveau inconnu.");
        }
        let id = self.nouvel_id();
        self.etat.classes.push(Classe {
            id,
            nom: nom.to_owned(),
            niveau: niveau.to_owned(),
            points_ouverts: Vec::new(),
        });
        self.sauver()?;
        Ok(id)
    }

    pub fn modifier_classe(
        &mut self,
        id: u64,
        nom: Option<&str>,
        points: Option<Vec<String>>,
        contenu: &Contenu,
    ) -> Result<(), Erreur> {
        let Some(classe) = self.etat.classes.iter_mut().find(|c| c.id == id) else {
            return erreur(404, "Classe introuvable.");
        };
        if let Some(nom) = nom.map(str::trim) {
            if nom.is_empty() || nom.chars().count() > 40 {
                return erreur(400, "Nom de classe invalide.");
            }
            classe.nom = nom.to_owned();
        }
        if let Some(points) = points {
            // On ne garde que des points disponibles ; l'ordre est celui du catalogue.
            classe.points_ouverts = contenu
                .catalogue
                .iter()
                .filter(|p| p.disponible && points.contains(&p.id))
                .map(|p| p.id.clone())
                .collect();
        }
        self.sauver()
    }

    fn code_libre(&self) -> String {
        loop {
            let code = code_aleatoire(LONGUEUR_CODE);
            if !self.etat.eleves.iter().any(|e| e.code == code) {
                return code;
            }
        }
    }

    pub fn ajouter_eleves(&mut self, classe: u64, noms: &[String]) -> Result<usize, Erreur> {
        if self.classe(classe).is_none() {
            return erreur(404, "Classe introuvable.");
        }
        let mut ajoutes = 0;
        for nom in noms.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if nom.chars().count() > 60 {
                return erreur(400, "Un nom dépasse 60 caractères.");
            }
            let id = self.nouvel_id();
            let code = self.code_libre();
            self.etat.eleves.push(Eleve {
                id,
                classe,
                nom: nom.to_owned(),
                code,
                jetons: Vec::new(),
            });
            ajoutes += 1;
        }
        self.sauver()?;
        Ok(ajoutes)
    }

    /// Nouveau code : l'ancien ne marche plus et tous les appareils sont déconnectés.
    pub fn nouveau_code(&mut self, eleve: u64) -> Result<String, Erreur> {
        let code = self.code_libre();
        let Some(e) = self.etat.eleves.iter_mut().find(|e| e.id == eleve) else {
            return erreur(404, "Élève introuvable.");
        };
        e.code = code.clone();
        e.jetons.clear();
        self.sauver()?;
        Ok(code)
    }

    /// Efface un élève et toutes ses réponses (droit à l'effacement).
    pub fn supprimer_eleves(&mut self, ids: &HashSet<u64>) -> Result<(), Erreur> {
        self.etat.eleves.retain(|e| !ids.contains(&e.id));
        let mut purge = false;
        for id in ids {
            if let Some(reponses) = self.journal.remove(id) {
                purge |= !reponses.is_empty();
                for r in reponses {
                    self.deja_vus.remove(&r.u);
                }
            }
        }
        if purge {
            self.reecrire_journal()?;
        }
        self.sauver()
    }

    pub fn supprimer_classe(&mut self, id: u64) -> Result<(), Erreur> {
        if self.classe(id).is_none() {
            return erreur(404, "Classe introuvable.");
        }
        let eleves: HashSet<u64> = self
            .etat
            .eleves
            .iter()
            .filter(|e| e.classe == id)
            .map(|e| e.id)
            .collect();
        self.etat.classes.retain(|c| c.id != id);
        self.supprimer_eleves(&eleves)
    }

    fn reecrire_journal(&self) -> Result<(), Erreur> {
        let temporaire = self.dossier.join("reponses.jsonl.tmp");
        let mut texte = String::new();
        let mut toutes: Vec<&Reponse> = self.journal.values().flatten().collect();
        toutes.sort_by_key(|r| r.t);
        for r in toutes {
            texte.push_str(&serde_json::to_string(r).map_err(|e| (500, e.to_string()))?);
            texte.push('\n');
        }
        let ecrire = || -> std::io::Result<()> {
            let mut f = fs::File::create(&temporaire)?;
            f.write_all(texte.as_bytes())?;
            f.sync_all()?;
            fs::rename(&temporaire, self.chemin_journal())
        };
        ecrire().map_err(|e| (500, format!("Effacement impossible : {e}")))
    }
}

pub fn code_aleatoire(longueur: usize) -> String {
    // Rejet des octets ≥ 224 (7 × 32) pour que chaque caractère soit équiprobable.
    let mut code = String::with_capacity(longueur);
    while code.len() < longueur {
        for b in aleatoire(longueur * 2) {
            if b < 224 && code.len() < longueur {
                code.push(ALPHABET[(b % 32) as usize] as char);
            }
        }
    }
    code
}

/// État de chaque carte, rejoué à partir du journal (système de Leitner à 3 boîtes).
///
/// Une carte nouvelle entre en boîte 1. Sue alors qu'elle était à revoir, elle
/// avance d'une boîte ; hésitante ou ratée, elle retourne en boîte 1. Revoir une
/// carte qui n'était pas encore à revoir ne la fait pas avancer : on ne
/// « gagne » pas une boîte en répétant le même jour.
pub fn etats_cartes(reponses: &[Reponse]) -> HashMap<String, EtatCarte> {
    let mut etats: HashMap<String, EtatCarte> = HashMap::new();
    for r in reponses.iter().filter(|r| r.m == "carte") {
        let aujourdhui = jour(r.t);
        let etat = etats.entry(r.i.clone()).or_default();
        let nouvelle = etat.boite == 0;
        if r.ok {
            if nouvelle || aujourdhui >= etat.prochaine {
                etat.boite = (etat.boite.max(1) + 1).min(3);
                etat.prochaine = aujourdhui + INTERVALLES[etat.boite as usize];
            }
        } else {
            etat.boite = 1;
            etat.prochaine = aujourdhui + INTERVALLES[1];
        }
    }
    etats
}

/// Bilan d'un élève sur un point, à partir de ses réponses aux exercices.
///
/// « Maîtrisé » exige des réussites différées : réussir juste après la leçon
/// mesure la performance du moment, pas l'apprentissage.
pub fn bilan(reponses: &[Reponse], point: &str) -> Bilan {
    let mut premiere_vue: HashMap<&str, u64> = HashMap::new();
    let mut toutes = Vec::new();
    let (mut differees, mut ok_differees) = (0u32, 0u32);
    let mut derniere = 0;
    for r in reponses.iter().filter(|r| r.p == point && r.m != "carte") {
        let j = jour(r.t);
        let debut = *premiere_vue.entry(r.i.as_str()).or_insert(j);
        if j >= debut + DELAI_DIFFERE {
            differees += 1;
            ok_differees += u32::from(r.ok);
        }
        toutes.push(r.ok);
        derniere = derniere.max(r.t);
    }
    let recentes = &toutes[toutes.len().saturating_sub(20)..];
    let taux = |ok: u32, n: u32| if n == 0 { 0.0 } else { ok as f32 / n as f32 };
    let taux_recent = taux(
        recentes.iter().filter(|&&ok| ok).count() as u32,
        recentes.len() as u32,
    );
    let taux_differe = taux(ok_differees, differees);
    let n = toutes.len() as u32;
    let statut = if n == 0 {
        "nouveau"
    } else if n >= 5 && taux_recent < 0.6 {
        "fragile"
    } else if n >= 10 && taux_recent >= 0.85 && differees >= 5 && taux_differe >= 0.8 {
        "maitrise"
    } else {
        "en_cours"
    };
    Bilan {
        reponses: n,
        taux_recent,
        reponses_differees: differees,
        taux_differe,
        derniere,
        statut,
    }
}

/// Exercices dont la dernière réponse était fausse : ils reviennent en priorité.
pub fn items_a_revoir(reponses: &[Reponse]) -> Vec<String> {
    let mut dernier: HashMap<&str, bool> = HashMap::new();
    for r in reponses.iter().filter(|r| r.m != "carte") {
        dernier.insert(&r.i, r.ok);
    }
    let mut liste: Vec<String> = dernier
        .into_iter()
        .filter(|(_, ok)| !ok)
        .map(|(i, _)| i.to_owned())
        .collect();
    liste.sort();
    liste
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const JOUR: u64 = 86_400;

    fn rep(i: &str, m: &str, ok: bool, t: u64) -> Reponse {
        Reponse {
            u: format!("{i}-{t}-{ok}"),
            e: 1,
            i: i.into(),
            p: "6e-001".into(),
            m: m.into(),
            r: json!(null),
            ok,
            t,
        }
    }

    fn dossier_temporaire(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grammaire-test-{nom}-{}", code_aleatoire(8)));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn une_carte_avance_d_une_boite_seulement_quand_elle_est_due() {
        let t0 = 100 * JOUR;
        let journal = vec![
            rep("c1", "carte", true, t0),
            // Le même jour, la revoir ne la fait pas avancer.
            rep("c1", "carte", true, t0 + 60),
        ];
        let e = etats_cartes(&journal)["c1"];
        assert_eq!(
            e,
            EtatCarte {
                boite: 2,
                prochaine: jour(t0) + 3
            }
        );
        let mut journal = journal;
        journal.push(rep("c1", "carte", true, t0 + 3 * JOUR));
        assert_eq!(etats_cartes(&journal)["c1"].boite, 3);
        journal.push(rep("c1", "carte", true, t0 + 10 * JOUR));
        assert_eq!(
            etats_cartes(&journal)["c1"].boite,
            3,
            "la boîte 3 est la dernière"
        );
        journal.push(rep("c1", "carte", false, t0 + 11 * JOUR));
        assert_eq!(
            etats_cartes(&journal)["c1"],
            EtatCarte {
                boite: 1,
                prochaine: jour(t0 + 11 * JOUR) + 1
            }
        );
    }

    #[test]
    fn la_maitrise_exige_des_reussites_differees() {
        let t0 = 100 * JOUR;
        // Vingt réussites le jour même : bien, mais pas encore maîtrisé.
        let mut journal: Vec<Reponse> = (0..20)
            .map(|n| rep(&format!("q{}", n % 10), "exercice", true, t0 + n))
            .collect();
        assert_eq!(bilan(&journal, "6e-001").statut, "en_cours");
        // Les mêmes exercices réussis trois jours plus tard : maîtrisé.
        journal.extend((0..6).map(|n| rep(&format!("q{n}"), "revision", true, t0 + 3 * JOUR + n)));
        let b = bilan(&journal, "6e-001");
        assert_eq!(b.reponses_differees, 6);
        assert_eq!(b.statut, "maitrise");
        // Les cartes ne comptent pas dans la maîtrise des exercices.
        assert_eq!(
            bilan(&[rep("c1", "carte", true, t0)], "6e-001").statut,
            "nouveau"
        );
    }

    #[test]
    fn beaucoup_d_erreurs_recentes_rendent_le_point_fragile() {
        let journal: Vec<Reponse> = (0..8)
            .map(|n| rep(&format!("q{n}"), "exercice", n < 2, 1000 + n))
            .collect();
        assert_eq!(bilan(&journal, "6e-001").statut, "fragile");
        assert_eq!(items_a_revoir(&journal).len(), 6);
    }

    #[test]
    fn codes_sans_caracteres_ambigus() {
        for _ in 0..200 {
            let c = code_aleatoire(LONGUEUR_CODE);
            assert_eq!(c.len(), LONGUEUR_CODE);
            assert!(!c.contains(['I', 'O', '0', '1']));
        }
        assert_eq!(normaliser_code(" ab-c 2d "), "ABC2D");
    }

    #[test]
    fn connexion_eleve_blocage_et_effacement() {
        let dossier = dossier_temporaire("connexion");
        let (mut base, mdp) = Base::ouvrir(&dossier).unwrap();
        let mdp = mdp.expect("mot de passe initial");
        assert!(base.connexion_prof("ip", &mdp, 10).is_ok());
        let classe = base.creer_classe("6eA", "6e").unwrap();
        base.ajouter_eleves(classe, &["Léa M.".into(), "Noah B.".into()])
            .unwrap();
        let code = base.etat.eleves[0].code.clone();
        for n in 0..ECHECS_MAX_ELEVE {
            assert_eq!(
                base.connexion_eleve("ip", "ZZZZZZ", 100 + n as u64)
                    .unwrap_err()
                    .0,
                401
            );
        }
        // Bloqué, même avec le bon code…
        assert_eq!(base.connexion_eleve("ip", &code, 200).unwrap_err().0, 429);
        // … mais pas depuis une autre adresse, et plus après 10 minutes.
        assert!(base.connexion_eleve("autre", &code, 200).is_ok());
        let (jeton, id) = base
            .connexion_eleve("ip", &code.to_lowercase(), 800)
            .unwrap();
        assert_eq!(base.eleve_par_jeton(&jeton).unwrap().id, id);

        // Un nouveau code déconnecte tous les appareils.
        base.nouveau_code(id).unwrap();
        assert!(base.eleve_par_jeton(&jeton).is_err());

        // L'état survit à un redémarrage.
        drop(base);
        let (base, mdp2) = Base::ouvrir(&dossier).unwrap();
        assert!(mdp2.is_none());
        assert_eq!(base.etat.eleves.len(), 2);
        let _ = fs::remove_dir_all(&dossier);
    }

    #[test]
    fn reponses_corrigees_dedoublonnees_et_effacables() {
        let dossier = dossier_temporaire("reponses");
        let contenu_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/contenu");
        let contenu = Contenu::charger(&contenu_dir).unwrap();
        let (item, info) = contenu
            .items
            .iter()
            .find(|(_, i)| i.point == "6e-001" && matches!(i.attendu, contenu::Attendu::Choix(_)))
            .unwrap();
        let contenu::Attendu::Choix(bonne) = &info.attendu else {
            unreachable!()
        };
        let (mut base, _) = Base::ouvrir(&dossier).unwrap();
        let classe = base.creer_classe("6eA", "6e").unwrap();
        base.ajouter_eleves(classe, &["Léa M.".into()]).unwrap();
        let eleve = base.etat.eleves[0].id;
        let envoi = |u: &str, r: Value| ReponseRecue {
            u: u.into(),
            i: item.clone(),
            m: "exercice".into(),
            r,
            t: 0,
        };
        // Point fermé : refusé.
        let res = base
            .ajouter_reponses(eleve, vec![envoi("a", json!(bonne))], &contenu, 5000)
            .unwrap();
        assert_eq!(res, vec![None]);
        base.modifier_classe(classe, None, Some(vec!["6e-001".into()]), &contenu)
            .unwrap();
        let res = base
            .ajouter_reponses(
                eleve,
                vec![
                    envoi("a", json!(bonne)),
                    envoi("a", json!(bonne)),
                    envoi("b", json!([99])),
                ],
                &contenu,
                5000,
            )
            .unwrap();
        assert_eq!(res, vec![Some(true), Some(true), Some(false)]);
        assert_eq!(
            base.reponses(eleve).len(),
            2,
            "le doublon « a » n'est compté qu'une fois"
        );

        drop(base);
        let (mut base, _) = Base::ouvrir(&dossier).unwrap();
        assert_eq!(
            base.reponses(eleve).len(),
            2,
            "le journal est relu au démarrage"
        );
        base.supprimer_classe(classe).unwrap();
        drop(base);
        let (base, _) = Base::ouvrir(&dossier).unwrap();
        assert!(base.reponses(eleve).is_empty());
        assert!(base.etat.eleves.is_empty());
        let _ = fs::remove_dir_all(&dossier);
    }

    #[test]
    fn mot_de_passe_prof_blocage_et_reinitialisation() {
        let dossier = dossier_temporaire("mdp");
        let (mut base, mdp) = Base::ouvrir(&dossier).unwrap();
        let ancien = mdp.unwrap();
        for n in 0..ECHECS_MAX_PROF {
            assert_eq!(
                base.connexion_prof("ip", "faux", n as u64).unwrap_err().0,
                401
            );
        }
        assert_eq!(base.connexion_prof("ip", &ancien, 20).unwrap_err().0, 429);
        let nouveau = base.reinitialiser_mot_de_passe().unwrap();
        // Le nouveau mot de passe est enregistré sur le disque…
        let (mut relue, initial) = Base::ouvrir(&dossier).unwrap();
        assert!(initial.is_none());
        assert!(relue.connexion_prof("ip", &nouveau, 30).is_ok());
        // … et l'ancien ne vaut plus rien.
        assert_eq!(
            relue.connexion_prof("autre", &ancien, 30).unwrap_err().0,
            401
        );
        let _ = fs::remove_dir_all(&dossier);
    }
}
