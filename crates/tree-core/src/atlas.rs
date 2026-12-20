//! Lightmap UV2 unwrapper, 1-Draw-Call PBR Texture Atlas packer, and VRChat/Game Budget analyzer.

use std::collections::HashMap;
use std::path::Path;

use image::{imageops::FilterType, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::mesh::{PartKind, SubMesh, TreeMesh, Vertex};
use crate::params::BudgetTarget;
use crate::proc_tex;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BudgetReport {
    pub target: String,
    pub rank: String,
    pub triangles: usize,
    pub vertices: usize,
    pub draw_calls: usize,
    pub unique_textures: usize,
    pub estimated_vram_mb: f32,
    pub max_triangles_budget: usize,
    pub max_draw_calls_budget: usize,
    pub within_budget: bool,
    pub tips: Vec<String>,
}

/// Analyze mesh triangle count, draw calls, estimated VRAM, and VRChat/Game performance rank.
pub fn analyze_budget(mesh: &TreeMesh, target: BudgetTarget) -> BudgetReport {
    let tris = mesh.stats.total_triangles;
    let verts = mesh.stats.total_vertices;
    let draw_calls = mesh.submeshes.iter().filter(|s| !s.indices.is_empty()).count();

    let mut tex_set = std::collections::HashSet::new();
    for sm in &mesh.submeshes {
        for opt in [&sm.texture_diffuse, &sm.texture_normal, &sm.texture_roughness, &sm.texture_translucency] {
            if let Some(p) = opt {
                tex_set.insert(p.as_str());
            }
        }
    }
    let unique_textures = tex_set.len();
    // Rough BC7/RGBA mipmapped VRAM estimate (~0.65 MB per 512/1024 map + geometry buffers)
    let geom_mb = (verts * 48 + tris * 12) as f32 / (1024.0 * 1024.0);
    let estimated_vram_mb = ((unique_textures as f32 * 0.75) + geom_mb).max(0.05);

    let (max_tris, max_dc) = match target {
        BudgetTarget::QuestWorld => (3_500, 2),
        BudgetTarget::PcVrchat => (12_000, 3),
        BudgetTarget::GameStandard => (25_000, 4),
        BudgetTarget::HeroCinematic => (120_000, 8),
    };

    let rank = if tris <= max_tris / 2 && draw_calls <= max_dc.min(2) {
        "Excellent"
    } else if tris <= max_tris && draw_calls <= max_dc {
        "Good"
    } else if tris <= (max_tris as f32 * 1.6) as usize && draw_calls <= max_dc + 2 {
        "Medium"
    } else if tris <= max_tris * 3 {
        "Poor"
    } else {
        "Very Poor"
    };

    let mut tips = Vec::new();
    if draw_calls > max_dc {
        tips.push(format!("Pack Single PBR Atlas to reduce {draw_calls} draw calls -> 1 draw call."));
    }
    if tris > max_tris {
        tips.push(format!("Reduce triangles from {tris} to <= {max_tris} (use LOD1/LOD2 or Leaf/Tree Poly Reduction)."));
    }
    let has_uv2 = mesh.submeshes.iter().all(|s| s.vertices.is_empty() || s.uv2.len() == s.vertices.len());
    if !has_uv2 {
        tips.push("Generate Lightmap UV2 before baking Unity/VRChat Bakery lightmaps.".into());
    }
    if tips.is_empty() {
        tips.push("Ready for target platform!".into());
    }

    BudgetReport {
        target: target.as_str().into(),
        rank: rank.into(),
        triangles: tris,
        vertices: verts,
        draw_calls,
        unique_textures,
        estimated_vram_mb: (estimated_vram_mb * 100.0).round() / 100.0,
        max_triangles_budget: max_tris,
        max_draw_calls_budget: max_dc,
        within_budget: tris <= max_tris && draw_calls <= max_dc,
        tips,
    }
}

/// Generate clean non-overlapping `[0..1]^2` Lightmap UV2 coordinates for every submesh.
/// Unwraps triangles into padded grid cells with guaranteed zero overlap for Unity Bakery / Progressive GPU Lightmapper.
/// Note: splits shared vertices per triangle only if necessary; here we unwrap cleanly per-triangle
/// by creating a non-shared vertex buffer when UV2 is requested, guaranteeing 0% UV2 overlap.
pub fn generate_lightmap_uv2(mesh: &mut TreeMesh) -> usize {
    let total_tris: usize = mesh.submeshes.iter().map(|s| s.indices.len() / 3).sum();
    if total_tris == 0 {
        return 0;
    }
    // Pack 2 right-angled triangles per square grid cell -> grid side = ceil(sqrt(total_tris / 2))
    let cells_needed = (total_tris + 1) / 2;
    let grid = (cells_needed as f32).sqrt().ceil().max(1.0) as usize;
    let cell_w = 1.0 / grid as f32;
    let pad = (cell_w * 0.08).min(0.004);

    let mut tri_cursor = 0usize;
    let mut total_verts = 0usize;

    for sm in &mut mesh.submeshes {
        let n_tris = sm.indices.len() / 3;
        if n_tris == 0 {
            continue;
        }
        let mut new_verts = Vec::with_capacity(n_tris * 3);
        let mut new_uv2 = Vec::with_capacity(n_tris * 3);
        let mut new_bent = if sm.bent_normals.len() == sm.vertices.len() {
            Vec::with_capacity(n_tris * 3)
        } else {
            Vec::new()
        };
        let mut new_idxs = Vec::with_capacity(n_tris * 3);

        for tri in sm.indices.chunks_exact(3) {
            let cell_id = tri_cursor / 2;
            let upper = (tri_cursor % 2) == 1;
            tri_cursor += 1;

            let gx = cell_id % grid;
            let gy = cell_id / grid;
            let u0 = gx as f32 * cell_w + pad;
            let v0 = gy as f32 * cell_w + pad;
            let u1 = (gx + 1) as f32 * cell_w - pad;
            let v1 = (gy + 1) as f32 * cell_w - pad;

            let uv2_tri = if !upper {
                [[u0, v0], [u1 - pad * 0.5, v0], [u0, v1 - pad * 0.5]]
            } else {
                [[u1, v1], [u0 + pad * 0.5, v1], [u1, v0 + pad * 0.5]]
            };

            let base = new_verts.len() as u32;
            for k in 0..3 {
                let oi = tri[k] as usize;
                new_verts.push(sm.vertices[oi]);
                new_uv2.push(uv2_tri[k]);
                if !new_bent.is_empty() {
                    new_bent.push(sm.bent_normals[oi]);
                }
                new_idxs.push(base + k as u32);
            }
        }

        total_verts += new_verts.len();
        sm.vertices = new_verts;
        sm.indices = new_idxs;
        sm.uv2 = new_uv2;
        sm.bent_normals = new_bent;
    }

    mesh.stats.total_vertices = total_verts;
    total_tris
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AtlasPackReport {
    pub atlas_size: u32,
    pub tiles_packed: usize,
    pub draw_calls_before: usize,
    pub draw_calls_after: usize,
    pub diffuse_atlas: String,
    pub normal_atlas: String,
    pub roughness_atlas: String,
}

/// Pack all submesh textures (both disk files and `proc://` virtual textures) into a single
/// 1-Draw-Call PBR texture atlas (`diffuse`, `normal`, `roughness`), remap UVs cleanly, and merge submeshes.
pub fn pack_single_atlas(
    mesh: &mut TreeMesh,
    atlas_size: u32,
    out_dir: &Path,
    stem: &str,
) -> Result<AtlasPackReport, String> {
    let draw_calls_before = mesh.submeshes.iter().filter(|s| !s.indices.is_empty()).count();
    if draw_calls_before == 0 {
        return Err("Cannot pack atlas for empty mesh".into());
    }
    let size = atlas_size.clamp(256, 4096);
    std::fs::create_dir_all(out_dir).map_err(|e| format!("Failed creating atlas dir: {e}"))?;

    // Collect unique material slots
    let mut slot_keys: Vec<(Option<String>, Option<String>, Option<String>, [u8; 3])> = Vec::new();
    let mut submesh_slot = Vec::with_capacity(mesh.submeshes.len());
    let mut key_map: HashMap<(Option<String>, [u8; 3]), usize> = HashMap::new();

    for sm in &mesh.submeshes {
        let rgb = [
            (sm.base_color[0].clamp(0.0, 1.0) * 255.0) as u8,
            (sm.base_color[1].clamp(0.0, 1.0) * 255.0) as u8,
            (sm.base_color[2].clamp(0.0, 1.0) * 255.0) as u8,
        ];
        let k = (sm.texture_diffuse.clone(), rgb);
        let idx = *key_map.entry(k).or_insert_with(|| {
            let id = slot_keys.len();
            slot_keys.push((sm.texture_diffuse.clone(), sm.texture_normal.clone(), sm.texture_roughness.clone(), rgb));
            id
        });
        submesh_slot.push(idx);
    }

    let n_tiles = slot_keys.len().max(1);
    let grid = (n_tiles as f32).sqrt().ceil() as u32;
    let tile_px = (size / grid).max(32);
    let actual_size = tile_px * grid;
    let pad = (tile_px / 32).clamp(2, 8);
    let inner_px = tile_px.saturating_sub(pad * 2).max(16);

    let mut diff_atlas = RgbaImage::from_pixel(actual_size, actual_size, Rgba([0, 0, 0, 0]));
    let mut norm_atlas = RgbaImage::from_pixel(actual_size, actual_size, Rgba([128, 128, 255, 255]));
    let mut rough_atlas = RgbaImage::from_pixel(actual_size, actual_size, Rgba([180, 180, 180, 255]));

    for (ti, (d_opt, n_opt, r_opt, rgb)) in slot_keys.iter().enumerate() {
        let gx = (ti as u32) % grid;
        let gy = (ti as u32) / grid;
        let ox = gx * tile_px;
        let oy = gy * tile_px;

        let diff_im = d_opt
            .as_deref()
            .and_then(proc_tex::load_any_texture_rgba)
            .map(|im| image::imageops::resize(&im, inner_px, inner_px, FilterType::Triangle))
            .unwrap_or_else(|| RgbaImage::from_pixel(inner_px, inner_px, Rgba([rgb[0], rgb[1], rgb[2], 255])));

        let norm_im = n_opt
            .as_deref()
            .and_then(proc_tex::load_any_texture_rgba)
            .map(|im| image::imageops::resize(&im, inner_px, inner_px, FilterType::Triangle))
            .unwrap_or_else(|| RgbaImage::from_pixel(inner_px, inner_px, Rgba([128, 128, 255, 255])));

        let rough_im = r_opt
            .as_deref()
            .and_then(proc_tex::load_any_texture_rgba)
            .map(|im| image::imageops::resize(&im, inner_px, inner_px, FilterType::Triangle))
            .unwrap_or_else(|| RgbaImage::from_pixel(inner_px, inner_px, Rgba([185, 185, 185, 255])));

        // Blit with clamped edge-bleed gutter to avoid mipmap seams
        for py in 0..tile_px {
            let sy = py.saturating_sub(pad).min(inner_px - 1);
            for px in 0..tile_px {
                let sx = px.saturating_sub(pad).min(inner_px - 1);
                diff_atlas.put_pixel(ox + px, oy + py, *diff_im.get_pixel(sx, sy));
                norm_atlas.put_pixel(ox + px, oy + py, *norm_im.get_pixel(sx, sy));
                rough_atlas.put_pixel(ox + px, oy + py, *rough_im.get_pixel(sx, sy));
            }
        }
    }

    let diff_p = out_dir.join(format!("{stem}_atlas_diffuse.png"));
    let norm_p = out_dir.join(format!("{stem}_atlas_normal.png"));
    let rough_p = out_dir.join(format!("{stem}_atlas_roughness.png"));
    diff_atlas.save(&diff_p).map_err(|e| format!("Failed saving diffuse atlas: {e}"))?;
    norm_atlas.save(&norm_p).map_err(|e| format!("Failed saving normal atlas: {e}"))?;
    rough_atlas.save(&rough_p).map_err(|e| format!("Failed saving roughness atlas: {e}"))?;

    // Merge all submeshes into 1 draw call, wrapping tiled UVs cleanly into each atlas tile
    let mut merged_v: Vec<Vertex> = Vec::with_capacity(mesh.stats.total_vertices);
    let mut merged_i: Vec<u32> = Vec::with_capacity(mesh.stats.total_triangles * 3);
    let mut merged_uv2: Vec<[f32; 2]> = Vec::new();
    let mut merged_bent: Vec<[f32; 3]> = Vec::new();
    let all_have_uv2 = mesh.submeshes.iter().all(|s| s.vertices.is_empty() || s.uv2.len() == s.vertices.len());
    let all_have_bent = mesh.submeshes.iter().all(|s| s.vertices.is_empty() || s.bent_normals.len() == s.vertices.len());
    let mut any_alpha = false;

    for (si, sm) in mesh.submeshes.iter().enumerate() {
        if sm.indices.is_empty() {
            continue;
        }
        if sm.alpha_test {
            any_alpha = true;
        }
        let ti = submesh_slot[si] as u32;
        let gx = ti % grid;
        let gy = ti / grid;
        let u_min = (gx * tile_px + pad) as f32 / actual_size as f32;
        let v_min = (gy * tile_px + pad) as f32 / actual_size as f32;
        let u_span = inner_px as f32 / actual_size as f32;
        let v_span = inner_px as f32 / actual_size as f32;

        let base = merged_v.len() as u32;
        for (vi, v) in sm.vertices.iter().enumerate() {
            let mut nv = *v;
            let u01 = nv.uv[0].rem_euclid(1.0);
            let v01 = nv.uv[1].rem_euclid(1.0);
            nv.uv = [u_min + u01 * u_span, v_min + v01 * v_span];
            merged_v.push(nv);
            if all_have_uv2 {
                merged_uv2.push(sm.uv2[vi]);
            }
            if all_have_bent {
                merged_bent.push(sm.bent_normals[vi]);
            }
        }
        for &idx in &sm.indices {
            merged_i.push(base + idx);
        }
    }

    mesh.submeshes = vec![SubMesh {
        name: format!("{stem}_Atlased"),
        kind: PartKind::Mesh,
        generator_index: 0,
        vertices: merged_v,
        indices: merged_i,
        base_color: [1.0, 1.0, 1.0],
        texture_diffuse: Some(diff_p.to_string_lossy().into_owned()),
        texture_normal: Some(norm_p.to_string_lossy().into_owned()),
        texture_roughness: Some(rough_p.to_string_lossy().into_owned()),
        texture_translucency: None,
        alpha_test: any_alpha,
        double_sided: any_alpha,
        uv2: merged_uv2,
        bent_normals: merged_bent,
    }];

    Ok(AtlasPackReport {
        atlas_size: actual_size,
        tiles_packed: n_tiles,
        draw_calls_before,
        draw_calls_after: 1,
        diffuse_atlas: diff_p.to_string_lossy().into_owned(),
        normal_atlas: norm_p.to_string_lossy().into_owned(),
        roughness_atlas: rough_p.to_string_lossy().into_owned(),
    })
}
