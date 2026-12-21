//! Zero-glue WebAssembly (`wasm32-unknown-unknown`) bridge for Botanica Studio Web.
//! Exports pure C-ABI functions with real 512x512 procedural PBR Diffuse + Normal textures
//! directly from `tree_core::proc_tex`, per-submesh draw ranges, LOD0-LOD3, and textured GLB export.

use std::cell::RefCell;
use std::collections::HashMap;

use tree_core::mesh::{generate_tree_mesh, TreeMesh};
use tree_core::params::TreeProject;
use tree_core::presets;
use tree_core::proc_tex;

struct CachedTex {
    width: u32,
    set: proc_tex::ProceduralPbrSet,
}

struct WasmState {
    project: TreeProject,
    mesh: TreeMesh,
    lod_level: u32,
    /// Interleaved vertex buffer for WebGL2 (16 f32 / vert = 64 bytes):
    /// `[x, y, z, nx, ny, nz, r, g, b, phase, sway, flutter, ao, u, v, pad]`
    vbuf: Vec<f32>,
    ibuf: Vec<u32>,
    tex_index: HashMap<String, usize>,
    textures: Vec<CachedTex>,
    stats_json: Vec<u8>,
    glb_bytes: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<Option<WasmState>> = const { RefCell::new(None) };
}

fn ensure_init() {
    STATE.with(|cell| {
        if cell.borrow().is_none() {
            let project = presets::preset_sakura();
            let mesh = generate_tree_mesh(&project);
            let mut st = WasmState {
                project,
                mesh,
                lod_level: 0,
                vbuf: Vec::new(),
                ibuf: Vec::new(),
                tex_index: HashMap::new(),
                textures: Vec::new(),
                stats_json: Vec::new(),
                glb_bytes: Vec::new(),
            };
            pack_buffers(&mut st);
            *cell.borrow_mut() = Some(st);
        }
    });
}

fn ensure_proc_texture(st: &mut WasmState, uri_opt: Option<&str>) -> i32 {
    let Some(raw) = uri_opt else {
        return -1;
    };
    let key = proc_tex::base_proc_uri(raw).to_ascii_lowercase();
    if !key.starts_with("proc://") {
        return -1;
    }
    if let Some(&id) = st.tex_index.get(&key) {
        return id as i32;
    }
    let Some(set) = proc_tex::get_or_synthesize_set(&key) else {
        return -1;
    };
    let id = st.textures.len();
    let width = set.diffuse.width();
    st.textures.push(CachedTex { width, set });
    st.tex_index.insert(key, id);
    id as i32
}

fn pack_buffers(st: &mut WasmState) {
    st.vbuf.clear();
    st.ibuf.clear();

    // Collect submesh texture IDs first to avoid overlapping mutable/immutable borrows of `st`.
    let sub_uris: Vec<Option<String>> = st
        .mesh
        .submeshes
        .iter()
        .map(|sm| sm.texture_diffuse.clone())
        .collect();
    let tex_ids: Vec<i32> = sub_uris
        .iter()
        .map(|u| ensure_proc_texture(st, u.as_deref()))
        .collect();

    let mut submeshes_meta = Vec::with_capacity(st.mesh.submeshes.len());

    for (si, sm) in st.mesh.submeshes.iter().enumerate() {
        if sm.indices.is_empty() || sm.vertices.is_empty() {
            continue;
        }
        let base_vert = (st.vbuf.len() / 16) as u32;
        let index_offset = st.ibuf.len();
        let tex_id = tex_ids[si];

        // Exact tint weighting matching Desktop OpenGL 3.3 (`glass_gl.rs`)
        let tint_weight: f32 = match sm.texture_diffuse.as_deref() {
            Some(p) if p.contains("petal_") => 1.0,
            Some(_) if sm.alpha_test => 0.36,
            Some(_) => 0.28,
            None => 1.0,
        };

        for v in &sm.vertices {
            // When untextured, preserve full vertex color * base_color; when textured, keep pure v.color for desktop-identical tint mix
            let (r, g, b) = if tex_id < 0 {
                (
                    (v.color[0] * sm.base_color[0]).clamp(0.0, 1.0),
                    (v.color[1] * sm.base_color[1]).clamp(0.0, 1.0),
                    (v.color[2] * sm.base_color[2]).clamp(0.0, 1.0),
                )
            } else {
                (
                    v.color[0].clamp(0.0, 1.0),
                    v.color[1].clamp(0.0, 1.0),
                    v.color[2].clamp(0.0, 1.0),
                )
            };
            st.vbuf.extend_from_slice(&[
                v.pos[0], v.pos[1], v.pos[2],
                v.normal[0], v.normal[1], v.normal[2],
                r, g, b,
                v.wind[0], v.wind[1], v.wind[2], v.wind[3],
                v.uv[0], v.uv[1], 0.0,
            ]);
        }
        for &idx in &sm.indices {
            st.ibuf.push(base_vert + idx);
        }

        submeshes_meta.push(serde_json::json!({
            "index_offset": index_offset,
            "index_count": sm.indices.len(),
            "tex_id": tex_id,
            "alpha_test": sm.alpha_test,
            "double_sided": sm.double_sided,
            "tint_weight": tint_weight,
        }));
    }

    let meta = serde_json::json!({
        "name": st.project.name,
        "triangles": st.mesh.stats.total_triangles,
        "vertices": st.mesh.stats.total_vertices,
        "draw_calls": submeshes_meta.len(),
        "lod_level": st.lod_level,
        "height_m": st.mesh.stats.height_m,
        "width_m": st.mesh.stats.width_m,
        "min": st.mesh.bbox.min,
        "max": st.mesh.bbox.max,
        "tex_count": st.textures.len(),
        "submeshes": submeshes_meta,
    });
    st.stats_json = meta.to_string().into_bytes();
}

