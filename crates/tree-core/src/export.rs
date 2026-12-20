//! Production exporters:
//!   - Wavefront OBJ + MTL (with materialized procedural or disk PBR textures)
//!   - Autodesk Binary FBX 7.4 (zlib-compressed, Blender/Unity/Unreal native!) + ASCII FBX 7.4 fallback
//!   - Self-contained Binary glTF 2.0 (.glb) with embedded PNG Diffuse + Normal textures + UV2 + Wind Colors
//!   - Single-File Multi-LOD Group Export (`LOD0..LOD3`) for both Binary FBX and GLB
//!   - Engine-specific Wind Vertex Color Profiles (Default, Unity Nature, Unreal PivotPainter, VRChat Poiyomi, Godot)

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use flate2::write::ZlibEncoder;
use flate2::Compression;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::atlas;
use crate::mesh::{SubMesh, TreeMesh, Vertex};
use crate::params::{ExportSettings, TreeProject, WindExportProfile};
use crate::proc_tex;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportReport {
    pub format: String,
    pub primary_file: String,
    pub primary_bytes: u64,
    pub files: Vec<String>,
    pub triangles: usize,
    pub vertices: usize,
    pub height_m: f32,
}

fn transform_pos_norm(pos: [f32; 3], norm: [f32; 3], cfg: &ExportSettings) -> ([f32; 3], [f32; 3]) {
    let scl = Vec3::new(
        cfg.export_scale_xyz[0] / 100.0,
        cfg.export_scale_xyz[1] / 100.0,
        cfg.export_scale_xyz[2] / 100.0,
    );
    let rot = Quat::from_euler(
        EulerRot::YXZ,
        cfg.export_angle_xyz[1].to_radians(),
        cfg.export_angle_xyz[0].to_radians(),
        cfg.export_angle_xyz[2].to_radians(),
    );
    let mut p = rot * (Vec3::from_array(pos) * scl);
    let mut n = (rot * Vec3::from_array(norm)).normalize_or(Vec3::Y);
    if !cfg.right_hand {
        p.z = -p.z;
        n.z = -n.z;
    }
    (p.to_array(), n.to_array())
}

fn transform_uv(uv: [f32; 2], cfg: &ExportSettings) -> [f32; 2] {
    [
        if cfg.flip_u { 1.0 - uv[0] } else { uv[0] },
        if cfg.flip_v { 1.0 - uv[1] } else { uv[1] },
    ]
}

/// Encode vertex color according to `ExportSettings::export_wind` & `wind_profile`.
fn encode_vertex_color(v: &Vertex, cfg: &ExportSettings, bbox_min: [f32; 3], bbox_sz: [f32; 3]) -> [f32; 4] {
    if !cfg.export_wind {
        return v.color;
    }
    let phase = v.wind[0].clamp(0.0, 1.0);
    let sway = v.wind[1].clamp(0.0, 1.0);
    let flutter = if cfg.inv_wind_blue { 1.0 - v.wind[2] } else { v.wind[2] }.clamp(0.0, 1.0);
    let ao = v.wind[3].clamp(0.0, 1.0);

    match cfg.wind_profile {
        WindExportProfile::Default => [phase, sway, flutter, ao],
        // Unity Nature / URP Foliage: R=AO, G=Phase, B=EdgeFlutter, A=MainSway
        WindExportProfile::UnityNature => [ao, phase, flutter, sway],
        // Unreal PivotPainter-style normalized height + radial pivot + bend weight + AO
        WindExportProfile::UnrealPivotPainter => {
            let nx = ((v.pos[0] - bbox_min[0]) / bbox_sz[0].max(0.1)).clamp(0.0, 1.0);
            let ny = ((v.pos[1] - bbox_min[1]) / bbox_sz[1].max(0.1)).clamp(0.0, 1.0);
            [nx, ny, sway.max(flutter), ao]
        }
        // VRChat Poiyomi / Silent Foliage: R=MainSway, G=Flutter, B=Phase, A=AO
        WindExportProfile::VrchatPoiyomi => [sway, flutter, phase, ao],
        // Godot Spatial foliage shader: R=Sway, G=Phase, B=Flutter, A=AO
        WindExportProfile::GodotSpatial => [sway, phase, flutter, ao],
    }
}

/// Copy a disk texture OR materialize a `proc://` virtual texture to PNG inside `out_dir`.
fn materialize_texture(src_str: &str, out_dir: &Path, copied: &mut Vec<String>) -> Option<String> {
    if proc_tex::is_proc_uri(src_str) {
        let img = proc_tex::resolve_proc_image(src_str)?;
        let fname = format!("{}.png", sanitize_ident(src_str.trim_start_matches("proc://")));
        let dst = out_dir.join(&fname);
        if !dst.exists() {
            let _ = img.save(&dst);
        }
        let dst_s = dst.to_string_lossy().into_owned();
        if !copied.contains(&dst_s) {
            copied.push(dst_s);
        }
        return Some(fname);
    }
    let src = Path::new(src_str);
    if src.is_file() {
        let fname = src.file_name()?.to_string_lossy().into_owned();
        let dst = out_dir.join(&fname);
        if !dst.exists() {
            let _ = fs::copy(src, &dst);
        }
        let dst_s = dst.to_string_lossy().into_owned();
        if !copied.contains(&dst_s) {
            copied.push(dst_s);
        }
        return Some(fname);
    }
    None
}

fn copy_submesh_textures(
    sm: &SubMesh,
    out_dir: &Path,
    cfg: &ExportSettings,
    copied: &mut Vec<String>,
) -> (Option<String>, Option<String>, Option<String>) {
    if !cfg.export_textures {
        return (None, None, None);
    }
    let diff = sm.texture_diffuse.as_deref().and_then(|s| materialize_texture(s, out_dir, copied));
    let norm = sm.texture_normal.as_deref().and_then(|s| materialize_texture(s, out_dir, copied));
    let rough = sm.texture_roughness.as_deref().and_then(|s| materialize_texture(s, out_dir, copied));
    let _ = sm.texture_translucency.as_deref().and_then(|s| materialize_texture(s, out_dir, copied));
    (diff, norm, rough)
}

