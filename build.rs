//! Sous Windows : l'icône et les informations affichées par l'Explorateur.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/classe-facile.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon/classe-facile.ico")
            .set("ProductName", "Classe Facile")
            .set("FileDescription", "Classe Facile")
            .compile()
            .expect("ressources Windows");
    }
}
