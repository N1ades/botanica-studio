//! Multi-level silhouette-preserving LOD generator (LOD0..LOD4) + fast vertex-clustering decimator
//! for both live procedural projects and exact 1:1 cached Tree It sample meshes.

use std::collections::HashMap;

use glam::Vec3;

use crate::mesh::{generate_tree_mesh, BoundingBox, PartKind, PolygonStats, SubMesh, TreeMesh, Vertex};
use crate::params::TreeProject;

/// Build LOD0 (original) plus 1..=N reduced LOD meshes according to `project.lod`.
/// Preserves primary trunk/branch silhouette placement while reducing radial complexity
/// and compensating canopy leaf card area so LOD transitions do not visibly shrink foliage volume.
pub fn generate_lods(project: &TreeProject) -> Vec<(String, TreeMesh)> {
    let mut out = Vec::new();
    out.push(("LOD0".to_string(), generate_tree_mesh(project)));

    let count = (project.lod.levels as usize).min(project.lod.configs.len());
    for i in 0..count {
        let cfg = &project.lod.configs[i];
        let mut p = project.clone();
        p.general.show_trunk = p.general.show_trunk && cfg.export_trunk;
        p.general.show_branches = p.general.show_branches && cfg.export_branches;
        p.general.show_leaves = p.general.show_leaves && cfg.export_leaves;
        p.general.show_meshes = p.general.show_meshes && cfg.export_meshes;
        p.general.show_vines = p.general.show_vines && (cfg.export_branches || cfg.export_leaves);

        for t in &mut p.trunks {
            t.segments = ((t.segments as f32 * cfg.trunk_segment_scale).round() as u32).max(2);
            t.sides = ((t.sides as f32 * cfg.trunk_side_scale).round() as u32).max(3);
        }
        for b in &mut p.branches {
            // Preserve primary skeleton count on LOD1 for silhouette stability; reduce radial sides/segments first
            let effective_branch_scale = if i == 0 { cfg.branch_count_scale.max(0.85) } else { cfg.branch_count_scale };
            b.count = ((b.count as f32 * effective_branch_scale).round() as u32).max(if b.count > 0 { 1 } else { 0 });
            b.segments = ((b.segments as f32 * cfg.branch_segment_scale).round() as u32).max(2);
            b.sides = ((b.sides as f32 * cfg.trunk_side_scale).round() as u32).max(3);
            b.branchlet_count = (b.branchlet_count as f32 * cfg.branch_count_scale).round() as u32;
        }
        for l in &mut p.leaves {
            let prev = l.count.max(1) as f32;
            l.count = ((prev * cfg.leaf_count_scale).round() as u32).max(if l.count > 0 { 1 } else { 0 });
            // Area-conserving size compensation blended with user `leaf_size_boost`
            let area_comp = (prev / l.count.max(1) as f32).sqrt().min(1.65);
            let boost = 0.5 * cfg.leaf_size_boost + 0.5 * area_comp;
            l.length *= boost;
            l.width *= boost;
            if i >= 1 {
                l.sides = 1;
                l.segments = 1;
            }
        }
        for v in &mut p.vines {
            v.segments = ((v.segments as f32 * cfg.branch_segment_scale).round() as u32).max(4);
            v.sides = ((v.sides as f32 * cfg.trunk_side_scale).round() as u32).max(3);
            v.leaves_per_vine = (v.leaves_per_vine as f32 * cfg.leaf_count_scale).round() as u32;
            v.leaf_size_m *= cfg.leaf_size_boost.min(1.4);
            v.flowers_per_vine = (v.flowers_per_vine as f32 * cfg.leaf_count_scale).round() as u32;
            if i >= 2 {
                v.count = (v.count / 2).max(1);
            }
        }
        out.push((format!("LOD{}", i + 1), generate_tree_mesh(&p)));
    }
    out
}

