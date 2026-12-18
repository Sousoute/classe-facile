//! Plan de classe : géométrie de la salle, dispositions toutes faites et
//! opérations sur les bureaux (placer, échanger, retirer un élève).
//!
//! Les positions sont normalisées : `x` est une fraction de la largeur de la salle,
//! `y` une fraction de sa hauteur, coin haut-gauche du bureau. La salle garde
//! toujours les mêmes proportions ([`ASPECT`]) : le plan est identique quelle que
//! soit la taille de la fenêtre.
use crate::model::{DeskPosition, SeatingPlan};

/// Hauteur de la salle / largeur.
pub(crate) const ASPECT: f32 = 0.6;
/// Bande du tableau, en haut de la salle (fraction de la hauteur).
pub(crate) const FRONT: f32 = 0.09;
/// Taille d'un bureau à l'échelle 1, en fraction de la largeur de la salle.
const DESK_W: f32 = 0.105;
const DESK_H_IN_WIDTH: f32 = 0.066;
/// Limites de la zone où l'on peut poser un bureau.
const TOP: f32 = FRONT + 0.03;
const BOTTOM: f32 = 0.975;
const SIDE: f32 = 0.025;

pub(crate) fn scale(plan: &SeatingPlan) -> f32 {
    plan.desk_scale.unwrap_or(1.0).clamp(0.6, 1.4)
}

/// Taille d'un bureau (largeur, hauteur) en coordonnées normalisées.
pub(crate) fn desk_size(scale: f32) -> (f32, f32) {
    (DESK_W * scale, DESK_H_IN_WIDTH * scale / ASPECT)
}

/// Ramène un bureau dans la salle (sous le tableau).
pub(crate) fn clamp(x: f32, y: f32, scale: f32) -> (f32, f32) {
    let (w, h) = desk_size(scale);
    (
        x.clamp(0.0, (1.0 - w).max(0.0)),
        y.clamp(FRONT, (1.0 - h).max(FRONT)),
    )
}

pub(crate) fn inside(desk: &DeskPosition, scale: f32) -> bool {
    let (w, h) = desk_size(scale);
    desk.x >= -0.001 && desk.y >= FRONT - 0.001 && desk.x + w <= 1.001 && desk.y + h <= 1.001
}

