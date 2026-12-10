//! События сессии для визуального слоя (тосты, звуки, эффекты).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Snd {
    Click,
    Pickup,
    Craft,
    Place,
    MineHit,
    Alarm,
    Beep,
    Thud,
    Damage,
    Read,
    Launch,
    Refill,
}

#[derive(Clone, Debug)]
pub enum SEvent {
    Toast(String),
    Warning(String),
    Sound(Snd),
    LoreOpen(usize),
    /// Удар метеорита: позиция и «сила» для визуального эффекта.
    Impact { x: f32, z: f32, power: f32 },
    Shake(f32),
    Death,
    LaunchGo,
    WinShow,
}
