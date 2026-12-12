//! Опасности: пылевые бури и метеоритные потоки.
//! Ночной мороз обрабатывается в survival.rs (температурная кривая).

use serde::{Deserialize, Serialize};
use super::rng::{Rng, V2};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hazards {
    pub rng: Rng,
    // Пылевая буря
    pub next_storm: f32,
    pub storm_left: f32,
    // Метеоритный поток
    pub next_meteor: f32,
    pub warn_left: f32,
    pub barrage_left: f32,
    pub next_impact: f32,
    /// Бонус времени предупреждения (лор «АТ-11»).
    #[serde(skip)]
    pub warn_bonus: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub x: f32,
    pub z: f32,
    /// Радиус поражения, м.
    pub radius: f32,
    pub damage: f32,
}

impl Hazards {
    pub fn new(now: f32) -> Hazards {
        let mut rng = Rng::new(0x0812_3456_9ABC_DEF0);
        let next_storm = now + rng.range(520.0, 1000.0);
        let next_meteor = now + rng.range(950.0, 1900.0);
        Hazards {
            rng,
            next_storm,
            storm_left: 0.0,
            next_meteor,
            warn_left: 0.0,
            barrage_left: 0.0,
            next_impact: 0.0,
            warn_bonus: 0.0,
        }
    }

    pub fn storm_active(&self) -> bool {
        self.storm_left > 0.0
    }

    pub fn meteor_warning(&self) -> bool {
        self.warn_left > 0.0
    }

    pub fn meteor_barrage(&self) -> bool {
        self.barrage_left > 0.0
    }

    /// Шаг симуляции. Пушит события (тосты/звуки) в out, возвращает удары метеоритов.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        dt: f32,
        now: f32,
        player: V2,
        #[allow(unused_variables)]
        no_damage: bool,
        out: &mut Vec<super::events::SEvent>,
    ) -> Vec<Impact> {
        let mut impacts = Vec::new();

        // Пылевая буря
        if self.storm_active() {
            self.storm_left -= dt;
            if self.storm_left <= 0.0 {
                self.storm_left = 0.0;
                self.next_storm = now + self.rng.range(640.0, 1300.0);
                out.push(super::events::SEvent::Toast("Буря стихла.".into()));
            }
        } else if now >= self.next_storm {
            self.storm_left = self.rng.range(180.0, 480.0);
            out.push(super::events::SEvent::Warning(
                "ПЫЛЕВАЯ БУРЯ: видимость падает, фильтр жжёт O2".into(),
            ));
            out.push(super::events::SEvent::Sound(super::events::Snd::Alarm));
        }

        // Метеоритный поток
        if self.meteor_barrage() {
            self.barrage_left -= dt;
            self.next_impact -= dt;
            if self.next_impact <= 0.0 {
                self.next_impact = self.rng.range(3.5, 8.5);
                let ang = self.rng.range(0.0, std::f32::consts::TAU);
                let d = self.rng.range(110.0, 480.0);
                impacts.push(Impact {
                    x: player.x + ang.cos() * d,
                    z: player.z + ang.sin() * d,
                    radius: 12.0,
                    damage: 55.0,
                });
            }
            if self.barrage_left <= 0.0 {
                self.barrage_left = 0.0;
                self.next_meteor = now + self.rng.range(1000.0, 2000.0);
                out.push(super::events::SEvent::Toast("Метеоритный поток прошёл.".into()));
            }
        } else if self.meteor_warning() {
            self.warn_left -= dt;
            if self.warn_left <= 0.0 {
                self.warn_left = 0.0;
                self.barrage_left = 95.0;
                self.next_impact = 1.5;
                out.push(super::events::SEvent::Warning(
                    "УДАРЫ! Ищите укрытие — капсула безопасна".into(),
                ));
                out.push(super::events::SEvent::Sound(super::events::Snd::Alarm));
            }
        } else if now >= self.next_meteor {
            self.warn_left = 50.0 + self.warn_bonus;
            out.push(super::events::SEvent::Warning(
                "ПРЕДУПРЕЖДЕНИЕ: метеорный поток через минуту".into(),
            ));
            out.push(super::events::SEvent::Sound(super::events::Snd::Alarm));
        }

        impacts
    }
}