/// Aimante un bureau déplacé aux bureaux voisins : même ligne, même colonne, ou
/// accolé (côte à côte, l'un derrière l'autre). Rend les rangées bien droites.
pub(crate) fn snap(x: f32, y: f32, others: &[(f32, f32)], scale: f32) -> (f32, f32) {
    let (w, h) = desk_size(scale);
    let reach = 0.012;
    let best = |value: f32, targets: &mut dyn Iterator<Item = f32>| {
        targets
            .map(|t| (t, (t - value).abs()))
            .filter(|(_, d)| *d < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(value, |(t, _)| t)
    };
    let sx = best(
        x,
        &mut others.iter().flat_map(|(ox, _)| [*ox, ox + w, ox - w]),
    );
    let sy = best(
        y,
        &mut others.iter().flat_map(|(_, oy)| [*oy, oy + h, oy - h]),
    );
    clamp(sx, sy, scale)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arrangement {
    /// Rangées de tables doubles face au tableau, avec deux allées.
    Rows,
    /// Salle réelle : `columns` colonnes de tables doubles, `ranks` rangs de
    /// l'avant au fond (ex. 3 colonnes × 5 rangs = 30 places).
    Columns { columns: u8, ranks: u8 },
    /// Îlots de quatre, pour le travail de groupe.
    Islands,
    /// En U (plusieurs U emboîtés si la classe est nombreuse), pour le débat.
    U,
}

impl Arrangement {
    /// Dispositions proposées pour toute la classe (un bureau par élève).
    pub(crate) const FOR_CLASS: [Arrangement; 2] = [Arrangement::Islands, Arrangement::U];

    /// Nombre de places imposé par la disposition (sinon : un bureau par élève).
    pub(crate) fn capacity(self) -> Option<usize> {
        match self {
            Arrangement::Columns { columns, ranks } => Some(columns as usize * 2 * ranks as usize),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Arrangement::Rows => "Rangées (tables doubles)",
            Arrangement::Columns { .. } => "Colonnes de tables doubles",
            Arrangement::Islands => "Îlots de 4",
            Arrangement::U => "En U",
        }
    }

    /// Positions de `n` bureaux, de l'avant vers le fond de la salle.
    pub(crate) fn positions(self, n: usize, scale: f32) -> Vec<(f32, f32)> {
        let positions = match self {
            Arrangement::Rows => rows(n, scale),
            Arrangement::Columns { columns, ranks } => {
                let mut out = grid(columns.max(1) as usize, ranks.max(1) as usize, scale);
                out.truncate(n);
                out
            }
            Arrangement::Islands => islands(n, scale),
            Arrangement::U => u_shape(n, scale).unwrap_or_else(|| rows(n, scale)),
        };
        positions
            .into_iter()
            .map(|(x, y)| clamp(x, y, scale))
            .collect()
    }
}

/// Espace vertical régulier pour `count` lignes d'objets de hauteur `item`.
fn spread(count: usize, item: f32, max_gap: f32) -> Vec<f32> {
    if count == 0 {
        return vec![];
    }
    let room = BOTTOM - TOP;
    let gap = if count > 1 {
        ((room - count as f32 * item) / (count - 1) as f32).clamp(0.0, max_gap)
    } else {
        0.0
    };
    let used = count as f32 * item + (count - 1) as f32 * gap;
    let start = TOP + ((room - used) / 2.0).max(0.0) * 0.4;
    (0..count)
        .map(|i| start + i as f32 * (item + gap))
        .collect()
}

fn rows(n: usize, scale: f32) -> Vec<(f32, f32)> {
    let pairs = if n <= 8 { 2 } else { 3 };
    let mut out = grid(pairs, n.div_ceil(pairs * 2).max(1), scale);
    out.truncate(n);
    out
}

/// `pairs` colonnes de tables doubles séparées par des allées, `ranks` rangs.
/// Ordre : rang par rang depuis le tableau, de gauche à droite.
fn grid(pairs: usize, ranks: usize, scale: f32) -> Vec<(f32, f32)> {
    let (w, h) = desk_size(scale);
    let pair_w = 2.0 * w + 0.004;
    let aisle = if pairs > 1 {
        ((1.0 - 2.0 * SIDE - pairs as f32 * pair_w) / (pairs - 1) as f32).clamp(0.0, 0.12)
    } else {
        0.0
    };
    let total = pairs as f32 * pair_w + (pairs - 1) as f32 * aisle;
    let left = (1.0 - total) / 2.0;
    let lines = spread(ranks, h, h * 1.1);
    let per_rank = pairs * 2;
    (0..per_rank * ranks)
        .map(|i| {
            let (line, seat) = (i / per_rank, i % per_rank);
            let (pair, side) = (seat / 2, seat % 2);
            let x = left + pair as f32 * (pair_w + aisle) + side as f32 * (w + 0.004);
            (x, lines[line])
        })
        .collect()
}

/// La grille tient-elle dans la salle sans chevauchement ?
pub(crate) fn grid_fits(columns: u8, ranks: u8, scale: f32) -> bool {
    let (w, h) = desk_size(scale);
    let (c, r) = (columns.max(1) as f32, ranks.max(1) as f32);
    c * (2.0 * w + 0.004) <= 1.0 - 2.0 * SIDE && r * h <= BOTTOM - TOP
}

fn islands(n: usize, scale: f32) -> Vec<(f32, f32)> {
    let (w, h) = desk_size(scale);
    let groups = n.div_ceil(4).max(1);
    let per_line = groups.min(4);
    let (iw, ih) = (2.0 * w + 0.004, 2.0 * h + 0.006);
    let gap_x = ((1.0 - per_line as f32 * iw) / (per_line + 1) as f32).max(0.0);
    let lines = spread(groups.div_ceil(per_line), ih, ih * 0.6);
    (0..n)
        .map(|i| {
            let (group, seat) = (i / 4, i % 4);
            let (line, col) = (group / per_line, group % per_line);
            let x = gap_x + col as f32 * (iw + gap_x) + (seat % 2) as f32 * (w + 0.004);
            let y = lines[line] + (seat / 2) as f32 * (h + 0.006);
            (x, y)
        })
        .collect()
}

/// U face au tableau : côté gauche, fond, côté droit. S'il reste des élèves, un
/// deuxième U plus petit se place à l'intérieur, et ainsi de suite.
fn u_shape(n: usize, scale: f32) -> Option<Vec<(f32, f32)>> {
    let (w, h) = desk_size(scale);
    let gap = 0.006;
    let mut out = Vec::with_capacity(n);
    let mut margin = SIDE;
    let mut bottom = BOTTOM - h;
    while out.len() < n {
        let side_cap = ((bottom - TOP + gap) / (h + gap)).floor().max(0.0) as usize;
        let inner = 1.0 - 2.0 * margin;
        let bottom_cap = ((inner + gap) / (w + gap)).floor().max(0.0) as usize;
        let left_n = n - out.len();
        if side_cap == 0 && bottom_cap == 0 {
            return None;
        }
        let mut b = bottom_cap.min(left_n.div_ceil(3));
        let s = side_cap.min((left_n - b) / 2);
        let (mut sl, mut sr) = (s, s);
        let mut rest = left_n - b - 2 * s;
        let grow = (bottom_cap - b).min(rest);
        b += grow;
        rest -= grow;
        if rest > 0 && sl < side_cap {
            sl += 1;
            rest -= 1;
        }
        if rest > 0 && sr < side_cap {
            sr += 1;
        }
        if b + sl + sr == 0 {
            return None;
        }
        // Côté gauche, de l'avant vers le fond.
        for k in (0..sl).rev() {
            out.push((margin, bottom - (k + 1) as f32 * (h + gap)));
        }
        // Fond, de gauche à droite, centré entre les deux côtés.
        let row_w = b as f32 * (w + gap) - gap;
        let start = 0.5 - row_w / 2.0;
        for k in 0..b {
            out.push((start + k as f32 * (w + gap), bottom));
        }
        // Côté droit, du fond vers l'avant.
        for k in 0..sr {
            out.push((1.0 - margin - w, bottom - (k + 1) as f32 * (h + gap)));
        }
        margin += w + 0.06;
        bottom -= h + 0.09;
        if bottom < TOP {
            if out.len() < n {
                return None;
            }
            break;
        }
    }
    out.truncate(n);
    Some(out)
}

/// Ordre de lecture des bureaux : de l'avant vers le fond, de gauche à droite.
pub(crate) fn reading_order(plan: &SeatingPlan) -> Vec<usize> {
    let (_, h) = desk_size(scale(plan));
    let mut order: Vec<usize> = (0..plan.desk_positions.len()).collect();
    order.sort_by(|&a, &b| {
        let (da, db) = (&plan.desk_positions[a], &plan.desk_positions[b]);
        let (la, lb) = ((da.y / (h * 0.6)).round(), (db.y / (h * 0.6)).round());
        la.total_cmp(&lb).then(da.x.total_cmp(&db.x))
    });
    order
}

/// Dispose les bureaux. Il y aura autant de bureaux que d'élèves dans la classe
/// (au moins autant que de bureaux déjà occupés) ; chaque élève garde son bureau,
/// qui change seulement de place, dans le même ordre de lecture.
pub(crate) fn arrange(
    plan: &mut SeatingPlan,
    arrangement: Arrangement,
    students: usize,
    next_desk_id: &mut u64,
) {
    let occupied = plan
        .desk_positions
        .iter()
        .filter(|d| d.student_id != 0)
        .count();
    let n = arrangement
        .capacity()
        .unwrap_or(students)
        .max(occupied)
        .max(1);
    let order = reading_order(plan);
    let mut empties_to_drop = plan.desk_positions.len().saturating_sub(n);
    let mut kept: Vec<DeskPosition> = Vec::with_capacity(n);
    for index in order.into_iter().rev() {
        let desk = plan.desk_positions[index];
        if desk.student_id == 0 && empties_to_drop > 0 {
            empties_to_drop -= 1;
        } else {
            kept.push(desk);
        }
    }
    kept.reverse();
    while kept.len() < n {
        kept.push(DeskPosition {
            id: *next_desk_id,
            student_id: 0,
            x: 0.0,
            y: 0.0,
        });
        *next_desk_id += 1;
    }
    for (desk, (x, y)) in kept.iter_mut().zip(arrangement.positions(n, scale(plan))) {
        desk.x = x;
        desk.y = y;
    }
    plan.desk_positions = kept;
    plan.desk_positions_initialized = true;
}

/// Assoit un élève à un bureau. S'il était déjà assis ailleurs, les deux élèves
/// échangent leur place ; sinon l'ancien occupant redevient « à placer ».
pub(crate) fn seat(plan: &mut SeatingPlan, desk_id: u64, student_id: u64) {
    let Some(target) = plan.desk_positions.iter().position(|d| d.id == desk_id) else {
        return;
    };
    let previous = plan.desk_positions[target].student_id;
    if let Some(from) = plan
        .desk_positions
        .iter()
        .position(|d| d.student_id == student_id && d.id != desk_id)
    {
        plan.desk_positions[from].student_id = previous;
    }
    plan.desk_positions[target].student_id = student_id;
    plan.desk_positions_initialized = true;
}

pub(crate) fn unseat(plan: &mut SeatingPlan, student_id: u64) {
    for desk in &mut plan.desk_positions {
        if desk.student_id == student_id {
            desk.student_id = 0;
        }
    }
}

/// Place les élèves sans bureau sur les bureaux libres, dans l'ordre donné,
/// de l'avant vers le fond. Rend le nombre d'élèves qui n'ont pas trouvé de place.
pub(crate) fn fill(plan: &mut SeatingPlan, students_in_order: &[u64]) -> usize {
    let seated: Vec<u64> = plan.desk_positions.iter().map(|d| d.student_id).collect();
    let mut waiting = students_in_order
        .iter()
        .copied()
        .filter(|id| !seated.contains(id));
    for index in reading_order(plan) {
        if plan.desk_positions[index].student_id == 0 {
            match waiting.next() {
                Some(id) => plan.desk_positions[index].student_id = id,
                None => return 0,
            }
        }
    }
    waiting.count()
}

/// Pose un bureau (vide si `student_id` vaut 0) et rend son identifiant.
/// Un élève déjà assis ailleurs quitte son ancien bureau.
pub(crate) fn add_desk(
    plan: &mut SeatingPlan,
    x: f32,
    y: f32,
    student_id: u64,
    next_desk_id: &mut u64,
) -> u64 {
    if student_id != 0 {
        unseat(plan, student_id);
    }
    let id = *next_desk_id;
    *next_desk_id += 1;
    plan.desk_positions.push(DeskPosition {
        id,
        student_id,
        x,
        y,
    });
    plan.desk_positions_initialized = true;
    id
}

/// Retire un bureau ; l'élève qui y était assis redevient « à placer ».
pub(crate) fn remove_desk(plan: &mut SeatingPlan, desk_id: u64) {
    plan.desk_positions.retain(|d| d.id != desk_id);
}

/// Libère tous les bureaux.
pub(crate) fn clear_students(plan: &mut SeatingPlan) {
    for desk in &mut plan.desk_positions {
        desk.student_id = 0;
    }
}

/// Déplace un bureau (position déjà aimantée et ramenée dans la salle).
pub(crate) fn move_desk(plan: &mut SeatingPlan, desk_id: u64, x: f32, y: f32) {
    if let Some(desk) = plan.desk_positions.iter_mut().find(|d| d.id == desk_id) {
        (desk.x, desk.y) = (x, y);
        plan.desk_positions_initialized = true;
    }
}

/// Fait passer un bureau au-dessus des autres (dessiné en dernier).
pub(crate) fn bring_to_front(plan: &mut SeatingPlan, desk_id: u64) {
    if let Some(index) = plan.desk_positions.iter().position(|d| d.id == desk_id) {
        let desk = plan.desk_positions.remove(index);
        plan.desk_positions.push(desk);
    }
}

/// Change la taille des bureaux et ramène dans la salle ceux qui en sortiraient.
pub(crate) fn rescale(plan: &mut SeatingPlan, size: f32) {
    plan.desk_scale = Some(size);
    for desk in &mut plan.desk_positions {
        (desk.x, desk.y) = clamp(desk.x, desk.y, size);
    }
}

/// Copie d'un plan sous un autre nom, avec de nouveaux identifiants de bureaux,
/// avec ou sans les élèves.
pub(crate) fn copy_plan(
    plan: &SeatingPlan,
    name: &str,
    keep_students: bool,
    next_desk_id: &mut u64,
) -> SeatingPlan {
    let mut copy = plan.clone();
    copy.name = name.to_owned();
    // Sinon, au prochain démarrage, la migration y remettrait toute la classe
    // en rangées.
    copy.desk_positions_initialized = true;
    for desk in &mut copy.desk_positions {
        desk.id = *next_desk_id;
        *next_desk_id += 1;
        if !keep_students {
            desk.student_id = 0;
        }
    }
    copy
}

/// Bureau visé par un élève lâché au point `pointer` (coordonnées normalisées) :
/// celui qui est sous le pointeur (le plus haut s'ils se chevauchent), sinon le
/// plus proche à moins de `reach_px` pixels. `room_px` : taille de la salle à
/// l'écran, pour mesurer les distances en pixels.
pub(crate) fn drop_target(
    desks: &[DeskPosition],
    pointer: (f32, f32),
    scale: f32,
    room_px: (f32, f32),
    reach_px: f32,
) -> Option<u64> {
    let (w, h) = desk_size(scale);
    let distance = |d: &DeskPosition| {
        let dx = (d.x - pointer.0).max(pointer.0 - (d.x + w)).max(0.0) * room_px.0;
        let dy = (d.y - pointer.1).max(pointer.1 - (d.y + h)).max(0.0) * room_px.1;
        (dx * dx + dy * dy).sqrt()
    };
    desks
        .iter()
        .rev()
        .find(|d| distance(d) == 0.0)
        .or_else(|| {
            desks
                .iter()
                .map(|d| (d, distance(d)))
                .filter(|(_, dist)| *dist <= reach_px)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(d, _)| d)
        })
        .map(|d| d.id)
}

/// Ce que produit un élève lâché.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Drop {
    /// Il s'assoit à ce bureau (échange si un élève y était).
    Seat(u64),
    /// Il retourne dans la liste « À placer ».
    Unseat,
    /// Venu de la liste et lâché sur le sol : un bureau apparaît pour lui.
    NewDesk,
    /// Rien ne change : venu d'un bureau et lâché dans le vide, il y retourne.
    Stay,
}

