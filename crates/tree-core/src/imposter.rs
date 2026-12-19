//! Cross-plane tapered Imposter LOD geometry + texture atlas builder.

use std::f32::consts::PI;

use glam::Vec3;

use crate::mesh::{BoundingBox, PartKind, PolygonStats, SubMesh, TreeMesh, Vertex};
use crate::params::ImposterSettings;

/// Build a lightweight cross-card / tapered imposter mesh matching the tree's bounding box.
pub fn build_imposter_mesh(source: &TreeMesh, settings: &ImposterSettings, texture_path: Option<String>) -> TreeMesh {
    let bb = source.bbox;
    let sz = bb.size();
    let w = sz[0].max(sz[2]).max(0.2);
    let h = sz[1].max(0.2);
    let y0 = if bb.is_valid() { bb.min[1] } else { 0.0 };
    let y1 = y0 + h;
    let cx = if bb.is_valid() { 0.5 * (bb.min[0] + bb.max[0]) } else { 0.0 };
    let cz = if bb.is_valid() { 0.5 * (bb.min[2] + bb.max[2]) } else { 0.0 };

    let top_half = 0.5 * w * (1.0 - (settings.top_taper / 100.0).clamp(-0.5, 0.8));
    let bot_half = 0.5 * w * (1.0 - (settings.bottom_taper / 100.0).clamp(-0.5, 0.8));
    let up_bias = (settings.normals_up_vector / 100.0).clamp(0.0, 1.0);
    let planes = settings.cross_planes.clamp(1, 4) as usize;

    let mut verts = Vec::with_capacity(planes * 4);
    let mut idxs = Vec::with_capacity(planes * 6);
    let mut out_bb = BoundingBox::empty();

    for pi in 0..planes {
        let ang = (pi as f32 / planes as f32) * PI;
        let rx = ang.cos();
        let rz = ang.sin();
        let nx = -rz;
        let nz = rx;
        let n = Vec3::new(nx, 0.0, nz).lerp(Vec3::Y, up_bias).normalize_or(Vec3::Y);

        let top_off = if pi == 0 { settings.front_top_offset } else { settings.side_top_offset } * 0.01 * w;
        let bot_off = if pi == 0 { settings.front_bottom_offset } else { settings.side_bottom_offset } * 0.01 * w;

        let p0 = [cx - rx * bot_half + nx * bot_off, y0, cz - rz * bot_half + nz * bot_off];
        let p1 = [cx + rx * bot_half + nx * bot_off, y0, cz + rz * bot_half + nz * bot_off];
        let p2 = [cx + rx * top_half + nx * top_off, y1, cz + rz * top_half + nz * top_off];
        let p3 = [cx - rx * top_half + nx * top_off, y1, cz - rz * top_half + nz * top_off];
        for p in [p0, p1, p2, p3] {
            out_bb.include(p);
        }

        let base = verts.len() as u32;
        verts.push(Vertex { pos: p0, normal: n.to_array(), uv: [0.0, 1.0], color: [1.0; 4], wind: [0.0, 0.0, 0.0, 1.0] });
        verts.push(Vertex { pos: p1, normal: n.to_array(), uv: [1.0, 1.0], color: [1.0; 4], wind: [0.0, 0.0, 0.0, 1.0] });
        verts.push(Vertex { pos: p2, normal: n.to_array(), uv: [1.0, 0.0], color: [1.0; 4], wind: [0.0, 0.4, 0.2, 1.0] });
        verts.push(Vertex { pos: p3, normal: n.to_array(), uv: [0.0, 0.0], color: [1.0; 4], wind: [0.0, 0.4, 0.2, 1.0] });
        idxs.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let tris = idxs.len() / 3;
    let nv = verts.len();
    let sz_out = out_bb.size();
    TreeMesh {
        submeshes: vec![SubMesh {
            name: "Imposter".into(),
            kind: PartKind::Imposter,
            generator_index: 0,
            vertices: verts,
            indices: idxs,
            base_color: [1.0, 1.0, 1.0],
            texture_diffuse: texture_path,
            texture_normal: None,
            texture_roughness: None,
            texture_translucency: None,
            alpha_test: true,
            double_sided: true,
        }],
        bbox: out_bb,
        stats: PolygonStats {
            total_triangles: tris,
            total_vertices: nv,
            width_m: sz_out[0],
            height_m: sz_out[1],
            depth_m: sz_out[2],
            ..PolygonStats::default()
        },
    }
}