/// Generate LOD0..LOD3 directly from any arbitrary `TreeMesh` (including 1:1 cached Tree It `.tre` samples!)
/// via fast grid-guided vertex clustering + leaf card thinning with area boost.
pub fn generate_lods_from_mesh(source: &TreeMesh, levels: usize) -> Vec<(String, TreeMesh)> {
    let mut out = vec![("LOD0".to_string(), source.clone())];
    let ratios = [0.55f32, 0.28f32, 0.14f32, 0.07f32];
    for (i, &ratio) in ratios.iter().take(levels.min(4)).enumerate() {
        out.push((format!("LOD{}", i + 1), decimate_mesh(source, ratio)));
    }
    out
}

/// Fast topology-preserving mesh decimator using adaptive spatial vertex clustering for bark
/// and deterministic triangle-cluster thinning for alpha foliage cards.
pub fn decimate_mesh(source: &TreeMesh, target_ratio: f32) -> TreeMesh {
    let ratio = target_ratio.clamp(0.05, 0.95);
    let sz = source.bbox.size();
    let max_dim = sz[0].max(sz[1]).max(sz[2]).max(0.2);
    // Larger cell size -> stronger reduction
    let grid_res = (16.0 + 72.0 * ratio.sqrt()).clamp(10.0, 96.0);
    let cell_size = (max_dim / grid_res).max(0.005);
    let inv_cell = 1.0 / cell_size;

    let mut submeshes = Vec::with_capacity(source.submeshes.len());
    let mut bbox = BoundingBox::empty();
    let mut stats = PolygonStats::default();

    for sm in &source.submeshes {
        if sm.indices.is_empty() || sm.vertices.is_empty() {
            continue;
        }
        let (new_v, new_i) = if sm.kind == PartKind::Leaf {
            // Preserve crisp leaf UV cutouts: stride-keep whole leaf triangles/quads and scale slightly around centroid
            let tri_cnt = sm.indices.len() / 3;
            let keep_step = (1.0 / ratio).round().max(1.0) as usize;
            let boost = (1.0 / ratio.sqrt()).clamp(1.0, 1.45);
            let mut out_v: Vec<Vertex> = Vec::with_capacity((sm.vertices.len() as f32 * ratio) as usize + 32);
            let mut out_i: Vec<u32> = Vec::with_capacity((sm.indices.len() as f32 * ratio) as usize + 32);
            // Process in quad pairs (2 tris) when even so leaf cards stay intact
            let pair_stride = if tri_cnt % 2 == 0 { 2 } else { 1 };
            let mut quad_idx = 0usize;
            for chunk in sm.indices.chunks(3 * pair_stride) {
                let keep = (quad_idx % keep_step) == 0;
                quad_idx += 1;
                if !keep || chunk.len() < 3 {
                    continue;
                }
                // Compute card center for gentle area boost
                let mut center = Vec3::ZERO;
                let mut cnt = 0.0f32;
                for &idx in chunk {
                    center += Vec3::from_array(sm.vertices[idx as usize].pos);
                    cnt += 1.0;
                }
                center /= cnt.max(1.0);
                let mut remap: HashMap<u32, u32> = HashMap::new();
                for tri in chunk.chunks_exact(3) {
                    for &old_i in tri {
                        let ni = *remap.entry(old_i).or_insert_with(|| {
                            let mut v = sm.vertices[old_i as usize];
                            let p = center + (Vec3::from_array(v.pos) - center) * boost;
                            v.pos = p.to_array();
                            let id = out_v.len() as u32;
                            out_v.push(v);
                            id
                        });
                        out_i.push(ni);
                    }
                }
            }
            (out_v, out_i)
        } else {
            // Spatial vertex clustering on trunk / branch / mesh geometry
            let mut cell_map: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(sm.vertices.len() / 2);
            let mut acc_pos: Vec<Vec3> = Vec::new();
            let mut acc_nrm: Vec<Vec3> = Vec::new();
            let mut acc_uv: Vec<[f32; 2]> = Vec::new();
            let mut acc_col: Vec<[f32; 4]> = Vec::new();
            let mut acc_wnd: Vec<[f32; 4]> = Vec::new();
            let mut acc_cnt: Vec<f32> = Vec::new();
            let mut v_to_cluster = vec![0u32; sm.vertices.len()];

            for (vi, v) in sm.vertices.iter().enumerate() {
                let key = (
                    (v.pos[0] * inv_cell).floor() as i32,
                    (v.pos[1] * inv_cell).floor() as i32,
                    (v.pos[2] * inv_cell).floor() as i32,
                );
                let cid = *cell_map.entry(key).or_insert_with(|| {
                    let id = acc_pos.len();
                    acc_pos.push(Vec3::ZERO);
                    acc_nrm.push(Vec3::ZERO);
                    acc_uv.push([0.0; 2]);
                    acc_col.push([0.0; 4]);
                    acc_wnd.push([0.0; 4]);
                    acc_cnt.push(0.0);
                    id
                });
                acc_pos[cid] += Vec3::from_array(v.pos);
                acc_nrm[cid] += Vec3::from_array(v.normal);
                acc_uv[cid][0] += v.uv[0];
                acc_uv[cid][1] += v.uv[1];
                for c in 0..4 {
                    acc_col[cid][c] += v.color[c];
                    acc_wnd[cid][c] += v.wind[c];
                }
                acc_cnt[cid] += 1.0;
                v_to_cluster[vi] = cid as u32;
            }

            let out_v: Vec<Vertex> = (0..acc_pos.len())
                .map(|i| {
                    let inv = 1.0 / acc_cnt[i].max(1.0);
                    Vertex {
                        pos: (acc_pos[i] * inv).to_array(),
                        normal: acc_nrm[i].normalize_or(Vec3::Y).to_array(),
                        uv: [acc_uv[i][0] * inv, acc_uv[i][1] * inv],
                        color: [acc_col[i][0] * inv, acc_col[i][1] * inv, acc_col[i][2] * inv, acc_col[i][3] * inv],
                        wind: [acc_wnd[i][0] * inv, acc_wnd[i][1] * inv, acc_wnd[i][2] * inv, acc_wnd[i][3] * inv],
                    }
                })
                .collect();

            let mut out_i = Vec::with_capacity(sm.indices.len());
            for tri in sm.indices.chunks_exact(3) {
                let a = v_to_cluster[tri[0] as usize];
                let b = v_to_cluster[tri[1] as usize];
                let c = v_to_cluster[tri[2] as usize];
                if a != b && b != c && a != c {
                    out_i.extend_from_slice(&[a, b, c]);
                }
            }
            (out_v, out_i)
        };

        if new_i.is_empty() {
            continue;
        }
        for v in &new_v {
            bbox.include(v.pos);
        }
        let tris = new_i.len() / 3;
        stats.total_vertices += new_v.len();
        stats.total_triangles += tris;
        if sm.kind == PartKind::Leaf {
            stats.leaf_triangles += tris;
        } else {
            stats.trunk_triangles += tris;
        }

        submeshes.push(SubMesh {
            name: sm.name.clone(),
            kind: sm.kind,
            generator_index: sm.generator_index,
            vertices: new_v,
            indices: new_i,
            base_color: sm.base_color,
            texture_diffuse: sm.texture_diffuse.clone(),
            texture_normal: sm.texture_normal.clone(),
            texture_roughness: sm.texture_roughness.clone(),
            texture_translucency: sm.texture_translucency.clone(),
            alpha_test: sm.alpha_test,
            double_sided: sm.double_sided,
            uv2: Vec::new(),
            bent_normals: Vec::new(),
        });
    }

    let sz_out = bbox.size();
    stats.width_m = sz_out[0];
    stats.height_m = sz_out[1];
    stats.depth_m = sz_out[2];

    TreeMesh {
        submeshes,
        bbox,
        stats,
        branch_anchors: Vec::new(),
    }
}
