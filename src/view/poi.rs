//! Сет-писы единой карты и следы: посадочная площадка М-9, башня АТ-11,
//! Купол Колумба, Кладбище Спутников, гейзеры, трасса падения «Магеллана»,
//! ступень «Гелиос-4», ровер «Атлант», маячки и следы ног на реголите.
//! Координаты абсолютные — авторская карта, не привязана к капсуле.

use bevy::audio::{AudioPlayer, PlaybackSettings};
use bevy::prelude::*;

use crate::game::events::Snd;
use crate::game::rng::V2;
use crate::game::{Screen, Session};
use crate::view::ai::AiState;
use crate::view::props::{MatLib, MeshLib};
use crate::view::sfx::SfxLib;
use crate::view::Game;

pub const POI_COUNT: usize = 8;

#[derive(Resource, Default)]
pub struct PoiState {
    pub ready: bool,
    pub pos: Vec<V2>,
    pub labels: Vec<&'static str>,
    pub ai_lines: Vec<&'static str>,
    /// (материал огня, фаза, базовый цвет) — маячки и башня мигают.
    pub beacon_mats: Vec<(Handle<StandardMaterial>, f32, [f32; 3])>,
    /// (сущность, материал, фаза) — пар над гейзерами.
    pub steam: Vec<(Entity, Handle<StandardMaterial>, f32)>,
    pub discovered: [bool; POI_COUNT],
    pub foot_ents: Vec<Entity>,
    pub foot_mats: Vec<Handle<StandardMaterial>>,
    pub foot_age: Vec<f32>,
    pub foot_idx: usize,
    pub acc: f32,
    pub side: bool,
    pub last_pos: Option<V2>,
}

/// Точки интереса: 0..4 — открываются при подходе, 5..7 — маячки видны всегда.
const POI_POS: [(f32, f32); POI_COUNT] = [
    (-1120.0, 270.0),
    (620.0, 760.0),
    (-500.0, 830.0),
    (-1150.0, 250.0),
    (1320.0, -420.0),
    (560.0, -190.0),
    (600.0, 700.0),
    (-520.0, 760.0),
];
const POI_LABELS: [&str; POI_COUNT] = [
    "Ступень «Гелиос-4»",
    "Ровер «Атлант»",
    "Башня АТ-11",
    "Купол Колумб",
    "Кладбище Спутников",
    "Маяк «Каньон»",
    "Маяк «Дюны»",
    "Маяк «Ледник»",
];
const POI_LINES: [&str; POI_COUNT] = [
    "Зафиксирован объект: посадочная ступень «Гелиос-4», миссия 2019 года. Экипаж так и не дождался эвакуации. Включаю её маячок в память о них.",
    "Ровер «Атлант», застрял в дюнах. Чёрный ящик: спуск на 31 км/ч при крене 24°. Реголит не прощает скорости.",
    "Башня АТ-11, высота 55 метров. Самое высокое сооружение на спутнике. Антенна ещё передаёт пеленги — двадцать лет подряд.",
    "Купол Колумб. Колония на двенадцать душ, прожила восемь месяцев. Записей об эвакуации нет. Отмечаю как мемориал.",
    "Кладбище Спутников. Шесть аппаратов в радиусе ста метров — орбитальный дрейф стягивал их сюда, как в воронку.",
    "Маяк «Каньон» активен. Отметка у входа в Рарог: под обрывом спокойно даже в метеорный поток.",
    "Маяк «Дюны» активен. Отметка над перевалом: за грядой начинается дрейф песка.",
    "Маяк «Ледник» активен. Отметка над шельфом: лёд — в тени кратеров, ищите блеск стекла.",
];

/// Абсолютные координаты декораций вне списка POI.
const PAD_POS: (f32, f32) = (820.0, -540.0); // площадка М-9 (спавн)
const GEYSER_VENTS: [(f32, f32); 4] = crate::game::gen::GEYSER_VENTS;
const CARGO_TRAIL: [(f32, f32); 4] = [(330.0, -35.0), (365.0, -28.0), (400.0, -22.0), (430.0, -24.0)];

