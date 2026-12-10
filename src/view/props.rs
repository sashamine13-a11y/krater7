//! Пропсы мира: минералы, обломки, зонды, спутники, постройки, маркеры, эффекты.
//! Всё построено из примитивов Bevy — ассеты не нужны.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::game::gen::{BuildingKind, MineralType, ObjKind, Terrain, WorldObj};
use crate::view::Game;

/// Библиотека мешей-примитивов.
#[derive(Resource)]
pub struct MeshLib {
    pub box_: Handle<Mesh>,
    pub cyl: Handle<Mesh>,
    pub cyl_thin: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
    pub plate: Handle<Mesh>,
    pub pillar: Handle<Mesh>,
}

/// Библиотека материалов.
#[derive(Resource)]
pub struct MatLib {
    pub metal_light: Handle<StandardMaterial>,
    pub metal_dark: Handle<StandardMaterial>,
    pub hull_white: Handle<StandardMaterial>,
    pub rust: Handle<StandardMaterial>,
    pub glass: Handle<StandardMaterial>,
    pub rock: Handle<StandardMaterial>,
    pub silicon: Handle<StandardMaterial>,
    pub iron: Handle<StandardMaterial>,
    pub titanium: Handle<StandardMaterial>,
    pub ice: Handle<StandardMaterial>,
    pub tritium: Handle<StandardMaterial>,
    pub capsule: Handle<StandardMaterial>,
    pub capsule_accent: Handle<StandardMaterial>,
    pub solar: Handle<StandardMaterial>,
    pub o2_stripe: Handle<StandardMaterial>,
    pub synth_body: Handle<StandardMaterial>,
    pub synth_dot: Handle<StandardMaterial>,
    pub antenna: Handle<StandardMaterial>,
    pub ghost_ok: Handle<StandardMaterial>,
    pub ghost_bad: Handle<StandardMaterial>,
    pub marker_capsule: Handle<StandardMaterial>,
    pub marker_ship: Handle<StandardMaterial>,
    pub marker_field: Handle<StandardMaterial>,
    pub marker_nav: Handle<StandardMaterial>,
    pub scar: Handle<StandardMaterial>,
    pub flash: Handle<StandardMaterial>,
}

fn mat(base: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: base,
        perceptual_roughness: 0.8,
        metallic: 0.0,
        ..default()
    }
}

pub fn build_meshlib(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let lib = MeshLib {
        box_: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0)),
        cyl_thin: meshes.add(Cylinder::new(0.04, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        plate: meshes.add(Cuboid::new(1.0, 0.08, 1.0)),
        pillar: meshes.add(Cylinder::new(1.4, 300.0)),
    };
    commands.insert_resource(lib);
}

