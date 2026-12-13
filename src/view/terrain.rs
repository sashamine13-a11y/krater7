//! Меш кратера: сетка 1024×1024 над аналитическим рельефом; макроцвет
//! реголита (ореолы выбросов, лучи «Око», пятна пыли, рилле, уступы,
//! трещиноватая сетка, двухтонные пятна) с запечённым AO + детальная
//! текстура-тайл 6 м с parallax-глубиной (ground_depth.bin + тангенты).
//! Нормали и наклоны — центральные разности по сетке 6.25 м: микрократеры
//! и каналы читаются в геометрии.

use bevy::pbr::ParallaxMappingMethod;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::game::gen::Terrain;
use crate::game::rng::{smooth, vnoise};

const HALF: f32 = 3200.0;
const N: usize = 2048;

/// Построить и заспавнить меш рельефа, вернуть сущность.
pub fn build_terrain(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    t: &Terrain,
) -> Entity {
    // Плотность сетки: 2048² по умолчанию (настоящие GPU); песочница
    // с lavapipe может запросить меньше через KRATER_TERRAIN_N.
    let n: usize = std::env::var("KRATER_TERRAIN_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(N);
    let step = 2.0 * HALF / (n - 1) as f32;

    // Проход 1: карта высот (один вызов t.height на вершину — дальше всё
    // считается из кеша центральными разностями)
    let mut hm = vec![0.0f32; n * n];
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + i as f32 * step;
            let z = -HALF + j as f32 * step;
            let y = t.height(x, z);
            hm[j * n + i] = y;
            positions.push([x, y, z]);
            uvs.push([i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32]);
        }
    }

    // Запекание AO по карте высот: 14 направлений × 12 шагов (8..176 м).
    // Затенение там, где соседние точки выше (подножия валов, стенки кратеров,
    // бровки рилле); дно кратера остаётся светлым — небо над ним открыто.
    const DIRS: usize = 14;
    const STEPS: usize = 12;
    let mut ao = vec![1.0f32; n * n];
    for j in 0..n {
        for i in 0..n {
            let h0 = hm[j * n + i];
            let mut occ = 0.0f32;
            for d in 0..DIRS {
                let a = (d as f32 / DIRS as f32) * std::f32::consts::TAU;
                let (ca, sa) = (a.cos(), a.sin());
                let mut o = 0.0f32;
                let mut dr = step * 1.3;
                for _s in 0..STEPS {
                    let fi = i as f32 + ca * dr / step;
                    let fj = j as f32 + sa * dr / step;
                    let (ii, jj) = (fi.round() as isize, fj.round() as isize);
                    if ii < 0 || jj < 0 || ii >= n as isize || jj >= n as isize {
                        break;
                    }
                    let dh = hm[jj as usize * n + ii as usize] - h0;
                    if dh > 0.0 {
                        o = o.max((dh / (dr * 0.30)).min(1.0) * (1.0 - dr / 190.0).max(0.0));
                    }
                    dr *= 1.32;
                }
                occ += o;
            }
            ao[j * n + i] = 1.0 - 0.45 * (occ / DIRS as f32);
        }
    }

    // Проход 2: нормали/тангенты из сетки + макроцвет реголита.
    // Цвет не повторяется по карте (против тильности тайла): ореолы выбросов,
    // лучи «Око», пыль, тени рилле и уступов, трещиноватая сетка, тёплые и
    // холодные пятна реголита; всё умножается на запечённое AO.
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut tangents: Vec<[f32; 4]> = Vec::with_capacity(n * n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n * n);
    let mut k = 0usize;
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + i as f32 * step;
            let z = -HALF + j as f32 * step;
            let y = hm[j * n + i];

            // Центральные разности по кешу высот (на краях — односторонние)
            let gx = if i > 0 && i + 1 < n {
                (hm[j * n + i + 1] - hm[j * n + i - 1]) / (2.0 * step)
            } else if i > 0 {
                (hm[j * n + i] - hm[j * n + i - 1]) / step
            } else {
                (hm[j * n + i + 1] - hm[j * n + i]) / step
            };
            let gz = if j > 0 && j + 1 < n {
                (hm[(j + 1) * n + i] - hm[(j - 1) * n + i]) / (2.0 * step)
            } else if j > 0 {
                (hm[j * n + i] - hm[(j - 1) * n + i]) / step
            } else {
                (hm[(j + 1) * n + i] - hm[j * n + i]) / step
            };
            let slope = (gx * gx + gz * gz).sqrt();
            let nlen = (gx * gx + 1.0 + gz * gz).sqrt().max(1e-6);
            normals.push([-gx / nlen, 1.0 / nlen, -gz / nlen]);
            // Тангент вдоль +u (мировая +x) для parallax; битангент
            // B = w × cross(N, T) должен смотреть в +z → w = −1
            let tl = (1.0 + gx * gx).sqrt().max(1e-6);
            tangents.push([1.0 / tl, gx / tl, 0.0, -1.0]);

            let mut l = 0.185f32;
            for c in &t.craters {
                let d = ((x - c.x).powi(2) + (z - c.z).powi(2)).sqrt();
                l += 0.05 * (-(d - c.r * 1.25).powi(2) / (c.r * 0.45 * c.r * 0.45)).exp();
                if d < c.r * 0.8 {
                    l -= 0.03 * (c.r / 20.0).min(1.0);
                }
            }
            if let Some(oc) = t.craters.first() {
                let d = ((x - oc.x).powi(2) + (z - oc.z).powi(2)).sqrt();
                let ang = (z - oc.z).atan2(x - oc.x);
                let mut ray = 0.0f32;
                for kk in 0..6u32 {
                    let a0 = kk as f32 * (std::f32::consts::PI / 3.0) + 0.5;
                    let da = (ang - a0 + std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI)
                        - std::f32::consts::PI;
                    ray += (-(da * d / 40.0).powi(2)).exp();
                }
                l += 0.06 * ray * (1.0 - d / 1100.0).clamp(0.0, 1.0);
            }
            // Осадочная стратификация стен каньона: горизонтальные слои
            // по абсолютной высоте (слои отложений — горизонтальны)
            let mut tint_bias = 0.0f32;
            for (ri, r) in t.rilles.iter().enumerate() {
                let (d, ef) = t.rille_dist(r, x, z);
                if d < r.w * 1.7 && ef > 0.0 {
                    let u = d / r.w;
                    if u < 1.0 {
                        l -= 0.05 * (1.0 - u * u) * ef;
                    } else {
                        l += 0.018 * (-(u - 1.18).powi(2) / 0.10).exp() * ef;
                    }
                    if u > 0.45 && u < 1.7 {
                        let wall = ef * smooth((u - 0.45) / 0.30) * (1.0 - smooth((u - 1.35) / 0.35));
                        let band = (y * 0.85 + ri as f32 * 2.3).sin();
                        l -= 0.035 * band * wall;
                        l -= 0.02 * ((y * 0.85 + ri as f32 * 2.3 + 1.6).sin()) * wall;
                    }
                }
            }
            // Уступы: тень на нижней стороне, светлее верхняя кромка
            for s in &t.scarps {
                let (side, ef) = t.scarp_side(s, x, z);
                if ef > 0.003 {
                    let k = (side / 20.0).clamp(-1.0, 1.0);
                    l -= 0.045 * (1.0 - (k * 0.5 + 0.5)) * ef * 0.9;
                    l += 0.02 * smooth(k) * ef;
                }
            }
            // Гейзеры: белые соляные ободки и охристые пятна у устьев
            for (vx, vz) in crate::game::gen::GEYSER_VENTS {
                let d = ((x - vx).powi(2) + (z - vz).powi(2)).sqrt();
                if d < 11.0 {
                    let ring = (0.5 + 0.5 * (d * 1.55).sin()) * (1.0 - d / 11.0);
                    l += 0.055 * ring;
                    l += 0.05 * (-(d * d) / 7.0).exp();
                    tint_bias += 1.6 * (-(d * d) / 22.0).exp();
                }
            }
            let dust = vnoise(x / 180.0, z / 180.0, t.seed ^ 0x50);
            l += (dust - 0.5) * 0.06;
            // Трещиноватая сетка реголита (тонкая тёмная паутина)
            let cr = vnoise(x / 13.0, z / 13.0, t.seed ^ 0x61);
            let ridge = 1.0 - (2.0 * cr - 1.0).abs();
            if ridge > 0.80 {
                l -= 0.022 * (ridge - 0.80) / 0.20;
            }
            let shade = crate::game::rng::hash2((x * 0.5) as i64, (z * 0.5) as i64, t.seed);
            l += 0.04 * shade;
            l -= (slope * 0.05).min(0.06);
            l += (y * 0.00012).clamp(0.0, 0.05);
            l *= ao[k];
            let l = l.clamp(0.05, 0.42);
            // Двухтонные пятна: тёплые и холодные зоны реголита
            let hz = vnoise(x / 240.0, z / 240.0, t.seed ^ 0x62);
            let tint = ((hz - 0.5) * 2.0 + tint_bias).clamp(-2.0, 2.0);
            colors.push([
                (l * (1.0 + 0.08 * tint)).max(0.0),
                l * (1.0 + 0.02 * tint),
                (l * (1.0 - 0.10 * tint)).max(0.0),
                1.0,
            ]);
            k += 1;
        }
    }

    let mut indices: Vec<u32> = Vec::with_capacity((n - 1) * (n - 1) * 6);
    for j in 0..(n - 1) {
        for i in 0..(n - 1) {
            let a = (j * n + i) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));

    // Детальная текстура реголита (numpy-шум: зерно, камешки, трещины,
    // микрократеры) тайлом 6 м поверх макроцвета вершин; ground_depth.bin —
    // та же геометрия в виде высот: параллакс смещает UV под перспективой,
    // камешки и трещины получают объём вблизи (0.04 × 6 м ≈ 0.24 м хода).
    let ground = crate::view::props::tex_from_raw(
        include_bytes!("../../assets/textures/ground_detail.bin"),
        2048,
        2048,
    );
    let depth = crate::view::props::tex_from_raw(
        include_bytes!("../../assets/textures/ground_depth.bin"),
        2048,
        2048,
    );
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(ground)),
        depth_map: Some(images.add(depth)),
        parallax_depth_scale: 0.04,
        parallax_mapping_method: ParallaxMappingMethod::Occlusion,
        max_parallax_layer_count: 16.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(2.0 * HALF / 6.0)),
        perceptual_roughness: 0.96,
        metallic: 0.0,
        ..default()
    });

    commands
        .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Name::new("terrain")))
        .id()
}
