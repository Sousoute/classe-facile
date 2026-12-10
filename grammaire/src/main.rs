//! Grammaire au collège : serveur de l'application élève et du tableau de bord.
//!
//! Variables d'environnement :
//! - `GRAMMAIRE_PORT` (8080 par défaut)
//! - `GRAMMAIRE_DONNEES` : dossier des données (`./donnees`)
//! - `GRAMMAIRE_WEB` : dossier des pages et du contenu (`./web`)
//! - `GRAMMAIRE_PROXY=1` : le serveur est derrière un proxy HTTPS (Caddy…)
//!
//! `grammaire-serveur --verifier` vérifie le contenu et s'arrête.

mod contenu;
mod donnees;
mod http;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

fn variable(nom: &str, defaut: &str) -> String {
    std::env::var(nom).unwrap_or_else(|_| defaut.to_owned())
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
    let (base, mot_de_passe) = match donnees::Base::ouvrir(&dossier) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    if let Some(mdp) = mot_de_passe {
        println!("Premier démarrage. Mot de passe enseignant : {mdp}");
        println!("Notez-le, puis changez-le dans le tableau de bord (/prof).");
    }
    let port: u16 = variable("GRAMMAIRE_PORT", "8080").parse().unwrap_or(8080);
    let serveur = match tiny_http::Server::http(("0.0.0.0", port)) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("Impossible d'écouter sur le port {port} : {e}");
            std::process::exit(1);
        }
    };
    let appli = Arc::new(http::Appli {
        base: Mutex::new(base),
        contenu,
        web,
        derriere_proxy: variable("GRAMMAIRE_PROXY", "0") == "1",
    });
    println!("Serveur prêt sur le port {port}. Élèves : /   Enseignant : /prof");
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