fn rebuild_for_lod(st: &mut WasmState) {
    let mut p = st.project.clone();
    match st.lod_level {
        1 => {
            p.general.tree_poly_reduction = (p.general.tree_poly_reduction * 0.55).max(20.0);
            p.general.leaf_poly_reduction = (p.general.leaf_poly_reduction * 0.52).max(20.0);
        }
        2 => {
            p.general.tree_poly_reduction = (p.general.tree_poly_reduction * 0.28).max(14.0);
            p.general.leaf_poly_reduction = (p.general.leaf_poly_reduction * 0.26).max(14.0);
        }
        3 => {
            p.general.tree_poly_reduction = (p.general.tree_poly_reduction * 0.14).max(8.0);
            p.general.leaf_poly_reduction = (p.general.leaf_poly_reduction * 0.12).max(8.0);
        }
        _ => {}
    }
    st.mesh = generate_tree_mesh(&p);
    pack_buffers(st);
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_load_preset(ptr: *const u8, len: usize) -> i32 {
    ensure_init();
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    let name = std::str::from_utf8(slice).unwrap_or("sakura");
    let Ok(proj) = presets::build_preset(name) else {
        return -1;
    };
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.project = proj;
            st.lod_level = 0;
            rebuild_for_lod(st);
        }
    });
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_set_lod(level: u32) {
    ensure_init();
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.lod_level = level.min(3);
            rebuild_for_lod(st);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_update_params(
    seed: u32,
    scale_pct: f32,
    age: f32,
    season: f32,
    snow: f32,
    branch_count: u32,
    leaf_count: u32,
    space_col: u32,
) {
    ensure_init();
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.project.general.seed = seed.max(1);
            if scale_pct > 0.0 {
                st.project.general.global_tree_scale = scale_pct.clamp(50.0, 2000.0);
            }
            st.project.macro_env.age = age.clamp(0.0, 1.0);
            st.project.macro_env.season = season.clamp(0.0, 1.0);
            st.project.macro_env.snow_amount = snow.clamp(0.0, 1.0);
            if branch_count > 0 {
                if let Some(b) = st.project.branches.first_mut() {
                    b.count = branch_count.clamp(1, 64);
                }
            }
            if leaf_count > 0 {
                if let Some(l) = st.project.leaves.first_mut() {
                    l.count = leaf_count.clamp(1, 450);
                }
            }
            st.project.space_colonization.enabled = space_col != 0;
            rebuild_for_lod(st);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_vbuf_ptr() -> *const f32 {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.vbuf.as_ptr()).unwrap_or(std::ptr::null()))
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_vbuf_len() -> usize {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.vbuf.len()).unwrap_or(0))
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_ibuf_ptr() -> *const u32 {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.ibuf.as_ptr()).unwrap_or(std::ptr::null()))
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_ibuf_len() -> usize {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.ibuf.len()).unwrap_or(0))
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_stats_ptr() -> *const u8 {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.stats_json.as_ptr()).unwrap_or(std::ptr::null()))
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_stats_len() -> usize {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.stats_json.len()).unwrap_or(0))
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_tex_count() -> usize {
    ensure_init();
    STATE.with(|c| c.borrow().as_ref().map(|s| s.textures.len()).unwrap_or(0))
}