pub fn build_matlib(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let lib = MatLib {
        metal_light: materials.add(mat(Color::srgb(0.62, 0.64, 0.68))),
        metal_dark: materials.add(mat(Color::srgb(0.25, 0.27, 0.3))),
        hull_white: materials.add(mat(Color::srgb(0.82, 0.82, 0.8))),
        rust: materials.add(mat(Color::srgb(0.5, 0.3, 0.18))),
        glass: materials.add(StandardMaterial {
            base_color: Color::srgba(0.35, 0.55, 0.7, 0.85),
            emissive: LinearRgba::rgb(0.1, 0.16, 0.2),
            perceptual_roughness: 0.2,
            metallic: 0.4,
            ..default()
        }),
        rock: materials.add(mat(Color::srgb(0.16, 0.16, 0.18))),
        silicon: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.48, 0.58),
            emissive: LinearRgba::rgb(0.05, 0.07, 0.1),
            perceptual_roughness: 0.35,
            metallic: 0.2,
            ..default()
        }),
        iron: materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.26, 0.16),
            emissive: LinearRgba::rgb(0.06, 0.03, 0.02),
            perceptual_roughness: 0.6,
            ..default()
        }),
        titanium: materials.add(StandardMaterial {
            base_color: Color::srgb(0.22, 0.24, 0.28),
            metallic: 0.7,
            perceptual_roughness: 0.3,
            ..default()
        }),
        ice: materials.add(StandardMaterial {
            base_color: Color::srgba(0.75, 0.85, 0.95, 0.85),
            emissive: LinearRgba::rgb(0.15, 0.25, 0.35),
            perceptual_roughness: 0.15,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        tritium: materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.95, 0.45),
            emissive: LinearRgba::rgb(0.15, 0.85, 0.3),
            perceptual_roughness: 0.4,
            ..default()
        }),
        capsule: materials.add(mat(Color::srgb(0.88, 0.88, 0.86))),
        capsule_accent: materials.add(mat(Color::srgb(0.9, 0.45, 0.1))),
        solar: materials.add(StandardMaterial {
            base_color: Color::srgb(0.12, 0.2, 0.45),
            emissive: LinearRgba::rgb(0.03, 0.06, 0.14),
            metallic: 0.3,
            perceptual_roughness: 0.4,
            ..default()
        }),
        o2_stripe: materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.9, 0.95),
            emissive: LinearRgba::rgb(0.15, 0.75, 0.8),
            ..default()
        }),
        synth_body: materials.add(mat(Color::srgb(0.45, 0.5, 0.52))),
        synth_dot: materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.9, 0.4),
            emissive: LinearRgba::rgb(0.2, 0.7, 0.3),
            ..default()
        }),
        antenna: materials.add(mat(Color::srgb(0.7, 0.7, 0.75))),
        ghost_ok: materials.add(StandardMaterial {
            base_color: Color::srgba(0.3, 1.0, 0.4, 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        ghost_bad: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.25, 0.2, 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        marker_capsule: materials.add(StandardMaterial {
            base_color: Color::srgba(0.3, 1.0, 0.5, 0.28),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        marker_ship: materials.add(StandardMaterial {
            base_color: Color::srgba(0.35, 0.55, 1.0, 0.28),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        marker_field: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.9, 0.3, 0.28),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        marker_nav: materials.add(StandardMaterial {
            base_color: Color::srgba(0.9, 0.4, 1.0, 0.28),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        scar: materials.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.065, 0.06),
            perceptual_roughness: 1.0,
            ..default()
        }),
        flash: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.6, 0.2, 0.9),
            emissive: LinearRgba::rgb(2.0, 1.1, 0.35),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    };
    commands.insert_resource(lib);
}

/// Карта id объекта -> Entity.
#[derive(Resource, Default)]
pub struct PropMap {
    pub map: HashMap<u32, Entity>,
}

/// Состояние меша рельефа.
#[derive(Resource, Default)]
pub struct TerrainState {
    pub entity: Option<Entity>,
    pub built_seed: u64,
}

/// Призрак постройки.
#[derive(Component)]
pub struct GhostTag;

#[derive(Resource, Default)]
pub struct GhostState {
    pub entity: Option<Entity>,
}

/// Метки-столбы.
#[derive(Resource, Default)]
pub struct MarkerState {
    pub key: String,
}

#[derive(Component)]
pub struct MarkerPillar;

/// Очередь ударов метеоритов (из событий) и активные вспышки.
#[derive(Resource, Default)]
pub struct EffectSpawnQueue {
    pub queue: Vec<(f32, f32, f32)>,
}

#[derive(Resource, Default)]
pub struct Effects {
    pub flashes: Vec<(Entity, Handle<StandardMaterial>, f32)>,
    pub scars: Vec<Entity>,
}

fn prop_hidden(obj: &WorldObj) -> bool {
    match &obj.kind {
        ObjKind::Mineral { .. } => obj.amount < 1.0,
        ObjKind::Debris { .. } => obj.looted,
        ObjKind::Probe { .. } => obj.looted,
        ObjKind::Satellite { .. } => obj.amount < 1.0,
        ObjKind::Building { .. } => obj.hp <= 0.0,
        _ => false,
    }
}

/// Спавн мешей одного объекта.
pub fn spawn_prop(commands: &mut Commands, meshes: &MeshLib, mats: &MatLib, terrain: &Terrain, obj: &WorldObj) -> Entity {
    let h = terrain.height(obj.pos.x, obj.pos.z);
    let root_pos = Vec3::new(obj.pos.x, h, obj.pos.z);
    let mut e = commands.spawn((
        Transform {
            translation: root_pos,
            rotation: Quat::from_rotation_y(obj.rot),
            ..default()
        },
        Visibility::default(),
        InheritedVisibility::default(),
        Name::new(format!("obj_{}", obj.id)),
    ));

    match &obj.kind {
        ObjKind::Capsule => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.capsule.clone()), Transform::from_translation(Vec3::Y * 1.4).with_scale(Vec3::new(3.2, 2.8, 3.2))));
                p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.capsule.clone()), Transform::from_translation(Vec3::Y * 2.8).with_scale(Vec3::new(3.0, 2.2, 3.0))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.capsule_accent.clone()), Transform::from_translation(Vec3::Y * 0.6).with_scale(Vec3::new(3.3, 0.35, 3.3))));
                p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 4.2).with_scale(Vec3::new(1.0, 1.2, 1.0))));
            });
        }
        ObjKind::ShipHull => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.hull_white.clone()), Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(6.0, 16.0, 6.0))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(0.0, 0.0, 8.2)).with_scale(Vec3::new(5.6, 2.0, 5.6))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rust.clone()), Transform::from_translation(Vec3::new(2.5, 1.5, -3.0)).with_rotation(Quat::from_rotation_z(0.5)).with_scale(Vec3::new(3.0, 0.25, 4.0))));
            });
        }
        ObjKind::ShipEngine => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 1.6).with_scale(Vec3::new(4.4, 3.2, 4.4))));
                for (dx, dz) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::new(dx, -0.8, dz)).with_scale(Vec3::new(1.6, 1.6, 1.6))));
                }
            });
        }
        ObjKind::ShipCockpit => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.hull_white.clone()), Transform::from_translation(Vec3::Y * 1.2).with_scale(Vec3::new(3.4, 2.4, 4.0))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.glass.clone()), Transform::from_translation(Vec3::new(0.0, 1.6, 2.05)).with_scale(Vec3::new(2.2, 1.0, 0.1))));
            });
        }
        ObjKind::ShipTank => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.hull_white.clone()), Transform::from_translation(Vec3::Y * 3.25).with_scale(Vec3::new(5.0, 6.5, 5.0))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 5.05).with_scale(Vec3::new(5.1, 0.6, 5.1))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 1.45).with_scale(Vec3::new(5.1, 0.6, 5.1))));
            });
        }
        ObjKind::Debris { .. } => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rust.clone()), Transform::from_translation(Vec3::Y * 0.25).with_rotation(Quat::from_rotation_z(0.3)).with_scale(Vec3::new(1.1, 0.5, 0.9))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(0.6, 0.05, 0.4)).with_rotation(Quat::from_rotation_x(0.4)).with_scale(Vec3::new(0.6, 0.4, 0.5))));
            });
        }
        ObjKind::Satellite { variant, .. } => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::Y * 0.8).with_scale(Vec3::new(2.2, 1.6, 2.2))));
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.solar.clone()), Transform::from_translation(Vec3::new(2.6, 1.0, 0.0)).with_rotation(Quat::from_rotation_z(-0.35)).with_scale(Vec3::new(3.2, 1.0, 1.6))));
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.solar.clone()), Transform::from_translation(Vec3::new(-2.6, 0.5, 0.0)).with_rotation(Quat::from_rotation_z(0.6)).with_scale(Vec3::new(3.2, 1.0, 1.6))));
                if *variant == 1 {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 2.2).with_scale(Vec3::new(1.6, 0.12, 1.6))));
                } else {
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 2.4).with_scale(Vec3::new(1.0, 1.6, 1.0))));
                }
            });
        }
        ObjKind::Probe { .. } => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::Y * 1.0).with_scale(Vec3::new(1.2, 0.9, 1.2))));
                for (dx, dz) in [(-0.6, -0.6), (0.6, -0.6), (0.0, 0.75)] {
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(dx, 0.35, dz)).with_scale(Vec3::new(0.14, 0.7, 0.14))));
                }
                p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 2.1).with_scale(Vec3::new(1.0, 1.5, 1.0))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 2.1).with_scale(Vec3::new(0.7, 0.08, 0.7))));
            });
        }
        ObjKind::Mineral { m } => {
            let (mt, n) = match m {
                MineralType::Silicon => (mats.silicon.clone(), 3),
                MineralType::Iron => (mats.iron.clone(), 2),
                MineralType::Titanium => (mats.titanium.clone(), 2),
                MineralType::Ice => (mats.ice.clone(), 3),
                MineralType::Tritium => (mats.tritium.clone(), 3),
            };
            let size = match m {
                MineralType::Tritium => 0.55,
                MineralType::Ice => 1.1,
                _ => 1.0,
            };
            e.with_children(|p| {
                for i in 0..n {
                    let a = (i as f32) * std::f32::consts::TAU / n as f32 + 0.6;
                    let off = Vec3::new(a.cos() * 0.5 * size, size * 0.7, a.sin() * 0.5 * size);
                    p.spawn((
                        Mesh3d(meshes.box_.clone()),
                        MeshMaterial3d(mt.clone()),
                        Transform::from_translation(off)
                            .with_rotation(Quat::from_rotation_z(a) * Quat::from_rotation_x(0.5))
                            .with_scale(Vec3::new(size * 0.7, size * 1.5, size * 0.7)),
                    ));
                }
            });
        }
        ObjKind::Rock { size } => {
            e.with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.sphere.clone()),
                    MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::Y * size * 0.35).with_scale(Vec3::new(size * 2.0, size * 1.3, size * 1.7)),
                ));
            });
        }
        ObjKind::Building { b } => match b {
            BuildingKind::Bench => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::Y * 1.0).with_scale(Vec3::new(2.2, 1.0, 1.1))));
                    for (dx, dz) in [(-0.9, -0.4), (0.9, -0.4), (-0.9, 0.4), (0.9, 0.4)] {
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(dx, 0.5, dz)).with_scale(Vec3::new(0.12, 1.0, 0.12))));
                    }
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rust.clone()), Transform::from_translation(Vec3::new(0.4, 1.2, 0.0)).with_scale(Vec3::new(0.4, 0.3, 0.3))));
                });
            }
            BuildingKind::SolarPanel => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 0.7).with_scale(Vec3::new(2.4, 1.4, 2.4))));
                    p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.solar.clone()), Transform::from_translation(Vec3::Y * 1.7).with_rotation(Quat::from_rotation_x(-0.5)).with_scale(Vec3::new(3.4, 2.0, 2.0))));
                });
            }
            BuildingKind::O2Generator => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::Y * 1.0).with_scale(Vec3::new(1.3, 2.0, 1.3))));
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.o2_stripe.clone()), Transform::from_translation(Vec3::Y * 1.2).with_scale(Vec3::new(1.36, 0.3, 1.36))));
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 2.3).with_scale(Vec3::new(2.0, 0.8, 2.0))));
                });
            }
            BuildingKind::Synthesizer => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.synth_body.clone()), Transform::from_translation(Vec3::Y * 0.8).with_scale(Vec3::new(1.8, 1.6, 1.8))));
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 2.0).with_scale(Vec3::new(0.8, 0.8, 0.8))));
                    p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.synth_dot.clone()), Transform::from_translation(Vec3::new(0.6, 1.1, 0.95)).with_scale(Vec3::new(0.2, 0.2, 0.2))));
                });
            }
        },
    }
    e.id()
}

