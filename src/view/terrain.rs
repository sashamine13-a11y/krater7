//! Меш кратера: сетка 512×512 над аналитическим рельефом; макроцвет реголита
//! (ореолы выбросов, лучи «Око», пятна пыли) + детальная текстура-тайл 6 м.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::game::gen::Terrain;

const HALF: f32 = 3200.0;
const N: usize = 512;

/// Построить и заспавнить меш рельефа, вернуть сущность.
pub fn build_terrain(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    t: &Terrain,
) -> Entity {
    let n = N;
    let step = 2.0 * HALF / (n - 1) as f32;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n * n);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * n);

    for j in 0..n {
        for i in 0..n {
            let x = -HALF + i as f32 * step;
            let z = -HALF + j as f32 * step;
            let y = t.height(x, z);
            let g = t.grad(x, z);
            let slope = (g.x * g.x + g.z * g.z).sqrt();
            let nlen = (g.x * g.x + 1.0 + g.z * g.z).sqrt().max(1e-6);
            positions.push([x, y, z]);
            normals.push([-g.x / nlen, 1.0 / nlen, -g.z / nlen]);
            uvs.push([i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32]);

            // Макроцвет реголита — не повторяется по карте (против тильности тайла):
            // светлые ореолы выбросов вокруг кратеров, тёмное дно, лучи от «Око»,
            // крупно-пятнистая пыль; склоны темнее, нарастающая с высотой светлость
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
                for k in 0..6u32 {
                    let a0 = k as f32 * (std::f32::consts::PI / 3.0) + 0.5;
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
            let l = l.clamp(0.08, 0.42);
            colors.push([l, l * 1.01, l * 1.05, 1.0]);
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
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));

    // Детальная текстура реголита (numpy-шум: зерно, камешки, трещины,
    // микрократеры) тайлом 6 м поверх макроцвета вершин; mip-цепочка +
    // анизотропия внутри Image убирают мерцание вдали
    let ground = crate::view::props::tex_from_raw(
        include_bytes!("../../assets/textures/ground_detail.bin"),
        512,
        512,
    );
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(ground)),
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(2.0 * HALF / 6.0)),
        perceptual_roughness: 0.96,
        metallic: 0.0,
        ..default()
    });
    commands
        .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Name::new("terrain")))
        .id()
}