/// Prepare a mesh copy applying optional Lightmap UV2 and 1-Draw-Call PBR Atlas packing if enabled in `cfg`.
fn prepare_export_mesh(mesh: &TreeMesh, cfg: &ExportSettings, out_dir: &Path, stem: &str) -> Result<TreeMesh, String> {
    let mut m = mesh.clone();
    if cfg.generate_lightmap_uv2 {
        let needs_uv2 = m.submeshes.iter().any(|s| !s.vertices.is_empty() && s.uv2.len() != s.vertices.len());
        if needs_uv2 {
            atlas::generate_lightmap_uv2(&mut m);
        }
    }
    if cfg.pack_single_atlas && m.submeshes.len() > 1 {
        let _ = atlas::pack_single_atlas(&mut m, cfg.atlas_size, out_dir, stem)?;
    }
    Ok(m)
}

pub fn export_mesh(mesh: &TreeMesh, cfg: &ExportSettings, output_path: &Path, format: Option<&str>) -> Result<ExportReport, String> {
    let ext = format
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .or_else(|| output_path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()))
        .unwrap_or_else(|| "obj".to_string());

    let final_path = if output_path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case(&ext)).unwrap_or(false) {
        output_path.to_path_buf()
    } else {
        output_path.with_extension(&ext)
    };
    let out_dir = final_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(out_dir).map_err(|e| format!("Failed creating output dir: {e}"))?;
    let stem = final_path.file_stem().and_then(|s| s.to_str()).unwrap_or("tree");

    let prepared = if cfg.generate_lightmap_uv2 || cfg.pack_single_atlas {
        prepare_export_mesh(mesh, cfg, out_dir, stem)?
    } else {
        mesh.clone()
    };

    match ext.as_str() {
        "obj" => export_obj(&prepared, cfg, &final_path),
        "fbx" => {
            if cfg.binary_fbx {
                export_fbx_binary(&[("Tree".to_string(), prepared)], cfg, &final_path)
            } else {
                export_fbx_ascii(&prepared, cfg, &final_path)
            }
        }
        "fbx_ascii" => export_fbx_ascii(&prepared, cfg, &final_path.with_extension("fbx")),
        "glb" | "gltf" => export_glb_group(&[("Tree".to_string(), prepared)], cfg, &final_path),
        other => Err(format!("Unsupported export format '{other}'. Supported: obj, fbx, glb")),
    }
}

/// Export multiple LOD meshes (`LOD0..LOD3`) into a SINGLE Unity/Unreal/Blender-ready Binary FBX or GLB file!
pub fn export_lod_group(
    lods: &[(String, TreeMesh)],
    cfg: &ExportSettings,
    output_path: &Path,
    format: Option<&str>,
) -> Result<ExportReport, String> {
    if lods.is_empty() {
        return Err("No LOD levels provided".into());
    }
    let ext = format
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .or_else(|| output_path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()))
        .unwrap_or_else(|| "fbx".to_string());
    let final_path = output_path.with_extension(&ext);
    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating output dir: {e}"))?;
    }
    match ext.as_str() {
        "fbx" => export_fbx_binary(lods, cfg, &final_path),
        "glb" | "gltf" => export_glb_group(lods, cfg, &final_path),
        other => Err(format!("Single-file LODGroup supports 'fbx' or 'glb', got '{other}'")),
    }
}

// =========================================================================
// Wavefront OBJ + MTL Exporter
// =========================================================================

pub fn export_obj(mesh: &TreeMesh, cfg: &ExportSettings, path: &Path) -> Result<ExportReport, String> {
    let out_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("tree");
    let mtl_name = format!("{stem}.mtl");
    let mtl_path = out_dir.join(&mtl_name);

    let mut obj = String::with_capacity(mesh.stats.total_vertices * 48);
    let mut mtl = String::with_capacity(1024);
    let mut files = vec![path.to_string_lossy().into_owned(), mtl_path.to_string_lossy().into_owned()];

    let _ = writeln!(obj, "# Exported by Botanica Studio v0.8");
    let _ = writeln!(obj, "mtllib {mtl_name}");

    let mut v_offset = 1usize;
    for (si, sm) in mesh.submeshes.iter().enumerate() {
        let mat_name = format!("mat_{si}_{}", sanitize_ident(&sm.name));
        let (diff_file, norm_file, rough_file) = copy_submesh_textures(sm, out_dir, cfg, &mut files);

        let _ = writeln!(mtl, "newmtl {mat_name}");
        let _ = writeln!(mtl, "Kd {:.4} {:.4} {:.4}", sm.base_color[0], sm.base_color[1], sm.base_color[2]);
        let _ = writeln!(mtl, "Ka 0.1000 0.1000 0.1000");
        let _ = writeln!(mtl, "Ks 0.0500 0.0500 0.0500");
        let _ = writeln!(mtl, "d 1.0");
        if let Some(df) = diff_file {
            let _ = writeln!(mtl, "map_Kd {df}");
            if sm.alpha_test {
                let _ = writeln!(mtl, "map_d {df}");
            }
        }
        if let Some(nf) = norm_file {
            let _ = writeln!(mtl, "map_Bump {nf}");
        }
        if let Some(rf) = rough_file {
            let _ = writeln!(mtl, "map_Pr {rf}");
        }
        let _ = writeln!(mtl);

        let _ = writeln!(obj, "g {}", sanitize_ident(&sm.name));
        let _ = writeln!(obj, "usemtl {mat_name}");
        for v in &sm.vertices {
            let (p, _) = transform_pos_norm(v.pos, v.normal, cfg);
            let _ = writeln!(obj, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
        }
        for v in &sm.vertices {
            let uv = transform_uv(v.uv, cfg);
            let _ = writeln!(obj, "vt {:.6} {:.6}", uv[0], 1.0 - uv[1]);
        }
        for v in &sm.vertices {
            let (_, n) = transform_pos_norm(v.pos, v.normal, cfg);
            let _ = writeln!(obj, "vn {:.6} {:.6} {:.6}", n[0], n[1], n[2]);
        }
        for tri in sm.indices.chunks_exact(3) {
            let a = v_offset + tri[0] as usize;
            let b = v_offset + tri[1] as usize;
            let c = v_offset + tri[2] as usize;
            let _ = writeln!(obj, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
        }
        v_offset += sm.vertices.len();
    }

    fs::write(path, obj.as_bytes()).map_err(|e| format!("Failed writing OBJ: {e}"))?;
    fs::write(&mtl_path, mtl.as_bytes()).map_err(|e| format!("Failed writing MTL: {e}"))?;

    let bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(ExportReport {
        format: "obj".into(),
        primary_file: path.to_string_lossy().into_owned(),
        primary_bytes: bytes,
        files,
        triangles: mesh.stats.total_triangles,
        vertices: mesh.stats.total_vertices,
        height_m: mesh.stats.height_m,
    })
}

// =========================================================================
// True Kaydara Binary FBX 7.4 Writer (Blender, Unity, Unreal Native!)
// =========================================================================

enum FbxProp {
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Raw(Vec<u8>),
    ArrF64(Vec<f64>),
    ArrI32(Vec<i32>),
}

struct FbxNode {
    name: String,
    props: Vec<FbxProp>,
    children: Vec<FbxNode>,
}

impl FbxNode {
    fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), props: Vec::new(), children: Vec::new() }
    }
    fn with_props(name: impl Into<String>, props: Vec<FbxProp>) -> Self {
        Self { name: name.into(), props, children: Vec::new() }
    }
    fn push(&mut self, child: FbxNode) {
        self.children.push(child);
    }
}