/// Синхронизация мира: (пере)сборка рельефа и пропсов по состоянию сессии.
pub fn world_sync(
    mut commands: Commands,
    game: Res<Game>,
    meshes: Res<MeshLib>,
    mats: Res<MatLib>,
    mut props: ResMut<PropMap>,
    mut terrain: ResMut<TerrainState>,
    mut mesh_assets: ResMut<Assets<Mesh>>,
    mut mat_assets: ResMut<Assets<StandardMaterial>>,
    mut vis_q: Query<(&mut Visibility, &mut InheritedVisibility)>,
) {
    // 1) Смена мира: пересборка рельефа
    if terrain.built_seed != game.0.seed {
        if let Some(e) = terrain.entity.take() {
            commands.entity(e).despawn();
        }
        for (_, e) in props.map.drain() {
            commands.entity(e).despawn();
        }
        let e = crate::view::terrain::build_terrain(&mut commands, &mut mesh_assets, &mut mat_assets, &game.0.terrain);
        terrain.entity = Some(e);
        terrain.built_seed = game.0.seed;
    }

    // 2) Спавн новых пропсов (до 40 за кадр — без фризов при загрузке)
    let mut spawned = 0;
    for obj in &game.0.objects {
        if props.map.contains_key(&obj.id) {
            continue;
        }
        let e = spawn_prop(&mut commands, &meshes, &mats, &game.0.terrain, obj);
        props.map.insert(obj.id, e);
        spawned += 1;
        if spawned >= 40 {
            break;
        }
    }

    // 3) Видимость исчерпанных/разобранных/разрушенных
    for obj in &game.0.objects {
        if let Some(e) = props.map.get(&obj.id) {
            let want = !prop_hidden(obj);
            if let Ok((mut v, mut iv)) = vis_q.get_mut(*e) {
                let new_v = if want { Visibility::Visible } else { Visibility::Hidden };
                if *v != new_v {
                    *v = new_v;
                }
                if want && !iv.get() {
                    *iv = InheritedVisibility::VISIBLE;
                }
            }
        }
    }
}

