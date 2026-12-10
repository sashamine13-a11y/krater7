//! Меш кратера: сетка 320×320 над аналитическим рельефом, вертексные цвета реголита.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::game::gen::Terrain;

const HALF: f32 = 3200.0;
const N: usize = 320;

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
            let nlen = (g.x * g.x + 1.0 + g.z * g.z).sqrt().max(1e-6);
            positions.push([x, y, z]);
            normals.push([-g.x / nlen, 1.0 / nlen, -g.z / nlen]);
            uvs.push([i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32]);

            // Цвет реголита: серый с шумом; склоны темнее; валы чуть светлее
            let slope = t.slope(x, z);
            let shade = crate::game::rng::hash2((x * 0.5) as i64, (z * 0.5) as i64, t.seed);
            let mut l = 0.20 + 0.05 * shade;
            l -= (slope * 0.05).min(0.06);
            l += (y * 0.00012).clamp(0.0, 0.05);
            let spots = crate::game::rng::hash2((x * 0.05) as i64, (z * 0.05) as i64, t.seed ^ 0x55);
            if spots > 0.93 {
                l -= 0.04;
            }
            let l = l.clamp(0.08, 0.4);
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

    // Текстура реголита поверх вертексных цветов: мелкая зернистость без
    // мерцания вдали (mip-цепочка + анизотропия внутри Image)
    let ground = crate::view::props::make_tex(256, 256, &|u, v| {
        let n = crate::view::props::tex_noise(u, v, 0x60);
        let m = crate::view::props::tex_noise(u * 9.0, v * 9.0, 0x61);
        let l = 0.82 + 0.16 * n + 0.06 * m;
        if crate::view::props::tex_noise(u * 4.0, v * 4.0, 0x62) > 0.94 {
            [l * 0.78, l * 0.78, l * 0.82] // тёмные пятна породы
        } else {
            [l * 1.02, l * 1.0, l * 0.97]
        }
    });
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(ground)),
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(16.0)),
        perceptual_roughness: 0.96,
        metallic: 0.0,
        ..default()
    });
    commands
        .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Name::new("terrain")))
        .id()
}
