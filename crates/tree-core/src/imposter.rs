//! Cross-plane tapered Imposter LOD geometry + Octahedral 8x8 Hemisphere Impostor Atlas baker.

use std::f32::consts::PI;
use std::path::Path;

use glam::Vec3;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::mesh::{BoundingBox, PartKind, PolygonStats, SubMesh, TreeMesh, Vertex};
use crate::params::{ImposterSettings, LightingSettings};
use crate::render::{render_mesh_from_direction, RenderOptions};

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
            uv2: Vec::new(),
            bent_normals: Vec::new(),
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
        branch_anchors: Vec::new(),
    }
}

/// Decode upper-hemisphere octahedral coordinates `(u, v) in [0..1]^2` into a unit Y-up view direction.
/// Matches Ryan Brucks / Amplify / Unreal Octahedral Impostor convention.
pub fn oct_hemi_decode(u: f32, v: f32) -> Vec3 {
    let x = u * 2.0 - 1.0;
    let z = v * 2.0 - 1.0;
    let ox = 0.5 * (x + z);
    let oz = 0.5 * (x - z);
    let y = (1.0 - ox.abs() - oz.abs()).max(0.02);
    Vec3::new(ox, y, oz).normalize_or(Vec3::Y)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OctahedralImposterReport {
    pub grid_size: u32,
    pub tile_px: u32,
    pub atlas_px: u32,
    pub bounding_radius_m: f32,
    pub center_m: [f32; 3],
    pub albedo_path: String,
    pub normal_path: String,
    pub depth_path: String,
    pub mesh_path: String,
    pub metadata_path: String,
}

/// Bake an N×N (default 8×8) Octahedral Hemisphere Impostor Atlas (Albedo + World-Normal + Depth)
/// plus a 2-triangle billboard mesh and JSON shader metadata for Unity/Unreal/VRChat forests!
pub fn bake_octahedral_imposter(
    source: &TreeMesh,
    lighting: &LightingSettings,
    grid_size: u32,
    tile_px: u32,
    out_dir: &Path,
    stem: &str,
) -> Result<OctahedralImposterReport, String> {
    let grid = grid_size.clamp(4, 16);
    let tile = tile_px.clamp(32, 256);
    let atlas_px = grid * tile;
    std::fs::create_dir_all(out_dir).map_err(|e| format!("Failed creating imposter dir: {e}"))?;

    let mut albedo_atlas = RgbaImage::from_pixel(atlas_px, atlas_px, Rgba([0, 0, 0, 0]));
    let mut normal_atlas = RgbaImage::from_pixel(atlas_px, atlas_px, Rgba([128, 255, 128, 0]));
    let mut depth_atlas = RgbaImage::from_pixel(atlas_px, atlas_px, Rgba([255, 255, 255, 0]));

    let opts = RenderOptions {
        width: tile,
        height: tile,
        background: [0, 0, 0, 0],
        save_all_maps: true,
        ..RenderOptions::default()
    };

    for gy in 0..grid {
        let v = if grid > 1 { gy as f32 / (grid - 1) as f32 } else { 0.5 };
        for gx in 0..grid {
            let u = if grid > 1 { gx as f32 / (grid - 1) as f32 } else { 0.5 };
            let view_dir = oct_hemi_decode(u, v);
            let (diff, norm, depth) = render_mesh_from_direction(source, lighting, view_dir, &opts);
            let ox = gx * tile;
            let oy = gy * tile;
            for py in 0..tile {
                for px in 0..tile {
                    albedo_atlas.put_pixel(ox + px, oy + py, *diff.get_pixel(px, py));
                    normal_atlas.put_pixel(ox + px, oy + py, *norm.get_pixel(px, py));
                    depth_atlas.put_pixel(ox + px, oy + py, *depth.get_pixel(px, py));
                }
            }
        }
    }

    let albedo_p = out_dir.join(format!("{stem}_oct_albedo.png"));
    let normal_p = out_dir.join(format!("{stem}_oct_normal.png"));
    let depth_p = out_dir.join(format!("{stem}_oct_depth.png"));
    albedo_atlas.save(&albedo_p).map_err(|e| format!("Save albedo atlas failed: {e}"))?;
    normal_atlas.save(&normal_p).map_err(|e| format!("Save normal atlas failed: {e}"))?;
    depth_atlas.save(&depth_p).map_err(|e| format!("Save depth atlas failed: {e}"))?;

    // Build 2-triangle centered octahedral billboard quad matching tight vertex bounding sphere
    let center = source.bbox.center();
    let mut max_r2 = 0.0_f32;
    for sm in &source.submeshes {
        for v in &sm.vertices {
            let d = Vec3::from_array(v.pos) - center;
            max_r2 = max_r2.max(d.length_squared());
        }
    }
    let radius = max_r2.sqrt().max(0.25);
    let quad = build_oct_billboard_mesh(
        center,
        radius,
        Some(albedo_p.to_string_lossy().into_owned()),
        Some(normal_p.to_string_lossy().into_owned()),
    );
    let mesh_p = out_dir.join(format!("{stem}_oct_imposter.glb"));
    let cfg = crate::params::ExportSettings::default();
    let _ = crate::export::export_mesh(&quad, &cfg, &mesh_p, Some("glb"))?;

    let meta_p = out_dir.join(format!("{stem}_oct_imposter.json"));
    let rep = OctahedralImposterReport {
        grid_size: grid,
        tile_px: tile,
        atlas_px,
        bounding_radius_m: radius,
        center_m: center.to_array(),
        albedo_path: albedo_p.to_string_lossy().into_owned(),
        normal_path: normal_p.to_string_lossy().into_owned(),
        depth_path: depth_p.to_string_lossy().into_owned(),
        mesh_path: mesh_p.to_string_lossy().into_owned(),
        metadata_path: meta_p.to_string_lossy().into_owned(),
    };
    let meta_json = serde_json::to_string_pretty(&rep).map_err(|e| e.to_string())?;
    std::fs::write(&meta_p, meta_json).map_err(|e| format!("Save imposter metadata failed: {e}"))?;
    Ok(rep)
}

fn build_oct_billboard_mesh(center: Vec3, radius: f32, albedo: Option<String>, normal: Option<String>) -> TreeMesh {
    let mut bb = BoundingBox::empty();
    let pts = [
        [center.x - radius, center.y - radius, center.z],
        [center.x + radius, center.y - radius, center.z],
        [center.x + radius, center.y + radius, center.z],
        [center.x - radius, center.y + radius, center.z],
    ];
    for p in pts {
        bb.include(p);
    }
    let verts = vec![
        Vertex { pos: pts[0], normal: [0.0, 0.0, 1.0], uv: [0.0, 1.0], color: [1.0; 4], wind: [0.0, 0.0, 0.0, 1.0] },
        Vertex { pos: pts[1], normal: [0.0, 0.0, 1.0], uv: [1.0, 1.0], color: [1.0; 4], wind: [0.0, 0.0, 0.0, 1.0] },
        Vertex { pos: pts[2], normal: [0.0, 0.0, 1.0], uv: [1.0, 0.0], color: [1.0; 4], wind: [0.0, 0.3, 0.1, 1.0] },
        Vertex { pos: pts[3], normal: [0.0, 0.0, 1.0], uv: [0.0, 0.0], color: [1.0; 4], wind: [0.0, 0.3, 0.1, 1.0] },
    ];
    let sz = bb.size();
    TreeMesh {
        submeshes: vec![SubMesh {
            name: "Octahedral_Imposter".into(),
            kind: PartKind::Imposter,
            generator_index: 0,
            vertices: verts,
            indices: vec![0, 1, 2, 0, 2, 3],
            base_color: [1.0, 1.0, 1.0],
            texture_diffuse: albedo,
            texture_normal: normal,
            texture_roughness: None,
            texture_translucency: None,
            alpha_test: true,
            double_sided: true,
            uv2: Vec::new(),
            bent_normals: Vec::new(),
        }],
        bbox: bb,
        stats: PolygonStats {
            total_triangles: 2,
            total_vertices: 4,
            width_m: sz[0],
            height_m: sz[1],
            depth_m: sz[2],
            ..PolygonStats::default()
        },
        branch_anchors: Vec::new(),
    }
}
