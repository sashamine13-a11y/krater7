//! Состояние корабля «Магеллан» и условия отлёта.

use serde::{Deserialize, Serialize};

pub const HULL_NEEDED: u8 = 10;
pub const FUEL_NEEDED: u16 = 40;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Ship {
    pub hull: u8,     // 0..10 заменённых панелей
    pub engine: bool, // ремкомплект установлен
    pub avionics: bool,
    pub nav: bool,    // навигационный блок
    pub fuel: u16,    // 0..40 ед.
}

impl Ship {
    pub fn hull_done(&self) -> bool {
        self.hull >= HULL_NEEDED
    }
    pub fn fuel_done(&self) -> bool {
        self.fuel >= FUEL_NEEDED
    }
    pub fn ready(&self) -> bool {
        self.hull_done() && self.engine && self.avionics && self.nav && self.fuel_done()
    }
    /// Общий процент готовности для HUD.
    pub fn progress(&self) -> f32 {
        let parts: f32 = 5.0;
        let done: f32 = self.hull as f32 / HULL_NEEDED as f32
            + self.engine as i32 as f32
            + self.avionics as i32 as f32
            + self.nav as i32 as f32
            + (self.fuel.min(FUEL_NEEDED) as f32 / FUEL_NEEDED as f32);
        done / parts * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ready_gate() {
        let s = Ship::default();
        assert!(!s.ready());
        let full = Ship {
            hull: 10,
            engine: true,
            avionics: true,
            nav: true,
            fuel: 40,
        };
        assert!(full.ready());
        let almost = Ship { fuel: 39, ..full };
        assert!(!almost.ready());
        assert!((full.progress() - 100.0).abs() < 0.01);
        assert!(s.progress() < 1.0);
    }
}
