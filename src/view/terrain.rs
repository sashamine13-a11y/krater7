//! Меш кратера: сетка 512×512 над аналитическим рельефом; макроцвет реголита
//! (ореолы выбросов, лучи «Око», пятна пыли) с запечённым AO (мягкие тени в
//! подножиях валов без realtime shadowmaps) + детальная текстура-тайл 6 м
//! с parallax-глубиной (ground_depth.bin + тангенты). За краем карты — кольцо
//! дальних гор: маскирует обрыв и даёт глубину горизонту.

use bevy::pbr::ParallaxMappingMethod;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::game::gen::Terrain;

const HALF: f32 = 3200.0;
const N: usize = 512;

/// Построить и заспавнить меш рельефа и кольцо дальних гор; вернуть сущности.
pub fn build_terrain(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    t: &Terrain,
) -> (Entity, Entity) {
    let n = N;
    let step = 2.0 * HALF / (n - 1) as f32;

    // Карта высот и склонов для запекания AO и цвета (один проход t.height/grad
    // вместо повторов во втором цикле)
    let mut hm = vec![0.0f32; n * n];
    let mut sl = vec![0.0f32; n * n];
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut tangents: Vec<[f32; 4]> = Vec::with_capacity(n * n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n * n);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * n);

    for j in 0..n {
        for i in 0..n {
            let x = -HALF + i as f32 * step;
            let z = -HALF + j as f32 * step;
            let y = t.height(x, z);
            hm[j * n + i] = y;
            let g = t.grad(x, z);
            let slope = (g.x * g.x + g.z * g.z).sqrt();
            sl[j * n + i] = slope;
            let nlen = (g.x * g.x + 1.0 + g.z * g.z).sqrt().max(1e-6);
            positions.push([x, y, z]);
            normals.push([-g.x / nlen, 1.0 / nlen, -g.z / nlen]);
            // Тангент вдоль +u ( мировая +x): нужен шейдеру для parallax-глубины.
            // Битангент = w × cross(N, T) должен смотреть в +z (направление +v) → w = −1
            let tl = (1.0 + g.x * g.x).sqrt().max(1e-6);
            tangents.push([1.0 / tl, g.x / tl, 0.0, -1.0]);
            uvs.push([i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32]);

            // Запечённое AO добавим после первого прохода — место под цвет
            colors.push([0.0, 0.0, 0.0, 1.0]);
        }
    }

    // Запекание AO по карте высот: 16 направлений × 14 шагов (9..218 м).
    // Затенение там, где соседние точки выше (подножия валов, стенки кратеров);
    // дно кратера остаётся светлым — небо над ним открыто.
    const DIRS: usize = 16;
    const STEPS: usize = 14;
    let mut ao = vec![1.0f32; n * n];
    for j in 0..n {
        for i in 0..n {
            let h0 = hm[j * n + i];
            let mut occ = 0.0f32;
            for d in 0..DIRS {
                let a = (d as f32 / DIRS as f32) * std::f32::consts::TAU;
                let (ca, sa) = (a.cos(), a.sin());
                let mut o = 0.0f32;
                let mut dr = step * 0.7;
                for _s in 0..STEPS {
                    let fi = i as f32 + ca * dr / step;
                    let fj = j as f32 + sa * dr / step;
                    let (ii, jj) = (fi.round() as isize, fj.round() as isize);
                    if ii < 0 || jj < 0 || ii >= n as isize || jj >= n as isize {
                        break;
                    }
                    let dh = hm[jj as usize * n + ii as usize] - h0;
                    if dh > 0.0 {
                        o = o.max((dh / (dr * 0.30)).min(1.0) * (1.0 - dr / 220.0).max(0.0));
                    }
                    dr *= 1.28;
                }
                occ += o;
            }
            ao[j * n + i] = 1.0 - 0.45 * (occ / DIRS as f32);
        }
    }

    // Макроцвет реголита — не повторяется по карте (против тильности тайла):
    // светлые ореолы выбросов вокруг кратеров, тёмное дно, лучи от «Око»,
    // крупно-пятнистая пыль; склоны темнее, нарастающая с высотой светлость;
    // затем всё умножается на запечённое AO
    let mut k = 0usize;
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + i as f32 * step;
            let z = -HALF + j as f32 * step;
            let y = hm[j * n + i];
            let slope = sl[j * n + i];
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
            let dust = crate::game::rng::vnoise(x / 180.0, z / 180.0, t.seed ^ 0x50);
            l += (dust - 0.5) * 0.06;
            let shade = crate::game::rng::hash2((x * 0.5) as i64, (z * 0.5) as i64, t.seed);
            l += 0.04 * shade;
            l -= (slope * 0.05).min(0.06);
            l += (y * 0.00012).clamp(0.0, 0.05);
            l *= ao[k];
            let l = l.clamp(0.05, 0.42);
            colors[k] = [l, l * 1.01, l * 1.05, 1.0];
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
    // микрократеры) тайлом 6 м поверх макроцвета вершин; mip-цепочка +
    // анизотропия внутри Image убирают мерцание вдали. ground_depth.bin —
    // та же геометрия в виде высот (белый = низ, чёрный = верх): параллакс
    // смещает UV под перспективой — камешки и трещины получают объём вблизи.
    // 0.04 × тайл 6 м ≈ 0.24 м полного хода глубины.
    let ground = crate::view::props::tex_from_raw(
        include_bytes!("../../assets/textures/ground_detail.bin"),
        512,
        512,
    );
    let depth = crate::view::props::tex_from_raw(
        include_bytes!("../../assets/textures/ground_depth.bin"),
        512,
        512,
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
    let terrain_e = commands
        .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Name::new("terrain")))
        .id();

    let horizon_e = commands
        .spawn((
            Mesh3d(meshes.add(horizon_mesh(t))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                fog_enabled: false,
                cull_mode: None,
                ..default()
            })),
            Name::new("horizon_ridge"),
        ))
        .id();

    (terrain_e, horizon_e)
}

