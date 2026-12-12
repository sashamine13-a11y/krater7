//! Снапшот состояния игры для сохранения в JSON.
//! Мир пересоздаётся по сиду, поверх применяются изменённые поля.

use serde::{Deserialize, Serialize};

use super::gen::{BuildingKind, ObjKind};
use super::hazards::Hazards;
use super::items::{Inventory, ItemKind};
use super::rocket::Ship;
use super::survival::Stats;
use super::rng::V3;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObjSave {
    pub id: u32,
    pub amount: f32,
    pub looted: bool,
    pub read: bool,
    pub taken_nb: bool,
    pub hp: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildingSave {
    pub id: u32,
    pub bkind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub rot: f32,
    pub hp: f32,
    pub looted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub seed: u64,
    pub time_s: f32,
    pub pos: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub tools: [bool; 3],
    pub stats: Stats,
    pub inv: Inventory,
    pub ship: Ship,
    pub hazards: Hazards,
    pub synth: Option<(usize, f32)>,
    pub objs: Vec<ObjSave>,
    pub buildings: Vec<BuildingSave>,
    pub bonus_solar_plus: bool,
    pub bonus_meteor: bool,
    pub bonus_markers: bool,
    pub objective_idx: usize,
    pub capsule_visited: bool,
    pub ship_seen: bool,
    pub night_warned: bool,
    pub mined_total: u32,
    pub boxes_read: u32,
    pub deaths: u32,
    pub next_building_id: u32,
    /// Взятые стартовые наборы (для сейвов до 1.4.0 — false).
    #[serde(default)]
    pub kits: [bool; 4],
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            version: 1,
            seed: 0,
            time_s: 0.0,
            pos: V3::default(),
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            tools: [false; 3],
            stats: Stats::default(),
            inv: Inventory::default(),
            ship: Ship::default(),
            hazards: Hazards::new(0.0),
            synth: None,
            objs: Vec::new(),
            buildings: Vec::new(),
            bonus_solar_plus: false,
            bonus_meteor: false,
            bonus_markers: false,
            objective_idx: 0,
            capsule_visited: false,
            ship_seen: false,
            night_warned: false,
            mined_total: 0,
            boxes_read: 0,
            deaths: 0,
            next_building_id: 1000,
            kits: [false; 4],
        }
    }
}

/// Краткая сводка сейва для меню «Продолжить».
pub fn describe(json: &str) -> Option<(u64, f32, u32)> {
    #[derive(Deserialize)]
    struct Head {
        seed: u64,
        time_s: f32,
        deaths: u32,
    }
    serde_json::from_str::<Head>(json).ok().map(|h| (h.seed, h.time_s, h.deaths))
}

/// Проверка совместимости версии.
pub fn check_version(json: &str) -> Result<(), String> {
    #[derive(Deserialize)]
    struct V {
        version: u32,
    }
    let v: V = serde_json::from_str(json).map_err(|e| format!("Не удалось разобрать сейв: {e}"))?;
    if v.version != 1 {
        return Err(format!("Неподдерживаемая версия сейва: {}", v.version));
    }
    Ok(())
}

/// Предметы, используемые при отладке тестов.
#[allow(dead_code)]
pub const TEST_ITEM: ItemKind = ItemKind::Scrap;

/// Утилита: у `ObjKind` нет полей состояния, которые меняются в сейве,
/// поэтому в ObjSave они вынесены плоскими полями.
#[allow(dead_code)]
pub fn kind_name(k: &ObjKind) -> String {
    format!("{k:?}")
}
