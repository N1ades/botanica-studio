//! High-performance, zero-NaN procedural 3D tree geometry builder (<1ms typical rebuild).

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Mat3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::curve::Curve;
use crate::params::*;
use crate::rng::Rng;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// RGB albedo tint * AO, A = opacity/mask
    pub color: [f32; 4],
    /// R = branch phase, G = trunk sway weight, B = leaf flutter weight, A = vertex AO [0..1]
    pub wind: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Trunk,
    Branch,
    Branchlet,
    Leaf,
    Mesh,
    Imposter,
}

#[derive(Clone, Debug)]
pub struct SubMesh {
    pub name: String,
    pub kind: PartKind,
    pub generator_index: usize,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub base_color: [f32; 3],
    pub texture_diffuse: Option<String>,
    pub texture_normal: Option<String>,
    pub texture_roughness: Option<String>,
    pub texture_translucency: Option<String>,
    pub alpha_test: bool,
    pub double_sided: bool,
    /// Optional non-overlapping Lightmap UV2 channel (generated on demand for Unity/VRChat Bakery).
    pub uv2: Vec<[f32; 2]>,
    /// Optional BVH ray-traced Bent Normals (computed alongside Vertex AO).
    pub bent_normals: Vec<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BranchAnchor {
    pub branch_id: u32,
    pub generator_index: usize,
    pub origin: [f32; 3],
    pub mid: [f32; 3],
    pub tip: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct RayPickHit {
    pub distance: f32,
    pub world_pos: [f32; 3],
    pub submesh_index: usize,
    pub kind: PartKind,
    pub generator_index: usize,
    pub branch_id: Option<u32>,
}

impl SubMesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct BoundingBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl BoundingBox {
    pub fn empty() -> Self {
        Self {
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
        }
    }

    #[inline]
    pub fn include(&mut self, p: [f32; 3]) {
        for i in 0..3 {
            if p[i] < self.min[i] {
                self.min[i] = p[i];
            }
            if p[i] > self.max[i] {
                self.max[i] = p[i];
            }
        }
    }

    pub fn is_valid(&self) -> bool {
        self.min[0].is_finite() && self.max[0].is_finite()
    }

    pub fn size(&self) -> [f32; 3] {
        if !self.is_valid() {
            return [0.0; 3];
        }
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }

    pub fn center(&self) -> Vec3 {
        if !self.is_valid() {
            return Vec3::ZERO;
        }
        Vec3::new(
            0.5 * (self.min[0] + self.max[0]),
            0.5 * (self.min[1] + self.max[1]),
            0.5 * (self.min[2] + self.max[2]),
        )
    }

    pub fn height_m(&self) -> f32 {
        self.size()[1]
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PolygonStats {
    pub total_triangles: usize,
    pub total_vertices: usize,
    pub trunk_triangles: usize,
    pub branch_triangles: usize,
    pub branchlet_triangles: usize,
    pub leaf_triangles: usize,
    pub mesh_triangles: usize,
    pub actual_trunks: usize,
    pub actual_branches: usize,
    pub actual_branchlets: usize,
    pub actual_leaves: usize,
    pub actual_meshes: usize,
    pub build_time_us: u64,
    pub height_m: f32,
    pub width_m: f32,
    pub depth_m: f32,
}

#[derive(Clone, Debug)]
pub struct TreeMesh {
    pub submeshes: Vec<SubMesh>,
    pub bbox: BoundingBox,
    pub stats: PolygonStats,
    pub branch_anchors: Vec<BranchAnchor>,
}

impl Default for TreeMesh {
    fn default() -> Self {
        Self {
            submeshes: Vec::new(),
            bbox: BoundingBox::empty(),
            stats: PolygonStats::default(),
            branch_anchors: Vec::new(),
        }
    }
}

/// Fast ray-vs-TreeMesh picker for interactive 3D viewport selection, branch pruning, and bending.
pub fn pick_mesh_ray(mesh: &TreeMesh, ray_origin: Vec3, ray_dir: Vec3) -> Option<RayPickHit> {
    let dir = ray_dir.normalize_or(Vec3::NEG_Z);
    let mut best: Option<RayPickHit> = None;
    let mut best_t = f32::INFINITY;

    for (si, sm) in mesh.submeshes.iter().enumerate() {
        for tri in sm.indices.chunks_exact(3) {
            let a = Vec3::from_array(sm.vertices[tri[0] as usize].pos);
            let b = Vec3::from_array(sm.vertices[tri[1] as usize].pos);
            let c = Vec3::from_array(sm.vertices[tri[2] as usize].pos);
            let e1 = b - a;
            let e2 = c - a;
            let h = dir.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-7 {
                continue;
            }
            let inv_det = 1.0 / det;
            let s = ray_origin - a;
            let u = s.dot(h) * inv_det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = s.cross(e1);
            let v = dir.dot(q) * inv_det;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = e2.dot(q) * inv_det;
            if t > 1e-4 && t < best_t {
                best_t = t;
                let wp = ray_origin + dir * t;
                let branch_id = if sm.kind == PartKind::Branch || sm.kind == PartKind::Branchlet {
                    mesh.branch_anchors
                        .iter()
                        .filter(|ba| ba.generator_index == sm.generator_index)
                        .min_by(|x, y| {
                            let dx = dist_point_seg_sq(wp, Vec3::from_array(x.origin), Vec3::from_array(x.tip));
                            let dy = dist_point_seg_sq(wp, Vec3::from_array(y.origin), Vec3::from_array(y.tip));
                            dx.total_cmp(&dy)
                        })
                        .map(|ba| ba.branch_id)
                } else {
                    None
                };
                best = Some(RayPickHit {
                    distance: t,
                    world_pos: wp.to_array(),
                    submesh_index: si,
                    kind: sm.kind,
                    generator_index: sm.generator_index,
                    branch_id,
                });
            }
        }
    }
    best
}

#[inline]
fn dist_point_seg_sq(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length_squared()
}

#[derive(Clone, Debug)]
struct SpineNode {
    pos: Vec3,
    tangent: Vec3,
    normal: Vec3,
    binormal: Vec3,
    radius: f32,
    t: f32,
}

#[derive(Clone, Debug)]
struct Spine {
    layer: usize,
    nodes: Vec<SpineNode>,
    phase: f32,
}

impl Spine {
    fn sample(&self, t: f32) -> SpineNode {
        let t = t.clamp(0.0, 1.0);
        if self.nodes.len() <= 1 {
            return self.nodes.first().cloned().unwrap_or(SpineNode {
                pos: Vec3::ZERO,
                tangent: Vec3::Y,
                normal: Vec3::X,
                binormal: Vec3::Z,
                radius: 0.05,
                t: 0.0,
            });
        }
        let f = t * (self.nodes.len() - 1) as f32;
        let i0 = (f.floor() as usize).min(self.nodes.len() - 2);
        let i1 = i0 + 1;
        let u = f - i0 as f32;
        let a = &self.nodes[i0];
        let b = &self.nodes[i1];
        let pos = a.pos.lerp(b.pos, u);
        let tangent = a.tangent.lerp(b.tangent, u).normalize_or(Vec3::Y);
        let normal = a.normal.lerp(b.normal, u).normalize_or(Vec3::X);
        let binormal = tangent.cross(normal).normalize_or(Vec3::Z);
        let normal = binormal.cross(tangent).normalize_or(Vec3::X);
        SpineNode {
            pos,
            tangent,
            normal,
            binormal,
            radius: a.radius + (b.radius - a.radius) * u,
            t,
        }
    }
}

#[inline]
pub(crate) fn safe_frame(tangent: Vec3, prev_normal: Vec3) -> (Vec3, Vec3, Vec3) {
    let t = tangent.normalize_or(Vec3::Y);
    let mut n = prev_normal - t * prev_normal.dot(t);
    if n.length_squared() < 1e-6 {
        let up = if t.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        n = up.cross(t);
    }
    let n = n.normalize_or(Vec3::X);
    let b = t.cross(n).normalize_or(Vec3::Z);
    (t, n, b)
}

#[inline]
fn poly_scale(pct: f32) -> f32 {
    (pct / 100.0).clamp(0.1, 1.0)
}

/// Build the complete procedural 3D tree mesh in meters (Y-up).
/// Exact scale law: at `trunk.length = 100` and `general.global_tree_scale = 200`, trunk height = 2.000 m.
pub fn generate_tree_mesh(project: &TreeProject) -> TreeMesh {
    #[cfg(not(target_arch = "wasm32"))]
    let t_start = Instant::now();
    let g = &project.general;
    let me = &project.macro_env;
    let sc = &project.space_colonization;
    let sculpt = &project.sculpt;
    // Macro Age multipliers (age=0.5 is exact 1.0 identity for 100% legacy height-law fidelity)
    let age_delta = me.age.clamp(0.0, 1.0) - 0.5;
    let age_len_mult = if age_delta.abs() > 1e-4 { (1.0 + age_delta * 0.90).clamp(0.45, 1.55) } else { 1.0 };
    let age_rad_mult = if age_delta.abs() > 1e-4 { (1.0 + age_delta * 1.15).clamp(0.40, 1.85) } else { 1.0 };
    let age_crinkle_add = if age_delta > 0.05 { (age_delta - 0.05) * 24.0 } else { 0.0 };
    // Meters per Tree It length unit: 100 length * 200 scale = 2.000 m -> factor = scale / 10_000.0
    let unit_m = (g.global_tree_scale.max(1.0)) / 10_000.0 * age_len_mult;
    let tree_lod = poly_scale(g.tree_poly_reduction);
    let leaf_lod = poly_scale(g.leaf_poly_reduction);

    let mut submeshes: Vec<SubMesh> = Vec::with_capacity(
        project.trunks.len() + project.branches.len() * 2 + project.leaves.len() + project.meshes.len() + 2,
    );
    let mut trunk_spines: Vec<Spine> = Vec::with_capacity(8);
    let mut branch_spines: Vec<Spine> = Vec::with_capacity(64);
    let mut branchlet_spines: Vec<Spine> = Vec::with_capacity(128);
    let mut branch_anchors: Vec<BranchAnchor> = Vec::with_capacity(64);

    let mut stats = PolygonStats::default();

    let is_gen_allowed = |tab: TabKind, idx: usize| -> bool {
        match project.show_only_generator {
            Some((ot, oi)) => ot == tab && oi == idx,
            None => true,
        }
    };

    // ------------------------------------------------------------------
    // 1. TRUNKS
    // ------------------------------------------------------------------
    for (ti, trunk) in project.trunks.iter().enumerate() {
        if !trunk.visible || trunk.count == 0 {
            continue;
        }
        let show_mesh = g.show_trunk && is_gen_allowed(TabKind::Trunk, ti);
        let mut rng = Rng::from_seed_pair(g.seed, 0x1000 + ti as u32);
        let segs = ((trunk.segments as f32 * tree_lod).round() as usize).clamp(2, 128);
        let sides = ((trunk.sides as f32 * tree_lod).round() as usize).clamp(3, 64);

        let mut verts = Vec::with_capacity(if show_mesh { (segs + 2) * (sides + 1) * trunk.count as usize } else { 0 });
        let mut idxs = Vec::with_capacity(if show_mesh { segs * sides * 6 * trunk.count as usize } else { 0 });

        for c in 0..trunk.count {
            let frac = if trunk.count > 1 { c as f32 / (trunk.count - 1) as f32 } else { 0.0 };
            let len_mult = match trunk.length_mode {
                DistributionMode::Decrease => 1.0 - frac * 0.25,
                DistributionMode::Increase => 0.75 + frac * 0.25,
                DistributionMode::Randomize => rng.range(0.75, 1.0),
                DistributionMode::Constant => 1.0,
            } * trunk.length_curve.sample(frac).max(0.1);

            let total_len = (trunk.length + trunk.length_increment * c as f32).max(1.0) * len_mult * unit_m;
            // Radius in meters: matches Tree It's ~1:25..1:40 trunk slenderness at radius=26..30
            let base_rad = (trunk.radius.max(0.5) * 0.00145) * (g.global_tree_scale / 100.0) * age_rad_mult;

            let mut origin = Vec3::new(trunk.offset[0], trunk.offset[1], trunk.offset[2]) * unit_m;
            let mut init_dir = Vec3::Y;
            if trunk.count > 1 {
                let ang = (c as f32 / trunk.count as f32) * TAU + rng.signed() * 0.45;
                if trunk.position_randomize > 0.0 {
                    let spread = trunk.position_randomize * 0.015 * unit_m * 10.0;
                    let dist = rng.range(0.25, 1.0) * spread;
                    origin.x += ang.cos() * dist;
                    origin.z += ang.sin() * dist;
                }
                // Radial root-crown base splay for multi-stem shrubs, flowers, grasses & herbs
                let bend_mag = trunk.bend_max.abs().max(trunk.bend_min.abs());
                if bend_mag > 2.0 || trunk.position_randomize > 0.0 {
                    let splay_deg = (bend_mag * 0.55 + 4.0).clamp(5.0, 32.0) * rng.range(0.45, 1.05);
                    let sr = splay_deg.to_radians();
                    init_dir = Vec3::new(ang.cos() * sr.sin(), sr.cos(), ang.sin() * sr.sin()).normalize_or(Vec3::Y);
                }
            }

            let bend_deg = rng.range(trunk.bend_min, trunk.bend_max);
            let turn_deg = rng.range(trunk.turn_min, trunk.turn_max);
            let twist_deg = rng.range(trunk.twist_min, trunk.twist_max);
            let phase = rng.f32();

            let spine = build_trunk_spine(
                ti,
                origin,
                init_dir,
                Vec3::X,
                total_len,
                base_rad,
                segs,
                trunk,
                bend_deg,
                turn_deg,
                twist_deg,
                phase,
                age_crinkle_add,
                &sc.obstacles,
                &mut rng,
            );
            if show_mesh {
                emit_tube_mesh(
                    &spine.nodes,
                    sides,
                    trunk.sides_reduction as usize,
                    trunk.end_segment,
                    g.show_stumps,
                    trunk.scale_u / 100.0,
                    trunk.scale_v / 100.0,
                    trunk.scroll_u / 100.0,
                    trunk.scroll_v / 100.0,
                    trunk.base_flare / 100.0,
                    trunk.flare_sides as f32,
                    trunk.flare_radius / 100.0,
                    trunk.flare_amplitude / 100.0,
                    trunk.flare_amplitude_freq,
                    &trunk.flare_curve,
                    trunk.bellow / 100.0,
                    trunk.bellow_freq,
                    trunk.flatten / 100.0,
                    trunk.radius_noise / 100.0,
                    trunk.bark_color,
                    phase,
                    0.25,
                    &mut rng,
                    &mut verts,
                    &mut idxs,
                );
            }

            // Trunk Splits
            if trunk.split_count > 0 {
                for s_i in 0..trunk.split_count {
                    let st = rng.range(trunk.split_min, trunk.split_max) / 100.0;
                    let anchor = spine.sample(st);
                    let yaw = (s_i as f32 / trunk.split_count as f32) * TAU + rng.signed() * 0.6;
                    let pitch_rad = (trunk.split_angle + trunk.split_angle_increment * s_i as f32).to_radians();
                    let dir = rotate_around_axis(
                        anchor.tangent,
                        (anchor.normal * yaw.cos() + anchor.binormal * yaw.sin()).normalize_or(Vec3::X),
                        pitch_rad,
                    );
                    let slen = total_len * (1.0 - st * 0.6) * (rng.range(trunk.split_length_min, trunk.split_length_max) / 100.0);
                    let srad = anchor.radius * (trunk.split_radius / 100.0);
                    let split_spine = build_trunk_spine(
                        ti,
                        anchor.pos,
                        dir,
                        anchor.normal,
                        slen.max(0.05),
                        srad.max(0.004),
                        (segs / 2).max(4),
                        trunk,
                        rng.range(trunk.split_bend_min, trunk.split_bend_max),
                        rng.range(trunk.turn_min, trunk.turn_max),
                        0.0,
                        rng.f32(),
                        age_crinkle_add,
                        &sc.obstacles,
                        &mut rng,
                    );
                    if show_mesh {
                        emit_tube_mesh(
                            &split_spine.nodes,
                            (sides * 3 / 4).max(4),
                            trunk.sides_reduction as usize,
                            trunk.end_segment,
                            g.show_stumps,
                            trunk.scale_u / 100.0,
                            trunk.scale_v / 100.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                            1.0,
                            &trunk.flare_curve,
                            0.0,
                            1.0,
                            trunk.flatten / 100.0,
                            trunk.radius_noise / 100.0,
                            trunk.bark_color,
                            split_spine.phase,
                            0.45,
                            &mut rng,
                            &mut verts,
                            &mut idxs,
                        );
                    }
                    trunk_spines.push(split_spine);
                }
            }

            trunk_spines.push(spine);
            stats.actual_trunks += 1;
        }

        if show_mesh && !idxs.is_empty() {
            stats.trunk_triangles += idxs.len() / 3;
            submeshes.push(SubMesh {
                name: trunk.name.clone(),
                kind: PartKind::Trunk,
                generator_index: ti,
                vertices: verts,
                indices: idxs,
                base_color: trunk.bark_color,
                texture_diffuse: trunk.texture.diffuse.clone(),
                texture_normal: trunk.texture.normal.clone(),
                texture_roughness: trunk.texture.roughness.clone(),
                texture_translucency: trunk.texture.translucency.clone(),
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // ------------------------------------------------------------------
    // 2. BRANCHES & BRANCHLETS (Branch / Twig / Roots / Knots)
    // ------------------------------------------------------------------
    for (bi, br) in project.branches.iter().enumerate() {
        if !br.visible || br.count == 0 {
            continue;
        }
        let show_br = g.show_branches && is_gen_allowed(TabKind::Branch, bi);
        let show_bl = g.show_branchlets && is_gen_allowed(TabKind::Branch, bi);
        let mut rng = Rng::from_seed_pair(g.seed, 0x2000 + bi as u32);

        let parent_indices: Vec<usize> = match br.attachment {
            AttachmentTarget::Trunk => trunk_spines
                .iter()
                .enumerate()
                .filter(|(_, s)| s.layer == br.attachment_layer || br.attachment_layer >= project.trunks.len())
                .map(|(i, _)| i)
                .collect(),
            AttachmentTarget::Branch => branch_spines
                .iter()
                .enumerate()
                .filter(|(_, s)| s.layer == br.attachment_layer)
                .map(|(i, _)| i)
                .collect(),
            AttachmentTarget::Branchlet => branchlet_spines
                .iter()
                .enumerate()
                .filter(|(_, s)| s.layer == br.attachment_layer)
                .map(|(i, _)| i)
                .collect(),
        };
        if parent_indices.is_empty() {
            continue;
        }

        let segs = ((br.segments as f32 * tree_lod).round() as usize).clamp(2, 64);
        let sides = ((br.sides as f32 * tree_lod).round() as usize).clamp(3, 32);
        let mut verts = Vec::with_capacity(if show_br { br.count as usize * segs * (sides + 1) } else { 0 });
        let mut idxs = Vec::with_capacity(if show_br { br.count as usize * segs * sides * 6 } else { 0 });
        let mut bl_verts = Vec::new();
        let mut bl_idxs = Vec::new();

        let pmin = (br.position_min.min(br.position_max) / 100.0).clamp(0.0, 1.0);
        let pmax = (br.position_max.max(br.position_min) / 100.0).clamp(0.0, 1.0);
        let mut new_br_spines = Vec::with_capacity(br.count as usize);

        for c in 0..br.count {
            let p_slot = parent_indices[(c as usize) % parent_indices.len()];
            let parent = match br.attachment {
                AttachmentTarget::Trunk => &trunk_spines[p_slot],
                AttachmentTarget::Branch => &branch_spines[p_slot],
                AttachmentTarget::Branchlet => &branchlet_spines[p_slot],
            };

            let frac = if br.count > 1 { c as f32 / (br.count - 1) as f32 } else { 0.5 };
            let t_attach = match br.position_mode {
                PositionMode::Step => pmin + (pmax - pmin) * frac,
                PositionMode::Random => rng.range(pmin, pmax),
                PositionMode::Whorl => {
                    let whorls = ((br.count as f32) / 4.0).ceil().max(1.0);
                    let w_idx = (c as f32 / 4.0).floor();
                    let wf = if whorls > 1.0 { w_idx / (whorls - 1.0) } else { 0.5 };
                    (pmin + (pmax - pmin) * wf + rng.signed() * 0.015).clamp(pmin, pmax)
                }
            };

            let anchor = parent.sample(t_attach);
            let yaw_deg = match br.position_mode {
                PositionMode::Whorl => (c % 4) as f32 * 90.0 + (c / 4) as f32 * 37.5 + rng.signed() * 14.0,
                _ => br.yaw + br.yaw_increment * c as f32 + rng.signed() * 12.0,
            };
            let yaw_rad = yaw_deg.to_radians();
            let pitch_scale = br.pitch_curve.sample(frac);
            let pitch_rad = (br.pitch * pitch_scale + br.pitch_increment * c as f32).clamp(5.0, 175.0).to_radians();

            let radial = (anchor.normal * yaw_rad.cos() + anchor.binormal * yaw_rad.sin()).normalize_or(Vec3::X);
            let mut dir = (anchor.tangent * pitch_rad.cos() + radial * pitch_rad.sin()).normalize_or(radial);
            if br.up_vector.abs() > 0.01 {
                let uw = (br.up_vector / 100.0) * br.up_vector_curve.sample(frac);
                dir = (dir + Vec3::Y * uw).normalize_or(dir);
            }

            let len_curve_val = br.length_curve.sample(frac).max(0.15);
            let len_mode_mult = match br.length_mode {
                DistributionMode::Decrease => len_curve_val,
                DistributionMode::Increase => 0.35 + 0.65 * frac,
                DistributionMode::Randomize => rng.range(0.55, 1.0) * len_curve_val,
                DistributionMode::Constant => 1.0,
            };
            let b_len = (br.length + br.length_increment * c as f32).max(1.0) * len_mode_mult * unit_m;
            let b_rad = if br.radius_inherit {
                (anchor.radius * (br.radius / 100.0) * 0.65).max(0.0025)
            } else {
                (br.radius * 0.0008 * (g.global_tree_scale / 100.0)).max(0.0025)
            };

            let origin = anchor.pos + radial * (anchor.radius * 0.6 + br.attachment_offset * unit_m * 0.1);
            let branch_id = ((bi as u32) << 16) | (c & 0xFFFF);
            if sculpt.pruned_branch_ids.contains(&branch_id) {
                continue;
            }
            let phase = rng.f32();
            let mut b_spine = build_branch_spine(
                bi,
                origin,
                dir,
                anchor.tangent,
                b_len,
                b_rad,
                segs,
                br,
                phase,
                age_crinkle_add,
                &sc.obstacles,
                &mut rng,
            );
            // Apply non-destructive manual 3D viewport bend override if present
            if let Some(ov) = sculpt.bend_overrides.iter().find(|b| b.branch_id == branch_id) {
                let delta = Vec3::from_array(ov.delta_xyz);
                for node in &mut b_spine.nodes {
                    let w = node.t * node.t;
                    node.pos += delta * w;
                }
            }
            if let (Some(first), Some(last)) = (b_spine.nodes.first(), b_spine.nodes.last()) {
                let mid = b_spine.nodes[b_spine.nodes.len() / 2].pos;
                branch_anchors.push(BranchAnchor {
                    branch_id,
                    generator_index: bi,
                    origin: first.pos.to_array(),
                    mid: mid.to_array(),
                    tip: last.pos.to_array(),
                });
            }

            if show_br {
                let collar_flare = if br.flare_weld { (0.20 + me.collar_weld * 0.48).clamp(0.0, 0.85) } else { me.collar_weld * 0.35 };
                let collar_rad = (br.flare_radius / 100.0).max(me.collar_weld * 0.65);
                let v_before = verts.len();
                emit_tube_mesh(
                    &b_spine.nodes,
                    sides,
                    br.sides_reduction as usize,
                    br.end_segment,
                    g.show_stumps,
                    br.scale_u / 100.0,
                    br.scale_v / 100.0,
                    br.scroll_u / 100.0,
                    br.scroll_v / 100.0,
                    collar_flare,
                    0.0,
                    collar_rad,
                    0.0,
                    1.0,
                    &Curve::flare_base(),
                    br.bellow / 100.0,
                    br.bellow_freq,
                    br.flatten / 100.0,
                    br.radius_noise / 100.0,
                    br.bark_color,
                    phase,
                    (br.wind_strength / 100.0).clamp(0.0, 1.0),
                    &mut rng,
                    &mut verts,
                    &mut idxs,
                );
                // Smooth parent normal blending at collar base ring (ring 0) for seamless bark lighting
                if me.collar_weld > 0.05 {
                    let ring_len = (sides + 1).min(verts.len().saturating_sub(v_before));
                    let weld_w = (me.collar_weld * 0.65).clamp(0.0, 0.75);
                    for vi in v_before..(v_before + ring_len) {
                        let vn = Vec3::from_array(verts[vi].normal);
                        let blended = vn.lerp(radial, weld_w).normalize_or(vn);
                        verts[vi].normal = blended.to_array();
                    }
                }
            }

            // Branchlets attached along this branch
            if br.branchlet_count > 0 {
                let bl_segs = ((br.branchlet_segments as f32 * tree_lod).round() as usize).clamp(2, 32);
                let bl_sides = ((br.branchlet_sides as f32 * tree_lod).round() as usize).clamp(3, 16);
                for k in 0..br.branchlet_count {
                    let kf = if br.branchlet_count > 1 { k as f32 / (br.branchlet_count - 1) as f32 } else { 0.5 };
                    let bt = 0.22 + kf * 0.72;
                    let b_anchor = b_spine.sample(bt);
                    let side_sign = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let bl_pitch = br.branchlet_pitch.to_radians();
                    let lat = (b_anchor.binormal * side_sign + b_anchor.normal * rng.signed() * 0.35).normalize_or(Vec3::X);
                    let bl_dir = (b_anchor.tangent * bl_pitch.cos() + lat * bl_pitch.sin()).normalize_or(b_anchor.tangent);
                    let bl_len = b_len * (br.branchlet_length_scale / 100.0) * (1.0 - 0.5 * kf);
                    let bl_rad = (b_anchor.radius * (br.branchlet_radius_scale / 100.0)).max(0.0018);
                    let bl_spine = build_branch_spine(
                        bi,
                        b_anchor.pos,
                        bl_dir,
                        b_anchor.normal,
                        bl_len.max(0.02),
                        bl_rad,
                        bl_segs,
                        br,
                        rng.f32(),
                        age_crinkle_add * 0.5,
                        &sc.obstacles,
                        &mut rng,
                    );
                    if show_bl {
                        emit_tube_mesh(
                            &bl_spine.nodes,
                            bl_sides,
                            0,
                            EndCapMode::Tapered,
                            false,
                            1.0,
                            1.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                            1.0,
                            &Curve::constant(0.0),
                            0.0,
                            1.0,
                            0.0,
                            0.0,
                            br.bark_color,
                            bl_spine.phase,
                            (br.wind_strength / 100.0 * 1.2).clamp(0.0, 1.0),
                            &mut rng,
                            &mut bl_verts,
                            &mut bl_idxs,
                        );
                    }
                    branchlet_spines.push(bl_spine);
                    stats.actual_branchlets += 1;
                }
            }

            new_br_spines.push(b_spine);
            stats.actual_branches += 1;
        }

        branch_spines.extend(new_br_spines);

        if show_br && !idxs.is_empty() {
            stats.branch_triangles += idxs.len() / 3;
            submeshes.push(SubMesh {
                name: br.name.clone(),
                kind: PartKind::Branch,
                generator_index: bi,
                vertices: verts,
                indices: idxs,
                base_color: br.bark_color,
                texture_diffuse: br.texture.diffuse.clone(),
                texture_normal: br.texture.normal.clone(),
                texture_roughness: br.texture.roughness.clone(),
                texture_translucency: br.texture.translucency.clone(),
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
        if show_bl && !bl_idxs.is_empty() {
            stats.branchlet_triangles += bl_idxs.len() / 3;
            submeshes.push(SubMesh {
                name: format!("{} (Branchlets)", br.name),
                kind: PartKind::Branchlet,
                generator_index: bi,
                vertices: bl_verts,
                indices: bl_idxs,
                base_color: br.bark_color,
                texture_diffuse: br.texture.diffuse.clone(),
                texture_normal: br.texture.normal.clone(),
                texture_roughness: br.texture.roughness.clone(),
                texture_translucency: br.texture.translucency.clone(),
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // ------------------------------------------------------------------
    // 2B. SPACE COLONIZATION CROWN & FREEHAND DRAWN BRANCH SPLINES
    // ------------------------------------------------------------------
    if sc.enabled && g.show_branches && project.show_only_generator.is_none() {
        let mut sc_rng = Rng::from_seed_pair(g.seed, 0x7700);
        let root_tip = trunk_spines
            .first()
            .and_then(|s| s.nodes.last())
            .map(|n| (n.pos, n.radius))
            .unwrap_or((Vec3::new(0.0, sc.envelope_offset_y * 0.6, 0.0), 0.06));
        let (sc_spines, sc_verts, sc_idxs) = build_space_colonization_network(
            sc,
            root_tip.0,
            root_tip.1.max(0.02),
            project.branches.first().map(|b| b.bark_color).unwrap_or([0.38, 0.30, 0.23]),
            &mut sc_rng,
        );
        if !sc_idxs.is_empty() {
            stats.branch_triangles += sc_idxs.len() / 3;
            stats.actual_branches += sc_spines.len();
            branch_spines.extend(sc_spines);
            let bark_tex = project.trunks.first().map(|t| t.texture.clone()).unwrap_or_default();
            submeshes.push(SubMesh {
                name: "Space Colonization Canopy".into(),
                kind: PartKind::Branch,
                generator_index: 0,
                vertices: sc_verts,
                indices: sc_idxs,
                base_color: project.trunks.first().map(|t| t.bark_color).unwrap_or([0.38, 0.30, 0.23]),
                texture_diffuse: bark_tex.diffuse,
                texture_normal: bark_tex.normal,
                texture_roughness: bark_tex.roughness,
                texture_translucency: bark_tex.translucency,
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    if !sculpt.drawn_splines.is_empty() && g.show_branches {
        let mut draw_rng = Rng::from_seed_pair(g.seed, 0x8800);
        let mut d_verts = Vec::new();
        let mut d_idxs = Vec::new();
        let bark_col = project.trunks.first().map(|t| t.bark_color).unwrap_or([0.40, 0.32, 0.24]);
        for ds in &sculpt.drawn_splines {
            if ds.points.len() < 2 {
                continue;
            }
            let mut nodes = Vec::with_capacity(ds.points.len());
            let mut prev_n = Vec3::X;
            for (i, pt) in ds.points.iter().enumerate() {
                let p = Vec3::from_array(*pt);
                let t = i as f32 / (ds.points.len() - 1) as f32;
                let tang = if i + 1 < ds.points.len() {
                    (Vec3::from_array(ds.points[i + 1]) - p).normalize_or(Vec3::Y)
                } else {
                    (p - Vec3::from_array(ds.points[i - 1])).normalize_or(Vec3::Y)
                };
                let (tt, nn, bb) = safe_frame(tang, prev_n);
                prev_n = nn;
                let r = (ds.base_radius + (ds.tip_radius - ds.base_radius) * t).max(0.004);
                nodes.push(SpineNode { pos: p, tangent: tt, normal: nn, binormal: bb, radius: r, t });
            }
            emit_tube_mesh(
                &nodes, 8, 0, EndCapMode::Tapered, false, 1.0, 1.0, 0.0, 0.0,
                0.25, 0.0, 0.35, 0.0, 1.0, &Curve::flare_base(), 0.0, 1.0, 0.0, 0.0,
                bark_col, draw_rng.f32(), 0.35, &mut draw_rng, &mut d_verts, &mut d_idxs,
            );
            branch_spines.push(Spine { layer: 0, nodes, phase: draw_rng.f32() });
        }
        if !d_idxs.is_empty() {
            let bark_tex = project.trunks.first().map(|t| t.texture.clone()).unwrap_or_default();
            submeshes.push(SubMesh {
                name: "Sculpted Branches".into(),
                kind: PartKind::Branch,
                generator_index: 0,
                vertices: d_verts,
                indices: d_idxs,
                base_color: bark_col,
                texture_diffuse: bark_tex.diffuse,
                texture_normal: bark_tex.normal,
                texture_roughness: bark_tex.roughness,
                texture_translucency: bark_tex.translucency,
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // Estimate canopy center, radius, and peak height for spherical leaf normals & analytical canopy AO
    let (canopy_center, canopy_radius, canopy_max_y) = {
        let mut sum = Vec3::ZERO;
        let mut n = 0usize;
        let mut max_y = 0.5f32;
        for s in branch_spines.iter().chain(trunk_spines.iter()) {
            if let Some(last) = s.nodes.last() {
                sum += last.pos;
                max_y = max_y.max(last.pos.y);
                n += 1;
            }
        }
        let center = if n > 0 { sum / n as f32 } else { Vec3::Y };
        let mut max_r = 0.4f32;
        for s in branch_spines.iter().chain(trunk_spines.iter()) {
            if let Some(last) = s.nodes.last() {
                max_r = max_r.max(last.pos.distance(center));
            }
        }
        (center, max_r, max_y)
    };

    // ------------------------------------------------------------------
    // 3. LEAVES / FRONDS / FLOWERS
    // ------------------------------------------------------------------
    for (li, leaf) in project.leaves.iter().enumerate() {
        if !leaf.visible || leaf.count == 0 || !g.show_leaves || !is_gen_allowed(TabKind::Leaf, li) {
            continue;
        }
        // Macro Season leaf retention & tint shift (season=0.35 is exact summer neutral)
        let season = me.season.clamp(0.0, 1.0);
        let winter_drop = if season > 0.65 { ((season - 0.65) / 0.35).clamp(0.0, 0.94) } else { 0.0 };
        let effective_leaf_lod = (leaf_lod * (1.0 - winter_drop)).max(if winter_drop > 0.88 { 0.0 } else { 0.05 });
        let target_count = if effective_leaf_lod <= 0.001 {
            0
        } else {
            ((leaf.count as f32 * effective_leaf_lod).round() as usize).max(1)
        };
        if target_count == 0 {
            continue;
        }
        let mut rng = Rng::from_seed_pair(g.seed ^ leaf.seed, 0x3000 + li as u32);

        let host_spines: Vec<&Spine> = match leaf.attachment {
            AttachmentTarget::Trunk => trunk_spines
                .iter()
                .filter(|s| s.layer == leaf.attachment_layer || leaf.attachment_layer >= project.trunks.len())
                .collect(),
            AttachmentTarget::Branch => {
                let v: Vec<&Spine> = branch_spines
                    .iter()
                    .filter(|s| s.layer == leaf.attachment_layer || leaf.attachment_layer >= project.branches.len())
                    .collect();
                if v.is_empty() { trunk_spines.iter().collect() } else { v }
            }
            AttachmentTarget::Branchlet => {
                let v: Vec<&Spine> = branchlet_spines
                    .iter()
                    .filter(|s| s.layer == leaf.attachment_layer)
                    .collect();
                if v.is_empty() { branch_spines.iter().collect() } else { v }
            }
        };
        if host_spines.is_empty() {
            continue;
        }

        let palette: Vec<[f32; 3]> = project
            .color_sets
            .iter()
            .find(|cs| cs.name.eq_ignore_ascii_case(&leaf.color_set_name))
            .map(|cs| {
                cs.colors
                    .iter()
                    .map(|c| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0])
                    .collect()
            })
            .unwrap_or_default();

        let pmin = (leaf.position_min.min(leaf.position_max) / 100.0).clamp(0.0, 1.0);
        let pmax = (leaf.position_max.max(leaf.position_min) / 100.0).clamp(0.0, 1.0);
        let seg_u = leaf.sides.clamp(1, 8) as usize;
        let seg_v = leaf.segments.clamp(1, 12) as usize;

        let mut verts = Vec::with_capacity(target_count * (seg_u + 1) * (seg_v + 1));
        let mut idxs = Vec::with_capacity(target_count * seg_u * seg_v * 6);
        let is_3d_flower = leaf.flower_style != FlowerStyle::Card;
        let mut occupied_cells: HashMap<(i32, i32, i32), Vec<Vec3>> = HashMap::new();
        let prune_dist = if leaf.prune_overlap > 0.0 {
            (leaf.prune_overlap / 100.0) * leaf.length * unit_m * 0.55
        } else {
            0.0
        };

        for k in 0..target_count {
            let host = host_spines[k % host_spines.len()];
            let frac = if target_count > 1 { k as f32 / (target_count - 1) as f32 } else { 0.5 };
            let t_pos = match leaf.position_mode {
                PositionMode::Step => pmin + (pmax - pmin) * ((k / host_spines.len()) as f32 / ((target_count / host_spines.len().max(1)).max(1) as f32)).clamp(0.0, 1.0),
                PositionMode::Random | PositionMode::Whorl => rng.range(pmin, pmax),
            };
            let anchor = host.sample(t_pos);
            let origin = anchor.pos + anchor.normal * (leaf.attachment_offset * unit_m * 0.1);

            if prune_dist > 1e-5 {
                let cell = (
                    (origin.x / prune_dist).floor() as i32,
                    (origin.y / prune_dist).floor() as i32,
                    (origin.z / prune_dist).floor() as i32,
                );
                let mut skip = false;
                if let Some(pts) = occupied_cells.get(&cell) {
                    let d2 = prune_dist * prune_dist;
                    if pts.iter().any(|p| p.distance_squared(origin) < d2) {
                        skip = true;
                    }
                }
                if skip {
                    continue;
                }
                occupied_cells.entry(cell).or_default().push(origin);
            }

            let noise_scale = 1.0 + rng.signed() * (leaf.noise / 100.0) * 0.4;
            let l_len = (leaf.length * 0.0085 * (g.global_tree_scale / 100.0)) * leaf.length_curve.sample(frac).max(0.2) * noise_scale;
            let l_wid = (leaf.width * 0.0085 * (g.global_tree_scale / 100.0)) * leaf.width_curve.sample(frac).max(0.2) * noise_scale;

            let yaw = (leaf.yaw + rng.signed() * leaf.yaw_variance).to_radians();
            let pitch = (leaf.pitch + rng.signed() * leaf.pitch_variance).to_radians();
            let roll = (leaf.roll + rng.signed() * leaf.roll_variance).to_radians();

            // Local leaf frame aligned to host branch + randomized yaw/pitch/roll + gravity/sun
            let mut fwd = (anchor.tangent * pitch.cos() + (anchor.normal * yaw.cos() + anchor.binormal * yaw.sin()) * pitch.sin()).normalize_or(Vec3::X);
            if leaf.gravity.abs() > 0.1 {
                fwd = (fwd - Vec3::Y * (leaf.gravity / 100.0) * 0.6).normalize_or(fwd);
            }
            if leaf.seek_sun.abs() > 0.1 {
                fwd = (fwd + Vec3::Y * (leaf.seek_sun / 100.0) * 0.5).normalize_or(fwd);
            }
            let (_, mut right, mut up) = safe_frame(fwd, Vec3::Y);
            let cr = roll.cos();
            let sr = roll.sin();
            let r2 = right * cr + up * sr;
            let u2 = -right * sr + up * cr;
            right = r2.normalize_or(Vec3::X);
            up = u2.normalize_or(Vec3::Y);

            let mut tint = if !palette.is_empty() {
                let c = palette[rng.usize_range(palette.len())];
                // Blend palette color with leaf tint
                [
                    0.5 * c[0] + 0.5 * leaf.color_tint[0],
                    0.5 * c[1] + 0.5 * leaf.color_tint[1],
                    0.5 * c[2] + 0.5 * leaf.color_tint[2],
                ]
            } else {
                let jitter = 1.0 + rng.signed() * 0.12;
                [
                    (leaf.color_tint[0] * jitter).clamp(0.0, 1.0),
                    (leaf.color_tint[1] * jitter).clamp(0.0, 1.0),
                    (leaf.color_tint[2] * jitter).clamp(0.0, 1.0),
                ]
            };
            // Seasonal chromatic shift (0.0 Spring -> 0.35 Summer neutral -> 0.72 Autumn -> 1.0 Winter)
            if (season - 0.35).abs() > 0.02 {
                if season < 0.35 {
                    let sp = ((0.35 - season) / 0.35).clamp(0.0, 1.0);
                    let spring_col = if rng.f32() < 0.22 { [0.98, 0.78, 0.86] } else { [0.56, 0.82, 0.34] };
                    for ch in 0..3 {
                        tint[ch] = tint[ch] + (spring_col[ch] - tint[ch]) * (sp * 0.55);
                    }
                } else if season < 0.85 {
                    let au = ((season - 0.35) / 0.42).clamp(0.0, 1.0);
                    let aut_palette = [[0.92, 0.62, 0.16], [0.86, 0.32, 0.12], [0.76, 0.18, 0.14], [0.95, 0.76, 0.22]];
                    let pick = aut_palette[rng.usize_range(aut_palette.len())];
                    for ch in 0..3 {
                        tint[ch] = tint[ch] + (pick[ch] - tint[ch]) * (au * 0.88);
                    }
                } else {
                    let wi = ((season - 0.85) / 0.15).clamp(0.0, 1.0);
                    for ch in 0..3 {
                        tint[ch] = tint[ch] + (0.78 - tint[ch]) * (wi * 0.65);
                    }
                }
            }

            let crown_n = (origin - canopy_center).normalize_or(Vec3::Y);
            let radial_frac = (origin.distance(canopy_center) / canopy_radius.max(0.35)).clamp(0.0, 1.0);
            let height_frac = (origin.y / canopy_max_y.max(0.45)).clamp(0.0, 1.0);
            let leaf_ao = ((0.44 + 0.56 * radial_frac) * (0.72 + 0.28 * height_frac)).clamp(0.38, 1.0);

            let smooth_n = match leaf.smoothing_orientation {
                SmoothingOrientation::Tree => crown_n,
                SmoothingOrientation::Branch => (origin - host.nodes[0].pos).normalize_or(Vec3::Y),
                SmoothingOrientation::Leaf => if me.leaf_normal_transfer > 0.01 { crown_n } else { up },
            };
            let smooth_w = (leaf.smoothing / 100.0).max(me.leaf_normal_transfer).clamp(0.0, 1.0);
            let frame_x = rng.usize_range(leaf.frames_x.max(1) as usize) as f32;
            let frame_y = rng.usize_range(leaf.frames_y.max(1) as usize) as f32;
            let is_lily_pad = leaf.texture.diffuse.as_deref().map(|d| d.contains("lily_pad")).unwrap_or(false);

            if is_3d_flower {
                let flower_size = 0.5 * (l_len + l_wid);
                let out_xz = Vec3::new(origin.x, 0.0, origin.z).normalize_or(Vec3::Z);
                // Botanically authentic 3D bloom axis orientation
                let bloom_axis = match leaf.flower_style {
                    FlowerStyle::Wisteria => Vec3::NEG_Y,
                    FlowerStyle::Bell => (out_xz * 0.42 + fwd * 0.22 - Vec3::Y * 0.85).normalize_or(Vec3::NEG_Y),
                    FlowerStyle::Lotus | FlowerStyle::Tulip | FlowerStyle::LavenderSpike => {
                        (Vec3::Y * 0.90 + out_xz * 0.24 + anchor.tangent * 0.20).normalize_or(Vec3::Y)
                    }
                    FlowerStyle::Sunflower => {
                        // Heliotropic horizontal-diagonal facing toward morning sun so seed disk & rays read clearly!
                        let sun_face = Vec3::new(0.58, 0.26, 0.77).normalize();
                        (sun_face * 0.76 + out_xz * 0.30 + Vec3::new(rng.signed() * 0.14, rng.signed() * 0.08, rng.signed() * 0.14)).normalize_or(sun_face)
                    }
                    FlowerStyle::Orchid => {
                        (out_xz * 0.82 + Vec3::Y * 0.22 + fwd * 0.18).normalize_or(Vec3::Z)
                    }
                    FlowerStyle::Poppy | FlowerStyle::Peony => {
                        (Vec3::Y * 0.82 + out_xz * 0.34 + anchor.tangent * 0.25).normalize_or(Vec3::Y)
                    }
                    _ => (anchor.tangent * 0.45 + out_xz * 0.38 + Vec3::Y * 0.55).normalize_or(Vec3::Y),
                };
                // Nudge blooms cleanly out to shoot tip so petals emerge above surrounding foliage
                let tip_nudge = match leaf.flower_style {
                    FlowerStyle::Rose | FlowerStyle::Peony | FlowerStyle::Hydrangea | FlowerStyle::Poppy => {
                        anchor.tangent * (flower_size * 0.14)
                    }
                    _ => Vec3::ZERO,
                };
                let (b_up, b_right, b_fwd) = safe_frame(bloom_axis, right);
                emit_flower_3d(
                    origin + tip_nudge,
                    b_up,
                    b_right,
                    b_fwd,
                    flower_size,
                    leaf.flower_style,
                    leaf.flower_petals,
                    tint,
                    leaf.flower_core_color,
                    smooth_n,
                    smooth_w * 0.22,
                    leaf_ao,
                    host.phase,
                    leaf.wind_strength / 100.0,
                    leaf.flutter_strength / 100.0,
                    &mut rng,
                    &mut verts,
                    &mut idxs,
                );
            } else if is_lily_pad {
                // Decouple floating water-lily pads horizontally from stalk bases so NO stalk impales a pad center!
                let off_ang = rng.f32() * TAU;
                let off_dist = rng.range(0.24, 0.56);
                let pad_ang = rng.f32() * TAU;
                let pad_fwd = Vec3::new(pad_ang.cos(), 0.0, pad_ang.sin());
                let pad_up = Vec3::new(rng.signed() * 0.03, 1.0, rng.signed() * 0.03).normalize();
                let pad_right = pad_up.cross(pad_fwd).normalize_or(Vec3::X);
                let pad_center = Vec3::new(
                    origin.x + off_ang.cos() * off_dist,
                    0.012 + rng.f32() * 0.016,
                    origin.z + off_ang.sin() * off_dist,
                );
                let pad_origin = pad_center - pad_fwd * (l_len * 0.5);
                emit_leaf_card(
                    pad_origin,
                    pad_fwd,
                    pad_right,
                    pad_up,
                    l_len,
                    l_wid,
                    seg_u.max(2),
                    seg_v.max(2),
                    leaf,
                    tint,
                    Vec3::Y,
                    0.85,
                    0.92,
                    host.phase,
                    frame_x,
                    frame_y,
                    &mut verts,
                    &mut idxs,
                );
            } else {
                let passes = if leaf.back_faces == BackFaceMode::CrossQuad { 2 } else { 1 };
                for pass in 0..passes {
                    let (pright, pup) = if pass == 0 {
                        (right, up)
                    } else {
                        (up, -right)
                    };
                    emit_leaf_card(
                        origin,
                        fwd,
                        pright,
                        pup,
                        l_len,
                        l_wid,
                        seg_u,
                        seg_v,
                        leaf,
                        tint,
                        smooth_n,
                        smooth_w,
                        leaf_ao,
                        host.phase,
                        frame_x,
                        frame_y,
                        &mut verts,
                        &mut idxs,
                    );
                }
            }
            stats.actual_leaves += 1;
        }

        if !idxs.is_empty() {
            stats.leaf_triangles += idxs.len() / 3;
            let use_petal_pbr = is_3d_flower && leaf.flower_style != FlowerStyle::LavenderSpike;
            let petal_tex = if use_petal_pbr {
                Some(crate::presets::proc_tex_set("proc://flower/petal_soft"))
            } else {
                None
            };
            submeshes.push(SubMesh {
                name: leaf.name.clone(),
                kind: PartKind::Leaf,
                generator_index: li,
                vertices: verts,
                indices: idxs,
                base_color: if is_3d_flower { [1.0, 1.0, 1.0] } else { leaf.color_tint },
                texture_diffuse: if is_3d_flower {
                    petal_tex.as_ref().and_then(|t| t.diffuse.clone())
                } else {
                    leaf.texture.diffuse.clone()
                },
                texture_normal: if is_3d_flower {
                    petal_tex.as_ref().and_then(|t| t.normal.clone())
                } else {
                    leaf.texture.normal.clone()
                },
                texture_roughness: if is_3d_flower {
                    petal_tex.as_ref().and_then(|t| t.roughness.clone())
                } else {
                    leaf.texture.roughness.clone()
                },
                texture_translucency: if is_3d_flower {
                    petal_tex.as_ref().and_then(|t| t.translucency.clone())
                } else {
                    leaf.texture.translucency.clone()
                },
                alpha_test: if is_3d_flower { use_petal_pbr } else { leaf.alpha_test },
                double_sided: if is_3d_flower { true } else { leaf.back_faces != BackFaceMode::SingleSided },
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // ------------------------------------------------------------------
    // 3B. VINES / IVY / LIANAS / HANGING MOSS / WISTERIA / ARCHING BRAMBLES
    // ------------------------------------------------------------------
    let mut vine_spines: Vec<Spine> = Vec::new();
    for (vi, vine) in project.vines.iter().enumerate() {
        if !vine.visible || vine.count == 0 || !g.show_vines || !is_gen_allowed(TabKind::Vine, vi) {
            continue;
        }
        let mut rng = Rng::from_seed_pair(g.seed ^ vine.seed, 0x5500 + vi as u32);
        let v_segs = ((vine.segments as f32 * tree_lod).round() as usize).clamp(4, 96);
        let v_sides = ((vine.sides as f32 * tree_lod).round() as usize).clamp(3, 16);
        let base_rad = (vine.radius_mm * 0.001).clamp(0.0015, 0.12);
        let hug_off = (vine.hug_offset_mm * 0.001).clamp(0.0, 0.25);
        let s_min = (vine.start_pct.min(vine.end_pct) / 100.0).clamp(0.0, 1.0);
        let s_max = (vine.end_pct.max(vine.start_pct) / 100.0).clamp(s_min + 0.01, 1.0);
        let wind_w = (vine.wind_strength / 100.0).clamp(0.0, 1.0);

        let season = me.season.clamp(0.0, 1.0);
        let winter_drop = if season > 0.68 { ((season - 0.68) / 0.32).clamp(0.0, 0.85) } else { 0.0 };
        let leaf_keep = (leaf_lod * (1.0 - winter_drop)).clamp(0.0, 1.0);

        let mut stem_verts: Vec<Vertex> = Vec::new();
        let mut stem_idxs: Vec<u32> = Vec::new();
        let mut vleaf_verts: Vec<Vertex> = Vec::new();
        let mut vleaf_idxs: Vec<u32> = Vec::new();
        let mut vflw_verts: Vec<Vertex> = Vec::new();
        let mut vflw_idxs: Vec<u32> = Vec::new();

        // Standalone HangingCurtain: emit a physical horizontal weathered timber pergola cross-beam
        // + thick horizontal entangled runner so hanging ivy curtains NEVER float in mid-air!
        let standalone_curtain = vine.mode == VineMode::HangingCurtain
            && branch_spines.is_empty()
            && trunk_spines.first().and_then(|s| s.nodes.last()).map(|n| n.pos.y).unwrap_or(0.0) <= 0.6;
        let pergola_y = (vine.length_m + 0.32).clamp(1.2, 4.2);
        let pergola_half_w = 0.98f32;
        if standalone_curtain {
            let beam_tex = crate::presets::proc_tex_set("proc://bark/wood_pergola");
            let mut bverts = Vec::new();
            let mut bidxs = Vec::new();
            let beam_nodes = vec![
                SpineNode { pos: Vec3::new(-pergola_half_w - 0.14, pergola_y + 0.04, 0.0), tangent: Vec3::X, normal: Vec3::Y, binormal: Vec3::Z, radius: 0.068, t: 0.0 },
                SpineNode { pos: Vec3::new(0.0, pergola_y + 0.045, 0.0), tangent: Vec3::X, normal: Vec3::Y, binormal: Vec3::Z, radius: 0.068, t: 0.5 },
                SpineNode { pos: Vec3::new(pergola_half_w + 0.14, pergola_y + 0.04, 0.0), tangent: Vec3::X, normal: Vec3::Y, binormal: Vec3::Z, radius: 0.068, t: 1.0 },
            ];
            emit_tube_mesh(
                &beam_nodes, 8, 0, EndCapMode::Caped, true, 1.0, 2.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0, 1.0, &Curve::constant(0.0), 0.0, 1.0, 0.04, 0.01,
                [0.44, 0.34, 0.24], 0.0, 0.0, &mut rng, &mut bverts, &mut bidxs,
            );
            // Twin side pergola support posts matching the crossbeam timber + organic climbing post vines!
            for (pi, sx) in [-pergola_half_w - 0.06, pergola_half_w + 0.06].iter().copied().enumerate() {
                let post_nodes = vec![
                    SpineNode { pos: Vec3::new(sx, 0.0, 0.0), tangent: Vec3::Y, normal: Vec3::X, binormal: Vec3::Z, radius: 0.062, t: 0.0 },
                    SpineNode { pos: Vec3::new(sx, pergola_y + 0.08, 0.0), tangent: Vec3::Y, normal: Vec3::X, binormal: Vec3::Z, radius: 0.060, t: 1.0 },
                ];
                emit_tube_mesh(
                    &post_nodes, 8, 0, EndCapMode::Caped, true, 1.0, 2.0, 0.0, 0.0,
                    0.0, 0.0, 0.0, 0.0, 1.0, &Curve::constant(0.0), 0.0, 1.0, 0.04, 0.01,
                    [0.44, 0.34, 0.24], 0.0, 0.0, &mut rng, &mut bverts, &mut bidxs,
                );
                // 2 organic helical climbing ivy vines winding UP each pergola post so posts look naturally overgrown!
                for cl in 0..2usize {
                    let mut pvine_nodes = Vec::with_capacity(15);
                    for s in 0..=14 {
                        let u = s as f32 / 14.0;
                        let ang = (pi as f32 * 1.4 + cl as f32 * PI) + u * TAU * 2.4;
                        let rad_o = 0.068 + base_rad;
                        let p = Vec3::new(sx + ang.cos() * rad_o, u * (pergola_y + 0.04), ang.sin() * rad_o);
                        pvine_nodes.push(SpineNode {
                            pos: p,
                            tangent: Vec3::Y,
                            normal: Vec3::new(ang.cos(), 0.0, ang.sin()),
                            binormal: Vec3::new(-ang.sin(), 0.0, ang.cos()),
                            radius: (base_rad * (1.25 - 0.45 * u)).max(0.005),
                            t: u,
                        });
                    }
                    emit_tube_mesh(
                        &pvine_nodes, 5, 0, EndCapMode::Tapered, false, 1.0, 1.5, 0.0, 0.0,
                        0.0, 0.0, 0.0, 0.0, 1.0, &Curve::constant(0.0), 0.0, 1.0, 0.0, 0.05,
                        vine.stem_color, 0.15 * cl as f32, 0.08, &mut rng, &mut stem_verts, &mut stem_idxs,
                    );
                    for lk in 0..10usize {
                        let u = 0.10 + (lk as f32 / 9.0) * 0.85;
                        let ang = (pi as f32 * 1.4 + cl as f32 * PI) + u * TAU * 2.4;
                        let out_n = Vec3::new(ang.cos(), 0.0, ang.sin());
                        let p = Vec3::new(sx + out_n.x * 0.078, u * pergola_y, out_n.z * 0.078);
                        let fwd = (out_n * 0.78 + Vec3::Y * 0.18 + Vec3::new(-out_n.z, 0.0, out_n.x) * (if lk % 2 == 0 { 0.45 } else { -0.45 })).normalize();
                        let (_, lr, lu) = safe_frame(fwd, out_n);
                        emit_simple_leaf_card(
                            p, fwd, lr, lu, vine.leaf_size_m * 0.92, vine.leaf_size_m * 0.86,
                            18.0_f32.to_radians(), 14.0_f32.to_radians(), vine.leaf_color,
                            (out_n * 0.6 + Vec3::Y * 0.4).normalize(), 0.62, 0.80, 0.2, 0.08, 0.12,
                            &mut vleaf_verts, &mut vleaf_idxs,
                        );
                    }
                }
            }
            stats.branch_triangles += bidxs.len() / 3;
            submeshes.push(SubMesh {
                name: format!("{} (Pergola Frame)", vine.name),
                kind: PartKind::Branch,
                generator_index: vi,
                vertices: bverts,
                indices: bidxs,
                base_color: [0.46, 0.36, 0.26],
                texture_diffuse: beam_tex.diffuse,
                texture_normal: beam_tex.normal,
                texture_roughness: beam_tex.roughness,
                texture_translucency: None,
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
            // Thick twisted horizontal runner climbing along the top beam
            let mut top_pts = Vec::with_capacity(17);
            for i in 0..=16 {
                let u = i as f32 / 16.0;
                let bx = -pergola_half_w + u * pergola_half_w * 2.0;
                let a = u * TAU * 3.0;
                top_pts.push(SpineNode {
                    pos: Vec3::new(bx, pergola_y + 0.04 + a.sin() * 0.075, a.cos() * 0.075),
                    tangent: Vec3::X,
                    normal: Vec3::Y,
                    binormal: Vec3::Z,
                    radius: (base_rad * 1.45).clamp(0.010, 0.032),
                    t: u,
                });
            }
            emit_tube_mesh(
                &top_pts, 5, 0, EndCapMode::Tapered, false, 1.0, 1.5, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0, 1.0, &Curve::constant(0.0), 0.0, 1.0, 0.0, 0.06,
                vine.stem_color, 0.1, 0.05, &mut rng, &mut stem_verts, &mut stem_idxs,
            );
        }

        let is_wisteria_card_drape = vine.mode == VineMode::HangingCurtain
            && vine.flower_style == FlowerStyle::Card
            && vine.flower_texture.diffuse.as_deref().map(|s| s.contains("wisteria_raceme")).unwrap_or(false);

        for c in 0..vine.count as usize {
            let phase = rng.f32();
            let mut pts: Vec<Vec3> = Vec::with_capacity(v_segs + 1);
            let mut out_dirs: Vec<Vec3> = Vec::with_capacity(v_segs + 1);

            match vine.mode {
                VineMode::HelicalClimb => {
                    let host_opt: Option<&Spine> = if !trunk_spines.is_empty() {
                        if !branch_spines.is_empty() && c >= trunk_spines.len() * 2 && (c % 3 == 2) {
                            Some(&branch_spines[c % branch_spines.len()])
                        } else {
                            Some(&trunk_spines[c % trunk_spines.len()])
                        }
                    } else if !branch_spines.is_empty() {
                        Some(&branch_spines[c % branch_spines.len()])
                    } else {
                        None
                    };
                    let theta0 = (c as f32 / vine.count.max(1) as f32) * TAU + rng.signed() * 0.45;
                    let spin_sign = if c % 2 == 0 { 1.0 } else { -1.0 };
                    let turns = vine.helix_turns * rng.range(0.78, 1.18);
                    let end_t = (s_min + (s_max - s_min) * rng.range(0.75, 1.0)).clamp(s_min + 0.05, 1.0);
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let wobble = (u * 11.0 + phase * TAU).sin() * (vine.crinkliness / 100.0) * 0.55;
                        let ang = theta0 + spin_sign * u * turns * TAU + wobble;
                        if let Some(host) = host_opt {
                            let th = s_min + (end_t - s_min) * u;
                            let an = host.sample(th);
                            let radial = (an.normal * ang.cos() + an.binormal * ang.sin()).normalize_or(Vec3::X);
                            let r_dist = an.radius + hug_off + base_rad * (0.95 - 0.50 * u)
                                + (u * 17.0 + phase * 12.0).cos() * (vine.crinkliness / 100.0) * 0.015;
                            let mut p = an.pos + radial * r_dist;
                            if !sc.obstacles.is_empty() {
                                p += obstacle_repel(p, &sc.obstacles) * 0.15;
                            }
                            pts.push(p);
                            out_dirs.push(radial);
                        } else {
                            let h = vine.length_m.max(0.5);
                            let rr = (0.16 + 0.06 * (1.0 - u)) + hug_off;
                            let radial = Vec3::new(ang.cos(), 0.0, ang.sin());
                            pts.push(Vec3::new(radial.x * rr, u * h, radial.z * rr));
                            out_dirs.push(radial);
                        }
                    }
                }
                VineMode::HangingCurtain => {
                    // Strictly filter to ELEVATED canopy branches so hanging wisteria/moss/aerial roots
                    // NEVER attach to ground surface roots!
                    let canopy_branches: Vec<&Spine> = branch_spines
                        .iter()
                        .filter(|b| {
                            let y0 = b.nodes.first().map(|n| n.pos.y).unwrap_or(0.0);
                            let y1 = b.nodes.last().map(|n| n.pos.y).unwrap_or(0.0);
                            y0 > canopy_max_y * 0.28 && y1 > canopy_max_y * 0.36
                        })
                        .collect();
                    let origin = if !canopy_branches.is_empty() {
                        let host = canopy_branches[c % canopy_branches.len()];
                        let t = rng.range(s_min, s_max);
                        let an = host.sample(t);
                        an.pos - Vec3::Y * (an.radius + hug_off * 0.5)
                    } else if !standalone_curtain && !trunk_spines.is_empty() {
                        let host = &trunk_spines[c % trunk_spines.len()];
                        let t = rng.range(s_min.max(0.45), s_max);
                        let an = host.sample(t);
                        let ang = (c as f32 / vine.count.max(1) as f32) * TAU + rng.signed() * 0.35;
                        an.pos + Vec3::new(ang.cos(), 0.0, ang.sin()) * (an.radius + 0.22 + rng.f32() * 0.45)
                    } else {
                        // Anchored along full width & front/back depth of the horizontal pergola timber beam!
                        let frac = if vine.count > 1 { c as f32 / (vine.count - 1) as f32 } else { 0.5 };
                        let x = (-pergola_half_w * 0.94 + frac * pergola_half_w * 1.88 + rng.signed() * 0.06)
                            .clamp(-pergola_half_w, pergola_half_w);
                        let z = rng.signed() * 0.11;
                        Vec3::new(x, pergola_y + rng.signed() * 0.03, z)
                    };
                    let max_drop = (origin.y - 0.06).max(0.25);
                    // Strongly staggered lengths so curtains look lush & natural, not trimmed bars
                    let strand_len = (vine.length_m * rng.range(0.42, 1.16)).min(max_drop);
                    let sway_ang = rng.f32() * TAU;
                    let sway_dir = Vec3::new(sway_ang.cos(), 0.0, sway_ang.sin());
                    let sway_perp = Vec3::new(-sway_ang.sin(), 0.0, sway_ang.cos());
                    let crk = (vine.crinkliness / 100.0) * 0.68;
                    let sag_drift = vine.sag * 0.34;
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let wave1 = (u * PI * 2.6 + phase * TAU).sin() * crk * (0.20 + u * 0.85);
                        let wave2 = (u * PI * 4.3 + phase * 11.0).cos() * crk * 0.58 * u;
                        let drift = sway_dir * (sag_drift * u * u + wave1) + sway_perp * wave2;
                        let mut p = origin + drift - Vec3::Y * (u * strand_len);
                        if !sc.obstacles.is_empty() {
                            p += obstacle_repel(p, &sc.obstacles) * 0.15;
                        }
                        let out_h = if standalone_curtain {
                            Vec3::new(sway_dir.x * 0.35, 0.0, if c % 2 == 0 { 0.92 } else { -0.92 }).normalize_or(Vec3::Z)
                        } else {
                            Vec3::new(p.x, 0.0, p.z).normalize_or(sway_dir)
                        };
                        pts.push(p);
                        out_dirs.push(out_h);
                    }
                }
                VineMode::CatenaryBridge => {
                    let (a_pos, b_pos) = if branch_spines.len() >= 2 {
                        let i_a = c % branch_spines.len();
                        let an_a = branch_spines[i_a].sample(rng.range(s_min, s_max));
                        // Choose a far-apart opposing branch across the canopy so sweeping liana arcs drop visibly!
                        let mut best_b = (i_a + 1) % branch_spines.len();
                        let mut best_d2 = -1.0f32;
                        for cand in 0..branch_spines.len() {
                            if cand == i_a {
                                continue;
                            }
                            let p_c = branch_spines[cand].sample(0.55).pos;
                            let dx = p_c.x - an_a.pos.x;
                            let dz = p_c.z - an_a.pos.z;
                            let d2 = dx * dx + dz * dz + rng.f32() * 1.5;
                            if d2 > best_d2 {
                                best_d2 = d2;
                                best_b = cand;
                            }
                        }
                        let an_b = branch_spines[best_b].sample(rng.range(s_min, s_max));
                        (an_a.pos, an_b.pos)
                    } else if !trunk_spines.is_empty() && !branch_spines.is_empty() {
                        let an_a = trunk_spines[0].sample(rng.range(s_min, s_max));
                        let an_b = branch_spines[c % branch_spines.len()].sample(rng.range(0.35, 0.95));
                        (an_a.pos, an_b.pos)
                    } else {
                        let ang = (c as f32 / vine.count.max(1) as f32) * TAU;
                        let span = vine.length_m.max(1.2) * 0.5;
                        let h = 1.6 + rng.f32() * 0.9;
                        (
                            Vec3::new(ang.cos() * span, h, ang.sin() * span),
                            Vec3::new((ang + 2.1).cos() * span, h * rng.range(0.75, 1.15), (ang + 2.1).sin() * span),
                        )
                    };
                    let chord = a_pos.distance(b_pos).max(0.2);
                    let sag_depth = chord * vine.sag.clamp(0.12, 1.45) * rng.range(0.80, 1.25);
                    let crk = (vine.crinkliness / 100.0) * 0.12 * chord.min(3.0);
                    let side = (b_pos - a_pos).cross(Vec3::Y).normalize_or(Vec3::X);
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let cat = 4.0 * u * (1.0 - u);
                        let sway = (u * PI * 3.0 + phase * TAU).sin() * crk * cat;
                        let mut p = a_pos.lerp(b_pos, u) - Vec3::Y * (sag_depth * cat) + side * sway;
                        if !sc.obstacles.is_empty() {
                            p += obstacle_repel(p, &sc.obstacles) * 0.2;
                        }
                        p.y = p.y.max(0.18);
                        pts.push(p);
                        out_dirs.push((side * if c % 2 == 0 { 1.0 } else { -1.0 } + Vec3::Y * 0.35).normalize_or(Vec3::Y));
                    }
                }
                VineMode::GroundCreeper => {
                    let base_anchor = trunk_spines
                        .first()
                        .and_then(|s| s.nodes.first())
                        .map(|n| n.pos)
                        .unwrap_or(Vec3::ZERO);
                    let mut heading = (c as f32 / vine.count.max(1) as f32) * TAU + rng.signed() * 0.65;
                    let strand_len = vine.length_m.max(0.5) * rng.range(0.58, 1.18);
                    let step = strand_len / v_segs as f32;
                    let arch_h = vine.arch_height_m * rng.range(0.48, 1.16);
                    // Scatter bramble cane origins over a natural basal thicket mound so canes NEVER pinch to one dot!
                    let orig_r = if arch_h > 0.04 { rng.range(0.06, 0.36) } else { 0.06 + hug_off };
                    let orig_a = rng.f32() * TAU;
                    let mut cur = Vec3::new(
                        base_anchor.x + orig_a.cos() * orig_r,
                        0.02 + base_rad,
                        base_anchor.z + orig_a.sin() * orig_r,
                    );
                    let crk = (vine.crinkliness / 100.0) * 0.95;
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let mut p = cur;
                        // True 3D arching bramble canes whose outer 28% trail horizontally along soil (ZERO spider legs!)
                        if arch_h > 0.04 {
                            let arc_u = (u / 0.78).min(1.0);
                            let arc = (arc_u * PI).sin().max(0.0).powf(0.85) * arch_h;
                            let trail = if u > 0.72 { 0.09 + (u * 12.0 + phase * 6.0).sin().abs() * 0.03 } else { 0.06 };
                            let ripple = (u * PI * 2.5 + phase * TAU).sin() * arch_h * 0.10 * (1.0 - u);
                            p.y = (trail + arc + ripple).max(0.06);
                        } else {
                            // Low ground-hugging meandering stolon/pumpkin runner
                            p.y = (0.014 + base_rad + (u * PI * 3.5 + phase * TAU).sin().abs() * 0.018).max(0.012);
                        }
                        let mut climb_n = Vec3::Y;
                        for ob in &sc.obstacles {
                            let oc = Vec3::from_array(ob.center);
                            let oh = Vec3::from_array(ob.half_extents).max(Vec3::splat(0.05));
                            let dx = (p.x - oc.x).abs() - (oh.x + 0.06);
                            let dz = (p.z - oc.z).abs() - (oh.z + 0.06);
                            if dx < 0.0 && dz < 0.0 {
                                let top_y = oc.y + oh.y + base_rad + 0.02;
                                p.y = p.y.max(top_y);
                                climb_n = Vec3::Y;
                            } else if dx < 0.18 && dz < 0.18 {
                                let blend = (1.0 - dx.max(dz) / 0.18).clamp(0.0, 1.0);
                                p.y = p.y.max(0.03 + blend * (oc.y + oh.y));
                            }
                        }
                        pts.push(p);
                        out_dirs.push(climb_n);
                        // Organic meandering S-curves (never straight geometric X-spokes!)
                        heading += rng.signed() * crk * 0.55 + (u * 4.5 + phase * TAU).sin() * crk * 0.42;
                        cur.x += heading.cos() * step;
                        cur.z += heading.sin() * step;
                    }
                }
            }

            if pts.len() < 2 {
                continue;
            }
            let mut snodes: Vec<SpineNode> = Vec::with_capacity(pts.len());
            let mut prev_n = Vec3::X;
            for i in 0..pts.len() {
                let t = i as f32 / (pts.len() - 1) as f32;
                let tang = if i + 1 < pts.len() {
                    (pts[i + 1] - pts[i]).normalize_or(Vec3::Y)
                } else {
                    (pts[i] - pts[i - 1]).normalize_or(Vec3::Y)
                };
                let (tt, nn, bb) = safe_frame(tang, prev_n);
                prev_n = nn;
                let taper = match vine.mode {
                    VineMode::CatenaryBridge => 0.78 + 0.22 * (1.0 - (t * 2.0 - 1.0).abs()),
                    _ => 1.0 - 0.70 * t,
                };
                let r = (base_rad * taper).max(0.0012);
                snodes.push(SpineNode {
                    pos: pts[i],
                    tangent: tt,
                    normal: nn,
                    binormal: bb,
                    radius: r,
                    t,
                });
            }

            emit_tube_mesh(
                &snodes,
                v_sides,
                0,
                EndCapMode::Tapered,
                false,
                1.0,
                1.5,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                &Curve::constant(0.0),
                0.0,
                1.0,
                0.0,
                0.08,
                vine.stem_color,
                phase,
                wind_w * 0.65,
                &mut rng,
                &mut stem_verts,
                &mut stem_idxs,
            );

            let v_spine = Spine { layer: vi, nodes: snodes, phase };

            // Vine Foliage Cards (natural organic phyllotaxis + tapering tip leaves + smooth AO)
            let n_leaves = (vine.leaves_per_vine as f32 * leaf_keep).round() as usize;
            for lk in 0..n_leaves {
                let frac = (lk as f32 + 0.5) / n_leaves.max(1) as f32;
                let u = (0.04 + frac * 0.92 + rng.signed() * 0.045).clamp(0.02, 0.98);
                let an = v_spine.sample(u);
                let idx_hint = ((u * (out_dirs.len() - 1) as f32).round() as usize).min(out_dirs.len() - 1);
                let out_n = out_dirs[idx_hint];
                let side_sign = if lk % 2 == 0 { 1.0 } else { -1.0 };
                let lat = an.tangent.cross(out_n).normalize_or(an.normal);

                let fwd = match vine.mode {
                    VineMode::HangingCurtain => {
                        (out_n * (0.48 + rng.f32() * 0.35) + lat * (side_sign * rng.range(0.35, 0.72)) - Vec3::Y * rng.range(0.28, 0.58)).normalize_or(Vec3::NEG_Y)
                    }
                    VineMode::GroundCreeper => {
                        if vine.arch_height_m > 0.05 {
                            (lat * (side_sign * 0.68) + an.tangent * 0.25 + Vec3::Y * 0.52).normalize_or(Vec3::Y)
                        } else {
                            // Flat outward-facing ground-hugging runner leaves
                            (lat * (side_sign * 0.85) + an.tangent * rng.range(-0.25, 0.45) + Vec3::Y * 0.16).normalize_or(Vec3::X)
                        }
                    }
                    _ => {
                        (out_n * 0.76 + lat * (side_sign * 0.52) + an.tangent * 0.18 + Vec3::Y * 0.16).normalize_or(out_n)
                    }
                };
                // Align card surface normal (`l_up`) with outward/upward `out_n` so creeper & pumpkin leaves face SKYWARD!
                let (_, l_up, l_right) = safe_frame(fwd, out_n);
                // Taper leaves gracefully down toward growing vine tips
                let tip_taper = if vine.mode == VineMode::HangingCurtain { 1.0 - 0.56 * u } else { 0.88 - 0.32 * u };
                let sz_scale = tip_taper.max(0.38) * rng.range(0.80, 1.22);
                let ll = vine.leaf_size_m * sz_scale;
                let lw = vine.leaf_size_m * 0.90 * sz_scale;
                let jitter = 1.0 + rng.signed() * 0.14;
                let mut lcol = [
                    (vine.leaf_color[0] * jitter).clamp(0.0, 1.0),
                    (vine.leaf_color[1] * jitter).clamp(0.0, 1.0),
                    (vine.leaf_color[2] * jitter).clamp(0.0, 1.0),
                ];
                if season > 0.42 && season < 0.88 {
                    let au = ((season - 0.42) / 0.38).clamp(0.0, 1.0) * 0.65;
                    let warm = [0.82, 0.34, 0.14];
                    for ch in 0..3 {
                        lcol[ch] += (warm[ch] - lcol[ch]) * au;
                    }
                }
                let smooth_n = (out_n * 0.55 + Vec3::Y * 0.45).normalize_or(Vec3::Y);
                let v_ao = (0.58 + 0.42 * (1.0 - (u - 0.5).abs())).clamp(0.50, 1.0);
                // Raise huge Cucurbita pumpkin umbrella leaves onto upright ~20cm petioles!
                let is_pumpkin_leaf = vine.leaf_texture.diffuse.as_deref().map(|s| s.contains("pumpkin_lobed")).unwrap_or(false);
                let leaf_pos = if is_pumpkin_leaf {
                    an.pos + Vec3::Y * rng.range(0.14, 0.28) + lat * (side_sign * 0.12)
                } else {
                    an.pos + out_n * (an.radius * 0.85)
                };
                emit_simple_leaf_card(
                    leaf_pos,
                    fwd,
                    l_right,
                    l_up,
                    ll,
                    lw,
                    22.0_f32.to_radians(),
                    16.0_f32.to_radians(),
                    lcol,
                    smooth_n,
                    0.65,
                    v_ao,
                    phase,
                    wind_w,
                    (wind_w * 1.15).clamp(0.0, 1.0),
                    &mut vleaf_verts,
                    &mut vleaf_idxs,
                );
                stats.actual_leaves += 1;
            }

            // Vine Flowers: 1 lush 3-fin curved Wisteria chandelier per hanging strand, OR 3D / card blooms!
            if is_wisteria_card_drape && vine.flowers_per_vine > 0 {
                // Single lush 3-fin 120-degree crossed chandelier raceme draping down the full strand (~36 tris total!)
                let top_an = v_spine.sample(0.04);
                let bot_an = v_spine.sample(0.98);
                let drop_v = bot_an.pos - top_an.pos;
                let drop_len = drop_v.length().max(0.35);
                let drop_dir = drop_v / drop_len;
                let w_width = (vine.flower_size_m * rng.range(0.85, 1.25)).clamp(0.14, 0.58);
                let jitter = 1.0 + rng.signed() * 0.08;
                let fcol = [
                    (vine.flower_color[0] * jitter).clamp(0.0, 1.0),
                    (vine.flower_color[1] * jitter).clamp(0.0, 1.0),
                    (vine.flower_color[2] * jitter).clamp(0.0, 1.0),
                ];
                let base_ang = rng.f32() * TAU;
                for fin in 0..3 {
                    let fa = base_ang + fin as f32 * (PI / 3.0);
                    let f_right = Vec3::new(fa.cos(), 0.0, fa.sin());
                    let f_up = drop_dir.cross(f_right).normalize_or(Vec3::X);
                    emit_simple_leaf_card(
                        top_an.pos,
                        drop_dir,
                        f_right,
                        f_up,
                        drop_len,
                        w_width,
                        6.0_f32.to_radians(),
                        8.0_f32.to_radians(),
                        fcol,
                        (f_up * 0.4 + Vec3::Y * 0.6).normalize(),
                        0.72,
                        0.92,
                        phase,
                        wind_w,
                        (wind_w * 1.15).clamp(0.0, 1.0),
                        &mut vflw_verts,
                        &mut vflw_idxs,
                    );
                }
                stats.actual_leaves += 1;
            } else {
                let n_flw = (vine.flowers_per_vine as f32 * leaf_keep).round() as usize;
                let vine_flw_3d = vine.flower_style != FlowerStyle::Card;
                for fk in 0..n_flw {
                    let frac = (fk as f32 + 0.5) / n_flw.max(1) as f32;
                    let u = if vine.arch_height_m > 0.05 {
                        // Cluster wild blossoms near the sunlit upper arch peaks of bramble canes
                        (0.24 + frac * 0.54 + rng.signed() * 0.05).clamp(0.18, 0.84)
                    } else {
                        (0.10 + frac * 0.85 + rng.signed() * 0.03).clamp(0.05, 0.97)
                    };
                    let an = v_spine.sample(u);
                    let idx_hint = ((u * (out_dirs.len() - 1) as f32).round() as usize).min(out_dirs.len() - 1);
                    let out_n = out_dirs[idx_hint];
                    let jitter = 1.0 + rng.signed() * 0.10;
                    let fcol = [
                        (vine.flower_color[0] * jitter).clamp(0.0, 1.0),
                        (vine.flower_color[1] * jitter).clamp(0.0, 1.0),
                        (vine.flower_color[2] * jitter).clamp(0.0, 1.0),
                    ];
                    let fsize = vine.flower_size_m * rng.range(0.80, 1.18) * (1.0 - 0.22 * u);
                    let forigin = an.pos + out_n * (an.radius + 0.018);
                    if vine_flw_3d {
                        let axis = match vine.flower_style {
                            FlowerStyle::Wisteria => Vec3::NEG_Y,
                            FlowerStyle::Bell => (out_n * 0.45 - Vec3::Y * 0.85).normalize_or(Vec3::NEG_Y),
                            _ => (out_n * 0.55 + Vec3::Y * 0.72).normalize_or(Vec3::Y),
                        };
                        let (b_up, b_right, b_fwd) = safe_frame(axis, an.normal);
                        emit_flower_3d(
                            forigin,
                            b_up,
                            b_right,
                            b_fwd,
                            fsize,
                            vine.flower_style,
                            6,
                            fcol,
                            [0.98, 0.78, 0.16],
                            out_n,
                            0.25,
                            0.90,
                            phase,
                            wind_w,
                            (wind_w * 1.1).clamp(0.0, 1.0),
                            &mut rng,
                            &mut vflw_verts,
                            &mut vflw_idxs,
                        );
                    } else if vine.flower_texture.diffuse.is_some() {
                        let fwd = (out_n * 0.5 - Vec3::Y * 0.8).normalize_or(Vec3::NEG_Y);
                        let (_, f_r, f_u) = safe_frame(fwd, out_n);
                        emit_simple_leaf_card(
                            forigin,
                            fwd,
                            f_r,
                            f_u,
                            fsize * 1.5,
                            fsize,
                            12.0_f32.to_radians(),
                            10.0_f32.to_radians(),
                            fcol,
                            (out_n * 0.5 + Vec3::Y * 0.5).normalize(),
                            0.60,
                            0.90,
                            phase,
                            wind_w,
                            (wind_w * 1.15).clamp(0.0, 1.0),
                            &mut vflw_verts,
                            &mut vflw_idxs,
                        );
                    }
                    stats.actual_leaves += 1;
                }
            }
            vine_spines.push(v_spine);
            stats.actual_branches += 1;
        }

        if !stem_idxs.is_empty() {
            stats.branch_triangles += stem_idxs.len() / 3;
            submeshes.push(SubMesh {
                name: format!("{} (Stem)", vine.name),
                kind: PartKind::Branch,
                generator_index: vi,
                vertices: stem_verts,
                indices: stem_idxs,
                base_color: vine.stem_color,
                texture_diffuse: vine.stem_texture.diffuse.clone(),
                texture_normal: vine.stem_texture.normal.clone(),
                texture_roughness: vine.stem_texture.roughness.clone(),
                texture_translucency: vine.stem_texture.translucency.clone(),
                alpha_test: false,
                double_sided: false,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
        if !vleaf_idxs.is_empty() {
            stats.leaf_triangles += vleaf_idxs.len() / 3;
            submeshes.push(SubMesh {
                name: format!("{} (Foliage)", vine.name),
                kind: PartKind::Leaf,
                generator_index: vi,
                vertices: vleaf_verts,
                indices: vleaf_idxs,
                base_color: vine.leaf_color,
                texture_diffuse: vine.leaf_texture.diffuse.clone(),
                texture_normal: vine.leaf_texture.normal.clone(),
                texture_roughness: vine.leaf_texture.roughness.clone(),
                texture_translucency: vine.leaf_texture.translucency.clone(),
                alpha_test: true,
                double_sided: true,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
        if !vflw_idxs.is_empty() {
            let vine_flw_3d = vine.flower_style != FlowerStyle::Card;
            let use_petal_pbr = vine_flw_3d && vine.flower_style != FlowerStyle::LavenderSpike;
            let petal_tex = if use_petal_pbr {
                Some(crate::presets::proc_tex_set("proc://flower/petal_soft"))
            } else {
                None
            };
            stats.leaf_triangles += vflw_idxs.len() / 3;
            submeshes.push(SubMesh {
                name: format!("{} (Blooms)", vine.name),
                kind: PartKind::Leaf,
                generator_index: vi,
                vertices: vflw_verts,
                indices: vflw_idxs,
                base_color: if vine_flw_3d { [1.0, 1.0, 1.0] } else { vine.flower_color },
                texture_diffuse: if vine_flw_3d {
                    petal_tex.as_ref().and_then(|t| t.diffuse.clone())
                } else {
                    vine.flower_texture.diffuse.clone()
                },
                texture_normal: if vine_flw_3d {
                    petal_tex.as_ref().and_then(|t| t.normal.clone())
                } else {
                    vine.flower_texture.normal.clone()
                },
                texture_roughness: if vine_flw_3d {
                    petal_tex.as_ref().and_then(|t| t.roughness.clone())
                } else {
                    vine.flower_texture.roughness.clone()
                },
                texture_translucency: if vine_flw_3d {
                    petal_tex.as_ref().and_then(|t| t.translucency.clone())
                } else {
                    vine.flower_texture.translucency.clone()
                },
                alpha_test: if vine_flw_3d { use_petal_pbr } else { true },
                double_sided: true,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // ------------------------------------------------------------------
    // 4. MESH GENERATORS (Primitives + Custom OBJ)
    // ------------------------------------------------------------------
    for (mi, mg) in project.meshes.iter().enumerate() {
        if !mg.visible || mg.count == 0 || !g.show_meshes || !is_gen_allowed(TabKind::Mesh, mi) {
            continue;
        }
        let mut rng = Rng::from_seed_pair(g.seed ^ mg.seed, 0x4000 + mi as u32);
        let host_spines: Vec<&Spine> = match mg.attachment {
            AttachmentTarget::Trunk => trunk_spines.iter().collect(),
            AttachmentTarget::Branch => {
                if mg.primitive == PrimitiveType::Pumpkin && !vine_spines.is_empty() {
                    vine_spines.iter().collect()
                } else if !branch_spines.is_empty() {
                    branch_spines.iter().collect()
                } else if !vine_spines.is_empty() {
                    vine_spines.iter().collect()
                } else {
                    trunk_spines.iter().collect()
                }
            }
            AttachmentTarget::Branchlet => {
                if branchlet_spines.is_empty() { branch_spines.iter().collect() } else { branchlet_spines.iter().collect() }
            }
        };
        if host_spines.is_empty() {
            continue;
        }

        let (proto_v, proto_i) = build_primitive_or_custom(mg);
        if proto_i.is_empty() {
            continue;
        }

        let mut verts = Vec::with_capacity(proto_v.len() * mg.count as usize);
        let mut idxs = Vec::with_capacity(proto_i.len() * mg.count as usize);
        let pmin = (mg.position_min.min(mg.position_max) / 100.0).clamp(0.0, 1.0);
        let pmax = (mg.position_max.max(mg.position_min) / 100.0).clamp(0.0, 1.0);

        let is_botanical_prim = !matches!(
            mg.primitive,
            PrimitiveType::Sphere
                | PrimitiveType::Cylinder
                | PrimitiveType::Cone
                | PrimitiveType::Box
                | PrimitiveType::CustomObj
        );
        for k in 0..mg.count as usize {
            let host = host_spines[k % host_spines.len()];
            let t_pos = if mg.position_mode == PositionMode::Step && mg.count > 1 {
                pmin + (pmax - pmin) * (k as f32 / (mg.count - 1) as f32)
            } else {
                rng.range(pmin, pmax)
            };
            let anchor = host.sample(t_pos);
            let s = (mg.scale / 100.0) * (g.global_tree_scale / 1000.0) * 0.25 * rng.range(0.86, 1.14);
            let scale_v = Vec3::new(
                s * (mg.size_xyz[0] / 25.0),
                s * (mg.size_xyz[1] / 25.0),
                s * (mg.size_xyz[2] / 25.0),
            );
            let yaw_rad = (mg.yaw + rng.signed() * 180.0).to_radians();
            let rot = if mg.primitive == PrimitiveType::CornEar {
                Quat::from_rotation_y(yaw_rad) * Quat::from_rotation_x(32.0_f32.to_radians())
            } else {
                Quat::from_euler(
                    EulerRot::YXZ,
                    yaw_rad,
                    mg.pitch.to_radians(),
                    mg.roll.to_radians(),
                )
            };
            let mut pos = anchor.pos
                + Vec3::new(mg.offset_xyz[0], mg.offset_xyz[1], mg.offset_xyz[2]) * unit_m;
            if mg.primitive == PrimitiveType::CornEar {
                let out_r = Vec3::new(yaw_rad.sin(), 0.0, yaw_rad.cos());
                pos += out_r * (anchor.radius + scale_v.x * 0.28);
            } else if mg.primitive == PrimitiveType::Pumpkin {
                // Rest pumpkins right beside the vine on soil so runners curve cleanly past each fruit
                pos += Vec3::new(yaw_rad.cos(), 0.0, yaw_rad.sin()) * (scale_v.x * 0.42);
                pos.y = 0.0;
            } else if matches!(
                mg.primitive,
                PrimitiveType::CabbageHead
                    | PrimitiveType::AloeRosette
                    | PrimitiveType::EcheveriaRosette
                    | PrimitiveType::SaguaroCactus
                    | PrimitiveType::PricklyPear
                    | PrimitiveType::BarrelCactus
                    | PrimitiveType::MushroomCap
                    | PrimitiveType::Pineapple
                    | PrimitiveType::Broccoli
            ) {
                pos.y = 0.0;
            } else if matches!(mg.primitive, PrimitiveType::CarrotRoot | PrimitiveType::Radish | PrimitiveType::Onion) {
                // Sink taproot/bulb naturally into soil so ONLY the shoulder/crown peeks cleanly above ground!
                pos.y = -scale_v.y * 0.08;
            } else if matches!(
                mg.primitive,
                PrimitiveType::Tomato
                    | PrimitiveType::Strawberry
                    | PrimitiveType::Apple
                    | PrimitiveType::Citrus
                    | PrimitiveType::GrapeCluster
                    | PrimitiveType::BananaBunch
                    | PrimitiveType::Eggplant
                    | PrimitiveType::ChiliPepper
                    | PrimitiveType::Cucumber
                    | PrimitiveType::Fig
                    | PrimitiveType::Pomegranate
                    | PrimitiveType::CherryPair
                    | PrimitiveType::PineCone
            ) {
                // Hang fruit naturally below the shoot/pedicel in realistic gravity-drooping clusters!
                let out_r = Vec3::new(yaw_rad.sin() * 0.55, -0.82, yaw_rad.cos() * 0.55).normalize();
                pos += out_r * (anchor.radius + scale_v.y * 0.72);
                pos.y = pos.y.max(scale_v.y * 0.42);
            }

            let base_idx = verts.len() as u32;
            for pv in &proto_v {
                let wp = pos + rot * (Vec3::from_array(pv.pos) * scale_v);
                let wn = (rot * Vec3::from_array(pv.normal)).normalize_or(Vec3::Y);
                let col = if is_botanical_prim {
                    // Preserve baked multi-part botanical colors (e.g. green calyx/stem + orange/red fruit)
                    pv.color
                } else {
                    [
                        pv.color[0] * mg.tint_color[0],
                        pv.color[1] * mg.tint_color[1],
                        pv.color[2] * mg.tint_color[2],
                        1.0,
                    ]
                };
                verts.push(Vertex {
                    pos: wp.to_array(),
                    normal: wn.to_array(),
                    uv: pv.uv,
                    color: col,
                    wind: [host.phase, mg.wind_strength / 100.0, mg.flutter_strength / 100.0, pv.wind[3]],
                });
            }
            for &pi in &proto_i {
                idxs.push(base_idx + pi);
            }
            stats.actual_meshes += 1;
        }

        if !idxs.is_empty() {
            stats.mesh_triangles += idxs.len() / 3;
            submeshes.push(SubMesh {
                name: mg.name.clone(),
                kind: PartKind::Mesh,
                generator_index: mi,
                vertices: verts,
                indices: idxs,
                base_color: mg.tint_color,
                texture_diffuse: mg.texture.diffuse.clone(),
                texture_normal: mg.texture.normal.clone(),
                texture_roughness: mg.texture.roughness.clone(),
                texture_translucency: mg.texture.translucency.clone(),
                alpha_test: mg.alpha_test,
                double_sided: mg.double_sided,
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // ------------------------------------------------------------------
    // 5. Global selection transform + bounding box & summary stats
    // ------------------------------------------------------------------
    let has_xform = g.position_offset != [0.0, 0.0, 0.0]
        || g.rotation_deg != [0.0, 0.0, 0.0]
        || g.scale_xyz != [100.0, 100.0, 100.0];
    let rot_q = if has_xform {
        Quat::from_euler(
            EulerRot::YXZ,
            g.rotation_deg[1].to_radians(),
            g.rotation_deg[0].to_radians(),
            g.rotation_deg[2].to_radians(),
        )
    } else {
        Quat::IDENTITY
    };
    let scl = Vec3::new(g.scale_xyz[0] / 100.0, g.scale_xyz[1] / 100.0, g.scale_xyz[2] / 100.0);
    let tr = Vec3::from_array(g.position_offset) * unit_m;

    let snow = me.snow_amount.clamp(0.0, 1.0);
    let mut bbox = BoundingBox::empty();
    for sm in &mut submeshes {
        if has_xform {
            for v in &mut sm.vertices {
                let p = tr + rot_q * (Vec3::from_array(v.pos) * scl);
                let n = (rot_q * Vec3::from_array(v.normal)).normalize_or(Vec3::Y);
                v.pos = p.to_array();
                v.normal = n.to_array();
                if snow > 0.01 {
                    let up_mask = ((v.normal[1] - 0.35) / 0.45).clamp(0.0, 1.0) * snow;
                    v.color[0] = v.color[0] + (0.94 - v.color[0]) * up_mask;
                    v.color[1] = v.color[1] + (0.96 - v.color[1]) * up_mask;
                    v.color[2] = v.color[2] + (1.00 - v.color[2]) * up_mask;
                }
                bbox.include(v.pos);
            }
        } else if snow > 0.01 {
            for v in &mut sm.vertices {
                let up_mask = ((v.normal[1] - 0.35) / 0.45).clamp(0.0, 1.0) * snow;
                v.color[0] = v.color[0] + (0.94 - v.color[0]) * up_mask;
                v.color[1] = v.color[1] + (0.96 - v.color[1]) * up_mask;
                v.color[2] = v.color[2] + (1.00 - v.color[2]) * up_mask;
                bbox.include(v.pos);
            }
        } else {
            for v in &sm.vertices {
                bbox.include(v.pos);
            }
        }
        stats.total_vertices += sm.vertices.len();
        stats.total_triangles += sm.indices.len() / 3;
    }

    let sz = bbox.size();
    stats.width_m = sz[0];
    stats.height_m = sz[1];
    stats.depth_m = sz[2];
    #[cfg(not(target_arch = "wasm32"))]
    {
        stats.build_time_us = t_start.elapsed().as_micros() as u64;
    }

    TreeMesh {
        submeshes,
        bbox,
        stats,
        branch_anchors,
    }
}

fn obstacle_repel(pos: Vec3, obstacles: &[ObstacleBox]) -> Vec3 {
    let mut push = Vec3::ZERO;
    for ob in obstacles {
        let c = Vec3::from_array(ob.center);
        let h = Vec3::from_array(ob.half_extents).max(Vec3::splat(0.05));
        let rel = pos - c;
        let clamped = rel.clamp(-h, h);
        let diff = rel - clamped;
        let dist = diff.length();
        let margin = 0.35;
        if dist < margin {
            let dir = if dist > 1e-4 {
                diff / dist
            } else {
                // Inside box: push out along nearest face normal
                let ox = h.x - rel.x.abs();
                let oy = h.y - rel.y.abs();
                let oz = h.z - rel.z.abs();
                if ox <= oy && ox <= oz {
                    Vec3::new(rel.x.signum().max(-1.0), 0.0, 0.0)
                } else if oy <= oz {
                    Vec3::new(0.0, rel.y.signum().max(-1.0), 0.0)
                } else {
                    Vec3::new(0.0, 0.0, rel.z.signum().max(-1.0))
                }
            };
            push += dir * ((1.0 - dist / margin) * ob.repel_strength * 0.65);
        }
    }
    push
}

/// True Runions et al. 3D Space Colonization crown generator with custom envelopes & obstacle avoidance.
fn build_space_colonization_network(
    cfg: &SpaceColonizationSettings,
    root_pos: Vec3,
    root_radius: f32,
    bark_color: [f32; 3],
    rng: &mut Rng,
) -> (Vec<Spine>, Vec<Vertex>, Vec<u32>) {
    let n_attr = cfg.attractor_count.clamp(24, 600) as usize;
    let r_env = cfg.envelope_radius.clamp(0.3, 12.0);
    let h_env = cfg.envelope_height.clamp(0.3, 16.0);
    let cy = cfg.envelope_offset_y.max(root_pos.y * 0.6);

    let mut attractors: Vec<Vec3> = Vec::with_capacity(n_attr);
    let mut tries = 0usize;
    while attractors.len() < n_attr && tries < n_attr * 8 {
        tries += 1;
        let u = rng.signed();
        let v = rng.signed();
        let w = rng.signed();
        let cand = match cfg.envelope {
            CrownEnvelope::Sphere => {
                let p = Vec3::new(u, v, w);
                if p.length_squared() > 1.0 { continue; }
                Vec3::new(p.x * r_env, cy + p.y * h_env * 0.5, p.z * r_env)
            }
            CrownEnvelope::Cone => {
                let y01 = rng.f32();
                let r_at = r_env * (1.0 - y01 * 0.88);
                let ang = rng.f32() * TAU;
                let rr = rng.f32().sqrt() * r_at;
                Vec3::new(ang.cos() * rr, cy - h_env * 0.4 + y01 * h_env, ang.sin() * rr)
            }
            CrownEnvelope::Dome => {
                let p = Vec3::new(u, rng.f32(), w);
                if p.x * p.x + p.z * p.z + p.y * p.y * 0.6 > 1.0 { continue; }
                Vec3::new(p.x * r_env * 1.15, cy + p.y * h_env * 0.65, p.z * r_env * 1.15)
            }
            CrownEnvelope::BonsaiCloud => {
                let pad = rng.usize_range(3);
                let pad_c = match pad {
                    0 => Vec3::new(-r_env * 0.55, cy - h_env * 0.15, 0.15),
                    1 => Vec3::new(r_env * 0.52, cy + h_env * 0.08, -0.12),
                    _ => Vec3::new(0.0, cy + h_env * 0.35, 0.0),
                };
                let ang = rng.f32() * TAU;
                let rr = rng.f32().sqrt() * r_env * 0.52;
                pad_c + Vec3::new(ang.cos() * rr, rng.signed() * h_env * 0.16, ang.sin() * rr)
            }
            CrownEnvelope::Arch => {
                let x = rng.signed() * r_env * 1.25;
                let arch_y = cy + (1.0 - (x / (r_env * 1.25)).powi(2)).max(0.0) * h_env * 0.55;
                Vec3::new(x, arch_y + rng.signed() * h_env * 0.18, rng.signed() * r_env * 0.45)
            }
        };
        if !cfg.obstacles.is_empty() && obstacle_repel(cand, &cfg.obstacles).length_squared() > 0.08 {
            continue;
        }
        attractors.push(cand);
    }

    struct ScNode {
        pos: Vec3,
        parent: Option<usize>,
        dir: Vec3,
        children: usize,
        depth: u32,
        radius: f32,
    }

    let mut nodes: Vec<ScNode> = vec![ScNode {
        pos: root_pos,
        parent: None,
        dir: Vec3::Y,
        children: 0,
        depth: 0,
        radius: root_radius,
    }];

    let inf_sq = cfg.influence_dist.max(0.2).powi(2);
    let kill_sq = cfg.kill_dist.clamp(0.05, cfg.influence_dist * 0.8).powi(2);
    let step = cfg.step_len.clamp(0.04, 0.6);

    for _iter in 0..48 {
        if attractors.is_empty() || nodes.len() > 750 {
            break;
        }
        let mut pull_sum = vec![Vec3::ZERO; nodes.len()];
        let mut pull_cnt = vec![0u32; nodes.len()];

        attractors.retain(|&att| {
            let mut best_idx = None;
            let mut best_d2 = inf_sq;
            for (ni, nd) in nodes.iter().enumerate() {
                let d2 = nd.pos.distance_squared(att);
                if d2 < kill_sq {
                    return false;
                }
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_idx = Some(ni);
                }
            }
            if let Some(bi) = best_idx {
                let d = (att - nodes[bi].pos).normalize_or(Vec3::Y);
                pull_sum[bi] += d;
                pull_cnt[bi] += 1;
            }
            true
        });

        let cur_len = nodes.len();
        let mut grew = false;
        for ni in 0..cur_len {
            if pull_cnt[ni] == 0 {
                continue;
            }
            let mut dir = (pull_sum[ni] / pull_cnt[ni] as f32 + nodes[ni].dir * 0.25).normalize_or(Vec3::Y);
            if !cfg.obstacles.is_empty() {
                dir = (dir + obstacle_repel(nodes[ni].pos + dir * step, &cfg.obstacles)).normalize_or(dir);
            }
            let next_pos = nodes[ni].pos + dir * step;
            let depth = nodes[ni].depth + 1;
            nodes[ni].children += 1;
            nodes.push(ScNode {
                pos: next_pos,
                parent: Some(ni),
                dir,
                children: 0,
                depth,
                radius: 0.004,
            });
            grew = true;
        }
        if !grew {
            break;
        }
    }

    // Pipe-model Leonardo da Vinci radius back-propagation from tips to root
    let mut pipe = vec![0.0f32; nodes.len()];
    for i in (0..nodes.len()).rev() {
        let tip_r = 0.0045f32;
        if pipe[i] == 0.0 {
            pipe[i] = tip_r * tip_r;
        }
        let r = pipe[i].sqrt().min(root_radius);
        nodes[i].radius = r;
        if let Some(p) = nodes[i].parent {
            pipe[p] += pipe[i] * 0.92;
        }
    }

    // Extract chains from tips back to junctions and emit tubes + spines
    let mut visited = vec![false; nodes.len()];
    let mut spines = Vec::new();
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let mut tip_indices: Vec<usize> = (1..nodes.len()).filter(|&i| nodes[i].children == 0).collect();
    tip_indices.sort_by_key(|&i| std::cmp::Reverse(nodes[i].depth));

    for tip in tip_indices {
        let mut chain = Vec::new();
        let mut cur = Some(tip);
        while let Some(ci) = cur {
            chain.push(ci);
            if visited[ci] {
                break;
            }
            visited[ci] = true;
            cur = nodes[ci].parent;
        }
        if chain.len() < 2 {
            continue;
        }
        chain.reverse();
        let mut snodes = Vec::with_capacity(chain.len());
        let mut prev_n = Vec3::X;
        for (k, &ni) in chain.iter().enumerate() {
            let t = k as f32 / (chain.len() - 1) as f32;
            let (tt, nn, bb) = safe_frame(nodes[ni].dir, prev_n);
            prev_n = nn;
            snodes.push(SpineNode {
                pos: nodes[ni].pos,
                tangent: tt,
                normal: nn,
                binormal: bb,
                radius: nodes[ni].radius,
                t,
            });
        }
        let phase = rng.f32();
        emit_tube_mesh(
            &snodes, 6, 0, EndCapMode::Tapered, false, 1.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, 1.0, &Curve::constant(0.0), 0.0, 1.0, 0.0, 0.0,
            bark_color, phase, 0.45, rng, &mut verts, &mut idxs,
        );
        spines.push(Spine { layer: 0, nodes: snodes, phase });
    }

    (spines, verts, idxs)
}

fn rotate_around_axis(v: Vec3, axis: Vec3, angle_rad: f32) -> Vec3 {
    Quat::from_axis_angle(axis.normalize_or(Vec3::X), angle_rad) * v
}

#[allow(clippy::too_many_arguments)]
fn build_trunk_spine(
    layer: usize,
    origin: Vec3,
    init_dir: Vec3,
    init_normal: Vec3,
    total_len: f32,
    base_rad: f32,
    segs: usize,
    trunk: &TrunkGenerator,
    bend_deg: f32,
    turn_deg: f32,
    twist_deg: f32,
    phase: f32,
    age_crinkle_add: f32,
    obstacles: &[ObstacleBox],
    rng: &mut Rng,
) -> Spine {
    let mut nodes = Vec::with_capacity(segs + 1);
    let step_len = total_len / segs.max(1) as f32;
    let mut pos = origin;
    let (mut dir, mut norm, mut binorm) = safe_frame(init_dir, init_normal);

    let bend_step = bend_deg.to_radians() / segs.max(1) as f32;
    let turn_step = turn_deg.to_radians() / segs.max(1) as f32;
    let twist_step = twist_deg.to_radians() / segs.max(1) as f32;

    for i in 0..=segs {
        let t = i as f32 / segs.max(1) as f32;
        let r = (base_rad * trunk.radius_curve.sample(t).max(0.02)).max(0.0015);
        nodes.push(SpineNode {
            pos,
            tangent: dir,
            normal: norm,
            binormal: binorm,
            radius: r,
            t,
        });
        if i == segs {
            break;
        }
        // Apply bend, turn, crinkliness, sine/cosine, gravity, seek_sun
        let mut next_dir = dir;
        let bc = trunk.bend_curve.sample(t);
        let tc = trunk.turn_curve.sample(t);
        next_dir = rotate_around_axis(next_dir, norm, bend_step * bc);
        next_dir = rotate_around_axis(next_dir, binorm, turn_step * tc);

        let eff_crinkle = trunk.crinkliness + age_crinkle_add;
        if eff_crinkle > 0.01 {
            let ca = (eff_crinkle / 100.0) * 0.25 * trunk.crinkliness_curve.sample(t);
            next_dir = (next_dir + norm * (rng.signed() * ca * (trunk.crinkliness_x / 10.0)) + binorm * (rng.signed() * ca * (trunk.crinkliness_z / 10.0))).normalize_or(next_dir);
        }
        if !obstacles.is_empty() {
            let rep = obstacle_repel(pos + next_dir * step_len, obstacles);
            if rep.length_squared() > 1e-6 {
                next_dir = (next_dir + rep).normalize_or(next_dir);
            }
        }
        if trunk.sine.abs() > 0.01 {
            let sw = (t * trunk.sine_freq * TAU).sin() * (trunk.sine / 100.0) * 0.25;
            next_dir = (next_dir + norm * sw).normalize_or(next_dir);
        }
        if trunk.cosine.abs() > 0.01 {
            let cw = (t * trunk.cosine_freq * TAU).cos() * (trunk.cosine / 100.0) * 0.25;
            next_dir = (next_dir + binorm * cw).normalize_or(next_dir);
        }
        if trunk.gravity.abs() > 0.01 {
            let gw = (trunk.gravity / 100.0) * 0.12 * trunk.gravity_curve.sample(t);
            next_dir = (next_dir - Vec3::Y * gw).normalize_or(next_dir);
        }
        if trunk.seek_sun.abs() > 0.01 {
            let sw = (trunk.seek_sun / 100.0) * 0.12 * trunk.seek_sun_curve.sample(t);
            next_dir = (next_dir + Vec3::Y * sw).normalize_or(next_dir);
        }

        let (nt, mut nn, nb) = safe_frame(next_dir, norm);
        if twist_step.abs() > 1e-6 {
            nn = rotate_around_axis(nn, nt, twist_step);
        }
        dir = nt;
        norm = nn;
        binorm = dir.cross(norm).normalize_or(nb);
        pos += dir * step_len;
    }

    Spine { layer, nodes, phase }
}

#[allow(clippy::too_many_arguments)]
fn build_branch_spine(
    layer: usize,
    origin: Vec3,
    init_dir: Vec3,
    init_normal: Vec3,
    total_len: f32,
    base_rad: f32,
    segs: usize,
    br: &BranchGenerator,
    phase: f32,
    age_crinkle_add: f32,
    obstacles: &[ObstacleBox],
    rng: &mut Rng,
) -> Spine {
    let mut nodes = Vec::with_capacity(segs + 1);
    let step_len = total_len / segs.max(1) as f32;
    let mut pos = origin;
    let (mut dir, mut norm, mut binorm) = safe_frame(init_dir, init_normal);

    let bend_step = rng.range(br.bend_min, br.bend_max).to_radians() / segs.max(1) as f32;
    let turn_step = rng.range(br.turn_min, br.turn_max).to_radians() / segs.max(1) as f32;

    for i in 0..=segs {
        let t = i as f32 / segs.max(1) as f32;
        let r = (base_rad * br.radius_curve.sample(t).max(0.03)).max(0.0012);
        nodes.push(SpineNode {
            pos,
            tangent: dir,
            normal: norm,
            binormal: binorm,
            radius: r,
            t,
        });
        if i == segs {
            break;
        }
        let mut next_dir = dir;
        next_dir = rotate_around_axis(next_dir, norm, bend_step * br.bend_curve.sample(t));
        next_dir = rotate_around_axis(next_dir, binorm, turn_step * br.turn_curve.sample(t));

        let eff_crinkle = br.crinkliness + age_crinkle_add;
        if eff_crinkle > 0.01 {
            let ca = (eff_crinkle / 100.0) * 0.25 * br.crinkliness_curve.sample(t);
            next_dir = (next_dir + norm * (rng.signed() * ca) + binorm * (rng.signed() * ca)).normalize_or(next_dir);
        }
        if !obstacles.is_empty() {
            let rep = obstacle_repel(pos + next_dir * step_len, obstacles);
            if rep.length_squared() > 1e-6 {
                next_dir = (next_dir + rep).normalize_or(next_dir);
            }
        }
        if br.gravity.abs() > 0.01 {
            let gw = (br.gravity / 100.0) * 0.20 * br.gravity_curve.sample(t);
            next_dir = (next_dir - Vec3::Y * gw).normalize_or(next_dir);
        }
        if br.seek_sun.abs() > 0.01 {
            let sw = (br.seek_sun / 100.0) * 0.16 * br.seek_sun_curve.sample(t);
            next_dir = (next_dir + Vec3::Y * sw).normalize_or(next_dir);
        }

        let (nt, nn, nb) = safe_frame(next_dir, norm);
        dir = nt;
        norm = nn;
        binorm = nb;
        pos += dir * step_len;
    }

    Spine { layer, nodes, phase }
}

#[allow(clippy::too_many_arguments)]
fn emit_tube_mesh(
    nodes: &[SpineNode],
    sides: usize,
    _sides_reduction: usize,
    end_cap: EndCapMode,
    allow_stump_cap: bool,
    scale_u: f32,
    scale_v: f32,
    scroll_u: f32,
    scroll_v: f32,
    base_flare: f32,
    flare_sides: f32,
    flare_radius: f32,
    flare_amp: f32,
    flare_freq: f32,
    flare_curve: &crate::curve::Curve,
    bellow: f32,
    bellow_freq: f32,
    flatten: f32,
    radius_noise: f32,
    bark_color: [f32; 3],
    phase: f32,
    wind_weight: f32,
    rng: &mut Rng,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    if nodes.len() < 2 || sides < 3 {
        return;
    }
    let ring_stride = (sides + 1) as u32;
    let base_v = verts.len() as u32;

    let mut cum_len = 0.0f32;
    let mut prev_pos = nodes[0].pos;
    let flat_scale = (1.0 - flatten * 0.75).clamp(0.15, 1.0);

    for (ri, node) in nodes.iter().enumerate() {
        if ri > 0 {
            cum_len += node.pos.distance(prev_pos);
            prev_pos = node.pos;
        }
        let is_tip = ri + 1 == nodes.len();
        let tip_scale = if is_tip && end_cap == EndCapMode::Tapered { 0.08 } else { 1.0 };
        let flare_w = if base_flare > 0.001 {
            flare_curve.sample(node.t) * base_flare
        } else {
            0.0
        };
        let bellow_mult = if bellow.abs() > 0.001 {
            1.0 + (node.t * bellow_freq * TAU).sin() * bellow * 0.25
        } else {
            1.0
        };

        for si in 0..=sides {
            let u = si as f32 / sides as f32;
            let ang = u * TAU;
            let ca = ang.cos();
            let sa = ang.sin();

            let mut rad = node.radius * tip_scale * bellow_mult;
            if flare_w > 0.001 {
                let flute = if flare_sides > 0.5 {
                    0.5 + 0.5 * (ang * flare_freq.max(flare_sides)).cos()
                } else {
                    1.0
                };
                rad *= 1.0 + flare_w * (flare_radius + flute * flare_amp);
            }
            if radius_noise > 0.001 && si < sides {
                rad *= 1.0 + rng.signed() * radius_noise * 0.15;
            }

            let local_n = (node.normal * ca + node.binormal * (sa * flat_scale)).normalize_or(node.normal);
            let p = node.pos + (node.normal * (ca * rad) + node.binormal * (sa * rad * flat_scale));
            let v_coord = cum_len * scale_v * 1.2 + scroll_v;
            let u_coord = u * scale_u + scroll_u;
            // Analytical botanical AO: ground-contact shadow near y=0 + branch collar crease shading at t=0
            let ground_ao = (0.56 + 0.44 * (p.y / 0.55).clamp(0.0, 1.0)).clamp(0.54, 1.0);
            let collar_ao = if wind_weight > 0.30 {
                (0.64 + 0.36 * (node.t / 0.14).clamp(0.0, 1.0)).clamp(0.62, 1.0)
            } else {
                1.0
            };
            let tube_ao = (ground_ao * collar_ao).clamp(0.45, 1.0);

            verts.push(Vertex {
                pos: p.to_array(),
                normal: local_n.to_array(),
                uv: [u_coord, v_coord],
                color: [bark_color[0], bark_color[1], bark_color[2], 1.0],
                wind: [phase, node.t * wind_weight, 0.0, tube_ao],
            });
        }
    }

    for ri in 0..(nodes.len() - 1) {
        let row0 = base_v + ri as u32 * ring_stride;
        let row1 = row0 + ring_stride;
        for si in 0..sides as u32 {
            let a = row0 + si;
            let b = row0 + si + 1;
            let c = row1 + si + 1;
            let d = row1 + si;
            idxs.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }

    // End cap for Caped / Tapered mode
    if allow_stump_cap && end_cap != EndCapMode::Open {
        let last = &nodes[nodes.len() - 1];
        let center_idx = verts.len() as u32;
        verts.push(Vertex {
            pos: last.pos.to_array(),
            normal: last.tangent.to_array(),
            uv: [0.5, 0.5],
            color: [bark_color[0], bark_color[1], bark_color[2], 1.0],
            wind: [phase, wind_weight, 0.0, 1.0],
        });
        let last_row = base_v + (nodes.len() - 1) as u32 * ring_stride;
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[center_idx, last_row + si, last_row + si + 1]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_leaf_card(
    origin: Vec3,
    fwd: Vec3,
    right: Vec3,
    up: Vec3,
    length: f32,
    width: f32,
    seg_u: usize,
    seg_v: usize,
    leaf: &LeafGenerator,
    tint: [f32; 3],
    smooth_normal: Vec3,
    smooth_weight: f32,
    ao: f32,
    phase: f32,
    frame_x: f32,
    frame_y: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let base_v = verts.len() as u32;
    let bend_rad = leaf.bend.to_radians();
    let fold_rad = leaf.fold.to_radians();
    let fx = leaf.frames_x.max(1) as f32;
    let fy = leaf.frames_y.max(1) as f32;
    let uv_rot = leaf.rotate_45;

    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        let taper = if leaf.diamond {
            1.0 - (v * 2.0 - 1.0).abs()
        } else if leaf.side_tapered {
            (v * PI).sin().max(0.15)
        } else {
            1.0
        };
        let bend_drop = -v * v * length * bend_rad.sin() * 0.45;
        let along = v * length * (1.0 - 0.15 * v * bend_rad.sin().abs());

        for iu in 0..=seg_u {
            let u = iu as f32 / seg_u as f32;
            let centered = (u - 0.5) * 2.0; // -1..+1
            let x_off = centered * (width * 0.5) * taper;
            let fold_z = centered.abs() * (width * 0.25) * fold_rad.sin();
            let cone_z = if leaf.cone { (1.0 - centered.abs()) * width * 0.18 } else { 0.0 };

            let p = origin + fwd * along + right * x_off + up * (bend_drop + fold_z + cone_z);
            let n = up.lerp(smooth_normal, smooth_weight).normalize_or(up);

            let mut tu = if leaf.flip_h { 1.0 - u } else { u };
            let mut tv = if leaf.flip_v { v } else { 1.0 - v };
            if uv_rot {
                let du = tu - 0.5;
                let dv = tv - 0.5;
                let c = std::f32::consts::FRAC_1_SQRT_2;
                tu = (0.5 + (du * c - dv * c) * 0.72).clamp(0.0, 1.0);
                tv = (0.5 + (du * c + dv * c) * 0.72).clamp(0.0, 1.0);
            }
            let final_u = (frame_x + tu) / fx;
            let final_v = (frame_y + tv) / fy;

            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: [final_u, final_v],
                color: [tint[0], tint[1], tint[2], 1.0],
                wind: [
                    phase,
                    leaf.wind_strength / 100.0,
                    (v * leaf.flutter_strength / 100.0).clamp(0.0, 1.0),
                    (ao * (0.86 + 0.14 * v)).clamp(0.32, 1.0),
                ],
            });
        }
    }

    let stride = (seg_u + 1) as u32;
    for iv in 0..seg_v as u32 {
        for iu in 0..seg_u as u32 {
            let a = base_v + iv * stride + iu;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            idxs.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
}

/// Lightweight curved 2x2 botanical card helper used by VineGenerator foliage and flower racemes.
#[allow(clippy::too_many_arguments)]
fn emit_simple_leaf_card(
    origin: Vec3,
    fwd: Vec3,
    right: Vec3,
    up: Vec3,
    length: f32,
    width: f32,
    bend_rad: f32,
    fold_rad: f32,
    tint: [f32; 3],
    smooth_normal: Vec3,
    smooth_weight: f32,
    ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let base_v = verts.len() as u32;
    let seg_u = 2usize;
    let seg_v = 2usize;
    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        let bend_drop = -v * v * length * bend_rad.sin() * 0.42;
        let along = v * length * (1.0 - 0.14 * v * bend_rad.sin().abs());
        for iu in 0..=seg_u {
            let u = iu as f32 / seg_u as f32;
            let centered = (u - 0.5) * 2.0;
            let x_off = centered * (width * 0.5);
            let fold_z = centered.abs() * (width * 0.22) * fold_rad.sin();
            let p = origin + fwd * along + right * x_off + up * (bend_drop + fold_z);
            let n = up.lerp(smooth_normal, smooth_weight).normalize_or(up);
            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: [u, 1.0 - v],
                color: [tint[0], tint[1], tint[2], 1.0],
                wind: [phase, wind_w, (v * flutter_w).clamp(0.0, 1.0), (ao * (0.86 + 0.14 * v)).clamp(0.35, 1.0)],
            });
        }
    }
    let stride = (seg_u + 1) as u32;
    for iv in 0..seg_v as u32 {
        for iu in 0..seg_u as u32 {
            let a = base_v + iv * stride + iu;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            idxs.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
}

#[inline]
pub(crate) fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        (a[0] + (b[0] - a[0]) * t).clamp(0.0, 1.0),
        (a[1] + (b[1] - a[1]) * t).clamp(0.0, 1.0),
        (a[2] + (b[2] - a[2]) * t).clamp(0.0, 1.0),
    ]
}

#[inline]
pub(crate) fn scale_rgb(c: [f32; 3], k: f32) -> [f32; 3] {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0)]
}

/// Sculpted 3D botanical petal blade with smooth rounded obovate profile, cosine cross-cupping,
/// longitudinal arch/recurve, analytical throat-to-tip AO, and silky `petal_soft` UV mapping.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_petal_blade(
    origin: Vec3,
    along_dir: Vec3,
    side_dir: Vec3,
    up_dir: Vec3,
    len: f32,
    wid: f32,
    cup: f32,
    recurve: f32,
    seg_v: usize,
    base_col: [f32; 3],
    tip_col: [f32; 3],
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let base_v = verts.len() as u32;
    let seg_v = seg_v.max(2);
    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        // Keep top quad wide (0.94) so `petal_soft` alpha mask carves smooth rounded tips (ZERO origami beaks!)
        let w_prof = if iv == 0 {
            0.48
        } else if iv == seg_v {
            0.94
        } else {
            (0.84 + 0.16 * (v * PI).sin().max(0.0).powf(0.55)).clamp(0.65, 1.0)
        };
        let arch = v * (1.0 - v) * len * 0.22 - v * v * v * len * recurve;
        let col = lerp_rgb(base_col, tip_col, v.powf(0.70));
        let v_ao = (base_ao + (1.0 - base_ao) * v.powf(0.75)).clamp(0.32, 1.0);
        for iu in 0..=2usize {
            let u = iu as f32 * 0.5;
            let cx = (u - 0.5) * 2.0; // -1, 0, +1
            let x_off = cx * (wid * 0.5) * w_prof;
            // Smooth cosine cupping cradles petal margins softly toward +up_dir
            let cup_z = (1.0 - (cx * PI * 0.5).cos()) * wid * cup * w_prof * 0.62;
            let p = origin + along_dir * (v * len) + side_dir * x_off + up_dir * (arch + cup_z);
            let local_n = (up_dir - side_dir * (cx * cup * 0.95) + along_dir * (v * recurve * 0.55))
                .normalize_or(up_dir);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: [u, 1.0 - v],
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (v * flutter_w).clamp(0.0, 1.0), v_ao],
            });
        }
    }
    for iv in 0..seg_v as u32 {
        let r0 = base_v + iv * 3;
        let r1 = r0 + 3;
        idxs.extend_from_slice(&[
            r0, r1 + 1, r0 + 1, r0, r1, r1 + 1,
            r0 + 1, r1 + 2, r0 + 2, r0 + 1, r1 + 1, r1 + 2,
        ]);
    }
}

/// Domed 3D stamen/seed cushion used at the heart of Daisies, Sunflowers, Roses, Poppies, and Lotuses.
/// UVs are mapped inside the opaque center `[0.38..0.62]` of `petal_soft` so discs never alpha-discard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_flower_disc(
    center: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    radius: f32,
    dome_h: f32,
    sides: usize,
    center_col: [f32; 3],
    rim_col: [f32; 3],
    ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let sides = sides.max(5);
    let apex_idx = verts.len() as u32;
    verts.push(Vertex {
        pos: (center + up * dome_h).to_array(),
        normal: up.to_array(),
        uv: [0.5, 0.5],
        color: [center_col[0], center_col[1], center_col[2], 1.0],
        wind: [phase, wind_w, flutter_w * 0.35, ao],
    });
    let ring0 = verts.len() as u32;
    for i in 0..sides {
        let a = (i as f32 / sides as f32) * TAU;
        let rad = right * a.cos() + fwd * a.sin();
        let p = center + rad * radius;
        let n = (up * 0.72 + rad * 0.45).normalize_or(up);
        verts.push(Vertex {
            pos: p.to_array(),
            normal: n.to_array(),
            uv: [0.5 + 0.12 * a.cos(), 0.5 + 0.12 * a.sin()],
            color: [rim_col[0], rim_col[1], rim_col[2], 1.0],
            wind: [phase, wind_w, flutter_w * 0.45, (ao * 0.84).clamp(0.35, 1.0)],
        });
    }
    for i in 0..sides as u32 {
        let next = (i + 1) % sides as u32;
        idxs.extend_from_slice(&[apex_idx, ring0 + i, ring0 + next]);
    }
}

/// Small green sepal calyx cup underneath 3D blooms (UVs mapped inside opaque center `[0.42..0.58]`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_calyx_cup(
    origin: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    radius: f32,
    depth: f32,
    phase: f32,
    wind_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let sides = 5usize;
    let base_col = [0.20, 0.42, 0.16];
    let tip_col = [0.28, 0.52, 0.20];
    let bot_idx = verts.len() as u32;
    verts.push(Vertex {
        pos: (origin - up * depth).to_array(),
        normal: (-up).to_array(),
        uv: [0.5, 0.5],
        color: [base_col[0], base_col[1], base_col[2], 1.0],
        wind: [phase, wind_w, 0.1, 0.58],
    });
    let ring = verts.len() as u32;
    for i in 0..sides {
        let a = (i as f32 / sides as f32) * TAU;
        let rad = right * a.cos() + fwd * a.sin();
        let p = origin + rad * radius + up * (depth * 0.12);
        let n = (rad * 0.8 - up * 0.4).normalize_or(rad);
        verts.push(Vertex {
            pos: p.to_array(),
            normal: n.to_array(),
            uv: [0.5 + 0.08 * a.cos(), 0.5 + 0.08 * a.sin()],
            color: [tip_col[0], tip_col[1], tip_col[2], 1.0],
            wind: [phase, wind_w, 0.2, 0.72],
        });
    }
    for i in 0..sides as u32 {
        let next = (i + 1) % sides as u32;
        idxs.extend_from_slice(&[bot_idx, ring + next, ring + i]);
    }
}

/// True 3D multi-petal botanical flower corolla generator supporting 13 sculpted species styles:
/// Rose, Lily, Daisy, Lotus, Sunflower, Hydrangea, Tulip, Wisteria, Bell, Poppy, Orchid, LavenderSpike, and Peony.
/// Note: `p_up = p_along.cross(tang)` ensures `dot(p_up, up) > 0` so cupping cradles INWARD and recurve arches OUTWARD!
#[allow(clippy::too_many_arguments)]
fn emit_flower_3d(
    origin: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    size: f32,
    style: FlowerStyle,
    petal_count: u32,
    petal_color: [f32; 3],
    core_color: [f32; 3],
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    rng: &mut Rng,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let s = (size * 0.54).clamp(0.020, 0.75);
    let rot0 = rng.f32() * TAU;
    let deep_col = scale_rgb(petal_color, 0.66);
    let bright_col = lerp_rgb(petal_color, [1.0, 0.98, 0.96], 0.24);

    if crate::botanical_meshes::emit_extra_flower_3d(
        origin, up, right, fwd, size, style, petal_count, petal_color, core_color,
        smooth_n, smooth_w, base_ao, phase, wind_w, flutter_w, rng, verts, idxs,
    ) {
        return;
    }

    match style {
        FlowerStyle::Card => {}
        FlowerStyle::Rose => {
            // Deeply-cupped imbricate spiral garden rose with broad rounded reflexed outer petals & velvety inner heart!
            emit_calyx_cup(origin, up, right, fwd, s * 0.28, s * 0.24, phase, wind_w, verts, idxs);
            let inner_dark = scale_rgb(petal_color, 0.34);
            emit_flower_disc(
                origin + up * (s * 0.10), up, right, fwd, s * 0.14, s * 0.10, 6,
                inner_dark, deep_col, base_ao * 0.45, phase, wind_w, flutter_w, verts, idxs,
            );
            let tiers: [(usize, f32, f32, f32, f32, f32, f32, f32); 4] = [
                // (count, elev_rad, len_mul, wid_mul, cup, recurve, y_off, ao_mul)
                (4, 1.40, 0.48, 0.62, 0.70, -0.30, 0.11, 0.44),
                (5, 1.15, 0.64, 0.72, 0.56, -0.16, 0.08, 0.60),
                (6, 0.86, 0.80, 0.80, 0.40, 0.02, 0.05, 0.78),
                (7, 0.54, 0.90, 0.84, 0.26, 0.16, 0.02, 0.96),
            ];
            for (ti, &(cnt, elev, lm, wm, cup, rec, yoff, aom)) in tiers.iter().enumerate() {
                let tier_base = lerp_rgb(inner_dark, petal_color, ti as f32 * 0.22);
                let tier_tip = lerp_rgb(petal_color, bright_col, 0.12 + ti as f32 * 0.14);
                for k in 0..cnt {
                    let a = rot0 + ti as f32 * 0.72 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.08;
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = p_along.cross(tang).normalize_or(up);
                    emit_petal_blade(
                        origin + up * (s * yoff) + rad * (s * 0.06),
                        p_along, tang, p_up,
                        s * lm, s * wm, cup, rec, 3,
                        tier_base, tier_tip, smooth_n, smooth_w, base_ao * aom, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Peony => {
            // Sumptuous multi-tier ruffled garden Peony globe!
            emit_calyx_cup(origin, up, right, fwd, s * 0.32, s * 0.20, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.14), up, right, fwd, s * 0.16, s * 0.12, 7,
                core_color, scale_rgb(core_color, 0.8), base_ao * 0.65, phase, wind_w, flutter_w, verts, idxs,
            );
            let tiers: [(usize, f32, f32, f32, f32, f32, f32); 4] = [
                (6, 1.28, 0.56, 0.56, 0.55, -0.15, 0.56),
                (7, 0.94, 0.72, 0.66, 0.44, -0.04, 0.70),
                (8, 0.58, 0.86, 0.72, 0.32, 0.08, 0.84),
                (9, 0.24, 0.96, 0.76, 0.20, 0.18, 0.98),
            ];
            for (ti, &(cnt, elev, lm, wm, cup, rec, aom)) in tiers.iter().enumerate() {
                let tb = lerp_rgb(deep_col, petal_color, ti as f32 * 0.25);
                let tt = lerp_rgb(petal_color, bright_col, 0.32 + ti as f32 * 0.22);
                for k in 0..cnt {
                    let a = rot0 + ti as f32 * 0.55 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.12;
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = p_along.cross(tang).normalize_or(up);
                    emit_petal_blade(
                        origin + up * (s * (0.08 - ti as f32 * 0.02)) + rad * (s * 0.06),
                        p_along, tang, p_up,
                        s * lm, s * wm, cup, rec, 3,
                        tb, tt, smooth_n, smooth_w, base_ao * aom, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Lily => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.16, s * 0.20, phase, wind_w, verts, idxs);
            let throat = lerp_rgb(core_color, petal_color, 0.35);
            for whorl in 0..2 {
                let cnt = 3usize;
                let elev = if whorl == 0 { 0.82_f32 } else { 0.54_f32 };
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + whorl as f32 * (PI / 3.0);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = p_along.cross(tang).normalize_or(up);
                    emit_petal_blade(
                        origin, p_along, tang, p_up,
                        s * 1.02, s * 0.40, 0.24, 0.36, 4,
                        throat, bright_col, smooth_n, smooth_w, base_ao * 0.65, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            emit_flower_disc(
                origin + up * (s * 0.22), up, right, fwd, s * 0.13, s * 0.22, 6,
                core_color, scale_rgb(core_color, 0.75), base_ao * 0.9, phase, wind_w, flutter_w, verts, idxs,
            );
        }
        FlowerStyle::Daisy => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.24, s * 0.12, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.02), up, right, fwd, s * 0.28, s * 0.14, 10,
                core_color, scale_rgb(core_color, 0.78), base_ao * 0.95, phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = petal_count.clamp(9, 18) as usize;
            for k in 0..cnt {
                let a = rot0 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.04;
                let rad = right * a.cos() + fwd * a.sin();
                let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                let elev = 0.12_f32 + rng.signed() * 0.06;
                let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                let p_up = p_along.cross(tang).normalize_or(up);
                emit_petal_blade(
                    origin + rad * (s * 0.22), p_along, tang, p_up,
                    s * 0.68, s * 0.22, 0.08, 0.16, 3,
                    lerp_rgb(petal_color, core_color, 0.10), bright_col,
                    smooth_n, smooth_w, base_ao * 0.80, phase, wind_w, flutter_w, verts, idxs,
                );
            }
        }
        FlowerStyle::Lotus => {
            // Iconic prominent golden flat-topped Nelumbo seed torus + yellow stamen ring inside smooth cupped chalice!
            emit_calyx_cup(origin, up, right, fwd, s * 0.26, s * 0.14, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.16), up, right, fwd, s * 0.28, s * 0.04, 10,
                [0.98, 0.82, 0.16], [0.84, 0.62, 0.10], base_ao * 0.95, phase, wind_w, flutter_w, verts, idxs,
            );
            emit_flower_disc(
                origin + up * (s * 0.08), up, right, fwd, s * 0.34, s * 0.06, 12,
                [0.96, 0.78, 0.14], [0.99, 0.90, 0.32], base_ao * 0.88, phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = petal_count.clamp(6, 10) as usize;
            let cream_base = lerp_rgb([0.99, 0.96, 0.90], petal_color, 0.18);
            for tier in 0..3 {
                let (elev, lm, wm, cup, rec, aom) = match tier {
                    0 => (1.12_f32, 0.74, 0.56, 0.52, -0.18, 0.68),
                    1 => (0.72_f32, 0.88, 0.62, 0.38, -0.06, 0.84),
                    _ => (0.38_f32, 0.96, 0.64, 0.24, 0.08, 0.98),
                };
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + tier as f32 * (PI / cnt as f32);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = p_along.cross(tang).normalize_or(up);
                    emit_petal_blade(
                        origin + rad * (s * 0.16), p_along, tang, p_up,
                        s * lm, s * wm, cup, rec, 4,
                        cream_base, petal_color, smooth_n, smooth_w, base_ao * aom, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Sunflower => {
            // Flat matte Fibonacci seed plate ringed by warm golden pollen (ZERO glossy chocolate eyeball!) + staggered rays!
            emit_calyx_cup(origin, up, right, fwd, s * 0.54, s * 0.18, phase, wind_w, verts, idxs);
            let seed_dark = [0.16, 0.10, 0.05];
            let seed_ochre = [0.46, 0.30, 0.09];
            let pollen_gold = [0.84, 0.58, 0.10];
            // Flat wide pollen outer ring + flat dark seed disc
            emit_flower_disc(
                origin + up * (s * 0.02), up, right, fwd, s * 0.50, s * 0.03, 16,
                seed_ochre, pollen_gold, base_ao * 0.90, phase, wind_w, flutter_w, verts, idxs,
            );
            emit_flower_disc(
                origin + up * (s * 0.045), up, right, fwd, s * 0.38, s * 0.025, 14,
                seed_dark, seed_ochre, base_ao * 0.80, phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = petal_count.clamp(14, 22) as usize;
            let gold_base = lerp_rgb(petal_color, [0.84, 0.42, 0.02], 0.36);
            let gold_tip = lerp_rgb(petal_color, [1.0, 0.92, 0.24], 0.28);
            for ring in 0..2 {
                let elev_b = if ring == 0 { 0.12_f32 } else { -0.02_f32 };
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + ring as f32 * (PI / cnt as f32) + rng.signed() * 0.04;
                    let elev = elev_b + rng.signed() * 0.10;
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = p_along.cross(tang).normalize_or(up);
                    emit_petal_blade(
                        origin + rad * (s * 0.42), p_along, tang, p_up,
                        s * (0.56 + ring as f32 * 0.10 + rng.signed() * 0.06), s * 0.26, 0.08, 0.22 + rng.f32() * 0.12, 3,
                        gold_base, gold_tip, smooth_n, smooth_w, base_ao * 0.85, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Hydrangea => {
            // Optimized lush spherical mophead (16 full overlapping 4-bract florets -> halves polycount!)
            let florets = 16usize;
            let cluster_r = s * 0.56;
            let center = origin + up * (cluster_r * 0.65);
            let golden = 2.399_963_2_f32;
            for fi in 0..florets {
                let y = 1.0 - (fi as f32 + 0.5) / florets as f32 * 1.38;
                let r_ring = (1.0 - y * y).max(0.0).sqrt();
                let theta = rot0 + fi as f32 * golden;
                let dir = (right * (theta.cos() * r_ring) + fwd * (theta.sin() * r_ring) + up * y)
                    .normalize_or(up);
                let fpos = center + dir * (cluster_r * (0.88 + rng.f32() * 0.16));
                let (f_up, f_r, f_f) = safe_frame(dir, right);
                let shift = (fi as f32 / florets as f32 - 0.5) * 0.18;
                let fcol = [
                    (petal_color[0] + shift * 0.55).clamp(0.0, 1.0),
                    (petal_color[1] - shift * 0.20).clamp(0.0, 1.0),
                    (petal_color[2] + shift * 0.70).clamp(0.0, 1.0),
                ];
                let ftip = lerp_rgb(fcol, [0.96, 0.98, 1.0], 0.25);
                let fl_len = s * 0.29;
                let fl_wid = s * 0.28;
                let f_ao = (base_ao * (0.60 + 0.40 * (0.5 + 0.5 * dir.y))).clamp(0.42, 1.0);
                for p_i in 0..4 {
                    let pa = theta + p_i as f32 * (PI * 0.5);
                    let prad = f_r * pa.cos() + f_f * pa.sin();
                    let ptang = (-f_r * pa.sin() + f_f * pa.cos()).normalize_or(f_f);
                    let palong = (prad * 0.94 + f_up * 0.32).normalize_or(prad);
                    let pup = palong.cross(ptang).normalize_or(f_up);
                    emit_petal_blade(
                        fpos, palong, ptang, pup, fl_len, fl_wid, 0.18, 0.08, 2,
                        scale_rgb(fcol, 0.76), ftip, dir, 0.55, f_ao, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Tulip => {
            // Classic closed-goblet upright 6-petal chalice curving gracefully INWARD!
            emit_calyx_cup(origin, up, right, fwd, s * 0.16, s * 0.12, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.12), up, right, fwd, s * 0.11, s * 0.12, 6,
                [0.16, 0.12, 0.10], core_color, base_ao * 0.52, phase, wind_w, flutter_w, verts, idxs,
            );
            for whorl in 0..2 {
                let elev = if whorl == 0 { 1.18_f32 } else { 1.02_f32 };
                for k in 0..3 {
                    let a = rot0 + (k as f32 / 3.0) * TAU + whorl as f32 * (PI / 3.0);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(up);
                    let p_up = p_along.cross(tang).normalize_or(up);
                    emit_petal_blade(
                        origin + rad * (s * 0.06), p_along, tang, p_up,
                        s * 0.92, s * 0.58, 0.52, -0.24, 4,
                        lerp_rgb(deep_col, core_color, 0.18), bright_col,
                        smooth_n, smooth_w, base_ao * 0.65, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Wisteria => {
            // Tapered 3D hanging raceme (used when manually selecting 3D Wisteria style on Leaf/Vine)
            let tiers = 5usize;
            let raceme_len = s * 2.1;
            for ti in 0..tiers {
                let u = ti as f32 / (tiers - 1) as f32;
                let tpos = origin + up * (u * raceme_len);
                let tier_scale = (1.0 - u * 0.58).max(0.32);
                let cnt = if ti + 1 == tiers { 3 } else { 4 };
                let col_b = lerp_rgb(deep_col, bright_col, u * 0.50);
                let col_t = lerp_rgb(petal_color, [0.98, 0.95, 1.0], 0.25 + u * 0.35);
                for k in 0..cnt {
                    let a = rot0 + ti as f32 * 0.85 + (k as f32 / cnt as f32) * TAU;
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * 0.55 + up * 0.84).normalize_or(up);
                    let p_up = p_along.cross(tang).normalize_or(rad);
                    emit_petal_blade(
                        tpos + rad * (s * 0.08 * tier_scale), p_along, tang, p_up,
                        s * 0.56 * tier_scale, s * 0.42 * tier_scale, 0.26, 0.14, 2,
                        col_b, col_t, smooth_n, smooth_w, base_ao * (0.72 + 0.25 * u), phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Bell => {
            // Delicate nodding 5-lobed campanula / bluebell hanging along `up`
            emit_calyx_cup(origin, -up, right, fwd, s * 0.18, s * 0.14, phase, wind_w, verts, idxs);
            let cnt = 5usize;
            for k in 0..cnt {
                let a = rot0 + (k as f32 / cnt as f32) * TAU;
                let rad = right * a.cos() + fwd * a.sin();
                let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                let p_along = (up * 0.88 + rad * 0.46).normalize_or(up);
                let p_up = p_along.cross(tang).normalize_or(rad);
                emit_petal_blade(
                    origin + rad * (s * 0.05), p_along, tang, p_up,
                    s * 0.84, s * 0.44, 0.32, 0.28, 3,
                    deep_col, bright_col, smooth_n, smooth_w, base_ao * 0.72, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            emit_flower_disc(
                origin + up * (s * 0.38), up, right, fwd, s * 0.09, s * 0.12, 5,
                core_color, scale_rgb(core_color, 0.8), base_ao * 0.85, phase, wind_w, flutter_w, verts, idxs,
            );
        }
        FlowerStyle::Poppy => {
            // Papaver rhoeas: 5 wide paper-silky crumpled cupped vermilion petals + jet-black basal blotches + dark green-black seed capsule!
            emit_calyx_cup(origin, up, right, fwd, s * 0.16, s * 0.10, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.04), up, right, fwd, s * 0.20, s * 0.22, 8,
                [0.14, 0.20, 0.10], [0.06, 0.05, 0.06], base_ao * 0.70, phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = 5usize;
            let black_blotch = [0.08, 0.03, 0.05];
            for k in 0..cnt {
                let a = rot0 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.08;
                let rad = right * a.cos() + fwd * a.sin();
                let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                let elev = 0.56_f32 + (k % 2) as f32 * 0.14;
                let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                let p_up = p_along.cross(tang).normalize_or(up);
                emit_petal_blade(
                    origin + rad * (s * 0.08), p_along, tang, p_up,
                    s * 0.92, s * 0.84, 0.44, 0.10, 4,
                    black_blotch, petal_color, smooth_n, smooth_w, base_ao * 0.68, phase, wind_w, flutter_w, verts, idxs,
                );
            }
        }
        FlowerStyle::Orchid => {
            // True 3D sculpted deeply-cupped zygomorphic Phalaenopsis moth orchid (full 3D volume from EVERY angle!)
            let lip_col = lerp_rgb(core_color, [0.80, 0.12, 0.44], 0.58);
            let throat_gold = [0.96, 0.78, 0.18];
            let petal_shadow = lerp_rgb(petal_color, [0.86, 0.80, 0.88], 0.45);
            // 3 Outer Sepals cupped forward
            for &ang in &[PI * 0.5, -PI * 0.28, -PI * 0.72] {
                let rad = right * ang.cos() + fwd * ang.sin();
                let tang = (-right * ang.sin() + fwd * ang.cos()).normalize_or(fwd);
                let p_along = (rad * 0.82 + up * 0.56).normalize_or(rad);
                let p_up = p_along.cross(tang).normalize_or(up);
                emit_petal_blade(
                    origin, p_along, tang, p_up,
                    s * 0.88, s * 0.48, 0.34, 0.26, 3,
                    petal_shadow, bright_col, smooth_n, smooth_w, base_ao * 0.76, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // 2 Broad Cupped Moth-Wing Lateral Petals sweeping forward in 3D
            for &ang in &[0.16f32, PI - 0.16] {
                let rad = right * ang.cos() + fwd * ang.sin();
                let tang = (-right * ang.sin() + fwd * ang.cos()).normalize_or(fwd);
                let p_along = (rad * 0.78 + up * 0.62).normalize_or(rad);
                let p_up = p_along.cross(tang).normalize_or(up);
                emit_petal_blade(
                    origin + up * (s * 0.08), p_along, tang, p_up,
                    s * 0.96, s * 0.86, 0.42, 0.22, 4,
                    petal_shadow, bright_col, smooth_n, smooth_w, base_ao * 0.84, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // Prominent 3D Trilobed Hooded Labellum (Lip) projecting forward + golden spotted throat!
            let lip_along = (-fwd * 0.55 + up * 0.84).normalize_or(up);
            let lip_up = lip_along.cross(right).normalize_or(up);
            emit_petal_blade(
                origin + up * (s * 0.12), lip_along, right, lip_up,
                s * 0.62, s * 0.48, 0.72, 0.32, 3,
                throat_gold, lip_col, smooth_n, smooth_w, base_ao * 0.72, phase, wind_w, flutter_w, verts, idxs,
            );
            emit_flower_disc(
                origin + up * (s * 0.26), up, right, fwd, s * 0.14, s * 0.16, 6,
                throat_gold, lip_col, base_ao * 0.90, phase, wind_w, flutter_w, verts, idxs,
            );
        }
        FlowerStyle::LavenderSpike => {
            // Soft velvety tightly-stacked 8-whorl Lavandula spike tapering to a delicate pointed bud tip!
            let whorls = 8usize;
            let spike_h = s * 2.15;
            let calyx_col = [0.36, 0.34, 0.48];
            for wi in 0..whorls {
                let u = wi as f32 / (whorls - 1) as f32;
                let center = origin + up * (u * spike_h);
                let wr = (s * 0.30 * (1.0 - u * 0.62)).max(s * 0.09);
                let buds = if wi + 1 == whorls { 3 } else { 4 };
                for bi in 0..buds {
                    let a = rot0 + wi as f32 * 0.85 + (bi as f32 / buds as f32) * TAU;
                    let rad = right * a.cos() + fwd * a.sin();
                    let bpos = center + rad * (wr * 0.55);
                    let bud_axis = (rad * 0.44 + up * 0.90).normalize_or(up);
                    let (bu, br, bf) = safe_frame(bud_axis, right);
                    let bcol = lerp_rgb(petal_color, bright_col, u * 0.38 + rng.f32() * 0.22);
                    emit_flower_disc(
                        bpos, bu, br, bf, wr * 0.56, wr * 0.92, 5,
                        bcol, calyx_col, base_ao * (0.70 + 0.30 * u), phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        _ => {}
    }
}

fn build_primitive_or_custom(mg: &MeshGenerator) -> (Vec<Vertex>, Vec<u32>) {
    if mg.primitive == PrimitiveType::CustomObj {
        if let Some(ref path) = mg.custom_mesh_path {
            if let Ok(loaded) = load_obj_mesh(path) {
                if !loaded.1.is_empty() {
                    return loaded;
                }
            }
        }
    }
    if let Some(extra) = crate::botanical_meshes::build_extra_primitive(mg.primitive, mg.tint_color) {
        return extra;
    }
    let sides = mg.primitive_sides.clamp(3, 48) as usize;
    let segs = mg.primitive_segments.clamp(2, 48) as usize;
    match mg.primitive {
        PrimitiveType::Box => build_box_mesh(),
        PrimitiveType::Cylinder => build_cylinder_mesh(sides, false),
        PrimitiveType::Cone => build_cylinder_mesh(sides, true),
        PrimitiveType::Pumpkin => build_pumpkin_mesh(mg.tint_color),
        PrimitiveType::Tomato => build_tomato_mesh(mg.tint_color),
        PrimitiveType::CornEar => build_corn_ear_mesh(),
        PrimitiveType::BellPepper => build_bell_pepper_mesh(mg.tint_color),
        PrimitiveType::Strawberry => build_strawberry_mesh(),
        PrimitiveType::CabbageHead => build_cabbage_head_mesh(),
        PrimitiveType::AloeRosette => build_aloe_rosette_mesh(),
        PrimitiveType::CarrotRoot => build_carrot_root_mesh(),
        _ => build_sphere_mesh(sides, segs),
    }
}

/// Sculpted 10-ribbed Cucurbita pumpkin with recessed stem basin & curled woody green peduncle stalk!
fn build_pumpkin_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let sides = 20usize;
    let segs = 12usize;
    let orange_hi = tint;
    let orange_rib = scale_rgb(tint, 0.72);
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        let phi = v * PI;
        let sin_p = phi.sin();
        let cos_p = phi.cos();
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let theta = u * TAU;
            let rib = 1.0 + 0.11 * (theta * 10.0).cos() * sin_p.max(0.0).powf(0.8);
            let basin = if v < 0.22 { -0.14 * (1.0 - v / 0.22).powi(2) } else if v > 0.85 { 0.08 * ((v - 0.85) / 0.15).powi(2) } else { 0.0 };
            let r = 0.56 * sin_p * rib;
            let y = 0.42 + (0.42 * cos_p + basin);
            let p = Vec3::new(r * theta.cos(), y, r * theta.sin());
            let n = Vec3::new(
                sin_p * theta.cos() + 0.18 * (theta * 10.0).sin() * (-theta.sin()),
                cos_p * 1.25,
                sin_p * theta.sin() + 0.18 * (theta * 10.0).sin() * theta.cos(),
            ).normalize_or(Vec3::Y);
            let groove = 0.5 + 0.5 * (theta * 10.0).cos();
            let col = lerp_rgb(orange_rib, orange_hi, groove * 0.75 + (1.0 - v) * 0.25);
            let ao = (0.52 + 0.48 * (1.0 - v) * (0.75 + 0.25 * groove)).clamp(0.42, 1.0);
            verts.push(Vertex { pos: p.to_array(), normal: n.to_array(), uv: [u, v], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, ao] });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
    // Curled green peduncle stem emerging from the recessed basin
    let stem_nodes = vec![
        SpineNode { pos: Vec3::new(0.0, 0.72, 0.0), tangent: Vec3::Y, normal: Vec3::X, binormal: Vec3::Z, radius: 0.085, t: 0.0 },
        SpineNode { pos: Vec3::new(0.03, 0.88, 0.02), tangent: Vec3::new(0.25, 0.95, 0.18).normalize(), normal: Vec3::X, binormal: Vec3::Z, radius: 0.055, t: 0.5 },
        SpineNode { pos: Vec3::new(0.11, 0.99, 0.05), tangent: Vec3::new(0.55, 0.78, 0.25).normalize(), normal: Vec3::X, binormal: Vec3::Z, radius: 0.042, t: 1.0 },
    ];
    let mut rng = Rng::new(7);
    emit_tube_mesh(
        &stem_nodes, 6, 0, EndCapMode::Caped, true, 1.0, 1.0, 0.0, 0.0,
        0.35, 5.0, 0.4, 0.2, 5.0, &Curve::flare_base(), 0.0, 1.0, 0.0, 0.0,
        [0.24, 0.38, 0.14], 0.0, 0.0, &mut rng, &mut verts, &mut idxs,
    );
    (verts, idxs)
}

/// Glossy 5-lobed oblate Tomato fruit crowned with a 5-pointed star green sepal calyx (VRChat-lean ~130 tris)!
fn build_tomato_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let sides = 10usize;
    let segs = 6usize;
    let col_dark = scale_rgb(tint, 0.76);
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        let phi = v * PI;
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let theta = u * TAU;
            let lobe = 1.0 + 0.055 * (theta * 5.0).cos() * phi.sin();
            let dimple = if v < 0.20 { -0.10 * (1.0 - v / 0.20).powi(2) } else { 0.0 };
            let r = 0.52 * phi.sin() * lobe;
            let y = 0.44 * phi.cos() + dimple;
            let p = Vec3::new(r * theta.cos(), y, r * theta.sin());
            let n = Vec3::new(phi.sin() * theta.cos(), phi.cos() * 1.15, phi.sin() * theta.sin()).normalize_or(Vec3::Y);
            let col = lerp_rgb(col_dark, tint, (1.0 - v * 0.45).clamp(0.0, 1.0));
            verts.push(Vertex { pos: p.to_array(), normal: n.to_array(), uv: [u, v], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, 0.72 + 0.28 * (1.0 - v)] });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
    // 5-pointed star green sepal calyx on top
    for k in 0..5 {
        let a = (k as f32 / 5.0) * TAU;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let tang = Vec3::new(-a.sin(), 0.0, a.cos());
        let b = verts.len() as u32;
        let c0 = Vec3::new(0.0, 0.42, 0.0);
        let p1 = c0 + rad * 0.16 + tang * 0.07 + Vec3::Y * 0.04;
        let p2 = c0 + rad * 0.16 - tang * 0.07 + Vec3::Y * 0.04;
        let tip = c0 + rad * 0.34 - Vec3::Y * 0.03;
        for (pos, col) in [(c0, [0.18, 0.42, 0.14]), (p1, [0.24, 0.50, 0.16]), (p2, [0.24, 0.50, 0.16]), (tip, [0.30, 0.56, 0.20])] {
            verts.push(Vertex { pos: pos.to_array(), normal: [0.0, 1.0, 0.0], uv: [0.5, 0.5], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, 0.9] });
        }
        idxs.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
    }
    (verts, idxs)
}

/// Tapered golden Maize Corn Ear wrapped halfway in peeling green husk leaves!
fn build_corn_ear_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let sides = 12usize;
    let segs = 12usize;
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        let env = (v * PI).sin().max(0.0).powf(0.45) * (1.0 - 0.30 * v);
        let r_base = 0.26 * env.max(0.04);
        let y = (v - 0.5) * 1.15;
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let a = u * TAU;
            // Subtle kernel rows on upper exposed cob, smooth pale green husk on lower 45%
            let is_husk = v < 0.46;
            let bump = if is_husk { 1.06 } else { 1.0 + 0.05 * (v * 38.0).sin().abs() * (a * 10.0).cos().abs() };
            let r = r_base * bump;
            let p = Vec3::new(a.cos() * r, y, a.sin() * r);
            let n = Vec3::new(a.cos(), (0.5 - v) * 0.4, a.sin()).normalize_or(Vec3::X);
            let col = if is_husk {
                lerp_rgb([0.28, 0.52, 0.18], [0.50, 0.68, 0.28], v / 0.46)
            } else {
                let k_sh = 0.85 + 0.15 * (v * 38.0).sin().abs();
                scale_rgb([0.98, 0.80, 0.18], k_sh)
            };
            verts.push(Vertex { pos: p.to_array(), normal: n.to_array(), uv: [u, v], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, 0.72 + 0.28 * v] });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
    // 4 curved peeling pale-green husk leaves flaring gracefully outward around cob
    for k in 0..4 {
        let a = (k as f32 / 4.0) * TAU + 0.35;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let tang = Vec3::new(-a.sin(), 0.0, a.cos());
        let b = verts.len() as u32;
        for iv in 0..=3usize {
            let t = iv as f32 / 3.0;
            let hw = 0.14 * (1.0 - t * 0.72);
            let flare = 0.24 + t * t * 0.22;
            let y = -0.35 + t * 0.92;
            let col = lerp_rgb([0.30, 0.56, 0.20], [0.64, 0.76, 0.34], t);
            for sgn in [-1.0f32, 1.0] {
                let p = rad * flare + tang * (sgn * hw) + Vec3::Y * y;
                verts.push(Vertex { pos: p.to_array(), normal: rad.to_array(), uv: [0.5, t], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, 0.85] });
            }
        }
        for iv in 0..3u32 {
            let r0 = b + iv * 2;
            idxs.extend_from_slice(&[r0, r0 + 1, r0 + 3, r0, r0 + 3, r0 + 2]);
        }
    }
    (verts, idxs)
}

/// Glossy 4-lobed blocky Capsicum Bell Pepper with green stem!
fn build_bell_pepper_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let sides = 16usize;
    let segs = 10usize;
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        let phi = v * PI;
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let theta = u * TAU;
            let lobe = 1.0 + 0.14 * (theta * 4.0).cos() * phi.sin().max(0.0).powf(0.6);
            let barrel = (phi.sin().max(0.0).powf(0.58)) * (1.05 - 0.20 * v);
            let r = 0.44 * barrel * lobe;
            let y = 0.54 * phi.cos();
            let p = Vec3::new(r * theta.cos(), y, r * theta.sin());
            let n = Vec3::new(theta.cos(), phi.cos() * 0.8, theta.sin()).normalize_or(Vec3::Y);
            let col = lerp_rgb(scale_rgb(tint, 0.78), tint, 0.5 + 0.5 * (theta * 4.0).cos());
            verts.push(Vertex { pos: p.to_array(), normal: n.to_array(), uv: [u, v], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, 0.72 + 0.28 * (1.0 - v)] });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
    (verts, idxs)
}

/// Plump conical crimson Fragaria Strawberry with golden seed speckles & green leafy crown (~90 tris)!
fn build_strawberry_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let sides = 8usize;
    let segs = 5usize;
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32; // 0 = top shoulder, 1 = pointed tip
        let r = 0.44 * (v * PI).sin().max(0.0).powf(0.75) * (1.28 - 0.65 * v);
        let y = 0.48 - v * 0.96;
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let a = u * TAU;
            let p = Vec3::new(a.cos() * r, y, a.sin() * r);
            let n = Vec3::new(a.cos(), 0.35 - v * 0.7, a.sin()).normalize_or(Vec3::Y);
            let col = if v < 0.14 {
                [0.24, 0.52, 0.16]
            } else {
                let seed = if (ix + iy) % 2 == 0 { 0.92 } else { 1.0 };
                scale_rgb(lerp_rgb([0.94, 0.14, 0.16], [0.76, 0.06, 0.10], v), seed)
            };
            verts.push(Vertex { pos: p.to_array(), normal: n.to_array(), uv: [u, v], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, 0.72 + 0.28 * (1.0 - v)] });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
    (verts, idxs)
}

/// True 3D tightly imbricate Brassica Cabbage rosette head: 4 concentric cupped crinkled spiral leaf layers
/// completely wrapping the inner heart (ZERO bald billiard-ball core!) + dusty glaucous blue-green wrapper leaves!
fn build_cabbage_head_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    // 4 Concentric tightly-overlapping rounded spiral leaf layers wrapping seamlessly from crown heart outward
    let layers: [(usize, f32, f32, f32, f32, f32, f32, [f32; 3], [f32; 3], f32); 4] = [
        (4, 0.14, 0.62, 0.72, 1.30, 0.78, -0.46, [0.64, 0.80, 0.56], [0.78, 0.90, 0.66], 0.66),
        (5, 0.24, 0.78, 0.84, 1.04, 0.72, -0.36, [0.46, 0.68, 0.46], [0.66, 0.82, 0.56], 0.78),
        (6, 0.34, 0.94, 0.96, 0.72, 0.58, -0.18, [0.28, 0.52, 0.38], [0.48, 0.70, 0.50], 0.88),
        (7, 0.42, 1.12, 1.06, 0.34, 0.42, 0.08, [0.18, 0.42, 0.32], [0.36, 0.58, 0.44], 0.98),
    ];
    for (li, &(cnt, rad0, lm, wm, elev, cup, rec, c_base, c_tip, ao_l)) in layers.iter().enumerate() {
        for k in 0..cnt {
            let a = li as f32 * 0.68 + (k as f32 / cnt as f32) * TAU;
            let rad = Vec3::new(a.cos(), 0.0, a.sin());
            let tang = Vec3::new(-a.sin(), 0.0, a.cos());
            let p_along = (rad * elev.cos() + Vec3::Y * elev.sin()).normalize();
            let p_up = p_along.cross(tang).normalize_or(Vec3::Y);
            emit_petal_blade(
                Vec3::new(rad.x * rad0 * 0.38, 0.04 + li as f32 * 0.015, rad.z * rad0 * 0.38),
                p_along, tang, p_up, lm, wm, cup, rec, 4,
                c_base, c_tip, (rad * 0.5 + Vec3::Y * 0.5).normalize(), 0.35, ao_l * 0.65, 0.0, 0.05, 0.05,
                &mut verts, &mut idxs,
            );
        }
    }
    (verts, idxs)
}

/// True 3D fleshy Aloe vera succulent rosette built in exact golden-angle (137.508 deg) phyllotaxis!
/// Upright-curving plump triangular-section blades with distinct pale marginal saw-teeth & waxy mottling.
fn build_aloe_rosette_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let golden = 2.399_963_2_f32;
    let total = 16usize;
    for i in 0..total {
        let frac = i as f32 / (total - 1) as f32; // 0 = inner upright spear, 1 = outer arching succulent blade
        let ang = i as f32 * golden;
        let rad = Vec3::new(ang.cos(), 0.0, ang.sin());
        let tang = Vec3::new(-ang.sin(), 0.0, ang.cos());
        // Authentic upright Aloe vera cupping (NOT flat yucca splay!)
        let elev = (1.42 - frac * 0.72).clamp(0.58, 1.44);
        let blen = 0.62 + frac * 0.56;
        let bwid = 0.19 + frac * 0.10;
        let bthick = 0.095 + frac * 0.048;
        let segs = 7usize;
        let base_v = verts.len() as u32;
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let taper = (1.0 - t).powf(0.65).max(0.03);
            let tooth = if s > 0 && s < segs { 1.0 + 0.28 * ((s % 2) as f32) } else { 1.0 };
            let hw = bwid * 0.5 * taper * tooth;
            let th = bthick * taper;
            let curve_r = t * blen * elev.cos() + t * t * blen * 0.26 * frac;
            let curve_y = 0.06 + t * blen * elev.sin() - t * t * blen * 0.22 * frac;
            let center = rad * (0.04 + curve_r) + Vec3::Y * curve_y;
            let up_l = (Vec3::Y * elev.cos() - rad * elev.sin()).normalize_or(Vec3::Y);
            let col_body = lerp_rgb([0.24, 0.48, 0.30], [0.46, 0.66, 0.44], t * 0.65 + frac * 0.20);
            let col_tooth = [0.76, 0.84, 0.66];
            let ao = (0.48 + 0.52 * t * (0.65 + 0.35 * frac)).clamp(0.42, 1.0);
            // 4-point plump concave-top / convex-keel fleshy succulent cross-section!
            let ring_pts = [
                (center - tang * hw + up_l * (th * 0.25), (-tang * 0.8 + up_l * 0.6).normalize(), col_tooth),
                (center + up_l * (th * 0.05), up_l, col_body),
                (center + tang * hw + up_l * (th * 0.25), (tang * 0.8 + up_l * 0.6).normalize(), col_tooth),
                (center - up_l * th, -up_l, scale_rgb(col_body, 0.82)),
            ];
            for &(pos, n, col) in &ring_pts {
                verts.push(Vertex { pos: pos.to_array(), normal: n.to_array(), uv: [0.5, t], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, ao] });
            }
        }
        for s in 0..segs as u32 {
            let r0 = base_v + s * 4;
            let r1 = r0 + 4;
            for side in 0..4u32 {
                let n = (side + 1) % 4;
                idxs.extend_from_slice(&[r0 + side, r0 + n, r1 + n, r0 + side, r1 + n, r1 + side]);
            }
        }
    }
    (verts, idxs)
}

/// Tapered orange Daucus carota taproot crown emerging naturally from soil with green collar!
fn build_carrot_root_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let sides = 12usize;
    let segs = 8usize;
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32; // 0 = green top crown, 1 = pointed taproot tip
        let r = if v < 0.10 { 0.28 * (v / 0.10).max(0.0).sqrt().max(0.15) } else { 0.28 * (1.0 - (v - 0.10) / 0.90).max(0.0).powf(0.75).max(0.02) };
        let y = 0.22 - v * 0.72;
        let ring_groove = 1.0 - 0.03 * (v * 26.0).sin().abs();
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let a = u * TAU;
            let p = Vec3::new(a.cos() * r * ring_groove, y, a.sin() * r * ring_groove);
            let n = Vec3::new(a.cos(), if v < 0.10 { 0.75 } else { -0.22 }, a.sin()).normalize_or(Vec3::Y);
            let col = if v < 0.14 {
                lerp_rgb([0.34, 0.56, 0.18], [0.92, 0.44, 0.08], v / 0.14)
            } else {
                lerp_rgb([0.96, 0.46, 0.08], [0.82, 0.30, 0.05], v)
            };
            verts.push(Vertex { pos: p.to_array(), normal: n.to_array(), uv: [u, v], color: [col[0], col[1], col[2], 1.0], wind: [0.0, 0.0, 0.0, (0.95 - v * 0.45).clamp(0.45, 1.0)] });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
    (verts, idxs)
}

fn build_sphere_mesh(sides: usize, segs: usize) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity((segs + 1) * (sides + 1));
    let mut idxs = Vec::with_capacity(segs * sides * 6);
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        let phi = v * PI;
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let theta = u * TAU;
            let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            verts.push(Vertex {
                pos: (n * 0.5).to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [1.0; 4],
                wind: [0.0, 0.0, 0.0, 1.0],
            });
        }
    }
    let stride = (sides + 1) as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = iy * stride + ix;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            idxs.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    (verts, idxs)
}

fn build_cylinder_mesh(sides: usize, cone: bool) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let r_top = if cone { 0.001 } else { 0.5 };
    for iy in 0..=1 {
        let y = if iy == 0 { -0.5 } else { 0.5 };
        let r = if iy == 0 { 0.5 } else { r_top };
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let a = u * TAU;
            let n = Vec3::new(a.cos(), if cone { 0.45 } else { 0.0 }, a.sin()).normalize_or(Vec3::X);
            verts.push(Vertex {
                pos: [a.cos() * r, y, a.sin() * r],
                normal: n.to_array(),
                uv: [u, iy as f32],
                color: [1.0; 4],
                wind: [0.0, 0.0, 0.0, 1.0],
            });
        }
    }
    let stride = (sides + 1) as u32;
    for ix in 0..sides as u32 {
        let a = ix;
        let b = ix + 1;
        let c = stride + ix + 1;
        let d = stride + ix;
        idxs.extend_from_slice(&[a, b, c, a, c, d]);
    }
    (verts, idxs)
}

fn build_box_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-0.5, -0.5, 0.5], [0.5, -0.5, 0.5], [0.5, 0.5, 0.5], [-0.5, 0.5, 0.5]]),
        ([0.0, 0.0, -1.0], [[0.5, -0.5, -0.5], [-0.5, -0.5, -0.5], [-0.5, 0.5, -0.5], [0.5, 0.5, -0.5]]),
        ([1.0, 0.0, 0.0], [[0.5, -0.5, 0.5], [0.5, -0.5, -0.5], [0.5, 0.5, -0.5], [0.5, 0.5, 0.5]]),
        ([-1.0, 0.0, 0.0], [[-0.5, -0.5, -0.5], [-0.5, -0.5, 0.5], [-0.5, 0.5, 0.5], [-0.5, 0.5, -0.5]]),
        ([0.0, 1.0, 0.0], [[-0.5, 0.5, 0.5], [0.5, 0.5, 0.5], [0.5, 0.5, -0.5], [-0.5, 0.5, -0.5]]),
        ([0.0, -1.0, 0.0], [[-0.5, -0.5, -0.5], [0.5, -0.5, -0.5], [0.5, -0.5, 0.5], [-0.5, -0.5, 0.5]]),
    ];
    let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut verts = Vec::with_capacity(24);
    let mut idxs = Vec::with_capacity(36);
    for (n, corners) in faces {
        let base = verts.len() as u32;
        for i in 0..4 {
            verts.push(Vertex {
                pos: corners[i],
                normal: n,
                uv: uvs[i],
                color: [1.0; 4],
                wind: [0.0, 0.0, 0.0, 1.0],
            });
        }
        idxs.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (verts, idxs)
}

pub fn load_obj_mesh(path: &str) -> Result<(Vec<Vertex>, Vec<u32>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Failed reading OBJ '{path}': {e}"))?;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut verts: Vec<Vertex> = Vec::new();
    let mut idxs: Vec<u32> = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("v ") {
            let p: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if p.len() >= 3 {
                positions.push([p[0], p[1], p[2]]);
            }
        } else if let Some(rest) = line.strip_prefix("vn ") {
            let p: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if p.len() >= 3 {
                normals.push([p[0], p[1], p[2]]);
            }
        } else if let Some(rest) = line.strip_prefix("vt ") {
            let p: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if p.len() >= 2 {
                uvs.push([p[0], p[1]]);
            }
        } else if let Some(rest) = line.strip_prefix("f ") {
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if tokens.len() < 3 {
                continue;
            }
            let mut face_indices = Vec::with_capacity(tokens.len());
            for tok in tokens {
                let parts: Vec<&str> = tok.split('/').collect();
                let vi = parts.first().and_then(|s| s.parse::<isize>().ok()).unwrap_or(1);
                let ti = parts.get(1).and_then(|s| s.parse::<isize>().ok()).unwrap_or(0);
                let ni = parts.get(2).and_then(|s| s.parse::<isize>().ok()).unwrap_or(0);
                let pi = if vi < 0 { (positions.len() as isize + vi) as usize } else { (vi - 1).max(0) as usize };
                let pos = *positions.get(pi).unwrap_or(&[0.0, 0.0, 0.0]);
                let uv = if ti != 0 {
                    let ui = if ti < 0 { (uvs.len() as isize + ti) as usize } else { (ti - 1).max(0) as usize };
                    *uvs.get(ui).unwrap_or(&[0.0, 0.0])
                } else {
                    [0.0, 0.0]
                };
                let norm = if ni != 0 {
                    let n_i = if ni < 0 { (normals.len() as isize + ni) as usize } else { (ni - 1).max(0) as usize };
                    *normals.get(n_i).unwrap_or(&[0.0, 1.0, 0.0])
                } else {
                    [0.0, 1.0, 0.0]
                };
                let idx = verts.len() as u32;
                verts.push(Vertex {
                    pos,
                    normal: norm,
                    uv,
                    color: [1.0; 4],
                    wind: [0.0, 0.0, 0.0, 1.0],
                });
                face_indices.push(idx);
            }
            for k in 1..(face_indices.len() - 1) {
                idxs.extend_from_slice(&[face_indices[0], face_indices[k], face_indices[k + 1]]);
            }
        }
    }
    Ok((verts, idxs))
}

#[allow(dead_code)]
fn _unused_imports_check(_: Mat3, _: Vec2) {}
