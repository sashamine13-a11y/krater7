//! Карта [M]: план кратера «Тихий» — отмывка рельефа (освещение СЗ),
//! цвет по секторам, подписи зон, метки POI/капсулы/корабля и точка игрока.
//! Текстура рельефа считается один раз при старте.

use bevy::ecs::relationship::RelatedSpawnerCommands;
use bevy::prelude::*;
use bevy::ui::widget::ImageNode;
use bevy::ui::{PositionType, Val};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::game::gen::Terrain;
use crate::game::regions::REGIONS;
use crate::game::gen::ObjKind;
use crate::game::Screen;
use crate::view::poi::PoiState;
use crate::view::Game;

/// Половина охвата карты (дно 2050 + стены 520).
const EXT: f32 = 2570.0;
const RES: usize = 512;
/// Размер панели на экране, px.
const SIZE: f32 = 720.0;

#[derive(Component)]
pub struct MapRoot;
#[derive(Component)]
pub struct MapDot;

#[derive(Resource)]
pub struct MapRefs {
    pub root: Entity,
    pub dot: Entity,
}

fn region_tint(name: &str) -> (f32, f32, f32) {
    if name.contains("Ледник") {
        (0.58, 0.70, 0.86)
    } else if name.contains("Дюн") {
        (0.80, 0.67, 0.47)
    } else if name.contains("Каньон") {
        (0.52, 0.48, 0.44)
    } else if name.contains("Око") {
        (0.74, 0.67, 0.57)
    } else if name.contains("Гейзер") {
        (0.70, 0.70, 0.62)
    } else if name.contains("Колумб") {
        (0.62, 0.65, 0.62)
    } else if name.contains("Хребет") {
        (0.72, 0.70, 0.66)
    } else if name.contains("Посадочн") {
        (0.72, 0.70, 0.64)
    } else if name.contains("Кладбище") {
        (0.68, 0.66, 0.62)
    } else {
        (0.63, 0.62, 0.60)
    }
}