fn write_fbx_prop(out: &mut Vec<u8>, prop: &FbxProp) {
    match prop {
        FbxProp::I32(v) => {
            out.push(b'I');
            out.extend_from_slice(&v.to_le_bytes());
        }
        FbxProp::I64(v) => {
            out.push(b'L');
            out.extend_from_slice(&v.to_le_bytes());
        }
        FbxProp::F64(v) => {
            out.push(b'D');
            out.extend_from_slice(&v.to_le_bytes());
        }
        FbxProp::Str(s) => {
            out.push(b'S');
            let b = s.as_bytes();
            out.extend_from_slice(&(b.len() as u32).to_le_bytes());
            out.extend_from_slice(b);
        }
        FbxProp::Raw(b) => {
            out.push(b'R');
            out.extend_from_slice(&(b.len() as u32).to_le_bytes());
            out.extend_from_slice(b);
        }
        FbxProp::ArrF64(arr) => {
            out.push(b'd');
            let raw: Vec<u8> = arr.iter().flat_map(|x| x.to_le_bytes()).collect();
            write_fbx_compressed_array(out, arr.len() as u32, &raw);
        }
        FbxProp::ArrI32(arr) => {
            out.push(b'i');
            let raw: Vec<u8> = arr.iter().flat_map(|x| x.to_le_bytes()).collect();
            write_fbx_compressed_array(out, arr.len() as u32, &raw);
        }
    }
}

