//! Пропсы мира: минералы (в том числе в скалах), обломки-архетипы, зонды,
//! спутники, постройки, стартовые наборы, эффекты. Всё из примитивов Bevy,
//! материалы с процедурными текстурами (mip-цепочка + анизотропия).

use std::collections::HashMap;

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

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
    pub cone: Handle<Mesh>,
    /// Дисторсиированные валуны (два варианта).
    pub rock1: Handle<Mesh>,
    pub rock2: Handle<Mesh>,
    pub rock3: Handle<Mesh>,
    pub rock4: Handle<Mesh>,
    pub rock5: Handle<Mesh>,
    pub crate_: Handle<Mesh>,
    pub barrel: Handle<Mesh>,
    pub drum: Handle<Mesh>,
    pub tent: Handle<Mesh>,
    pub pipe: Handle<Mesh>,
    pub post: Handle<Mesh>,
    pub plaque: Handle<Mesh>,
}

/// RGBA-текстура с полной mip-цепочкой, Repeat и анизотропной фильтрацией.
/// Используется и для рельефа (см. terrain.rs).
pub fn make_tex(
    w: usize,
    h: usize,
    f: &dyn Fn(f32, f32) -> [f32; 3],
) -> Image {
    // Базовый уровень
    let mut base = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = f(x as f32 / w as f32, y as f32 / h as f32);
            base.push((c[0].clamp(0.0, 1.0) * 255.0) as u8);
            base.push((c[1].clamp(0.0, 1.0) * 255.0) as u8);
            base.push((c[2].clamp(0.0, 1.0) * 255.0) as u8);
            base.push(255u8);
        }
    }
    with_mips(w, h, base)
}

/// Текстура из сырых RGBA-байтов (assets/textures/*.bin — генерируются
/// scripts/gen_textures.py,_numpy-шум заметно богаче hash-шума make_tex).
pub fn tex_from_raw(bytes: &'static [u8], w: usize, h: usize) -> Image {
    let mut base = bytes.to_vec();
    base.resize(w * h * 4, 255u8); // страховка от короткого/RGB-файла
    with_mips(w, h, base)
}

/// RGBA-база → Image (sRGB для альбедо).
fn with_mips(w: usize, h: usize, base: Vec<u8>) -> Image {
    with_mips_fmt(w, h, base, TextureFormat::Rgba8UnormSrgb)
}

/// Нормал-карта: линейный Rgba8Unorm — sRGB исказит нормали.
fn tex_nrm(bytes: &'static [u8], w: usize, h: usize) -> Image {
    let mut base = bytes.to_vec();
    base.resize(w * h * 4, 255);
    with_mips_fmt(w, h, base, TextureFormat::Rgba8Unorm)
}

/// RGBA-база → Image с полной mip-цепочкой, Repeat и анизотропной фильтрацией.
fn with_mips_fmt(w: usize, h: usize, base: Vec<u8>, fmt: TextureFormat) -> Image {
    // Mip-цепочка: box-фильтр 2×2 вниз до 1×1
    let mut levels: Vec<Vec<u8>> = vec![base];
    let mut cw = w;
    let mut ch = h;
    while cw > 1 || ch > 1 {
        let nw = (cw / 2).max(1);
        let nh = (ch / 2).max(1);
        let prev = levels.last().unwrap();
        let mut next = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let (x0, y0) = (x * 2, y * 2);
                let x1 = (x0 + 1).min(cw - 1);
                let y1 = (y0 + 1).min(ch - 1);
                for c in 0..4 {
                    let a = prev[(y0 * cw + x0) * 4 + c] as u32;
                    let b = prev[(y0 * cw + x1) * 4 + c] as u32;
                    let d = prev[(y1 * cw + x0) * 4 + c] as u32;
                    let e = prev[(y1 * cw + x1) * 4 + c] as u32;
                    next.push(((a + b + d + e) / 4) as u8);
                }
            }
        }
        levels.push(next);
        cw = nw;
        ch = nh;
    }
    let total: usize = levels.iter().map(|l| l.len()).sum();
    let mut data = Vec::with_capacity(total);
    for l in &levels {
        data.extend_from_slice(l);
    }
    let mut image = Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        fmt,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

/// Детерминированный hash-шум для текстур: [0,1).
pub fn tex_noise(u: f32, v: f32, k: u64) -> f32 {
    crate::game::rng::hash2((u * 4096.0) as i64, (v * 4096.0) as i64, k)
}

/// Текстура реголита/камня: базальт с прожилками, микрократерами, камешками.
fn rock_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/rock.bin"), 2048, 2048)
}

/// Текстура корпусного металла: панели со швами, клёпка, потёртости, грязь.
fn hull_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/hull.bin"), 2048, 2048)
}

/// Разметка посадочной площадки: кольца, перекрестие, копоть, следы колёс.
fn pad_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/pad.bin"), 2048, 2048)
}

/// Панели купола Колумб: радиальные швы, пояса, полоса остекления, потёки.
fn dome_panels_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/dome_panels.bin"), 2048, 2048)
}

/// Карта шероховатости обшивки: швы матовые, клёпка блестит, панели 0.45.
fn hull_rough_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/hull_rough.bin"), 2048, 2048)
}

/// Мятая термофольга (спутники, обмотка).
fn foil_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/foil.bin"), 2048, 2048)
}

/// Жёлто-чёрные шевроны (ограждения башни).
fn warning_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/warning.bin"), 2048, 2048)
}

/// Рваный тент кемпа.
fn fabric_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/fabric.bin"), 2048, 2048)
}

/// Нормаль-карта купола из рельефа панелей.
fn dome_n_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/dome_panels_n.bin"), 2048, 2048)
}

/// Эмиссивные жилы кремния.
fn silicon_veins_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/silicon_veins.bin"), 2048, 2048)
}