/// Отмывка рельефа: сетка высот, свет с СЗ, тон по сектору.
fn relief_texture(terrain: &Terrain) -> Image {
    let mut hgt = vec![0.0f32; RES * RES];
    for j in 0..RES {
        for i in 0..RES {
            let x = (i as f32 + 0.5) / RES as f32 * 2.0 * EXT - EXT;
            let z = (j as f32 + 0.5) / RES as f32 * 2.0 * EXT - EXT;
            hgt[j * RES + i] = terrain.height(x, z);
        }
    }
    let mut data = Vec::with_capacity(RES * RES * 4);
    for j in 0..RES {
        for i in 0..RES {
            let x = (i as f32 + 0.5) / RES as f32 * 2.0 * EXT - EXT;
            let z = (j as f32 + 0.5) / RES as f32 * 2.0 * EXT - EXT;
            let hx = hgt[j * RES + (i + 1).min(RES - 1)] - hgt[j * RES + i.saturating_sub(1)];
            let hz = hgt[(j + 1).min(RES - 1) * RES + i]
                - hgt[j.saturating_sub(1) * RES + i];
            // свет с северо-запада (отрицательные x и z -> подъём светлее)
            let b = (0.60 + (hx + hz) * 0.55).clamp(0.30, 1.12);
            let (_, name) = crate::game::regions::region_at(x, z);
            let (r0, g0, b0) = region_tint(name);
            data.push((r0 * b * 255.0) as u8);
            data.push((g0 * b * 255.0) as u8);
            data.push((b0 * b * 255.0) as u8);
            data.push(255u8);
        }
    }
    Image::new(
        Extent3d {
            width: RES as u32,
            height: RES as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Смещение точки мира -> UV панели карты (0..1).
fn uv(x: f32, z: f32) -> (f32, f32) {
    (((x + EXT) / (2.0 * EXT)).clamp(0.0, 1.0), ((z + EXT) / (2.0 * EXT)).clamp(0.0, 1.0))
}

pub fn map_setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    game: Res<Game>,
    poi: Res<PoiState>,
    fonts: Res<crate::view::FontHandles>,
) {
    let tex = images.add(relief_texture(&game.0.terrain));
    let f = fonts.regular.clone();
    let fb = fonts.bold.clone();

    let mut dot = Entity::PLACEHOLDER;
    let root = commands
        .spawn((
            MapRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                width: Val::Px(SIZE),
                height: Val::Px(SIZE),
                margin: UiRect::new(Val::Px(-SIZE / 2.0), Val::Px(0.0), Val::Px(-SIZE / 2.0), Val::Px(0.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.94)),
            BorderRadius::all(Val::Px(10.0)),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0),
                    top: Val::Percent(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                ImageNode::new(tex),
            ));
            // Заголовок и роза ветров
            p.spawn(text_at(12.0, 8.0)).with_children(|p| {
                p.spawn(crate::view::ui::text_bundle(
                    &fb,
                    "КАРТА: КРАТЕР «ТИХИЙ» — [M]",
                    15.0,
                    Color::srgb(0.85, 0.93, 1.0),
                    bevy::text::JustifyText::Left,
                ));
            });
            p.spawn(text_at(SIZE - 30.0, 8.0)).with_children(|p| {
                p.spawn(crate::view::ui::text_bundle(
                    &fb,
                    "С",
                    16.0,
                    Color::srgb(0.95, 0.8, 0.4),
                    bevy::text::JustifyText::Left,
                ));
            });
            // Подписи секторов
            for r in REGIONS.iter() {
                let (ux, uz) = uv(r.x, r.z);
                p.spawn(text_at(ux * SIZE - 50.0, uz * SIZE + 6.0)).with_children(|p| {
                    p.spawn(crate::view::ui::text_bundle(
                        &f,
                        r.name,
                        12.0,
                        Color::srgba(0.92, 0.96, 1.0, 0.9),
                        bevy::text::JustifyText::Left,
                    ));
                });
            }
            // Метки: капсула, корабль, POI
            let cap = game.0.capsule_pos;
            dot_marker(p, uv(cap.x, cap.z), Color::srgb(0.4, 1.0, 0.6));
            if let Some(h) = game.0.objects.iter().find(|o| matches!(o.kind, ObjKind::ShipHull)) {
                dot_marker(p, uv(h.pos.x, h.pos.z), Color::srgb(1.0, 0.5, 0.2));
            }
            if poi.ready {
                for (i, pos) in poi.pos.iter().enumerate() {
                    let c = if i >= 5 {
                        Color::srgb(0.3, 0.9, 1.0)
                    } else {
                        Color::srgb(0.85, 0.85, 0.95)
                    };
                    dot_marker(p, uv(pos.x, pos.z), c);
                }
            }
        })
        .id();

    // Точка игрока (двигается каждый кадр)
    dot = commands
        .spawn((
            MapDot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                width: Val::Px(12.0),
                height: Val::Px(12.0),
                margin: UiRect::new(Val::Px(-6.0), Val::Px(0.0), Val::Px(-6.0), Val::Px(0.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(1.0, 0.75, 0.15)),
            BorderRadius::all(Val::Px(6.0)),
            Visibility::Hidden,
        ))
        .id();

    commands.insert_resource(MapRefs { root, dot });
}

/// Узел-привязка для absolutely positioned маркера внутри панели.
fn text_at(x: f32, y: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(x),
        top: Val::Px(y),
        ..default()
    }
}

/// Статичная круглая метка на карте.
fn dot_marker(p: &mut RelatedSpawnerCommands<ChildOf>, uv: (f32, f32), color: Color) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(uv.0 * 100.0),
            top: Val::Percent(uv.1 * 100.0),
            width: Val::Px(10.0),
            height: Val::Px(10.0),
            margin: UiRect::new(Val::Px(-5.0), Val::Px(0.0), Val::Px(-5.0), Val::Px(0.0)),
            ..default()
        },
        BackgroundColor(color),
        BorderRadius::all(Val::Px(5.0)),
    ));
}

/// Видимость карты и позиция игрока.
pub fn map_update(
    game: Res<Game>,
    refs: Res<MapRefs>,
    mut q_vis: Query<&mut Visibility>,
    mut q_node: Query<&mut Node>,
) {
    let g = &game.0;
    let show = g.map_open && matches!(g.screen, Screen::Play);
    let want = if show { Visibility::Visible } else { Visibility::Hidden };
    for e in [refs.root, refs.dot] {
        if let Ok(mut v) = q_vis.get_mut(e) {
            if *v != want {
                *v = want;
            }
        }
    }
    if !show {
        return;
    }
    let (ux, uz) = uv(g.player.pos.x, g.player.pos.z);
    if let Ok(mut n) = q_node.get_mut(refs.dot) {
        n.left = Val::Percent(ux * 100.0);
        n.top = Val::Percent(uz * 100.0);
    }
}