/// Кольцо дальних гор за краем карты (3260..5900 м, игрок ограничен 2492 м):
/// силуэт хребта по 144 сегментам — гребень из value-noise, склоны к базовому
/// плато с обеих сторон. Нерушимое: полная геометрия рисуется изнутри.
fn horizon_mesh(t: &Terrain) -> Mesh {
    const SEG: usize = 144;
    const R0: f32 = HALF + 60.0;
    const R1: f32 = 3900.0;
    const R2: f32 = 5900.0;
    const TAU: f32 = std::f32::consts::TAU;

    let mut pos: Vec<[f32; 3]> = Vec::with_capacity((SEG + 1) * 3);
    let mut nor: Vec<[f32; 3]> = Vec::with_capacity((SEG + 1) * 3);
    let mut col: Vec<[f32; 4]> = Vec::with_capacity((SEG + 1) * 3);
    let mut peak_h: Vec<f32> = Vec::with_capacity(SEG + 1);

    for s in 0..=SEG {
        let a = s as f32 / SEG as f32 * TAU;
        let (dx, dz) = (a.cos(), a.sin());
        // высота гребня: две октавы шума по координатам кольца (бесшовный wrap)
        let n1 = crate::game::rng::vnoise(dx * 2600.0, dz * 2600.0, 0x50AA_0001);
        let n2 = crate::game::rng::vnoise(dx * 6100.0, dz * 6100.0, 0x50AA_0002);
        let peak = 150.0 + (n1 - 0.5) * 2.0 * 240.0 + (n2 - 0.5) * 2.0 * 70.0;
        let peak = peak.max(60.0);
        peak_h.push(peak);
        let r1 = R1 + (n2 - 0.5) * 700.0;
        let y0 = t.height(dx * R0, dz * R0);
        let y2 = t.height(dx * R2, dz * R2);
        // светлость: базовое плато темнее, гребни чуть светлее и холоднее
        let lb = 0.062 + (n1 - 0.5) * 0.016;
        let lr = lb + peak / 500.0 * 0.045 + 0.018;
        pos.push([dx * R0, y0 - 4.0, dz * R0]); // чуть утоплен под меш рельефа
        pos.push([dx * r1, y0 + peak, dz * r1]);
        pos.push([dx * R2, y2 + peak * 0.22, dz * R2]);
        for (l, k) in [(lb, 1.0f32), (lr, 1.06f32), (lb + 0.02, 1.1f32)] {
            let c = (l * k).max(0.0);
            col.push([c * 0.92, c * 0.99, c * 1.16, 1.0]);
            nor.push([-dx, 0.3, -dz]);
        }
    }

    let mut idx: Vec<u32> = Vec::with_capacity(SEG * 12);
    for s in 0..SEG {
        let a = (s * 3) as u32;
        let b = a + 1;
        let c = a + 2;
        let a2 = ((s + 1) * 3) as u32;
        let b2 = a2 + 1;
        let c2 = a2 + 2;
        idx.extend_from_slice(&[a, b, b2, a, b2, a2, b, c, c2, b, c2, b2]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}
