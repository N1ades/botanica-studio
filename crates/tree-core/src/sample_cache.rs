//! Exact 1-to-1 Tree It sample cache (.obj/.mtl -> zero-copy binary .ntreemesh for <1ms loading).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::mesh::{BoundingBox, PartKind, PolygonStats, SubMesh, TreeMesh, Vertex};

const MAGIC: &[u8; 8] = b"NTMESH01";

/// Default cache directory where 1-to-1 exported Tree It samples live.
/// Checks `BOTANICA_SAMPLE_CACHE` (or legacy `NYADES_TREE_SAMPLE_CACHE`), then `<exe_dir>/sample_cache`, `<exe_dir>/../../sample_cache`, and `./sample_cache`.
pub fn default_sample_cache_dir() -> PathBuf {
    if let Ok(d) = std::env::var("BOTANICA_SAMPLE_CACHE").or_else(|_| std::env::var("NYADES_TREE_SAMPLE_CACHE")) {
        return PathBuf::from(d);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let direct = dir.join("sample_cache");
            if direct.is_dir() {
                return direct;
            }
            if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                let ws = root.join("sample_cache");
                if ws.is_dir() {
                    return ws;
                }
            }
        }
    }
    PathBuf::from("sample_cache")
}

/// Canonical cache stem for a `.tre` path relative to `samples Library` (or file stem).
pub fn sample_cache_key(tre_path: &Path) -> String {
    let norm = tre_path.to_string_lossy().replace('/', "\\");
    let lower = norm.to_ascii_lowercase();
    let rel = if let Some(idx) = lower.find("samples library\\") {
        &norm[idx + "samples library\\".len()..]
    } else {
        tre_path.file_name().and_then(|s| s.to_str()).unwrap_or("sample.tre")
    };
    let no_ext = rel.strip_suffix(".tre").or_else(|| rel.strip_suffix(".TRE")).unwrap_or(rel);
    no_ext
        .chars()
        .map(|c| match c {
            '\\' | '/' => '_',
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => c.to_ascii_lowercase(),
            _ => '_',
        })
        .collect()
}

pub fn cached_mesh_path(cache_dir: &Path, tre_path: &Path) -> PathBuf {
    cache_dir.join(format!("{}.ntreemesh", sample_cache_key(tre_path)))
}

pub fn cached_obj_path(cache_dir: &Path, tre_path: &Path) -> PathBuf {
    let key = sample_cache_key(tre_path);
    cache_dir.join("raw_obj").join(&key).join(format!("{key}.obj"))
}

/// Write a `TreeMesh` to a flat binary `.ntreemesh` file for sub-millisecond deserialization.
pub fn save_binary_mesh(mesh: &TreeMesh, path: &Path) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let mut buf: Vec<u8> = Vec::with_capacity(64 * 1024);
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&(mesh.submeshes.len() as u32).to_le_bytes());

    let write_str = |b: &mut Vec<u8>, s: &str| {
        let bytes = s.as_bytes();
        b.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        b.extend_from_slice(bytes);
    };
    let write_opt_str = |b: &mut Vec<u8>, s: &Option<String>| {
        if let Some(v) = s {
            write_str(b, v);
        } else {
            b.extend_from_slice(&0u32.to_le_bytes());
        }
    };

    for sm in &mesh.submeshes {
        write_str(&mut buf, &sm.name);
        let kind_u8: u8 = match sm.kind {
            PartKind::Trunk => 0,
            PartKind::Branch => 1,
            PartKind::Branchlet => 2,
            PartKind::Leaf => 3,
            PartKind::Mesh => 4,
            PartKind::Imposter => 5,
        };
        buf.push(kind_u8);
        buf.push(u8::from(sm.alpha_test));
        buf.push(u8::from(sm.double_sided));
        buf.push(0);
        for c in sm.base_color {
            buf.extend_from_slice(&c.to_le_bytes());
        }
        write_opt_str(&mut buf, &sm.texture_diffuse);
        write_opt_str(&mut buf, &sm.texture_normal);
        write_opt_str(&mut buf, &sm.texture_roughness);
        write_opt_str(&mut buf, &sm.texture_translucency);

        buf.extend_from_slice(&(sm.vertices.len() as u32).to_le_bytes());
        buf.extend_from_slice(bytemuck::cast_slice(&sm.vertices));
        buf.extend_from_slice(&(sm.indices.len() as u32).to_le_bytes());
        buf.extend_from_slice(bytemuck::cast_slice(&sm.indices));
    }

    std::fs::write(path, &buf).map_err(|e| format!("Failed writing {}: {e}", path.display()))
}

