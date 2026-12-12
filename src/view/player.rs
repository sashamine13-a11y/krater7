//! Игрок: сбор ввода, продвижение сессии, камера от первого лица, курсор.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};

use crate::game::rng::V2;
use crate::game::{Screen, Session};
use crate::view::Game;

/// Метка главной камеры.
#[derive(Component)]
pub struct MainCamera;

/// DEV: свободная камера (F7) — полёт без влияния на сессию.
#[derive(Resource)]
pub struct Freecam {
    pub on: bool,
    pub pos: Option<Vec3>,
    pub yaw: f32,
    pub pitch: f32,
}
impl Default for Freecam {
    fn default() -> Self {
        Freecam { on: false, pos: None, yaw: 0.0, pitch: 0.0 }
    }
}

/// Базовая чувствительность мыши (масштабируется в настройках).
const MOUSE_SENS: f32 = 0.0023;
pub const BASE_FOV: f32 = 1.22; // ~70°

/// Сбор ввода -> сессия -> тик.
pub fn input_and_tick(
    mut game: ResMut<Game>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_btn: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    settings: Res<crate::view::settings::Settings>,
    mut freecam: ResMut<Freecam>,
    mut photo: ResMut<crate::view::ui::PhotoMode>,
    mut fps: ResMut<crate::view::ui::FpsMeter>,
) {
    let dt = time.delta_secs();
    let g = &mut game.0;
    let playing = matches!(g.screen, Screen::Play);

    // Мышь: только в игре
    if playing && !g.pause_open && !g.settings_open && g.reading.is_none() && !g.inv_open && !g.craft_open && !g.build_open {
        let sens = MOUSE_SENS * settings.sens;
        g.input.yaw_delta = -mouse.delta.x * sens;
        g.input.pitch_delta = -mouse.delta.y * sens;
        g.player.yaw += g.input.yaw_delta;
        g.player.pitch = (g.player.pitch + g.input.pitch_delta).clamp(-1.45, 1.45);
    }

    // Движение
    let mut mv = V2::default();
    if keys.pressed(KeyCode::KeyW) {
        mv.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        mv.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        mv.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        mv.x += 1.0;
    }
    g.input.move_v = mv;
    g.input.run = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    g.input.jump = keys.just_pressed(KeyCode::Space);
    g.input.hold_e = (keys.pressed(KeyCode::KeyE) || mouse_btn.pressed(MouseButton::Left)) && playing;

    // Нажатие E
    if playing && (keys.just_pressed(KeyCode::KeyE) || mouse_btn.just_pressed(MouseButton::Left)) {
        g.on_press_e();
    }

    // Интерфейс
    if keys.just_pressed(KeyCode::Escape) {
        if g.map_open {
            g.toggle_map();
        } else if g.reading.is_some() {
            g.lore_close();
        } else if g.settings_open {
            g.settings_open = false; // назад в паузу
            g.pause_open = true;
        } else if g.build_mode.is_some() {
            g.cancel_build();
        } else {
            g.toggle_pause();
        }
    }
    if playing && keys.just_pressed(KeyCode::Tab) {
        g.toggle_inventory();
    }
    if playing && keys.just_pressed(KeyCode::KeyC) {
        g.toggle_craft();
    }
    if playing && keys.just_pressed(KeyCode::KeyB) {
        g.toggle_build();
    }
    if playing && keys.just_pressed(KeyCode::KeyM) {
        g.toggle_map();
    }
    // DEV: F6 — телепорт по вехам карты (проверка секторов)
    if playing && keys.just_pressed(KeyCode::F6) {
        const WP: [(f32, f32); 9] = [
            (820.0, -540.0),
            (500.0, -170.0),
            (700.0, 150.0),
            (1330.0, -430.0),
            (640.0, 770.0),
            (-500.0, 830.0),
            (-1150.0, 250.0),
            (-650.0, 620.0),
            (430.0, -780.0),
        ];
        g.dev_tp = (g.dev_tp + 1) % WP.len() as u8;
        let (x, z) = WP[g.dev_tp as usize];
        g.dbg_teleport(x, z);
        g.events
            .push(crate::game::events::SEvent::Toast(format!("DEV: веха {}", g.dev_tp)));
    }
    // DEV: F7 — freecam, F8 — photo mode (чистый кадр), F3 — FPS
    if keys.just_pressed(KeyCode::F7) {
        freecam.on = !freecam.on;
        if freecam.on {
            let e = g.eye_pos();
            freecam.pos = Some(Vec3::new(e.x, e.y, e.z));
            freecam.yaw = g.player.yaw;
            freecam.pitch = g.player.pitch;
            g.events.push(crate::game::events::SEvent::Toast("DEV: freecam ON (F7)".into()));
        } else {
            g.events.push(crate::game::events::SEvent::Toast("DEV: freecam OFF".into()));
        }
    }
    if keys.just_pressed(KeyCode::F8) {
        photo.0 = !photo.0;
        g.events.push(crate::game::events::SEvent::Toast(if photo.0 {
            "Photo mode: HUD скрыт (F8)".into()
        } else {
            "Photo mode: выкл".into()
        }));
    }
    if keys.just_pressed(KeyCode::F3) {
        fps.show = !fps.show;
    }
    if keys.just_pressed(KeyCode::F5) {
        match g.save_json() {
            Ok(json) => match save_to_file(&json) {
                Ok(()) => g.events.push(crate::game::events::SEvent::Toast("Игра сохранена.".into())),
                Err(e) => g.events.push(crate::game::events::SEvent::Toast(format!("Ошибка сохранения: {e}"))),
            },
            Err(e) => g.events.push(crate::game::events::SEvent::Toast(format!("Ошибка: {e}"))),
        }
    }
    if keys.just_pressed(KeyCode::F9) {
        match load_from_file() {
            Ok(json) => match Session::load_json(&json) {
                Ok(s) => {
                    *g = s;
                    g.events.push(crate::game::events::SEvent::Toast("Игра загружена.".into()));
                }
                Err(e) => g.events.push(crate::game::events::SEvent::Toast(format!("Сбой загрузки: {e}"))),
            },
            Err(e) => g.events.push(crate::game::events::SEvent::Toast(format!("Нет сейва: {e}"))),
        }
    }

    // Экранные клавиши
    match g.screen {
        Screen::Intro { .. } => {
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) || mouse_btn.just_pressed(MouseButton::Left) {
                g.skip_intro();
            }
        }
        Screen::Dead { .. } => {
            if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
                g.respawn_confirm();
            }
        }
        Screen::Win { .. } => {
            if keys.just_pressed(KeyCode::Enter) {
                g.to_menu();
            }
        }
        _ => {}
    }

    // Freecam: мышь и WASD двигают камеру, а не игрока
    if freecam.on && playing {
        freecam.yaw -= mouse.delta.x * MOUSE_SENS * settings.sens;
        freecam.pitch = (freecam.pitch - mouse.delta.y * MOUSE_SENS * settings.sens).clamp(-1.45, 1.45);
        let fwd = Vec3::new(
            -freecam.yaw.sin() * freecam.pitch.cos(),
            freecam.pitch.sin(),
            -freecam.yaw.cos() * freecam.pitch.cos(),
        );
        let right = Vec3::new(freecam.yaw.cos(), 0.0, -freecam.yaw.sin());
        let mut mv = Vec3::ZERO;
        if keys.pressed(KeyCode::KeyW) { mv += fwd; }
        if keys.pressed(KeyCode::KeyS) { mv -= fwd; }
        if keys.pressed(KeyCode::KeyD) { mv += right; }
        if keys.pressed(KeyCode::KeyA) { mv -= right; }
        if keys.pressed(KeyCode::Space) { mv += Vec3::Y; }
        if keys.pressed(KeyCode::KeyC) { mv -= Vec3::Y; }
        let sp = if keys.pressed(KeyCode::ShiftLeft) { 42.0 } else { 16.0 };
        if let Some(pos) = freecam.pos.as_mut() {
            *pos += mv * sp * dt;
        }
        // сессия стоит на месте
        g.input.move_v = V2::default();
    }

    // Направление взгляда (та же конвенция, что в ядре)
    let cy = g.player.yaw.cos();
    let sy = g.player.yaw.sin();
    let cp = g.player.pitch.cos();
    let sp = g.player.pitch.sin();
    g.input.cam_fwd = crate::game::rng::V3::new(-sy * cp, sp, -cy * cp).norm();

    g.tick(dt);
}