fn write_fbx_compressed_array(out: &mut Vec<u8>, array_len: u32, raw_bytes: &[u8]) {
    if raw_bytes.len() > 256 {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        if enc.write_all(raw_bytes).is_ok() {
            if let Ok(compressed) = enc.finish() {
                if compressed.len() < raw_bytes.len() {
                    out.extend_from_slice(&array_len.to_le_bytes());
                    out.extend_from_slice(&1u32.to_le_bytes()); // encoding = 1 (zlib deflate)
                    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
                    out.extend_from_slice(&compressed);
                    return;
                }
            }
        }
    }
    out.extend_from_slice(&array_len.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // uncompressed
    out.extend_from_slice(&(raw_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(raw_bytes);
}

fn write_fbx_node(out: &mut Vec<u8>, node: &FbxNode) {
    let start_pos = out.len();
    // 13-byte header placeholder: end_offset(u32), num_props(u32), prop_list_len(u32), name_len(u8)
    out.extend_from_slice(&[0u8; 13]);
    let name_bytes = node.name.as_bytes();
    out[start_pos + 12] = name_bytes.len().min(255) as u8;
    out.extend_from_slice(&name_bytes[..name_bytes.len().min(255)]);

    let props_start = out.len();
    for p in &node.props {
        write_fbx_prop(out, p);
    }
    let prop_list_len = (out.len() - props_start) as u32;

    if !node.children.is_empty() {
        for child in &node.children {
            write_fbx_node(out, child);
        }
        // Null sentinel node (13 zero bytes) terminates nested child list
        out.extend_from_slice(&[0u8; 13]);
    }

    let end_offset = out.len() as u32;
    out[start_pos..start_pos + 4].copy_from_slice(&end_offset.to_le_bytes());
    out[start_pos + 4..start_pos + 8].copy_from_slice(&(node.props.len() as u32).to_le_bytes());
    out[start_pos + 8..start_pos + 12].copy_from_slice(&prop_list_len.to_le_bytes());
}

fn fbx_p70(name: &str, ty1: &str, ty2: &str, flags: &str, extra: Vec<FbxProp>) -> FbxNode {
    let mut props = vec![
        FbxProp::Str(name.into()),
        FbxProp::Str(ty1.into()),
        FbxProp::Str(ty2.into()),
        FbxProp::Str(flags.into()),
    ];
    props.extend(extra);
    FbxNode::with_props("P", props)
}

pub fn export_fbx_binary(
    lods: &[(String, TreeMesh)],
    cfg: &ExportSettings,
    path: &Path,
) -> Result<ExportReport, String> {
    let out_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut files = vec![path.to_string_lossy().into_owned()];
    let mut root_nodes = Vec::new();

    // 1. FBXHeaderExtension
    let mut hdr = FbxNode::new("FBXHeaderExtension");
    hdr.push(FbxNode::with_props("FBXHeaderVersion", vec![FbxProp::I32(1003)]));
    hdr.push(FbxNode::with_props("FBXVersion", vec![FbxProp::I32(7400)]));
    hdr.push(FbxNode::with_props("Creator", vec![FbxProp::Str("Botanica Studio v0.8".into())]));
    root_nodes.push(hdr);

    // 2. GlobalSettings (Y-up, meters: UnitScaleFactor = 100.0 cm/m)
    let mut gs = FbxNode::new("GlobalSettings");
    gs.push(FbxNode::with_props("Version", vec![FbxProp::I32(1000)]));
    let mut gs_p70 = FbxNode::new("Properties70");
    gs_p70.push(fbx_p70("UpAxis", "int", "Integer", "", vec![FbxProp::I32(1)]));
    gs_p70.push(fbx_p70("UpAxisSign", "int", "Integer", "", vec![FbxProp::I32(1)]));
    gs_p70.push(fbx_p70("FrontAxis", "int", "Integer", "", vec![FbxProp::I32(2)]));
    gs_p70.push(fbx_p70("FrontAxisSign", "int", "Integer", "", vec![FbxProp::I32(1)]));
    gs_p70.push(fbx_p70("CoordAxis", "int", "Integer", "", vec![FbxProp::I32(0)]));
    gs_p70.push(fbx_p70("CoordAxisSign", "int", "Integer", "", vec![FbxProp::I32(1)]));
    gs_p70.push(fbx_p70("UnitScaleFactor", "double", "Number", "", vec![FbxProp::F64(100.0)]));
    gs.push(gs_p70);
    root_nodes.push(gs);

    // 3. Objects + Connections
    let mut objects = FbxNode::new("Objects");
    let mut connections = FbxNode::new("Connections");
    let mut next_id: i64 = 100_000;
    let mut alloc_id = || {
        next_id += 1;
        next_id
    };

    let multi_lod = lods.len() > 1;
    let group_root_id = if multi_lod {
        let gid = alloc_id();
        let mut grp = FbxNode::with_props("Model", vec![
            FbxProp::I64(gid),
            FbxProp::Str("Tree_LODGroup\x00\x01Model".into()),
            FbxProp::Str("Null".into()),
        ]);
        grp.push(FbxNode::with_props("Version", vec![FbxProp::I32(232)]));
        objects.push(grp);
        connections.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(gid), FbxProp::I64(0)]));
        gid
    } else {
        0
    };

    let mut total_tris = 0usize;
    let mut total_verts = 0usize;
    let height_m = lods.first().map(|(_, m)| m.stats.height_m).unwrap_or(0.0);

    for (lod_idx, (lod_tag, mesh)) in lods.iter().enumerate() {
        let bb_min = mesh.bbox.min;
        let bb_sz = mesh.bbox.size();
        let lod_parent_id = if multi_lod {
            let lid = alloc_id();
            let mut lnode = FbxNode::with_props("Model", vec![
                FbxProp::I64(lid),
                FbxProp::Str(format!("Tree_{}\x00\x01Model", sanitize_ident(lod_tag))),
                FbxProp::Str("Null".into()),
            ]);
            lnode.push(FbxNode::with_props("Version", vec![FbxProp::I32(232)]));
            objects.push(lnode);
            connections.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(lid), FbxProp::I64(group_root_id)]));
            lid
        } else {
            0
        };

        for (si, sm) in mesh.submeshes.iter().enumerate() {
            if sm.indices.is_empty() || sm.vertices.is_empty() {
                continue;
            }
            if lod_idx == 0 {
                total_tris += sm.indices.len() / 3;
                total_verts += sm.vertices.len();
            }

            let geo_id = alloc_id();
            let mod_id = alloc_id();
            let mat_id = alloc_id();
            let gname = if multi_lod {
                format!("{}_{}_{}", sanitize_ident(lod_tag), si, sanitize_ident(&sm.name))
            } else {
                format!("{}_{}", sanitize_ident(&sm.name), si)
            };

            let (diff_file, norm_file, _) = copy_submesh_textures(sm, out_dir, cfg, &mut files);

            // Geometry
            let mut geo = FbxNode::with_props("Geometry", vec![
                FbxProp::I64(geo_id),
                FbxProp::Str(format!("{gname}\x00\x01Geometry")),
                FbxProp::Str("Mesh".into()),
            ]);

            let mut verts_f64 = Vec::with_capacity(sm.vertices.len() * 3);
            let mut norms_f64 = Vec::with_capacity(sm.vertices.len() * 3);
            let mut uvs_f64 = Vec::with_capacity(sm.vertices.len() * 2);
            let mut cols_f64 = Vec::with_capacity(sm.vertices.len() * 4);
            for v in &sm.vertices {
                let (p, n) = transform_pos_norm(v.pos, v.normal, cfg);
                verts_f64.extend_from_slice(&[p[0] as f64, p[1] as f64, p[2] as f64]);
                norms_f64.extend_from_slice(&[n[0] as f64, n[1] as f64, n[2] as f64]);
                let uv = transform_uv(v.uv, cfg);
                uvs_f64.extend_from_slice(&[uv[0] as f64, (1.0 - uv[1]) as f64]);
                let c = encode_vertex_color(v, cfg, bb_min, bb_sz);
                cols_f64.extend_from_slice(&[c[0] as f64, c[1] as f64, c[2] as f64, c[3] as f64]);
            }

            let mut pvi = Vec::with_capacity(sm.indices.len());
            for tri in sm.indices.chunks_exact(3) {
                pvi.push(tri[0] as i32);
                pvi.push(tri[1] as i32);
                pvi.push(-(tri[2] as i32) - 1);
            }

            geo.push(FbxNode::with_props("Vertices", vec![FbxProp::ArrF64(verts_f64)]));
            geo.push(FbxNode::with_props("PolygonVertexIndex", vec![FbxProp::ArrI32(pvi)]));
            geo.push(FbxNode::with_props("GeometryVersion", vec![FbxProp::I32(124)]));

            // LayerElementNormal
            let mut le_n = FbxNode::with_props("LayerElementNormal", vec![FbxProp::I32(0)]);
            le_n.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
            le_n.push(FbxNode::with_props("Name", vec![FbxProp::Str("".into())]));
            le_n.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByVertice".into())]));
            le_n.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("Direct".into())]));
            le_n.push(FbxNode::with_props("Normals", vec![FbxProp::ArrF64(norms_f64)]));
            geo.push(le_n);

            // LayerElementUV 0 (Albedo/PBR UV0)
            let mut le_uv0 = FbxNode::with_props("LayerElementUV", vec![FbxProp::I32(0)]);
            le_uv0.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
            le_uv0.push(FbxNode::with_props("Name", vec![FbxProp::Str("UVMap".into())]));
            le_uv0.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByVertice".into())]));
            le_uv0.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("Direct".into())]));
            le_uv0.push(FbxNode::with_props("UV", vec![FbxProp::ArrF64(uvs_f64)]));
            geo.push(le_uv0);

            // Optional LayerElementUV 1 (Lightmap UV2)
            let has_uv2 = sm.uv2.len() == sm.vertices.len();
            if has_uv2 {
                let mut uv2_f64 = Vec::with_capacity(sm.uv2.len() * 2);
                for u2 in &sm.uv2 {
                    uv2_f64.extend_from_slice(&[u2[0] as f64, (1.0 - u2[1]) as f64]);
                }
                let mut le_uv1 = FbxNode::with_props("LayerElementUV", vec![FbxProp::I32(1)]);
                le_uv1.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
                le_uv1.push(FbxNode::with_props("Name", vec![FbxProp::Str("LightmapUV2".into())]));
                le_uv1.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByVertice".into())]));
                le_uv1.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("Direct".into())]));
                le_uv1.push(FbxNode::with_props("UV", vec![FbxProp::ArrF64(uv2_f64)]));
                geo.push(le_uv1);
            }

            // LayerElementColor (Wind + AO)
            let mut le_col = FbxNode::with_props("LayerElementColor", vec![FbxProp::I32(0)]);
            le_col.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
            le_col.push(FbxNode::with_props("Name", vec![FbxProp::Str("WindAO".into())]));
            le_col.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByVertice".into())]));
            le_col.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("Direct".into())]));
            le_col.push(FbxNode::with_props("Colors", vec![FbxProp::ArrF64(cols_f64)]));
            geo.push(le_col);

            // LayerElementMaterial
            let mut le_mat = FbxNode::with_props("LayerElementMaterial", vec![FbxProp::I32(0)]);
            le_mat.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
            le_mat.push(FbxNode::with_props("Name", vec![FbxProp::Str("".into())]));
            le_mat.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("AllSame".into())]));
            le_mat.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("IndexToDirect".into())]));
            le_mat.push(FbxNode::with_props("Materials", vec![FbxProp::ArrI32(vec![0])]));
            geo.push(le_mat);

            // Layer 0
            let mut layer0 = FbxNode::with_props("Layer", vec![FbxProp::I32(0)]);
            layer0.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
            for (ty, ti) in [
                ("LayerElementNormal", 0),
                ("LayerElementUV", 0),
                ("LayerElementColor", 0),
                ("LayerElementMaterial", 0),
            ] {
                let mut le = FbxNode::new("LayerElement");
                le.push(FbxNode::with_props("Type", vec![FbxProp::Str(ty.into())]));
                le.push(FbxNode::with_props("TypedIndex", vec![FbxProp::I32(ti)]));
                layer0.push(le);
            }
            geo.push(layer0);

            if has_uv2 {
                let mut layer1 = FbxNode::with_props("Layer", vec![FbxProp::I32(1)]);
                layer1.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
                let mut le = FbxNode::new("LayerElement");
                le.push(FbxNode::with_props("Type", vec![FbxProp::Str("LayerElementUV".into())]));
                le.push(FbxNode::with_props("TypedIndex", vec![FbxProp::I32(1)]));
                layer1.push(le);
                geo.push(layer1);
            }

            objects.push(geo);

            // Model
            let mut model = FbxNode::with_props("Model", vec![
                FbxProp::I64(mod_id),
                FbxProp::Str(format!("{gname}\x00\x01Model")),
                FbxProp::Str("Mesh".into()),
            ]);
            model.push(FbxNode::with_props("Version", vec![FbxProp::I32(232)]));
            model.push(FbxNode::with_props("Shading", vec![FbxProp::I32(1)]));
            objects.push(model);

            // Material
            let mut mat = FbxNode::with_props("Material", vec![
                FbxProp::I64(mat_id),
                FbxProp::Str(format!("mat_{gname}\x00\x01Material")),
                FbxProp::Str("".into()),
            ]);
            mat.push(FbxNode::with_props("Version", vec![FbxProp::I32(102)]));
            mat.push(FbxNode::with_props("ShadingModel", vec![FbxProp::Str("phong".into())]));
            let mut mp70 = FbxNode::new("Properties70");
            mp70.push(fbx_p70(
                "DiffuseColor",
                "Color",
                "",
                "A",
                vec![
                    FbxProp::F64(sm.base_color[0] as f64),
                    FbxProp::F64(sm.base_color[1] as f64),
                    FbxProp::F64(sm.base_color[2] as f64),
                ],
            ));
            mat.push(mp70);
            objects.push(mat);

            // Texture + Video nodes for Diffuse & Normal
            let attach_fbx_tex = |fname: &str, prop_slot: &str, alloc: &mut dyn FnMut() -> i64, objs: &mut FbxNode, conns: &mut FbxNode| {
                let tex_id = alloc();
                let vid_id = alloc();
                let mut vid = FbxNode::with_props("Video", vec![
                    FbxProp::I64(vid_id),
                    FbxProp::Str(format!("{fname}\x00\x01Video")),
                    FbxProp::Str("Clip".into()),
                ]);
                vid.push(FbxNode::with_props("Type", vec![FbxProp::Str("Clip".into())]));
                vid.push(FbxNode::with_props("FileName", vec![FbxProp::Str(fname.into())]));
                vid.push(FbxNode::with_props("RelativeFilename", vec![FbxProp::Str(fname.into())]));
                if cfg.embed_textures {
                    let full_p = out_dir.join(fname);
                    if let Ok(bytes) = fs::read(&full_p) {
                        vid.push(FbxNode::with_props("Content", vec![FbxProp::Raw(bytes)]));
                    }
                }
                objs.push(vid);

                let mut tex = FbxNode::with_props("Texture", vec![
                    FbxProp::I64(tex_id),
                    FbxProp::Str(format!("tex_{fname}\x00\x01Texture")),
                    FbxProp::Str("".into()),
                ]);
                tex.push(FbxNode::with_props("Type", vec![FbxProp::Str("TextureVideoClip".into())]));
                tex.push(FbxNode::with_props("Version", vec![FbxProp::I32(202)]));
                tex.push(FbxNode::with_props("TextureName", vec![FbxProp::Str(format!("tex_{fname}\x00\x01Texture"))]));
                tex.push(FbxNode::with_props("FileName", vec![FbxProp::Str(fname.into())]));
                tex.push(FbxNode::with_props("RelativeFilename", vec![FbxProp::Str(fname.into())]));
                objs.push(tex);

                conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(vid_id), FbxProp::I64(tex_id)]));
                conns.push(FbxNode::with_props("C", vec![
                    FbxProp::Str("OP".into()),
                    FbxProp::I64(tex_id),
                    FbxProp::I64(mat_id),
                    FbxProp::Str(prop_slot.into()),
                ]));
            };

            if let Some(ref df) = diff_file {
                attach_fbx_tex(df, "DiffuseColor", &mut alloc_id, &mut objects, &mut connections);
            }
            if let Some(ref nf) = norm_file {
                attach_fbx_tex(nf, "NormalMap", &mut alloc_id, &mut objects, &mut connections);
            }

            connections.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(mod_id), FbxProp::I64(lod_parent_id)]));
            connections.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(geo_id), FbxProp::I64(mod_id)]));
            connections.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(mat_id), FbxProp::I64(mod_id)]));
        }
    }

    root_nodes.push(objects);
    root_nodes.push(connections);

    // Assemble Kaydara FBX Binary 7.4 stream
    let mut bytes = Vec::with_capacity(total_verts * 48 + 4096);
    bytes.extend_from_slice(b"Kaydara FBX Binary  \x00\x1a\x00");
    bytes.extend_from_slice(&7400u32.to_le_bytes());
    for node in &root_nodes {
        write_fbx_node(&mut bytes, node);
    }
    // Root sentinel (13 zero bytes) + minimal standard FBX 7.4 binary footer padding
    bytes.extend_from_slice(&[0u8; 13]);
    let pad = (16 - (bytes.len() % 16)) % 16;
    bytes.resize(bytes.len() + pad, 0);
    bytes.extend_from_slice(&[0xFA, 0xBC, 0xAB, 0x09, 0xD0, 0xC8, 0xD4, 0x66, 0xB1, 0x76, 0xFB, 0x83, 0x1C, 0xF7, 0x26, 0x7E]);
    bytes.extend_from_slice(&[0u8; 124]);

    fs::write(path, &bytes).map_err(|e| format!("Failed writing Binary FBX: {e}"))?;
    Ok(ExportReport {
        format: "fbx_binary".into(),
        primary_file: path.to_string_lossy().into_owned(),
        primary_bytes: bytes.len() as u64,
        files,
        triangles: total_tris,
        vertices: total_verts,
        height_m,
    })
}