/// Спавн сет-писов и пула следов (Startup, после meshlib/matlib).
#[allow(clippy::too_many_arguments)]
pub fn poi_world_setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    meshes_lib: Res<MeshLib>,
    mats_lib: Res<MatLib>,
    game: Res<Game>,
    mut st: ResMut<PoiState>,
) {
    let terrain = &game.0.terrain;

    let body_mesh = meshes.add(Cylinder::new(2.2, 5.0));
    let nozzle_mesh = meshes.add(Cone::new(1.6, 1.8));
    let wheel_mesh = meshes.add(Cylinder::new(0.42, 0.3));
    let panel_mesh = meshes.add(Cuboid::new(2.2, 0.08, 1.2));
    let tip_mesh = meshes.add(Sphere::new(0.5));
    let vent_mesh = meshes.add(Cone::new(2.5, 3.0));
    let pod_mesh = meshes.add(Cylinder::new(1.1, 3.2));
    let scorch_mesh = meshes.add(Cuboid::new(1.0, 0.08, 1.0));

    // ---------- Точки интереса ----------
    for (i, (x, z)) in POI_POS.iter().enumerate() {
        let h = terrain.height(*x, *z);
        st.pos.push(V2 { x: *x, z: *z });
        st.labels.push(POI_LABELS[i]);
        st.ai_lines.push(POI_LINES[i]);
        let root = commands.spawn(Transform::from_xyz(*x, h, *z)).id();
        match i {
            0 => {
                // Ступень «Гелиос-4»: наклонённый корпус + сопло + опоры + лестница
                commands.entity(root).with_children(|p| {
                    // стремянка: поручни + 4 ступени
                    for wz in [-0.5f32, 0.5] {
                        p.spawn((
                            Mesh3d(meshes_lib.cyl_thin.clone()),
                            MeshMaterial3d(mats_lib.antenna.clone()),
                            Transform::from_xyz(2.0, 2.2, wz)
                                .with_rotation(Quat::from_rotation_z(0.6))
                                .with_scale(Vec3::new(1.0, 5.4, 1.0)),
                        ));
                    }
                    for i in 0..4 {
                        let t = (i as f32 + 1.0) / 5.0;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(2.0 - t * 1.7, 0.9 + t * 2.6, 0.0)
                                .with_scale(Vec3::new(0.09, 0.07, 1.1)),
                        ));
                    }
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
                    // юбка теплозащиты у основания + жаровой след сопла
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.rust.clone()),
                        Transform::from_xyz(-0.5, 0.28, 0.1)
                            .with_rotation(Quat::from_rotation_z(0.30))
                            .with_scale(Vec3::new(2.9, 0.18, 2.9)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.scar.clone()),
                        Transform::from_xyz(-1.75, 0.06, 0.28)
                            .with_scale(Vec3::new(1.7, 0.05, 1.7)),
                    ));
                    for k in 0..3 {
                        let a = k as f32 / 3.0 * std::f32::consts::TAU;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(a.cos() * 2.4, 0.9, a.sin() * 2.4)
                                .with_rotation(
                                    Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.5),
                                )
                                .with_scale(Vec3::new(0.3, 3.4, 0.3)),
                        ));
                        // контактный диск опоры: плита в реголите
                        p.spawn((
                            Mesh3d(meshes_lib.cyl.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(a.cos() * 3.1, 0.07, a.sin() * 3.1)
                                .with_scale(Vec3::new(2.0, 0.05, 2.0)),
                        ));
                        // башмак опоры с шарниром: сфера-колено + нижняя стойка
                        p.spawn((
                            Mesh3d(meshes_lib.sphere.clone()),
                            MeshMaterial3d(mats_lib.metal_light.clone()),
                            Transform::from_xyz(a.cos() * 2.4, 2.6, a.sin() * 2.4)
                                .with_scale(Vec3::splat(0.22)),
                        ));
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(a.cos() * 2.75, 1.35, a.sin() * 2.75)
                                .with_rotation(Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.42))
                                .with_scale(Vec3::new(0.14, 2.6, 0.14)),
                        ));
                        // амортизатор-цилиндр параллельно стойке
                        p.spawn((
                            Mesh3d(meshes_lib.cyl_thin.clone()),
                            MeshMaterial3d(mats_lib.antenna.clone()),
                            Transform::from_xyz(a.cos() * 2.15, 1.55, a.sin() * 2.15)
                                .with_rotation(Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.55))
                                .with_scale(Vec3::new(1.0, 1.6, 1.0)),
                        ));
                    }
                    // остекление кабины: тёмное кольцо-пояс
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.glass.clone()),
                        Transform::from_xyz(0.0, 4.4, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.30))
                            .with_scale(Vec3::new(2.06, 0.5, 2.06)),
                    ));
                    // верхний стыковой пояс + штырь антенны
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.metal_light.clone()),
                        Transform::from_xyz(0.0, 5.35, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.30))
                            .with_scale(Vec3::new(2.05, 0.14, 2.05)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(0.9, 5.9, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.30))
                            .with_scale(Vec3::new(1.0, 1.3, 1.0)),
                    ));
                    // 4 блока РДУ по поясу
                    for k in 0..4 {
                        let a2 = k as f32 / 4.0 * std::f32::consts::TAU + 0.4;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(a2.cos() * 1.85, 3.3, a2.sin() * 1.85)
                                .with_rotation(Quat::from_rotation_y(-a2))
                                .with_scale(Vec3::new(0.3, 0.3, 0.45)),
                        ));
                    }
                    // Мемориал: стела + каирн из пяти камней
                    p.spawn((
                        Mesh3d(meshes_lib.plaque.clone()),
                        MeshMaterial3d(mats_lib.metal_light.clone()),
                        Transform::from_xyz(-4.2, 0.6, -3.6)
                            .with_rotation(Quat::from_rotation_y(0.8)),
                    ));
                    for (kx, kz, ks) in [
                        (-5.2f32, -4.6f32, 0.5f32), (-5.0, -3.6, 0.35), (-4.6, -4.9, 0.3),
                        (-4.5, -4.1, 0.22), (-5.4, -4.1, 0.18),
                    ] {
                        p.spawn((
                            Mesh3d(meshes_lib.rock4.clone()),
                            MeshMaterial3d(mats_lib.rock.clone()),
                            Transform::from_xyz(kx, ks * 0.5, kz).with_scale(Vec3::splat(ks)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.pillar.clone()),
                        Transform::from_xyz(0.0, 110.0, 0.0).with_scale(Vec3::new(3.0, 220.0, 3.0)),
                    ));
                });
            }
            1 => {
                // Ровер «Атлант»: рама, кабина-куб, 4 колеса с протектором,
                // палуба солнечных панелей с рамкой, мачта с фарой
                commands.entity(root).with_children(|p| {
                    // колеи: три тёмных полосы дугой по дюнам
                    for (i, tk) in [(-0.62f32, 0.02f32), (0.62, 0.02), (0.0, -0.02)].iter().enumerate() {
                        let k = i as f32;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.carbon.clone()),
                            Transform::from_xyz(14.0 + k * 1.5, 0.06 + tk.1, -3.0 + k * 4.0)
                                .with_rotation(Quat::from_rotation_y(-0.5 + k * 0.22))
                                .with_scale(Vec3::new(26.0, 0.05, 0.55)),
                        ));
                    }
                    // трасса падения «Магеллана»: линия мелких осколков
                    for (dx, dz, s2) in [
                        (6.0f32, 5.0f32, 0.5f32), (9.0, 7.5, 0.7), (13.0, 6.0, 0.45),
                        (17.0, 9.5, 0.8), (22.0, 8.0, 0.5), (27.0, 11.0, 0.6),
                        (31.0, 10.0, 0.45), (36.0, 13.0, 0.7), (41.0, 12.0, 0.5),
                        (46.0, 15.5, 0.6), (52.0, 14.0, 0.75), (58.0, 17.0, 0.55),
                    ] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.carbon.clone()),
                            Transform::from_xyz(dx, 0.25 * s2, dz)
                                .with_rotation(Quat::from_rotation_y(dx * 1.7) * Quat::from_rotation_z(0.4))
                                .with_scale(Vec3::new(s2, s2 * 0.6, s2 * 1.4)),
                        ));
                    }
                    // рама: две лонжерона + поперечины
                    for wz in [-0.52f32, 0.52] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(0.0, 0.55, wz).with_scale(Vec3::new(2.9, 0.2, 0.18)),
                        ));
                    }
                    // корпус с креном в дюне
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.rust.clone()),
                        Transform::from_xyz(0.0, 0.95, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.10))
                            .with_scale(Vec3::new(2.4, 0.7, 1.3)),
                    ));
                    // кабина с остеклением
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.hull_white.clone()),
                        Transform::from_xyz(0.55, 1.55, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.10))
                            .with_scale(Vec3::new(1.0, 0.7, 1.05)),
                    ));
                    // мачта-антенна со штырём + багажная рама на корпусе
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(0.25, 2.25, -0.5)
                            .with_rotation(Quat::from_rotation_z(-0.18))
                            .with_scale(Vec3::new(1.0, 1.5, 1.0)),
                    ));
                    for wz in [-0.35f32, 0.0, 0.35] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(-0.6, 1.42, wz).with_scale(Vec3::new(1.7, 0.06, 0.09)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.pillar.clone()),
                        Transform::from_xyz(0.0, 110.0, 0.0).with_scale(Vec3::new(3.0, 220.0, 3.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.glass.clone()),
                        Transform::from_xyz(1.06, 1.58, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.10))
                            .with_scale(Vec3::new(0.06, 0.5, 0.9)),
                    ));
                    // 4 колеса: обод + 3 протекторных кольца
                    for (wx, wz) in [(-1.05, 0.62), (-1.05, -0.62), (1.0, 0.62), (1.0, -0.62)] {
                        p.spawn((
                            Mesh3d(wheel_mesh.clone()),
                            MeshMaterial3d(mats_lib.rubber.clone()),
                            Transform::from_xyz(wx, 0.42, wz)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                        ));
                        for (ts, tw) in [(1.9, 0.30), (2.06, 0.05), (2.16, 0.05)] {
                            p.spawn((
                                Mesh3d(meshes_lib.cyl.clone()),
                                MeshMaterial3d(if tw > 0.1 { mats_lib.metal_light.clone() } else { mats_lib.metal_dark.clone() }),
                                Transform::from_xyz(wx, 0.42, wz)
                                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                                    .with_scale(Vec3::new(ts, tw, ts)),
                            ));
                        }
                    }
                    // подвеска: рычаги от рамы к ступицам всех колёс
                    for (wx, wz) in [(-1.05f32, 0.62f32), (-1.05, -0.62), (1.0, 0.62), (1.0, -0.62)] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(wx * 0.97, 0.52, wz * 0.9)
                                .with_rotation(Quat::from_rotation_y(1.57) * Quat::from_rotation_z(0.1))
                                .with_scale(Vec3::new(0.34, 0.07, 0.07)),
                        ));
                    }
                    // кормовой манипулятор с буром
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(-1.5, 1.05, 0.0)
                            .with_rotation(Quat::from_rotation_y(0.3) * Quat::from_rotation_z(0.7))
                            .with_scale(Vec3::new(1.0, 1.0, 1.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.sphere.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(-1.72, 0.78, 0.1).with_scale(Vec3::splat(0.13)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(-1.8, 0.42, 0.12)
                            .with_rotation(Quat::from_rotation_z(0.9))
                            .with_scale(Vec3::new(0.09, 0.7, 0.09)),
                    ));
                    // ремни грузовой палубы
                    for sx in [-1.2f32, -0.6, 0.0] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.warning.clone()),
                            Transform::from_xyz(sx, 1.5, 0.0)
                                .with_rotation(Quat::from_rotation_z(0.10))
                                .with_scale(Vec3::new(0.05, 0.09, 1.2)),
                        ));
                    }
                    // палуба панелей с рамкой
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.solar.clone()),
                        Transform::from_xyz(-0.75, 1.44, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.10))
                            .with_scale(Vec3::new(1.7, 0.06, 1.15)),
                    ));
                    for wz in [-0.6f32, 0.6] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_light.clone()),
                            Transform::from_xyz(-0.75, 1.46, wz)
                                .with_rotation(Quat::from_rotation_z(0.10))
                                .with_scale(Vec3::new(1.74, 0.08, 0.07)),
                        ));
                    }
                    // мачта с фарой (включена — ищет кого-то)
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(-1.0, 1.9, 0.45).with_scale(Vec3::new(1.0, 1.1, 1.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.sphere.clone()),
                        MeshMaterial3d(mats_lib.o2_stripe.clone()),
                        Transform::from_xyz(-1.0, 2.5, 0.45).with_scale(Vec3::splat(0.14)),
                    ));
                });
            }
            2 => {
                // Башня АТ-11: 46-метровая решётчатая ферма — 4 наклонных пояса,
                // крестовые раскосы всех граней, поясные балки, платформа, тарелка
                type Childs<'a> = bevy::ecs::relationship::RelatedSpawnerCommands<'a, bevy::prelude::ChildOf>;
                commands.entity(root).with_children(|p: &mut Childs| {
                    // струт: бокс с осью X, ориентированный точно from -> to
                    let strut = |p: &mut Childs, from: Vec3, to: Vec3, w: f32, mat: &Handle<StandardMaterial>| {
                        let d = to - from;
                        let len = d.length().max(0.05);
                        let pitch = (d.y / len).asin();
                        let yaw = (-d.z).atan2(d.x);
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mat.clone()),
                            Transform::from_translation((from + to) / 2.0)
                                .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch))
                                .with_scale(Vec3::new(len, w, w)),
                        ));
                    };
                    let rail = &mats_lib.metal_light;
                    let brace = &mats_lib.metal_dark;
                    // ограда подножия: 12 столбиков + шеврон-лента + столб света
                    for k in 0..12 {
                        let a = k as f32 / 12.0 * std::f32::consts::TAU;
                        let (fx, fz) = (a.cos() * 4.6, a.sin() * 4.6);
                        p.spawn((
                            Mesh3d(meshes_lib.post.clone()),
                            MeshMaterial3d(rail.clone()),
                            Transform::from_xyz(fx, 0.6, fz),
                        ));
                        p.spawn((
                            Mesh3d(meshes_lib.cyl.clone()),
                            MeshMaterial3d(mats_lib.warning.clone()),
                            Transform::from_xyz(fx * 0.995, 1.05, fz * 0.995)
                                .with_rotation(Quat::from_rotation_y(-a))
                                .with_scale(Vec3::new(4.85, 0.02, 0.28)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.pillar.clone()),
                        Transform::from_xyz(0.0, 110.0, 0.0).with_scale(Vec3::new(3.0, 220.0, 3.0)),
                    ));
                    // три секции с сужением: полуширина 2.2 -> 1.5 -> 0.9
                    let segs = [(0.0f32, 16.0f32, 2.2f32), (16.0, 16.0, 1.5), (32.0, 14.0, 0.9)];
                    for (si, (y0, hs, hw)) in segs.into_iter().enumerate() {
                        let y1 = y0 + hs;
                        let w1 = if si + 1 < segs.len() { segs[si + 1].2 } else { hw * 0.55 };
                        let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
                        // пояса
                        for (cx, cz) in corners {
                            strut(p, Vec3::new(cx * hw, y0, cz * hw), Vec3::new(cx * w1, y1, cz * w1), 0.30, rail);
                        }
                        // крестовые раскосы по 4 граням (2 диагонали на грань)
                        for side in 0..4usize {
                            // грань: фикс. ось (0 = x фикс., 1 = z фикс.)
                            let (fixed, sign) = match side { 0 => (0usize, -1.0f32), 1 => (0, 1.0), 2 => (1, -1.0), _ => (1, 1.0) };
                            let corner = |t: f32, yy: f32| -> Vec3 {
                                let other = -hw + (hw * 2.0) * t;
                                if fixed == 0 { Vec3::new(hw * sign, yy, other) } else { Vec3::new(other, yy, hw * sign) }
                            };
                            strut(p, corner(0.0, y0), corner(1.0, y1), 0.15, brace);
                            strut(p, corner(1.0, y0), corner(0.0, y1), 0.15, brace);
                        }
                    }
                    // поясные балки на стыках секций
                    for (y, hw2) in [(16.0f32, 1.5f32), (32.0, 0.9), (45.5, 0.5)] {
                        for (cx, cz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                            strut(p, Vec3::new(cx * hw2, y, -cz * hw2), Vec3::new(cx * hw2, y, cz * hw2), 0.17, brace);
                            strut(p, Vec3::new(-cx * hw2, y, cz * hw2), Vec3::new(cx * hw2, y, cz * hw2), 0.17, brace);
                        }
                    }
                    // платформа + аппаратный блок + тарелка
                    p.spawn((
                        Mesh3d(meshes_lib.plate.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(0.0, 46.0, 0.0).with_scale(Vec3::new(4.2, 12.0, 4.2)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(0.0, 48.2, 0.0).with_scale(Vec3::new(2.6, 2.6, 2.6)),
                    ));
                    // кабель-канал: сегменты от платформы до земли по поясу
                    for k in 0..9 {
                        let t = k as f32 / 8.0;
                        let cy = 46.0 - t * 44.0;
                        let cw = 2.0 + t * 0.55;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(cw, cy, cw)
                                .with_rotation(Quat::from_rotation_z(-0.18))
                                .with_scale(Vec3::new(0.10, 5.6, 0.10)),
                        ));
                    }
                    // лестница нижней секции: тетивы + 12 ступеней
                    for lx in [-0.35f32, 0.35] {
                        strut(p, Vec3::new(lx, 0.4, -2.15), Vec3::new(lx, 15.6, -1.55), 0.07, rail);
                    }
                    for k in 0..12 {
                        let t = k as f32 / 11.0;
                        strut(
                            p,
                            Vec3::new(-0.35, 0.4 + t * 15.2, -2.15 + t * 0.6),
                            Vec3::new(0.35, 0.4 + t * 15.2, -2.15 + t * 0.6),
                            0.07,
                            brace,
                        );
                    }
                    // ограждение платформы: 8 стоек + верхнее кольцо
                    for k in 0..8 {
                        let a = k as f32 / 8.0 * std::f32::consts::TAU;
                        let (rx, rz) = (a.cos() * 2.0, a.sin() * 2.0);
                        p.spawn((
                            Mesh3d(meshes_lib.cyl_thin.clone()),
                            MeshMaterial3d(rail.clone()),
                            Transform::from_xyz(rx, 46.55, rz).with_scale(Vec3::new(1.0, 1.3, 1.0)),
                        ));
                        p.spawn((
                            Mesh3d(meshes_lib.cyl_thin.clone()),
                            MeshMaterial3d(rail.clone()),
                            Transform::from_xyz(rx * 0.92, 47.05, rz * 0.92)
                                .with_rotation(Quat::from_rotation_y(-a))
                                .with_scale(Vec3::new(0.55, 0.07, 0.07)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(mats_lib.metal_light.clone()),
                        Transform::from_xyz(0.0, 50.8, 0.0)
                            .with_scale(Vec3::new(5.0, 2.2, 5.0))
                            .with_rotation(Quat::from_rotation_x(0.9)),
                    ));
                });
                let bm = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.35, 0.08, 0.05),
                    emissive: LinearRgba::rgb(1.0, 0.25, 0.18),
                    ..default()
                });
                st.beacon_mats.push((bm.clone(), 4.0, [1.0, 0.25, 0.18]));
                commands.entity(root).with_children(|p| {
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(bm),
                        Transform::from_xyz(0.0, 52.5, 0.0).with_scale(Vec3::splat(0.55)),
                    ));
                });
            }
            3 => {
                // Купол Колумб: кольцо сегментов с брешами, упавшие половины
                // оболочки, центральный хаб, лагерь у бреши
                commands.entity(root).with_children(|p| {
                    // радиальные рёбра каркаса от хаба к кольцу (часть сорвана)
                    for k in 0..8 {
                        let a = k as f32 / 8.0 * std::f32::consts::TAU;
                        if k == 4 {
                            continue; // сорванное ребро над брешью
                        }
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_light.clone()),
                            Transform::from_xyz(a.cos() * 15.5, 5.6, a.sin() * 15.5)
                                .with_rotation(Quat::from_rotation_y(-a))
                                .with_scale(Vec3::new(30.0, 0.3, 0.3)),
                        ));
                    }
                    // кольцевая балка по верху сегментов
                    for k in 0..8 {
                        let a = (k as f32 + 0.5) / 8.0 * std::f32::consts::TAU;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_light.clone()),
                            Transform::from_xyz(a.cos() * 29.6, 8.0, a.sin() * 29.6)
                                .with_rotation(Quat::from_rotation_y(-a))
                                .with_scale(Vec3::new(11.6, 0.26, 0.26)),
                        ));
                    }
                    for k in 0..8 {
                        if k == 2 || k == 4 || k == 7 {
                            continue; // бреши в оболочке
                        }
                        let a = k as f32 / 8.0 * std::f32::consts::TAU;
                        let (sx, sz) = (a.cos() * 30.0, a.sin() * 30.0);
                        let broken = k == 5;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.dome.clone()),
                            Transform::from_xyz(sx, if broken { 2.2 } else { 4.0 }, sz)
                                .with_rotation(
                                    Quat::from_rotation_y(-a)
                                        * Quat::from_rotation_z(if broken { 0.5 } else { 0.0 }),
                                )
                                .with_scale(Vec3::new(22.0, if broken { 3.0 } else { 8.0 }, 1.6)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(mats_lib.dome.clone()),
                        Transform::from_xyz(18.0, 1.0, -14.0).with_scale(Vec3::new(16.0, 5.0, 16.0)),
                    ));
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(mats_lib.dome.clone()),
                        Transform::from_xyz(-26.0, 0.6, 20.0).with_scale(Vec3::new(13.0, 4.0, 13.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.metal_light.clone()),
                        Transform::from_xyz(0.0, 3.0, 0.0).with_scale(Vec3::new(2.2, 6.0, 2.2)),
                    ));
                    // шлюз-тамбур: горизонтальный туннель + дверное кольцо
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.hull_white.clone()),
                        Transform::from_xyz(0.0, 1.6, 14.5)
                            .with_rotation(Quat::from_rotation_x(1.57))
                            .with_scale(Vec3::new(2.0, 7.0, 2.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.cyl.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(0.0, 1.6, 18.2)
                            .with_rotation(Quat::from_rotation_x(1.57))
                            .with_scale(Vec3::new(2.15, 0.3, 2.15)),
                    ));
                    // остекление оболочки: световые пояса на целых сегментах
                    for k in 0..8 {
                        if k == 2 || k == 4 || k == 7 {
                            continue;
                        }
                        let a = k as f32 / 8.0 * std::f32::consts::TAU;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.glass.clone()),
                            Transform::from_xyz(a.cos() * 19.0, 3.4, a.sin() * 19.0)
                                .with_rotation(Quat::from_rotation_y(-a))
                                .with_scale(Vec3::new(9.0, 0.55, 0.12)),
                        ));
                    }
                    // вентканалы на крыше целых секций
                    for k in [0usize, 1, 3, 6] {
                        let a = k as f32 / 8.0 * std::f32::consts::TAU + 0.2;
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(a.cos() * 12.0, 6.4, a.sin() * 12.0)
                                .with_rotation(Quat::from_rotation_y(-a))
                                .with_scale(Vec3::new(0.5, 1.4, 0.5)),
                        ));
                    }
                    // тёплый свет колонии внутри — виден через бреши ночью
                    p.spawn((
                        PointLight {
                            intensity: 850.0,
                            range: 38.0,
                            radius: 1.2,
                            color: Color::srgb(1.0, 0.72, 0.45),
                            ..default()
                        },
                        Transform::from_xyz(0.0, 4.5, 0.0),
                    ));
                    // Кемп «Колумб»: два тента, ящики, барабан кабеля,
                    // флагшток со рваным полотнищем, медный кабель к плитам
                    for (ex, ez, ea) in [(6.0f32, -7.0f32, 0.5f32), (9.5, -4.5, 1.2)] {
                        p.spawn((
                            Mesh3d(meshes_lib.tent.clone()),
                            MeshMaterial3d(mats_lib.fabric.clone()),
                            Transform::from_xyz(ex, 1.35, ez)
                                .with_rotation(Quat::from_rotation_y(ea))
                                .with_scale(Vec3::new(2.4, 1.35, 1.4)),
                        ));
                    }
                    for (cx2, cz2) in [(5.2, 6.5), (5.8, 5.4)] {
                        p.spawn((
                            Mesh3d(meshes_lib.crate_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(cx2, 0.4, cz2)
                                .with_rotation(Quat::from_rotation_y(cx2))
                                .with_scale(Vec3::splat(1.05)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.drum.clone()),
                        MeshMaterial3d(mats_lib.rust.clone()),
                        Transform::from_xyz(12.5, 0.7, -2.0)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.metal_light.clone()),
                        Transform::from_xyz(3.0, 2.1, 9.0).with_scale(Vec3::new(1.0, 4.2, 1.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.fabric.clone()),
                        Transform::from_xyz(3.25, 3.9, 9.0).with_scale(Vec3::new(0.12, 0.8, 0.55)),
                    ));
                    for (wx2, wz2) in [(4.5, 8.5), (6.5, 7.0), (8.5, 5.5)] {
                        p.spawn((
                            Mesh3d(meshes_lib.pipe.clone()),
                            MeshMaterial3d(mats_lib.copper.clone()),
                            Transform::from_xyz(wx2, 0.1, wz2)
                                .with_rotation(Quat::from_rotation_y(wx2 * 0.7))
                                .with_scale(Vec3::new(1.0, 0.08, 1.0)),
                        ));
                    }
                    for (tx, tz, rot) in [(8.0, 9.0, 0.4), (11.0, 5.0, 0.9), (7.0, 4.0, 0.1)] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.rust.clone()),
                            Transform::from_xyz(tx, 1.0, tz)
                                .with_rotation(Quat::from_rotation_y(rot))
                                .with_scale(Vec3::new(3.0, 2.0, 3.0)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(6.0, 2.5, 8.0).with_scale(Vec3::new(1.0, 5.0, 1.0)),
                    ));
                    // Ар из шпилей к северо-западу от купола: два монолита +
                    // перекладина из трубы — естественные «ворота»
                    p.spawn((
                        Mesh3d(meshes_lib.rock5.clone()),
                        MeshMaterial3d(mats_lib.rock.clone()),
                        Transform::from_xyz(-34.0, 6.0, -41.0)
                            .with_rotation(Quat::from_rotation_y(0.6) * Quat::from_rotation_z(0.05))
                            .with_scale(Vec3::new(4.4, 4.0, 4.4)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.rock5.clone()),
                        MeshMaterial3d(mats_lib.rock.clone()),
                        Transform::from_xyz(-26.0, 6.2, -46.0)
                            .with_rotation(Quat::from_rotation_y(1.5) * Quat::from_rotation_z(-0.06))
                            .with_scale(Vec3::new(4.6, 4.0, 4.6)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.pipe.clone()),
                        MeshMaterial3d(mats_lib.rock.clone()),
                        Transform::from_xyz(-30.0, 11.4, -43.5)
                            .with_rotation(Quat::from_rotation_y(1.05))
                            .with_scale(Vec3::new(4.5, 1.3, 1.6)),
                    ));
                    // столб света над куполом — виден с другого края карты
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.pillar.clone()),
                        Transform::from_xyz(0.0, 110.0, 0.0).with_scale(Vec3::new(3.0, 220.0, 3.0)),
                    ));
                });
            }
            4 => {
                // Кладбище Спутников: 4 корпуса, мачта, полузасыпанная тарелка,
                // россыпь обломков
                commands.entity(root).with_children(|p| {
                    for (k, (variant, ox, oz, rot)) in [
                        (0usize, -24.0f32, -18.0f32, 0.7f32),
                        (1, 20.0, -26.0, 2.1),
                        (0, -6.0, 24.0, 1.4),
                        (1, 34.0, 12.0, 0.2),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let y = if k == 2 { 0.9 } else { 0.6 };
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_light.clone()),
                            Transform::from_xyz(ox, y, oz)
                                .with_rotation(Quat::from_rotation_y(rot))
                                .with_scale(Vec3::new(2.2, 1.6, 2.2)),
                        ));
                        // рёбра термофольги по корпусу
                        for rib in [-0.5f32, 0.0, 0.5] {
                            p.spawn((
                                Mesh3d(meshes_lib.cyl_thin.clone()),
                                MeshMaterial3d(mats_lib.foil.clone()),
                                Transform::from_xyz(ox, y + rib, oz)
                                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                                    .with_scale(Vec3::new(2.24, 0.06, 2.24)),
                            ));
                        }
                        p.spawn((
                            Mesh3d(panel_mesh.clone()),
                            MeshMaterial3d(mats_lib.solar.clone()),
                            Transform::from_xyz(ox + 2.6, y + 0.2, oz)
                                .with_rotation(Quat::from_rotation_z(-0.35))
                                .with_scale(Vec3::new(3.2, 1.0, 1.6)),
                        ));
                        p.spawn((
                            Mesh3d(panel_mesh.clone()),
                            MeshMaterial3d(mats_lib.solar.clone()),
                            Transform::from_xyz(ox - 2.6, y + 0.3, oz)
                                .with_rotation(Quat::from_rotation_z(0.6))
                                .with_scale(Vec3::new(3.2, 1.0, 1.6)),
                        ));
                        if variant == 1 {
                            p.spawn((
                                Mesh3d(meshes_lib.cyl_thin.clone()),
                                MeshMaterial3d(mats_lib.antenna.clone()),
                                Transform::from_xyz(ox, y + 1.4, oz)
                                    .with_scale(Vec3::new(1.0, 1.6, 1.0)),
                            ));
                        }
                        // сопло корректирующего двигателя у «кормы»
                        p.spawn((
                            Mesh3d(vent_mesh.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(ox, y - 0.95, oz)
                                .with_rotation(Quat::from_rotation_x(3.14))
                                .with_scale(Vec3::new(0.28, 0.3, 0.28)),
                        ));
                        // пара штыревых антенн с наклоном
                        for wa in [-0.5f32, 0.5] {
                            p.spawn((
                                Mesh3d(meshes_lib.cyl_thin.clone()),
                                MeshMaterial3d(mats_lib.antenna.clone()),
                                Transform::from_xyz(ox + 0.9 * wa.cos(), y + 1.15, oz + 0.9 * wa.sin())
                                    .with_rotation(Quat::from_rotation_z(wa * 0.8))
                                    .with_scale(Vec3::new(0.8, 1.3, 0.8)),
                            ));
                        }
                        // тарелка на корпусах варианта 0
                        if variant == 0 {
                            p.spawn((
                                Mesh3d(tip_mesh.clone()),
                                MeshMaterial3d(mats_lib.hull_white.clone()),
                                Transform::from_xyz(ox + 0.7, y + 1.0, oz)
                                    .with_rotation(Quat::from_rotation_x(-0.9))
                                    .with_scale(Vec3::new(2.2, 0.8, 2.2)),
                            ));
                            // штанга магнитометра
                            p.spawn((
                                Mesh3d(meshes_lib.cyl_thin.clone()),
                                MeshMaterial3d(mats_lib.antenna.clone()),
                                Transform::from_xyz(ox + 2.2, y + 0.6, oz)
                                    .with_rotation(Quat::from_rotation_z(1.57))
                                    .with_scale(Vec3::new(1.0, 3.4, 1.0)),
                            ));
                        }
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(4.0, 3.0, -8.0).with_scale(Vec3::new(1.0, 6.0, 1.0)),
                    ));
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(-14.0, 1.2, 6.0)
                            .with_scale(Vec3::new(8.0, 2.0, 8.0))
                            .with_rotation(Quat::from_rotation_z(0.4)),
                    ));
                    // стержень фокуса с облучателем над полузасыпанной тарелкой
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.antenna.clone()),
                        Transform::from_xyz(-14.0, 2.4, 6.0)
                            .with_rotation(Quat::from_rotation_z(0.4))
                            .with_scale(Vec3::new(1.0, 2.6, 1.0)),
                    ));
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.metal_light.clone()),
                        Transform::from_xyz(-14.0, 3.5, 6.0).with_scale(Vec3::new(0.35, 0.3, 0.35)),
                    ));
                    // скрученные панельные осколки вокруг
                    for (sx, sz, sr) in [(-4.0f32, 14.0f32, 1.1f32), (8.0, -16.0, -0.8), (-20.0, -8.0, 0.5)] {
                        p.spawn((
                            Mesh3d(panel_mesh.clone()),
                            MeshMaterial3d(mats_lib.rust.clone()),
                            Transform::from_xyz(sx, 0.35, sz)
                                .with_rotation(
                                    Quat::from_rotation_y(sr) * Quat::from_rotation_z(1.25),
                                )
                                .with_scale(Vec3::new(1.8, 1.0, 0.9)),
                        ));
                    }
                    // углеродные тылы панелей + колесо «Атланта» +
                    // полузасыпанная капсула-близнец + каирн + столб света
                    for (sx, sz, sr) in [(12.0f32, 22.0f32, 0.4f32), (-26.0, 18.0, 2.0)] {
                        p.spawn((
                            Mesh3d(panel_mesh.clone()),
                            MeshMaterial3d(mats_lib.carbon.clone()),
                            Transform::from_xyz(sx, 0.3, sz)
                                .with_rotation(Quat::from_rotation_y(sr) * Quat::from_rotation_z(1.4))
                                .with_scale(Vec3::new(1.6, 1.0, 0.8)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.barrel.clone()),
                        MeshMaterial3d(mats_lib.rubber.clone()),
                        Transform::from_xyz(28.0, 0.45, -6.0)
                            .with_rotation(Quat::from_rotation_x(0.6) * Quat::from_rotation_z(0.3)),
                    ));
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(mats_lib.hull_white.clone()),
                        Transform::from_xyz(44.0, 0.9, 30.0)
                            .with_rotation(Quat::from_rotation_y(1.9) * Quat::from_rotation_z(0.22))
                            .with_scale(Vec3::new(7.0, 2.4, 7.0)),
                    ));
                    for (kx, kz, ks) in [(2.0f32, 30.0f32, 0.5f32), (2.6, 30.8, 0.35), (1.5, 30.6, 0.28), (2.2, 29.6, 0.2)] {
                        p.spawn((
                            Mesh3d(meshes_lib.rock4.clone()),
                            MeshMaterial3d(mats_lib.rock.clone()),
                            Transform::from_xyz(kx, ks * 0.5, kz).with_scale(Vec3::splat(ks)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(meshes_lib.cyl_thin.clone()),
                        MeshMaterial3d(mats_lib.pillar.clone()),
                        Transform::from_xyz(0.0, 110.0, 0.0).with_scale(Vec3::new(3.0, 220.0, 3.0)),
                    ));
                    for (ox, oz) in [
                        (10.0, 6.0),
                        (-18.0, 10.0),
                        (2.0, -20.0),
                        (16.0, -4.0),
                        (-8.0, -30.0),
                    ] {
                        p.spawn((
                            Mesh3d(meshes_lib.box_.clone()),
                            MeshMaterial3d(mats_lib.metal_dark.clone()),
                            Transform::from_xyz(ox, 0.5, oz)
                                .with_rotation(Quat::from_rotation_y(ox * 0.13))
                                .with_scale(Vec3::new(1.2, 0.9, 1.6)),
                        ));
                    }
                });
            }
            _ => {
                // Маячки: мачта + мигающий огонь
                let (r, gch, b) = match i {
                    5 => (1.0, 0.62, 0.18),
                    6 => (0.25, 1.0, 0.45),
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
                        Transform::from_xyz(0.0, 1.2, 0.0).with_scale(Vec3::new(1.7, 2.4, 1.7)),
                    ));
                    p.spawn((
                        Mesh3d(tip_mesh.clone()),
                        MeshMaterial3d(tip_mat),
                        Transform::from_xyz(0.0, 2.55, 0.0).with_scale(Vec3::splat(0.36)),
                    ));
                    // бетонный блок-основание + две растяжки
                    p.spawn((
                        Mesh3d(meshes_lib.box_.clone()),
                        MeshMaterial3d(mats_lib.metal_dark.clone()),
                        Transform::from_xyz(0.0, 0.18, 0.0).with_scale(Vec3::new(1.3, 0.36, 1.3)),
                    ));
                    for ga in [0.6f32, 3.7] {
                        p.spawn((
                            Mesh3d(meshes_lib.cyl_thin.clone()),
                            MeshMaterial3d(mats_lib.antenna.clone()),
                            Transform::from_xyz(ga.cos() * 0.45, 1.0, ga.sin() * 0.45)
                                .with_rotation(Quat::from_rotation_y(-ga) * Quat::from_rotation_z(-0.65))
                                .with_scale(Vec3::new(1.0, 2.1, 1.0)),
                        ));
                    }
                });
            }
        }
    }

    // ---------- Посадочная площадка М-9 (спавн, без открытия) ----------
    {
        let (x, z) = PAD_POS;
        let h = terrain.height(x, z);
        let root = commands.spawn(Transform::from_xyz(x, h, z)).id();
        commands.entity(root).with_children(|p| {
            // Плиты не принимают тени: копланарные с рельефом, самозатенение
            // каскада давало «тень в центре карты» каждое утро.
            p.spawn((
                Mesh3d(scorch_mesh.clone()),
                MeshMaterial3d(mats_lib.metal_dark.clone()),
                bevy::pbr::NotShadowReceiver,
                Transform::from_xyz(0.0, 0.06, 0.0).with_scale(Vec3::new(38.0, 3.0, 38.0)),
            ));
            p.spawn((
                Mesh3d(scorch_mesh.clone()),
                MeshMaterial3d(mats_lib.pad.clone()),
                bevy::pbr::NotShadowReceiver,
                Transform::from_xyz(0.0, 0.14, 0.0).with_scale(Vec3::new(24.0, 2.0, 24.0)),
            ));
            p.spawn((
                Mesh3d(meshes_lib.cyl_thin.clone()),
                MeshMaterial3d(mats_lib.antenna.clone()),
                Transform::from_xyz(14.0, 3.0, -6.0).with_scale(Vec3::new(1.0, 6.0, 1.0)),
            ));
            p.spawn((
                Mesh3d(meshes_lib.box_.clone()),
                MeshMaterial3d(mats_lib.capsule_accent.clone()),
                Transform::from_xyz(15.0, 5.2, -6.0).with_scale(Vec3::new(1.8, 1.0, 0.08)),
            ));
            p.spawn((
                Mesh3d(meshes_lib.box_.clone()),
                MeshMaterial3d(mats_lib.rust.clone()),
                Transform::from_xyz(-10.0, 0.8, 8.0).with_scale(Vec3::new(2.0, 1.4, 2.0)),
            ));
            p.spawn((
                Mesh3d(meshes_lib.box_.clone()),
                MeshMaterial3d(mats_lib.rust.clone()),
                Transform::from_xyz(-12.5, 0.7, 5.5)
                    .with_rotation(Quat::from_rotation_y(0.7))
                    .with_scale(Vec3::new(1.8, 1.2, 1.8)),
            ));
            for k in 0..6 {
                let a = k as f32 / 6.0 * std::f32::consts::TAU;
                p.spawn((
                    Mesh3d(meshes_lib.cyl_thin.clone()),
                    MeshMaterial3d(mats_lib.metal_dark.clone()),
                    Transform::from_xyz(a.cos() * 17.0, 0.7, a.sin() * 17.0)
                        .with_scale(Vec3::new(1.0, 1.4, 1.0)),
                ));
                p.spawn((
                    Mesh3d(tip_mesh.clone()),
                    MeshMaterial3d(mats_lib.battery_green.clone()),
                    Transform::from_xyz(a.cos() * 17.0, 1.5, a.sin() * 17.0)
                        .with_scale(Vec3::splat(0.28)),
                ));
            }
            // прожекторная мачта с кронштейном и «головой»
            p.spawn((
                Mesh3d(meshes_lib.cyl_thin.clone()),
                MeshMaterial3d(mats_lib.metal_light.clone()),
                Transform::from_xyz(11.0, 4.0, -9.0).with_scale(Vec3::new(1.0, 8.0, 1.0)),
            ));
            p.spawn((
                Mesh3d(meshes_lib.box_.clone()),
                MeshMaterial3d(mats_lib.hull_white.clone()),
                Transform::from_xyz(11.0, 8.1, -9.6)
                    .with_rotation(Quat::from_rotation_x(-0.5))
                    .with_scale(Vec3::new(1.1, 0.5, 0.2)),
            ));
            // контейнеры склада у кромки
            p.spawn((
                Mesh3d(meshes_lib.crate_.clone()),
                MeshMaterial3d(mats_lib.rust.clone()),
                Transform::from_xyz(-14.5, 0.5, -6.0)
                    .with_rotation(Quat::from_rotation_y(0.4))
                    .with_scale(Vec3::splat(1.6)),
            ));
            p.spawn((
                Mesh3d(meshes_lib.drum.clone()),
                MeshMaterial3d(mats_lib.copper.clone()),
                Transform::from_xyz(-13.0, 0.75, -9.0)
                    .with_rotation(Quat::from_rotation_z(1.57)),
            ));
        });
    }

    // ---------- Поле Гейзеров: конусы устьев + столбы пара ----------
    for (k, (x, z)) in GEYSER_VENTS.iter().enumerate() {
        let h = terrain.height(*x, *z);
        let root = commands.spawn(Transform::from_xyz(*x, h, *z)).id();
        commands.entity(root).with_children(|p| {
            p.spawn((
                Mesh3d(vent_mesh.clone()),
                MeshMaterial3d(mats_lib.rock.clone()),
                Transform::from_xyz(0.0, 1.4, 0.0).with_scale(Vec3::new(2.4, 2.8, 2.4)),
            ));
        });
        let sm = materials.add(StandardMaterial {
            base_color: Color::srgba(0.9, 0.88, 0.85, 0.22),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(meshes_lib.cyl.clone()),
                MeshMaterial3d(sm.clone()),
                Transform::from_xyz(*x, h + 9.0, *z).with_scale(Vec3::new(5.0, 18.0, 5.0)),
            ))
            .id();
        st.steam.push((e, sm, k as f32 * 1.7));
    }

    // ---------- Трасса «Магеллана»: сорванные контейнеры + гарь ----------
    for (x, z) in CARGO_TRAIL {
        let h = terrain.height(x, z);
        let root = commands.spawn(Transform::from_xyz(x, h, z)).id();
        commands.entity(root).with_children(|p| {
            p.spawn((
                Mesh3d(pod_mesh.clone()),
                MeshMaterial3d(mats_lib.rust.clone()),
                Transform::from_xyz(0.0, 1.1, 0.0).with_rotation(Quat::from_rotation_z(1.35)),
            ));
            // обручи-стропы вокруг контейнера
            for sy in [-0.8f32, 0.4] {
                p.spawn((
                    Mesh3d(meshes_lib.cyl.clone()),
                    MeshMaterial3d(mats_lib.metal_dark.clone()),
                    Transform::from_xyz(0.0, 1.1, 0.0)
                        .with_rotation(Quat::from_rotation_z(1.35))
                        .with_scale(Vec3::new(1.13, 0.12, 1.13)),
                ));
                let _ = sy;
            }
            // сорванная панель на боку
            p.spawn((
                Mesh3d(panel_mesh.clone()),
                MeshMaterial3d(mats_lib.solar.clone()),
                Transform::from_xyz(0.6, 1.4, 0.0)
                    .with_rotation(Quat::from_rotation_y(0.5) * Quat::from_rotation_z(1.35))
                    .with_scale(Vec3::new(0.7, 1.0, 1.0)),
            ));
            p.spawn((
                Mesh3d(scorch_mesh.clone()),
                MeshMaterial3d(mats_lib.scar.clone()),
                Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::new(9.0, 1.2, 16.0)),
            ));
        });
    }

    // ---------- Пул следов: 64 подошвы, циклическая перезапись ----------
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