/// Призрак постройки.
pub fn ghost_update(
    mut commands: Commands,
    game: Res<Game>,
    meshes: Res<MeshLib>,
    mats: Res<MatLib>,
    mut ghost: ResMut<GhostState>,
    mut q: Query<(&mut Transform, &mut MeshMaterial3d<StandardMaterial>), With<GhostTag>>,
) {
    let Some(kind) = game.0.build_mode else {
        if let Some(e) = ghost.entity.take() {
            commands.entity(e).despawn();
        }
        return;
    };
    let scale = match kind {
        BuildingKind::Bench => Vec3::new(2.2, 1.2, 1.2),
        BuildingKind::SolarPanel => Vec3::new(3.4, 0.6, 2.0),
        BuildingKind::O2Generator => Vec3::new(1.4, 2.2, 1.4),
        BuildingKind::Synthesizer => Vec3::new(1.8, 1.8, 1.8),
    };
    let pos = game.0.build_ghost;
    let h = game.0.terrain.height(pos.x, pos.z);
    let t = Transform {
        translation: Vec3::new(pos.x, h + scale.y * 0.5, pos.z),
        rotation: Quat::IDENTITY,
        scale,
    };
    let mat = if game.0.build_valid {
        mats.ghost_ok.clone()
    } else {
        mats.ghost_bad.clone()
    };
    match ghost.entity {
        None => {
            let e = commands
                .spawn((GhostTag, Mesh3d(meshes.box_.clone()), MeshMaterial3d(mat), t, Visibility::Visible, InheritedVisibility::default()))
                .id();
            ghost.entity = Some(e);
        }
        Some(e) => {
            if let Ok((mut tr, mut m)) = q.get_mut(e) {
                *tr = t;
                m.0 = mat;
            }
        }
    }
}