pub(crate) fn resolve_drop(
    from_desk: Option<u64>,
    target: Option<u64>,
    over_list: bool,
    in_room: bool,
) -> Drop {
    match target {
        Some(desk) if from_desk == Some(desk) => Drop::Stay,
        Some(desk) => Drop::Seat(desk),
        None if over_list && from_desk.is_some() => Drop::Unseat,
        None if !over_list && in_room && from_desk.is_none() => Drop::NewDesk,
        None => Drop::Stay,
    }
}

/// Mélange de Fisher-Yates avec l'aléa du système.
pub(crate) fn shuffle(ids: &mut [u64]) {
    for i in (1..ids.len()).rev() {
        let r = getrandom::u64().unwrap_or(i as u64 * 7919);
        ids.swap(i, (r % (i as u64 + 1)) as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: (f32, f32), b: (f32, f32), scale: f32) -> bool {
        let (w, h) = desk_size(scale);
        a.0 < b.0 + w - 1e-4 && b.0 < a.0 + w - 1e-4 && a.1 < b.1 + h - 1e-4 && b.1 < a.1 + h - 1e-4
    }

    #[test]
    fn every_arrangement_fits_a_class_of_up_to_32_without_overlap() {
        for arrangement in [Arrangement::Rows, Arrangement::Islands, Arrangement::U] {
            for n in 1..=32 {
                let positions = arrangement.positions(n, 1.0);
                assert_eq!(positions.len(), n, "{arrangement:?} {n}");
                for (i, &a) in positions.iter().enumerate() {
                    let desk = DeskPosition {
                        id: 1,
                        student_id: 0,
                        x: a.0,
                        y: a.1,
                    };
                    assert!(
                        inside(&desk, 1.0),
                        "{arrangement:?} {n} : bureau {i} hors salle"
                    );
                    for &b in &positions[i + 1..] {
                        assert!(!overlap(a, b, 1.0), "{arrangement:?} {n} : chevauchement");
                    }
                }
            }
        }
    }

    #[test]
    fn three_columns_of_five_pairs_make_thirty_seats_without_overlap() {
        for columns in 1..=4u8 {
            for ranks in 1..=7u8 {
                assert!(grid_fits(columns, ranks, 1.0), "{columns}×{ranks}");
                let a = Arrangement::Columns { columns, ranks };
                let positions = a.positions(a.capacity().unwrap(), 1.0);
                assert_eq!(positions.len(), columns as usize * ranks as usize * 2);
                for (i, &p) in positions.iter().enumerate() {
                    for &q in &positions[i + 1..] {
                        assert!(!overlap(p, q, 1.0), "{columns}×{ranks}");
                    }
                }
            }
        }
        let mut plan = plan_with(&[(1, 10, 0.5, 0.5)]);
        let mut next = 2;
        let room = Arrangement::Columns {
            columns: 3,
            ranks: 5,
        };
        arrange(&mut plan, room, 28, &mut next);
        assert_eq!(
            plan.desk_positions.len(),
            30,
            "30 places même pour 28 élèves"
        );
        let xs: std::collections::BTreeSet<i32> = plan
            .desk_positions
            .iter()
            .map(|d| (d.x * 1000.0) as i32)
            .collect();
        assert_eq!(xs.len(), 6, "3 colonnes de 2 bureaux");
    }

    #[test]
    fn u_for_28_is_a_real_u_not_rows() {
        let u = u_shape(28, 1.0).expect("28 élèves tiennent en U");
        assert_eq!(u.len(), 28);
        // Le premier U longe le mur de gauche.
        assert!(u.iter().filter(|(x, _)| *x <= SIDE + 1e-4).count() >= 4);
    }

    fn plan_with(desks: &[(u64, u64, f32, f32)]) -> SeatingPlan {
        SeatingPlan {
            desk_positions: desks
                .iter()
                .map(|&(id, student_id, x, y)| DeskPosition {
                    id,
                    student_id,
                    x,
                    y,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn seating_swaps_or_evicts() {
        let mut plan = plan_with(&[(1, 10, 0.1, 0.2), (2, 11, 0.3, 0.2), (3, 0, 0.5, 0.2)]);
        seat(&mut plan, 2, 10); // échange 10 et 11
        assert_eq!(plan.desk_positions[0].student_id, 11);
        assert_eq!(plan.desk_positions[1].student_id, 10);
        seat(&mut plan, 1, 12); // 12 arrive de la liste : 11 redevient à placer
        assert_eq!(plan.desk_positions[0].student_id, 12);
        assert!(plan.desk_positions.iter().all(|d| d.student_id != 11));
        unseat(&mut plan, 10);
        assert_eq!(plan.desk_positions[1].student_id, 0);
    }

    #[test]
    fn arranging_keeps_each_student_with_a_desk() {
        let mut plan = plan_with(&[(1, 10, 0.5, 0.5), (2, 0, 0.1, 0.2), (3, 11, 0.9, 1.4)]);
        let mut next = 4;
        arrange(&mut plan, Arrangement::Rows, 28, &mut next);
        assert_eq!(plan.desk_positions.len(), 28);
        assert!(plan.desk_positions.iter().any(|d| d.student_id == 10));
        assert!(plan.desk_positions.iter().any(|d| d.student_id == 11));
        assert!(plan.desk_positions.iter().all(|d| inside(d, 1.0)));
        arrange(&mut plan, Arrangement::Islands, 2, &mut next);
        assert_eq!(
            plan.desk_positions.len(),
            2,
            "les bureaux vides en trop partent"
        );
    }

    #[test]
    fn fill_places_waiting_students_front_to_back() {
        let mut plan = plan_with(&[(1, 0, 0.1, 0.8), (2, 0, 0.1, 0.2), (3, 10, 0.4, 0.2)]);
        assert_eq!(fill(&mut plan, &[10, 11, 12, 13]), 1);
        assert_eq!(plan.desk_positions[1].student_id, 11, "devant d'abord");
        assert_eq!(plan.desk_positions[0].student_id, 12);
    }

    #[test]
    fn snapping_aligns_with_neighbours() {
        let (w, _) = desk_size(1.0);
        let (x, y) = snap(0.3 + w + 0.005, 0.405, &[(0.3, 0.4)], 1.0);
        assert!((x - (0.3 + w)).abs() < 1e-6 && (y - 0.4).abs() < 1e-6);
    }

    #[test]
    fn ajouter_retirer_vider_deplacer() {
        let mut plan = plan_with(&[(1, 10, 0.1, 0.2), (2, 11, 0.3, 0.2)]);
        let mut next = 3;
        // Un élève assis qui reçoit un nouveau bureau quitte l'ancien.
        let id = add_desk(&mut plan, 0.6, 0.5, 10, &mut next);
        assert_eq!((id, next), (3, 4));
        assert_eq!(plan.desk_positions[0].student_id, 0);
        assert_eq!(plan.desk_positions[2].student_id, 10);
        remove_desk(&mut plan, 2);
        assert_eq!(plan.desk_positions.len(), 2);
        assert!(plan.desk_positions.iter().all(|d| d.student_id != 11));
        move_desk(&mut plan, 1, 0.4, 0.4);
        bring_to_front(&mut plan, 1);
        let last = plan.desk_positions.last().unwrap();
        assert_eq!((last.id, last.x, last.y), (1, 0.4, 0.4));
        clear_students(&mut plan);
        assert!(plan.desk_positions.iter().all(|d| d.student_id == 0));
    }

    #[test]
    fn copie_avec_ou_sans_eleves_et_nouveaux_identifiants() {
        let plan = plan_with(&[(1, 10, 0.1, 0.2), (2, 11, 0.3, 0.2)]);
        let mut next = 7;
        let with = copy_plan(&plan, "Octobre", true, &mut next);
        let without = copy_plan(&plan, "Vide", false, &mut next);
        assert_eq!(with.name, "Octobre");
        assert!(with.desk_positions_initialized);
        let ids: Vec<u64> = with
            .desk_positions
            .iter()
            .chain(&without.desk_positions)
            .map(|d| d.id)
            .collect();
        assert_eq!(ids, [7, 8, 9, 10]);
        assert_eq!(with.desk_positions[1].student_id, 11);
        assert!(without.desk_positions.iter().all(|d| d.student_id == 0));
    }

    #[test]
    fn rescale_ramene_les_bureaux_dans_la_salle() {
        let mut plan = plan_with(&[(1, 0, 0.94, 0.95)]);
        rescale(&mut plan, 1.3);
        let desk = plan.desk_positions[0];
        assert!(inside(&desk, 1.3));
        assert_eq!(plan.desk_scale, Some(1.3));
    }

    #[test]
    fn eleve_lache_pres_d_un_bureau() {
        // Salle de 1000 × 600 px : un bureau (échelle 1) fait 105 × 66 px.
        let room = (1000.0, 600.0);
        let plan = plan_with(&[(1, 0, 0.10, 0.20), (2, 0, 0.30, 0.20)]);
        let desks = &plan.desk_positions;
        // Sur le bureau.
        assert_eq!(drop_target(desks, (0.15, 0.25), 1.0, room, 26.0), Some(1));
        // Dans l'allée, à 15 px du bord droit du bureau 1 (x = 0.205 + 0.015).
        assert_eq!(drop_target(desks, (0.22, 0.25), 1.0, room, 26.0), Some(1));
        // Plus près du bureau 2 (5 px).
        assert_eq!(drop_target(desks, (0.295, 0.25), 1.0, room, 26.0), Some(2));
        // Trop loin de tout.
        assert_eq!(drop_target(desks, (0.7, 0.8), 1.0, room, 26.0), None);
        // Deux bureaux superposés : celui du dessus (le dernier) l'emporte.
        let stacked = plan_with(&[(1, 0, 0.1, 0.2), (2, 0, 0.1, 0.2)]);
        assert_eq!(
            drop_target(&stacked.desk_positions, (0.15, 0.25), 1.0, room, 26.0),
            Some(2)
        );
    }

    #[test]
    fn issue_d_un_glisser_deposer() {
        // Le bug du bureau en double : venu d'un bureau, lâché dans le vide de
        // la salle, l'élève retourne à sa place sans créer de bureau.
        assert_eq!(resolve_drop(Some(1), None, false, true), Drop::Stay);
        assert_eq!(resolve_drop(None, None, false, true), Drop::NewDesk);
        assert_eq!(resolve_drop(Some(1), Some(2), false, true), Drop::Seat(2));
        assert_eq!(resolve_drop(None, Some(2), false, true), Drop::Seat(2));
        assert_eq!(resolve_drop(Some(1), Some(1), false, true), Drop::Stay);
        assert_eq!(resolve_drop(Some(1), None, true, false), Drop::Unseat);
        assert_eq!(resolve_drop(None, None, true, false), Drop::Stay);
        // Hors de la salle et de la liste : rien.
        assert_eq!(resolve_drop(None, None, false, false), Drop::Stay);
    }
}