/// Relocate cached texture paths when the workspace or `sample_cache` directory is moved/renamed.
fn relocate_cached_texture(raw: Option<String>, mesh_path: &Path) -> Option<String> {
    let s = raw?;
    if s.is_empty() || s.starts_with("proc://") || Path::new(&s).is_file() {
        return Some(s);
    }
    let cache_dir = mesh_path.parent().unwrap_or_else(|| Path::new("."));
    let lower = s.to_ascii_lowercase();
    for marker in ["sample_cache\\", "sample_cache/"] {
        if let Some(pos) = lower.find(marker) {
            let tail = &s[pos + marker.len()..];
            let cand = cache_dir.join(tail.replace('\\', "/"));
            if cand.is_file() {
                return Some(cand.to_string_lossy().into_owned());
            }
        }
    }
    if let (Some(stem), Some(fname)) = (mesh_path.file_stem(), Path::new(&s).file_name()) {
        let cand = cache_dir.join("raw_obj").join(stem).join(fname);
        if cand.is_file() {
            return Some(cand.to_string_lossy().into_owned());
        }
    }
    Some(s)
}

/// Load a binary `.ntreemesh` file (typical speed: 0.1–0.6 ms!).
pub fn load_binary_mesh(path: &Path) -> Result<TreeMesh, String> {
    let t0 = std::time::Instant::now();
    let data = std::fs::read(path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    if data.len() < 12 || &data[0..8] != MAGIC {
        return Err(format!("Invalid .ntreemesh magic in {}", path.display()));
    }
    let mut cur = 8usize;

    let read_u32 = |c: &mut usize| -> Result<u32, String> {
        if *c + 4 > data.len() {
            return Err("Unexpected EOF".into());
        }
        let v = u32::from_le_bytes(data[*c..*c + 4].try_into().unwrap());
        *c += 4;
        Ok(v)
    };
    let read_str = |c: &mut usize| -> Result<String, String> {
        let len = read_u32(c)? as usize;
        if *c + len > data.len() {
            return Err("Unexpected EOF in string".into());
        }
        let s = String::from_utf8_lossy(&data[*c..*c + len]).into_owned();
        *c += len;
        Ok(s)
    };
    let read_opt_str = |c: &mut usize| -> Result<Option<String>, String> {
        let s = read_str(c)?;
        Ok(if s.is_empty() { None } else { Some(s) })
    };

    let count = read_u32(&mut cur)? as usize;
    let mut submeshes = Vec::with_capacity(count);
    let mut bbox = BoundingBox::empty();
    let mut stats = PolygonStats::default();

    for idx in 0..count {
        let name = read_str(&mut cur)?;
        if cur + 4 + 12 > data.len() {
            return Err("Unexpected EOF in submesh header".into());
        }
        let kind = match data[cur] {
            0 => PartKind::Trunk,
            1 => PartKind::Branch,
            2 => PartKind::Branchlet,
            3 => PartKind::Leaf,
            4 => PartKind::Mesh,
            _ => PartKind::Imposter,
        };
        let alpha_test = data[cur + 1] != 0;
        let double_sided = data[cur + 2] != 0;
        cur += 4;

        let mut base_color = [1.0f32; 3];
        for c in &mut base_color {
            *c = f32::from_le_bytes(data[cur..cur + 4].try_into().unwrap());
            cur += 4;
        }
        let texture_diffuse = relocate_cached_texture(read_opt_str(&mut cur)?, path);
        let texture_normal = relocate_cached_texture(read_opt_str(&mut cur)?, path);
        let texture_roughness = relocate_cached_texture(read_opt_str(&mut cur)?, path);
        let texture_translucency = relocate_cached_texture(read_opt_str(&mut cur)?, path);

        let vcount = read_u32(&mut cur)? as usize;
        let vbytes = vcount * std::mem::size_of::<Vertex>();
        if cur + vbytes > data.len() {
            return Err("Unexpected EOF in vertices".into());
        }
        let mut vertices = vec![Vertex::default(); vcount];
        bytemuck::cast_slice_mut::<Vertex, u8>(&mut vertices).copy_from_slice(&data[cur..cur + vbytes]);
        cur += vbytes;

        let icount = read_u32(&mut cur)? as usize;
        let ibytes = icount * 4;
        if cur + ibytes > data.len() {
            return Err("Unexpected EOF in indices".into());
        }
        let mut indices = vec![0u32; icount];
        bytemuck::cast_slice_mut::<u32, u8>(&mut indices).copy_from_slice(&data[cur..cur + ibytes]);
        cur += ibytes;

        for v in &vertices {
            bbox.include(v.pos);
        }
        let tris = indices.len() / 3;
        stats.total_vertices += vertices.len();
        stats.total_triangles += tris;
        match kind {
            PartKind::Trunk => stats.trunk_triangles += tris,
            PartKind::Branch => stats.branch_triangles += tris,
            PartKind::Branchlet => stats.branchlet_triangles += tris,
            PartKind::Leaf => stats.leaf_triangles += tris,
            PartKind::Mesh | PartKind::Imposter => stats.mesh_triangles += tris,
        }

        submeshes.push(SubMesh {
            name,
            kind,
            generator_index: idx,
            vertices,
            indices,
            base_color,
            texture_diffuse,
            texture_normal,
            texture_roughness,
            texture_translucency,
            alpha_test,
            double_sided,
            uv2: Vec::new(),
            bent_normals: Vec::new(),
        });
    }

    let sz = bbox.size();
    stats.width_m = sz[0];
    stats.height_m = sz[1];
    stats.depth_m = sz[2];
    stats.build_time_us = t0.elapsed().as_micros() as u64;

    Ok(TreeMesh {
        submeshes,
        bbox,
        stats,
        branch_anchors: Vec::new(),
    })
}

/// Parse a multi-material Wavefront OBJ + MTL exported by Tree It into a meter-scaled `TreeMesh`.
/// Tree It exports vertices in centimeters (100 units = 1.0 m), so `scale_to_meters = 0.01`.
pub fn import_treeit_obj_to_mesh(obj_path: &Path, scale_to_meters: f32) -> Result<TreeMesh, String> {
    let t0 = std::time::Instant::now();
    let text = std::fs::read_to_string(obj_path)
        .map_err(|e| format!("Failed reading OBJ {}: {e}", obj_path.display()))?;
    let base_dir = obj_path.parent().unwrap_or_else(|| Path::new("."));

    // 1) Parse companion MTL if referenced
    let mut mtl_map: HashMap<String, (Option<String>, [f32; 3])> = HashMap::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(mtl_name) = l.strip_prefix("mtllib ") {
            let mtl_path = base_dir.join(mtl_name.trim());
            if let Ok(mtl_txt) = std::fs::read_to_string(&mtl_path) {
                parse_mtl(&mtl_txt, base_dir, &mut mtl_map);
            }
        }
    }

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(8192);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(8192);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(8192);

    struct Acc {
        name: String,
        mtl: String,
        verts: Vec<Vertex>,
        idxs: Vec<u32>,
        dedup: HashMap<(u32, u32, u32), u32>,
    }

    let mut groups: Vec<Acc> = Vec::new();
    let mut cur_mtl = String::from("default");
    let mut cur_group = String::from("mesh");
    let mut active_idx: Option<usize> = None;

    let ensure_group = |groups: &mut Vec<Acc>, active: &mut Option<usize>, gname: &str, mtl: &str| -> usize {
        if let Some(i) = *active {
            if groups[i].mtl == mtl && groups[i].name == gname {
                return i;
            }
        }
        if let Some(pos) = groups.iter().position(|a| a.mtl == mtl) {
            *active = Some(pos);
            return pos;
        }
        groups.push(Acc {
            name: if !mtl.is_empty() && mtl != "default" { mtl.to_string() } else { gname.to_string() },
            mtl: mtl.to_string(),
            verts: Vec::new(),
            idxs: Vec::new(),
            dedup: HashMap::new(),
        });
        let idx = groups.len() - 1;
        *active = Some(idx);
        idx
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("v ") {
            let mut it = rest.split_whitespace();
            if let (Some(x), Some(y), Some(z)) = (it.next(), it.next(), it.next()) {
                if let (Ok(fx), Ok(fy), Ok(fz)) = (x.parse::<f32>(), y.parse::<f32>(), z.parse::<f32>()) {
                    positions.push([fx * scale_to_meters, fy * scale_to_meters, fz * scale_to_meters]);
                }
            }
        } else if let Some(rest) = line.strip_prefix("vn ") {
            let mut it = rest.split_whitespace();
            if let (Some(x), Some(y), Some(z)) = (it.next(), it.next(), it.next()) {
                if let (Ok(fx), Ok(fy), Ok(fz)) = (x.parse::<f32>(), y.parse::<f32>(), z.parse::<f32>()) {
                    let len = (fx * fx + fy * fy + fz * fz).sqrt();
                    if len.is_finite() && len > 1e-5 {
                        normals.push([fx / len, fy / len, fz / len]);
                    } else {
                        normals.push([0.0, 1.0, 0.0]);
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("vt ") {
            let mut it = rest.split_whitespace();
            if let (Some(u), Some(v)) = (it.next(), it.next()) {
                if let (Ok(fu), Ok(fv)) = (u.parse::<f32>(), v.parse::<f32>()) {
                    // Tree It exports OBJ with Flip V=1 by default; flip back to standard top-left PNG V=0..1
                    uvs.push([fu, 1.0 - fv]);
                }
            }
        } else if let Some(rest) = line.strip_prefix("usemtl ") {
            cur_mtl = rest.trim().to_string();
            ensure_group(&mut groups, &mut active_idx, &cur_group, &cur_mtl);
        } else if let Some(rest) = line.strip_prefix("g ").or_else(|| line.strip_prefix("o ")) {
            cur_group = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("f ") {
            let gi = ensure_group(&mut groups, &mut active_idx, &cur_group, &cur_mtl);
            let acc = &mut groups[gi];
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if tokens.len() < 3 {
                continue;
            }
            let mut face_v = Vec::with_capacity(tokens.len());
            for tok in tokens {
                let mut parts = tok.split('/');
                let vi = parts.next().and_then(|s| s.parse::<isize>().ok()).unwrap_or(1);
                let ti = parts.next().and_then(|s| s.parse::<isize>().ok()).unwrap_or(0);
                let ni = parts.next().and_then(|s| s.parse::<isize>().ok()).unwrap_or(0);

                let pi = if vi < 0 { (positions.len() as isize + vi).max(0) as usize } else { (vi - 1).max(0) as usize };
                let ui = if ti < 0 { (uvs.len() as isize + ti).max(0) as usize } else if ti > 0 { (ti - 1) as usize } else { usize::MAX };
                let n_i = if ni < 0 { (normals.len() as isize + ni).max(0) as usize } else if ni > 0 { (ni - 1) as usize } else { usize::MAX };

                let key = (pi as u32, ui as u32, n_i as u32);
                let idx = if let Some(&existing) = acc.dedup.get(&key) {
                    existing
                } else {
                    let pos = *positions.get(pi).unwrap_or(&[0.0; 3]);
                    let uv = if ui < uvs.len() { uvs[ui] } else { [0.0, 0.0] };
                    let norm = if n_i < normals.len() { normals[n_i] } else { [0.0, 1.0, 0.0] };
                    let id = acc.verts.len() as u32;
                    acc.verts.push(Vertex {
                        pos,
                        normal: norm,
                        uv,
                        color: [1.0, 1.0, 1.0, 1.0],
                        wind: [0.0, 0.2, 0.0, 1.0],
                    });
                    acc.dedup.insert(key, id);
                    id
                };
                face_v.push(idx);
            }
            for k in 1..(face_v.len() - 1) {
                acc.idxs.extend_from_slice(&[face_v[0], face_v[k], face_v[k + 1]]);
            }
        }
    }

    let mut submeshes = Vec::with_capacity(groups.len());
    let mut bbox = BoundingBox::empty();
    let mut stats = PolygonStats::default();

    for (gi, acc) in groups.into_iter().enumerate() {
        if acc.idxs.is_empty() {
            continue;
        }
        let (tex_diff, kd) = mtl_map.get(&acc.mtl).cloned().unwrap_or((None, [0.8, 0.8, 0.8]));
        let has_alpha_tex = tex_diff.as_deref().map(texture_has_transparency).unwrap_or(false);
        let nl = format!("{} {}", acc.name, tex_diff.as_deref().unwrap_or("")).to_ascii_lowercase();
        let is_bark = nl.contains("bark") || nl.contains("stump") || nl.contains("stem") || nl.contains("trunk");
        let is_leaf = has_alpha_tex
            || nl.contains("leaf")
            || nl.contains("branch")
            || nl.contains("frond")
            || nl.contains("daisy")
            || nl.contains("imposter");
        let kind = if has_alpha_tex {
            PartKind::Leaf
        } else if is_bark {
            PartKind::Trunk
        } else if is_leaf {
            PartKind::Leaf
        } else if gi == 0 {
            PartKind::Trunk
        } else {
            PartKind::Leaf
        };

        // Resolve companion normal/roughness/translucency maps alongside diffuse PNG
        let (tex_norm, tex_rough, tex_trans) = find_companion_pbr_maps(tex_diff.as_deref());

        for v in &acc.verts {
            bbox.include(v.pos);
        }
        let tris = acc.idxs.len() / 3;
        stats.total_vertices += acc.verts.len();
        stats.total_triangles += tris;
        if kind == PartKind::Leaf {
            stats.leaf_triangles += tris;
        } else {
            stats.trunk_triangles += tris;
        }

        submeshes.push(SubMesh {
            name: acc.name,
            kind,
            generator_index: gi,
            vertices: acc.verts,
            indices: acc.idxs,
            base_color: kd,
            texture_diffuse: tex_diff,
            texture_normal: tex_norm,
            texture_roughness: tex_rough,
            texture_translucency: tex_trans,
            alpha_test: kind == PartKind::Leaf,
            double_sided: kind == PartKind::Leaf,
            uv2: Vec::new(),
            bent_normals: Vec::new(),
        });
    }

    let sz = bbox.size();
    stats.width_m = sz[0];
    stats.height_m = sz[1];
    stats.depth_m = sz[2];
    stats.build_time_us = t0.elapsed().as_micros() as u64;

    Ok(TreeMesh {
        submeshes,
        bbox,
        stats,
        branch_anchors: Vec::new(),
    })
}

fn parse_mtl(text: &str, base_dir: &Path, out: &mut HashMap<String, (Option<String>, [f32; 3])>) {
    let mut cur = String::new();
    let mut kd = [1.0f32; 3];
    let mut tex: Option<String> = None;

    let flush = |cur: &str, tex: &Option<String>, kd: [f32; 3], out: &mut HashMap<String, (Option<String>, [f32; 3])>| {
        if !cur.is_empty() {
            out.insert(cur.to_string(), (tex.clone(), kd));
        }
    };

    for raw in text.lines() {
        let l = raw.trim();
        if let Some(name) = l.strip_prefix("newmtl ") {
            flush(&cur, &tex, kd, out);
            cur = name.trim().to_string();
            kd = [1.0; 3];
            tex = None;
        } else if let Some(rest) = l.strip_prefix("Kd ") {
            let p: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if p.len() >= 3 {
                kd = [p[0], p[1], p[2]];
            }
        } else if let Some(rest) = l.strip_prefix("map_Kd ") {
            let fname = rest.trim();
            let cand = base_dir.join(fname);
            if cand.is_file() {
                tex = Some(cand.to_string_lossy().into_owned());
            } else {
                tex = Some(fname.to_string());
            }
        }
    }
    flush(&cur, &tex, kd, out);
}

fn find_companion_pbr_maps(diffuse: Option<&str>) -> (Option<String>, Option<String>, Option<String>) {
    let Some(diff) = diffuse else { return (None, None, None) };
    let p = Path::new(diff);
    let Some(parent) = p.parent() else { return (None, None, None) };
    let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { return (None, None, None) };
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("png");

    let find_suffix = |suffixes: &[&str]| -> Option<String> {
        for suf in suffixes {
            let cand = parent.join(format!("{stem}{suf}.{ext}"));
            if cand.is_file() {
                return Some(cand.to_string_lossy().into_owned());
            }
        }
        None
    };

    (
        find_suffix(&["_normal", "_Normal", "_n"]),
        find_suffix(&["_roughness", "_Roughness"]),
        find_suffix(&["_translucency", "_Translucency", "_transmission", "_Transmission"]),
    )
}

fn texture_has_transparency(path: &str) -> bool {
    let Ok(im) = image::open(Path::new(path)) else {
        return false;
    };
    let rgba = im.to_rgba8();
    let raw = rgba.as_raw();
    // Sample strided pixels fast (checks alpha channel < 235)
    let step = ((raw.len() / 4) / 2048).max(1) * 4;
    let mut i = 3usize;
    while i < raw.len() {
        if raw[i] < 235 {
            return true;
        }
        i += step;
    }
    false
}
