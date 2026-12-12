//! Крафт: рецепты, постройки, инструменты, дерево технологий.

use super::items::ItemKind;
use super::gen::BuildingKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Station {
    Hands, // anywhere
    Bench, // рядом с верстаком
    Synth, // рядом с синтезатором
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    Multitool,
    Pickaxe,
    Drill,
}

impl Tool {
    pub fn idx(&self) -> usize {
        match self {
            Tool::Multitool => 0,
            Tool::Pickaxe => 1,
            Tool::Drill => 2,
        }
    }
    pub fn name_ru(&self) -> &'static str {
        match self {
            Tool::Multitool => "Мультитул",
            Tool::Pickaxe => "Кирка",
            Tool::Drill => "Бур",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum RecipeOut {
    Items(ItemKind, u16),
    Tool(Tool),
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub name: &'static str,
    pub station: Station,
    pub ins: &'static [(ItemKind, u16)],
    pub out: RecipeOut,
    pub time: f32, // 0 = мгновенно (верстак), >0 = работа синтезатора (сек реального времени)
}

#[derive(Clone, Copy, Debug)]
pub struct BuildDef {
    pub kind: BuildingKind,
    pub name: &'static str,
    pub ins: &'static [(ItemKind, u16)],
    pub desc: &'static str,
}

/// Таблица рецептов (порядок = порядок в меню).
pub const RECIPES: [Recipe; 10] = [
    Recipe {
        name: "Мультитул",
        station: Station::Hands,
        ins: &[(ItemKind::Scrap, 6), (ItemKind::Electronics, 2)],
        out: RecipeOut::Tool(Tool::Multitool),
        time: 0.0,
    },
    Recipe {
        name: "Кирка",
        station: Station::Bench,
        ins: &[(ItemKind::Scrap, 10), (ItemKind::Silicon, 3), (ItemKind::Electronics, 2)],
        out: RecipeOut::Tool(Tool::Pickaxe),
        time: 0.0,
    },
    Recipe {
        name: "Бур",
        station: Station::Bench,
        ins: &[(ItemKind::TitaniumOre, 12), (ItemKind::Electronics, 4), (ItemKind::Tritium, 2)],
        out: RecipeOut::Tool(Tool::Drill),
        time: 0.0,
    },
    Recipe {
        name: "Пакеты воды ×3",
        station: Station::Bench,
        ins: &[(ItemKind::Ice, 2)],
        out: RecipeOut::Items(ItemKind::WaterPack, 3),
        time: 0.0,
    },
    Recipe {
        name: "Корпусная панель",
        station: Station::Bench,
        ins: &[(ItemKind::Scrap, 3)],
        out: RecipeOut::Items(ItemKind::HullPanel, 1),
        time: 0.0,
    },
    Recipe {
        name: "Баллон O2",
        station: Station::Synth,
        ins: &[(ItemKind::Ice, 4), (ItemKind::IronOre, 2)],
        out: RecipeOut::Items(ItemKind::O2Balloon, 1),
        time: 15.0,
    },
    Recipe {
        name: "Рационы ×2",
        station: Station::Synth,
        ins: &[(ItemKind::Organics, 3), (ItemKind::WaterPack, 1)],
        out: RecipeOut::Items(ItemKind::Ration, 2),
        time: 20.0,
    },
    Recipe {
        name: "Ремкомплект двигателя",
        station: Station::Synth,
        ins: &[(ItemKind::TitaniumOre, 10), (ItemKind::Electronics, 4), (ItemKind::Tritium, 1)],
        out: RecipeOut::Items(ItemKind::EngineKit, 1),
        time: 40.0,
    },
    Recipe {
        name: "Блок авионики",
        station: Station::Synth,
        ins: &[(ItemKind::Electronics, 8), (ItemKind::Tritium, 2), (ItemKind::Silicon, 2)],
        out: RecipeOut::Items(ItemKind::AvionicsUnit, 1),
        time: 40.0,
    },
    Recipe {
        name: "Канистра топлива (20 ед)",
        station: Station::Synth,
        ins: &[(ItemKind::Ice, 12), (ItemKind::Silicon, 4), (ItemKind::Tritium, 1)],
        out: RecipeOut::Items(ItemKind::FuelCan, 1),
        time: 30.0,
    },
];

/// Определения построек (меню «B»). У первых четырёх есть стартовые наборы
/// (сложенные узлы у капсулы) — с набором постройка бесплатна.
pub const BUILDS: [BuildDef; 5] = [
    BuildDef {
        kind: BuildingKind::Bench,
        name: "Верстак (изготовитель)",
        ins: &[(ItemKind::Scrap, 8), (ItemKind::Electronics, 2)],
        desc: "Открывает крафт тиров 2–3",
    },
    BuildDef {
        kind: BuildingKind::SolarPanel,
        name: "Солнечная панель",
        ins: &[(ItemKind::Scrap, 6), (ItemKind::Silicon, 4)],
        desc: "10 кВт днём, питает постройки",
    },
    BuildDef {
        kind: BuildingKind::O2Generator,
        name: "Генератор O2",
        ins: &[(ItemKind::Scrap, 10), (ItemKind::IronOre, 6), (ItemKind::Electronics, 2)],
        desc: "Кислород и тепло в радиусе 13 м (нужно питание)",
    },
    BuildDef {
        kind: BuildingKind::Battery,
        name: "Аккумулятор",
        ins: &[(ItemKind::Scrap, 8), (ItemKind::TitaniumOre, 6), (ItemKind::Electronics, 3)],
        desc: "Ночной буфер 4 кВт: питание не гаснет после заката",
    },
    BuildDef {
        kind: BuildingKind::Synthesizer,
        name: "Синтезатор",
        ins: &[(ItemKind::Scrap, 12), (ItemKind::IronOre, 8), (ItemKind::Electronics, 4), (ItemKind::Tritium, 2)],
        desc: "Топливо, рационы, ремкомплекты (нужно питание)",
    },
];

/// Разблокировка постройки.
pub fn build_unlocked(kind: BuildingKind, has_bench: bool) -> bool {
    match kind {
        BuildingKind::Bench => true,
        _ => has_bench,
    }
}

/// Требуемый инструмент для минерала + время цикла (с) + выход единиц.
pub fn mineral_gather(m: super::gen::MineralType, tools: &[bool; 3]) -> Option<(super::items::ItemKind, f32, u16)> {
    use super::gen::MineralType;
    let (item, base, yield_n, need): (ItemKind, f32, u16, Option<Tool>) = match m {
        MineralType::Silicon => (ItemKind::Silicon, 3.6, 3, Some(Tool::Multitool)),
        MineralType::Iron => (ItemKind::IronOre, 4.2, 3, Some(Tool::Multitool)),
        MineralType::Titanium => (ItemKind::TitaniumOre, 5.5, 2, Some(Tool::Pickaxe)),
        MineralType::Ice => (ItemKind::Ice, 4.5, 2, Some(Tool::Pickaxe)),
        MineralType::Tritium => (ItemKind::Tritium, 6.5, 1, Some(Tool::Drill)),
    };
    if let Some(t) = need {
        if !tools[t.idx()] {
            return None;
        }
    }
    let mut t = base;
    if tools[Tool::Drill.idx()] {
        t *= 0.55; // бур ускоряет любую добычу
    }
    Some((item, t, yield_n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mineral_gates() {
        let no_tools = [false, false, false];
        assert!(mineral_gather(super::super::gen::MineralType::Silicon, &no_tools).is_none());
        let mt = [true, false, false];
        assert!(mineral_gather(super::super::gen::MineralType::Silicon, &mt).is_some());
        assert!(mineral_gather(super::super::gen::MineralType::Titanium, &mt).is_none(), "титан без кирки");
        let pk = [true, true, false];
        assert!(mineral_gather(super::super::gen::MineralType::Titanium, &pk).is_some());
        assert!(mineral_gather(super::super::gen::MineralType::Tritium, &pk).is_none(), "Тр-7 только буром");
        let all = [true, true, true];
        let (_, t_plain, _) = mineral_gather(super::super::gen::MineralType::Silicon, &mt).unwrap();
        let (_, t_drill, _) = mineral_gather(super::super::gen::MineralType::Silicon, &all).unwrap();
        assert!(t_drill < t_plain);
    }

    #[test]
    fn test_build_unlock() {
        assert!(build_unlocked(BuildingKind::Bench, false));
        assert!(!build_unlocked(BuildingKind::SolarPanel, false));
        assert!(build_unlocked(BuildingKind::SolarPanel, true));
    }
}
