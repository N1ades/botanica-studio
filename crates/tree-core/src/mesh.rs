//! High-performance, zero-NaN procedural 3D tree geometry builder (<1ms typical rebuild).

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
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
fn safe_frame(tangent: Vec3, prev_normal: Vec3) -> (Vec3, Vec3, Vec3) {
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
            if trunk.position_randomize > 0.0 && trunk.count > 1 {
                let spread = trunk.position_randomize * 0.015 * unit_m * 10.0;
                let ang = (c as f32 / trunk.count as f32) * TAU + rng.signed() * 0.5;
                let dist = rng.range(0.25, 1.0) * spread;
                origin.x += ang.cos() * dist;
                origin.z += ang.sin() * dist;
            }

            let bend_deg = rng.range(trunk.bend_min, trunk.bend_max);
            let turn_deg = rng.range(trunk.turn_min, trunk.turn_max);
            let twist_deg = rng.range(trunk.twist_min, trunk.twist_max);
            let phase = rng.f32();

            let spine = build_trunk_spine(
                ti,
                origin,
                Vec3::Y,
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

    // Estimate canopy center for Tree-mode smooth leaf normals
    let canopy_center = {
        let mut sum = Vec3::ZERO;
        let mut n = 0usize;
        for s in branch_spines.iter().chain(trunk_spines.iter()) {
            if let Some(last) = s.nodes.last() {
                sum += last.pos;
                n += 1;
            }
        }
        if n > 0 { sum / n as f32 } else { Vec3::Y }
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
            let smooth_n = match leaf.smoothing_orientation {
                SmoothingOrientation::Tree => crown_n,
                SmoothingOrientation::Branch => (origin - host.nodes[0].pos).normalize_or(Vec3::Y),
                SmoothingOrientation::Leaf => if me.leaf_normal_transfer > 0.01 { crown_n } else { up },
            };
            let smooth_w = (leaf.smoothing / 100.0).max(me.leaf_normal_transfer).clamp(0.0, 1.0);
            let frame_x = rng.usize_range(leaf.frames_x.max(1) as usize) as f32;
            let frame_y = rng.usize_range(leaf.frames_y.max(1) as usize) as f32;

            if is_3d_flower {
                let flower_size = 0.5 * (l_len + l_wid);
                // Orient 3D blooms outward / slightly upward (or hanging down for Wisteria/Bell)
                let bloom_axis = match leaf.flower_style {
                    FlowerStyle::Wisteria => Vec3::NEG_Y,
                    FlowerStyle::Bell => (fwd * 0.45 - Vec3::Y * 0.85).normalize_or(Vec3::NEG_Y),
                    FlowerStyle::Lotus | FlowerStyle::Tulip => (Vec3::Y * 0.85 + fwd * 0.35).normalize_or(Vec3::Y),
                    FlowerStyle::Sunflower => (fwd * 0.72 + Vec3::Y * 0.42).normalize_or(Vec3::Y),
                    _ => (fwd * 0.55 + Vec3::Y * 0.65).normalize_or(Vec3::Y),
                };
                let (b_up, b_right, b_fwd) = safe_frame(bloom_axis, right);
                emit_flower_3d(
                    origin,
                    b_up,
                    b_right,
                    b_fwd,
                    flower_size,
                    leaf.flower_style,
                    leaf.flower_petals,
                    tint,
                    leaf.flower_core_color,
                    smooth_n,
                    smooth_w * 0.38,
                    host.phase,
                    leaf.wind_strength / 100.0,
                    leaf.flutter_strength / 100.0,
                    &mut rng,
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
            submeshes.push(SubMesh {
                name: leaf.name.clone(),
                kind: PartKind::Leaf,
                generator_index: li,
                vertices: verts,
                indices: idxs,
                base_color: if is_3d_flower { [1.0, 1.0, 1.0] } else { leaf.color_tint },
                texture_diffuse: if is_3d_flower { None } else { leaf.texture.diffuse.clone() },
                texture_normal: if is_3d_flower { None } else { leaf.texture.normal.clone() },
                texture_roughness: if is_3d_flower { None } else { leaf.texture.roughness.clone() },
                texture_translucency: if is_3d_flower { None } else { leaf.texture.translucency.clone() },
                alpha_test: if is_3d_flower { false } else { leaf.alpha_test },
                double_sided: if is_3d_flower { true } else { leaf.back_faces != BackFaceMode::SingleSided },
                uv2: Vec::new(),
                bent_normals: Vec::new(),
            });
        }
    }

    // ------------------------------------------------------------------
    // 3B. VINES / IVY / LIANAS / HANGING MOSS / WISTERIA / GROUND CREEPERS
    // ------------------------------------------------------------------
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
                    let turns = vine.helix_turns * rng.range(0.75, 1.20);
                    let end_t = (s_min + (s_max - s_min) * rng.range(0.72, 1.0)).clamp(s_min + 0.05, 1.0);
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let wobble = (u * 11.0 + phase * TAU).sin() * (vine.crinkliness / 100.0) * 0.55;
                        let ang = theta0 + spin_sign * u * turns * TAU + wobble;
                        if let Some(host) = host_opt {
                            let th = s_min + (end_t - s_min) * u;
                            let an = host.sample(th);
                            let radial = (an.normal * ang.cos() + an.binormal * ang.sin()).normalize_or(Vec3::X);
                            let r_dist = an.radius + hug_off + base_rad * (1.0 - 0.55 * u)
                                + (u * 17.0 + phase * 12.0).cos() * (vine.crinkliness / 100.0) * 0.015;
                            let mut p = an.pos + radial * r_dist;
                            if !sc.obstacles.is_empty() {
                                p += obstacle_repel(p, &sc.obstacles) * 0.15;
                            }
                            pts.push(p);
                            out_dirs.push(radial);
                        } else {
                            // Standalone coiled vine trellis
                            let h = vine.length_m.max(0.5);
                            let rr = (0.16 + 0.06 * (1.0 - u)) + hug_off;
                            let radial = Vec3::new(ang.cos(), 0.0, ang.sin());
                            pts.push(Vec3::new(radial.x * rr, u * h, radial.z * rr));
                            out_dirs.push(radial);
                        }
                    }
                }
                VineMode::HangingCurtain => {
                    let has_branches = !branch_spines.is_empty();
                    let origin = if has_branches {
                        let host = &branch_spines[c % branch_spines.len()];
                        let t = rng.range(s_min, s_max);
                        let an = host.sample(t);
                        an.pos - Vec3::Y * (an.radius + hug_off * 0.5)
                    } else if !trunk_spines.is_empty() && trunk_spines[0].nodes.last().map(|n| n.pos.y).unwrap_or(0.0) > 0.6 {
                        let host = &trunk_spines[c % trunk_spines.len()];
                        let t = rng.range(s_min.max(0.45), s_max);
                        let an = host.sample(t);
                        let ang = (c as f32 / vine.count.max(1) as f32) * TAU + rng.signed() * 0.35;
                        an.pos + Vec3::new(ang.cos(), 0.0, ang.sin()) * (an.radius + 0.22 + rng.f32() * 0.45)
                    } else {
                        // Standalone hanging planter / pergola cascade
                        let ang = (c as f32 / vine.count.max(1) as f32) * TAU + rng.signed() * 0.25;
                        let rad = 0.26 + rng.f32() * 0.52;
                        let top_y = (vine.length_m + 0.35).clamp(1.2, 4.5);
                        Vec3::new(ang.cos() * rad, top_y + rng.signed() * 0.12, ang.sin() * rad)
                    };
                    let max_drop = (origin.y - 0.08).max(0.25);
                    let strand_len = (vine.length_m * rng.range(0.52, 1.12)).min(max_drop);
                    let sway_ang = rng.f32() * TAU;
                    let sway_dir = Vec3::new(sway_ang.cos(), 0.0, sway_ang.sin());
                    let sway_perp = Vec3::new(-sway_ang.sin(), 0.0, sway_ang.cos());
                    let crk = (vine.crinkliness / 100.0) * 0.14;
                    let sag_drift = vine.sag * 0.22;
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let wave1 = (u * PI * 2.2 + phase * TAU).sin() * crk * (0.25 + u * 0.75);
                        let wave2 = (u * PI * 3.5 + phase * 9.0).cos() * crk * 0.55 * u;
                        let drift = sway_dir * (sag_drift * u * u + wave1) + sway_perp * wave2;
                        let mut p = origin + drift - Vec3::Y * (u * strand_len);
                        if !sc.obstacles.is_empty() {
                            p += obstacle_repel(p, &sc.obstacles) * 0.15;
                        }
                        let out_h = Vec3::new(p.x, 0.0, p.z).normalize_or(sway_dir);
                        pts.push(p);
                        out_dirs.push(out_h);
                    }
                }
                VineMode::CatenaryBridge => {
                    let (a_pos, b_pos) = if branch_spines.len() >= 2 {
                        let i_a = c % branch_spines.len();
                        let i_b = (i_a + 1 + rng.usize_range((branch_spines.len() - 1).max(1))) % branch_spines.len();
                        let an_a = branch_spines[i_a].sample(rng.range(s_min, s_max));
                        let an_b = branch_spines[i_b].sample(rng.range(s_min, s_max));
                        (an_a.pos, an_b.pos)
                    } else if !trunk_spines.is_empty() && !branch_spines.is_empty() {
                        let an_a = trunk_spines[0].sample(rng.range(s_min, s_max));
                        let an_b = branch_spines[c % branch_spines.len()].sample(rng.range(0.35, 0.95));
                        (an_a.pos, an_b.pos)
                    } else {
                        // Standalone draped festoon arch
                        let ang = (c as f32 / vine.count.max(1) as f32) * TAU;
                        let span = vine.length_m.max(1.2) * 0.5;
                        let h = 1.6 + rng.f32() * 0.9;
                        (
                            Vec3::new(ang.cos() * span, h, ang.sin() * span),
                            Vec3::new((ang + 2.1).cos() * span, h * rng.range(0.75, 1.15), (ang + 2.1).sin() * span),
                        )
                    };
                    let chord = a_pos.distance(b_pos).max(0.2);
                    let sag_depth = chord * vine.sag.clamp(0.06, 1.35) * rng.range(0.75, 1.25);
                    let crk = (vine.crinkliness / 100.0) * 0.10 * chord.min(2.5);
                    let side = (b_pos - a_pos).cross(Vec3::Y).normalize_or(Vec3::X);
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let cat = 4.0 * u * (1.0 - u);
                        let sway = (u * PI * 3.0 + phase * TAU).sin() * crk * cat;
                        let mut p = a_pos.lerp(b_pos, u) - Vec3::Y * (sag_depth * cat) + side * sway;
                        if !sc.obstacles.is_empty() {
                            p += obstacle_repel(p, &sc.obstacles) * 0.2;
                        }
                        p.y = p.y.max(0.10);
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
                    let mut heading = (c as f32 / vine.count.max(1) as f32) * TAU + rng.signed() * 0.45;
                    let strand_len = vine.length_m.max(0.5) * rng.range(0.62, 1.18);
                    let step = strand_len / v_segs as f32;
                    let mut cur = Vec3::new(
                        base_anchor.x + heading.cos() * (0.06 + hug_off),
                        0.03 + base_rad,
                        base_anchor.z + heading.sin() * (0.06 + hug_off),
                    );
                    let crk = (vine.crinkliness / 100.0) * 0.55;
                    for i in 0..=v_segs {
                        let u = i as f32 / v_segs as f32;
                        let mut p = cur;
                        // Climb up and over any obstacle boxes placed in the scene!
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
                        p.y += (u * PI * 4.0 + phase * TAU).sin().abs() * 0.025 * (1.0 - 0.4 * u);
                        pts.push(p);
                        out_dirs.push(climb_n);
                        heading += rng.signed() * crk + (u * 5.0 + phase * TAU).sin() * crk * 0.25;
                        cur.x += heading.cos() * step;
                        cur.z += heading.sin() * step;
                    }
                }
            }

            if pts.len() < 2 {
                continue;
            }
            // Convert points into smooth SpineNodes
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
                    VineMode::CatenaryBridge => 0.72 + 0.28 * (1.0 - (t * 2.0 - 1.0).abs()),
                    _ => 1.0 - 0.72 * t,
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

            // Vine Foliage Cards
            let n_leaves = (vine.leaves_per_vine as f32 * leaf_keep).round() as usize;
            for lk in 0..n_leaves {
                let frac = (lk as f32 + 0.5) / n_leaves.max(1) as f32;
                let u = (0.04 + frac * 0.92 + rng.signed() * 0.025).clamp(0.02, 0.98);
                let an = v_spine.sample(u);
                let idx_hint = ((u * (out_dirs.len() - 1) as f32).round() as usize).min(out_dirs.len() - 1);
                let out_n = out_dirs[idx_hint];
                let side_sign = if lk % 2 == 0 { 1.0 } else { -1.0 };
                let lat = an.tangent.cross(out_n).normalize_or(an.normal);

                let fwd = match vine.mode {
                    VineMode::HangingCurtain => {
                        (out_n * 0.55 + lat * (side_sign * 0.52) - Vec3::Y * 0.45).normalize_or(Vec3::NEG_Y)
                    }
                    VineMode::GroundCreeper => {
                        (lat * (side_sign * 0.72) + an.tangent * 0.35 + Vec3::Y * 0.45).normalize_or(Vec3::Y)
                    }
                    _ => {
                        (out_n * 0.72 + lat * (side_sign * 0.52) + an.tangent * 0.20 + Vec3::Y * 0.15).normalize_or(out_n)
                    }
                };
                let (_, l_right, l_up) = safe_frame(fwd, out_n);
                let sz_scale = (0.68 + 0.45 * (1.0 - (u - 0.35).abs()).clamp(0.0, 1.0)) * rng.range(0.82, 1.18);
                let ll = vine.leaf_size_m * sz_scale;
                let lw = vine.leaf_size_m * 0.88 * sz_scale;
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
                let smooth_n = (out_n * 0.65 + Vec3::Y * 0.35).normalize_or(Vec3::Y);
                emit_simple_leaf_card(
                    an.pos + out_n * (an.radius * 0.85),
                    fwd,
                    l_right,
                    l_up,
                    ll,
                    lw,
                    22.0_f32.to_radians(),
                    16.0_f32.to_radians(),
                    lcol,
                    smooth_n,
                    0.50,
                    phase,
                    wind_w,
                    (wind_w * 1.15).clamp(0.0, 1.0),
                    &mut vleaf_verts,
                    &mut vleaf_idxs,
                );
                stats.actual_leaves += 1;
            }

            // Vine Flowers (3D Corollas or Textured Flower Raceme Cards)
            let n_flw = (vine.flowers_per_vine as f32 * leaf_keep).round() as usize;
            let vine_flw_3d = vine.flower_style != FlowerStyle::Card;
            for fk in 0..n_flw {
                let frac = (fk as f32 + 0.5) / n_flw.max(1) as f32;
                let u = (0.10 + frac * 0.85 + rng.signed() * 0.03).clamp(0.05, 0.97);
                let an = v_spine.sample(u);
                let idx_hint = ((u * (out_dirs.len() - 1) as f32).round() as usize).min(out_dirs.len() - 1);
                let out_n = out_dirs[idx_hint];
                let jitter = 1.0 + rng.signed() * 0.10;
                let fcol = [
                    (vine.flower_color[0] * jitter).clamp(0.0, 1.0),
                    (vine.flower_color[1] * jitter).clamp(0.0, 1.0),
                    (vine.flower_color[2] * jitter).clamp(0.0, 1.0),
                ];
                let fsize = vine.flower_size_m * rng.range(0.78, 1.18) * (1.0 - 0.28 * u);
                let forigin = an.pos + out_n * (an.radius + 0.015);
                if vine_flw_3d {
                    let axis = match vine.flower_style {
                        FlowerStyle::Wisteria => Vec3::NEG_Y,
                        FlowerStyle::Bell => (out_n * 0.45 - Vec3::Y * 0.85).normalize_or(Vec3::NEG_Y),
                        _ => (out_n * 0.72 + Vec3::Y * 0.55).normalize_or(Vec3::Y),
                    };
                    let (b_up, b_right, b_fwd) = safe_frame(axis, an.normal);
                    emit_flower_3d(
                        forigin,
                        b_up,
                        b_right,
                        b_fwd,
                        fsize,
                        vine.flower_style,
                        7,
                        fcol,
                        [0.98, 0.78, 0.16],
                        out_n,
                        0.32,
                        phase,
                        wind_w,
                        (wind_w * 1.1).clamp(0.0, 1.0),
                        &mut rng,
                        &mut vflw_verts,
                        &mut vflw_idxs,
                    );
                } else if vine.flower_texture.diffuse.is_some() {
                    let fwd = (out_n * 0.6 - Vec3::Y * 0.7).normalize_or(Vec3::NEG_Y);
                    let (_, f_r, f_u) = safe_frame(fwd, out_n);
                    emit_simple_leaf_card(
                        forigin,
                        fwd,
                        f_r,
                        f_u,
                        fsize * 1.4,
                        fsize,
                        14.0_f32.to_radians(),
                        12.0_f32.to_radians(),
                        fcol,
                        out_n,
                        0.45,
                        phase,
                        wind_w,
                        (wind_w * 1.15).clamp(0.0, 1.0),
                        &mut vflw_verts,
                        &mut vflw_idxs,
                    );
                }
                stats.actual_leaves += 1;
            }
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
            stats.leaf_triangles += vflw_idxs.len() / 3;
            submeshes.push(SubMesh {
                name: format!("{} (Blooms)", vine.name),
                kind: PartKind::Leaf,
                generator_index: vi,
                vertices: vflw_verts,
                indices: vflw_idxs,
                base_color: if vine_flw_3d { [1.0, 1.0, 1.0] } else { vine.flower_color },
                texture_diffuse: if vine_flw_3d { None } else { vine.flower_texture.diffuse.clone() },
                texture_normal: if vine_flw_3d { None } else { vine.flower_texture.normal.clone() },
                texture_roughness: if vine_flw_3d { None } else { vine.flower_texture.roughness.clone() },
                texture_translucency: if vine_flw_3d { None } else { vine.flower_texture.translucency.clone() },
                alpha_test: !vine_flw_3d,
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
                if branch_spines.is_empty() { trunk_spines.iter().collect() } else { branch_spines.iter().collect() }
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

        for k in 0..mg.count as usize {
            let host = host_spines[k % host_spines.len()];
            let anchor = host.sample(rng.range(pmin, pmax));
            let s = (mg.scale / 100.0) * (g.global_tree_scale / 1000.0) * 0.25;
            let scale_v = Vec3::new(
                s * (mg.size_xyz[0] / 25.0),
                s * (mg.size_xyz[1] / 25.0),
                s * (mg.size_xyz[2] / 25.0),
            );
            let rot = Quat::from_euler(
                EulerRot::YXZ,
                (mg.yaw + rng.signed() * 180.0).to_radians(),
                mg.pitch.to_radians(),
                mg.roll.to_radians(),
            );
            let pos = anchor.pos
                + Vec3::new(mg.offset_xyz[0], mg.offset_xyz[1], mg.offset_xyz[2]) * unit_m;

            let base_idx = verts.len() as u32;
            for pv in &proto_v {
                let wp = pos + rot * (Vec3::from_array(pv.pos) * scale_v);
                let wn = (rot * Vec3::from_array(pv.normal)).normalize_or(Vec3::Y);
                verts.push(Vertex {
                    pos: wp.to_array(),
                    normal: wn.to_array(),
                    uv: pv.uv,
                    color: [mg.tint_color[0], mg.tint_color[1], mg.tint_color[2], 1.0],
                    wind: [host.phase, mg.wind_strength / 100.0, mg.flutter_strength / 100.0, 1.0],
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
    stats.build_time_us = t_start.elapsed().as_micros() as u64;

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

            verts.push(Vertex {
                pos: p.to_array(),
                normal: local_n.to_array(),
                uv: [u_coord, v_coord],
                color: [bark_color[0], bark_color[1], bark_color[2], 1.0],
                wind: [phase, node.t * wind_weight, 0.0, 1.0],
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
                    1.0,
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
                wind: [phase, wind_w, (v * flutter_w).clamp(0.0, 1.0), 1.0],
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
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        (a[0] + (b[0] - a[0]) * t).clamp(0.0, 1.0),
        (a[1] + (b[1] - a[1]) * t).clamp(0.0, 1.0),
        (a[2] + (b[2] - a[2]) * t).clamp(0.0, 1.0),
    ]
}

#[inline]
fn scale_rgb(c: [f32; 3], k: f32) -> [f32; 3] {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0)]
}

/// Sculpted 3D botanical petal blade with ovate width profile, cross-cupping, longitudinal arch/recurve,
/// and natural base-to-tip vertex color gradient.
#[allow(clippy::too_many_arguments)]
fn emit_petal_blade(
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
        // Soft rounded botanical petal silhouette: narrow claw, plump rounded belly, velvety apex
        let w_prof = if iv == 0 {
            0.22
        } else if iv == seg_v {
            0.26
        } else {
            ((v * PI).sin().powf(0.42)).max(0.28)
        };
        let arch = v * (1.0 - v) * len * 0.24 - v * v * v * len * recurve;
        let col = lerp_rgb(base_col, tip_col, v.powf(0.75));
        for iu in 0..=2usize {
            let u = iu as f32 * 0.5;
            let cx = (u - 0.5) * 2.0; // -1, 0, +1
            let x_off = cx * (wid * 0.5) * w_prof;
            let cup_z = (cx * cx) * wid * cup * w_prof;
            let p = origin + along_dir * (v * len) + side_dir * x_off + up_dir * (arch + cup_z);
            let local_n = (up_dir - side_dir * (cx * cup * 1.4) + along_dir * (v * recurve * 0.6))
                .normalize_or(up_dir);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (v * flutter_w).clamp(0.0, 1.0), 1.0],
            });
        }
    }
    for iv in 0..seg_v as u32 {
        let r0 = base_v + iv * 3;
        let r1 = r0 + 3;
        idxs.extend_from_slice(&[
            r0, r0 + 1, r1 + 1, r0, r1 + 1, r1,
            r0 + 1, r0 + 2, r1 + 2, r0 + 1, r1 + 2, r1 + 1,
        ]);
    }
}

