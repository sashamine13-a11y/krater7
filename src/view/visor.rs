//! Визор шлема: рамка, виньетка, царапины, иней на морозе и тревожная
//! красная пульсация при критичных показателях. Чистый UI-слой поверх 3D
//! (текстуры генерируются при запуске — внешних ассетов нет).

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::widget::ImageNode;
use bevy::ui::{PositionType, Val};

use crate::game::Screen;
use crate::view::Game;

#[derive(Component)]
pub struct VisorVignette;
#[derive(Component)]
pub struct VisorFrost;
#[derive(Component)]
pub struct VisorAlert;

#[derive(Resource)]
pub struct VisorRefs {
    pub vignette: Entity,
    pub frost: Entity,
    pub alert: Entity,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgba_image(w: usize, h: usize, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn hash2(x: i32, y: i32) -> f32 {
    let n = (x * 374761393 + y * 668265263) as u32;
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) >> 8) as f32 / 16777216.0
}

/// Гладкий value-noise (билинейная интерполяция хеша по сетке cell px).
fn vnoise(x: f32, y: f32, cell: f32) -> f32 {
    let gx = x / cell;
    let gy = y / cell;
    let x0 = gx.floor() as i32;
    let y0 = gy.floor() as i32;
    let fx = gx - gx.floor();
    let fy = gy - gy.floor();
    let sx = smooth(fx);
    let sy = smooth(fy);
    let a = hash2(x0, y0);
    let b = hash2(x0 + 1, y0);
    let c = hash2(x0, y0 + 1);
    let d = hash2(x0 + 1, y0 + 1);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

/// Расстояние от точки до отрезка (px).
fn seg_dist(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len2 = dx * dx + dy * dy;
    let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
    let cx = x0 + t * dx;
    let cy = y0 + t * dy;
    ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt()
}

/// Виньетка + рамка шлема + дуга-отражение + статичные царапины.
fn visor_texture() -> Image {
    let w = 512usize;
    let h = 512usize;
    let mut data = Vec::with_capacity(w * h * 4);
    let scratches: [(f32, f32, f32, f32); 8] = [
        (60.0, 80.0, 180.0, 300.0),
        (300.0, 55.0, 425.0, 190.0),
        (120.0, 400.0, 265.0, 468.0),
        (360.0, 330.0, 472.0, 420.0),
        (205.0, 150.0, 298.0, 242.0),
        (78.0, 220.0, 142.0, 330.0),
        (428.0, 148.0, 483.0, 262.0),
        (258.0, 382.0, 348.0, 458.0),
    ];
    for y in 0..h {
        for x in 0..w {
            let nx = x as f32 / (w - 1) as f32 * 2.0 - 1.0;
            let ny = y as f32 / (h - 1) as f32 * 2.0 - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let mut a = smooth((r - 0.55) / 0.45) * 0.42;
            // жёсткий обод рамки по краям
            if r > 1.10 {
                a = a.max(0.55 + (r - 1.10) * 2.0);
            }
            // дуга-отражение: светлое пятно слева сверху у кромки
            let dot = (nx * -0.62 + ny * 0.78) / r.max(0.001);
            if r > 0.86 && r < 1.12 && dot > 0.55 {
                a += (dot - 0.55) * 0.22;
            }
            // царапины
            for (x0, y0, x1, y1) in scratches {
                let d = seg_dist(x as f32, y as f32, x0, y0, x1, y1);
                a += (-d * d / 70.0).exp() * 0.10;
            }
            a = a.clamp(0.0, 0.94);
            data.extend_from_slice(&[8, 11, 18, (a * 255.0) as u8]);
        }
    }
    rgba_image(w, h, data)
}

/// Иней: светлые кристаллы в углах при сильном морозе — гладкий шум
/// в двух октавах, центр экрана всегда чистый.
fn frost_texture() -> Image {
    let w = 512usize;
    let h = 512usize;
    let mut data = Vec::with_capacity(w * h * 4);
    let corners: [(f32, f32); 4] = [(0.0, 0.0), (511.0, 0.0), (0.0, 511.0), (511.0, 511.0)];
    let corner_r = 512.0 * 0.30;
    for y in 0..h {
        for x in 0..w {
            let mut mask = 0.0f32;
            for (cx, cy) in corners {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                mask = mask.max(smooth((corner_r - d) / (corner_r * 0.35)));
            }
            let n = 0.62 * vnoise(x as f32, y as f32, 26.0) + 0.38 * vnoise(x as f32, y as f32, 7.0);
            // кристалл блестит на пиках шума
            let sparkle = if n > 0.62 { (n - 0.62) * 2.2 } else { 0.0 };
            let a = (mask * (n * 0.55 + sparkle)).clamp(0.0, 0.72);
            data.extend_from_slice(&[209, 224, 244, (a * 255.0) as u8]);
        }
    }
    rgba_image(w, h, data)
}

/// Тревожная красная кромка (пульсирует при критичном O2/здоровье).
fn alert_texture() -> Image {
    let w = 512usize;
    let h = 512usize;
    let mut data = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let nx = x as f32 / (w - 1) as f32 * 2.0 - 1.0;
            let ny = y as f32 / (h - 1) as f32 * 2.0 - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let a = smooth((r - 0.60) / 0.40) * 0.85;
            data.extend_from_slice(&[217, 15, 10, (a * 255.0) as u8]);
        }
    }
    rgba_image(w, h, data)
}