/// Обновление POI: мигание огней, пар гейзеров, обнаружение, затухание следов.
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
    mut q_t: Query<&mut Transform>,
) {
    if !st.ready || !matches!(game.0.screen, Screen::Play) {
        return;
    }
    let g = &game.0;
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let p = V2 {
        x: g.player.pos.x,
        z: g.player.pos.z,
    };

    // Маячки и башня
    for (m, ph, base) in &st.beacon_mats {
        if let Some(mm) = mats.get_mut(m) {
            let b = (t * 2.4 + ph).sin().max(0.0);
            let k = 0.35 + 3.2 * b * b;
            mm.emissive = LinearRgba::rgb(base[0] * k, base[1] * k, base[2] * k);
        }
    }

    // Пар гейзеров: дыхание столбов
    for (e, m, ph) in &st.steam {
        if let Some(mm) = mats.get_mut(m) {
            mm.base_color = Color::srgba(0.9, 0.88, 0.85, 0.14 + 0.10 * (t * 0.7 + ph).sin());
        }
        if let Ok(mut tr) = q_t.get_mut(*e) {
            let s = 1.0 + 0.14 * (t * 0.55 + ph).sin();
            tr.scale = Vec3::new(5.0 * s, 18.0 * s, 5.0 * s);
        }
    }

    // Обнаружение
    for i in 0..POI_COUNT {
        if !st.discovered[i] && p.dist(&st.pos[i]) < 20.0 {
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
    let cur = V2 {
        x: g.player.pos.x,
        z: g.player.pos.z,
    };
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
        if st.discovered[i] || i >= 5 {
            let d = p.dist(&st.pos[i]) as u32;
            s.push_str(&format!("◈ {} — {} м\n", st.labels[i], d));
        }
    }
    s
}
