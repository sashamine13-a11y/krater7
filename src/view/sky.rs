//! Небо: планета «Ардан» в субнаутическом масштабе, градиентный купол,
//! солнце, звёзды, свет и туман.
//!
//! Планета в 15 раз крупнее реального углового размера (кинематографический
//! вид «как 4546C в Subnautica»): R = 13 504 м на D = 30 км → ≈48°.
//! Освещение направленным светом даёт естественный терминатор, эмиссия —
//! видимость ночью. Купол — вертикальный градиент (небо не «чёрная дыра»).

use bevy::pbr::{DirectionalLightShadowMap, DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, SphereKind, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::game::survival::{eclipse_factor, sun_factor};
use crate::view::settings::Settings;
use crate::view::Game;

/// Дистанция до небесных объектов (м) — численно безопасная замена 250 000 км.
const SKY_DIST: f32 = 30_000.0;
/// Радиус планеты: в 15 раз крупнее реальной пропорции (900 м) — ≈48° на 30 км,
/// нижний край уходит за горизонт — планета «висит» над валом, как в Subnautica.
pub const PLANET_RADIUS: f32 = 13_504.0;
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

/// Текстура планеты: полосы, штормовые вихри и шапки (numpy-генерация,
/// scripts/gen_textures.py; mip-цепочка и Repeat — в tex_from_raw).
fn planet_texture() -> Image {
    crate::view::props::tex_from_raw(include_bytes!("../../assets/textures/planet.bin"), 1024, 512)
}

/// Градиентная текстура купола 1×256: от зенита (тёмно-синий) к горизонту
/// (пыльная дымка) — небо перестаёт быть «чёрной дырой» при взгляде вверх.
fn sky_dome_texture() -> Image {
    let w = 1usize;
    let h = 256usize;
    let mut data = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let v = y as f32 / (h - 1) as f32; // 0 = верх купола (зенит), 1 = низ (горизонт)
        let t = smoothstep(v);
        // зенит (20,24,38)/255 → горизонт (150,158,172)/255, лёгкий тёплый оттенок у горизонта
        let r = (0.055 + t * 0.50).clamp(0.0, 1.0);
        let g = (0.062 + t * 0.50).clamp(0.0, 1.0);
        let b = (0.085 + t * 0.48).clamp(0.0, 1.0);
        data.extend_from_slice(&[(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]);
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

/// Атмосферное кольцо планеты 256×256: тонкий яркий лимб у края диска
/// (диск R занимает r_uv = 1/1.25 = 0.80 квадрата) + мягкий внешний ореол.
fn limb_texture() -> Image {
    let s = 256usize;
    let mut data = Vec::with_capacity(s * s * 4);
    for y in 0..s {
        for x in 0..s {
            let dx = (x as f32 + 0.5) / s as f32 - 0.5;
            let dy = (y as f32 + 0.5) / s as f32 - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0; // 0.5 — край квадрата
            let limb = 0.85 * (-((r - 0.812) / 0.045).powi(2)).exp();
            let halo = 0.16 * (-((r - 0.855) / 0.10).powi(2)).exp();
            let a = (limb + halo).clamp(0.0, 1.0);
            let (cr, cg, cb) = (0.72, 0.80, 1.0); // холодное рассеяние атмосферы
            data.extend_from_slice(&[
                (cr * 255.0) as u8,
                (cg * 255.0) as u8,
                (cb * 255.0) as u8,
                (a * 255.0) as u8,
            ]);
        }
    }
    Image::new(
        Extent3d {
            width: s as u32,
            height: s as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    /// Биллборд атмосферного лимба планеты.
    pub planet_glow: Entity,
    pub sun: Entity,
    pub glow: Entity,
    pub stars: Entity,
    /// Градиентный купол неба (фон за звёздами).
    pub sky_bg: Entity,
    pub sky_bg_mat: Handle<StandardMaterial>,
    pub light: Entity,
    /// Отражённый от реголита свет с противоположной от солнца стороны
    /// (заливает теневую сторону вала читаемым серым, теней не отбрасывает).
    pub fill: Entity,
    /// Вспышка на лимбе Ардана (редкие выбросы на краю диска).
    pub limb_flare: Entity,
    pub limb_flare_mat: Handle<StandardMaterial>,
    /// Дрейфующая пыль у земли: признаки ветра и объёма воздуха.
    pub dust: Vec<Entity>,
    pub dust_off: Vec<Vec3>,
}

/// Видимые метеоры в небе (во время предупреждения/обстрела потока).
#[derive(Resource)]
pub struct MeteorFx {
    pub ents: Vec<Entity>,
    pub mats: Vec<Handle<StandardMaterial>>,
    pub actives: Vec<Option<MeteorState>>,
    pub next: f32,
}

pub struct MeteorState {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
}

pub fn sky_setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    settings: Res<Settings>,
) {
    let planet_tex = images.add(planet_texture());
    // пыль: 140 крошечных незатеняемых квads, дрейфуют вокруг камеры
    let dust_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.88, 0.76, 0.13),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let dust_plane = meshes.add(Plane3d::default().mesh().size(0.07, 0.07));
    let mut dust_ents = Vec::new();
    let mut dust_off = Vec::new();
    for k in 0..140 {
        let e = commands.spawn((
            Mesh3d(dust_plane.clone()),
            MeshMaterial3d(dust_mat.clone()),
            Transform::from_xyz(0.0, -1000.0, 0.0),
        )).id();
        dust_ents.push(e);
        dust_off.push(Vec3::new(
            crate::game::rng::hash2(k as i64, 11, 0xD0) as f32 * 44.0 - 22.0,
            0.4 + crate::game::rng::hash2(k as i64, 12, 0xD0) as f32 * 2.6,
            crate::game::rng::hash2(k as i64, 13, 0xD0) as f32 * 44.0 - 22.0,
        ));
    }

    // Планета: гладкая сфера 128×64 сегментов — при угловом размере ≈48° силуэт ровный
    let planet_mesh = meshes.add(
        Sphere::new(PLANET_RADIUS)
            .mesh()
            .kind(SphereKind::Uv {
                sectors: 128,
                stacks: 64,
            })
            .build(),
    );
    let planet_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(planet_tex.clone()),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        fog_enabled: false,
        // слабое собственное свечение: видимость ночью, а дневная сторона и
        // терминатор — от реального направленного света солнца (фазы!)
        emissive: LinearRgba::rgb(0.13, 0.115, 0.105),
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

    // Атмосферный лимб: биллборд-кольцо вокруг силуэта планеты (тонкое яркое
    // кольцо чуть за краем диска + мягкий ореол). Диск закрывает центр квадрата
    // своим depth — видно только кольцо за силуэтом.
    let planet_glow_mesh = meshes.add(Rectangle::new(PLANET_RADIUS * 2.5, PLANET_RADIUS * 2.5));
    let planet_glow_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(limb_texture())),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let planet_glow = commands
        .spawn((Mesh3d(planet_glow_mesh), MeshMaterial3d(planet_glow_mat), Transform::IDENTITY))
        .id();

    // Купол неба: большая сфера изнутри с вертикальным градиентом
    let bg_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(sky_dome_texture())),
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let sky_bg = commands
        .spawn((
            Mesh3d(meshes.add(
                Sphere::new(48_000.0).mesh().kind(SphereKind::Uv { sectors: 48, stacks: 24 }).build(),
            )),
            MeshMaterial3d(bg_mat.clone()),
            Transform::IDENTITY,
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

    // Вспышка на лимбе планеты: световой выброс на краю диска
    let flare_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.25, 0.9, 0.55, 0.0),
        emissive: LinearRgba::rgb(1.25, 0.9, 0.55),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let limb_flare = commands
        .spawn((
            Mesh3d(meshes.add(Rectangle::new(900.0, 900.0))),
            MeshMaterial3d(flare_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
        ))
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

    // Смягчаем артефакты теней (полосы/кляксы на низком солнце)
    let light = commands
        .spawn((
            DirectionalLight {
                shadows_enabled: settings.shadows > 0,
                illuminance: 11000.0,
                shadow_depth_bias: 0.03,
                shadow_normal_bias: 2.2,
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

    // Метеоры: пул из 12 светящихся штрихов
    let mut fx = MeteorFx {
        ents: Vec::new(),
        mats: Vec::new(),
        actives: Vec::new(),
        next: 0.0,
    };
    let meteor_mesh = meshes.add(Cuboid::new(0.4, 0.4, 60.0));
    for _ in 0..12 {
        let m = materials.add(StandardMaterial {
            base_color: Color::srgba(0.85, 0.88, 1.0, 0.0),
            emissive: LinearRgba::rgb(1.1, 1.15, 1.3),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(meteor_mesh.clone()),
                MeshMaterial3d(m.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
            ))
            .id();
        fx.ents.push(e);
        fx.mats.push(m);
        fx.actives.push(None);
    }
    commands.insert_resource(fx);

    commands.insert_resource(SkyRefs {
        planet,
        planet_glow,
        sun,
        glow,
        stars,
        sky_bg,
        sky_bg_mat: bg_mat,
        light,
        fill,
        limb_flare,
        limb_flare_mat: flare_mat,
        dust: dust_ents,
        dust_off,
    });
}

/// Применение настроек теней на лету: размер карты и вкл/выкл.
pub fn settings_apply(
    settings: Res<Settings>,
    sky: Res<SkyRefs>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut light_q: Query<&mut DirectionalLight>,
) {
    if !settings.is_changed() {
        return;
    }
    let size: usize = if settings.shadows == 0 { 1024 } else { settings.shadows as usize };
    if shadow_map.size != size {
        shadow_map.size = size;
    }
    if let Ok(mut dl) = light_q.get_mut(sky.light) {
        dl.shadows_enabled = settings.shadows > 0;
    }
    settings.save();
}

/// Обновление неба каждый кадр: позиции объектов, свет, туман, окружение.
pub fn sky_update(
    game: Res<Game>,
    sky: Res<SkyRefs>,
    mut q: Query<&mut Transform>,
    mut fog_q: Query<&mut DistanceFog>,
    mut ambient: ResMut<AmbientLight>,
    mut light_q: Query<&mut DirectionalLight>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let cam = game.eye_pos_vec3();
    let h = game.0.hour();
    // дрейф пыли: медленный снос по ветру + вертикальное дыхание
    let tt = game.0.time_s * 0.35;
    for (k, e) in sky.dust.iter().enumerate() {
        let off = sky.dust_off[k];
        if let Ok(mut tr) = q.get_mut(*e) {
            let wob = (tt * 0.9 + k as f32 * 2.7).sin() * 0.6;
            tr.translation = Vec3::new(
                cam.x + off.x + (tt * 0.5 + k as f32).sin() * 3.0,
                cam.y + off.y * 0.4 + wob * 0.3,
                cam.z + off.z + (tt * 0.4 + k as f32 * 1.3).cos() * 3.0,
            );
        }
    }
    let h = game.0.hour();
    // Затмение Ардана: свет и окружение гаснут в окне 12:30–14:00
    let ec = eclipse_factor(h);
    let sf = sun_factor(h) * ec;
    // Планета и её атмосферный лимб
    let pd = game.0.planet_dir();
    for e in [sky.planet, sky.planet_glow] {
        if let Ok(mut t) = q.get_mut(e) {
            t.translation = cam + Vec3::new(pd.x, pd.y, pd.z) * SKY_DIST;
            t.look_at(cam, Vec3::Y);
        }
    }
    // Вспышка на лимбе: раз в 3 игровых часа на ~1 игровой минуте
    let hc = game.0.hour() % 3.0;
    let fa = if hc < 0.05 {
        ((hc / 0.05) * std::f32::consts::PI).sin().max(0.0) * 0.75
    } else {
        0.0
    };
    if let Ok(mut t) = q.get_mut(sky.limb_flare) {
        let side = Vec3::new(pd.z, 0.0, -pd.x).normalize_or_zero();
        t.translation = cam
            + Vec3::new(pd.x, pd.y, pd.z) * SKY_DIST
            + side * (PLANET_RADIUS * 0.72);
        t.look_at(cam, Vec3::Y);
    }
    if let Some(m) = mats.get_mut(&sky.limb_flare_mat) {
        m.base_color = Color::srgba(1.25, 0.9, 0.55, fa);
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
    // Купол неба следует за камерой; градиент постоянный — без дневного
    // осветления (свет меняют только солнце/заливка/окружение)
    if let Ok(mut t) = q.get_mut(sky.sky_bg) {
        t.translation = cam;
    }
    if let Some(m) = mats.get_mut(&sky.sky_bg_mat) {
        // купол гаснет при затмении вместе со светом
        let dk = 0.25 + 0.75 * ec;
        m.base_color = Color::srgb(dk, 1.02 * dk, 1.10 * dk);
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

    // Аэрозольная дымка у горизонта (воздушная перспектива, глубина кадра)
    // + плотный коричневый вал в пылевую бурю.
    let storm = game.0.hazards.storm_active();
    let target_density = if storm { 0.045 } else { 0.00022 };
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
            Color::srgb(0.72, 0.70, 0.66)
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
    // Вспышка лимба видна только в окне
    let hc = game.0.hour() % 3.0;
    if let Ok(mut v) = vis_q.get_mut(sky.limb_flare) {
        let want = if hc < 0.05 { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
}

/// Видимые метеоры: во время предупреждения и обстрела в небе летят
/// светящиеся штрихи (пул из 12).
pub fn sky_meteors(
    game: Res<Game>,
    time: Res<Time>,
    mut fx: ResMut<MeteorFx>,
    mut q_t: Query<&mut Transform>,
    mut q_v: Query<&mut Visibility>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs();
    let cam = game.eye_pos_vec3();
    let t = time.elapsed_secs();
    let event = game.0.hazards.meteor_barrage() || game.0.hazards.meteor_warning();
    if event {
        fx.next -= dt;
        if fx.next <= 0.0 {
            fx.next = 1.0 + (t * 73.7).fract() * 2.4;
            if let Some(i) = (0..fx.actives.len()).find(|i| fx.actives[*i].is_none()) {
                let r1 = (t * 131.3 + i as f32 * 17.9).fract();
                let r2 = (t * 217.7 + i as f32 * 31.1).fract();
                let a = r1 * std::f32::consts::TAU;
                let r0 = 180.0 + r2 * 260.0;
                let y0 = 360.0 + r2 * 200.0;
                let pos = cam + Vec3::new(a.cos() * r0, y0, a.sin() * r0);
                let dir = Vec3::new(-a.sin(), -0.24 - r1 * 0.22, a.cos()).normalize();
                fx.actives[i] = Some(MeteorState {
                    pos,
                    vel: dir * (250.0 + r2 * 130.0),
                    life: 1.35,
                });
            }
        }
    }
    for i in 0..fx.ents.len() {
        let Some(mut st) = fx.actives[i].take() else {
            continue;
        };
        st.pos += st.vel * dt;
        st.life -= dt;
        if st.life <= 0.0 {
            // слот освобождён — гасим сущность
            if let Ok(mut v) = q_v.get_mut(fx.ents[i]) {
                *v = Visibility::Hidden;
            }
            continue;
        }
        if let Ok(mut tr) = q_t.get_mut(fx.ents[i]) {
            tr.translation = st.pos;
            tr.look_at(st.pos + st.vel, Vec3::Y);
        }
        if let Ok(mut v) = q_v.get_mut(fx.ents[i]) {
            *v = Visibility::Visible;
        }
        if let Some(m) = mats.get_mut(&fx.mats[i]) {
            let a = (st.life / 1.35)
                .min((1.35 - st.life) * 5.0)
                .clamp(0.0, 1.0)
                * 0.85;
            m.base_color = Color::srgba(0.85, 0.88, 1.0, a);
        }
        fx.actives[i] = Some(st);
    }
}
