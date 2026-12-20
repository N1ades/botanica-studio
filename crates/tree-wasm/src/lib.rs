//! Zero-glue WebAssembly (`wasm32-unknown-unknown`) bridge for Botanica Studio Web.
//! Exports pure C-ABI functions directly consumable by `WebAssembly.instantiateStreaming()` in `web/index.html`.

use std::cell::RefCell;

use tree_core::mesh::{generate_tree_mesh, TreeMesh};
use tree_core::params::{ExportSettings, TreeProject};
use tree_core::presets;

struct WasmState {
    project: TreeProject,
    mesh: TreeMesh,
    /// Interleaved flat vertex buffer for WebGL2: `[x, y, z, nx, ny, nz, r, g, b, sway, flutter, phase]` (12 f32 / vert)
    vbuf: Vec<f32>,
    ibuf: Vec<u32>,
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
                vbuf: Vec::new(),
                ibuf: Vec::new(),
                stats_json: Vec::new(),
                glb_bytes: Vec::new(),
            };
            pack_buffers(&mut st);
            *cell.borrow_mut() = Some(st);
        }
    });
}

fn pack_buffers(st: &mut WasmState) {
    st.vbuf.clear();
    st.ibuf.clear();
    for sm in &st.mesh.submeshes {
        let base = (st.vbuf.len() / 12) as u32;
        for v in &sm.vertices {
            let r = (v.color[0] * sm.base_color[0]).clamp(0.0, 1.0);
            let g = (v.color[1] * sm.base_color[1]).clamp(0.0, 1.0);
            let b = (v.color[2] * sm.base_color[2]).clamp(0.0, 1.0);
            st.vbuf.extend_from_slice(&[
                v.pos[0], v.pos[1], v.pos[2],
                v.normal[0], v.normal[1], v.normal[2],
                r, g, b,
                v.wind[1], v.wind[2], v.wind[0],
            ]);
        }
        for &idx in &sm.indices {
            st.ibuf.push(base + idx);
        }
    }
    let meta = serde_json::json!({
        "name": st.project.name,
        "triangles": st.mesh.stats.total_triangles,
        "vertices": st.mesh.stats.total_vertices,
        "height_m": st.mesh.stats.height_m,
        "width_m": st.mesh.stats.width_m,
        "min": st.mesh.bbox.min,
        "max": st.mesh.bbox.max,
    });
    st.stats_json = meta.to_string().into_bytes();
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
            st.mesh = generate_tree_mesh(&st.project);
            pack_buffers(st);
        }
    });
    0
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
            st.project.general.global_tree_scale = scale_pct.clamp(50.0, 2000.0);
            st.project.macro_env.age = age.clamp(0.0, 1.0);
            st.project.macro_env.season = season.clamp(0.0, 1.0);
            st.project.macro_env.snow_amount = snow.clamp(0.0, 1.0);
            if let Some(b) = st.project.branches.first_mut() {
                b.count = branch_count.clamp(0, 64);
            }
            if let Some(l) = st.project.leaves.first_mut() {
                l.count = leaf_count.clamp(0, 450);
            }
            st.project.space_colonization.enabled = space_col != 0;
            st.mesh = generate_tree_mesh(&st.project);
            pack_buffers(st);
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

/// Build an in-memory binary GLB 2.0 right inside WebAssembly for instant browser Download!
#[unsafe(no_mangle)]
pub extern "C" fn wasm_build_glb() -> usize {
    ensure_init();
    STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else { return 0; };
        let mut cfg = ExportSettings::default();
        cfg.embed_textures = false;
        cfg.export_textures = false;
        st.glb_bytes = build_glb_in_memory(&st.mesh);
        st.glb_bytes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_glb_ptr() -> *const u8 {
    STATE.with(|c| c.borrow().as_ref().map(|s| s.glb_bytes.as_ptr()).unwrap_or(std::ptr::null()))
}

fn build_glb_in_memory(mesh: &TreeMesh) -> Vec<u8> {
    let mut bin = Vec::with_capacity(65536);
    let mut bvs = Vec::new();
    let mut accs = Vec::new();
    let mut mats = Vec::new();
    let mut prims = Vec::new();

    for (si, sm) in mesh.submeshes.iter().enumerate() {
        if sm.indices.is_empty() || sm.vertices.is_empty() { continue; }
        let mut pos = Vec::with_capacity(sm.vertices.len() * 3);
        let mut nrm = Vec::with_capacity(sm.vertices.len() * 3);
        let mut col = Vec::with_capacity(sm.vertices.len() * 4);
        let mut pmin = [f32::INFINITY; 3];
        let mut pmax = [f32::NEG_INFINITY; 3];
        for v in &sm.vertices {
            for k in 0..3 { pmin[k] = pmin[k].min(v.pos[k]); pmax[k] = pmax[k].max(v.pos[k]); }
            pos.extend_from_slice(&v.pos);
            nrm.extend_from_slice(&v.normal);
            col.extend_from_slice(&[v.color[0] * sm.base_color[0], v.color[1] * sm.base_color[1], v.color[2] * sm.base_color[2], 1.0]);
        }
        let mut add = |bytes: &[u8], target: u32| -> usize {
            while bin.len() % 4 != 0 { bin.push(0); }
            let off = bin.len();
            bin.extend_from_slice(bytes);
            let i = bvs.len();
            bvs.push(serde_json::json!({ "buffer": 0, "byteOffset": off, "byteLength": bytes.len(), "target": target }));
            i
        };
        let to_u8 = |f: &[f32]| -> Vec<u8> { f.iter().flat_map(|x| x.to_le_bytes()).collect() };
        let bp = add(&to_u8(&pos), 34962);
        let ap = accs.len();
        accs.push(serde_json::json!({ "bufferView": bp, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC3", "min": pmin, "max": pmax }));
        let bn = add(&to_u8(&nrm), 34962);
        let an = accs.len();
        accs.push(serde_json::json!({ "bufferView": bn, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC3" }));
        let bc = add(&to_u8(&col), 34962);
        let ac = accs.len();
        accs.push(serde_json::json!({ "bufferView": bc, "componentType": 5126, "count": sm.vertices.len(), "type": "VEC4" }));
        let idx_bytes: Vec<u8> = sm.indices.iter().flat_map(|x| x.to_le_bytes()).collect();
        let bi = add(&idx_bytes, 34963);
        let ai = accs.len();
        accs.push(serde_json::json!({ "bufferView": bi, "componentType": 5125, "count": sm.indices.len(), "type": "SCALAR" }));
        let mi = mats.len();
        mats.push(serde_json::json!({
            "name": format!("mat_{si}"),
            "doubleSided": sm.double_sided,
            "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.8 }
        }));
        prims.push(serde_json::json!({ "attributes": { "POSITION": ap, "NORMAL": an, "COLOR_0": ac }, "indices": ai, "material": mi }));
    }
    while bin.len() % 4 != 0 { bin.push(0); }
    let gltf = serde_json::json!({
        "asset": { "version": "2.0", "generator": "botanica-studio-wasm" },
        "scene": 0, "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": "BotanicaStudio" }],
        "meshes": [{ "name": "BotanicaStudio", "primitives": prims }],
        "materials": mats, "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": bvs, "accessors": accs
    });
    let mut jb = serde_json::to_vec(&gltf).unwrap_or_default();
    while jb.len() % 4 != 0 { jb.push(b' '); }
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
