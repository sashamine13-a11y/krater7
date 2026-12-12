//! Генерация мира: кратер «Тихий» (дно ~4.2 км, стены ~420 м) и размещение
//! всех объектов по сиду. Полностью детерминировано: один сид -> один мир.

use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

use super::items::ItemKind;
use super::rng::{smooth, vnoise, Rng, V2};

pub const GRAVITY: f32 = 2.75; // м/с² — повышенная гравитация (+70% к лунной 1.62)

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Depress {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub d: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mound {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub h: f32,
}

/// Рилле — извилистый канал на дне (классическая форма лунного рельефа):
/// осевая линия от (x, z) по азимуту ang, длина len, ширина w, глубина depth,
/// синусоидальное меандрирование амплитудой meander и частотой freq.
/// Устья гейзеров (общие для рельефа, макроцвета и сет-писов).
pub const GEYSER_VENTS: [(f32, f32); 4] =
    [(700.0, 150.0), (712.0, 172.0), (742.0, 108.0), (688.0, 58.0)];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rille {
    pub x: f32,
    pub z: f32,
    pub ang: f32,
    pub len: f32,
    pub w: f32,
    pub depth: f32,
    pub meander: f32,
    pub freq: f32,
}

/// Уступ-разлом: линия, вдоль которой дно поднимается на drop метров
/// (переход шириной ~20 м, концы затухают).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Scarp {
    pub x: f32,
    pub z: f32,
    pub ang: f32,
    pub len: f32,
    pub drop: f32,
}

/// Аналитический рельеф: чаша кратера + глобальная кривизна + шум дна +
/// мелкие кратеры + валы + локально ровная посадочная зона.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terrain {
    pub seed: u64,
    pub floor_r: f32,  // радиус ровного дна (~2050 м)
    pub wall_w: f32,   // ширина склона стен (~520 м)
    pub rim_h: f32,    // высота кромки (~420 м)
    pub craters: Vec<Depress>,
    pub mounds: Vec<Mound>,
    /// Извилистые каналы на дне.
    pub rilles: Vec<Rille>,
    /// Уступы-разломы.
    pub scarps: Vec<Scarp>,
    /// Бугристые зоны (Depress: r — радиус, d — амплитуда бугров, м).
    pub bumps: Vec<Depress>,
    pub planet_az: f32, // азимут планеты в небе (рад)
    pub flat_x: f32,    // центр ровной посадочной зоны
    pub flat_z: f32,
    pub flat_r: f32,    // радиус зоны: внутри шум гаснет почти до нуля
}

/// Сид шумов единственной карты (объекты тоже фиксированы — см. generate).
pub const MAP_SEED: u64 = 0xC0FFEE_2026_1201;

