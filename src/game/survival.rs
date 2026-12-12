//! Выживание: кислород, вода, еда, здоровье, батарея, температура.
//! Все скорости — проценты за реальную минуту (игровое время сжато: 1 сутки = 14 минут).

use serde::{Deserialize, Serialize};

/// Сутки на спутнике в реальных секундах игры (14 минут).
pub const DAY_REAL: f32 = 840.0;
/// Реальных секунд на один игровой час.
pub const SEC_PER_HOUR: f32 = DAY_REAL / 24.0;

/// Гравитация спутника, м/с².
pub const G: f32 = 2.75;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub o2: f32,
    pub water: f32,
    pub food: f32,
    pub hp: f32,
    pub battery: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Stats {
            o2: 100.0,
            water: 100.0,
            food: 100.0,
            hp: 100.0,
            battery: 100.0,
        }
    }
}

/// Доступные сервисы в точке, где стоит игрок.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zones {
    pub capsule: bool,  // у капсулы: O2 бесплатно, тепло, зарядка от РИТЭГ
    pub o2: bool,       // зона кислорода (генератор под питанием)
    pub warm: bool,     // тепло (капсула или генератор)
    pub charge: bool,   // заряд батареи
}

/// Температура поверхности по игровому часу. День до −8 °C, ночь до −96 °C.
pub fn temp_at_hour(h: f32) -> f32 {
    let dl = if (6.0..19.0).contains(&h) {
        ((h - 6.0) / 13.0 * std::f32::consts::PI).sin()
    } else {
        0.0
    };
    -60.0 + 52.0 * dl - 36.0 * (1.0 - dl)
}

/// Дневной фактор солнца (0..1) для солнечных панелей.
pub fn sun_factor(h: f32) -> f32 {
    if (6.0..19.0).contains(&h) {
        ((h - 6.0) / 13.0 * std::f32::consts::PI).sin().max(0.0)
    } else {
        0.0
    }
}

/// Затмение: Ардан закрывает солнце каждый день в окне 12:30–14:00
/// (центр ~13:15). Возвращает множитель солнечного потока 0.05..1.0 —
/// плавный вход/выход, чтобы свет и панели гасли/возвращались мягко.
pub fn eclipse_factor(h: f32) -> f32 {
    let c = (h - 13.25) / 0.75;
    if c.abs() < 1.0 {
        let x = c.abs();
        0.05 + 0.95 * x * x
    } else {
        1.0
    }
}

/// Один шаг выживания. dt_min — минуты реального времени.
/// Возвращает false, если игрок погиб.
#[allow(clippy::too_many_arguments)]
pub fn tick_stats(
    s: &mut Stats,
    dt_min: f32,
    zones: &Zones,
    storm: bool,
    sleeping: bool,
    temp: f32,
) -> bool {
    let sleep_f = if sleeping { 0.35 } else { 1.0 };

    // Кислород
    if zones.o2 || zones.capsule {
        s.o2 = (s.o2 + 7.0 * dt_min).min(100.0);
    } else {
        let rate = 0.85 * if storm { 1.4 } else { 1.0 };
        s.o2 = (s.o2 - rate * dt_min).max(0.0);
    }

    // Вода и еда
    s.water = (s.water - 0.5 * dt_min * sleep_f).max(0.0);
    s.food = (s.food - 0.38 * dt_min * sleep_f).max(0.0);

    // Батарея и обогрев
    if zones.charge || zones.capsule {
        let rate = if zones.capsule { 1.6 } else { 3.2 };
        s.battery = (s.battery + rate * dt_min).min(100.0);
    }
    let cold = temp < -40.0 && !zones.warm;
    if cold {
        s.battery = (s.battery - 1.05 * dt_min).max(0.0);
        if s.battery <= 0.0 {
            s.hp -= 1.6 * dt_min; // обморожение
        }
    }

    // Здоровье
    if s.o2 <= 0.0 {
        s.hp -= 25.0 * dt_min; // асфиксия: минуты на то, чтобы добежать до воздуха
    }
    if s.water <= 0.0 {
        s.hp -= 4.0 * dt_min;
    }
    if s.food <= 0.0 {
        s.hp -= 2.0 * dt_min;
    }
    if s.o2 > 40.0 && s.water > 40.0 && s.food > 40.0 && !cold && s.hp < 100.0 {
        s.hp = (s.hp + 0.9 * dt_min).min(100.0);
    }

    s.hp > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_temp_curve() {
        assert!(temp_at_hour(12.5) > -10.0, "день тёплый: {}", temp_at_hour(12.5));
        assert!(temp_at_hour(3.0) < -90.0, "ночь холодная: {}", temp_at_hour(3.0));
        assert!(temp_at_hour(12.5) > temp_at_hour(19.0));
    }

    #[test]
    fn test_o2_drain_time() {
        let mut s = Stats::default();
        let zones = Zones::default();
        let mut alive = true;
        let mut mins = 0.0;
        while alive && mins < 200.0 {
            alive = tick_stats(&mut s, 1.0, &zones, false, false, 20.0);
            mins += 1.0;
        }
        // О2 кончается на ~118-й минуте (100/0.85), затем асфиксия (~4 мин)
        assert!(!alive);
        assert!((115.0..135.0).contains(&mins), "смерть от O2 при {} мин", mins);
        assert!(s.o2 <= 0.0);
    }

    #[test]
    fn test_capsule_refill() {
        let mut s = Stats {
            o2: 10.0,
            water: 100.0,
            food: 100.0,
            hp: 60.0,
            battery: 10.0,
        };
        let zones = Zones {
            capsule: true,
            o2: false,
            warm: true,
            charge: true,
        };
        for _ in 0..30 {
            tick_stats(&mut s, 1.0, &zones, false, false, -90.0);
        }
        assert!((s.o2 - 100.0).abs() < 0.1);
        assert!(s.battery > 50.0, "зарядка у капсулы: {}", s.battery);
        assert!(s.hp > 60.0, "регенерация в тепле: {}", s.hp);
    }

    #[test]
    fn test_eclipse_window() {
        assert!((eclipse_factor(11.0) - 1.0).abs() < 1e-6, "вне окна — полная мощность");
        assert!(eclipse_factor(13.25) < 0.06, "центр затмения темно: {}", eclipse_factor(13.25));
        assert!(eclipse_factor(13.0) < 0.3, "начало затмения: {}", eclipse_factor(13.0));
        assert!(eclipse_factor(13.9) > 0.5, "выход из затмения: {}", eclipse_factor(13.9));
        assert!((eclipse_factor(14.5) - 1.0).abs() < 1e-6, "затмение закончилось");
    }
}
