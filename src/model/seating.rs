use super::*;

#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct SeatingPlan {
    pub(crate) name: String,
    pub(crate) rows: usize,
    pub(crate) columns: usize,
    /// Hérité (≤ 1.1, références par position). Lu seulement par `migrate_data`,
    /// puis vidé ; toujours écrit pour qu’une version antérieure relise le fichier.
    #[serde(default, rename = "seats")]
    pub(crate) legacy_seats: Vec<Option<usize>>,
    #[serde(default)]
    pub(crate) student_ids: Vec<Option<u64>>,
    #[serde(default)]
    pub(crate) desk_positions: Vec<DeskPosition>,
    #[serde(default)]
    pub(crate) desk_positions_initialized: bool,
    /// Taille des bureaux (1 = normale).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) desk_scale: Option<f32>,
}
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
pub(crate) struct DeskPosition {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) student_id: u64,
    pub(crate) x: f32,
    pub(crate) y: f32,
}
