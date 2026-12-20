//! True SAH-split flat BVH Ray-Traced Hemisphere Vertex Ambient Occlusion & Bent Normals baker.
//! Uses exact Möller-Trumbore ray-triangle occlusion parallelized with `rayon` on native targets.

use std::time::Instant;

use glam::Vec3;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

use crate::mesh::TreeMesh;
use crate::params::AoSettings;

#[derive(Clone, Copy)]
struct Tri {
    a: Vec3,
    e1: Vec3,
    e2: Vec3,
    min: Vec3,
    max: Vec3,
    centroid: Vec3,
}

#[derive(Clone, Copy)]
struct BvhNode {
    min: Vec3,
    max: Vec3,
    /// If `count > 0`, leaf starting at `left_or_first` with `count` triangles.
    /// Otherwise interior node with children `left_or_first` and `right`.
    left_or_first: u32,
    right: u32,
    count: u32,
}

struct FlatBvh {
    tris: Vec<Tri>,
    nodes: Vec<BvhNode>,
}

impl FlatBvh {
    fn build(mesh: &TreeMesh) -> Self {
        let mut tris = Vec::with_capacity(mesh.stats.total_triangles.max(64));
        for sm in &mesh.submeshes {
            for t in sm.indices.chunks_exact(3) {
                let a = Vec3::from_array(sm.vertices[t[0] as usize].pos);
                let b = Vec3::from_array(sm.vertices[t[1] as usize].pos);
                let c = Vec3::from_array(sm.vertices[t[2] as usize].pos);
                let e1 = b - a;
                let e2 = c - a;
                if e1.cross(e2).length_squared() < 1e-12 {
                    continue;
                }
                let min = a.min(b).min(c);
                let max = a.max(b).max(c);
                tris.push(Tri {
                    a,
                    e1,
                    e2,
                    min,
                    max,
                    centroid: (a + b + c) * (1.0 / 3.0),
                });
            }
        }
        let mut nodes = Vec::with_capacity(tris.len().max(1) * 2);
        if !tris.is_empty() {
            let n = tris.len();
            build_node(&mut tris, 0, n, &mut nodes);
        }
        Self { tris, nodes }
    }

    #[inline]
    fn occluded(&self, origin: Vec3, dir: Vec3, max_t: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv_dir = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        stack[0] = 0;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if !aabb_hit(origin, inv_dir, node.min, node.max, max_t) {
                continue;
            }
            if node.count > 0 {
                let start = node.left_or_first as usize;
                let end = start + node.count as usize;
                for tri in &self.tris[start..end] {
                    if ray_tri_hit(origin, dir, tri, max_t) {
                        return true;
                    }
                }
            } else {
                if sp + 2 <= stack.len() {
                    stack[sp] = node.left_or_first;
                    stack[sp + 1] = node.right;
                    sp += 2;
                }
            }
        }
        false
    }
}

fn build_node(tris: &mut [Tri], start: usize, end: usize, nodes: &mut Vec<BvhNode>) -> u32 {
    let mut bmin = Vec3::splat(f32::INFINITY);
    let mut bmax = Vec3::splat(f32::NEG_INFINITY);
    let mut cmin = Vec3::splat(f32::INFINITY);
    let mut cmax = Vec3::splat(f32::NEG_INFINITY);
    for t in &tris[start..end] {
        bmin = bmin.min(t.min);
        bmax = bmax.max(t.max);
        cmin = cmin.min(t.centroid);
        cmax = cmax.max(t.centroid);
    }
    let idx = nodes.len() as u32;
    let count = end - start;
    let extent = cmax - cmin;
    let axis = if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    };

    if count <= 6 || extent[axis] < 1e-5 {
        nodes.push(BvhNode {
            min: bmin,
            max: bmax,
            left_or_first: start as u32,
            right: 0,
            count: count as u32,
        });
        return idx;
    }

    let split_pos = 0.5 * (cmin[axis] + cmax[axis]);
    let mut mid = start;
    for i in start..end {
        if tris[i].centroid[axis] < split_pos {
            tris.swap(i, mid);
            mid += 1;
        }
    }
    if mid == start || mid == end {
        mid = start + count / 2;
    }

    nodes.push(BvhNode {
        min: bmin,
        max: bmax,
        left_or_first: 0,
        right: 0,
        count: 0,
    });
    let left = build_node(tris, start, mid, nodes);
    let right = build_node(tris, mid, end, nodes);
    nodes[idx as usize].left_or_first = left;
    nodes[idx as usize].right = right;
    idx
}

#[inline]
fn aabb_hit(orig: Vec3, inv_dir: Vec3, bmin: Vec3, bmax: Vec3, max_t: f32) -> bool {
    let t0 = (bmin - orig) * inv_dir;
    let t1 = (bmax - orig) * inv_dir;
    let tmin = t0.min(t1).max_element().max(1e-4);
    let tmax = t0.max(t1).min_element().min(max_t);
    tmax >= tmin
}