/// Domed 3D stamen/seed cushion used at the heart of Daisies, Sunflowers, Roses, and Lotuses.
#[allow(clippy::too_many_arguments)]
fn emit_flower_disc(
    center: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    radius: f32,
    dome_h: f32,
    sides: usize,
    center_col: [f32; 3],
    rim_col: [f32; 3],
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
        wind: [phase, wind_w, flutter_w * 0.35, 1.0],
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
            uv: [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()],
            color: [rim_col[0], rim_col[1], rim_col[2], 1.0],
            wind: [phase, wind_w, flutter_w * 0.45, 1.0],
        });
    }
    for i in 0..sides as u32 {
        let next = (i + 1) % sides as u32;
        idxs.extend_from_slice(&[apex_idx, ring0 + i, ring0 + next]);
    }
}

/// Small green sepal calyx cup underneath 3D blooms.
#[allow(clippy::too_many_arguments)]
fn emit_calyx_cup(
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
    let base_col = [0.22, 0.44, 0.18];
    let tip_col = [0.30, 0.54, 0.22];
    let bot_idx = verts.len() as u32;
    verts.push(Vertex {
        pos: (origin - up * depth).to_array(),
        normal: (-up).to_array(),
        uv: [0.5, 0.0],
        color: [base_col[0], base_col[1], base_col[2], 1.0],
        wind: [phase, wind_w, 0.1, 1.0],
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
            uv: [i as f32 / sides as f32, 1.0],
            color: [tip_col[0], tip_col[1], tip_col[2], 1.0],
            wind: [phase, wind_w, 0.2, 1.0],
        });
    }
    for i in 0..sides as u32 {
        let next = (i + 1) % sides as u32;
        idxs.extend_from_slice(&[bot_idx, ring + next, ring + i]);
    }
}