fn save_path() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")).join("krater7_save.json")
}

pub fn save_to_file(json: &str) -> Result<(), String> {
    std::fs::write(save_path(), json).map_err(|e| e.to_string())
}

pub fn load_from_file() -> Result<String, String> {
    std::fs::read_to_string(save_path()).map_err(|e| e.to_string())
}

pub fn save_file_exists() -> bool {
    save_path().exists()
}

/// Камера: FPS в игре, орбита в меню/интро, подъём при запуске.
pub fn camera_update(
    game: Res<Game>,
    mut q: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
    mut qcur: Query<&mut Window, With<PrimaryWindow>>,
    time: Res<Time>,
    settings: Res<crate::view::settings::Settings>,
    freecam: Res<Freecam>,
) {
    let g = &game.0;
    let Ok((mut tr, mut proj)) = q.single_mut() else {
        return;
    };
    if let Projection::Perspective(p) = proj.as_mut() {
        // Спринт: лёгкий FOV-kick +6° — ощущение разгона
        let kick = if game.0.input.run && game.0.input.move_v.len() > 0.7 {
            6.0f32.to_radians()
        } else {
            0.0
        };
        p.fov = settings.fov_rad() + kick;
    }
    let t = time.elapsed_secs();

    // Freecam: позиция и ориентация камеры из состояния freecam
    if freecam.on {
        if let Some(pos) = freecam.pos {
            tr.translation = pos;
            tr.rotation = Quat::from_euler(EulerRot::YXZ, freecam.yaw, freecam.pitch, 0.0);
        }
        return;
    }
    match g.screen {
        Screen::Menu => {
            let ang = t * 0.14;
            let c = g.capsule_pos;
            let h = g.terrain.height(c.x, c.z);
            tr.translation = Vec3::new(c.x + ang.cos() * 34.0, h + 14.0, c.z + ang.sin() * 34.0);
            tr.look_at(Vec3::new(c.x, h + 3.0, c.z), Vec3::Y);
        }
        Screen::Intro { t: it } => {
            let ang = t * 0.14;
            let c = g.capsule_pos;
            let h = g.terrain.height(c.x, c.z);
            let r = 34.0 + it * 0.8;
            tr.translation = Vec3::new(c.x + ang.cos() * r, h + 14.0 + it * 0.35, c.z + ang.sin() * r);
            // Последние ~12 секунд интро камера поднимает взгляд на планету Ардан
            // над валом кратера — «субнаутический» кадр: ты жив, а в небе планета.
            let lift = ((it - 10.0) / 12.0).clamp(0.0, 1.0);
            let target = if lift > 0.0 {
                let base = Vec3::new(c.x, h + 3.0, c.z);
                let pd = g.planet_dir();
                let sky = base + Vec3::new(pd.x, pd.y, pd.z) * 800.0;
                base.lerp(sky, lift)
            } else {
                Vec3::new(c.x, h + 3.0, c.z)
            };
            tr.look_at(target, Vec3::Y);
        }
        Screen::Launch { t: lt } => {
            let hull = g.hull_pos;
            let h = g.terrain.height(hull.x, hull.z);
            let rise = (lt * lt * 9.0).min(1500.0);
            let shk = ((6.0 - lt).max(0.0) * 0.25 + 0.1) * g.shake.max(0.4);
            tr.translation = Vec3::new(
                hull.x + 26.0 + jitter(t, 1.0) * shk,
                h + 5.0 + rise + jitter(t, 2.0) * shk,
                hull.z + 12.0,
            );
            tr.look_at(
                Vec3::new(hull.x, h + 30.0 + rise * 1.2, hull.z),
                Vec3::Y,
            );
        }
        Screen::Win { t: wt } => {
            let hull = g.hull_pos;
            let h = g.terrain.height(hull.x, hull.z);
            let pd = g.planet_dir();
            tr.translation = Vec3::new(hull.x + 8.0, h + 500.0 + wt * 8.0, hull.z - 20.0);
            let look = Vec3::new(hull.x, h + 600.0, hull.z - 200.0) + Vec3::new(pd.x, pd.y, pd.z) * 3000.0;
            tr.look_at(look, Vec3::Y);
        }
        Screen::Play | Screen::Dead { .. } => {
            let eye = g.eye_pos();
            let shk = g.shake;
            tr.translation = Vec3::new(
                eye.x + jitter(t, 3.0) * 0.14 * shk,
                eye.y + jitter(t, 5.0) * 0.1 * shk,
                eye.z + jitter(t, 4.0) * 0.12 * shk,
            );
            tr.rotation = Quat::from_euler(EulerRot::YXZ, g.player.yaw, g.player.pitch, 0.0);
        }
    }

    // Курсор: захват в игре без оверлеев
    if let Ok(mut win) = qcur.single_mut() {
        let cur = &mut win.cursor_options;
        let locked = matches!(g.screen, Screen::Play)
            && !g.pause_open
            && !g.settings_open
            && g.reading.is_none()
            && !g.inv_open
            && !g.craft_open
            && !g.build_open
            && g.build_mode.is_none();
        let want = if locked {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        if cur.grab_mode != want {
            cur.grab_mode = want;
        }
        let vis = !locked;
        if cur.visible != vis {
            cur.visible = vis;
        }
    }
}

/// Быстрый детерминированный джиттер для тряски.
fn jitter(t: f32, k: f32) -> f32 {
    (t * 47.0 * k).sin() * 0.6 + (t * 31.0 * k).sin() * 0.4
}