#[inline]
fn ray_tri_hit(orig: Vec3, dir: Vec3, tri: &Tri, max_t: f32) -> bool {
    let h = dir.cross(tri.e2);
    let det = tri.e1.dot(h);
    if det.abs() < 1e-7 {
        return false;
    }
    let inv_det = 1.0 / det;
    let s = orig - tri.a;
    let u = s.dot(h) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(tri.e1);
    let v = dir.dot(q) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = tri.e2.dot(q) * inv_det;
    t > 1e-3 && t < max_t
}

/// Bake exact BVH ray-traced hemisphere Vertex AO into `vertex.wind[3]`, modulate `vertex.color[0..3]`,
/// and compute per-vertex Bent Normals into `submesh.bent_normals`.
pub fn compute_vertex_ao(mesh: &mut TreeMesh, settings: &AoSettings) -> u64 {
    let t0 = Instant::now();
    if mesh.submeshes.is_empty() || !mesh.bbox.is_valid() {
        return 0;
    }

    let bvh = FlatBvh::build(mesh);
    let size = mesh.bbox.size();
    let max_dim = size[0].max(size[1]).max(size[2]).max(0.2);
    let ray_len = settings.ray_length.clamp(0.1, 20.0).min(max_dim * 1.4);
    let eps = (max_dim * 0.0025).clamp(0.002, 0.02);

    // Cosine-weighted stratified Fibonacci hemisphere directions
    let rays = settings.ray_count.clamp(4, 64) as usize;
    let mut dirs = Vec::with_capacity(rays);
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    for i in 0..rays {
        let z = ((i as f32 + 0.5) / rays as f32).clamp(0.06, 0.99);
        let y = z.sqrt();
        let r = (1.0 - z).sqrt();
        let theta = golden * i as f32;
        dirs.push(Vec3::new(theta.cos() * r, y, theta.sin() * r));
    }

    let strength = (settings.strength / 100.0).clamp(0.0, 1.0);
    let min_y = mesh.bbox.min[1];

    let eval_vertex = |v_pos: [f32; 3], v_norm: [f32; 3]| -> (f32, [f32; 3]) {
        let p = Vec3::from_array(v_pos);
        let n = Vec3::from_array(v_norm).normalize_or(Vec3::Y);
        let up = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let tangent = up.cross(n).normalize_or(Vec3::X);
        let bitangent = n.cross(tangent).normalize_or(Vec3::Z);
        let orig = p + n * eps;

        let mut occluded = 0u32;
        let mut bent = Vec3::ZERO;
        for &d in &dirs {
            let wd = (tangent * d.x + n * d.y + bitangent * d.z).normalize_or(n);
            let ground_hit = wd.y < -0.02 && ((min_y - orig.y) / wd.y) > 0.0 && ((min_y - orig.y) / wd.y) < ray_len;
            if ground_hit || bvh.occluded(orig, wd, ray_len) {
                occluded += 1;
            } else {
                bent += wd;
            }
        }
        let raw_ao = 1.0 - (occluded as f32 / rays as f32);
        let ao = (1.0 - strength) + strength * raw_ao.clamp(0.14, 1.0);
        let bent_n = if bent.length_squared() > 1e-4 { bent.normalize() } else { n };
        (ao, bent_n.to_array())
    };

    for sm in &mut mesh.submeshes {
        #[cfg(not(target_arch = "wasm32"))]
        let results: Vec<(f32, [f32; 3])> = sm
            .vertices
            .par_iter()
            .map(|v| eval_vertex(v.pos, v.normal))
            .collect();
        #[cfg(target_arch = "wasm32")]
        let results: Vec<(f32, [f32; 3])> = sm
            .vertices
            .iter()
            .map(|v| eval_vertex(v.pos, v.normal))
            .collect();

        sm.bent_normals.clear();
        sm.bent_normals.reserve(results.len());
        for (v, (ao, bn)) in sm.vertices.iter_mut().zip(results.into_iter()) {
            let prev_ao = v.wind[3].max(0.05);
            let ratio = ao / prev_ao;
            v.color[0] = (v.color[0] * ratio).clamp(0.0, 1.0);
            v.color[1] = (v.color[1] * ratio).clamp(0.0, 1.0);
            v.color[2] = (v.color[2] * ratio).clamp(0.0, 1.0);
            v.wind[3] = ao;
            sm.bent_normals.push(bn);
        }
    }

    t0.elapsed().as_micros() as u64
}

/// Reset vertex AO channel back to 1.0 and clear bent normals.
pub fn clear_vertex_ao(mesh: &mut TreeMesh) {
    for sm in &mut mesh.submeshes {
        sm.bent_normals.clear();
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
