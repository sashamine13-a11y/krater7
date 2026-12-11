//! Точки интереса и следы: посадочная ступень «Гелиос-4», разбитый ровер
//! «Атлант», три маячка связи (мигают, дают метки на компасе) и следы ног
//! на реголите. Всё спавнится относительно капсулы сессии.

use bevy::audio::{AudioPlayer, PlaybackSettings};
use bevy::prelude::*;

use crate::game::events::Snd;
use crate::game::rng::V2;
use crate::game::{Screen, Session};
use crate::view::ai::AiState;
use crate::view::props::{MatLib, MeshLib};
use crate::view::sfx::SfxLib;
use crate::view::Game;

pub const POI_COUNT: usize = 5;

#[derive(Resource, Default)]
pub struct PoiState {
    pub ready: bool,
    pub pos: Vec<V2>,
    pub labels: Vec<&'static str>,
    pub ai_lines: Vec<&'static str>,
    /// (материал огня, фаза, базовый цвет) — маячки мигают.
    pub beacon_mats: Vec<(Handle<StandardMaterial>, f32, [f32; 3])>,
    pub discovered: [bool; POI_COUNT],
    pub foot_ents: Vec<Entity>,
    pub foot_mats: Vec<Handle<StandardMaterial>>,
    pub foot_age: Vec<f32>,
    pub foot_idx: usize,
    pub acc: f32,
    pub side: bool,
    pub last_pos: Option<V2>,
}

const POI_OFFS: [(f32, f32); POI_COUNT] = [(150.0, -95.0), (-120.0, 135.0), (85.0, 165.0), (-150.0, -60.0), (25.0, -175.0)];
const POI_LABELS: [&str; POI_COUNT] = [
    "Ступень «Гелиос-4»",
    "Ровер «Атлант»",
    "Маяк «Л-1»",
    "Маяк «Л-2»",
    "Маяк «Л-3»",
];
const POI_LINES: [&str; POI_COUNT] = [
    "Зафиксирован объект: посадочная ступень «Гелиос-4», миссия 2019 года. Экипаж так и не дождался эвакуации. Включаю её маячок в память о них.",
    "Ровер «Атлант». Чёрный ящик: спуск на 31 км/ч при крене 24°. Реголит не прощает скорости.",
    "Маяк «Л-1» в сети. Ретранслятор пишет в общий канал: нас всё ещё ищут.",
    "Маяк «Л-2» в сети. Три точки опоры — уже почти дом.",
    "Маяк «Л-3» в сети. Триангуляция завершена: карту вижу чётче.",
];

/// Спавн POI и пула следов (Startup, после meshlib/matlib).
pub fn poi_world_setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    meshes_lib: Res<MeshLib>,
    mats_lib: Res<MatLib>,
    game: Res<Game>,
    mut st: ResMut<PoiState>,
) {
    let cap = game.0.capsule_pos;
    let terrain = &game.0.terrain;

    let body_mesh = meshes.add(Cylinder::new(2.2, 5.0));
    let nozzle_mesh = meshes.add(Cone::new(1.6, 1.8));
    let wheel_mesh = meshes.add(Cylinder::new(0.42, 0.3));
    let panel_mesh = meshes.add(Cuboid::new(2.2, 0.08, 1.2));
    let tip_mesh = meshes.add(Sphere::new(0.5));

    for (i, (ox, oz)) in POI_OFFS.iter().enumerate() {
        let x = cap.x + ox;
        let z = cap.z + oz;
        let h = terrain.height(x, z);
        st.pos.push(V2 { x, z });
        st.labels.push(POI_LABELS[i]);
        st.ai_lines.push(POI_LINES[i]);
        let root = commands
            .spawn(Transform::from_xyz(x, h, z))
            .id();
        match i {
            0 => {
                // Ступень: наклонённый корпус + сопло + опоры
                commands.entity(root).with_children(|p| {
                    p.spawn((
                        Mesh3d(body_mesh.clone()),
                        MeshMaterial3d(mats_lib.hull_white.clone()),
                        Transform::from_xyz(0.0, 3.1, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.30)),
                    ));
                    p.spawn((
                        Mesh3d(nozzle_mesh.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(-1.3, 1.0, 0.2)
                            .with_rotation(Quat::from_rotation_z(0.30)),
                    ));
                    for k in 0..3 {
                        let a = k as f32 / 3.0 * std::f32::consts::TAU;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(a.cos() * 2.4, 0.9, a.sin() * 2.4)
                                .with_rotation(Quat::from_rotation_y(-a)
                                    * Quat::from_rotation_x(0.5))
                                .with_scale(Vec3::new(0.3, 3.4, 0.3)),
                        ));
                    }
                });
            }
            1 => {
                // Ровер: корпус, три колеса (четвёртое отлетело), панель
                commands.entity(root).with_children(|p| {
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.rust.clone()),
                        Transform::from_xyz(0.0, 0.75, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.06))
                            .with_scale(Vec3::new(2.4, 0.9, 1.5)),
                    ));
                    for (wx, wz) in [(-0.85, 0.8), (-0.85, -0.8), (0.8, 0.8)] {
                        p.spawn((
                            Mesh3d(wheel_mesh.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(wx, 0.4, wz)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(panel_mesh.clone()),
                        MeshMaterial3d(mats_lib.solar.clone()),
                        Transform::from_xyz(-0.4, 1.35, 0.0)
                            .with_rotation(Quat::from_rotation_z(-0.55)),
                    ));
                });
            }
            _ => {
                // Маячок: мачта + мигающий огонь
                let (r, gch, b) = match i {
                    2 => (1.0, 0.25, 0.18),
                    3 => (0.25, 1.0, 0.45),
                    _ => (0.25, 0.85, 1.0),
                };
                let tip_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(r * 0.4, gch * 0.4, b * 0.4),
                    emissive: LinearRgba::rgb(r, gch, b),
                    ..default()
                });
                st.beacon_mats.push((tip_mat.clone(), i as f32 * 2.1, [r, gch, b]));
                commands.entity(root).with_children(|p| {
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(0.0, 1.2, 0.0)
                            .with_scale(Vec3::new(1.7, 2.4, 1.7)),
                    ));
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(tip_mat),
                        Transform::from_xyz(0.0, 2.55, 0.0)
                            .with_scale(Vec3::splat(0.36)),
                    ));
                });
            }
        }
    }

    // Пул следов: 64 подошвы, циклическая перезапись
    for _ in 0..64 {
        let m = materials.add(StandardMaterial {
            base_color: Color::srgba(0.15, 0.14, 0.13, 0.0),
            perceptual_roughness: 1.0,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(meshes_lib.plate.clone()),
                MeshMaterial3d(m.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
            ))
            .id();
        st.foot_ents.push(e);
        st.foot_mats.push(m);
        st.foot_age.push(0.0);
    }
    st.ready = true;
}