/// True 3D multi-petal botanical flower corolla generator supporting 9 sculpted species styles:
/// Rose, Lily, Daisy, Lotus, Sunflower, Hydrangea, Tulip, Wisteria, and Bell.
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
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    rng: &mut Rng,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    // Interpret `size` as overall bloom diameter so 3D corollas match leaf card scale naturally
    let s = (size * 0.56).clamp(0.022, 0.85);
    let rot0 = rng.f32() * TAU;
    let deep_col = scale_rgb(petal_color, 0.70);
    let bright_col = lerp_rgb(petal_color, [1.0, 0.98, 0.96], 0.26);

    match style {
        FlowerStyle::Card => {}
        FlowerStyle::Rose => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.28, s * 0.22, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.08), up, right, fwd, s * 0.14, s * 0.12, 6,
                core_color, deep_col, phase, wind_w, flutter_w, verts, idxs,
            );
            let outer_n = petal_count.clamp(5, 14) as usize;
            let tiers: [(usize, f32, f32, f32, f32, f32, f32); 3] = [
                // (count, elev_rad, len_mul, wid_mul, cup, recurve, y_off)
                (4, 1.18, 0.44, 0.42, 0.48, -0.05, 0.06),
                ((outer_n * 2 / 3).max(5), 0.78, 0.64, 0.52, 0.36, 0.06, 0.04),
                (outer_n, 0.36, 0.80, 0.56, 0.24, 0.22, 0.01),
            ];
            for (ti, &(cnt, elev, lm, wm, cup, rec, yoff)) in tiers.iter().enumerate() {
                let tier_base = lerp_rgb(deep_col, petal_color, ti as f32 * 0.25);
                let tier_tip = lerp_rgb(petal_color, bright_col, 0.35 + ti as f32 * 0.30);
                for k in 0..cnt {
                    let a = rot0 + ti as f32 * 0.62 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.08;
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = tang.cross(p_along).normalize_or(up);
                    emit_petal_blade(
                        origin + up * (s * yoff) + rad * (s * 0.06),
                        p_along, tang, p_up,
                        s * lm, s * wm, cup, rec, 2,
                        tier_base, tier_tip, smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Lily => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.16, s * 0.20, phase, wind_w, verts, idxs);
            let throat = lerp_rgb(core_color, petal_color, 0.35);
            for whorl in 0..2 {
                let cnt = 3usize;
                let elev = if whorl == 0 { 0.72_f32 } else { 0.48_f32 };
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + whorl as f32 * (PI / 3.0);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = tang.cross(p_along).normalize_or(up);
                    emit_petal_blade(
                        origin, p_along, tang, p_up,
                        s * 0.96, s * 0.34, 0.18, 0.42, 3,
                        throat, bright_col, smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            // Golden protruding stamens
            emit_flower_disc(
                origin + up * (s * 0.24), up, right, fwd, s * 0.14, s * 0.22, 6,
                core_color, scale_rgb(core_color, 0.75), phase, wind_w, flutter_w, verts, idxs,
            );
        }
        FlowerStyle::Daisy => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.24, s * 0.12, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.02), up, right, fwd, s * 0.28, s * 0.14, 8,
                core_color, scale_rgb(core_color, 0.80), phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = petal_count.clamp(8, 18) as usize;
            for k in 0..cnt {
                let a = rot0 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.04;
                let rad = right * a.cos() + fwd * a.sin();
                let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                let elev = 0.14_f32 + rng.signed() * 0.06;
                let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                let p_up = tang.cross(p_along).normalize_or(up);
                emit_petal_blade(
                    origin + rad * (s * 0.20), p_along, tang, p_up,
                    s * 0.66, s * 0.20, 0.06, 0.16, 2,
                    lerp_rgb(petal_color, core_color, 0.12), bright_col,
                    smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                );
            }
        }
        FlowerStyle::Lotus => {
            emit_flower_disc(
                origin + up * (s * 0.06), up, right, fwd, s * 0.22, s * 0.18, 7,
                [0.95, 0.82, 0.22], [0.82, 0.68, 0.18], phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = petal_count.clamp(6, 12) as usize;
            let cream_base = lerp_rgb([0.99, 0.96, 0.88], petal_color, 0.28);
            for tier in 0..2 {
                let elev = if tier == 0 { 0.92_f32 } else { 0.42_f32 };
                let lm = if tier == 0 { 0.72 } else { 0.92 };
                let wm = if tier == 0 { 0.40 } else { 0.46 };
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + tier as f32 * (PI / cnt as f32);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = tang.cross(p_along).normalize_or(up);
                    emit_petal_blade(
                        origin + rad * (s * 0.10), p_along, tang, p_up,
                        s * lm, s * wm, 0.34, 0.05, 3,
                        cream_base, petal_color, smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Sunflower => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.44, s * 0.16, phase, wind_w, verts, idxs);
            // Rich dark seed disk with warm bronze ring
            let seed_dark = [0.16, 0.10, 0.06];
            let seed_rim = [0.34, 0.21, 0.08];
            emit_flower_disc(
                origin + up * (s * 0.02), up, right, fwd, s * 0.44, s * 0.15, 10,
                seed_dark, seed_rim, phase, wind_w, flutter_w, verts, idxs,
            );
            let cnt = petal_count.clamp(10, 20) as usize;
            let gold_base = lerp_rgb(petal_color, [0.88, 0.48, 0.04], 0.38);
            let gold_tip = lerp_rgb(petal_color, [1.0, 0.94, 0.35], 0.35);
            for ring in 0..2 {
                let elev = if ring == 0 { 0.18_f32 } else { 0.04_f32 };
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + ring as f32 * (PI / cnt as f32);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
                    let p_up = tang.cross(p_along).normalize_or(up);
                    emit_petal_blade(
                        origin + rad * (s * 0.36), p_along, tang, p_up,
                        s * (0.56 + ring as f32 * 0.10), s * 0.22, 0.10, 0.22, 2,
                        gold_base, gold_tip, smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Hydrangea => {
            // Spherical cluster of delicate 4-petal cross florets arranged via Fibonacci hemisphere
            let florets = (petal_count.clamp(5, 14) + 3) as usize;
            let cluster_r = s * 0.56;
            let center = origin + up * (cluster_r * 0.65);
            let golden = 2.399_963_2_f32;
            for fi in 0..florets {
                let y = 1.0 - (fi as f32 + 0.5) / florets as f32 * 1.35;
                let r_ring = (1.0 - y * y).max(0.0).sqrt();
                let theta = rot0 + fi as f32 * golden;
                let dir = (right * (theta.cos() * r_ring) + fwd * (theta.sin() * r_ring) + up * y)
                    .normalize_or(up);
                let fpos = center + dir * cluster_r;
                let (f_up, f_r, f_f) = safe_frame(dir, right);
                let shift = (fi as f32 / florets as f32 - 0.5) * 0.18;
                let fcol = [
                    (petal_color[0] + shift * 0.6).clamp(0.0, 1.0),
                    (petal_color[1] - shift * 0.3).clamp(0.0, 1.0),
                    (petal_color[2] + shift * 0.8).clamp(0.0, 1.0),
                ];
                let ftip = lerp_rgb(fcol, [1.0, 0.99, 1.0], 0.28);
                let fl_len = s * 0.34;
                let fl_wid = s * 0.26;
                for p_i in 0..4 {
                    let pa = theta + p_i as f32 * (PI * 0.5);
                    let prad = f_r * pa.cos() + f_f * pa.sin();
                    let ptang = (-f_r * pa.sin() + f_f * pa.cos()).normalize_or(f_f);
                    let palong = (prad * 0.92 + f_up * 0.38).normalize_or(prad);
                    let pup = ptang.cross(palong).normalize_or(f_up);
                    emit_petal_blade(
                        fpos, palong, ptang, pup, fl_len, fl_wid, 0.16, 0.08, 2,
                        scale_rgb(fcol, 0.82), ftip, dir, 0.45, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Tulip => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.18, s * 0.14, phase, wind_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.14), up, right, fwd, s * 0.12, s * 0.14, 6,
                [0.18, 0.14, 0.12], core_color, phase, wind_w, flutter_w, verts, idxs,
            );
            for whorl in 0..2 {
                let elev = if whorl == 0 { 1.24_f32 } else { 1.06_f32 };
                for k in 0..3 {
                    let a = rot0 + (k as f32 / 3.0) * TAU + whorl as f32 * (PI / 3.0);
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(up);
                    let p_up = tang.cross(p_along).normalize_or(up);
                    emit_petal_blade(
                        origin + rad * (s * 0.05), p_along, tang, p_up,
                        s * 0.92, s * 0.52, 0.42, -0.18, 3,
                        lerp_rgb(deep_col, core_color, 0.18), bright_col,
                        smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Wisteria => {
            // Cascading pendulous raceme hanging along `up` (which caller points downward `-Vec3::Y`)
            let tiers = 5usize;
            let raceme_len = s * 2.15;
            for ti in 0..tiers {
                let u = ti as f32 / (tiers - 1) as f32;
                let tpos = origin + up * (u * raceme_len);
                let tier_scale = (1.0 - u * 0.58).max(0.32);
                let cnt = if ti + 1 == tiers { 3 } else { 4 };
                let col_b = lerp_rgb(deep_col, bright_col, u * 0.55);
                let col_t = lerp_rgb(petal_color, [0.98, 0.95, 1.0], 0.25 + u * 0.35);
                for k in 0..cnt {
                    let a = rot0 + ti as f32 * 0.85 + (k as f32 / cnt as f32) * TAU;
                    let rad = right * a.cos() + fwd * a.sin();
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let p_along = (rad * 0.55 + up * 0.84).normalize_or(up);
                    let p_up = tang.cross(p_along).normalize_or(rad);
                    emit_petal_blade(
                        tpos + rad * (s * 0.08 * tier_scale), p_along, tang, p_up,
                        s * 0.58 * tier_scale, s * 0.38 * tier_scale, 0.28, 0.14, 2,
                        col_b, col_t, smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
        }
        FlowerStyle::Bell => {
            // Nodding 5-lobed campanula / bluebell hanging along `up`
            emit_calyx_cup(origin, -up, right, fwd, s * 0.22, s * 0.16, phase, wind_w, verts, idxs);
            let cnt = 5usize;
            for k in 0..cnt {
                let a = rot0 + (k as f32 / cnt as f32) * TAU;
                let rad = right * a.cos() + fwd * a.sin();
                let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                let p_along = (up * 0.88 + rad * 0.46).normalize_or(up);
                let p_up = tang.cross(p_along).normalize_or(rad);
                emit_petal_blade(
                    origin + rad * (s * 0.06), p_along, tang, p_up,
                    s * 0.85, s * 0.44, 0.30, 0.36, 3,
                    deep_col, bright_col, smooth_n, smooth_w, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            emit_flower_disc(
                origin + up * (s * 0.42), up, right, fwd, s * 0.10, s * 0.12, 5,
                core_color, scale_rgb(core_color, 0.8), phase, wind_w, flutter_w, verts, idxs,
            );
        }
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
    let sides = mg.primitive_sides.clamp(3, 48) as usize;
    let segs = mg.primitive_segments.clamp(2, 48) as usize;
    match mg.primitive {
        PrimitiveType::Box => build_box_mesh(),
        PrimitiveType::Cylinder => build_cylinder_mesh(sides, false),
        PrimitiveType::Cone => build_cylinder_mesh(sides, true),
        PrimitiveType::Sphere | PrimitiveType::CustomObj => build_sphere_mesh(sides, segs),
    }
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
