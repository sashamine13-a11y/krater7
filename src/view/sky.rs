//! Небо: планета «Ардан» в точном угловом размере, солнце, звёзды, свет и туман.
//!
//! Планета: реальный сфера-меш радиусом R = D·tan(θ/2) на дистанции D = 30 км,
//! θ = 2·atan(7500/250000) = 3.435° — как 15 000 км на дистанции 250 000 км.
//! Освещение направленным светом даёт естественный терминатор.

use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, SphereKind, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::game::survival::sun_factor;
use crate::view::Game;

/// Дистанция до небесных объектов (м) — численно безопасная замена 250 000 км.
const SKY_DIST: f32 = 30_000.0;
/// Радиус планеты: D·tan(θ/2), θ = 2·atan(7500/250000) ≈ 3.435° → ≈900 м.
pub const PLANET_RADIUS: f32 = 900.27;
const STAR_DIST: f32 = 45_000.0;

fn rng_next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn rnd01(state: &mut u64) -> f32 {
    (rng_next(state) >> 40) as f32 / (1u64 << 24) as f32
}

/// Текстура планеты: красные полосы, шум, полярные шапки.
fn planet_texture() -> Image {
    let w = 512usize;
    let h = 256usize;
    let mut data = Vec::with_capacity(w * h * 4);
    let mut st: u64 = 0xA11CE_5EED;
    // полосы: базовый тон меняется по широте
    let bands: [f32; 5] = [0.0, 0.22, 0.45, 0.68, 0.9];
    let band_tone: [[f32; 3]; 5] = [
        [0.62, 0.30, 0.16],
        [0.72, 0.38, 0.18],
        [0.55, 0.25, 0.14],
        [0.75, 0.42, 0.22],
        [0.58, 0.28, 0.15],
    ];
    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            // выбор полосы по широте с шумным смещением
            let wob = (v * 22.0).sin() * 0.015 + rnd01(&mut st) * 0.01;
            let mut tone = band_tone[4];
            for (i, b) in bands.iter().enumerate() {
                if v + wob < *b + 0.12 {
                    tone = band_tone[i];
                    break;
                }
            }
            // пятна/шум яркости
            let n = rnd01(&mut st);
            let m = 0.9 + 0.2 * n + 0.06 * (u * 40.0).sin();
            // полярные шапки (светлые)
            let cap = ((v - 0.5).abs() - 0.42).max(0.0) * 12.0;
            let cap_f = (cap).min(1.0);
            let r = (tone[0] * m + cap_f * 0.3).min(1.0);
            let g = (tone[1] * m + cap_f * 0.28).min(1.0);
            let b = (tone[2] * m + cap_f * 0.25).min(1.0);
            data.extend_from_slice(&[(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]);
        }
    }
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

