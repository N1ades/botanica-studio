//! Fast spatial-grid Vertex Ambient Occlusion baker for TreeMesh.

use std::collections::HashMap;
use std::time::Instant;

use glam::Vec3;

use crate::mesh::TreeMesh;
use crate::params::AoSettings;

/// Bake hemisphere Vertex AO into `vertex.wind[3]` and modulate `vertex.color[0..3]`.
/// Uses a fast 3D occupancy hash grid so baking thousands of vertices takes only a few ms.
pub fn compute_vertex_ao(mesh: &mut TreeMesh, settings: &AoSettings) -> u64 {
    let t0 = Instant::now();
    if mesh.submeshes.is_empty() || !mesh.bbox.is_valid() {
        return 0;
    }

    let size = mesh.bbox.size();
    let max_dim = size[0].max(size[1]).max(size[2]).max(0.2);
    let ray_len = settings.ray_length.clamp(0.1, 20.0).min(max_dim * 1.2);
    let cell_size = (ray_len / 5.0).max(0.05);
    let inv_cell = 1.0 / cell_size;

    // Populate spatial occupancy grid with triangle centroids
    let mut grid: HashMap<(i32, i32, i32), u16> = HashMap::with_capacity(4096);
    for sm in &mesh.submeshes {
        for tri in sm.indices.chunks_exact(3) {
            let a = Vec3::from_array(sm.vertices[tri[0] as usize].pos);
            let b = Vec3::from_array(sm.vertices[tri[1] as usize].pos);
            let c = Vec3::from_array(sm.vertices[tri[2] as usize].pos);
            let mid = (a + b + c) * (1.0 / 3.0);
            let key = (
                (mid.x * inv_cell).floor() as i32,
                (mid.y * inv_cell).floor() as i32,
                (mid.z * inv_cell).floor() as i32,
            );
            let e = grid.entry(key).or_insert(0);
            *e = e.saturating_add(1);
        }
    }

    // Stratified Fibonacci hemisphere directions
    let rays = settings.ray_count.clamp(4, 64) as usize;
    let mut dirs = Vec::with_capacity(rays);
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    for i in 0..rays {
        let y = ((i as f32 + 0.5) / rays as f32).clamp(0.05, 0.99);
        let r = (1.0 - y * y).sqrt();
        let theta = golden * i as f32;
        dirs.push(Vec3::new(theta.cos() * r, y, theta.sin() * r));
    }

    let strength = (settings.strength / 100.0).clamp(0.0, 1.0);
    let min_y = mesh.bbox.min[1];
    let steps = 4;

    for sm in &mut mesh.submeshes {
        for v in &mut sm.vertices {
            let p = Vec3::from_array(v.pos);
            let n = Vec3::from_array(v.normal).normalize_or(Vec3::Y);
            let up = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
            let tangent = up.cross(n).normalize_or(Vec3::X);
            let bitangent = n.cross(tangent).normalize_or(Vec3::Z);

            let mut occluded = 0.0f32;
            for d in &dirs {
                let wd = (tangent * d.x + n * d.y + bitangent * d.z).normalize_or(n);
                let mut hit = 0.0f32;
                for s in 1..=steps {
                    let dist = (s as f32 / steps as f32) * ray_len;
                    let sp = p + wd * dist;
                    if sp.y < min_y {
                        hit = 1.0;
                        break;
                    }
                    let key = (
                        (sp.x * inv_cell).floor() as i32,
                        (sp.y * inv_cell).floor() as i32,
                        (sp.z * inv_cell).floor() as i32,
                    );
                    if let Some(&cnt) = grid.get(&key) {
                        if cnt >= 2 {
                            hit = (cnt as f32 / 6.0).min(1.0);
                            break;
                        }
                    }
                }
                occluded += hit;
            }

            let raw_ao = 1.0 - (occluded / rays as f32);
            let ao = (1.0 - strength) + strength * raw_ao.clamp(0.18, 1.0);
            let prev_ao = v.wind[3].max(0.05);
            let ratio = ao / prev_ao;
            v.color[0] = (v.color[0] * ratio).clamp(0.0, 1.0);
            v.color[1] = (v.color[1] * ratio).clamp(0.0, 1.0);
            v.color[2] = (v.color[2] * ratio).clamp(0.0, 1.0);
            v.wind[3] = ao;
        }
    }

    t0.elapsed().as_micros() as u64
}

/// Reset vertex AO channel back to 1.0.
pub fn clear_vertex_ao(mesh: &mut TreeMesh) {
    for sm in &mut mesh.submeshes {
        for v in &mut sm.vertices {
            let prev_ao = v.wind[3].max(0.05);
            if (prev_ao - 1.0).abs() > 1e-4 {
                let inv = 1.0 / prev_ao;
                v.color[0] = (v.color[0] * inv).clamp(0.0, 1.0);
                v.color[1] = (v.color[1] * inv).clamp(0.0, 1.0);
                v.color[2] = (v.color[2] * inv).clamp(0.0, 1.0);
                v.wind[3] = 1.0;
            }
        }
    }
}
