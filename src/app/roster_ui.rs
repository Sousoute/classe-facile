//! Fenêtre « Liste du collège » : le Nextcloud ou le dossier partagé, le nom du
//! professeur, ses classes à cocher, et l'import des listes Pronote par le
//! référent. Les règles sont dans `crate::roster`, les échanges dans
//! `crate::shared` ; ils se font dans un fil à part, l'écran ne se fige pas.

use super::*;
use crate::roster::{self, Changes, Directory, Match, Teacher};
use crate::shared::{self, Account, Pending, Source};

/// Rythme de relecture d'un dossier, puis de Nextcloud (fenêtre ouverte ou non).
const FOLDER_EVERY: u64 = 10;
const CLOUD_OPEN: u64 = 30;
const CLOUD_EVERY: u64 = 300;
/// Entre deux « l'accord est-il donné ? », et au bout de combien on renonce.
const POLL: std::time::Duration = std::time::Duration::from_secs(2);
const LOGIN_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);

/// Ce que rend un échange avec le partage.
enum Outcome {
    /// Relecture : la liste et, si la fenêtre est ouverte, les professeurs.
    Loaded(Result<Option<Directory>, String>, Option<Vec<Teacher>>),
    /// Page de connexion prête, puis accord donné ou refusé.
    Login(Result<Pending, String>),
    Granted(Result<(Account, Vec<String>), String>),
    Folders(Result<Vec<String>, String>),
    /// Nouveau partage choisi, avec sa liste s'il en a une.
    Joined(Source, Result<Option<Directory>, String>),
    Read(Result<Import, String>),
    Written(Result<Directory, String>),
    TeacherSaved(Result<(), String>),
}

/// Import lu, qui attend l'accord du référent.
struct Import {
    list: Directory,
    changes: Changes,
    /// Version de la liste sur laquelle il s'appuie.
    version: Option<String>,
}

#[derive(Default)]
pub(crate) struct RosterUi {
    pub(super) open: bool,
    ready: bool,
    account: Option<Account>,
    list: Directory,
    error: Option<String>,
    teachers: Vec<Teacher>,
    checked: Option<std::time::Instant>,
    /// Échange demandé par le professeur, et ce qu'on lui en dit.
    busy: Option<(&'static str, mpsc::Receiver<Outcome>)>,
    /// Relecture discrète.
    refresh: Option<mpsc::Receiver<Outcome>>,
    /// Arrête l'attente d'un accord dans le navigateur.
    cancel: Arc<std::sync::atomic::AtomicBool>,
    server: String,
    folders: Vec<String>,
    picked: Vec<String>,
    pending: Option<Import>,
    import_error: Option<String>,
    /// Classes déjà dans le carnet, à rapprocher une par une.
    matching: Vec<(String, Match)>,
}

/// Lance un échange dans un fil à part ; l'écran est réveillé à la fin.
fn job(
    ctx: &egui::Context,
    work: impl FnOnce() -> Outcome + Send + 'static,
) -> mpsc::Receiver<Outcome> {
    let (sender, receiver) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let _ = sender.send(work());
        ctx.request_repaint();
    });
    receiver
}

/// Attend que le professeur accepte dans son navigateur.
fn wait_for_grant(
    pending: &Pending,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(Account, Vec<String>), String> {
    let start = std::time::Instant::now();
    while start.elapsed() < LOGIN_LIMIT {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(String::new());
        }
        if let Some(account) = shared::poll_login(pending)? {
            let folders = account.folders()?;
            return Ok((account, folders));
        }
        thread::sleep(POLL);
    }
    Err("L’accord n’a pas été donné à temps : recommencez.".into())
}

impl RosterUi {
    /// « 3A001 » pour un élève relié à la liste.
    pub(crate) fn code(&self, student: &Student) -> Option<&str> {
        self.list
            .get(&student.uid)
            .map(|e| e.code.as_str())
            .filter(|c| !c.is_empty())
    }