impl Terrain {
    /// Единственная карта «Тихий»: раскладка кратеров и валов задана вручную
    /// (процедурная генерация карты убрана; рендер-проверка — scripts/design_map.py).
    pub fn new(_seed: u64) -> Terrain {
        let mut craters = vec![
            // Крупные кратеры [x, z, r, d]
            Depress { x: -650.0, z: 620.0, r: 95.0, d: 14.0 },  // «Око» — лучи выбросов
            Depress { x: 600.0, z: 300.0, r: 40.0, d: 7.0 },    // цепочка на восток
            Depress { x: 680.0, z: 360.0, r: 32.0, d: 5.5 },
            Depress { x: 760.0, z: 430.0, r: 28.0, d: 5.0 },
            Depress { x: 560.0, z: 260.0, r: 20.0, d: 3.5 },
            Depress { x: 840.0, z: 520.0, r: 45.0, d: 8.0 },
            Depress { x: -400.0, z: -800.0, r: 55.0, d: 9.0 },  // гнездо на СЗ
            Depress { x: -320.0, z: -720.0, r: 35.0, d: 6.0 },
            Depress { x: -480.0, z: -880.0, r: 30.0, d: 5.0 },
            Depress { x: -1150.0, z: 450.0, r: 48.0, d: 8.5 },
            Depress { x: 120.0, z: 980.0, r: 38.0, d: 6.5 },
            Depress { x: -900.0, z: -150.0, r: 26.0, d: 4.5 },
            Depress { x: 350.0, z: -500.0, r: 30.0, d: 5.0 },
            Depress { x: -200.0, z: 300.0, r: 22.0, d: 4.0 },
            Depress { x: 1050.0, z: -150.0, r: 34.0, d: 6.0 },
            // Микрократеры — детализация дна
            Depress { x: -80.0, z: 60.0, r: 9.0, d: 1.6 },
            Depress { x: 150.0, z: -120.0, r: 7.0, d: 1.3 },
            Depress { x: -220.0, z: -60.0, r: 12.0, d: 2.0 },
            Depress { x: 60.0, z: 240.0, r: 8.0, d: 1.5 },
            Depress { x: -60.0, z: -260.0, r: 10.0, d: 1.8 },
            Depress { x: 240.0, z: 80.0, r: 7.0, d: 1.2 },
            Depress { x: -160.0, z: 180.0, r: 9.0, d: 1.6 },
            Depress { x: 300.0, z: -240.0, r: 11.0, d: 1.9 },
            Depress { x: -300.0, z: 120.0, r: 8.0, d: 1.4 },
            Depress { x: 420.0, z: 120.0, r: 10.0, d: 1.7 },
            Depress { x: -380.0, z: -200.0, r: 12.0, d: 2.1 },
            Depress { x: 180.0, z: 380.0, r: 9.0, d: 1.5 },
            Depress { x: -120.0, z: 420.0, r: 13.0, d: 2.2 },
            Depress { x: 520.0, z: -60.0, r: 8.0, d: 1.4 },
            Depress { x: -260.0, z: -380.0, r: 10.0, d: 1.7 },
            Depress { x: 90.0, z: -420.0, r: 11.0, d: 1.8 },
            Depress { x: -40.0, z: 560.0, r: 9.0, d: 1.5 },
            Depress { x: 620.0, z: 180.0, r: 12.0, d: 2.0 },
            Depress { x: -520.0, z: 40.0, r: 11.0, d: 1.8 },
            Depress { x: 260.0, z: 560.0, r: 8.0, d: 1.4 },
            Depress { x: -420.0, z: 560.0, r: 10.0, d: 1.6 },
            Depress { x: 700.0, z: 40.0, r: 9.0, d: 1.5 },
            Depress { x: -620.0, z: -320.0, r: 13.0, d: 2.2 },
            Depress { x: 460.0, z: 660.0, r: 12.0, d: 2.0 },
            // Цепочки вторичных кратеров (выбросы крупных ударов)
            Depress { x: -80.0, z: 320.0, r: 12.0, d: 2.0 },
            Depress { x: -20.0, z: 355.0, r: 9.0, d: 1.5 },
            Depress { x: 40.0, z: 390.0, r: 11.0, d: 1.9 },
            Depress { x: 100.0, z: 425.0, r: 8.0, d: 1.4 },
            Depress { x: 160.0, z: 460.0, r: 10.0, d: 1.6 },
            Depress { x: 640.0, z: 420.0, r: 10.0, d: 1.7 },
            Depress { x: 595.0, z: 450.0, r: 8.0, d: 1.3 },
            Depress { x: 550.0, z: 480.0, r: 11.0, d: 1.8 },
            Depress { x: 505.0, z: 510.0, r: 7.0, d: 1.2 },
            Depress { x: 460.0, z: 540.0, r: 9.0, d: 1.5 },
            Depress { x: 415.0, z: 570.0, r: 8.0, d: 1.3 },
            // Ледник Селены: россыпь мелких кратеров в вечных тенях
            Depress { x: -520.0, z: 780.0, r: 60.0, d: 6.0 },
            Depress { x: -680.0, z: 900.0, r: 70.0, d: 8.0 },
            Depress { x: -430.0, z: 950.0, r: 50.0, d: 5.0 },
            Depress { x: -800.0, z: 760.0, r: 55.0, d: 6.5 },
            Depress { x: -580.0, z: 1020.0, r: 45.0, d: 4.5 },
            // Поле Гейзеров: цепочка устьев
            Depress { x: 660.0, z: 120.0, r: 18.0, d: 2.5 },
            Depress { x: 712.0, z: 172.0, r: 22.0, d: 3.0 },
            Depress { x: 742.0, z: 108.0, r: 15.0, d: 2.0 },
            Depress { x: 688.0, z: 58.0, r: 12.0, d: 1.8 },
            // Площадка Купола Колумба: широкая просадка под руины
            Depress { x: -1150.0, z: 250.0, r: 160.0, d: 3.5 },
        ];
        let mounds = vec![
            // Хребет на СВ — линия из четырёх валов
            Mound { x: 300.0, z: -900.0, r: 140.0, h: 16.0 },
            Mound { x: 380.0, z: -820.0, r: 150.0, h: 20.0 },
            Mound { x: 470.0, z: -740.0, r: 150.0, h: 18.0 },
            Mound { x: 560.0, z: -660.0, r: 140.0, h: 14.0 },
            Mound { x: -900.0, z: 200.0, r: 120.0, h: 12.0 },
            Mound { x: 200.0, z: 1100.0, r: 160.0, h: 15.0 },
            Mound { x: -1100.0, z: -300.0, r: 130.0, h: 14.0 },
            Mound { x: 900.0, z: 900.0, r: 110.0, h: 10.0 },
            Mound { x: -560.0, z: 1060.0, r: 100.0, h: 9.0 },
            // Море Дюн: дюнный гряды с ЮВ на СЗ
            Mound { x: 450.0, z: 650.0, r: 130.0, h: 10.0 },
            Mound { x: 560.0, z: 720.0, r: 140.0, h: 12.0 },
            Mound { x: 680.0, z: 790.0, r: 130.0, h: 10.0 },
            Mound { x: 800.0, z: 860.0, r: 120.0, h: 9.0 },
            Mound { x: 910.0, z: 930.0, r: 110.0, h: 8.0 },
        ];
        craters.shrink_to_fit();
        Terrain {
            seed: MAP_SEED,
            floor_r: 2050.0,
            wall_w: 520.0,
            rim_h: 420.0,
            craters,
            mounds,
            rilles: vec![
                // «Синус» — большой меандрирующий канал западнее центра дна
                Rille { x: -150.0, z: -150.0, ang: -0.6, len: 520.0, w: 9.0, depth: 2.4, meander: 26.0, freq: 0.022 },
                // Малый канал на севере
                Rille { x: 150.0, z: 620.0, ang: 2.6, len: 380.0, w: 6.0, depth: 1.6, meander: 18.0, freq: 0.03 },
                // Каньон Рарог: главный канал + две ветви
                Rille { x: 470.0, z: -140.0, ang: 0.12, len: 720.0, w: 14.0, depth: 5.0, meander: 42.0, freq: 0.018 },
                Rille { x: 800.0, z: -230.0, ang: -0.55, len: 330.0, w: 9.0, depth: 3.2, meander: 24.0, freq: 0.03 },
                Rille { x: 300.0, z: -260.0, ang: 2.85, len: 300.0, w: 8.0, depth: 2.8, meander: 20.0, freq: 0.026 },
            ],
            scarps: vec![
                // Разлом на западе дна — ступень высотой 7 м
                Scarp { x: -900.0, z: -50.0, ang: 1.35, len: 700.0, drop: 7.0 },
                // Малый уступ на юго-востоке
                Scarp { x: 500.0, z: 850.0, ang: 0.4, len: 300.0, drop: 4.0 },
                // Шельф Ледника Селены: запад линии поднят на 8 м
                Scarp { x: -620.0, z: 900.0, ang: 1.57, len: 800.0, drop: 8.0 },
            ],
            bumps: vec![
                Depress { x: 0.0, z: -400.0, r: 260.0, d: 1.3 },
                Depress { x: 700.0, z: 150.0, r: 220.0, d: 1.0 },
                Depress { x: -350.0, z: 750.0, r: 200.0, d: 0.9 },
                Depress { x: 1000.0, z: -800.0, r: 180.0, d: 1.1 },
                Depress { x: 640.0, z: 770.0, r: 400.0, d: 1.0 },
            ],
            planet_az: 2.1,
            flat_x: 820.0,
            flat_z: -540.0,
            flat_r: 270.0,
        }
    }

