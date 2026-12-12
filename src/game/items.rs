//! Предметы и инвентарь.

use serde::{Deserialize, Serialize};

/// Все предметы игры. Порядок = индекс в инвентаре (стабилен для сейвов).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Scrap,        // лом металла
    Electronics,  // электроника
    Silicon,      // кремний
    IronOre,      // железная руда
    TitaniumOre,  // титановая руда
    Ice,          // лёд
    Tritium,      // изотоп Тр-7
    Organics,     // органика (продовольственные запасы)
    WaterPack,    // пакет воды
    Ration,       // рацион
    O2Balloon,    // баллон O2
    FuelCan,      // топливная канистра (20 ед)
    HullPanel,    // корпусная панель
    EngineKit,    // ремкомплект двигателя
    AvionicsUnit, // блок авионики
    NavBlock,     // навигационный блок
}

pub const ITEM_COUNT: usize = 16;

impl ItemKind {
    pub fn idx(&self) -> usize {
        *self as usize
    }

    pub fn from_idx(i: usize) -> ItemKind {
        match i {
            0 => ItemKind::Scrap,
            1 => ItemKind::Electronics,
            2 => ItemKind::Silicon,
            3 => ItemKind::IronOre,
            4 => ItemKind::TitaniumOre,
            5 => ItemKind::Ice,
            6 => ItemKind::Tritium,
            7 => ItemKind::Organics,
            8 => ItemKind::WaterPack,
            9 => ItemKind::Ration,
            10 => ItemKind::O2Balloon,
            11 => ItemKind::FuelCan,
            12 => ItemKind::HullPanel,
            13 => ItemKind::EngineKit,
            14 => ItemKind::AvionicsUnit,
            _ => ItemKind::NavBlock,
        }
    }

    pub fn name_ru(&self) -> &'static str {
        match self {
            ItemKind::Scrap => "Лом металла",
            ItemKind::Electronics => "Электроника",
            ItemKind::Silicon => "Кремний",
            ItemKind::IronOre => "Железная руда",
            ItemKind::TitaniumOre => "Титановая руда",
            ItemKind::Ice => "Лёд",
            ItemKind::Tritium => "Изотоп Тр-7",
            ItemKind::Organics => "Органика",
            ItemKind::WaterPack => "Пакет воды",
            ItemKind::Ration => "Рацион",
            ItemKind::O2Balloon => "Баллон O2",
            ItemKind::FuelCan => "Канистра топлива",
            ItemKind::HullPanel => "Корпусная панель",
            ItemKind::EngineKit => "Ремкомплект двигателя",
            ItemKind::AvionicsUnit => "Блок авионики",
            ItemKind::NavBlock => "Навигационный блок",
        }
    }

    /// Одноразовые предметы: эффект при использовании (Tab -> клик).
    /// Возвращает (o2, вода, еда) — изменения статов.
    pub fn use_effect(&self) -> Option<(f32, f32, f32)> {
        match self {
            ItemKind::WaterPack => Some((0.0, 45.0, 0.0)),
            ItemKind::Ration => Some((0.0, 5.0, 40.0)),
            ItemKind::O2Balloon => Some((55.0, 0.0, 0.0)),
            _ => None,
        }
    }

    /// Ресурсы и расходники — теряются при смерти (30%).
    /// Части корабля (12..16) и инструменты не теряются.
    pub fn lost_on_death(&self) -> bool {
        self.idx() < ItemKind::HullPanel.idx()
    }
}

/// Инвентарь фиксированного размера — просто и стабильно для сейвов.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    pub counts: [u16; ITEM_COUNT],
}

impl Inventory {
    pub fn count(&self, k: ItemKind) -> u16 {
        self.counts[k.idx()]
    }

    pub fn add(&mut self, k: ItemKind, n: u16) {
        self.counts[k.idx()] = self.counts[k.idx()].saturating_add(n);
    }

    /// true, если удалось списать.
    pub fn remove(&mut self, k: ItemKind, n: u16) -> bool {
        let c = self.counts[k.idx()];
        if c >= n {
            self.counts[k.idx()] = c - n;
            true
        } else {
            false
        }
    }

    pub fn has_all(&self, need: &[(ItemKind, u16)]) -> bool {
        need.iter().all(|(k, n)| self.count(*k) >= *n)
    }

    pub fn remove_all(&mut self, need: &[(ItemKind, u16)]) -> bool {
        if !self.has_all(need) {
            return false;
        }
        for (k, n) in need {
            self.remove(*k, *n);
        }
        true
    }

    pub fn total(&self) -> u32 {
        self.counts.iter().map(|c| *c as u32).sum()
    }

    /// Потеря 30% сырья и расходников при гибели.
    pub fn apply_death_loss(&mut self) {
        for i in 0..ITEM_COUNT {
            if ItemKind::from_idx(i).lost_on_death() {
                let c = self.counts[i];
                self.counts[i] = ((c as f32) * 0.7).floor() as u16;
            }
        }
    }
}