fn spawn_layer<T: Component>(
    commands: &mut Commands,
    img: Handle<Image>,
    alpha0: f32,
    tag: T,
) -> Entity {
    commands
        .spawn((
            tag,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(0.0),
                top: Val::Percent(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            ImageNode {
                color: Color::srgba(1.0, 1.0, 1.0, alpha0),
                ..ImageNode::new(img)
            },
        ))
        .id()
}

pub fn visor_setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let vignette = spawn_layer(&mut commands, images.add(visor_texture()), 1.0, VisorVignette);
    let frost = spawn_layer(&mut commands, images.add(frost_texture()), 0.0, VisorFrost);
    let alert = spawn_layer(&mut commands, images.add(alert_texture()), 0.0, VisorAlert);
    commands.insert_resource(VisorRefs {
        vignette,
        frost,
        alert,
    });
}

/// Динамика визора: тревожный пульс, иней, усиление виньетки.
pub fn visor_update(
    game: Res<Game>,
    time: Res<Time>,
    refs: Res<VisorRefs>,
    mut q_img: Query<&mut ImageNode>,
    mut q_vis: Query<&mut Visibility>,
) {
    let g = &game.0;
    let play = matches!(g.screen, Screen::Play);
    let want = if play { Visibility::Visible } else { Visibility::Hidden };
    for e in [refs.vignette, refs.frost, refs.alert] {
        if let Ok(mut v) = q_vis.get_mut(e) {
            if *v != want {
                *v = want;
            }
        }
    }
    if !play {
        return;
    }
    let t = time.elapsed_secs();
    let s = &g.player.stats;
    let danger = (((40.0 - s.o2) / 40.0).max((40.0 - s.hp) / 40.0)).clamp(0.0, 1.0);
    if let Ok(mut img) = q_img.get_mut(refs.vignette) {
        img.color = Color::srgba(1.0, 1.0, 1.0, 1.0 + danger * 0.35);
    }
    if let Ok(mut img) = q_img.get_mut(refs.alert) {
        let pulse = 0.55 + 0.45 * (t * 4.6).sin();
        img.color = Color::srgba(1.0, 1.0, 1.0, danger * pulse);
    }
    if let Ok(mut img) = q_img.get_mut(refs.frost) {
        // иней начинается глубже −55 °C (глубокая ночь), максимум к −96 °C
        let temp = g.temp();
        let a = ((-55.0 - temp) / 41.0).clamp(0.0, 1.0);
        img.color = Color::srgba(1.0, 1.0, 1.0, a);
    }
}