/// Ensure a procedural PBR texture URI (e.g. `proc://bark/moss_bed`) is synthesized and return its ID.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_ensure_tex(ptr: *const u8, len: usize) -> i32 {
    ensure_init();
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    let uri = std::str::from_utf8(slice).unwrap_or("");
    STATE.with(|cell| {
        cell.borrow_mut()
            .as_mut()
            .map(|st| ensure_proc_texture(st, Some(uri)))
            .unwrap_or(-1)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_tex_width(id: usize) -> u32 {
    ensure_init();
    STATE.with(|c| {
        c.borrow()
            .as_ref()
            .and_then(|s| s.textures.get(id))
            .map(|t| t.width)
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_tex_diffuse_ptr(id: usize) -> *const u8 {
    ensure_init();
    STATE.with(|c| {
        c.borrow()
            .as_ref()
            .and_then(|s| s.textures.get(id))
            .map(|t| t.set.diffuse.as_raw().as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_tex_normal_ptr(id: usize) -> *const u8 {
    ensure_init();
    STATE.with(|c| {
        c.borrow()
            .as_ref()
            .and_then(|s| s.textures.get(id))
            .map(|t| t.set.normal.as_raw().as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

/// Build an in-memory textured binary GLB 2.0 right inside WebAssembly for instant browser download.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_build_glb() -> usize {
    ensure_init();
    STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else { return 0; };
        st.glb_bytes = build_glb_in_memory(&st.mesh);
        st.glb_bytes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_glb_ptr() -> *const u8 {
    STATE.with(|c| c.borrow().as_ref().map(|s| s.glb_bytes.as_ptr()).unwrap_or(std::ptr::null()))
}

fn build_glb_in_memory(mesh: &TreeMesh) -> Vec<u8> {
    let mut bin = Vec::with_capacity(131072);
    let mut bvs = Vec::new();
    let mut accs = Vec::new();
    let mut mats = Vec::new();
    let mut prims = Vec::new();
    let mut images = Vec::new();
    let mut textures = Vec::new();
    let mut tex_cache: HashMap<String, usize> = HashMap::new();

    for (si, sm) in mesh.submeshes.iter().enumerate() {
        if sm.indices.is_empty() || sm.vertices.is_empty() {
            continue;
        }
        let mut pos = Vec::with_capacity(sm.vertices.len() * 3);
        let mut nrm = Vec::with_capacity(sm.vertices.len() * 3);
        let mut uv0 = Vec::with_capacity(sm.vertices.len() * 2);
        let mut col = Vec::with_capacity(sm.vertices.len() * 4);
        let mut pmin = [f32::INFINITY; 3];
        let mut pmax = [f32::NEG_INFINITY; 3];
        let has_proc = sm
            .texture_diffuse
            .as_deref()
            .map(proc_tex::is_proc_uri)
            .unwrap_or(false);

        for v in &sm.vertices {
            for k in 0..3 {
                pmin[k] = pmin[k].min(v.pos[k]);
                pmax[k] = pmax[k].max(v.pos[k]);
            }
            pos.extend_from_slice(&v.pos);
            nrm.extend_from_slice(&v.normal);
            uv0.extend_from_slice(&v.uv);
            if has_proc {
                col.extend_from_slice(&[v.wind[0], v.wind[1], v.wind[2], v.wind[3]]);
            } else {
                col.extend_from_slice(&[
                    (v.color[0] * sm.base_color[0]).clamp(0.0, 1.0),
                    (v.color[1] * sm.base_color[1]).clamp(0.0, 1.0),
                    (v.color[2] * sm.base_color[2]).clamp(0.0, 1.0),
                    1.0,
                ]);
            }
        }

        let mut add_bv = |bytes: &[u8], target: Option<u32>| -> usize {
            while bin.len() % 4 != 0 {
                bin.push(0);
            }
            let off = bin.len();
            bin.extend_from_slice(bytes);
            let i = bvs.len();
            let mut obj = serde_json::json!({
                "buffer": 0,
                "byteOffset": off,
                "byteLength": bytes.len()
            });
            if let Some(t) = target {
                obj["target"] = serde_json::json!(t);
            }
            bvs.push(obj);
            i
        };

        let to_u8 = |f: &[f32]| -> Vec<u8> { f.iter().flat_map(|x| x.to_le_bytes()).collect() };
        let bp = add_bv(&to_u8(&pos), Some(34962));
        let ap = accs.len();
        accs.push(serde_json::json!({ "bufferView": bp, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC3", "min": pmin, "max": pmax }));
        let bn = add_bv(&to_u8(&nrm), Some(34962));
        let an = accs.len();
        accs.push(serde_json::json!({ "bufferView": bn, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC3" }));
        let bu = add_bv(&to_u8(&uv0), Some(34962));
        let au = accs.len();
        accs.push(serde_json::json!({ "bufferView": bu, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC2" }));
        let bc = add_bv(&to_u8(&col), Some(34962));
        let ac = accs.len();
        accs.push(serde_json::json!({ "bufferView": bc, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC4" }));
        let idx_bytes: Vec<u8> = sm.indices.iter().flat_map(|x| x.to_le_bytes()).collect();
        let bi = add_bv(&idx_bytes, Some(34963));
        let ai = accs.len();
        accs.push(serde_json::json!({ "bufferView": bi, "componentType": 5125, "count": sm.indices.len(), "type": "SCALAR" }));

        let mut base_tex_idx: Option<usize> = None;
        if let Some(uri) = sm.texture_diffuse.as_deref() {
            let key = proc_tex::base_proc_uri(uri).to_ascii_lowercase();
            if key.starts_with("proc://") {
                if let Some(&existing) = tex_cache.get(&key) {
                    base_tex_idx = Some(existing);
                } else if let Some(set) = proc_tex::get_or_synthesize_set(&key) {
                    if let Ok(png) = proc_tex::encode_png_bytes(&set.diffuse) {
                        let bv_img = add_bv(&png, None);
                        let img_idx = images.len();
                        images.push(serde_json::json!({ "bufferView": bv_img, "mimeType": "image/png" }));
                        let t_idx = textures.len();
                        textures.push(serde_json::json!({ "source": img_idx, "sampler": 0 }));
                        tex_cache.insert(key, t_idx);
                        base_tex_idx = Some(t_idx);
                    }
                }
            }
        }

        let mi = mats.len();
        let mut pbr = serde_json::json!({
            "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
            "metallicFactor": 0.0,
            "roughnessFactor": 0.78
        });
        if let Some(ti) = base_tex_idx {
            pbr["baseColorTexture"] = serde_json::json!({ "index": ti });
        }
        let mut mat = serde_json::json!({
            "name": format!("mat_{si}"),
            "doubleSided": sm.double_sided,
            "pbrMetallicRoughness": pbr
        });
        if sm.alpha_test {
            mat["alphaMode"] = serde_json::json!("MASK");
            mat["alphaCutoff"] = serde_json::json!(0.40);
        }
        mats.push(mat);

        let mut attrs = serde_json::json!({
            "POSITION": ap,
            "NORMAL": an,
            "TEXCOORD_0": au
        });
        if !has_proc {
            attrs["COLOR_0"] = serde_json::json!(ac);
        }
        prims.push(serde_json::json!({
            "attributes": attrs,
            "indices": ai,
            "material": mi
        }));
    }

    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let mut gltf = serde_json::json!({
        "asset": { "version": "2.0", "generator": "botanica-studio-wasm-0.8.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": "BotanicaStudio" }],
        "meshes": [{ "name": "BotanicaStudio", "primitives": prims }],
        "materials": mats,
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": bvs,
        "accessors": accs
    });
    if !images.is_empty() {
        gltf["samplers"] = serde_json::json!([{ "magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497 }]);
        gltf["images"] = serde_json::json!(images);
        gltf["textures"] = serde_json::json!(textures);
    }

    let mut jb = serde_json::to_vec(&gltf).unwrap_or_default();
    while jb.len() % 4 != 0 {
        jb.push(b' ');
    }
    let total = 12 + 8 + jb.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(jb.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    out.extend_from_slice(&jb);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E4942u32.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}