/// Меш звёздного неба: маленькие сферки-звёзды на большой сфере, объединённые
/// в одну геометрию. Направления распределены равномерно по площади сферы
/// (z = 2u−1), поэтому нет сплющивания у полюсов и «швов» текстуры.
/// Цвета — как спектральные классы реальных звёзд (M/K/G/F/B), яркость —
/// степенное распределение (много слабых, мало ярких), 38% звёзд собраны
/// в наклонный «Млечный пояс».
fn stars_mesh() -> Mesh {
    let base = Sphere::new(1.0)
        .mesh()
        .ico(0)
        .expect("единичная икосфера всегда валидна");
    let base_pos: Vec<[f32; 3]> = match base.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => Vec::new(),
    };
    let base_idx: Vec<u32> = match base.indices() {
        Some(Indices::U32(v)) => v.clone(),
        Some(Indices::U16(v)) => v.iter().map(|i| *i as u32).collect(),
        _ => Vec::new(),
    };

    let band_n = Vec3::new(0.42, 0.55, 0.72).normalize();
    let mut st: u64 = 0x57A2_0002;
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nor: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();

    for i in 0..1800usize {
        let z = 2.0 * rnd01(&mut st) - 1.0;
        let phi = rnd01(&mut st) * std::f32::consts::TAU;
        let rr = (1.0 - z * z).sqrt();
        let mut dir = Vec3::new(rr * phi.cos(), z, rr * phi.sin());
        let in_band = i % 100 < 38;
        if in_band {
            // притянуть к плоскости «Млечного пути» (остаётся в переднем полушарии сферы)
            dir = (dir - band_n * dir.dot(band_n) * 0.86).normalize();
        }
        let mut b = rnd01(&mut st).powf(1.6);
        if in_band {
            b *= 0.55;
        }
        let rad = 26.0 + 118.0 * b * b;
        let cu = rnd01(&mut st);
        let (cr, cg, cb) = if cu < 0.05 {
            (1.0, 0.55, 0.42) // M — красноватые
        } else if cu < 0.15 {
            (1.0, 0.78, 0.58) // K — оранжевые
        } else if cu < 0.32 {
            (1.0, 0.93, 0.78) // G — жёлто-белые
        } else if cu < 0.58 {
            (1.0, 0.98, 0.95) // F/A — белые
        } else {
            (0.82, 0.90, 1.0) // B — голубовато-белые
        };
        let j = 0.94 + 0.12 * rnd01(&mut st);
        let iv = 0.75 + 0.5 * b;
        let center = dir * STAR_DIST;
        let v0 = pos.len() as u32;
        for p in &base_pos {
            pos.push([
                p[0] * rad + center.x,
                p[1] * rad + center.y,
                p[2] * rad + center.z,
            ]);
            nor.push([dir.x, dir.y, dir.z]);
            col.push([cr * j * iv, cg * j * iv, cb * j * iv, 1.0]);
        }
        for k in &base_idx {
            idx.push(v0 + *k);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

#[derive(Resource)]
pub struct SkyRefs {
    pub planet: Entity,
    pub sun: Entity,
    pub glow: Entity,
    pub stars: Entity,
    pub light: Entity,
    /// Отражённый от реголита свет с противоположной от солнца стороны
    /// (заливает теневую сторону вала читаемым серым, теней не отбрасывает).
    pub fill: Entity,
}

pub fn sky_setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let planet_tex = images.add(planet_texture());

    // Планета: гладкая сфера 96×48 сегментов (без гранёного силуэта и стянутых полюсов)
    let planet_mesh = meshes.add(
        Sphere::new(PLANET_RADIUS)
            .mesh()
            .kind(SphereKind::Uv {
                sectors: 96,
                stacks: 48,
            })
            .build(),
    );
    let planet_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(planet_tex.clone()),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        fog_enabled: false,
        // слабое собственное свечение: планета различима и ночью
        emissive: LinearRgba::rgb(0.16, 0.14, 0.13),
        emissive_texture: Some(planet_tex),
        ..default()
    });
    let planet = commands
        .spawn((
            Mesh3d(planet_mesh),
            MeshMaterial3d(planet_mat),
            Transform::from_translation(Vec3::new(0.0, 20000.0, -SKY_DIST)),
        ))
        .id();

    // Солнце: диск + гало
    let sun_mesh = meshes.add(Rectangle::new(300.0, 300.0));
    let sun_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.35, 1.25, 0.95),
        emissive: LinearRgba::rgb(1.35, 1.25, 0.95),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let sun = commands
        .spawn((Mesh3d(sun_mesh), MeshMaterial3d(sun_mat.clone()), Transform::IDENTITY))
        .id();
    let glow_mesh = meshes.add(Rectangle::new(1700.0, 1700.0));
    let glow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.2, 1.0, 0.7, 0.16),
        emissive: LinearRgba::rgb(1.2, 1.0, 0.7),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let glow = commands
        .spawn((Mesh3d(glow_mesh), MeshMaterial3d(glow_mat), Transform::IDENTITY))
        .id();

    // Звёзды: единая геометрия 1500 сферок, равномерно по всей небесной сфере
    let star_mesh = meshes.add(stars_mesh());
    let star_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let stars = commands
        .spawn((Mesh3d(star_mesh), MeshMaterial3d(star_mat), Transform::IDENTITY))
        .id();

    let light = commands
        .spawn((
            DirectionalLight {
                shadows_enabled: true,
                illuminance: 11000.0,
                ..default()
            },
            Transform::IDENTITY,
        ))
        .id();

    let fill = commands
        .spawn((
            DirectionalLight {
                shadows_enabled: false,
                illuminance: 300.0,
                ..default()
            },
            Transform::IDENTITY,
        ))
        .id();

    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.9, 0.85, 1.0),
        brightness: 25.0,
        affects_lightmapped_meshes: false,
    });

    commands.insert_resource(SkyRefs {
        planet,
        sun,
        glow,
        stars,
        light,
        fill,
    });
}