/// Осколок породы: вытянутая гранёная плита с сужением кверху.
fn rock_shard_mesh(seed: u64) -> Mesh {
    let mut m = Cuboid::new(1.0, 1.0, 1.0).mesh().build();
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) =
        m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in pos.iter_mut() {
            let t = (p[1] + 0.5).clamp(0.0, 1.0);
            let taper = 0.35 + 0.65 * t;
            p[0] *= taper * 0.62;
            p[2] *= taper * 0.55;
            p[1] *= 1.9;
            let wob = ((seed as f32 + p[1] * 7.0).sin()) * 0.14;
            p[0] += wob * (p[2] * 5.0 + seed as f32).cos() * 0.4;
        }
    }
    m.compute_normals();
    m.generate_tangents();
    m
}

/// Шпиль: высокий гранёный монолит с изломом.
fn rock_spire_mesh(seed: u64) -> Mesh {
    let mut m = Cuboid::new(1.0, 1.0, 1.0).mesh().build();
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) =
        m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in pos.iter_mut() {
            let t = (p[1] + 0.5).clamp(0.0, 1.0);
            let taper = 0.12 + 0.88 * t * t;
            p[0] *= taper * 0.5;
            p[2] *= taper * 0.5;
            p[1] *= 3.1;
            let bend = (seed as f32 * 0.001 + p[1] * 0.8).sin() * 0.22;
            p[0] += bend * t;
        }
    }
    m.compute_normals();
    m.generate_tangents();
    m
}

/// Ящик-контейнер: бокс с рамой (рама — отдельные spawns в пропах).
fn crate_mesh() -> Mesh {
    Cuboid::new(1.0, 0.8, 1.0).mesh().build()
}

/// Бочка: цилиндр с буртиками.
fn barrel_mesh() -> Mesh {
    Cylinder::new(0.45, 1.1).mesh().build()
}

/// Кабельный барабан: толстый короткий цилиндр.
fn drum_mesh() -> Mesh {
    Cylinder::new(0.8, 0.7).mesh().build()
}

/// Тент-клин: приплюснутая призма (половина цилиндра из 8 сегментов).
fn tent_mesh() -> Mesh {
    Cylinder::new(1.0, 3.2)
        .mesh()
        .segments(8)
        .build()
}

/// Сегмент трубы.
fn pipe_mesh() -> Mesh {
    Cylinder::new(0.35, 2.4).mesh().build()
}

/// Столбик ограды.
fn post_mesh() -> Mesh {
    Cylinder::new(0.09, 1.2).mesh().build()
}

/// Мемориальная плита: вертикальная плита-стела.
fn plaque_mesh() -> Mesh {
    Cuboid::new(1.4, 1.0, 0.12).mesh().build()
}

/// Купольный валун: сглаженная икосфера со сквошем по Y.
fn rock_dome_mesh(seed: u64) -> Mesh {
    let mut m = Sphere::new(1.0).mesh().ico(3).expect("валидная икосфера");
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) =
        m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in pos.iter_mut() {
            let d = crate::game::rng::hash2((p[0] * 41.0) as i64, (p[2] * 41.0) as i64, seed);
            let bump = (d - 0.5) * 0.22;
            p[0] *= 1.0 + bump;
            p[1] *= 0.62 * (1.0 + bump * 0.5);
            p[2] *= 1.0 + bump;
        }
    }
    m.compute_normals();
    m.generate_tangents();
    m
}

/// Нормал-карты моделей (панели/швы/клёпка, рельеф камня, ячейки панелей).
fn metal_n() -> Image {
    tex_nrm(include_bytes!("../../assets/textures/metal_n.bin"), 2048, 2048)
}
fn hull_n() -> Image {
    tex_nrm(include_bytes!("../../assets/textures/hull_n.bin"), 2048, 2048)
}
fn rock_n() -> Image {
    tex_nrm(include_bytes!("../../assets/textures/rock_n.bin"), 2048, 2048)
}
fn solar_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/solar.bin"), 2048, 2048)
}
fn solar_n() -> Image {
    tex_nrm(include_bytes!("../../assets/textures/solar_n.bin"), 2048, 2048)
}

/// Текстура ржавого металла: язвы коррозии, потёки, выцветшие пятна.
fn rust_texture() -> Image {
    tex_from_raw(include_bytes!("../../assets/textures/rust.bin"), 2048, 2048)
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
    pub pad: Handle<StandardMaterial>,
    pub dome: Handle<StandardMaterial>,
    pub foil: Handle<StandardMaterial>,
    pub warning: Handle<StandardMaterial>,
    pub fabric: Handle<StandardMaterial>,
    pub rubber: Handle<StandardMaterial>,
    pub copper: Handle<StandardMaterial>,
    pub carbon: Handle<StandardMaterial>,
    pub pillar: Handle<StandardMaterial>,
    pub solar: Handle<StandardMaterial>,
    pub o2_stripe: Handle<StandardMaterial>,
    pub synth_body: Handle<StandardMaterial>,
    pub synth_dot: Handle<StandardMaterial>,
    pub antenna: Handle<StandardMaterial>,
    pub battery_green: Handle<StandardMaterial>,
    pub ghost_ok: Handle<StandardMaterial>,
    pub ghost_bad: Handle<StandardMaterial>,
    pub scar: Handle<StandardMaterial>,
}

fn mat(base: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: base,
        perceptual_roughness: 0.8,
        metallic: 0.0,
        ..default()
    }
}

/// Материал с процедурной текстурой собирается в build_matlib через
/// images.add — готовые Handle-и; отдельный хелпер не нужен.

