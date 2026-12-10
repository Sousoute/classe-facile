//! Grammaire au collège : serveur de l'application élève et du tableau de bord.
//!
//! Variables d'environnement :
//! - `GRAMMAIRE_IP`, `GRAMMAIRE_PORT` : adresse d'écoute (`0.0.0.0`, 8080).
//!   À défaut, `IP`/`PORT` puis `ALWAYSDATA_HTTPD_IP`/`ALWAYSDATA_HTTPD_PORT`,
//!   fournies par certains hébergeurs (alwaysdata…).
//! - `GRAMMAIRE_DONNEES` : dossier des données (`./donnees`)
//! - `GRAMMAIRE_WEB` : dossier des pages et du contenu (`./web`)
//! - `GRAMMAIRE_PROXY=1` : le serveur est derrière un proxy HTTPS (Caddy…)
//!
//! `grammaire-serveur --verifier` vérifie le contenu et s'arrête.
//! `grammaire-serveur --nouveau-mot-de-passe` remplace le mot de passe
//! enseignant (serveur arrêté) et l'affiche.

mod contenu;
mod donnees;
mod http;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

fn variable(nom: &str, defaut: &str) -> String {
    std::env::var(nom).unwrap_or_else(|_| defaut.to_owned())
}

/// Première variable définie et non vide parmi `noms`, sinon `defaut`.
fn premiere(noms: &[&str], defaut: &str) -> String {
    noms.iter()
        .filter_map(|n| std::env::var(n).ok())
        .find(|v| !v.trim().is_empty())
        .map_or_else(|| defaut.to_owned(), |v| v.trim().to_owned())
}

fn main() {
    let web = PathBuf::from(variable("GRAMMAIRE_WEB", "web"));
    let contenu = match contenu::Contenu::charger(&web.join("contenu")) {
        Ok(c) => c,
        Err(erreurs) => {
            eprintln!("Le contenu contient {} erreur(s) :", erreurs.len());
            for e in erreurs {
                eprintln!("  - {e}");
            }
            std::process::exit(1);
        }
    };
    let disponibles = contenu.catalogue.iter().filter(|p| p.disponible).count();
    println!(
        "Contenu : {disponibles} point(s) disponible(s) sur {}, {} exercices, {} cartes.",
        contenu.catalogue.len(),
        contenu.items.len(),
        contenu.cartes.len()
    );
    if std::env::args().any(|a| a == "--verifier") {
        for p in contenu.catalogue.iter().filter(|p| p.disponible) {
            println!(
                "  {} · {} : {} exercices",
                p.id,
                p.titre,
                contenu.nb_items(&p.id)
            );
        }
        return;
    }

    let dossier = PathBuf::from(variable("GRAMMAIRE_DONNEES", "donnees"));
    let (mut base, mot_de_passe) = match donnees::Base::ouvrir(&dossier) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    if std::env::args().any(|a| a == "--nouveau-mot-de-passe") {
        match base.reinitialiser_mot_de_passe() {
            Ok(mdp) => {
                println!("Nouveau mot de passe enseignant : {mdp}");
                println!("Relancez le serveur, puis changez-le dans le tableau de bord (/prof).");
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(mdp) = mot_de_passe {
        println!("Premier démarrage. Mot de passe enseignant : {mdp}");
        println!("Notez-le, puis changez-le dans le tableau de bord (/prof).");
    }
    let ip = premiere(&["GRAMMAIRE_IP", "IP", "ALWAYSDATA_HTTPD_IP"], "0.0.0.0");
    let texte_port = premiere(&["GRAMMAIRE_PORT", "PORT", "ALWAYSDATA_HTTPD_PORT"], "8080");
    let Ok(port) = texte_port.parse::<u16>() else {
        eprintln!("Port invalide : {texte_port}");
        std::process::exit(1);
    };
    let serveur = match tiny_http::Server::http((ip.as_str(), port)) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("Impossible d'écouter sur {ip}, port {port} : {e}");
            std::process::exit(1);
        }
    };
    let appli = Arc::new(http::Appli {
        base: Mutex::new(base),
        contenu,
        web,
        derriere_proxy: variable("GRAMMAIRE_PROXY", "0") == "1",
    });
    println!("Serveur prêt sur {ip}, port {port}. Élèves : /   Enseignant : /prof");
    let mut fils = Vec::new();
    for _ in 0..8 {
        let serveur = Arc::clone(&serveur);
        let appli = Arc::clone(&appli);
        fils.push(thread::spawn(move || {
            for requete in serveur.incoming_requests() {
                http::repondre(&appli, requete);
            }
        }));
    }
    for f in fils {
        let _ = f.join();
    }
}