/// Обновление неба каждый кадр: позиции объектов, свет, туман, окружение.
pub fn sky_update(
    game: Res<Game>,
    sky: Res<SkyRefs>,
    mut q: Query<&mut Transform>,
    mut fog_q: Query<&mut DistanceFog>,
    mut ambient: ResMut<AmbientLight>,
    mut light_q: Query<&mut DirectionalLight>,
) {
    let cam = game.eye_pos_vec3();
    let sf = sun_factor(game.0.hour());
    // Планета
    let pd = game.0.planet_dir();
    if let Ok(mut t) = q.get_mut(sky.planet) {
        t.translation = cam + Vec3::new(pd.x, pd.y, pd.z) * SKY_DIST;
        t.look_at(cam, Vec3::Y);
    }
    // Солнце и гало (биллборды к камере)
    let sd = game.0.sun_dir();
    let sd3 = Vec3::new(sd.x, sd.y, sd.z);
    let sun_pos = cam + sd3 * SKY_DIST;
    for e in [sky.sun, sky.glow] {
        if let Ok(mut t) = q.get_mut(e) {
            t.translation = sun_pos;
            t.look_at(cam, Vec3::Y);
        }
    }

    // Звёзды следуют за камерой
    if let Ok(mut t) = q.get_mut(sky.stars) {
        t.translation = cam;
    }

    // Направленный свет: от солнца на сцену
    if let Ok(mut t) = q.get_mut(sky.light) {
        t.translation = cam + sd3 * 400.0;
        t.look_at(cam, Vec3::Y);
    }
    // Bounce-свет: с противоположной стороны, приподнят — заливает тени
    let mut fh = Vec3::new(-sd3.x, 0.0, -sd3.z);
    if fh.length_squared() < 0.04 {
        fh = Vec3::new(1.0, 0.0, 0.0);
    }
    fh = fh.normalize();
    let fill_dir = Vec3::new(fh.x, 0.55, fh.z).normalize();
    if let Ok(mut t) = q.get_mut(sky.fill) {
        t.translation = cam + fill_dir * 400.0;
        t.look_at(cam, Vec3::Y);
    }
    if let Ok(mut dl) = light_q.get_mut(sky.light) {
        dl.illuminance = 800.0 + 11200.0 * sf;
    }
    if let Ok(mut dl) = light_q.get_mut(sky.fill) {
        dl.illuminance = 220.0 + 880.0 * sf;
    }
    // Окружение: отражённый от реголита свет, ночь заметно темнее
    ambient.brightness = 60.0 + 240.0 * sf;

    // Туман: пылевая буря
    let storm = game.0.hazards.storm_active();
    let target_density = if storm { 0.05 } else { 0.0004 };
    if let Ok(mut fog) = fog_q.single_mut() {
        let cur = match fog.falloff {
            FogFalloff::Exponential { density } => density,
            _ => 0.0,
        };
        let next = cur + (target_density - cur) * 0.06;
        fog.falloff = FogFalloff::Exponential { density: next };
        fog.color = if storm {
            Color::srgb(0.42, 0.33, 0.26)
        } else {
            Color::srgb(0.0, 0.0, 0.0)
        };
    }
}

/// Видимость солнца/гало отдельной системой (Visibility на сущностях).
pub fn sky_visibility(
    game: Res<Game>,
    sky: Res<SkyRefs>,
    mut vis_q: Query<&mut Visibility>,
) {
    let sd = game.0.sun_dir();
    let sun_vis = if sd.y > -0.03 { Visibility::Visible } else { Visibility::Hidden };
    if let Ok(mut v) = vis_q.get_mut(sky.sun) {
        *v = sun_vis;
    }
    if let Ok(mut v) = vis_q.get_mut(sky.glow) {
        *v = sun_vis;
    }
}
