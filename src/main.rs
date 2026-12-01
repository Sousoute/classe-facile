use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const INK: Color32 = Color32::from_rgb(30, 41, 59);
const MUTED: Color32 = Color32::from_rgb(100, 116, 139);
const BLUE: Color32 = Color32::from_rgb(59, 108, 245);
const PALE_BLUE: Color32 = Color32::from_rgb(235, 241, 255);
const GREEN: Color32 = Color32::from_rgb(24, 154, 112);
const BACKGROUND: Color32 = Color32::from_rgb(246, 248, 252);

#[derive(Serialize, Deserialize, Default)]
struct Data {
    classes: Vec<Classroom>,
    active_class: usize,
}
#[derive(Serialize, Deserialize, Default)]
struct Classroom {
    name: String,
    students: Vec<Student>,
    grades: Vec<Grade>,
    seats: Vec<Option<usize>>,
}
#[derive(Serialize, Deserialize, Default)]
struct Student {
    first: String,
    last: String,
    #[serde(default)]
    photo: Option<String>,
}
#[derive(Serialize, Deserialize, Default)]
struct Grade {
    title: String,
    date: String,
    max: f32,
    scores: Vec<Option<f32>>,
}
impl Classroom {
    fn new(name: String) -> Self { Self { name, students: vec![], grades: vec![], seats: vec![None; 24] } }
}
fn data_path() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".classe-facile.json") }
fn load() -> Data { fs::read_to_string(data_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save(data: &Data) { if let Ok(json) = serde_json::to_string_pretty(data) { let path=data_path(); let temp=path.with_extension("json.tmp"); if fs::write(&temp,json).is_ok(){let _=fs::rename(temp,path);} } }
fn copy_student_photo(source: &str) -> Option<String> {
    let source=PathBuf::from(source);
    let ext=source.extension().and_then(|e|e.to_str()).unwrap_or("img");
    let folder=std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/share/classe-facile/photos");
    fs::create_dir_all(&folder).ok()?;
    let name=format!("photo-{}.{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos(),ext);
    let destination=folder.join(name);
    fs::copy(source,destination.clone()).ok()?;
    Some(destination.to_string_lossy().into_owned())
}

#[derive(PartialEq, Clone, Copy)]
enum Page { Accueil, Eleves, Notes, Plan }
#[derive(Default)]
struct StudentDraft { first: String, last: String, photo: Option<String> }
struct ClasseFacileApp {
    data: Data,
    page: Page,
    student_search: String,
    selected_student: Option<usize>,
    draft: StudentDraft,
    new_grade: bool,
    grade_title: String,
    grade_date: String,
    grade_max: String,
    grade_scores: Vec<String>,
    grade_message: String,
    new_class_name: String,
    new_class_dialog: bool,
    notice: Option<String>,
    textures: Vec<(String, egui::TextureHandle)>,
}
impl Default for ClasseFacileApp {
    fn default() -> Self { Self { data: load(), page: Page::Accueil, student_search: String::new(), selected_student: None, draft: StudentDraft::default(), new_grade: false, grade_title: String::new(), grade_date: String::new(), grade_max: "20".into(), grade_scores: vec![], grade_message: String::new(), new_class_name: String::new(), new_class_dialog: false, notice: None, textures: vec![] } }
}
impl ClasseFacileApp {
    fn current(&self) -> Option<&Classroom> { self.data.classes.get(self.data.active_class) }
    fn current_mut(&mut self) -> Option<&mut Classroom> { self.data.classes.get_mut(self.data.active_class) }
    fn toast(&mut self, message: impl Into<String>) { self.notice=Some(message.into()); }
    fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.label(RichText::new(title).size(27.0).strong().color(INK));
        ui.add_space(3.0);
        ui.label(RichText::new(sub).size(14.0).color(MUTED));
    }
    fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)->R) -> R {
        egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32,Color32::from_rgb(231,235,243))).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(18)).show(ui,add).inner
    }
    fn primary(ui: &mut egui::Ui, text: &str) -> bool {
        ui.add_sized([ui.available_width().min(260.0),43.0],egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(BLUE).corner_radius(11)).clicked()
    }
    fn photo_bytes(&mut self, path: &str) -> Option<Vec<u8>> {
        if self.textures.iter().any(|(p,_)|p==path) { return None; }
        fs::read(path).ok()
    }
    fn show_photo(&mut self, ui: &mut egui::Ui, path: Option<&str>, size: f32) {
        let Some(path)=path else { ui.allocate_ui_with_layout(Vec2::splat(size),egui::Layout::top_down(egui::Align::Center),|ui|{ui.painter().circle_filled(ui.min_rect().center(),size/2.0,PALE_BLUE);ui.painter().text(ui.min_rect().center(),egui::Align2::CENTER_CENTER,"👤",FontId::proportional(size*0.44),BLUE);}); return; };
        if let Some((_,texture))=self.textures.iter().find(|(p,_)|p==path){ui.add(egui::Image::new(texture).fit_to_exact_size(Vec2::splat(size)).corner_radius(CornerRadius::same(12)));return;}
        if let Some(bytes)=self.photo_bytes(path){
            if let Ok(image)=image::load_from_memory(&bytes){let image=image.thumbnail(500,500).to_rgba8();let size_px=[image.width() as usize,image.height() as usize];let color=egui::ColorImage::from_rgba_unmultiplied(size_px,image.as_raw());let texture=ui.ctx().load_texture(path.to_owned(),color,Default::default());ui.add(egui::Image::new(&texture).fit_to_exact_size(Vec2::splat(size)).corner_radius(CornerRadius::same(12)));self.textures.push((path.to_owned(),texture));return;}
        }
        ui.add_sized([size,size],egui::Label::new(RichText::new("📷").size(size*0.45)));
    }
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(24,14)).stroke(Stroke::new(1.0_f32,Color32::from_rgb(231,235,243)))).show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.label(RichText::new("✦  Classe Facile").size(21.0).strong().color(BLUE));
                ui.add_space(28.0);
                if self.current().is_some(){ui.label(RichText::new("CLASSE").size(10.0).strong().color(MUTED));}
                if !self.data.classes.is_empty(){let mut active=self.data.active_class;egui::ComboBox::from_id_salt("select_class").selected_text(self.data.classes.get(active).map(|c|c.name.as_str()).unwrap_or("Choisir une classe")).show_ui(ui,|ui|{for (i,c) in self.data.classes.iter().enumerate(){ui.selectable_value(&mut active,i,&c.name);}});if active!=self.data.active_class{self.data.active_class=active;self.selected_student=None;self.page=Page::Accueil;save(&self.data);}}
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new("●  Données enregistrées sur cet ordinateur").size(12.0).color(GREEN));});
            });
        });
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar").resizable(false).exact_width(218.0).frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(14,20)).stroke(Stroke::new(1.0_f32,Color32::from_rgb(231,235,243)))).show(ctx,|ui|{
            ui.label(RichText::new("ESPACE ENSEIGNANT").size(10.0).strong().color(MUTED));ui.add_space(14.0);
            for (page,icon,label) in [(Page::Accueil,"⌂","Vue d’ensemble"),(Page::Eleves,"♙","Élèves"),(Page::Notes,"▤","Carnet de notes"),(Page::Plan,"▦","Plan de classe")] {
                let selected=self.page==page;let button=egui::Button::new(RichText::new(format!("{icon}     {label}")).size(14.0).color(if selected{BLUE}else{INK})).fill(if selected{PALE_BLUE}else{Color32::TRANSPARENT}).corner_radius(10).stroke(Stroke::NONE);
                if ui.add_sized([ui.available_width(),42.0],button).clicked(){self.page=page;}
                ui.add_space(4.0);
            }
            ui.add_space(16.0);ui.separator();ui.add_space(12.0);
            if Self::primary(ui,"＋  Nouvelle classe"){self.new_class_name.clear();self.new_class_dialog=true;}
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min),|ui|{ui.label(RichText::new("Version 0.2 • conçue pour les enseignants").size(10.0).color(MUTED));});
        });
    }
    fn home(&mut self,ui:&mut egui::Ui){
        let Some(class)=self.current() else {
            Self::heading(ui,"Bienvenue dans Classe Facile 👋","Votre espace de classe, simple et privé.");ui.add_space(24.0);
            Self::card(ui,|ui|{ui.vertical_centered(|ui|{ui.label(RichText::new("Commençons par créer votre classe").size(20.0).strong().color(INK));ui.add_space(8.0);ui.label(RichText::new("Ajoutez vos élèves, gérez les notes et dessinez votre plan de classe.").color(MUTED));ui.add_space(18.0);ui.horizontal(|ui|{ui.label("Nom de la classe");ui.add(egui::TextEdit::singleline(&mut self.new_class_name).hint_text("Ex. 6e A").desired_width(220.0));if ui.add(egui::Button::new(RichText::new("Créer ma classe  →").strong().color(Color32::WHITE)).fill(BLUE).corner_radius(10)).clicked(){let name=self.new_class_name.trim().to_owned();if !name.is_empty(){self.data.classes.push(Classroom::new(name));self.data.active_class=self.data.classes.len()-1;save(&self.data);self.toast("Votre classe est prête !");}}});});});return;
        };
        let (name,students,grades)=(class.name.clone(),class.students.len(),class.grades.len());
        Self::heading(ui,&format!("Bonjour, voici votre classe {name} 👋"),"Tout ce dont vous avez besoin pour préparer et suivre votre classe.");ui.add_space(22.0);
        ui.columns(3,|cols|{for (i,(title,value,icon,color,desc)) in [("Élèves",students.to_string(),"♙",BLUE,"dans la classe"),("Évaluations",grades.to_string(),"▤",GREEN,"dans le carnet"),("Places","24".to_owned(),"▦",Color32::from_rgb(237,151,62),"sur le plan de classe")].iter().enumerate(){Self::card(&mut cols[i],|ui|{ui.horizontal(|ui|{ui.label(RichText::new(*icon).size(23.0).color(*color));ui.label(RichText::new(*title).size(14.0).color(MUTED));});ui.add_space(8.0);ui.label(RichText::new(value).size(32.0).strong().color(INK));ui.label(RichText::new(*desc).size(12.0).color(MUTED));});}});
        ui.add_space(20.0);Self::card(ui,|ui|{ui.label(RichText::new("Accès rapide").size(17.0).strong().color(INK));ui.add_space(12.0);ui.horizontal_wrapped(|ui|{for (page,text) in [(Page::Eleves,"＋  Ajouter ou consulter les élèves"),(Page::Notes,"▤  Saisir une évaluation"),(Page::Plan,"▦  Organiser le plan de classe")] {if ui.add(egui::Button::new(text).fill(PALE_BLUE).corner_radius(10).min_size(Vec2::new(210.0,46.0))).clicked(){self.page=page;}}});});
        ui.add_space(18.0);Self::card(ui,|ui|{ui.label(RichText::new("Vos données restent chez vous").strong().color(INK));ui.label(RichText::new("Le carnet est enregistré sur cet ordinateur. Pensez à conserver une copie de sauvegarde.").size(13.0).color(MUTED));});
    }
    fn students_page(&mut self,ui:&mut egui::Ui){
        let (class_name,count)=self.current().map(|c|(c.name.clone(),c.students.len())).unwrap_or_default();Self::heading(ui,"Mes élèves",&format!("{count} élève(s) • {class_name}"));ui.add_space(18.0);
        ui.horizontal(|ui|{ui.add_sized([ui.available_width().min(320.0),38.0],egui::TextEdit::singleline(&mut self.student_search).hint_text("⌕  Rechercher un élève…"));if ui.add(egui::Button::new(RichText::new("＋  Ajouter un élève").strong().color(Color32::WHITE)).fill(BLUE).corner_radius(10).min_size(Vec2::new(150.0,38.0))).clicked(){self.draft=StudentDraft::default();self.selected_student=Some(usize::MAX);}});
        ui.add_space(12.0);
        if self.selected_student==Some(usize::MAX){Self::card(ui,|ui|{ui.label(RichText::new("Nouvelle fiche élève").size(18.0).strong().color(INK));ui.add_space(12.0);ui.horizontal(|ui|{ui.vertical(|ui|{ui.label("Prénom");ui.add(egui::TextEdit::singleline(&mut self.draft.first).hint_text("Prénom"));});ui.vertical(|ui|{ui.label("Nom");ui.add(egui::TextEdit::singleline(&mut self.draft.last).hint_text("Nom de famille"));});});ui.add_space(12.0);ui.horizontal(|ui|{let draft_photo=self.draft.photo.clone();self.show_photo(ui,draft_photo.as_deref(),80.0);ui.vertical(|ui|{ui.label(RichText::new("Photo de l’élève").strong().color(INK));ui.label(RichText::new("Les images sont stockées sur cet ordinateur.").size(12.0).color(MUTED));if ui.button("📷  Choisir une photo…").clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("Images",&["png","jpg","jpeg","webp","bmp","gif"]).pick_file(){let original=path.to_string_lossy().into_owned();self.draft.photo=copy_student_photo(&original).or(Some(original));self.textures.clear();}}});});ui.add_space(14.0);ui.horizontal(|ui|{if ui.add(egui::Button::new(RichText::new("Enregistrer l’élève").strong().color(Color32::WHITE)).fill(BLUE).corner_radius(10)).clicked(){let first=self.draft.first.trim().to_owned();let last=self.draft.last.trim().to_owned();if !first.is_empty()&&!last.is_empty(){let photo=self.draft.photo.clone();if let Some(c)=self.current_mut(){c.students.push(Student{first,last,photo});c.seats.resize(c.students.len().max(24),None);}save(&self.data);self.selected_student=None;self.toast("Fiche élève enregistrée.");}else{self.grade_message="Saisissez le prénom et le nom pour continuer.".into();}}if ui.button("Annuler").clicked(){self.selected_student=None;}});if !self.grade_message.is_empty(){ui.colored_label(Color32::from_rgb(190,67,67),&self.grade_message);}});ui.add_space(12.0);}
        let q=self.student_search.to_lowercase();let students=self.current().map(|c|c.students.iter().enumerate().filter(|(_,s)|format!("{} {}",s.first,s.last).to_lowercase().contains(&q)).map(|(i,s)|(i,s.first.clone(),s.last.clone(),s.photo.clone())).collect::<Vec<_>>()).unwrap_or_default();
        if students.is_empty()&&self.selected_student!=Some(usize::MAX){Self::card(ui,|ui|{ui.vertical_centered(|ui|{ui.label(RichText::new(if q.is_empty(){"Pas encore d’élèves"}else{"Aucun résultat"}).size(18.0).strong().color(INK));ui.add_space(5.0);ui.label(RichText::new("Ajoutez votre premier élève pour commencer.").color(MUTED));});});}
        egui::ScrollArea::vertical().show(ui,|ui|{for (id,first,last,photo) in students{Self::card(ui,|ui|{ui.horizontal(|ui|{self.show_photo(ui,photo.as_deref(),58.0);ui.add_space(10.0);ui.vertical(|ui|{ui.label(RichText::new(format!("{first} {last}")).size(16.0).strong().color(INK));ui.label(RichText::new("Élève").size(12.0).color(MUTED));});ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.button("✕  Supprimer").on_hover_text("Supprimer la fiche élève").clicked(){if let Some(c)=self.current_mut(){c.students.remove(id);for grade in &mut c.grades{if id<grade.scores.len(){grade.scores.remove(id);}}for seat in &mut c.seats{if let Some(s)=seat{if *s==id{*seat=None}else if *s>id{*s-=1;}}}}save(&self.data);self.toast("Fiche élève supprimée.");}});});});ui.add_space(8.0);}});
    }
    fn grades_page(&mut self,ui:&mut egui::Ui){
        let (class_name,grades,students)=self.current().map(|c|(c.name.clone(),c.grades.iter().map(|g|(g.title.clone(),g.date.clone(),g.max,g.scores.clone())).collect::<Vec<_>>(),c.students.iter().map(|s|(s.first.clone(),s.last.clone())).collect::<Vec<_>>())).unwrap_or_default();Self::heading(ui,"Carnet de notes",&format!("Évaluations et résultats • {class_name}"));ui.add_space(14.0);
        if Self::primary(ui,"＋  Nouvelle évaluation"){self.new_grade=!self.new_grade;self.grade_title.clear();self.grade_date.clear();self.grade_max="20".into();self.grade_scores=vec![String::new();students.len()];}
        if self.new_grade{ui.add_space(10.0);Self::card(ui,|ui|{ui.label(RichText::new("Créer une évaluation").size(17.0).strong().color(INK));ui.add_space(10.0);ui.horizontal(|ui|{ui.vertical(|ui|{ui.label("Nom de l’évaluation");ui.add(egui::TextEdit::singleline(&mut self.grade_title).hint_text("Ex. Contrôle chapitre 1"));});ui.vertical(|ui|{ui.label("Date");ui.add(egui::TextEdit::singleline(&mut self.grade_date).hint_text("JJ/MM/AAAA"));});ui.vertical(|ui|{ui.label("Note maximale");ui.add(egui::TextEdit::singleline(&mut self.grade_max).desired_width(85.0));});});ui.add_space(8.0);egui::ScrollArea::vertical().max_height(200.0).show(ui,|ui|{for (i,(first,last)) in students.iter().enumerate(){if i<self.grade_scores.len(){ui.horizontal(|ui|{ui.label(format!("{first} {last}"));ui.add(egui::TextEdit::singleline(&mut self.grade_scores[i]).hint_text("Note ou vide").desired_width(120.0));});}}});ui.add_space(10.0);if ui.add(egui::Button::new(RichText::new("Enregistrer les notes").strong().color(Color32::WHITE)).fill(BLUE).corner_radius(10)).clicked(){let title=self.grade_title.trim().to_owned();let max=self.grade_max.replace(',',".").parse::<f32>().unwrap_or(20.0);if title.is_empty()||max<=0.0{self.grade_message="Indiquez un titre et une note maximale valide.".into();}else{let scores=self.grade_scores.iter().map(|s|if s.trim().is_empty(){None}else{s.replace(',',".").parse::<f32>().ok()}).collect();let date=self.grade_date.trim().to_owned();if let Some(c)=self.current_mut(){c.grades.push(Grade{title,date,max,scores});}save(&self.data);self.new_grade=false;self.grade_message.clear();self.toast("Évaluation enregistrée.");}}if !self.grade_message.is_empty(){ui.colored_label(Color32::from_rgb(190,67,67),&self.grade_message);}});}
        ui.add_space(14.0);if grades.is_empty(){Self::card(ui,|ui|{ui.label(RichText::new("Aucune évaluation pour le moment.").color(MUTED));});}
        egui::ScrollArea::vertical().show(ui,|ui|{for (title,date,max,scores) in grades.iter().rev(){Self::card(ui,|ui|{ui.horizontal(|ui|{ui.vertical(|ui|{ui.label(RichText::new(title).size(17.0).strong().color(INK));ui.label(RichText::new(format!("{}  •  Sur {max}",if date.is_empty(){"Sans date"}else{date})).size(12.0).color(MUTED));});ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{let graded=scores.iter().filter(|s|s.is_some()).count();ui.label(RichText::new(format!("{graded}/{} notés",students.len())).color(BLUE));});});ui.add_space(8.0);egui::Grid::new(format!("grade_{title}_{date}")).striped(true).show(ui,|ui|{for (i,(first,last)) in students.iter().enumerate(){ui.label(format!("{first} {last}"));let score=scores.get(i).copied().flatten().map(|n|format!("{n} / {max}")).unwrap_or_else(||"—".into());ui.label(RichText::new(score).strong().color(INK));ui.end_row();}});});ui.add_space(8.0);}});
    }
    fn seating_page(&mut self,ui:&mut egui::Ui){
        let (name,seats,students)=self.current().map(|c|(c.name.clone(),c.seats.clone(),c.students.iter().map(|s|format!("{} {}",s.first,s.last)).collect::<Vec<_>>())).unwrap_or_default();Self::heading(ui,"Plan de classe",&format!("Cliquez sur une place pour y installer un élève • {name}"));ui.add_space(14.0);ui.columns(2,|cols|{
            Self::card(&mut cols[0],|ui|{ui.vertical_centered(|ui|{ui.label(RichText::new("TABLEAU").size(12.0).strong().color(MUTED));ui.add_space(16.0);ui.add_sized([ui.available_width().min(480.0),8.0],egui::Label::new(RichText::new(" ").background_color(Color32::from_rgb(205,216,236))));ui.add_space(18.0);for row in 0..4{ui.horizontal(|ui|{for col in 0..6{let pos=row*6+col;let occupant=seats.get(pos).and_then(|s|*s).and_then(|s|students.get(s)).cloned();let label=occupant.clone().unwrap_or_else(||"＋\nLibre".into());let fill=if occupant.is_some(){PALE_BLUE}else{Color32::from_rgb(248,250,253)};let color=if occupant.is_some(){BLUE}else{MUTED};if ui.add_sized([ui.available_width()/6.0-4.0,63.0],egui::Button::new(RichText::new(label).size(11.0).color(color)).fill(fill).stroke(Stroke::new(1.0_f32,if occupant.is_some(){Color32::from_rgb(204,218,255)}else{Color32::from_rgb(231,235,243)})).corner_radius(10)).clicked(){self.notice=Some(format!("seat:{pos}"));}}});ui.add_space(7.0);}ui.add_space(8.0);ui.label(RichText::new("24 places • Vue depuis le fond de la salle").size(11.0).color(MUTED));});});
            Self::card(&mut cols[1],|ui|{ui.label(RichText::new("Placer un élève").size(17.0).strong().color(INK));ui.add_space(8.0);ui.label(RichText::new("Choisissez d’abord un élève, puis cliquez sur une place.").size(12.0).color(MUTED));ui.add_space(12.0);if students.is_empty(){ui.label("Ajoutez des élèves pour les placer ici.");}else{egui::ScrollArea::vertical().max_height(420.0).show(ui,|ui|{for (i,s) in students.iter().enumerate(){let placed=seats.iter().position(|p|*p==Some(i)).map(|p|p+1);let text=if let Some(n)=placed{format!("✓  {s}  ·  place {n}")}else{format!("＋  {s}")};if ui.add_sized([ui.available_width(),38.0],egui::Button::new(RichText::new(text).color(if placed.is_some(){GREEN}else{INK})).fill(if placed.is_some(){Color32::from_rgb(235,250,245)}else{Color32::WHITE}).corner_radius(9)).clicked(){self.selected_student=Some(i);self.notice=Some(format!("student:{i}"));}}});if let Some(i)=self.selected_student.filter(|i|*i<students.len()){ui.add_space(10.0);ui.label(RichText::new(format!("Sélectionné : {}",students[i])).strong().color(BLUE));ui.label(RichText::new("Cliquez sur la place souhaitée pour l’installer.").size(12.0).color(MUTED));}}});
        });
        if let Some(msg)=self.notice.clone(){if let Some(v)=msg.strip_prefix("seat:"){if let Ok(seat)=v.parse::<usize>(){if let Some(student)=self.selected_student.filter(|i|*i<students.len()){if let Some(c)=self.current_mut(){c.seats.resize(24,None);for p in &mut c.seats{if *p==Some(student){*p=None;}}c.seats[seat]=Some(student);}save(&self.data);self.selected_student=None;self.notice=None;}}}}
    }
}
impl eframe::App for ClasseFacileApp {
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        let mut style=(*ctx.style()).clone();style.visuals=egui::Visuals::light();style.visuals.panel_fill=BACKGROUND;style.visuals.window_fill=Color32::WHITE;style.spacing.item_spacing=Vec2::new(10.0,8.0);style.text_styles.insert(egui::TextStyle::Body,FontId::proportional(14.0));ctx.set_style(style);
        self.top_bar(ctx);self.sidebar(ctx);
        if self.new_class_dialog{egui::Window::new("Créer une classe").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER,[0.0,0.0]).show(ctx,|ui|{ui.label("Nom de la classe");ui.add(egui::TextEdit::singleline(&mut self.new_class_name).hint_text("Ex. 6e A").desired_width(300.0));ui.add_space(8.0);ui.horizontal(|ui|{if ui.add(egui::Button::new(RichText::new("Créer la classe").strong().color(Color32::WHITE)).fill(BLUE).corner_radius(10)).clicked(){let name=self.new_class_name.trim().to_owned();if !name.is_empty(){self.data.classes.push(Classroom::new(name));self.data.active_class=self.data.classes.len()-1;self.page=Page::Accueil;save(&self.data);self.toast("Votre classe est prête !");self.new_class_dialog=false;}}if ui.button("Annuler").clicked(){self.new_class_dialog=false;}});});}
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BACKGROUND).inner_margin(egui::Margin::same(28))).show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{match self.page{Page::Accueil=>self.home(ui),Page::Eleves=>self.students_page(ui),Page::Notes=>self.grades_page(ui),Page::Plan=>self.seating_page(ui)}});});
        if let Some(message)=self.notice.clone(){if !message.starts_with("seat:")&&!message.starts_with("student:"){egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::RIGHT_BOTTOM,[-24.0,-20.0]).show(ctx,|ui|{egui::Frame::new().fill(Color32::from_rgb(28,47,75)).corner_radius(12).inner_margin(egui::Margin::symmetric(16,12)).show(ui,|ui|{ui.label(RichText::new(message).color(Color32::WHITE));});});}}
    }
}
fn main() -> eframe::Result<()> {
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1180.0,760.0]).with_min_inner_size([850.0,600.0]).with_title("Classe Facile"),..Default::default()};
    eframe::run_native("Classe Facile",options,Box::new(|_|Ok(Box::new(ClasseFacileApp::default()))))
}