    /// Высота поверхности (м) в точке (x, z).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let rad = (x * x + z * z).sqrt();
        let mut h = 0.0f32;
        // Стены кратера: гладкий подъём от кромки дна до вала
        if rad > self.floor_r {
            let t = ((rad - self.floor_r) / self.wall_w).min(1.0);
            h += self.rim_h * smooth(t);
            // За валом — плато, слегка поднимающееся наружу (недостижимо)
            if rad > self.floor_r + self.wall_w {
                h += (rad - self.floor_r - self.wall_w) * 0.03;
            }
        }
        // Глобальная кривизна: крупные пологие волны рельефа (как у реальных
        // спутников), действуют только внутри чаши и гаснут у подножия стен
        let und = 22.0 * (x * 0.0021 + 1.7).sin() * (z * 0.0016 + 0.6).cos()
            + 12.0 * (x * 0.0009 - 0.4).cos() * (z * 0.0011 + 2.1).sin();
        let fade = 1.0 - smooth((rad - (self.floor_r - 350.0)) / 350.0);
        if fade > 0.001 {
            // Ровная посадочная зона: шум и волны внутри почти нулевые
            let df = ((x - self.flat_x).powi(2) + (z - self.flat_z).powi(2)).sqrt();
            let flat = smooth((df - self.flat_r * 0.55) / (self.flat_r * 0.9));
            let damp = 0.10 + 0.90 * flat;
            let n = self.fbm(x, z);
            h += n * 5.0 * fade * damp;
            h += und * fade * (0.15 + 0.85 * flat);
        }
        // Минеральные террасы вокруг гейзеров: концентрические кольца
        // соляной корки + приподнятый кратер устья
        for (vx, vz) in GEYSER_VENTS {
            let d = ((x - vx).powi(2) + (z - vz).powi(2)).sqrt();
            if d < 13.0 {
                let rings = 0.5 + 0.5 * (d * 1.55).sin();
                h += 0.20 * rings * (1.0 - d / 13.0) * (1.0 - d / 13.0);
                h += 0.38 * (-(d * d) / 12.5).exp();
            }
        }
        // Ветровая рябь реголита: мелкая аналитическая волна (6-8 м),
        // гаснет в ровной посадочной зоне
        let rip = 0.14 * (x * 0.85 + z * 0.37).sin() * (z * 0.62 - x * 0.21).sin();
        let df2 = ((x - self.flat_x).powi(2) + (z - self.flat_z).powi(2)).sqrt();
        h += rip * smooth((df2 - self.flat_r * 0.55) / (self.flat_r * 0.9));
        // Мелкие кратеры с валиком
        for c in &self.craters {
            let d = ((x - c.x).powi(2) + (z - c.z).powi(2)).sqrt();
            let lip = ((d - c.r * 0.92) / (c.r * 0.14)).abs();
            let lip_h = if lip < 2.5 {
                c.d * 0.22 * (-lip * lip).exp()
            } else {
                0.0
            };
            if d < c.r {
                let f = 1.0 - d / c.r;
                h -= c.d * f * f * (3.0 - 2.0 * f);
            }
            h += lip_h;
        }
        // Выбросы: пологие валы
        for m in &self.mounds {
            let d = ((x - m.x).powi(2) + (z - m.z).powi(2)).sqrt();
            h += m.h * (-2.2 * d * d / (m.r * m.r)).exp();
        }
        // Рилле: канал с приподнятыми бровками
        for r in &self.rilles {
            let (d, ef) = self.rille_dist(r, x, z);
            if d < r.w * 1.7 && ef > 0.0 {
                let u = d / r.w;
                let ch = (1.0 - u * u).max(0.0);
                h -= r.depth * ch.powf(1.3) * ef;
                h += r.depth * 0.16 * (-(u - 1.18).powi(2) / 0.10).exp() * ef;
            }
        }
        // Уступы-разломы: ступень с плавным переходом ~20 м
        for s in &self.scarps {
            let (side, ef) = self.scarp_side(s, x, z);
            if ef > 0.003 {
                let k = (side / 20.0).clamp(-1.0, 1.0);
                h += s.drop * smooth(k * 0.5 + 0.5) * ef;
            }
        }
        // Бугристые зоны: мелкое волнение рельефа
        for b in &self.bumps {
            let d = ((x - b.x).powi(2) + (z - b.z).powi(2)).sqrt();
            let m = (1.0 - (d / b.r).powi(2)).max(0.0);
            if m > 0.0 {
                let n = vnoise(x / 21.0, z / 21.0, self.seed ^ 0xB0);
                h += (n - 0.5) * 2.0 * b.d * m;
            }
        }
        h
    }

    /// Расстояние до осевой линии рилле (м) и затухание на её концах (0..1).
    pub fn rille_dist(&self, r: &Rille, x: f32, z: f32) -> (f32, f32) {
        let dx = x - r.x;
        let dz = z - r.z;
        let (ca, sa) = (r.ang.cos(), r.ang.sin());
        let t = (dx * ca + dz * sa).clamp(0.0, r.len);
        let cx = r.x + ca * t - sa * r.meander * (t * r.freq).sin();
        let cz = r.z + sa * t + ca * r.meander * (t * r.freq).sin();
        let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
        let ef = ((r.len - t) / (r.len * 0.12)).clamp(0.0, 1.0).min((t / (r.len * 0.08)).clamp(0.0, 1.0));
        (d, ef)
    }

    /// Знаковая перпендикулярная дистанция до линии уступа (м) и затухание
    /// на её концах (0..1).
    pub fn scarp_side(&self, s: &Scarp, x: f32, z: f32) -> (f32, f32) {
        let dx = x - s.x;
        let dz = z - s.z;
        let (ca, sa) = (s.ang.cos(), s.ang.sin());
        let t = dx * ca + dz * sa;
        let side = -dx * sa + dz * ca;
        let ef = ((s.len * 0.5 - t.abs()) / 50.0).clamp(0.0, 1.0);
        (side, ef)
    }

    fn fbm(&self, x: f32, z: f32) -> f32 {
        let mut n = 0.0f32;
        let mut amp = 1.0f32;
        let mut freq = 1.0 / 38.0;
        let mut tot = 0.0f32;
        for o in 0..5u64 {
            n += amp * vnoise(x * freq, z * freq, self.seed.wrapping_add(o * 777));
            tot += amp;
            amp *= 0.5;
            freq *= 2.3;
        }
        (n / tot - 0.5) * 2.0
    }

    /// Крутизна (подъём/спад, тангенс угла) через центральные разности.
    pub fn slope(&self, x: f32, z: f32) -> f32 {
        let e = 1.2;
        let dx = (self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e);
        let dz = (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e);
        (dx * dx + dz * dz).sqrt()
    }

    /// Градиент высоты (направление подъёма).
    pub fn grad(&self, x: f32, z: f32) -> V2 {
        let e = 1.2;
        let dx = (self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e);
        let dz = (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e);
        V2 { x: dx, z: dz }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MineralType {
    Silicon,
    Iron,
    Titanium,
    Ice,
    Tritium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingKind {
    Bench,       // верстак (изготовитель)
    SolarPanel,  // солнечная панель
    O2Generator, // генератор кислорода
    Synthesizer, // синтезатор
    Battery,     // аккумулятор: ночной буфер энергии
}

impl BuildingKind {
    pub fn name_ru(&self) -> &'static str {
        match self {
            BuildingKind::Bench => "Верстак",
            BuildingKind::SolarPanel => "Солнечная панель",
            BuildingKind::O2Generator => "Генератор O2",
            BuildingKind::Synthesizer => "Синтезатор",
            BuildingKind::Battery => "Аккумулятор",
        }
    }
    /// Радиус действия (тепло/O2) для генератора; 0 у прочих.
    pub fn service_radius(&self) -> f32 {
        match self {
            BuildingKind::O2Generator => 13.0,
            BuildingKind::Bench => 9.0, // капсульное тепло нет; верстак — просто радиус меню
            _ => 0.0,
        }
    }
    /// Слот стартового набора: 0=Верстак, 1=Генератор O2, 2=Солнечная панель, 3=Аккумулятор.
    pub fn kit_slot(&self) -> Option<usize> {
        match self {
            BuildingKind::Bench => Some(0),
            BuildingKind::O2Generator => Some(1),
            BuildingKind::SolarPanel => Some(2),
            BuildingKind::Battery => Some(3),
            BuildingKind::Synthesizer => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ObjKind {
    Capsule,
    ShipHull,
    ShipEngine,
    ShipCockpit,
    ShipTank,
    Debris { item: ItemKind, count: u16 },
    Satellite { variant: u8, navblock: bool },
    Probe { lore: usize },
    Mineral { m: MineralType },
    Rock { size: f32 },
    /// Каменные врата: две глыбы-опоры + перекладина (span — пролёт в метрах).
    Arch { span: f32 },
    Building { b: BuildingKind },
    /// Стартовый набор в сложенном виде у грузового отсека капсулы:
    /// взять [E] → установить через меню строительства [B].
    Kit { slot: u8 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldObj {
    pub id: u32,
    pub kind: ObjKind,
    pub pos: V2,
    pub rot: f32,
    /// Минералы: циклов добычи осталось; обломки/зонды/спутники: циклов разбора.
    pub amount: f32,
    pub looted: bool,
    pub read: bool,
    pub taken_nb: bool, // навблок извлечён
    pub hp: f32,        // постройки: 2 удара метеорита
}

impl WorldObj {
    pub fn is_mineral(&self) -> bool {
        matches!(self.kind, ObjKind::Mineral { .. })
    }
    pub fn is_building(&self) -> bool {
        matches!(self.kind, ObjKind::Building { .. })
    }
    pub fn building_kind(&self) -> Option<BuildingKind> {
        match self.kind {
            ObjKind::Building { b } => Some(b),
            _ => None,
        }
    }
    /// Радиус интерактивной зоны (м).
    pub fn interact_radius(&self) -> f32 {
        match &self.kind {
            ObjKind::Capsule => 7.0,
            ObjKind::ShipHull | ObjKind::ShipEngine | ObjKind::ShipCockpit | ObjKind::ShipTank => 8.0,
            ObjKind::Satellite { .. } => 8.0,
            ObjKind::Probe { .. } => 5.0,
            ObjKind::Debris { .. } => 3.0,
            ObjKind::Mineral { .. } => 4.0,
            ObjKind::Rock { size } => size * 1.2,
            ObjKind::Arch { .. } => 0.0, // декор: не интерактивен
            ObjKind::Building { .. } => 2.5,
            ObjKind::Kit { .. } => 6.0,
        }
    }
}

/// Результат генерации мира.
pub struct GeneratedWorld {
    pub terrain: Terrain,
    pub objects: Vec<WorldObj>,
}

/// Разместить точку методом отбрасывания: радиус [r_min, r_max], крутизна и зазоры.
fn try_place(
    rng: &mut Rng,
    terrain: &Terrain,
    taken: &[(V2, f32)],
    r_min: f32,
    r_max: f32,
    sep: f32,
    max_slope: f32,
) -> Option<V2> {
    let r_max = r_max.min(terrain.floor_r - 110.0);
    if r_max <= r_min {
        return None;
    }
    for _ in 0..600 {
        let ang = rng.range(0.0, TAU);
        let dist = r_min + rng.f32().sqrt() * (r_max - r_min);
        let p = V2 {
            x: ang.cos() * dist,
            z: ang.sin() * dist,
        };
        if terrain.slope(p.x, p.z) > max_slope {
            continue;
        }
        let mut ok = true;
        for (q, s) in taken {
            let need = s.max(sep);
            if p.dist(q) < need {
                ok = false;
                break;
            }
        }
        if ok {
            return Some(p);
        }
    }
    None
}

fn push_obj(objs: &mut Vec<WorldObj>, next_id: &mut u32, kind: ObjKind, pos: V2, rot: f32, amount: f32) {
    objs.push(WorldObj {
        id: *next_id,
        kind,
        pos,
        rot,
        amount,
        looted: false,
        read: false,
        taken_nb: false,
        hp: 1.0,
    });
    *next_id += 1;
}

/// Полная генерация мира: карта одна и та же при любом сиде сохранённой игры —
/// раскладка объектов фиксирована (одна карта вместо процедурной генерации).
pub fn generate(seed: u64) -> GeneratedWorld {
    let _ = seed; // сид больше не влияет на мир
    let terrain = Terrain::new(MAP_SEED);
    let mut rng = Rng::new(MAP_SEED ^ 0x1BAD_B002_F00D_0001);
    let mut objs: Vec<WorldObj> = Vec::new();
    let mut next_id = 1u32;
    let mut taken: Vec<(V2, f32)> = Vec::new();

    // 1) Капсула «Феникс» — садится в ровной посадочной зоне (п.11: участок без шума)
    let capsule_rot: f32 = 2.4; // фиксированный азимут посадки (авторская карта)
    let capsule = V2 {
        x: terrain.flat_x + capsule_rot.cos() * 14.0,
        z: terrain.flat_z + capsule_rot.sin() * 14.0,
    };
    taken.push((capsule, 25.0));
    push_obj(&mut objs, &mut next_id, ObjKind::Capsule, capsule, capsule_rot, 0.0);

    // 1a) Стартовые наборы в сложенном виде — на палете у грузового отсека капсулы
    for slot in 0..4u8 {
        let ang = capsule_rot + std::f32::consts::PI + (slot as f32 - 1.5) * 0.42;
        let p = V2 {
            x: capsule.x + ang.cos() * 4.2,
            z: capsule.z + ang.sin() * 4.2,
        };
        taken.push((p, 2.5));
        push_obj(&mut objs, &mut next_id, ObjKind::Kit { slot }, p, ang + std::f32::consts::PI, 0.0);
    }

    // 2) Стартовые обломки: веер разлёта от посадки, координаты автора карты
    let starter: [(f32, f32, ItemKind, u16); 7] = [
        (58.0, 42.0, ItemKind::Scrap, 4),
        (112.0, -30.0, ItemKind::Scrap, 4),
        (95.0, -85.0, ItemKind::Scrap, 3),
        (150.0, 15.0, ItemKind::Electronics, 1),
        (60.0, 120.0, ItemKind::Electronics, 1),
        (190.0, -60.0, ItemKind::Scrap, 2),
        (135.0, 80.0, ItemKind::Organics, 2),
    ];
    for (dx, dz, item, count) in starter {
        let q = V2 {
            x: capsule.x + dx,
            z: capsule.z + dz,
        };
        taken.push((q, 7.0));
        push_obj(
            &mut objs,
            &mut next_id,
            ObjKind::Debris { item, count },
            q,
            rng.range(0.0, TAU),
            1.0,
        );
    }

    // 3) Место падения «Магеллана»: корабль выкатился из Каньона Рарог и
    // процарапал дно — след сорванных контейнеров ведёт к секциям.
    let az = 0.12;
    let hull = V2 { x: 450.0, z: -20.0 };
    let engine = V2 { x: 510.0, z: -38.0 };
    let cockpit = V2 { x: 410.0, z: -25.0 };
    let tank = V2 { x: 480.0, z: -45.0 };
    for (p, kind) in [
        (hull, ObjKind::ShipHull),
        (engine, ObjKind::ShipEngine),
        (cockpit, ObjKind::ShipCockpit),
        (tank, ObjKind::ShipTank),
    ] {
        let p = V2 { x: p.x, z: p.z };
        taken.push((p, 42.0));
        push_obj(&mut objs, &mut next_id, kind, p, az + std::f32::consts::PI, 0.0);
    }
    // След заноса: грузовые контейнеры вдоль траектории (добыча на старте маршрута)
    let trail: [(f32, f32, ItemKind, u16); 4] = [
        (330.0, -35.0, ItemKind::Scrap, 3),
        (365.0, -28.0, ItemKind::FuelCan, 1),
        (400.0, -22.0, ItemKind::Scrap, 4),
        (430.0, -24.0, ItemKind::Electronics, 1),
    ];
    for (x, z, item, count) in trail {
        let p = V2 { x, z };
        taken.push((p, 7.0));
        push_obj(&mut objs, &mut next_id, ObjKind::Debris { item, count }, p, az, 1.0);
    }

    // 4) Кладбище Спутников: «Витязь-9» (навблок) и «Гелиос-3» на востоке
    for (x, z, variant, navblock) in [
        (1350.0f32, -450.0f32, 0u8, true),
        (1290.0, -382.0, 1u8, false),
    ] {
        let p = V2 { x, z };
        taken.push((p, 80.0));
        push_obj(
            &mut objs,
            &mut next_id,
            ObjKind::Satellite { variant, navblock },
            p,
            rng.range(0.0, TAU),
            5.0,
        );
    }

    // 5) Шесть научных зондов — по одному в секторе карты (лор привязан к месту)
    let probes: [(f32, f32); 8] = [
        (-1120.0, 230.0),  // «Пионер-4» — Купол Колумба
        (-500.0, 830.0),   // «АТ-11» — Башня АТ-11
        (1340.0, -470.0),  // «Вечный курс» — Кладбище Спутников
        (705.0, 140.0),    // Поле Гейзеров
        (620.0, 780.0),    // Море Дюн
        (560.0, -190.0),   // вход в Каньон Рарог
        (-560.0, 920.0),   // «Селена-лед» — Ледник Селены
        (-80.0, -140.0),   // «Ковчег-1» — дно кратера
    ];
    for (i, (x, z)) in probes.iter().enumerate() {
        let p = V2 { x: *x, z: *z };
        taken.push((p, 60.0));
        push_obj(&mut objs, &mut next_id, ObjKind::Probe { lore: i }, p, rng.range(0.0, TAU), 2.0);
    }

    // 6) Поле мелких обломков (ресурсы)
    for _ in 0..40 {
        if let Some(p) = try_place(&mut rng, &terrain, &taken, 110.0, terrain.floor_r - 130.0, 9.0, 0.24) {
            taken.push((p, 9.0));
            let roll = rng.f32() * 100.0;
            let (item, count) = if roll < 48.0 {
                (ItemKind::Scrap, rng.range_i(2, 4) as u16)
            } else if roll < 62.0 {
                (ItemKind::Electronics, 1)
            } else if roll < 74.0 {
                (ItemKind::WaterPack, rng.range_i(1, 2) as u16)
            } else if roll < 82.0 {
                (ItemKind::Organics, rng.range_i(1, 2) as u16)
            } else if roll < 90.0 {
                (ItemKind::Ration, 1)
            } else if roll < 96.0 {
                (ItemKind::O2Balloon, 1)
            } else {
                (ItemKind::FuelCan, 1)
            };
            push_obj(&mut objs, &mut next_id, ObjKind::Debris { item, count }, p, rng.range(0.0, TAU), 1.0);
        }
    }

    // 7) Минералы
    let mut spawn_mineral = |m: MineralType, count: usize, amount: (i64, i64)| {
        for _ in 0..count {
            if let Some(p) = try_place(&mut rng, &terrain, &taken, 150.0, terrain.floor_r - 140.0, 7.0, 0.26) {
                taken.push((p, 7.0));
                push_obj(
                    &mut objs,
                    &mut next_id,
                    ObjKind::Mineral { m },
                    p,
                    rng.range(0.0, TAU),
                    rng.range_i(amount.0, amount.1) as f32,
                );
            }
        }
    };
    spawn_mineral(MineralType::Silicon, 16, (8, 13));
    spawn_mineral(MineralType::Iron, 12, (8, 15));
    spawn_mineral(MineralType::Titanium, 9, (6, 11));
    spawn_mineral(MineralType::Tritium, 4, (2, 3));

    // Лёд — авторские жилы Ледника Селены (вечные тени кратеров) + добор до 12
    let ice_spots: [(f32, f32); 8] = [
        (-520.0, 780.0),
        (-680.0, 900.0),
        (-430.0, 950.0),
        (-800.0, 760.0),
        (-580.0, 1020.0),
        (-700.0, 700.0),
        (-450.0, 880.0),
        (-880.0, 860.0),
    ];
    for (x, z) in ice_spots {
        let p = V2 { x, z };
        taken.push((p, 5.0));
        push_obj(
            &mut objs,
            &mut next_id,
            ObjKind::Mineral { m: MineralType::Ice },
            p,
            0.0,
            rng.range_i(6, 10) as f32,
        );
    }
    let mut ice_placed = 8usize;
    while ice_placed < 12 {
        let Some(p) = try_place(&mut rng, &terrain, &taken, 150.0, terrain.floor_r - 130.0, 6.0, 0.3) else {
            break;
        };
        taken.push((p, 6.0));
        push_obj(
            &mut objs,
            &mut next_id,
            ObjKind::Mineral { m: MineralType::Ice },
            p,
            0.0,
            rng.range_i(6, 10) as f32,
        );
        ice_placed += 1;
    }
    for m in terrain.mounds.iter().take(3) {
        let ang = rng.range(0.0, TAU);
        let d = m.r * rng.range(0.5, 0.9);
        let p = V2 {
            x: m.x + ang.cos() * d,
            z: m.z + ang.sin() * d,
        };
        if terrain.slope(p.x, p.z) > 0.45 {
            continue;
        }
        taken.push((p, 6.0));
        push_obj(
            &mut objs,
            &mut next_id,
            ObjKind::Mineral { m: MineralType::Tritium },
            p,
            0.0,
            rng.range_i(2, 3) as f32,
        );
    }

    // Тритий — у гейзеров (сопла выбрасывают концентраты)
    for (x, z) in [(700.0f32, 150.0), (690.0, 60.0)] {
        let p = V2 { x, z };
        taken.push((p, 6.0));
        push_obj(
            &mut objs,
            &mut next_id,
            ObjKind::Mineral { m: MineralType::Tritium },
            p,
            0.0,
            rng.range_i(2, 3) as f32,
        );
    }

    // 8) Валуны, крупные камни и монолитные скалы (декор)
    let mut rocks = 0;
    let r_max_wall = terrain.floor_r + terrain.wall_w * 0.85;
    let mut spawn_rock = |size_lo: f32, size_hi: f32, n: usize| -> usize {
        let mut placed = 0;
        while placed < n {
            let ang = rng.range(0.0, TAU);
            let dist = rng.range(120.0, r_max_wall);
            let p = V2 {
                x: ang.cos() * dist,
                z: ang.sin() * dist,
            };
            if terrain.slope(p.x, p.z) > 0.95 {
                continue;
            }
            let size = rng.range(size_lo, size_hi);
            push_obj(
                &mut objs,
                &mut next_id,
                ObjKind::Rock { size },
                p,
                rng.range(0.0, TAU),
                size,
            );
            placed += 1;
        }
        placed
    };
    rocks += spawn_rock(1.2, 3.8, 640); // средние и мелкие валуны
    rocks += spawn_rock(5.0, 8.5, 96); // большие камни
    rocks += spawn_rock(9.0, 14.0, 48); // монолитные скалы

    // 9) Каменные врата-арки: две у подножия хребта СВ, одна на лучах «Око»
    let arches: [(f32, f32, f32, f32); 3] = [
        (350.0, -755.0, 26.0, 2.30),
        (505.0, -700.0, 24.0, 2.35),
        (-430.0, 520.0, 28.0, 0.80),
    ];
    for (ax, az, span, rot) in arches {
        let p = V2 { x: ax, z: az };
        taken.push((p, span * 0.5 + 3.0));
        push_obj(&mut objs, &mut next_id, ObjKind::Arch { span }, p, rot, 0.0);
    }

    // 10) Осыпи: кольца мелких камней у подножий стен кратеров и валов —
    // склоны перестают быть «аккуратными», коллизии у камней уже есть
    // Полнокольца у крупных кратеров (r ≥ 38 м)
    for c in terrain.craters.iter().filter(|c| c.r >= 38.0) {
        let n = ((c.r * TAU) / 1.4) as usize;
        for k in 0..n {
            if rng.f32() > 0.62 {
                continue;
            }
            let a = (k as f32 / n as f32) * TAU + rng.range(0.0, 0.35);
            let d = c.r * (1.05 + rng.f32() * 0.18);
            let p = V2 {
                x: c.x + a.cos() * d,
                z: c.z + a.sin() * d,
            };
            if p.len() > terrain.floor_r - 120.0 || terrain.slope(p.x, p.z) > 0.85 {
                continue;
            }
            let size = rng.range(0.5, 1.7);
            push_obj(&mut objs, &mut next_id, ObjKind::Rock { size }, p, rng.range(0.0, TAU), size);
        }
    }
    // Редкие камни у средних кратеров (28..38 м)
    for c in terrain.craters.iter().filter(|c| (28.0..38.0).contains(&c.r)) {
        for _ in 0..40 {
            let a = rng.range(0.0, TAU);
            let d = c.r * (1.06 + rng.f32() * 0.16);
            let p = V2 {
                x: c.x + a.cos() * d,
                z: c.z + a.sin() * d,
            };
            if p.len() > terrain.floor_r - 120.0 || terrain.slope(p.x, p.z) > 0.85 {
                continue;
            }
            let size = rng.range(0.5, 1.5);
            push_obj(&mut objs, &mut next_id, ObjKind::Rock { size }, p, rng.range(0.0, TAU), size);
        }
    }
    // Подножия валов-выбросов (хребет СВ и крупные одиночные)
    for m in terrain.mounds.iter().filter(|m| m.h >= 12.0) {
        let n = ((m.r * TAU) / 1.6) as usize;
        for k in 0..n {
            if rng.f32() > 0.55 {
                continue;
            }
            let a = (k as f32 / n as f32) * TAU + rng.range(0.0, 0.35);
            let d = m.r * (0.82 + rng.f32() * 0.16);
            let p = V2 {
                x: m.x + a.cos() * d,
                z: m.z + a.sin() * d,
            };
            if p.len() > terrain.floor_r - 120.0 || terrain.slope(p.x, p.z) > 0.6 {
                continue;
            }
            let size = rng.range(0.6, 2.0);
            push_obj(&mut objs, &mut next_id, ObjKind::Rock { size }, p, rng.range(0.0, TAU), size);
        }
    }
    // Кластер выбросов «Око»: камни по ореолу
    if let Some(oc) = terrain.craters.first() {
        for _ in 0..112 {
            let a = rng.range(0.0, TAU);
            let d = oc.r * rng.range(1.2, 2.3);
            let p = V2 {
                x: oc.x + a.cos() * d,
                z: oc.z + a.sin() * d,
            };
            if p.len() > terrain.floor_r - 120.0 || terrain.slope(p.x, p.z) > 0.6 {
                continue;
            }
            let size = rng.range(0.8, 2.6);
            push_obj(&mut objs, &mut next_id, ObjKind::Rock { size }, p, rng.range(0.0, TAU), size);
        }
    }

    // Поля валунов: камни разбросаны группами (по несколько скоплений на дне)
    let fields: [(f32, f32, f32, f32, u32); 7] = [
        (-520.0, 140.0, 120.0, 1.8, 80),
        (240.0, -420.0, 150.0, 2.2, 96),
        (-40.0, 480.0, 110.0, 1.6, 72),
        (760.0, -220.0, 130.0, 2.0, 80),
        (-780.0, -420.0, 140.0, 2.4, 88),
        (420.0, 700.0, 120.0, 1.7, 72),
        (940.0, 320.0, 110.0, 1.9, 64),
    ];
    for (fx, fz, fr, smax, cnt) in fields {
        for _ in 0..cnt {
            let a = rng.range(0.0, TAU);
            let d = fr * rng.f32().sqrt();
            let p = V2 {
                x: fx + a.cos() * d,
                z: fz + a.sin() * d,
            };
            if p.len() > terrain.floor_r - 110.0 || terrain.slope(p.x, p.z) > 0.55 {
                continue;
            }
            let df = ((p.x - terrain.flat_x).powi(2) + (p.z - terrain.flat_z).powi(2)).sqrt();
            if df < terrain.flat_r + 20.0 {
                continue; // не тащим валуны в посадочную зону
            }
            let size = rng.range(0.4, smax);
            push_obj(&mut objs, &mut next_id, ObjKind::Rock { size }, p, rng.range(0.0, TAU), size);
        }
    }

    GeneratedWorld { terrain, objects: objs }
}
