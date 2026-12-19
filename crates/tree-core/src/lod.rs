//! Multi-level LOD mesh generator (LOD0..LOD4).

use crate::mesh::{generate_tree_mesh, TreeMesh};
use crate::params::TreeProject;

/// Build LOD0 (original) plus 1..=N reduced LOD meshes according to `project.lod`.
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

        for t in &mut p.trunks {
            t.segments = ((t.segments as f32 * cfg.trunk_segment_scale).round() as u32).max(2);
            t.sides = ((t.sides as f32 * cfg.trunk_side_scale).round() as u32).max(3);
        }
        for b in &mut p.branches {
            b.count = ((b.count as f32 * cfg.branch_count_scale).round() as u32).max(if b.count > 0 { 1 } else { 0 });
            b.segments = ((b.segments as f32 * cfg.branch_segment_scale).round() as u32).max(2);
            b.sides = ((b.sides as f32 * cfg.trunk_side_scale).round() as u32).max(3);
            b.branchlet_count = (b.branchlet_count as f32 * cfg.branch_count_scale).round() as u32;
        }
        for l in &mut p.leaves {
            l.count = ((l.count as f32 * cfg.leaf_count_scale).round() as u32).max(if l.count > 0 { 1 } else { 0 });
            l.length *= cfg.leaf_size_boost;
            l.width *= cfg.leaf_size_boost;
        }
        out.push((format!("LOD{}", i + 1), generate_tree_mesh(&p)));
    }
    out
}