    pub(crate) fn has_left(&self, class: &Classroom, student: &Student) -> bool {
        roster::has_left(&self.list, class, student)
    }
}

/// « 3 élèves arrivent : Léa, Tom, Inès… »
fn few(names: &[String]) -> String {
    let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    match names.len() {
        n if n > 3 => format!("{shown} et {} autres", n - 3),
        _ => shown,
    }
}

fn students(n: usize) -> String {
    format!("{n} élève{}", if n > 1 { "s" } else { "" })
}

impl ClasseFacileApp {
    /// Le partage choisi : Nextcloud d'abord, sinon un dossier.
    fn source(&self) -> Option<Source> {
        match &self.roster.account {
            Some(account) if account.folder.is_empty() => None,
            Some(account) => Some(Source::Cloud(account.clone())),
            None => self
                .data
                .roster_folder
                .as_ref()
                .map(|f| Source::Folder(PathBuf::from(f))),
        }
    }

    /// À chaque image : range les réponses arrivées et relit la liste de temps
    /// en temps ; les nouveaux élèves rejoignent les classes reliées.
    pub(crate) fn roster_tick(&mut self, ctx: &egui::Context) {
        if !self.roster.ready {
            self.roster.ready = true;
            self.roster.account = shared::load_account();
            if self.source().is_none() {
                self.roster.list = self.data.directory.clone().unwrap_or_default();
            }
        }
        if let Some((_, receiver)) = &self.roster.busy {
            match receiver.try_recv() {
                Ok(outcome) => {
                    self.roster.busy = None;
                    self.roster_outcome(ctx, outcome);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.roster.busy = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(receiver) = &self.roster.refresh {
            match receiver.try_recv() {
                Ok(outcome) => {
                    self.roster.refresh = None;
                    self.roster_outcome(ctx, outcome);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.roster.refresh = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some(source) = self.source() else {
            return;
        };
        let every = std::time::Duration::from_secs(match &source {
            Source::Folder(_) => FOLDER_EVERY,
            Source::Cloud(_) if self.roster.open => CLOUD_OPEN,
            Source::Cloud(_) => CLOUD_EVERY,
        });
        let waited = self.roster.checked.map_or(every, |at| at.elapsed());
        // À redemander à chaque image, sinon l'application s'endort.
        ctx.request_repaint_after(every.saturating_sub(waited));
        if waited < every || self.roster.busy.is_some() || self.roster.refresh.is_some() {
            return;
        }
        self.roster.checked = Some(std::time::Instant::now());
        let names = self.roster.open;
        self.roster.refresh = Some(job(ctx, move || {
            let list = roster::read(&source).map(|found| found.map(|(list, _)| list));
            let teachers = (names && list.is_ok())
                .then(|| roster::teachers(&source).ok())
                .flatten();
            Outcome::Loaded(list, teachers)
        }));
    }

    fn start(
        &mut self,
        ctx: &egui::Context,
        text: &'static str,
        work: impl FnOnce() -> Outcome + Send + 'static,
    ) {
        // Une relecture partie avant répondrait avec l'ancien état.
        self.roster.refresh = None;
        self.roster.busy = Some((text, job(ctx, work)));
    }

    fn roster_outcome(&mut self, ctx: &egui::Context, outcome: Outcome) {
        match outcome {
            Outcome::Loaded(list, teachers) => {
                if let Some(teachers) = teachers {
                    self.roster.teachers = teachers;
                }
                match list {
                    Ok(list) => {
                        self.roster.error = None;
                        self.use_list(list.unwrap_or_default());
                    }
                    // La dernière liste lue reste affichée.
                    Err(error) => self.roster.error = Some(error),
                }
            }
            Outcome::Login(Ok(pending)) => {
                crate::desktop::open_with_system(&pending.login);
                let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.roster.cancel = cancel.clone();
                self.start(ctx, "Acceptez dans votre navigateur…", move || {
                    Outcome::Granted(wait_for_grant(&pending, &cancel))
                });
            }
            Outcome::Granted(Ok((account, folders))) => {
                self.roster.error = None;
                self.roster.folders = folders;
                self.roster.account = Some(account);
                self.keep_account();
            }
            Outcome::Folders(Ok(folders)) => {
                self.roster.error = folders.is_empty().then(|| {
                    "Aucun dossier dans ce Nextcloud : demandez au référent de vous partager le \
                     sien, puis « Actualiser »."
                        .into()
                });
                self.roster.folders = folders;
            }
            Outcome::Joined(source, list) => self.join(ctx, source, list),
            Outcome::Read(Ok(import)) => self.roster.pending = Some(import),
            Outcome::Written(Ok(list)) => {
                self.toast("Liste du collège enregistrée.");
                self.data.directory = None;
                save(&self.data);
                self.use_list(list);
            }
            Outcome::TeacherSaved(Ok(())) => self.roster.checked = None,
            Outcome::Read(Err(error)) | Outcome::Written(Err(error)) => {
                self.roster.import_error = Some(sentence(&error));
            }
            Outcome::TeacherSaved(Err(error)) => {
                self.roster.error = Some(format!(
                    "Votre nom n’a pas pu être partagé. {}",
                    sentence(&error)
                ));
            }
            Outcome::Login(Err(error))
            | Outcome::Granted(Err(error))
            | Outcome::Folders(Err(error)) => {
                self.roster.error = (!error.is_empty()).then(|| sentence(&error));
            }
        }
    }

    fn keep_account(&mut self) {
        if let Err(error) = shared::save_account(self.roster.account.as_ref()) {
            self.roster.error = Some(format!("Connexion non enregistrée ({error})."));
        }
    }

    /// Le chiffrement des données vient de changer : le compte suit.
    pub(crate) fn account_follows_encryption(&mut self) {
        if self.roster.account.is_some() {
            self.keep_account();
        }
    }

    fn use_list(&mut self, list: Directory) {
        self.roster.list = list;
        let before = serde_json::to_vec(&self.data.classes).ok();
        let news = roster::sync(&mut self.data, &self.roster.list);
        if serde_json::to_vec(&self.data.classes).ok() != before {
            save(&self.data);
        }
        if !news.is_empty() {
            let verb = if news.len() > 1 { "arrivent" } else { "arrive" };
            self.toast(format!(
                "Liste du collège : {} {verb}, {}.",
                students(news.len()),
                few(&news)
            ));
        }
    }

    pub(crate) fn open_roster(&mut self) {
        self.roster.open = true;
        self.roster.checked = None;
        self.settings_open = false;
    }

    /// Lien vers la liste sur la page de bienvenue.
    pub(crate) fn welcome_roster(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Votre collège partage sa liste d’élèves ?")
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new("Cochez vos classes : elles arrivent avec tous leurs élèves.")
                .color(theme::muted(dark)),
        );
        if ui.button("Choisir mes classes…").clicked() {
            self.open_roster();
        }
        ui.add_space(24.0);
    }

    pub(crate) fn roster_window(&mut self, ctx: &egui::Context) {
        if !self.roster.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Liste du collège")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, navbar::HEIGHT / 2.0])
            .show(ctx, |ui| {
                ui.set_width(520.0);
                let height = ctx.content_rect().height() - navbar::HEIGHT - 130.0;
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height.min(560.0))
                    .show(ui, |ui| {
                        if !self.roster.matching.is_empty() {
                            self.match_class(ui);
                        } else if self.roster.pending.is_some() {
                            self.confirm_list(ui);
                        } else {
                            self.roster_content(ui);
                        }
                    });
            });
        if !open {
            self.roster.open = false;
            self.roster.pending = None;
            self.roster.matching.clear();
        }
    }

    fn roster_content(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let muted = |text: &str| RichText::new(text).size(12.0).color(theme::muted(dark));
        Self::settings_section(ui, "Partage");
        Self::settings_group(ui, |ui| self.share_settings(ui));

        ui.add_space(10.0);
        Self::settings_section(ui, "Mes classes");
        Self::settings_group(ui, |ui| self.my_classes(ui));

        ui.add_space(10.0);
        Self::settings_section(ui, "Pour le référent");
        Self::settings_group(ui, |ui| {
            let undecided = self
                .roster
                .account
                .as_ref()
                .is_some_and(|a| a.folder.is_empty());
            let ready = self.roster.error.is_none() && self.roster.busy.is_none() && !undecided;
            let import = egui::Button::new("Importer des listes Pronote (PDF)…");
            if ui.add_enabled(ready, import).clicked() {
                self.pick_lists(ui.ctx());
            }
            ui.label(muted(
                "Le PDF « Liste des élèves par classe », avec la date de naissance. Prenez \
                 toutes les classes ensemble : un élève qui change de classe est alors \
                 reconnu. Seuls le nom, le prénom et la classe sont gardés.",
            ));
            if let Some(error) = &self.roster.import_error {
                ui.label(RichText::new(error).color(theme::warn_text(dark)));
            }
        });
    }

    /// Où vit la liste : Nextcloud par Internet, ou un dossier synchronisé.
    fn share_settings(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let small = |text: &str| RichText::new(text).size(12.0).color(theme::muted(dark));
        if let Some((text, _)) = &self.roster.busy {
            let text = *text;
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(16.0));
                ui.label(text);
                if ui.button("Annuler").clicked() {
                    self.roster
                        .cancel
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    self.roster.busy = None;
                }
            });
        } else if let Some(account) = self.roster.account.clone() {
            ui.add(
                egui::Label::new(format!(
                    "{} · {}",
                    account.server.trim_start_matches("https://"),
                    account.login
                ))
                .truncate(),
            );
            self.cloud_folder(ui, &account);
            if ui.button("Se déconnecter").clicked() {
                self.leave_cloud();
            }
        } else if let Some(folder) = self.data.roster_folder.clone() {
            ui.add(egui::Label::new(folder).truncate());
            ui.horizontal(|ui| {
                if ui.button("Changer de dossier…").clicked() {
                    self.pick_shared_folder(ui.ctx());
                }
                if ui.button("Passer par Nextcloud").clicked() {
                    self.data.roster_folder = None;
                    self.roster.error = None;
                    save(&self.data);
                }
            });
        } else {
            ui.label("Adresse du Nextcloud du collège");
            let mut go = false;
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.roster.server)
                        .margin(widgets::FIELD)
                        .hint_text("nuage.exemple.fr")
                        .desired_width(300.0),
                );
                go = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                go |= widgets::filled_button(ui, "Se connecter", None, 34.0).clicked();
            });
            ui.label(small(
                "Votre navigateur s’ouvre : connectez-vous et acceptez. Rien à installer, et \
                 Classe Facile ne voit pas votre mot de passe.",
            ));
            if go {
                self.connect(ui.ctx());
            }
            if widgets::text_action(ui, "Utiliser plutôt un dossier de l’ordinateur…", 13.0)
                .clicked()
            {
                self.pick_shared_folder(ui.ctx());
            }
        }
        if let Some(error) = &self.roster.error {
            ui.label(RichText::new(error).color(theme::warn_text(dark)));
        }
    }

    /// Le dossier partagé, parmi ceux du compte.
    fn cloud_folder(&mut self, ui: &mut egui::Ui, account: &Account) {
        // Après un redémarrage, les dossiers sont à relire.
        let mut reload = self.roster.folders.is_empty() && self.roster.error.is_none();
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.label("Dossier partagé");
            let shown = if account.folder.is_empty() {
                "Choisir…"
            } else {
                &account.folder
            };
            egui::ComboBox::from_id_salt("cloud_folder")
                .selected_text(shown)
                .width(260.0)
                .show_ui(ui, |ui| {
                    for folder in &self.roster.folders {
                        if ui
                            .selectable_label(*folder == account.folder, folder)
                            .clicked()
                        {
                            chosen = Some(folder.clone());
                        }
                    }
                });
            reload |= ui
                .button("Actualiser")
                .on_hover_text("Relire les dossiers de votre Nextcloud")
                .clicked();
        });
        if reload {
            let account = account.clone();
            self.start(ui.ctx(), "Lecture des dossiers…", move || {
                Outcome::Folders(account.folders())
            });
        }
        if let Some(folder) = chosen.filter(|f| *f != account.folder) {
            let mut account = account.clone();
            account.folder = folder;
            let source = Source::Cloud(account);
            self.open_source(ui.ctx(), source);
        }
    }

    fn connect(&mut self, ctx: &egui::Context) {
        self.roster.error = None;
        match shared::server_address(&self.roster.server) {
            Ok(server) => self.start(ctx, "Connexion à Nextcloud…", move || {
                Outcome::Login(shared::start_login(&server))
            }),
            Err(error) => self.roster.error = Some(error),
        }
    }

    /// Les classes restent ; seul le lien avec Nextcloud est coupé.
    fn leave_cloud(&mut self) {
        if let Some(account) = self.roster.account.take() {
            thread::spawn(move || account.revoke());
        }
        self.keep_account();
        self.roster.error = None;
        self.roster.teachers.clear();
        self.roster.folders.clear();
        self.roster.refresh = None;
        self.roster.list = Directory::default();
    }

    fn my_classes(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.horizontal(|ui| {
            ui.label("Votre nom");
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.data.teacher)
                    .margin(widgets::FIELD)
                    .hint_text("Madame Dupont")
                    .desired_width(220.0),
            );
            if field.lost_focus() {
                save(&self.data);
            }
            let teachers = self.roster.teachers.clone();
            if !teachers.is_empty() {
                egui::ComboBox::from_id_salt("known_teachers")
                    .selected_text("Déjà inscrits")
                    .show_ui(ui, |ui| {
                        for t in teachers {
                            if ui.button(&t.name).clicked() {
                                // Ses classes de l'an dernier ne sont plus les siennes.
                                self.roster.picked = if t.year == self.roster.list.year {
                                    t.classes
                                } else {
                                    Vec::new()
                                };
                                self.data.teacher = t.name;
                                save(&self.data);
                            }
                        }
                    });
            }
        });
        ui.add_space(6.0);
        let classes = self.roster.list.classes();
        if classes.is_empty() {
            ui.label(
                RichText::new(if self.roster.error.is_some() {
                    "La liste n’est pas accessible pour l’instant. Vos classes, elles, sont là."
                } else if self.roster.refresh.is_some() || self.roster.busy.is_some() {
                    "Lecture de la liste…"
                } else {
                    "La liste est vide : le référent doit d’abord l’importer."
                })
                .color(theme::muted(dark)),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            for (name, count) in &classes {
                let linked = roster::linked(&self.data, &self.roster.list, name);
                let on = linked || self.roster.picked.contains(name);
                let label = format!("{name} · {count}");
                let chip = ui
                    .add_enabled(
                        !linked,
                        egui::Button::new(label)
                            .selected(on)
                            .min_size(Vec2::new(72.0, 34.0)),
                    )
                    .on_disabled_hover_text("Déjà dans vos classes");
                if chip.clicked() {
                    if on {
                        self.roster.picked.retain(|p| p != name);
                    } else {
                        self.roster.picked.push(name.clone());
                    }
                }
            }
        });
        let chosen: Vec<String> = classes
            .into_iter()
            .map(|(name, _)| name)
            .filter(|n| self.roster.picked.contains(n))
            .filter(|n| !roster::linked(&self.data, &self.roster.list, n))
            .collect();
        ui.add_space(8.0);
        let label = match chosen.len() {
            0 => "Cochez vos classes".to_owned(),
            1 => "Ajouter cette classe".to_owned(),
            n => format!("Ajouter ces {n} classes"),
        };
        ui.add_enabled_ui(!chosen.is_empty(), |ui| {
            if widgets::filled_button(ui, &label, None, 34.0).clicked() {
                self.take_classes(ui.ctx(), &chosen);
            }
        });
    }

    /// Ajoute les classes choisies ; celles qui existent déjà dans le carnet
    /// passent d'abord par un rapprochement que le professeur valide.
    fn take_classes(&mut self, ctx: &egui::Context, chosen: &[String]) {
        self.push_undo_snapshot();
        let empty = self.data.classes.is_empty();
        let mut added = 0;
        for name in chosen {
            match roster::same_name(&self.data, name) {
                Some(index) => {
                    let found = roster::compare(&self.roster.list, name, &self.data.classes[index]);
                    self.roster.matching.push((name.clone(), found));
                }
                None => {
                    roster::add_class(&mut self.data, &self.roster.list, name);
                    added += 1;
                }
            }
        }
        if empty && added > 0 {
            self.data.active_class = 0;
            self.class_changed();
        }
        save(&self.data);
        self.roster.picked.clear();
        if added > 0 {
            self.toast(if added > 1 {
                format!("{added} classes ajoutées, avec leurs élèves.")
            } else {
                "Classe ajoutée, avec ses élèves.".to_owned()
            });
        }
        self.classes_chosen(ctx);
    }

    /// Quand tout est relié : retient les classes sous le nom du professeur.
    fn classes_chosen(&mut self, ctx: &egui::Context) {
        if !self.roster.matching.is_empty() {
            return;
        }
        let Some(source) = self.source() else {
            return;
        };
        let year = self.roster.list.year.clone();
        let teacher = Teacher {
            name: self.data.teacher.trim().to_owned(),
            classes: self
                .data
                .classes
                .iter()
                .filter(|c| !c.roster.is_empty() && c.roster_year == year)
                .map(|c| c.roster.clone())
                .collect(),
            year,
        };
        self.start(ctx, "Enregistrement de vos classes…", move || {
            Outcome::TeacherSaved(roster::write_teacher(&source, &teacher))
        });
    }

    /// Une classe du carnet face à celle de la liste : qui est reconnu, qui
    /// sera ajouté, et qui sont les autres.
    fn match_class(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some((name, mut found)) = self.roster.matching.first().cloned() else {
            return;
        };
        let Some(index) = roster::same_name(&self.data, &name) else {
            self.roster.matching.remove(0);
            return;
        };
        let class = &self.data.classes[index];
        let order = self.data.student_order;
        ui.label(
            RichText::new(format!("Vous avez déjà la classe {}", class.name))
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new(format!(
                "{} reconnu{} : notes, photos et commentaires ne bougent pas.",
                students(found.known.len()),
                if found.known.len() > 1 { "s" } else { "" },
            ))
            .color(theme::muted(dark)),
        );
        let taken: Vec<String> = found
            .alone
            .iter()
            .filter_map(|(_, id)| id.clone())
            .collect();
        if !found.alone.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new("Absents de la liste du collège").family(theme::bold()));
            ui.label(
                RichText::new(
                    "Un nom écrit autrement ? Dites qui c’est. Sinon, l’élève reste chez vous.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            let missing = found.missing.clone();
            for (id, choice) in &mut found.alone {
                let Some(student) = class.students.iter().find(|s| s.id == *id) else {
                    continue;
                };
                let label = |id: &String| {
                    self.roster
                        .list
                        .get(id)
                        .map(|e| e.label())
                        .unwrap_or_default()
                };
                ui.horizontal(|ui| {
                    let size = Vec2::new(220.0, 24.0);
                    let left = egui::Layout::left_to_right(egui::Align::Center);
                    ui.allocate_ui_with_layout(size, left, |ui| {
                        ui.set_min_width(size.x);
                        ui.add(egui::Label::new(student.display_name(order)).truncate());
                    });
                    egui::ComboBox::from_id_salt(("who", *id))
                        .width(230.0)
                        .selected_text(choice.as_ref().map_or("Garder à part".into(), label))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(choice, None, "Garder à part");
                            for m in missing.iter().filter(|m| !taken.contains(m)) {
                                ui.selectable_value(choice, Some(m.clone()), label(m));
                            }
                        });
                });
            }
        }
        let new: Vec<String> = found
            .missing
            .iter()
            .filter(|m| !found.alone.iter().any(|(_, id)| id.as_ref() == Some(m)))
            .filter_map(|m| Some(self.roster.list.get(m)?.label()))
            .collect();
        if !new.is_empty() {
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!("Ajoutés à votre classe : {}", students(new.len())))
                    .family(theme::bold()),
            );
            ui.label(RichText::new(new.join(", ")).color(theme::muted(dark)));
        }
        self.roster.matching[0].1 = found.clone();
        ui.add_space(14.0);
        let (mut keep, mut skip) = (false, false);
        ui.horizontal(|ui| {
            keep = widgets::filled_button(ui, "Relier la classe", None, 34.0).clicked();
            skip = ui.button("Pas maintenant").clicked();
        });
        if keep {
            self.push_undo_snapshot();
            roster::link(&mut self.data, &self.roster.list, &name, index, &found);
            save(&self.data);
            self.toast(format!("Classe {name} reliée à la liste du collège."));
        }
        if keep || skip {
            self.roster.matching.remove(0);
            self.classes_chosen(ui.ctx());
        }
    }

    fn pick_shared_folder(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Dossier partagé du collège")
            .pick_folder()
        {
            self.open_source(ctx, Source::Folder(folder));
        }
    }

    fn open_source(&mut self, ctx: &egui::Context, source: Source) {
        self.roster.error = None;
        self.start(ctx, "Ouverture du dossier partagé…", move || {
            let list = roster::read(&source).map(|found| found.map(|(list, _)| list));
            Outcome::Joined(source, list)
        });
    }

    /// Une liste gardée ici rejoint le partage s'il n'en a pas ; s'il en a
    /// une, c'est elle qui fait foi et les classes sont à relier de nouveau.
    fn join(
        &mut self,
        ctx: &egui::Context,
        source: Source,
        shared: Result<Option<Directory>, String>,
    ) {
        let shared = match shared {
            Ok(shared) => shared,
            Err(error) => {
                self.roster.error = Some(error);
                return;
            }
        };
        let ours = [Some(self.roster.list.clone()), self.data.directory.clone()]
            .into_iter()
            .flatten()
            .find(|l| !l.students.is_empty());
        match &source {
            Source::Cloud(account) => {
                self.roster.account = Some(account.clone());
                self.data.roster_folder = None;
                self.keep_account();
            }
            Source::Folder(folder) => {
                self.data.roster_folder = Some(folder.to_string_lossy().into_owned());
            }
        }
        self.roster.teachers.clear();
        self.roster.checked = None;
        match (shared, ours) {
            (Some(shared), ours) => {
                if ours.is_some_and(|ours| ours != shared) {
                    self.forget_links(&shared);
                }
                self.data.directory = None;
                self.use_list(shared);
            }
            // Gardée dans les données tant qu'elle n'est pas arrivée.
            (None, Some(ours)) => {
                self.data.directory = Some(ours.clone());
                self.start(ctx, "Envoi de la liste…", move || {
                    Outcome::Written(roster::write(&source, &ours, None).map(|()| ours))
                });
            }
            (None, None) => {}
        }
        save(&self.data);
    }

    /// Classes reliées à une autre liste : les identifiants ne valent plus.
    fn forget_links(&mut self, list: &Directory) {
        for class in &mut self.data.classes {
            let foreign = class
                .students
                .iter()
                .any(|s| !s.uid.is_empty() && list.get(&s.uid).is_none());
            if foreign {
                class.roster.clear();
                class.roster_seen.clear();
                for s in &mut class.students {
                    s.uid.clear();
                }
            }
        }
    }

    fn pick_lists(&mut self, ctx: &egui::Context) {
        let Some(files) = rfd::FileDialog::new()
            .set_title("Listes d’élèves imprimées par Pronote")
            .add_filter("PDF", &["pdf"])
            .pick_files()
        else {
            return;
        };
        self.read_lists(ctx, &files);
    }

    fn read_lists(&mut self, ctx: &egui::Context, files: &[PathBuf]) {
        self.roster.import_error = None;
        let today = crate::library::today();
        let mut lists = Vec::new();
        for path in files {
            let read = fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| crate::pronote_list::read_pdf(&bytes, &today));
            match read {
                Ok(found) => lists.extend(found),
                Err(error) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.roster.import_error = Some(format!("{name} : {error}."));
                    return;
                }
            }
        }
        let source = self.source();
        let ours = self.roster.list.clone();
        self.start(ctx, "Lecture de la liste actuelle…", move || {
            // La dernière version partagée : un autre poste a pu l'écrire.
            let read = || {
                let (current, version) = match &source {
                    Some(source) => match roster::read(source)? {
                        Some((list, version)) => (list, Some(version)),
                        None => (Directory::default(), None),
                    },
                    None => (ours, None),
                };
                let year = crate::national::school_year(&today);
                let (list, changes) = current.import(&lists, &year, &today)?;
                Ok(Import {
                    list,
                    changes,
                    version,
                })
            };
            Outcome::Read(read())
        });
    }

    /// Ce que l'import va changer, avant de l'écrire pour tout le collège.
    fn confirm_list(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some(Import { changes, .. }) = &self.roster.pending else {
            return;
        };
        let total = changes.classes.iter().map(|(_, n)| n).sum();
        ui.label(
            RichText::new(format!(
                "{} dans {} classe{}",
                students(total),
                changes.classes.len(),
                if changes.classes.len() > 1 { "s" } else { "" }
            ))
            .size(17.0)
            .family(theme::bold())
            .color(theme::text(dark)),
        );
        let counts: Vec<String> = changes
            .classes
            .iter()
            .map(|(name, n)| format!("{name} · {n}"))
            .collect();
        ui.label(RichText::new(counts.join("   ")).color(theme::muted(dark)));
        ui.add_space(8.0);
        ui.label(format!(
            "{} nouveau{}",
            students(changes.added),
            if changes.added > 1 { "x" } else { "" }
        ));
        let block = |ui: &mut egui::Ui, title: &str, lines: &[String], ink: Color32| {
            if !lines.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(title).family(theme::bold()).color(ink));
                ui.label(RichText::new(lines.join("\n")).color(theme::muted(dark)));
            }
        };
        let ink = theme::text(dark);
        block(ui, "Changent de classe ou reviennent", &changes.moved, ink);
        block(ui, "Ne sont plus dans leur liste", &changes.gone, ink);
        block(
            ui,
            "À vérifier : homonyme, ou élève qui a changé de classe ? Dans ce cas, annulez et \
             importez aussi l’autre classe.",
            &changes.doubts,
            theme::warn_text(dark),
        );
        ui.add_space(14.0);
        let (mut write, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            write = widgets::filled_button(ui, "Enregistrer la liste", None, 34.0).clicked();
            cancel = ui.button("Annuler").clicked();
        });
        if cancel {
            self.roster.pending = None;
        }
        if write && let Some(import) = self.roster.pending.take() {
            self.write_list(ui.ctx(), import);
        }
    }

    fn write_list(&mut self, ctx: &egui::Context, import: Import) {
        let Import { list, version, .. } = import;
        let Some(source) = self.source() else {
            self.data.directory = Some(list.clone());
            save(&self.data);
            self.toast("Liste du collège enregistrée.");
            self.use_list(list);
            return;
        };
        self.start(ctx, "Enregistrement de la liste…", move || {
            Outcome::Written(roster::write(&source, &list, version.as_deref()).map(|()| list))
        });
    }
}

/// Une erreur commence par une majuscule et finit par un point.
fn sentence(text: &str) -> String {
    let mut chars = text.trim_end_matches('.').chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), chars.as_str())
}
