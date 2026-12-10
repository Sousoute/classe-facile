//! Routes HTTP : pages statiques, API élève, API enseignant.

use crate::contenu::Contenu;
use crate::donnees::{self, Base, Erreur, ReponseRecue};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use tiny_http::{Header, Method, Request, Response};

const TAILLE_MAX: u64 = 512 * 1024;

pub struct Appli {
    pub base: Mutex<Base>,
    pub contenu: Contenu,
    pub web: PathBuf,
    /// Derrière un proxy (Caddy, nginx) : l'adresse de l'élève est dans X-Forwarded-For.
    pub derriere_proxy: bool,
}

type Reponse = Response<std::io::Cursor<Vec<u8>>>;

fn entete(nom: &str, valeur: &str) -> Header {
    Header::from_bytes(nom.as_bytes(), valeur.as_bytes()).expect("en-tête valide")
}

fn securiser(mut r: Reponse) -> Reponse {
    for (nom, valeur) in [
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Frame-Options", "DENY"),
        (
            "Content-Security-Policy",
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
    ] {
        r.add_header(entete(nom, valeur));
    }
    r
}

fn json_reponse(statut: u16, valeur: &Value) -> Reponse {
    let mut r = Response::from_data(valeur.to_string().into_bytes()).with_status_code(statut);
    r.add_header(entete("Content-Type", "application/json; charset=utf-8"));
    r.add_header(entete("Cache-Control", "no-store"));
    r
}

fn resultat(r: Result<Value, Erreur>) -> Reponse {
    match r {
        Ok(v) => json_reponse(200, &v),
        Err((statut, message)) => json_reponse(statut, &json!({ "erreur": message })),
    }
}

fn type_mime(chemin: &Path) -> &'static str {
    match chemin.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// Sert un fichier du dossier web, sans jamais en sortir.
fn fichier(web: &Path, chemin_url: &str) -> Reponse {
    let relatif = match chemin_url {
        "/" | "" => "index.html",
        "/prof" | "/prof/" => "prof.html",
        autre => autre.trim_start_matches('/'),
    };
    let relatif = Path::new(relatif);
    let sur = relatif
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    let chemin = web.join(relatif);
    match (sur, std::fs::read(&chemin)) {
        (true, Ok(octets)) => {
            let mut r = Response::from_data(octets);
            r.add_header(entete("Content-Type", type_mime(&chemin)));
            // Toujours revalider : une correction du contenu doit arriver tout de suite.
            r.add_header(entete("Cache-Control", "no-cache"));
            r
        }
        _ => json_reponse(404, &json!({ "erreur": "Page introuvable." })),
    }
}

fn ip(requete: &Request, derriere_proxy: bool) -> String {
    // Le proxy ajoute l'adresse du client en dernier : c'est la seule fiable.
    let transmise = requete
        .headers()
        .iter()
        .find(|h| h.field.equiv("X-Forwarded-For"))
        .and_then(|h| h.value.as_str().rsplit(',').next())
        .map(|a| a.trim().to_owned());
    // Une seule fois par démarrage : dit dans le journal si le proxy de
    // l'hébergeur transmet l'adresse des élèves (réglage GRAMMAIRE_PROXY).
    static SIGNALE: std::sync::Once = std::sync::Once::new();
    SIGNALE.call_once(|| match (&transmise, derriere_proxy) {
        (Some(_), true) => println!("Proxy : adresse des clients transmise et utilisée."),
        (Some(_), false) => println!(
            "Proxy détecté (X-Forwarded-For) : mettez GRAMMAIRE_PROXY=1 pour limiter les essais élève par élève."
        ),
        (None, true) => println!(
            "GRAMMAIRE_PROXY=1 mais aucun X-Forwarded-For reçu : retirez ce réglage, il ne sert à rien ici."
        ),
        (None, false) => {}
    });
    if let (true, Some(adresse)) = (derriere_proxy, transmise) {
        return adresse;
    }
    requete
        .remote_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_default()
}

fn jeton(requete: &Request) -> String {
    requete
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .and_then(|h| h.value.as_str().strip_prefix("Bearer ").map(str::to_owned))
        .unwrap_or_default()
}

fn parametre(url: &str, nom: &str) -> Option<String> {
    url.split_once('?')?.1.split('&').find_map(|paire| {
        let (k, v) = paire.split_once('=')?;
        (k == nom).then(|| v.to_owned())
    })
}

fn lire_corps<T: for<'de> Deserialize<'de>>(requete: &mut Request) -> Result<T, Erreur> {
    let mut texte = String::new();
    requete
        .as_reader()
        .take(TAILLE_MAX + 1)
        .read_to_string(&mut texte)
        .map_err(|_| (400, "Requête illisible.".to_owned()))?;
    if texte.len() as u64 > TAILLE_MAX {
        return Err((413, "Envoi trop volumineux.".to_owned()));
    }
    serde_json::from_str(&texte).map_err(|_| (400, "Requête mal formée.".to_owned()))
}

pub fn repondre(appli: &Appli, mut requete: Request) {
    let url = requete.url().to_owned();
    let chemin = url.split('?').next().unwrap_or("/").to_owned();
    let methode = requete.method().clone();
    let reponse = if !chemin.starts_with("/api/") {
        if methode == Method::Get || methode == Method::Head {
            fichier(&appli.web, &chemin)
        } else {
            json_reponse(405, &json!({ "erreur": "Méthode non permise." }))
        }
    } else {
        resultat(api(appli, &mut requete, &methode, &chemin, &url))
    };
    let _ = requete.respond(securiser(reponse));
}

#[derive(Deserialize)]
struct Code {
    code: String,
}
#[derive(Deserialize)]
struct Envoi {
    reponses: Vec<ReponseRecue>,
}
#[derive(Deserialize)]
struct MotDePasse {
    mot_de_passe: String,
}
#[derive(Deserialize)]
struct ChangementMdp {
    ancien: String,
    nouveau: String,
}
#[derive(Deserialize)]
struct NouvelleClasse {
    nom: String,
    niveau: String,
}
#[derive(Deserialize)]
struct ModifClasse {
    id: u64,
    nom: Option<String>,
    points_ouverts: Option<Vec<String>>,
}
#[derive(Deserialize)]
struct Id {
    id: u64,
}
#[derive(Deserialize)]
struct NouveauxEleves {
    classe: u64,
    noms: Vec<String>,
}

fn api(
    appli: &Appli,
    requete: &mut Request,
    methode: &Method,
    chemin: &str,
    url: &str,
) -> Result<Value, Erreur> {
    let t = donnees::maintenant();
    let ip = ip(requete, appli.derriere_proxy);
    let jeton = jeton(requete);
    let verrou = || {
        appli
            .base
            .lock()
            .map_err(|_| (500, "Serveur indisponible.".to_owned()))
    };
    match (methode, chemin) {
        (Method::Get, "/api/catalogue") => Ok(json!({ "points": appli.contenu.catalogue })),

        // ---------- Élève ----------
        (Method::Post, "/api/eleve/connexion") => {
            let c: Code = lire_corps(requete)?;
            let mut base = verrou()?;
            let (jeton, id) = base.connexion_eleve(&ip, &c.code, t)?;
            let mut etat = etat_eleve(&base, id, t)?;
            etat["jeton"] = json!(jeton);
            Ok(etat)
        }
        (Method::Get, "/api/eleve/etat") => {
            let base = verrou()?;
            let id = base.eleve_par_jeton(&jeton)?.id;
            etat_eleve(&base, id, t)
        }
        (Method::Post, "/api/eleve/reponses") => {
            let envoi: Envoi = lire_corps(requete)?;
            if envoi.reponses.len() > 500 {
                return Err((413, "Trop de réponses d'un coup.".into()));
            }
            let mut base = verrou()?;
            let id = base.eleve_par_jeton(&jeton)?.id;
            let resultats = base.ajouter_reponses(id, envoi.reponses, &appli.contenu, t)?;
            let mut etat = etat_eleve(&base, id, t)?;
            etat["resultats"] = json!(resultats);
            Ok(etat)
        }
        (Method::Post, "/api/eleve/deconnexion") => {
            verrou()?.deconnexion_eleve(&jeton)?;
            Ok(json!({}))
        }

        // ---------- Enseignant ----------
        (Method::Post, "/api/prof/connexion") => {
            let m: MotDePasse = lire_corps(requete)?;
            let jeton = verrou()?.connexion_prof(&ip, &m.mot_de_passe, t)?;
            Ok(json!({ "jeton": jeton }))
        }
        (_, c) if c.starts_with("/api/prof/") => {
            verrou()?.verifier_prof(&jeton, t)?;
            api_prof(appli, requete, methode, chemin, url)
        }
        _ => Err((404, "Adresse inconnue.".into())),
    }
}

fn api_prof(
    appli: &Appli,
    requete: &mut Request,
    methode: &Method,
    chemin: &str,
    url: &str,
) -> Result<Value, Erreur> {
    let verrou = || {
        appli
            .base
            .lock()
            .map_err(|_| (500, "Serveur indisponible.".to_owned()))
    };
    match (methode, chemin) {
        (Method::Get, "/api/prof/classes") => {
            let base = verrou()?;
            Ok(json!({
                "classes": base.etat.classes,
                "eleves": base.etat.eleves.iter().map(|e| json!({
                    "id": e.id, "classe": e.classe, "nom": e.nom, "code": e.code,
                    "connecte": !e.jetons.is_empty(),
                })).collect::<Vec<_>>(),
            }))
        }
        (Method::Post, "/api/prof/mot-de-passe") => {
            let m: ChangementMdp = lire_corps(requete)?;
            verrou()?.changer_mot_de_passe(&m.ancien, &m.nouveau)?;
            Ok(json!({}))
        }
        (Method::Post, "/api/prof/classes") => {
            let c: NouvelleClasse = lire_corps(requete)?;
            let id = verrou()?.creer_classe(&c.nom, &c.niveau)?;
            Ok(json!({ "id": id }))
        }
        (Method::Post, "/api/prof/classe") => {
            let c: ModifClasse = lire_corps(requete)?;
            verrou()?.modifier_classe(c.id, c.nom.as_deref(), c.points_ouverts, &appli.contenu)?;
            Ok(json!({}))
        }
        (Method::Post, "/api/prof/classe/supprimer") => {
            let c: Id = lire_corps(requete)?;
            verrou()?.supprimer_classe(c.id)?;
            Ok(json!({}))
        }
        (Method::Post, "/api/prof/eleves") => {
            let e: NouveauxEleves = lire_corps(requete)?;
            let n = verrou()?.ajouter_eleves(e.classe, &e.noms)?;
            Ok(json!({ "ajoutes": n }))
        }
        (Method::Post, "/api/prof/eleve/code") => {
            let e: Id = lire_corps(requete)?;
            let code = verrou()?.nouveau_code(e.id)?;
            Ok(json!({ "code": code }))
        }
        (Method::Post, "/api/prof/eleve/supprimer") => {
            let e: Id = lire_corps(requete)?;
            verrou()?.supprimer_eleves(&HashSet::from([e.id]))?;
            Ok(json!({}))
        }
        (Method::Get, "/api/prof/suivi") => {
            let classe = parametre(url, "classe")
                .and_then(|c| c.parse::<u64>().ok())
                .ok_or((400, "Classe manquante.".to_owned()))?;
            suivi(&*verrou()?, appli, classe)
        }
        _ => Err((404, "Adresse inconnue.".into())),
    }
}

/// Ce dont l'appareil de l'élève a besoin pour construire ses séances.
fn etat_eleve(base: &Base, id: u64, t: u64) -> Result<Value, Erreur> {
    let eleve = base
        .etat
        .eleves
        .iter()
        .find(|e| e.id == id)
        .ok_or((404, "Élève inconnu.".to_owned()))?;
    let classe = base
        .classe(eleve.classe)
        .ok_or((404, "Classe introuvable.".to_owned()))?;
    let reponses = base.reponses(id);
    let bilans: HashMap<&str, donnees::Bilan> = classe
        .points_ouverts
        .iter()
        .map(|p| (p.as_str(), donnees::bilan(reponses, p)))
        .collect();
    let deja_faits: HashSet<&str> = reponses.iter().map(|r| r.i.as_str()).collect();
    Ok(json!({
        "eleve": { "nom": eleve.nom },
        "classe": { "nom": classe.nom, "niveau": classe.niveau },
        "points": classe.points_ouverts,
        "bilans": bilans,
        "cartes": donnees::etats_cartes(reponses),
        "a_revoir": donnees::items_a_revoir(reponses),
        "faits": deja_faits,
        "aujourdhui": donnees::jour(t),
    }))
}

/// Tableau de suivi d'une classe : maîtrise par élève et par point, erreurs fréquentes.
fn suivi(base: &Base, appli: &Appli, classe_id: u64) -> Result<Value, Erreur> {
    let classe = base
        .classe(classe_id)
        .ok_or((404, "Classe introuvable.".to_owned()))?;
    let points: Vec<&str> = appli
        .contenu
        .catalogue
        .iter()
        .filter(|p| p.disponible && p.niveau == classe.niveau)
        .map(|p| p.id.as_str())
        .collect();
    let eleves: Vec<_> = base
        .etat
        .eleves
        .iter()
        .filter(|e| e.classe == classe_id)
        .collect();
    let mut lignes = Vec::new();
    // Par exercice : réponses, réussites, et compte de chaque réponse fausse.
    let mut par_item: HashMap<&str, (u32, u32, HashMap<String, u32>)> = HashMap::new();
    let jour_courant = donnees::jour(donnees::maintenant());
    for e in &eleves {
        let reponses = base.reponses(e.id);
        let bilans: HashMap<&str, donnees::Bilan> = points
            .iter()
            .map(|p| (*p, donnees::bilan(reponses, p)))
            .collect();
        let cartes = donnees::etats_cartes(reponses);
        let cartes_dues = cartes
            .iter()
            .filter(|(id, c)| {
                c.prochaine <= jour_courant
                    && appli
                        .contenu
                        .cartes
                        .get(*id)
                        .is_some_and(|p| classe.points_ouverts.contains(p))
            })
            .count();
        let derniere = reponses.last().map_or(0, |r| r.t);
        let jours_actifs: HashSet<u64> = reponses
            .iter()
            .filter(|r| donnees::jour(r.t) + 7 > jour_courant)
            .map(|r| donnees::jour(r.t))
            .collect();
        lignes.push(json!({
            "id": e.id, "nom": e.nom, "bilans": bilans, "derniere": derniere,
            "jours_actifs_7j": jours_actifs.len(), "cartes_dues": cartes_dues,
        }));
        for r in reponses.iter().filter(|r| r.m != "carte") {
            let entree = par_item.entry(r.i.as_str()).or_default();
            entree.0 += 1;
            if r.ok {
                entree.1 += 1;
            } else {
                *entree.2.entry(r.r.to_string()).or_default() += 1;
            }
        }
    }
    let mut items: Vec<Value> = par_item
        .into_iter()
        .filter(|(_, (n, _, _))| *n >= 3)
        .map(|(id, (n, ok, fausses))| {
            let mut fausses: Vec<(String, u32)> = fausses.into_iter().collect();
            fausses.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            fausses.truncate(3);
            let point = appli.contenu.items.get(id).map(|i| i.point.clone());
            json!({
                "id": id, "point": point, "reponses": n, "reussite": ok as f32 / n as f32,
                "erreurs": fausses.into_iter().map(|(r, c)| json!({
                    "reponse": serde_json::from_str::<Value>(&r).unwrap_or(Value::Null),
                    "nombre": c,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    items.sort_by(|a, b| {
        a["reussite"]
            .as_f64()
            .partial_cmp(&b["reussite"].as_f64())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(json!({ "classe": classe, "points": points, "eleves": lignes, "items": items }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_parametres_et_les_chemins_sont_lus_prudemment() {
        assert_eq!(
            parametre("/api/prof/suivi?classe=12&x=1", "classe").as_deref(),
            Some("12")
        );
        assert_eq!(parametre("/api/prof/suivi", "classe"), None);
        let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
        assert_eq!(fichier(&web, "/").status_code().0, 200);
        assert_eq!(fichier(&web, "/../Cargo.toml").status_code().0, 404);
        assert_eq!(
            fichier(&web, "/contenu/../../Cargo.toml").status_code().0,
            404
        );
    }
}