pub fn export_fbx_ascii(mesh: &TreeMesh, cfg: &ExportSettings, path: &Path) -> Result<ExportReport, String> {
    let out_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut files = vec![path.to_string_lossy().into_owned()];
    let mut s = String::with_capacity(mesh.stats.total_vertices * 64 + 4096);
    let bb_min = mesh.bbox.min;
    let bb_sz = mesh.bbox.size();

    s.push_str("; FBX 7.4.0 project file\n; Generated by Botanica Studio v0.8\n");
    s.push_str("FBXHeaderExtension:  {\n\tFBXHeaderVersion: 1003\n\tFBXVersion: 7400\n\tCreator: \"Botanica Studio\"\n}\n");
    s.push_str("GlobalSettings:  {\n\tVersion: 1000\n\tProperties70:  {\n\t\tP: \"UpAxis\", \"int\", \"Integer\", \"\",1\n\t\tP: \"UnitScaleFactor\", \"double\", \"Number\", \"\",100\n\t}\n}\n");
    s.push_str("Objects:  {\n");

    let mut conn = String::new();
    for (si, sm) in mesh.submeshes.iter().enumerate() {
        let _ = copy_submesh_textures(sm, out_dir, cfg, &mut files);
        let geo_id = 100000 + si * 10 + 1;
        let mod_id = 100000 + si * 10 + 2;
        let mat_id = 100000 + si * 10 + 3;
        let gname = sanitize_ident(&sm.name);

        let _ = writeln!(s, "\tGeometry: {geo_id}, \"Geometry::{gname}\", \"Mesh\" {{");
        let _ = write!(s, "\t\tVertices: *{} {{\n\t\t\ta: ", sm.vertices.len() * 3);
        for (vi, v) in sm.vertices.iter().enumerate() {
            let (p, _) = transform_pos_norm(v.pos, v.normal, cfg);
            if vi > 0 { s.push(','); }
            let _ = write!(s, "{:.5},{:.5},{:.5}", p[0], p[1], p[2]);
        }
        s.push_str("\n\t\t}\n");

        let _ = write!(s, "\t\tPolygonVertexIndex: *{} {{\n\t\t\ta: ", sm.indices.len());
        for (ti, tri) in sm.indices.chunks_exact(3).enumerate() {
            if ti > 0 { s.push(','); }
            let last_neg = -(tri[2] as i64) - 1;
            let _ = write!(s, "{},{},{}", tri[0], tri[1], last_neg);
        }
        s.push_str("\n\t\t}\n");

        let _ = write!(s, "\t\tLayerElementNormal: 0 {{\n\t\t\tVersion: 101\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n\t\t\tNormals: *{} {{\n\t\t\t\ta: ", sm.vertices.len() * 3);
        for (vi, v) in sm.vertices.iter().enumerate() {
            let (_, n) = transform_pos_norm(v.pos, v.normal, cfg);
            if vi > 0 { s.push(','); }
            let _ = write!(s, "{:.5},{:.5},{:.5}", n[0], n[1], n[2]);
        }
        s.push_str("\n\t\t\t}\n\t\t}\n");

        let _ = write!(s, "\t\tLayerElementUV: 0 {{\n\t\t\tVersion: 101\n\t\t\tName: \"UVMap\"\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n\t\t\tUV: *{} {{\n\t\t\t\ta: ", sm.vertices.len() * 2);
        for (vi, v) in sm.vertices.iter().enumerate() {
            let uv = transform_uv(v.uv, cfg);
            if vi > 0 { s.push(','); }
            let _ = write!(s, "{:.5},{:.5}", uv[0], 1.0 - uv[1]);
        }
        s.push_str("\n\t\t\t}\n\t\t}\n");

        let _ = write!(s, "\t\tLayerElementColor: 0 {{\n\t\t\tVersion: 101\n\t\t\tName: \"Color\"\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n\t\t\tColors: *{} {{\n\t\t\t\ta: ", sm.vertices.len() * 4);
        for (vi, v) in sm.vertices.iter().enumerate() {
            if vi > 0 { s.push(','); }
            let c = encode_vertex_color(v, cfg, bb_min, bb_sz);
            let _ = write!(s, "{:.4},{:.4},{:.4},{:.4}", c[0], c[1], c[2], c[3]);
        }
        s.push_str("\n\t\t\t}\n\t\t}\n");

        s.push_str("\t\tLayer: 0 {\n\t\t\tVersion: 100\n\t\t\tLayerElement:  {\n\t\t\t\tType: \"LayerElementNormal\"\n\t\t\t\tTypedIndex: 0\n\t\t\t}\n\t\t\tLayerElement:  {\n\t\t\t\tType: \"LayerElementUV\"\n\t\t\t\tTypedIndex: 0\n\t\t\t}\n\t\t\tLayerElement:  {\n\t\t\t\tType: \"LayerElementColor\"\n\t\t\t\tTypedIndex: 0\n\t\t\t}\n\t\t}\n\t}\n");

        let _ = writeln!(s, "\tModel: {mod_id}, \"Model::{gname}\", \"Mesh\" {{\n\t\tVersion: 232\n\t}}");
        let _ = writeln!(
            s,
            "\tMaterial: {mat_id}, \"Material::mat_{gname}\", \"\" {{\n\t\tVersion: 102\n\t\tShadingModel: \"lambert\"\n\t\tProperties70:  {{\n\t\t\tP: \"DiffuseColor\", \"Color\", \"\", \"A\",{:.4},{:.4},{:.4}\n\t\t}}\n\t}}",
            sm.base_color[0], sm.base_color[1], sm.base_color[2]
        );
        let _ = writeln!(conn, "\tC: \"OO\",{mod_id},0");
        let _ = writeln!(conn, "\tC: \"OO\",{geo_id},{mod_id}");
        let _ = writeln!(conn, "\tC: \"OO\",{mat_id},{mod_id}");
    }
    s.push_str("}\nConnections:  {\n");
    s.push_str(&conn);
    s.push_str("}\n");

    fs::write(path, s.as_bytes()).map_err(|e| format!("Failed writing FBX: {e}"))?;
    let bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(ExportReport {
        format: "fbx_ascii".into(),
        primary_file: path.to_string_lossy().into_owned(),
        primary_bytes: bytes,
        files,
        triangles: mesh.stats.total_triangles,
        vertices: mesh.stats.total_vertices,
        height_m: mesh.stats.height_m,
    })
}