/// Обновление POI: мигание маячков, обнаружение, затухание следов.
#[allow(clippy::type_complexity)]
pub fn poi_update(
    game: Res<Game>,
    time: Res<Time>,
    mut st: ResMut<PoiState>,
    mut ai: ResMut<AiState>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    sfx: Res<SfxLib>,
    mut commands: Commands,
    mut q_vis: Query<&mut Visibility>,
) {
    if !st.ready || !matches!(game.0.screen, Screen::Play) {
        return;
    }
    let g = &game.0;
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let p = V2 { x: g.player.pos.x, z: g.player.pos.z };

    // Маячки
    for (m, ph, base) in &st.beacon_mats {
        if let Some(mm) = mats.get_mut(m) {
            let b = (t * 2.4 + ph).sin().max(0.0);
            let k = 0.35 + 3.2 * b * b;
            mm.emissive = LinearRgba::rgb(base[0] * k, base[1] * k, base[2] * k);
        }
    }

    // Обнаружение
    for i in 0..POI_COUNT {
        if !st.discovered[i] && p.dist(&st.pos[i]) < 18.0 {
            st.discovered[i] = true;
            crate::view::ai::say(&mut ai, t, "poi", 1.0, st.ai_lines[i]);
            if let Some(h) = sfx.map.get(&Snd::Beep) {
                commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::ONCE));
            }
        }
    }

    // Следы: затухание
    for i in 0..st.foot_ents.len() {
        if st.foot_age[i] > 0.0 {
            st.foot_age[i] = (st.foot_age[i] - dt).max(0.0);
            let a = st.foot_age[i] / 120.0 * 0.55;
            if let Some(m) = mats.get_mut(&st.foot_mats[i]) {
                m.base_color = Color::srgba(0.15, 0.14, 0.13, a);
            }
            if st.foot_age[i] <= 0.0 {
                if let Ok(mut v) = q_vis.get_mut(st.foot_ents[i]) {
                    *v = Visibility::Hidden;
                }
            }
        }
    }
}

/// Шаги: звук подошвы + отпечаток на реголите (альтернативные ноги).
#[allow(clippy::type_complexity)]
pub fn gait_update(
    game: Res<Game>,
    mut st: ResMut<PoiState>,
    mut q_t: Query<&mut Transform>,
    mut q_vis: Query<&mut Visibility>,
    sfx: Res<SfxLib>,
    mut commands: Commands,
) {
    if !st.ready || !matches!(game.0.screen, Screen::Play) {
        return;
    }
    let g = &game.0;
    if g.sleeping || !g.player.on_ground {
        st.last_pos = None;
        return;
    }
    let cur = V2 { x: g.player.pos.x, z: g.player.pos.z };
    let Some(prev) = st.last_pos else {
        st.last_pos = Some(cur);
        return;
    };
    st.acc += cur.dist(&prev);
    st.last_pos = Some(cur);
    if st.acc < 0.95 {
        return;
    }
    st.acc = 0.0;
    st.side = !st.side;

    if let Some(h) = sfx.map.get(&Snd::Foot) {
        commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::ONCE));
    }

    let i = st.foot_idx;
    st.foot_idx = (st.foot_idx + 1) % st.foot_ents.len();
    let yaw = g.player.yaw;
    let fx = -yaw.sin();
    let fz = -yaw.cos();
    let sgn = if st.side { 1.0 } else { -1.0 };
    let x = cur.x - fx * 0.45 + (-fz) * 0.14 * sgn;
    let z = cur.z - fz * 0.45 + fx * 0.14 * sgn;
    let y = g.terrain.height(x, z) + 0.03;
    if let Ok(mut tr) = q_t.get_mut(st.foot_ents[i]) {
        tr.translation = Vec3::new(x, y, z);
        tr.rotation = Quat::from_euler(EulerRot::YXZ, yaw, 0.0, 0.0);
        tr.scale = Vec3::new(0.13, 0.25, 0.26);
    }
    st.foot_age[i] = 120.0;
    if let Ok(mut v) = q_vis.get_mut(st.foot_ents[i]) {
        *v = Visibility::Visible;
    }
}

/// Строки меток POI для компаса (маячки видны всегда, объекты — после
/// обнаружения).
pub fn marker_lines(g: &Session, st: &PoiState) -> String {
    if !st.ready {
        return String::new();
    }
    let mut s = String::new();
    let p = g.player.pos.xz();
    for i in 0..POI_COUNT {
        if st.discovered[i] || i >= 2 {
            let d = p.dist(&st.pos[i]) as u32;
            s.push_str(&format!("◈ {} — {} м\n", st.labels[i], d));
        }
    }
    s
}
