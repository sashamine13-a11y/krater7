//! Настройки игры (вид): чувствительность мыши, FOV, качество теней.
//! Хранятся в krater7_settings.json рядом с .exe, применяются на лету.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// Множитель чувствительности мыши (0.4..2.4).
    pub sens: f32,
    /// Угол обзора в градусах (60..100).
    pub fov_deg: f32,
    /// Карта теней: 0 = тени выключены, иначе размер (1024/2048/4096).
    pub shadows: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { sens: 1.0, fov_deg: 70.0, shadows: 2048 }
    }
}

impl Settings {
    fn path() -> std::path::PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("krater7_settings.json")))
            .unwrap_or_else(|| std::path::PathBuf::from("krater7_settings.json"))
    }

    pub fn load() -> Settings {
        match std::fs::read_to_string(Self::path()) {
            Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            let _ = std::fs::write(Self::path(), json);
        }
    }

    pub fn fov_rad(&self) -> f32 {
        self.fov_deg.to_radians()
    }

    pub fn shadows_label(&self) -> &'static str {
        match self.shadows {
            0 => "Выкл",
            1024 => "1024 (низ)",
            4096 => "4096 (выс)",
            _ => "2048 (сред)",
        }
    }

    pub fn shadows_next(&mut self) {
        self.shadows = match self.shadows {
            0 => 1024,
            1024 => 2048,
            2048 => 4096,
            _ => 0,
        };
    }
}
