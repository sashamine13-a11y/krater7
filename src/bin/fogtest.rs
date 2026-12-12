//! Минимальный тест DistanceFog под llvmpipe: плоскость 100×100 м + камера
//! с красным туманом Linear { 0, 10 } — всё дальше 10 м должно стать красным.

use bevy::prelude::*;
use bevy::pbr::DistanceFog;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "fogtest".into(),
                resolution: (640.0, 480.0).into(),
                ..default()
            }),
            ..default()
        }).set(bevy::render::RenderPlugin {
            render_creation: bevy::render::settings::RenderCreation::Automatic(bevy::render::settings::WgpuSettings {
                backends: Some(bevy::render::settings::Backends::VULKAN),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: 1.2,
            near: 0.3,
            far: 60000.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 2.0, 6.0).looking_at(Vec3::new(0.0, 0.0, -20.0), Vec3::Y),
        DistanceFog {
            color: Color::srgb(1.0, 0.0, 0.0),
            falloff: bevy::pbr::FogFalloff::Linear { start: 2.0, end: 15.0 },
            ..default()
        },
    ));
    commands.spawn((DirectionalLight::default(), Transform::from_xyz(4.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y)));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(200.0, 200.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.45, 0.25),
            reflectance: 0.0,
            ..default()
        })),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(2.0, 2.0, 2.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.3, 0.8),
            ..default()
        })),
        Transform::from_xyz(0.0, 1.0, -6.0),
    ));
}