/// Метки-столбы над важными точками.
pub fn markers_update(
    mut commands: Commands,
    game: Res<Game>,
    meshes: Res<MeshLib>,
    mats: Res<MatLib>,
    mut state: ResMut<MarkerState>,
    q: Query<Entity, With<MarkerPillar>>,
) {
    let mut key = String::new();
    for m in &game.0.marker_cache {
        key.push_str(&format!("{:.0},{:.0}:{:?};", m.pos.x, m.pos.z, m.kind));
    }
    if state.key == key {
        return;
    }
    state.key = key;
    // убрать прежние столбы
    for e in &q {
        commands.entity(e).despawn();
    }
    for m in &game.0.marker_cache {
        let mat = match m.kind {
            crate::game::MarkerKind::Capsule => mats.marker_capsule.clone(),
            crate::game::MarkerKind::Ship => mats.marker_ship.clone(),
            crate::game::MarkerKind::Field => mats.marker_field.clone(),
            crate::game::MarkerKind::Nav => mats.marker_nav.clone(),
        };
        let h = game.0.terrain.height(m.pos.x, m.pos.z);
        commands.spawn((
            MarkerPillar,
            Mesh3d(meshes.pillar.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(Vec3::new(m.pos.x, h + 140.0, m.pos.z)),
            Visibility::Visible,
            InheritedVisibility::default(),
        ));
    }
}

#[derive(Component)]
pub struct FlashTag;

/// Эффекты: вспышки метеоритов (растут и гаснут) и шрамы-кратеры.
pub fn effects_update(
    mut commands: Commands,
    game: Res<Game>,
    meshes: Res<MeshLib>,
    mats: Res<MatLib>,
    mut queue: ResMut<EffectSpawnQueue>,
    mut fx: ResMut<Effects>,
    mut flash_mats: ResMut<Assets<StandardMaterial>>,
    mut flash_q: Query<&mut Transform, With<FlashTag>>,
    time: Res<Time>,
) {
    // Спавн новых вспышек
    for (x, z, _power) in queue.queue.drain(..) {
        let h = game.0.terrain.height(x, z);
        let mat = StandardMaterial {
            base_color: Color::srgba(1.0, 0.6, 0.2, 0.9),
            emissive: LinearRgba::rgb(2.0, 1.1, 0.35),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        };
        let handle = flash_mats.add(mat);
        let e = commands
            .spawn((
                FlashTag,
                Mesh3d(meshes.sphere.clone()),
                MeshMaterial3d(handle.clone()),
                Transform::from_translation(Vec3::new(x, h + 2.0, z)).with_scale(Vec3::splat(4.0)),
                Visibility::Visible,
                InheritedVisibility::default(),
            ))
            .id();
        fx.flashes.push((e, handle, 0.0));
        // шрам на грунте
        let scar = commands
            .spawn((
                Mesh3d(meshes.cyl.clone()),
                MeshMaterial3d(mats.scar.clone()),
                Transform::from_translation(Vec3::new(x, h + 0.05, z)).with_scale(Vec3::new(9.0, 0.06, 9.0)),
                Visibility::Visible,
                InheritedVisibility::default(),
            ))
            .id();
        fx.scars.push(scar);
        if fx.scars.len() > 40 {
            let old = fx.scars.remove(0);
            commands.entity(old).despawn();
        }
    }

    // Старение вспышек
    let dt = time.delta_secs();
    let mut i = 0;
    while i < fx.flashes.len() {
        let (e, handle, age) = &mut fx.flashes[i];
        *age += dt;
        let t = (*age / 1.3).min(1.0);
        if let Ok(mut tr) = flash_q.get_mut(*e) {
            tr.scale = Vec3::splat(4.0 + 20.0 * t);
        }
        if let Some(m) = flash_mats.get_mut(handle) {
            let a = (0.9 * (1.0 - t)).max(0.0);
            m.base_color = Color::srgba(1.0, 0.6, 0.2, a);
        }
        if *age >= 1.3 {
            commands.entity(*e).despawn();
            fx.flashes.swap_remove(i);
        } else {
            i += 1;
        }
    }
}