/// Валун: икосфера с многооктавной дисторсией вершин — камни перестают быть
/// гладкими сферами. Позиции уникальны (индексированный меш), смещение по
/// нормали вершины детерминировано.
fn rock_mesh(seed: u64) -> Mesh {
    let mut m = Sphere::new(1.0).mesh().ico(3).expect("валидная икосфера");
    let noise = |p: [f32; 3]| -> f32 {
        let n = Vec3::from_slice(&p);
        let n = n.normalize_or_zero();
        let mut a = 0.0f32;
        let mut amp = 1.0f32;
        let mut f = 1.0f32;
        for o in 0..3 {
            let kx = (n.x * 11.0 * f) as i64;
            let ky = (n.y * 13.0 * f) as i64;
            let kz = (n.z * 17.0 * f) as i64;
            a += amp * crate::game::rng::hash2(kx + kz * 131, ky, seed + o as u64 * 7919);
            amp *= 0.52;
            f *= 2.3;
        }
        a / 1.85
    };
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) =
        m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for v in pos.iter_mut() {
            let s = 0.74 + 0.44 * noise(*v);
            v[0] *= s;
            v[1] *= s;
            v[2] *= s;
        }
    }
    m.compute_normals();
    m
}

pub fn build_meshlib(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    // Тангенты для нормал-карт на примитивах
    let mut mk = |mesh: &mut Mesh| {
        mesh.generate_tangents().ok();
    };
    let mut box_m = Cuboid::new(1.0, 1.0, 1.0).mesh().build();
    mk(&mut box_m);
    let mut cyl_m = Cylinder::new(0.5, 1.0).mesh().build();
    mk(&mut cyl_m);
    let mut cyl_thin_m = Cylinder::new(0.04, 1.0).mesh().build();
    mk(&mut cyl_thin_m);
    let mut sphere_m = Sphere::new(0.5).mesh().build();
    mk(&mut sphere_m);
    let mut plate_m = Cuboid::new(1.0, 0.08, 1.0).mesh().build();
    mk(&mut plate_m);
    let mut cone_m = Cone::new(0.5, 1.0).mesh().build();
    mk(&mut cone_m);
    let lib = MeshLib {
        box_: meshes.add(box_m),
        cyl: meshes.add(cyl_m),
        cyl_thin: meshes.add(cyl_thin_m),
        sphere: meshes.add(sphere_m),
        plate: meshes.add(plate_m),
        cone: meshes.add(cone_m),
        rock1: meshes.add(rock_mesh(0x5EED_11)),
        rock2: meshes.add(rock_mesh(0x5EED_22)),
        rock3: meshes.add(rock_shard_mesh(0x5EED_33)),
        rock4: meshes.add(rock_dome_mesh(0x5EED_44)),
        rock5: meshes.add(rock_spire_mesh(0x5EED_55)),
        crate_: meshes.add(crate_mesh()),
        barrel: meshes.add(barrel_mesh()),
        drum: meshes.add(drum_mesh()),
        tent: meshes.add(tent_mesh()),
        pipe: meshes.add(pipe_mesh()),
        post: meshes.add(post_mesh()),
        plaque: meshes.add(plaque_mesh()),
    };
    commands.insert_resource(lib);
}

pub fn build_matlib(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let rock_tex = images.add(rock_texture());
    let hull_tex = images.add(hull_texture());
    let rust_tex = images.add(rust_texture());
    let metal_n_tex = images.add(metal_n());
    let hull_n_tex = images.add(hull_n());
    let rock_n_tex = images.add(rock_n());
    let solar_tex = images.add(solar_texture());
    let solar_n_tex = images.add(solar_n());
    let pad_tex = images.add(pad_texture());
    let dome_tex = images.add(dome_panels_texture());
    let dome_n_tex = images.add(dome_n_texture());
    let hull_rough_tex = images.add(hull_rough_texture());
    let foil_tex = images.add(foil_texture());
    let warning_tex = images.add(warning_texture());
    let fabric_tex = images.add(fabric_texture());
    let veins_tex = images.add(silicon_veins_texture());
    let lib = MatLib {
        metal_light: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.64, 0.68),
            normal_map_texture: Some(metal_n_tex.clone()),
            perceptual_roughness: 0.46,
            metallic: 0.55,
            ..default()
        }),
        metal_dark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.27, 0.3),
            normal_map_texture: Some(metal_n_tex.clone()),
            perceptual_roughness: 0.58,
            metallic: 0.5,
            ..default()
        }),
        hull_white: materials.add(StandardMaterial {
            metallic_roughness_texture: Some(hull_rough_tex.clone()),
            metallic: 1.0,
            perceptual_roughness: 1.0,
            base_color: Color::srgb(0.95, 0.95, 0.93),
            base_color_texture: Some(hull_tex.clone()),
            normal_map_texture: Some(hull_n_tex.clone()),
            ..default()
        }),
        rust: materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.85, 0.8),
            base_color_texture: Some(rust_tex),
            perceptual_roughness: 0.9,
            ..default()
        }),
        glass: materials.add(StandardMaterial {
            base_color: Color::srgba(0.35, 0.55, 0.7, 0.85),
            emissive: LinearRgba::rgb(0.1, 0.16, 0.2),
            perceptual_roughness: 0.2,
            metallic: 0.4,
            ..default()
        }),
        rock: materials.add(StandardMaterial {
            base_color: Color::srgb(1.05, 1.05, 1.1),
            base_color_texture: Some(rock_tex.clone()),
            normal_map_texture: Some(rock_n_tex),
            perceptual_roughness: 0.98,
            ..default()
        }),
        silicon: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.48, 0.58),
            emissive_texture: Some(veins_tex),
            emissive: LinearRgba::rgb(0.35, 0.8, 1.25),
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
        capsule: materials.add(StandardMaterial {
            base_color: Color::srgb(0.98, 0.98, 0.95),
            base_color_texture: Some(hull_tex),
            normal_map_texture: Some(hull_n_tex),
            perceptual_roughness: 0.48,
            metallic: 0.25,
            ..default()
        }),
        capsule_accent: materials.add(mat(Color::srgb(0.9, 0.45, 0.1))),
        solar: materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.92, 0.95),
            base_color_texture: Some(solar_tex),
            normal_map_texture: Some(solar_n_tex),
            metallic: 0.4,
            perceptual_roughness: 0.32,
            ..default()
        }),
        pad: materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.93, 0.95),
            base_color_texture: Some(pad_tex),
            perceptual_roughness: 0.55,
            metallic: 0.2,
            ..default()
        }),
        dome: materials.add(StandardMaterial {
            base_color: Color::srgb(0.94, 0.95, 0.97),
            base_color_texture: Some(dome_tex),
            normal_map_texture: Some(dome_n_tex),
            perceptual_roughness: 0.42,
            metallic: 0.25,
            ..default()
        }),
        foil: materials.add(StandardMaterial {
            base_color: Color::srgb(1.05, 1.03, 0.95),
            base_color_texture: Some(foil_tex),
            perceptual_roughness: 0.35,
            metallic: 0.85,
            ..default()
        }),
        warning: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 1.0, 1.0),
            base_color_texture: Some(warning_tex),
            perceptual_roughness: 0.6,
            ..default()
        }),
        fabric: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 1.0, 1.0),
            base_color_texture: Some(fabric_tex),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.9,
            ..default()
        }),
        rubber: materials.add(StandardMaterial {
            base_color: Color::srgb(0.13, 0.13, 0.14),
            perceptual_roughness: 0.95,
            ..default()
        }),
        copper: materials.add(StandardMaterial {
            base_color: Color::srgb(0.72, 0.42, 0.25),
            metallic: 0.8,
            perceptual_roughness: 0.45,
            ..default()
        }),
        carbon: materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.09, 0.10),
            perceptual_roughness: 0.55,
            metallic: 0.35,
            ..default()
        }),
        pillar: materials.add(StandardMaterial {
            base_color: Color::srgba(0.65, 0.85, 1.0, 0.055),
            unlit: true,
            fog_enabled: false,
            alpha_mode: AlphaMode::Blend,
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
        battery_green: materials.add(StandardMaterial {
            base_color: Color::srgb(0.35, 0.95, 0.4),
            emissive: LinearRgba::rgb(0.1, 0.5, 0.15),
            perceptual_roughness: 0.4,
            ..default()
        }),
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
        scar: materials.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.065, 0.06),
            perceptual_roughness: 1.0,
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
        ObjKind::Kit { .. } => obj.looted,
        _ => false,
    }
}