// =========================================================================
// Self-Contained glTF 2.0 Binary (.glb) with Embedded PBR Textures & LODs
// =========================================================================

pub fn export_glb(mesh: &TreeMesh, cfg: &ExportSettings, path: &Path) -> Result<ExportReport, String> {
    export_glb_group(&[("Tree".to_string(), mesh.clone())], cfg, path)
}

pub fn export_glb_group(
    lods: &[(String, TreeMesh)],
    cfg: &ExportSettings,
    path: &Path,
) -> Result<ExportReport, String> {
    let mut bin: Vec<u8> = Vec::with_capacity(65536);
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials = Vec::new();
    let mut images = Vec::new();
    let mut textures = Vec::new();
    let mut tex_cache: HashMap<String, usize> = HashMap::new();
    let mut meshes_json = Vec::new();
    let mut nodes_json = Vec::new();
    let mut scene_nodes = Vec::new();

    let align4 = |b: &mut Vec<u8>| {
        while b.len() % 4 != 0 {
            b.push(0);
        }
    };

    let mut add_bv_raw = |bytes: &[u8], target: Option<u32>| -> usize {
        align4(&mut bin);
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        let idx = buffer_views.len();
        let mut obj = serde_json::json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            obj["target"] = serde_json::json!(t);
        }
        buffer_views.push(obj);
        idx
    };

    let mut total_tris = 0usize;
    let mut total_verts = 0usize;
    let height_m = lods.first().map(|(_, m)| m.stats.height_m).unwrap_or(0.0);

    for (lod_idx, (lod_tag, mesh)) in lods.iter().enumerate() {
        let bb_min = mesh.bbox.min;
        let bb_sz = mesh.bbox.size();
        let mut primitives = Vec::new();

        for (si, sm) in mesh.submeshes.iter().enumerate() {
            if sm.indices.is_empty() || sm.vertices.is_empty() {
                continue;
            }
            if lod_idx == 0 {
                total_tris += sm.indices.len() / 3;
                total_verts += sm.vertices.len();
            }

            let mut pos_data: Vec<[f32; 3]> = Vec::with_capacity(sm.vertices.len());
            let mut nrm_data: Vec<[f32; 3]> = Vec::with_capacity(sm.vertices.len());
            let mut uv_data: Vec<[f32; 2]> = Vec::with_capacity(sm.vertices.len());
            let mut col_data: Vec<[f32; 4]> = Vec::with_capacity(sm.vertices.len());
            let mut pmin = [f32::INFINITY; 3];
            let mut pmax = [f32::NEG_INFINITY; 3];

            for v in &sm.vertices {
                let (p, n) = transform_pos_norm(v.pos, v.normal, cfg);
                for k in 0..3 {
                    pmin[k] = pmin[k].min(p[k]);
                    pmax[k] = pmax[k].max(p[k]);
                }
                pos_data.push(p);
                nrm_data.push(n);
                uv_data.push(transform_uv(v.uv, cfg));
                col_data.push(encode_vertex_color(v, cfg, bb_min, bb_sz));
            }

            let bv_pos = add_bv_raw(bytemuck::cast_slice(&pos_data), Some(34962));
            let acc_pos = accessors.len();
            accessors.push(serde_json::json!({
                "bufferView": bv_pos, "componentType": 5126, "count": pos_data.len(), "type": "VEC3",
                "min": pmin, "max": pmax
            }));

            let bv_nrm = add_bv_raw(bytemuck::cast_slice(&nrm_data), Some(34962));
            let acc_nrm = accessors.len();
            accessors.push(serde_json::json!({
                "bufferView": bv_nrm, "componentType": 5126, "count": nrm_data.len(), "type": "VEC3"
            }));

            let bv_uv = add_bv_raw(bytemuck::cast_slice(&uv_data), Some(34962));
            let acc_uv = accessors.len();
            accessors.push(serde_json::json!({
                "bufferView": bv_uv, "componentType": 5126, "count": uv_data.len(), "type": "VEC2"
            }));

            let acc_uv2 = if sm.uv2.len() == sm.vertices.len() {
                let bv = add_bv_raw(bytemuck::cast_slice(&sm.uv2), Some(34962));
                let a = accessors.len();
                accessors.push(serde_json::json!({
                    "bufferView": bv, "componentType": 5126, "count": sm.uv2.len(), "type": "VEC2"
                }));
                Some(a)
            } else {
                None
            };

            let bv_col = add_bv_raw(bytemuck::cast_slice(&col_data), Some(34962));
            let acc_col = accessors.len();
            accessors.push(serde_json::json!({
                "bufferView": bv_col, "componentType": 5126, "count": col_data.len(), "type": "VEC4"
            }));

            let bv_idx = add_bv_raw(bytemuck::cast_slice(&sm.indices), Some(34963));
            let acc_idx = accessors.len();
            accessors.push(serde_json::json!({
                "bufferView": bv_idx, "componentType": 5125, "count": sm.indices.len(), "type": "SCALAR"
            }));

            // Embed diffuse & normal PNG textures right into GLB BIN chunk!
            let mut embed_tex = |opt_uri: &Option<String>| -> Option<usize> {
                if !cfg.export_textures || !cfg.embed_textures {
                    return None;
                }
                let uri = opt_uri.as_deref()?;
                if let Some(&existing) = tex_cache.get(uri) {
                    return Some(existing);
                }
                let png_bytes = if proc_tex::is_proc_uri(uri) {
                    let img = proc_tex::resolve_proc_image(uri)?;
                    proc_tex::encode_png_bytes(&img).ok()?
                } else {
                    let p = Path::new(uri);
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    if ext == "png" {
                        fs::read(p).ok()?
                    } else {
                        let img = image::open(p).ok()?.to_rgba8();
                        proc_tex::encode_png_bytes(&img).ok()?
                    }
                };
                let bv = add_bv_raw(&png_bytes, None);
                let img_idx = images.len();
                images.push(serde_json::json!({
                    "bufferView": bv,
                    "mimeType": "image/png"
                }));
                let tex_idx = textures.len();
                textures.push(serde_json::json!({
                    "sampler": 0,
                    "source": img_idx
                }));
                tex_cache.insert(uri.to_string(), tex_idx);
                Some(tex_idx)
            };

            let diff_tex_idx = embed_tex(&sm.texture_diffuse);
            let norm_tex_idx = embed_tex(&sm.texture_normal);

            let mut pbr = serde_json::json!({
                "baseColorFactor": if diff_tex_idx.is_some() {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    [sm.base_color[0], sm.base_color[1], sm.base_color[2], 1.0]
                },
                "metallicFactor": 0.0,
                "roughnessFactor": if sm.alpha_test { 0.65 } else { 0.85 }
            });
            if let Some(ti) = diff_tex_idx {
                pbr["baseColorTexture"] = serde_json::json!({ "index": ti });
            }

            let mut mat = serde_json::json!({
                "name": format!("mat_{lod_idx}_{si}_{}", sanitize_ident(&sm.name)),
                "doubleSided": sm.double_sided,
                "alphaMode": if sm.alpha_test { "MASK" } else { "OPAQUE" },
                "pbrMetallicRoughness": pbr
            });
            if sm.alpha_test {
                mat["alphaCutoff"] = serde_json::json!(0.35);
            }
            if let Some(ni) = norm_tex_idx {
                mat["normalTexture"] = serde_json::json!({ "index": ni, "scale": 1.0 });
            }

            let mat_idx = materials.len();
            materials.push(mat);

            let mut attrs = serde_json::json!({
                "POSITION": acc_pos,
                "NORMAL": acc_nrm,
                "TEXCOORD_0": acc_uv,
                "COLOR_0": acc_col
            });
            if let Some(a2) = acc_uv2 {
                attrs["TEXCOORD_1"] = serde_json::json!(a2);
            }

            primitives.push(serde_json::json!({
                "attributes": attrs,
                "indices": acc_idx,
                "material": mat_idx
            }));
        }

        if !primitives.is_empty() {
            let mesh_idx = meshes_json.len();
            meshes_json.push(serde_json::json!({
                "name": lod_tag,
                "primitives": primitives
            }));
            let node_idx = nodes_json.len();
            nodes_json.push(serde_json::json!({
                "mesh": mesh_idx,
                "name": lod_tag
            }));
            scene_nodes.push(node_idx);
        }
    }

    align4(&mut bin);
    let mut gltf = serde_json::json!({
        "asset": { "version": "2.0", "generator": "Botanica Studio v0.8" },
        "scene": 0,
        "scenes": [{ "nodes": scene_nodes }],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials,
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": accessors
    });
    if !images.is_empty() {
        gltf["images"] = serde_json::Value::Array(images);
        gltf["textures"] = serde_json::Value::Array(textures);
        gltf["samplers"] = serde_json::json!([{
            "magFilter": 9729,
            "minFilter": 9987,
            "wrapS": 10497,
            "wrapT": 10497
        }]);
    }

    let mut json_bytes = serde_json::to_vec(&gltf).map_err(|e| e.to_string())?;
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes()); // JSON
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E4942u32.to_le_bytes()); // BIN\0
    glb.extend_from_slice(&bin);

    fs::write(path, &glb).map_err(|e| format!("Failed writing GLB: {e}"))?;
    Ok(ExportReport {
        format: "glb".into(),
        primary_file: path.to_string_lossy().into_owned(),
        primary_bytes: glb.len() as u64,
        files: vec![path.to_string_lossy().into_owned()],
        triangles: total_tris,
        vertices: total_verts,
        height_m,
    })
}

pub fn save_project_json(project: &TreeProject, path: &Path) -> Result<PathBuf, String> {
    let final_p = if path.extension().is_none() {
        path.with_extension("ntree.json")
    } else {
        path.to_path_buf()
    };
    if let Some(parent) = final_p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating dir: {e}"))?;
    }
    let data = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
    fs::write(&final_p, data).map_err(|e| format!("Failed writing project: {e}"))?;
    Ok(final_p)
}

pub fn load_project_json(path: &Path) -> Result<TreeProject, String> {
    let data = fs::read_to_string(path).map_err(|e| format!("Failed reading project: {e}"))?;
    serde_json::from_str(&data).map_err(|e| format!("Invalid project JSON: {e}"))
}

fn sanitize_ident(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if out.is_empty() { "part".into() } else { out }
}
