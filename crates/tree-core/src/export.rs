//! Exporters for Wavefront OBJ+MTL, Autodesk FBX (ASCII 7.4), glTF 2.0 Binary (.glb), and native JSON projects.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::mesh::{SubMesh, TreeMesh};
use crate::params::{ExportSettings, TreeProject};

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

fn copy_submesh_textures(sm: &SubMesh, out_dir: &Path, cfg: &ExportSettings, copied: &mut Vec<String>) -> Option<String> {
    if !cfg.export_textures {
        return None;
    }
    let mut copied_diff = None;
    for (idx, opt_path) in [
        &sm.texture_diffuse,
        &sm.texture_normal,
        &sm.texture_roughness,
        &sm.texture_translucency,
    ]
    .iter()
    .enumerate()
    {
        if let Some(src_str) = opt_path {
            let src = Path::new(src_str);
            if src.is_file() {
                if let Some(fname) = src.file_name() {
                    let dst = out_dir.join(fname);
                    if !dst.exists() {
                        let _ = fs::copy(src, &dst);
                    }
                    let dst_s = dst.to_string_lossy().into_owned();
                    if !copied.contains(&dst_s) {
                        copied.push(dst_s);
                    }
                    if idx == 0 {
                        copied_diff = Some(fname.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    copied_diff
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
    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating output dir: {e}"))?;
    }

    match ext.as_str() {
        "obj" => export_obj(mesh, cfg, &final_path),
        "fbx" => export_fbx_ascii(mesh, cfg, &final_path),
        "glb" | "gltf" => export_glb(mesh, cfg, &final_path),
        other => Err(format!("Unsupported export format '{other}'. Supported: obj, fbx, glb")),
    }
}

pub fn export_obj(mesh: &TreeMesh, cfg: &ExportSettings, path: &Path) -> Result<ExportReport, String> {
    let out_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("tree");
    let mtl_name = format!("{stem}.mtl");
    let mtl_path = out_dir.join(&mtl_name);

    let mut obj = String::with_capacity(mesh.stats.total_vertices * 48);
    let mut mtl = String::with_capacity(1024);
    let mut files = vec![path.to_string_lossy().into_owned(), mtl_path.to_string_lossy().into_owned()];

    let _ = writeln!(obj, "# Exported by nyades-tree");
    let _ = writeln!(obj, "mtllib {mtl_name}");

    let mut v_offset = 1usize;
    for (si, sm) in mesh.submeshes.iter().enumerate() {
        let mat_name = format!("mat_{si}_{}", sanitize_ident(&sm.name));
        let diff_file = copy_submesh_textures(sm, out_dir, cfg, &mut files);

        let _ = writeln!(mtl, "newmtl {mat_name}");
        let _ = writeln!(mtl, "Kd {:.4} {:.4} {:.4}", sm.base_color[0], sm.base_color[1], sm.base_color[2]);
        let _ = writeln!(mtl, "Ka 0.1000 0.1000 0.1000");
        let _ = writeln!(mtl, "Ks 0.0500 0.0500 0.0500");
        let _ = writeln!(mtl, "d 1.0");
        if let Some(df) = diff_file {
            let _ = writeln!(mtl, "map_Kd {df}");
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

pub fn export_fbx_ascii(mesh: &TreeMesh, cfg: &ExportSettings, path: &Path) -> Result<ExportReport, String> {
    let out_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut files = vec![path.to_string_lossy().into_owned()];
    let mut s = String::with_capacity(mesh.stats.total_vertices * 64 + 4096);

    s.push_str("; FBX 7.4.0 project file\n; Generated by nyades-tree\n");
    s.push_str("FBXHeaderExtension:  {\n\tFBXHeaderVersion: 1003\n\tFBXVersion: 7400\n\tCreator: \"nyades-tree\"\n}\n");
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

        // Normals
        let _ = write!(s, "\t\tLayerElementNormal: 0 {{\n\t\t\tVersion: 101\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n\t\t\tNormals: *{} {{\n\t\t\t\ta: ", sm.vertices.len() * 3);
        for (vi, v) in sm.vertices.iter().enumerate() {
            let (_, n) = transform_pos_norm(v.pos, v.normal, cfg);
            if vi > 0 { s.push(','); }
            let _ = write!(s, "{:.5},{:.5},{:.5}", n[0], n[1], n[2]);
        }
        s.push_str("\n\t\t\t}\n\t\t}\n");

        // UVs
        let _ = write!(s, "\t\tLayerElementUV: 0 {{\n\t\t\tVersion: 101\n\t\t\tName: \"UVMap\"\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n\t\t\tUV: *{} {{\n\t\t\t\ta: ", sm.vertices.len() * 2);
        for (vi, v) in sm.vertices.iter().enumerate() {
            let uv = transform_uv(v.uv, cfg);
            if vi > 0 { s.push(','); }
            let _ = write!(s, "{:.5},{:.5}", uv[0], 1.0 - uv[1]);
        }
        s.push_str("\n\t\t\t}\n\t\t}\n");

        // Vertex colors (wind + AO when export_wind is enabled)
        let _ = write!(s, "\t\tLayerElementColor: 0 {{\n\t\t\tVersion: 101\n\t\t\tName: \"Color\"\n\t\t\tMappingInformationType: \"ByVertice\"\n\t\t\tReferenceInformationType: \"Direct\"\n\t\t\tColors: *{} {{\n\t\t\t\ta: ", sm.vertices.len() * 4);
        for (vi, v) in sm.vertices.iter().enumerate() {
            if vi > 0 { s.push(','); }
            if cfg.export_wind {
                let b = if cfg.inv_wind_blue { 1.0 - v.wind[2] } else { v.wind[2] };
                let _ = write!(s, "{:.4},{:.4},{:.4},{:.4}", v.wind[0], v.wind[1], b, v.wind[3]);
            } else {
                let _ = write!(s, "{:.4},{:.4},{:.4},{:.4}", v.color[0], v.color[1], v.color[2], v.color[3]);
            }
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
        format: "fbx".into(),
        primary_file: path.to_string_lossy().into_owned(),
        primary_bytes: bytes,
        files,
        triangles: mesh.stats.total_triangles,
        vertices: mesh.stats.total_vertices,
        height_m: mesh.stats.height_m,
    })
}

/// Export a clean, self-contained binary glTF 2.0 (.glb) file.
pub fn export_glb(mesh: &TreeMesh, cfg: &ExportSettings, path: &Path) -> Result<ExportReport, String> {
    let mut bin: Vec<u8> = Vec::with_capacity(mesh.stats.total_vertices * 48);
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials = Vec::new();
    let mut primitives = Vec::new();

    let align4 = |b: &mut Vec<u8>| {
        while b.len() % 4 != 0 {
            b.push(0);
        }
    };

    for (si, sm) in mesh.submeshes.iter().enumerate() {
        if sm.indices.is_empty() || sm.vertices.is_empty() {
            continue;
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
            col_data.push(v.color);
        }

        // Helper to push bufferView + accessor
        let mut add_bv = |bytes: &[u8], target: u32| -> usize {
            align4(&mut bin);
            let offset = bin.len();
            bin.extend_from_slice(bytes);
            let idx = buffer_views.len();
            buffer_views.push(serde_json::json!({
                "buffer": 0,
                "byteOffset": offset,
                "byteLength": bytes.len(),
                "target": target,
            }));
            idx
        };

        let bv_pos = add_bv(bytemuck::cast_slice(&pos_data), 34962);
        let acc_pos = accessors.len();
        accessors.push(serde_json::json!({
            "bufferView": bv_pos, "componentType": 5126, "count": pos_data.len(), "type": "VEC3",
            "min": pmin, "max": pmax
        }));

        let bv_nrm = add_bv(bytemuck::cast_slice(&nrm_data), 34962);
        let acc_nrm = accessors.len();
        accessors.push(serde_json::json!({
            "bufferView": bv_nrm, "componentType": 5126, "count": nrm_data.len(), "type": "VEC3"
        }));

        let bv_uv = add_bv(bytemuck::cast_slice(&uv_data), 34962);
        let acc_uv = accessors.len();
        accessors.push(serde_json::json!({
            "bufferView": bv_uv, "componentType": 5126, "count": uv_data.len(), "type": "VEC2"
        }));

        let bv_col = add_bv(bytemuck::cast_slice(&col_data), 34962);
        let acc_col = accessors.len();
        accessors.push(serde_json::json!({
            "bufferView": bv_col, "componentType": 5126, "count": col_data.len(), "type": "VEC4"
        }));

        let bv_idx = add_bv(bytemuck::cast_slice(&sm.indices), 34963);
        let acc_idx = accessors.len();
        accessors.push(serde_json::json!({
            "bufferView": bv_idx, "componentType": 5125, "count": sm.indices.len(), "type": "SCALAR"
        }));

        let mat_idx = materials.len();
        materials.push(serde_json::json!({
            "name": format!("mat_{si}_{}", sanitize_ident(&sm.name)),
            "doubleSided": sm.double_sided,
            "alphaMode": if sm.alpha_test { "MASK" } else { "OPAQUE" },
            "pbrMetallicRoughness": {
                "baseColorFactor": [sm.base_color[0], sm.base_color[1], sm.base_color[2], 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.85
            }
        }));

        primitives.push(serde_json::json!({
            "attributes": {
                "POSITION": acc_pos,
                "NORMAL": acc_nrm,
                "TEXCOORD_0": acc_uv,
                "COLOR_0": acc_col
            },
            "indices": acc_idx,
            "material": mat_idx
        }));
    }

    align4(&mut bin);
    let gltf = serde_json::json!({
        "asset": { "version": "2.0", "generator": "nyades-tree" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": "Tree" }],
        "meshes": [{ "name": "Tree", "primitives": primitives }],
        "materials": materials,
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": accessors
    });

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
        triangles: mesh.stats.total_triangles,
        vertices: mesh.stats.total_vertices,
        height_m: mesh.stats.height_m,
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