/// Спавн мешей одного объекта.
pub fn spawn_prop(commands: &mut Commands, meshes: &MeshLib, mats: &MatLib, terrain: &Terrain, obj: &WorldObj) -> Entity {
    let h = terrain.height(obj.pos.x, obj.pos.z);
    let root_pos = Vec3::new(obj.pos.x, h, obj.pos.z);
    let variant = (crate::game::rng::hash2(obj.id as i64, 7, 0x1A2B) * 4.0) as usize % 4;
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
                // опорное кольцо-постамент
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.capsule_accent.clone()), Transform::from_translation(Vec3::Y * 0.22).with_scale(Vec3::new(4.9, 0.45, 4.9))));
                // корпус (текстурированные панели)
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.capsule.clone()), Transform::from_translation(Vec3::Y * 2.55).with_scale(Vec3::new(5.4, 4.7, 5.4))));
                // носовой конус
                p.spawn((Mesh3d(meshes.cone.clone()), MeshMaterial3d(mats.capsule.clone()), Transform::from_translation(Vec3::Y * 6.15).with_scale(Vec3::new(4.3, 2.5, 4.3))));
                // антенна + сигнальный маяк
                p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 7.9).with_scale(Vec3::new(1.0, 1.4, 1.0))));
                p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.capsule_accent.clone()), Transform::from_translation(Vec3::Y * 8.6).with_scale(Vec3::new(0.5, 0.5, 0.5))));
                // посадочные опоры с башмаками
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::TAU / 4.0 + 0.78;
                    let (dx, dz) = (a.cos(), a.sin());
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(dx * 1.6, 1.0, dz * 1.6))
                            .with_rotation(Quat::from_axis_angle(Vec3::new(-dz, 0.0, dx).normalize(), 0.42))
                            .with_scale(Vec3::new(0.7, 3.0, 0.7))));
                    p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(dx * 2.5, 0.12, dz * 2.5)).with_scale(Vec3::new(1.3, 0.3, 1.3))));
                }
                // грузовой отсек (бор -X): тёмная ниша + оранжевые направляющие
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                    Transform::from_translation(Vec3::new(-2.68, 1.5, 0.0)).with_scale(Vec3::new(0.12, 2.4, 2.0))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.capsule_accent.clone()),
                    Transform::from_translation(Vec3::new(-2.72, 2.85, 0.0)).with_scale(Vec3::new(0.1, 0.18, 2.1))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.capsule_accent.clone()),
                    Transform::from_translation(Vec3::new(-2.72, 0.15, 0.0)).with_scale(Vec3::new(0.1, 0.18, 2.1))));
                // рёбра панелей по кругу корпуса
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::TAU / 8.0 + 0.39;
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()),
                        Transform::from_translation(Vec3::new(a.cos() * 2.66, 2.55, a.sin() * 2.66))
                            .with_rotation(Quat::from_rotation_y(-a))
                            .with_scale(Vec3::new(0.09, 4.5, 0.42))));
                }
                // кромка теплозащиты у днища
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                    Transform::from_translation(Vec3::Y * 0.62).with_scale(Vec3::new(5.7, 0.55, 5.7))));
                // контур люка (навесная плита с рамкой)
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_light.clone()),
                    Transform::from_translation(Vec3::new(0.0, 2.2, 2.62)).with_scale(Vec3::new(1.5, 1.6, 0.1))));
                // иллюминаторы
                for dx in [-1.2f32, 1.2] {
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.glass.clone()),
                        Transform::from_translation(Vec3::new(dx, 3.1, 2.68)).with_scale(Vec3::new(1.0, 0.8, 0.08))));
                }
                // RCS-сопла по низу
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::TAU / 4.0;
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(a.cos() * 1.6, 0.35, a.sin() * 1.6)).with_scale(Vec3::new(0.5, 0.7, 0.5))));
                }
            });
        }
        ObjKind::Kit { slot } => {
            let accent = match slot {
                1 => mats.o2_stripe.clone(),
                2 => mats.solar.clone(),
                3 => mats.battery_green.clone(),
                _ => mats.capsule_accent.clone(),
            };
            e.with_children(|p| {
                // палета под набором
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                    Transform::from_translation(Vec3::Y * 0.06).with_scale(Vec3::new(1.7, 1.0, 1.3))));
                // сложенный узел в транспортной упаковке
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()),
                    Transform::from_translation(Vec3::Y * 0.45).with_rotation(Quat::from_rotation_y(0.3)).with_scale(Vec3::new(1.05, 0.62, 0.8))));
                // цветовая маркировка назначения
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(accent),
                    Transform::from_translation(Vec3::new(0.0, 0.45, 0.41)).with_rotation(Quat::from_rotation_y(0.3)).with_scale(Vec3::new(1.06, 0.2, 0.05))));
                // транспортная ручка
                p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                    Transform::from_translation(Vec3::new(0.0, 0.82, 0.0)).with_scale(Vec3::new(1.0, 0.5, 1.0))));
            });
        }
        ObjKind::ShipHull => {
            e.with_children(|p| {
                // фюзеляж: лежащая секция, ось вдоль X (радиус 3, длина 16)
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.hull_white.clone()), Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(6.0, 16.0, 6.0))));
                // бандажные кольца-шпангоуты
                for dx in [-5.0f32, -1.5, 2.5, 6.0] {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(dx, 0.0, 0.0))
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                            .with_scale(Vec3::new(6.25, 0.5, 6.25))));
                }
                // разорванная кромка: выгнутые лоскуты обшивки
                for i in 0..6 {
                    let a = i as f32 * std::f32::consts::TAU / 6.0 + 0.26;
                    p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.rust.clone()),
                        Transform::from_translation(Vec3::new(8.35, a.cos() * 2.7, a.sin() * 2.7))
                            .with_rotation(Quat::from_axis_angle(Vec3::new(0.0, -a.sin(), a.cos()).normalize(), 0.75))
                            .with_scale(Vec3::new(2.2, 1.4, 0.12))));
                }
                // сорванные панели на боку
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.rust.clone()),
                    Transform::from_translation(Vec3::new(-2.5, 2.9, -1.6)).with_rotation(Quat::from_rotation_z(0.32)).with_scale(Vec3::new(4.4, 3.6, 0.14))));
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_light.clone()),
                    Transform::from_translation(Vec3::new(1.2, -2.95, 1.3)).with_rotation(Quat::from_rotation_z(-0.22)).with_scale(Vec3::new(3.4, 2.6, 0.12))));
                // оборванные кабели у кромки
                for (dx, dz) in [(7.7, -1.4), (7.9, 0.9)] {
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(dx, dz * 0.6, dz))
                            .with_rotation(Quat::from_rotation_x(1.35))
                            .with_scale(Vec3::new(0.6, 2.6, 0.6))));
                }
            });
        }
        ObjKind::ShipEngine => {
            e.with_children(|p| {
                // ферменный блок с турбонасосами
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 1.6).with_scale(Vec3::new(4.4, 3.2, 4.4))));
                for (dx, dz) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::new(dx, -0.8, dz)).with_scale(Vec3::new(1.6, 1.6, 1.6))));
                }
                // колокол сопла + раскалённое горло
                p.spawn((Mesh3d(meshes.cone.clone()), MeshMaterial3d(mats.metal_light.clone()),
                    Transform::from_translation(Vec3::Y * -0.55).with_rotation(Quat::from_rotation_x(std::f32::consts::PI)).with_scale(Vec3::new(4.0, 2.6, 4.0))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.tritium.clone()),
                    Transform::from_translation(Vec3::Y * 0.5).with_scale(Vec3::new(2.4, 0.12, 2.4))));
                // топливные магистрали
                for dz in [-1.5f32, 1.5] {
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_light.clone()),
                        Transform::from_translation(Vec3::new(0.0, 1.4, dz)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(1.2, 4.2, 1.2))));
                }
            });
        }
        ObjKind::ShipCockpit => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.hull_white.clone()), Transform::from_translation(Vec3::Y * 1.2).with_scale(Vec3::new(3.4, 2.4, 4.0))));
                // остекление: лобовое + два боковых
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.glass.clone()), Transform::from_translation(Vec3::new(0.0, 1.6, 2.05)).with_scale(Vec3::new(2.2, 1.0, 0.1))));
                for dx in [-1.71f32, 1.71] {
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.glass.clone()), Transform::from_translation(Vec3::new(dx, 1.5, 1.1)).with_scale(Vec3::new(0.1, 0.8, 1.5))));
                }
                // рёбра каркаса на стекле
                for dx in [-0.75f32, 0.0, 0.75] {
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(dx, 1.6, 2.09)).with_scale(Vec3::new(0.1, 1.02, 0.12))));
                }
                // стойка шасси с башмаком
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(0.0, 0.3, -1.5)).with_scale(Vec3::new(0.5, 0.9, 0.5))));
                p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(0.0, 0.06, -1.5)).with_scale(Vec3::new(1.4, 1.0, 1.8))));
            });
        }
        ObjKind::ShipTank => {
            e.with_children(|p| {
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.hull_white.clone()), Transform::from_translation(Vec3::Y * 3.25).with_scale(Vec3::new(5.0, 6.5, 5.0))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 5.05).with_scale(Vec3::new(5.1, 0.6, 5.1))));
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 1.45).with_scale(Vec3::new(5.1, 0.6, 5.1))));
                // стяжные ремни по цилиндру
                for y in [2.3f32, 3.3, 4.3] {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()),
                        Transform::from_translation(Vec3::Y * y).with_scale(Vec3::new(5.15, 0.22, 5.15))));
                }
                // заправочный узел + датчик
                p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                    Transform::from_translation(Vec3::new(3.4, 5.0, 0.0)).with_rotation(Quat::from_rotation_z(0.5)).with_scale(Vec3::new(1.0, 2.2, 1.0))));
                p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.battery_green.clone()),
                    Transform::from_translation(Vec3::new(4.2, 5.7, 0.0)).with_scale(Vec3::splat(0.3))));
            });
        }
        ObjKind::Debris { .. } => {
            e.with_children(|p| {
                match variant {
                    0 => {
                        // сорванные обшивочные плиты
                        p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.rust.clone()),
                            Transform::from_translation(Vec3::Y * 0.28).with_rotation(Quat::from_rotation_z(0.22)).with_scale(Vec3::new(2.0, 1.0, 1.4))));
                        p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_light.clone()),
                            Transform::from_translation(Vec3::new(0.5, 0.5, -0.3)).with_rotation(Quat::from_rotation_x(-0.9)).with_scale(Vec3::new(1.5, 1.0, 1.2))));
                    }
                    1 => {
                        // ферма-балка
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rust.clone()),
                            Transform::from_translation(Vec3::Y * 0.32).with_rotation(Quat::from_rotation_y(0.5)).with_scale(Vec3::new(2.2, 0.35, 0.35))));
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rust.clone()),
                            Transform::from_translation(Vec3::new(0.2, 0.75, 0.1)).with_rotation(Quat::from_rotation_z(0.5)).with_scale(Vec3::new(1.8, 0.3, 0.3))));
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                            Transform::from_translation(Vec3::new(-0.6, 0.2, 0.0)).with_rotation(Quat::from_rotation_z(0.9)).with_scale(Vec3::new(1.0, 0.22, 0.22))));
                    }
                    2 => {
                        // разорванная труба
                        p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                            Transform::from_translation(Vec3::Y * 0.42).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(1.0, 2.4, 1.0))));
                        p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.rust.clone()),
                            Transform::from_translation(Vec3::new(0.9, 0.25, 0.2)).with_rotation(Quat::from_rotation_x(0.7)).with_scale(Vec3::new(1.3, 0.9, 1.3))));
                    }
                    _ => {
                        // вскрытая приборная панель
                        p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.hull_white.clone()),
                            Transform::from_translation(Vec3::Y * 0.18).with_rotation(Quat::from_rotation_y(0.3)).with_scale(Vec3::new(1.8, 1.0, 1.5))));
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()),
                            Transform::from_translation(Vec3::new(0.2, 0.45, 0.1)).with_rotation(Quat::from_rotation_y(0.8)).with_scale(Vec3::new(0.7, 0.5, 0.6))));
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rust.clone()),
                            Transform::from_translation(Vec3::new(-0.5, 0.3, -0.2)).with_rotation(Quat::from_rotation_z(0.35)).with_scale(Vec3::new(0.6, 0.4, 0.5))));
                    }
                }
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
                // солнечные крылья с ячеистой текстурой
                for dx in [-1.5f32, 1.5] {
                    p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.solar.clone()),
                        Transform::from_translation(Vec3::new(dx, 1.15, 0.0)).with_scale(Vec3::new(1.8, 1.6, 0.05))));
                }
                // мачта + тарелка с облучателем
                p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 2.1).with_scale(Vec3::new(1.0, 1.5, 1.0))));
                p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.antenna.clone()),
                    Transform::from_translation(Vec3::Y * 2.55).with_scale(Vec3::new(1.4, 0.7, 1.4)).with_rotation(Quat::from_rotation_x(-0.5))));
                p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                    Transform::from_translation(Vec3::new(0.0, 2.62, 0.55)).with_scale(Vec3::new(0.8, 0.7, 0.8))));
                // опорные пятачки
                for (dx, dz) in [(-0.75, -0.75), (0.75, -0.75), (0.0, 0.9)] {
                    p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(dx, 0.03, dz)).with_scale(Vec3::new(0.5, 1.2, 0.5))));
                }
            });
        }
        ObjKind::Mineral { m } => {
            // часть жил торчит прямо из скалы-хозяина (п.12)
            let host = crate::game::rng::hash2(obj.id as i64, 31, 0x0BE5) > 0.42;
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
                if host {
                    let rv = crate::game::rng::hash2(obj.id as i64, 7, 0x77) as usize % 4;
                    let rm = match rv {
                        0 => &meshes.rock1,
                        1 => &meshes.rock2,
                        2 => &meshes.rock3,
                        _ => &meshes.rock4,
                    };
                    p.spawn((Mesh3d(rm.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::Y * size * 0.5)
                            .with_rotation(Quat::from_rotation_y(crate::game::rng::hash2(obj.id as i64, 9, 0x77) * 6.28))
                            .with_scale(Vec3::new(size * 2.3, size * 1.5, size * 2.0))));
                }
                for i in 0..n {
                    let a = (i as f32) * std::f32::consts::TAU / n as f32 + 0.6;
                    let y0 = if host { size * 1.05 } else { size * 0.7 };
                    let rr = if host { size * 0.85 } else { size * 0.5 };
                    let off = Vec3::new(a.cos() * rr, y0, a.sin() * rr);
                    p.spawn((
                        Mesh3d(meshes.box_.clone()),
                        MeshMaterial3d(mt.clone()),
                        Transform::from_translation(off)
                            .with_rotation(Quat::from_rotation_z(a) * Quat::from_rotation_x(0.5))
                            .with_scale(Vec3::new(size * 0.62, size * 1.35, size * 0.62)),
                    ));
                }
            });
        }
        ObjKind::Rock { size } => {
            let s = *size;
            e.with_children(|p| {
                let rv = crate::game::rng::hash2(obj.id as i64, 7, 0x77) as usize % 4;
                let pick = |k: usize| match k % 4 {
                    0 => &meshes.rock1,
                    1 => &meshes.rock2,
                    2 => &meshes.rock3,
                    _ => &meshes.rock4,
                };
                let r1 = pick(rv);
                let r2 = pick(rv + 1);
                if s < 4.5 {
                    // валун: дисторсия + грань
                    p.spawn((Mesh3d(r1.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::Y * s * 0.32)
                            .with_rotation(Quat::from_rotation_y(crate::game::rng::hash2(obj.id as i64, 5, 0x77) * 6.28))
                            .with_scale(Vec3::new(s * 2.0, s * 1.3, s * 1.7))));
                    if s > 2.0 {
                        p.spawn((Mesh3d(r2.clone()), MeshMaterial3d(mats.rock.clone()),
                            Transform::from_translation(Vec3::new(s * 0.9, s * 0.16, s * 0.5)).with_scale(Vec3::new(s * 0.7, s * 0.45, s * 0.6))));
                    }
                } else if s < 8.5 {
                    // большой камень: дисторсия + примкнувшие блоки
                    p.spawn((Mesh3d(r2.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::Y * s * 0.3)
                            .with_rotation(Quat::from_rotation_y(crate::game::rng::hash2(obj.id as i64, 6, 0x77) * 6.28))
                            .with_scale(Vec3::new(s * 1.9, s * 1.2, s * 1.6))));
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::new(-s * 0.55, s * 0.18, s * 0.3)).with_rotation(Quat::from_rotation_y(0.7) * Quat::from_rotation_z(0.12)).with_scale(Vec3::new(s * 0.85, s * 0.5, s * 0.7))));
                    p.spawn((Mesh3d(r1.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::new(s * 0.6, s * 0.12, -s * 0.45)).with_scale(Vec3::new(s * 0.8, s * 0.5, s * 0.7))));
                } else {
                    // монолитная скала: плита на ребре
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::Y * s * 0.42).with_rotation(Quat::from_rotation_y(0.9) * Quat::from_rotation_z(0.14)).with_scale(Vec3::new(s * 1.35, s * 0.75, s * 0.95))));
                    p.spawn((Mesh3d(r1.clone()), MeshMaterial3d(mats.rock.clone()),
                        Transform::from_translation(Vec3::new(s * 0.35, s * 0.14, -s * 0.3)).with_scale(Vec3::new(s * 0.9, s * 0.35, s * 0.8))));
                }
            });
        }
        ObjKind::Arch { span } => {
            // Каменные врата: две глыбы-опоры (каждая стоит на своей высоте —
            // склон под аркой не обязан быть плоским) + перекладина-плита.
            let s = *span;
            let root = terrain.height(obj.pos.x, obj.pos.z);
            // локальная +X корня после поворота Y даёт мир (cos rot, −sin rot)
            let (ax, az) = (obj.rot.cos(), -obj.rot.sin());
            let lx = obj.pos.x - ax * s * 0.5;
            let lz = obj.pos.z - az * s * 0.5;
            let rx = obj.pos.x + ax * s * 0.5;
            let rz = obj.pos.z + az * s * 0.5;
            let hl = terrain.height(lx, lz) - root;
            let hr = terrain.height(rx, rz) - root;
            let pl = 6.4 + s * 0.10;
            let pr = 6.8 + s * 0.10;
            let top_l = hl + pl - 0.5;
            let top_r = hr + pr - 0.5;
            let tilt = (top_r - top_l).atan2(s);
            let jitter = crate::game::rng::hash2(obj.id as i64, 13, 0x7E57) * 0.24 - 0.12;
            e.with_children(|p| {
                // опоры: слегка наклонённые глыбы
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::new(-s * 0.5, hl + pl * 0.5 - 0.5, 0.0))
                        .with_rotation(Quat::from_rotation_z(0.06 + jitter))
                        .with_scale(Vec3::new(2.7, pl, 2.7))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::new(s * 0.5, hr + pr * 0.5 - 0.5, 0.0))
                        .with_rotation(Quat::from_rotation_z(-0.05 - jitter))
                        .with_scale(Vec3::new(2.9, pr, 2.6))));
                // валуны у ног
                p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::new(-s * 0.5 + 1.9, hl + 0.25, 1.2))
                        .with_scale(Vec3::new(1.5, 0.9, 1.3))));
                p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::new(s * 0.5 - 1.7, hr + 0.2, -1.0))
                        .with_scale(Vec3::new(1.3, 0.8, 1.2))));
                // перекладина между верхами опор + малый капстоун
                let lintel_y = (top_l + top_r) * 0.5 + 0.55;
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::new(0.0, lintel_y, 0.0))
                        .with_rotation(Quat::from_rotation_z(tilt) * Quat::from_rotation_y(jitter * 0.5))
                        .with_scale(Vec3::new(s + 5.2, 1.75, 3.6))));
                p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.rock.clone()),
                    Transform::from_translation(Vec3::new(s * 0.14, lintel_y + 1.15, 0.0))
                        .with_rotation(Quat::from_rotation_z(tilt))
                        .with_scale(Vec3::new(3.2, 0.9, 2.6))));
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
                    // тиски на кромке + подвешенный инструмент
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(-0.6, 1.25, 0.4)).with_scale(Vec3::new(0.16, 0.22, 0.14))));
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::new(0.0, 0.72, 0.56)).with_rotation(Quat::from_rotation_z(0.25)).with_scale(Vec3::new(1.0, 0.5, 1.0))));
                    // рамка-бортик столешницы
                    for (ex, ez, sx, sz) in [(0.0f32, -0.56f32, 2.2f32, 0.06f32), (0.0, 0.56, 2.2, 0.06), (-1.1, 0.0, 0.06, 1.1), (1.1, 0.0, 0.06, 1.1)] {
                        p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::new(ex, 1.12, ez)).with_scale(Vec3::new(sx, 0.08, sz))));
                    }
                });
            }
            BuildingKind::SolarPanel => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 0.7).with_scale(Vec3::new(2.4, 1.4, 2.4))));
                    p.spawn((Mesh3d(meshes.plate.clone()), MeshMaterial3d(mats.solar.clone()), Transform::from_translation(Vec3::Y * 1.7).with_rotation(Quat::from_rotation_x(-0.5)).with_scale(Vec3::new(3.4, 2.0, 2.0))));
                    // вторая опора-стойка под наклоном + распорка
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(1.1, 1.1, 0.0)).with_rotation(Quat::from_rotation_y(0.0) * Quat::from_rotation_z(-0.5)).with_scale(Vec3::new(1.0, 1.6, 1.0))));
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::new(0.0, 1.62, 0.95)).with_rotation(Quat::from_rotation_x(-0.5)).with_scale(Vec3::new(3.3, 0.07, 0.07))));
                    // распаячная коробка у основания + кабель к грунту
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(-0.5, 0.16, 0.4)).with_scale(Vec3::new(0.35, 0.3, 0.3))));
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(-0.7, 0.04, 0.7)).with_rotation(Quat::from_rotation_y(0.9)).with_scale(Vec3::new(0.8, 0.05, 0.8))));
                });
            }
            BuildingKind::O2Generator => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::Y * 1.0).with_scale(Vec3::new(1.3, 2.0, 1.3))));
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.o2_stripe.clone()), Transform::from_translation(Vec3::Y * 1.2).with_scale(Vec3::new(1.36, 0.3, 1.36))));
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 2.3).with_scale(Vec3::new(2.0, 0.8, 2.0))));
                    // два манометра на боку + изогнутый газоход сверху
                    for gx in [-0.45f32, 0.45] {
                        p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.battery_green.clone()), Transform::from_translation(Vec3::new(gx, 1.35, 0.62)).with_rotation(Quat::from_rotation_x(1.57)).with_scale(Vec3::new(0.4, 0.1, 0.4))));
                    }
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::new(0.0, 2.85, 0.0)).with_rotation(Quat::from_rotation_y(0.4)).with_scale(Vec3::new(1.6, 0.45, 1.6))));
                    // плита-основание
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 0.06).with_scale(Vec3::new(2.6, 0.1, 2.6))));
                });
            }
            BuildingKind::Battery => {
                e.with_children(|p| {
                    // корпус аккумулятора
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::Y * 0.65).with_scale(Vec3::new(1.9, 1.3, 1.4))));
                    // индикатор заряда
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.battery_green.clone()),
                        Transform::from_translation(Vec3::new(0.0, 0.95, 0.71)).with_scale(Vec3::new(1.2, 0.22, 0.05))));
                    // силовые клеммы
                    for dx in [-0.55f32, 0.55] {
                        p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()),
                            Transform::from_translation(Vec3::new(dx, 1.45, 0.0)).with_scale(Vec3::new(0.35, 0.35, 0.35))));
                    }
                    // бухта кабеля сбоку + предупреждающая полоса
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()),
                        Transform::from_translation(Vec3::new(1.0, 0.55, 0.0)).with_rotation(Quat::from_rotation_z(0.4)).with_scale(Vec3::new(2.2, 0.28, 2.2))));
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.warning.clone()),
                        Transform::from_translation(Vec3::new(0.0, 0.35, 0.72)).with_scale(Vec3::new(1.7, 0.16, 0.05))));
                });
            }
            BuildingKind::Synthesizer => {
                e.with_children(|p| {
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.synth_body.clone()), Transform::from_translation(Vec3::Y * 0.8).with_scale(Vec3::new(1.8, 1.6, 1.8))));
                    p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::Y * 2.0).with_scale(Vec3::new(0.8, 0.8, 0.8))));
                    p.spawn((Mesh3d(meshes.sphere.clone()), MeshMaterial3d(mats.synth_dot.clone()), Transform::from_translation(Vec3::new(0.6, 1.1, 0.95)).with_scale(Vec3::new(0.2, 0.2, 0.2))));
                    // экран с эмиссивным интерфейсом + два бака-колонны + дуга
                    p.spawn((Mesh3d(meshes.box_.clone()), MeshMaterial3d(mats.synth_dot.clone()), Transform::from_translation(Vec3::new(-0.3, 1.15, 0.93)).with_scale(Vec3::new(0.7, 0.45, 0.05))));
                    for tx2 in [-0.6f32, 0.6] {
                        p.spawn((Mesh3d(meshes.cyl.clone()), MeshMaterial3d(mats.metal_light.clone()), Transform::from_translation(Vec3::new(tx2, 2.45, 0.0)).with_scale(Vec3::new(0.5, 1.6, 0.5))));
                        p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.metal_dark.clone()), Transform::from_translation(Vec3::new(tx2, 3.2, 0.0)).with_scale(Vec3::new(1.3, 0.12, 1.3))));
                    }
                    p.spawn((Mesh3d(meshes.cyl_thin.clone()), MeshMaterial3d(mats.antenna.clone()), Transform::from_translation(Vec3::Y * 3.45).with_rotation(Quat::from_rotation_y(1.57)).with_scale(Vec3::new(1.0, 0.5, 1.0))));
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
    mut img_assets: ResMut<Assets<Image>>,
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
        let e =
            crate::view::terrain::build_terrain(&mut commands, &mut mesh_assets, &mut mat_assets, &mut img_assets, &game.0.terrain);
        terrain.entity = Some(e);
        terrain.built_seed = game.0.seed;
    }

    // 2) Спавн новых пропсов (до 250 за кадр — объектов стало в 8 раз больше)
    let mut spawned = 0;
    for obj in &game.0.objects {
        if props.map.contains_key(&obj.id) {
            continue;
        }
        let e = spawn_prop(&mut commands, &meshes, &mats, &game.0.terrain, obj);
        props.map.insert(obj.id, e);
        spawned += 1;
        if spawned >= 250 {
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
        BuildingKind::Battery => Vec3::new(1.9, 1.4, 1.4),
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
