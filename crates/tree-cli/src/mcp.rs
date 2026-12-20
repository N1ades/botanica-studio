//! Native Rust sub-millisecond JSON-RPC 2.0 stdio MCP server for Botanica Studio (`botanica mcp`).
//! Zero GUI launch, zero IPC overhead, 31 tools covering every Tree It function + 1-to-1 sample cache.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use base64::Engine as _;
use serde_json::{json, Map, Value};
use tree_core::export::{export_mesh, save_project_json};
use tree_core::imposter::build_imposter_mesh;
use tree_core::lod::generate_lods;
use tree_core::params::*;
use tree_core::presets;
use tree_core::render::{CameraPreset, RenderOptions};
use tree_core::TreeSession;

use crate::bench::run_benchmark;

const PROTOCOL_VERSION: &str = "2024-11-05";

pub fn run_mcp_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut session = TreeSession::new();
    // Pre-warm static library/sample indices once at MCP startup so every tool call is <1ms
    let _ = presets::scan_texture_library();
    let _ = tree_core::tre_samples::list_tre_samples(None);

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                writeln!(out, "{err}")?;
                out.flush()?;
                continue;
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        // Notifications have no id and require no response
        if id.is_none() || method.starts_with("notifications/") {
            continue;
        }
        let id = id.unwrap();

        let response = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "botanica-studio",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }),
            "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tool_schemas() }
            }),
            "resources/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "resources": [] }
            }),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").and_then(|v| v.as_object()).cloned().unwrap_or_default();
                let t0 = Instant::now();
                match dispatch_tool(&mut session, name, &args) {
                    Ok((mut payload, maybe_png_b64)) => {
                        if is_mutating_tool(name) {
                            tree_core::live_sync::push_project_live_async(&session.project);
                        }
                        let elapsed_us = t0.elapsed().as_micros() as u64;
                        if let Some(obj) = payload.as_object_mut() {
                            obj.insert("elapsed_us".into(), json!(elapsed_us));
                        }
                        let mut content = vec![json!({
                            "type": "text",
                            "text": serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into())
                        })];
                        if let Some(b64) = maybe_png_b64 {
                            content.push(json!({
                                "type": "image",
                                "data": b64,
                                "mimeType": "image/png"
                            }));
                        }
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": {
                                "content": content,
                                "isError": false
                            }
                        })
                    }
                    Err(msg) => {
                        let elapsed_us = t0.elapsed().as_micros() as u64;
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": {
                                "content": [{
                                    "type": "text",
                                    "text": serde_json::to_string(&json!({
                                        "error": msg,
                                        "elapsed_us": elapsed_us
                                    })).unwrap()
                                }],
                                "isError": true
                            }
                        })
                    }
                }
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") }
            }),
        };

        writeln!(out, "{response}")?;
        out.flush()?;
    }
    Ok(())
}

fn str_arg<'a>(args: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}
fn bool_arg(args: &Map<String, Value>, key: &str) -> Option<bool> {
    args.get(key).and_then(|v| v.as_bool())
}
fn u32_arg(args: &Map<String, Value>, key: &str) -> Option<u32> {
    args.get(key).and_then(|v| v.as_u64()).map(|n| n as u32)
}
fn usize_arg(args: &Map<String, Value>, key: &str) -> Option<usize> {
    args.get(key).and_then(|v| v.as_u64()).map(|n| n as usize)
}
fn f32_arg(args: &Map<String, Value>, key: &str) -> Option<f32> {
    args.get(key).and_then(|v| v.as_f64()).map(|n| n as f32)
}

fn dispatch_tool(
    session: &mut TreeSession,
    name: &str,
    args: &Map<String, Value>,
) -> Result<(Value, Option<String>), String> {
    match name {
        "tree_status" => Ok((session.status_json(), None)),

        "tree_list_library" => Ok((presets::scan_texture_library(), None)),

        "tree_list_samples" => {
            let list = session.list_tre_samples();
            let cached = list.iter().filter(|x| x.get("exact_1to1_cached").and_then(|v| v.as_bool()).unwrap_or(false)).count();
            Ok((json!({ "total": list.len(), "exact_1to1_cached_count": cached, "samples": list }), None))
        }

        "tree_load_sample" => {
            let sample = str_arg(args, "sample").ok_or("Missing required 'sample' argument")?;
            let res = session.open_any(sample)?;
            Ok((res, None))
        }

        "tree_load_preset" => {
            let preset = str_arg(args, "preset").ok_or("Missing required 'preset' argument")?;
            session.load_preset(preset)?;
            Ok((session.status_json(), None))
        }

        "tree_new" => {
            let mode = str_arg(args, "mode").unwrap_or("tree");
            session.new_project(mode);
            Ok((session.status_json(), None))
        }

        "tree_open" => {
            let path = str_arg(args, "path").ok_or("Missing required 'path' argument")?;
            let res = session.open_any(path)?;
            Ok((res, None))
        }

        "tree_open_component" => {
            let component = str_arg(args, "component").ok_or("Missing 'component' (trunk|branches|leaves|meshes)")?;
            let path = str_arg(args, "path").ok_or("Missing 'path'")?;
            session.open_component(component, Path::new(path))?;
            Ok((session.status_json(), None))
        }

        "tree_save" => {
            let path = str_arg(args, "path").ok_or("Missing 'path'")?;
            save_project_json(&session.project, Path::new(path))?;
            Ok((json!({ "saved": path, "name": session.project.name }), None))
        }

        "tree_undo" => {
            let ok = session.undo();
            Ok((json!({ "undone": ok, "stats": session.mesh.stats }), None))
        }

        "tree_redo" => {
            let ok = session.redo();
            Ok((json!({ "redone": ok, "stats": session.mesh.stats }), None))
        }

        "tree_randomize" => {
            let seed = session.randomize_seed();
            Ok((json!({ "seed": seed, "stats": session.mesh.stats }), None))
        }

        "tree_list_generators" => Ok((session.generators_summary(), None)),

        "tree_add_generator" => {
            let kind_s = str_arg(args, "kind").ok_or("Missing 'kind'")?;
            let kind = GeneratorAddKind::parse(kind_s)?;
            let (tab, index, gen_name) = session.add_generator(kind);
            Ok((
                json!({
                    "tab": tab.as_str(),
                    "index": index,
                    "name": gen_name,
                    "generators": session.generators_summary(),
                    "stats": session.mesh.stats,
                }),
                None,
            ))
        }

        "tree_generator_action" => {
            let tab = TabKind::parse(str_arg(args, "tab").ok_or("Missing 'tab'")?)?;
            let action = str_arg(args, "action").ok_or("Missing 'action'")?;
            let index = usize_arg(args, "index");
            let new_name = str_arg(args, "new_name");
            let summary = session.generator_action(tab, action, index, new_name)?;
            Ok((json!({ "generators": summary, "stats": session.mesh.stats }), None))
        }

        "tree_list_parameters" => {
            let tab = TabKind::parse(str_arg(args, "tab").unwrap_or("tree"))?;
            let gen_idx = usize_arg(args, "generator_index");
            let groups = session.project.list_parameters(tab, gen_idx)?;
            Ok((json!({ "tab": tab.as_str(), "groups": groups }), None))
        }

        "tree_set_parameters" => {
            let tab = TabKind::parse(str_arg(args, "tab").ok_or("Missing 'tab'")?)?;
            let gen_idx = usize_arg(args, "generator_index");
            let values = args
                .get("values")
                .and_then(|v| v.as_object())
                .ok_or("Missing 'values' object")?;
            let rebuild = bool_arg(args, "rebuild").unwrap_or(true);
            let res = session.set_params_batch(tab, gen_idx, values, rebuild)?;
            Ok((res, None))
        }

        "tree_set_curve" => {
            let tab = TabKind::parse(str_arg(args, "tab").ok_or("Missing 'tab'")?)?;
            let curve = str_arg(args, "curve").ok_or("Missing 'curve'")?;
            let gen_idx = usize_arg(args, "generator_index");
            let invert = bool_arg(args, "invert");
            let mut pts = Vec::new();
            if let Some(arr) = args.get("points").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(pair) = item.as_array() {
                        if pair.len() >= 2 {
                            let x = pair[0].as_f64().unwrap_or(0.0) as f32;
                            let y = pair[1].as_f64().unwrap_or(0.0) as f32;
                            pts.push([x, y]);
                        }
                    }
                }
            }
            session.project.set_curve(tab, gen_idx, curve, pts, invert)?;
            session.mark_dirty();
            session.ensure_mesh();
            Ok((json!({ "tab": tab.as_str(), "curve": curve, "stats": session.mesh.stats }), None))
        }

        "tree_set_texture" => {
            let tab = TabKind::parse(str_arg(args, "tab").ok_or("Missing 'tab'")?)?;
            let slot = str_arg(args, "slot").unwrap_or("diffuse");
            let path = str_arg(args, "path").map(|s| s.to_string());
            let gen_idx = usize_arg(args, "generator_index");
            session.set_texture(tab, gen_idx, slot, path)?;
            Ok((json!({ "tab": tab.as_str(), "slot": slot, "stats": session.mesh.stats }), None))
        }

        "tree_load_custom_mesh" => {
            let gen_idx = usize_arg(args, "generator_index").unwrap_or(session.project.selected_mesh);
            let m = session
                .project
                .meshes
                .get_mut(gen_idx)
                .ok_or_else(|| format!("Mesh index {gen_idx} out of range"))?;
            if let Some(prim) = str_arg(args, "primitive") {
                m.primitive = PrimitiveType::parse(prim)?;
                m.custom_mesh_path = None;
            }
            if let Some(obj_path) = str_arg(args, "obj_path") {
                m.primitive = PrimitiveType::CustomObj;
                m.custom_mesh_path = Some(obj_path.to_string());
            }
            if let Some(cnt) = u32_arg(args, "count") {
                m.count = cnt;
            }
            session.mark_dirty();
            session.ensure_mesh();
            Ok((json!({ "mesh_index": gen_idx, "stats": session.mesh.stats }), None))
        }

        "tree_calculate_ao" => {
            let rays = u32_arg(args, "ray_count");
            let strength = f32_arg(args, "strength");
            let ray_length = f32_arg(args, "ray_length");
            let ao_us = session.calculate_ao(rays, strength, ray_length);
            Ok((json!({ "ao_baked": true, "ao_compute_us": ao_us, "stats": session.mesh.stats }), None))
        }

        "tree_clear_ao" => {
            session.clear_ao();
            Ok((json!({ "ao_baked": false }), None))
        }

        "tree_generate_lods" => {
            let out_dir = PathBuf::from(str_arg(args, "output_dir").ok_or("Missing 'output_dir'")?);
            let fmt = str_arg(args, "format").unwrap_or("obj");
            if let Some(levels) = u32_arg(args, "levels") {
                session.project.lod.levels = levels.clamp(1, 3);
            }
            std::fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir failed: {e}"))?;
            let lods = generate_lods(&session.project);
            let mut reports = Vec::new();
            let base = session.project.name.replace([' ', '/', '\\'], "_");
            for (tag, mesh) in lods {
                let p = out_dir.join(format!("{base}_{tag}.{fmt}"));
                let rep = export_mesh(&mesh, &session.project.export, &p, Some(fmt))?;
                reports.push(json!({ "level": tag, "report": rep }));
            }
            Ok((json!({ "output_dir": out_dir.to_string_lossy(), "lods": reports }), None))
        }

        "tree_generate_imposter" => {
            let out_dir = PathBuf::from(str_arg(args, "output_dir").ok_or("Missing 'output_dir'")?);
            let fmt = str_arg(args, "format").unwrap_or("obj");
            let size = u32_arg(args, "size").unwrap_or(session.project.imposter.output_size);
            if let Some(planes) = u32_arg(args, "cross_planes") {
                session.project.imposter.cross_planes = planes.clamp(1, 4);
            }
            std::fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir failed: {e}"))?;
            let base = session.project.name.replace([' ', '/', '\\'], "_");
            let tex_path = out_dir.join(format!("{base}_imposter.png"));
            let r_opts = RenderOptions {
                width: size,
                height: size,
                camera: CameraPreset::Front,
                ..RenderOptions::default()
            };
            session.render_to_file(&tex_path, &r_opts)?;
            session.ensure_mesh();
            let imp = build_imposter_mesh(&session.mesh, &session.project.imposter, Some(tex_path.to_string_lossy().into_owned()));
            let mesh_path = out_dir.join(format!("{base}_imposter.{fmt}"));
            let rep = export_mesh(&imp, &session.project.export, &mesh_path, Some(fmt))?;
            Ok((json!({ "texture": tex_path.to_string_lossy(), "mesh": rep }), None))
        }

        "tree_set_view" => {
            if let Some(cam) = str_arg(args, "camera") {
                session.camera = CameraPreset::parse(cam)?;
            }
            if let Some(mode) = str_arg(args, "material_mode") {
                session.project.general.material_mode = MaterialMode::parse(mode)?;
            }
            Ok((json!({ "camera": session.camera, "material_mode": session.project.general.material_mode.as_str() }), None))
        }

        "tree_set_lighting" => {
            let l = &mut session.project.lighting;
            if let Some(v) = f32_arg(args, "sun_azimuth_deg") { l.sun_azimuth_deg = v; }
            if let Some(v) = f32_arg(args, "sun_elevation_deg") { l.sun_elevation_deg = v; }
            if let Some(v) = bool_arg(args, "dynamic_sky") { l.dynamic_sky = v; }
            if let Some(v) = bool_arg(args, "clouds") { l.clouds = v; }
            Ok((json!({ "lighting": session.project.lighting }), None))
        }

        "tree_set_export_options" => {
            let e = &mut session.project.export;
            if let Some(v) = bool_arg(args, "export_textures") { e.export_textures = v; }
            if let Some(v) = bool_arg(args, "export_wind") { e.export_wind = v; }
            if let Some(v) = bool_arg(args, "right_hand") { e.right_hand = v; }
            if let Some(v) = bool_arg(args, "flip_u") { e.flip_u = v; }
            if let Some(v) = bool_arg(args, "flip_v") { e.flip_v = v; }
            if let Some(v) = bool_arg(args, "binary_fbx") { e.binary_fbx = v; }
            if let Some(v) = bool_arg(args, "embed_textures") { e.embed_textures = v; }
            if let Some(v) = bool_arg(args, "generate_lightmap_uv2") { e.generate_lightmap_uv2 = v; }
            if let Some(v) = bool_arg(args, "pack_single_atlas") { e.pack_single_atlas = v; }
            if let Some(wp) = str_arg(args, "wind_profile") { e.wind_profile = WindExportProfile::parse(wp)?; }
            if let Some(s) = f32_arg(args, "scale") { e.export_scale_xyz = [s, s, s]; }
            Ok((json!({ "export": session.project.export }), None))
        }

        "tree_render_to_texture" => {
            let out_path = PathBuf::from(str_arg(args, "output_path").ok_or("Missing 'output_path'")?);
            let cam = match str_arg(args, "camera") {
                Some(s) => CameraPreset::parse(s)?,
                None => session.camera,
            };
            let size = u32_arg(args, "size").unwrap_or(512);
            let opts = RenderOptions {
                width: u32_arg(args, "width").unwrap_or(size),
                height: u32_arg(args, "height").unwrap_or(size),
                camera: cam,
                yaw_offset_deg: f32_arg(args, "yaw_offset_deg").unwrap_or(0.0),
                pitch_offset_deg: f32_arg(args, "pitch_offset_deg").unwrap_or(0.0),
                auto_frame: bool_arg(args, "auto_frame").unwrap_or(true),
                save_all_maps: bool_arg(args, "save_all_maps").unwrap_or(false),
                alpha_mask: bool_arg(args, "alpha_mask").unwrap_or(false),
                signed_distance_field: bool_arg(args, "signed_distance_field").unwrap_or(false),
                background: if bool_arg(args, "transparent").unwrap_or(false) {
                    [0, 0, 0, 0]
                } else {
                    [20, 22, 26, 255]
                },
            };
            let res = session.render_to_file(&out_path, &opts)?;
            let inline = bool_arg(args, "return_image").unwrap_or(false);
            let b64 = if inline {
                let primary = res.get("primary_file").and_then(|v| v.as_str()).unwrap_or("");
                std::fs::read(primary).ok().map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes))
            } else {
                None
            };
            Ok((res, b64))
        }

        "tree_export" => {
            let out_path = PathBuf::from(str_arg(args, "output_path").ok_or("Missing 'output_path'")?);
            let fmt = str_arg(args, "format");
            let rep = session.export_to(&out_path, fmt)?;
            Ok((serde_json::to_value(rep).unwrap(), None))
        }

        "tree_batch_export" => {
            let out_dir = PathBuf::from(str_arg(args, "output_dir").ok_or("Missing 'output_dir'")?);
            let fmt = str_arg(args, "format").unwrap_or("obj");
            std::fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir failed: {e}"))?;
            let seeds: Vec<u32> = args
                .get("seeds")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect())
                .filter(|v: &Vec<u32>| !v.is_empty())
                .unwrap_or_else(|| vec![1, 2, 3]);
            let mut results = Vec::new();
            let base = session.project.name.replace([' ', '/', '\\'], "_");
            for sd in seeds {
                session.project.general.seed = sd;
                session.mark_dirty();
                let out_p = out_dir.join(format!("{base}_s{sd}.{fmt}"));
                let rep = session.export_to(&out_p, Some(fmt))?;
                results.push(json!({ "seed": sd, "report": rep }));
            }
            Ok((json!({ "count": results.len(), "exports": results }), None))
        }

        "tree_benchmark" => {
            let cases = usize_arg(args, "cases").unwrap_or(1000).clamp(1, 5000);
            let report = run_benchmark(cases, &session.sample_cache_dir);
            Ok((serde_json::to_value(report).unwrap(), None))
        }

        "tree_set_macro_env" => {
            if let Some(v) = f32_arg(args, "age") { session.project.macro_env.age = v.clamp(0.0, 1.0); }
            if let Some(v) = f32_arg(args, "season") { session.project.macro_env.season = v.clamp(0.0, 1.0); }
            if let Some(v) = f32_arg(args, "snow_amount") { session.project.macro_env.snow_amount = v.clamp(0.0, 1.0); }
            if let Some(v) = f32_arg(args, "leaf_normal_transfer") { session.project.macro_env.leaf_normal_transfer = v.clamp(0.0, 1.0); }
            if let Some(v) = f32_arg(args, "collar_weld") { session.project.macro_env.collar_weld = v.clamp(0.0, 1.0); }
            if let Some(v) = bool_arg(args, "space_colonization") { session.project.space_colonization.enabled = v; }
            if let Some(env) = str_arg(args, "crown_envelope") {
                session.project.space_colonization.envelope = CrownEnvelope::parse(env)?;
            }
            if let Some(obs) = args.get("add_obstacle").and_then(|v| v.as_object()) {
                let name = obs.get("name").and_then(|v| v.as_str()).unwrap_or("Obstacle").to_string();
                let arr3 = |k: &str, def: [f32; 3]| -> [f32; 3] {
                    obs.get(k).and_then(|v| v.as_array()).and_then(|a| {
                        if a.len() >= 3 {
                            Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32])
                        } else { None }
                    }).unwrap_or(def)
                };
                session.project.space_colonization.obstacles.push(ObstacleBox {
                    name,
                    center: arr3("center", [1.0, 1.5, 0.0]),
                    half_extents: arr3("half_extents", [0.4, 1.0, 0.4]),
                    repel_strength: obs.get("repel_strength").and_then(|v| v.as_f64()).unwrap_or(1.2) as f32,
                });
            }
            if bool_arg(args, "clear_obstacles").unwrap_or(false) {
                session.project.space_colonization.obstacles.clear();
            }
            session.mark_dirty();
            session.ensure_mesh();
            Ok((json!({
                "macro_env": session.project.macro_env,
                "space_colonization": session.project.space_colonization,
                "stats": session.mesh.stats,
            }), None))
        }

        "tree_budget_report" => {
            let target = match str_arg(args, "target") {
                Some(s) => Some(BudgetTarget::parse(s)?),
                None => None,
            };
            let rep = session.budget_report(target);
            Ok((serde_json::to_value(rep).unwrap(), None))
        }

        "tree_pack_atlas" => {
            let out_dir = PathBuf::from(str_arg(args, "output_dir").ok_or("Missing 'output_dir'")?);
            let size = u32_arg(args, "atlas_size").unwrap_or(1024);
            let with_uv2 = bool_arg(args, "lightmap_uv2").unwrap_or(true);
            let uv2_tris = if with_uv2 { session.generate_lightmap_uv2() } else { 0 };
            let rep = session.pack_single_atlas(size, &out_dir, None)?;
            Ok((json!({
                "atlas": rep,
                "lightmap_uv2_triangles": uv2_tris,
                "budget": session.budget_report(None),
            }), None))
        }

        "tree_bake_octahedral_imposter" => {
            let out_dir = PathBuf::from(str_arg(args, "output_dir").ok_or("Missing 'output_dir'")?);
            let grid = u32_arg(args, "grid_size").unwrap_or(8);
            let tile = u32_arg(args, "tile_px").unwrap_or(96);
            let rep = session.bake_octahedral_imposter(grid, tile, &out_dir)?;
            Ok((serde_json::to_value(rep).unwrap(), None))
        }

        "tree_export_lod_group" => {
            let out_path = PathBuf::from(str_arg(args, "output_path").ok_or("Missing 'output_path'")?);
            let fmt = str_arg(args, "format");
            let inc_imp = bool_arg(args, "include_imposter").unwrap_or(false);
            if let Some(lv) = u32_arg(args, "levels") {
                session.project.lod.levels = lv.clamp(1, 3);
            }
            let rep = session.export_lod_group_to(&out_path, fmt, inc_imp)?;
            Ok((serde_json::to_value(rep).unwrap(), None))
        }

        "tree_fit_silhouette" => {
            let height_m = f32_arg(args, "target_height_m").unwrap_or(6.0);
            let evals = usize_arg(args, "eval_budget").unwrap_or(144);
            let hint = str_arg(args, "species_hint");
            let rep = if let Some(img_p) = str_arg(args, "image_path") {
                session.fit_to_silhouette_image(Path::new(img_p), height_m, hint, evals)?
            } else {
                let desc = tree_core::fit::SilhouetteDescriptor {
                    species_hint: hint.map(String::from),
                    target_height_m: height_m,
                    canopy_aspect: f32_arg(args, "canopy_aspect").unwrap_or(0.72),
                    canopy_start_frac: f32_arg(args, "canopy_start_frac").unwrap_or(0.28),
                    trunk_lean_deg: f32_arg(args, "trunk_lean_deg").unwrap_or(4.0),
                    density: f32_arg(args, "density").unwrap_or(1.0),
                };
                session.fit_to_descriptor(&desc, evals)
            };
            Ok((json!({
                "fit": rep,
                "status": session.status_json(),
            }), None))
        }

        "tree_breed_mutations" => {
            let count = usize_arg(args, "count").unwrap_or(9).clamp(2, 16);
            let strength = f32_arg(args, "strength").unwrap_or(0.28);
            let salt = u32_arg(args, "salt").unwrap_or(1);
            let variants = tree_core::fit::breed_mutations(&session.project, count, strength, salt);
            let summaries: Vec<Value> = variants
                .iter()
                .enumerate()
                .map(|(i, vp)| {
                    let m = tree_core::mesh::generate_tree_mesh(vp);
                    json!({
                        "index": i,
                        "name": vp.name,
                        "seed": vp.general.seed,
                        "height_m": m.stats.height_m,
                        "width_m": m.stats.width_m,
                        "triangles": m.stats.total_triangles,
                    })
                })
                .collect();
            if let Some(pick) = usize_arg(args, "select_index") {
                if let Some(chosen) = variants.get(pick) {
                    session.project = chosen.clone();
                    session.mark_dirty();
                    session.ensure_mesh();
                }
            }
            Ok((json!({ "count": summaries.len(), "variants": summaries }), None))
        }

        "tree_generate_biome" => {
            let biome = str_arg(args, "biome").unwrap_or("temperate_forest");
            let out_dir = PathBuf::from(str_arg(args, "output_dir").ok_or("Missing 'output_dir'")?);
            let fmt = str_arg(args, "format").unwrap_or("glb");
            let pack = bool_arg(args, "pack_atlas").unwrap_or(false);
            let manifest = TreeSession::generate_biome_pack(biome, &out_dir, fmt, pack)?;
            Ok((manifest, None))
        }

        "tree_push_live" => {
            let target = str_arg(args, "target").unwrap_or("studio").to_ascii_lowercase();
            match target.as_str() {
                "studio" | "gui" => {
                    let port = tree_core::live_sync::push_project_live_sync(&session.project)?;
                    Ok((json!({ "target": "studio", "port": port, "pushed": session.project.name }), None))
                }
                "blender" => {
                    let tmp = std::env::temp_dir().join("botanica_studio_live_bridge.glb");
                    session.export_to(&tmp, Some("glb"))?;
                    let msg = tree_core::live_sync::push_glb_to_blender(&tmp, &session.project.name)?;
                    Ok((json!({ "target": "blender", "file": tmp.to_string_lossy(), "response": msg }), None))
                }
                "unity" => {
                    let tmp = std::env::temp_dir().join("botanica_studio_live_bridge.fbx");
                    session.export_to(&tmp, Some("fbx"))?;
                    let msg = tree_core::live_sync::ping_unity_mcp_import(&tmp)?;
                    Ok((json!({ "target": "unity", "file": tmp.to_string_lossy(), "response": msg }), None))
                }
                other => Err(format!("Unknown push target '{other}'. Valid: studio, blender, unity")),
            }
        }

        _ => Err(format!("Unknown tool '{name}'")),
    }
}

fn is_mutating_tool(name: &str) -> bool {
    matches!(
        name,
        "tree_load_sample"
            | "tree_load_preset"
            | "tree_new"
            | "tree_open"
            | "tree_open_component"
            | "tree_undo"
            | "tree_redo"
            | "tree_randomize"
            | "tree_add_generator"
            | "tree_generator_action"
            | "tree_set_parameters"
            | "tree_set_curve"
            | "tree_set_texture"
            | "tree_load_custom_mesh"
            | "tree_calculate_ao"
            | "tree_clear_ao"
            | "tree_set_macro_env"
            | "tree_fit_silhouette"
            | "tree_breed_mutations"
    )
}

fn tool_def(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": props,
            "required": required
        }
    })
}

fn tool_schemas() -> Vec<Value> {
    vec![
        tool_def("tree_status", "Get current tree project state, exact meter dimensions, polygon breakdown, mode, and generators (<0.1ms).", json!({}), &[]),
        tool_def("tree_list_library", "List built-in species presets and installed CC0/CC-BY bark/leaf/stump textures.", json!({}), &[]),
        tool_def("tree_list_samples", "List all 46 Tree It CC-BY .tre samples from samples Library and whether each has an exact 1-to-1 binary mesh cache.", json!({}), &[]),
        tool_def("tree_load_sample", "Load any Tree It .tre sample by name (e.g. 'oak', 'spruce', 'birch/birch') or full path. Loads 1-to-1 exact mesh in <1ms when cached.", json!({ "sample": { "type": "string" } }), &["sample"]),
        tool_def("tree_load_preset", "Load any of 156 built-in procedural botanical species presets across 8 categories (Trees, Tropical, Bushes, Grasses & Herbs, Flowers, Houseplants/Succulents/Fungi, Vines, and Vegetables & Fruits). Call tree_list_library for the complete catalog.", json!({ "preset": { "type": "string" } }), &["preset"]),
        tool_def("tree_new", "Create a new clean project (mode: 'tree' or 'branch').", json!({ "mode": { "type": "string", "enum": ["tree", "branch"] } }), &[]),
        tool_def("tree_open", "Open a .ntree.json project or .tre sample file.", json!({ "path": { "type": "string" } }), &["path"]),
        tool_def("tree_open_component", "Import only trunk, branches, leaves, or meshes from another project file.", json!({ "component": { "type": "string", "enum": ["trunk", "branches", "leaves", "meshes"] }, "path": { "type": "string" } }), &["component", "path"]),
        tool_def("tree_save", "Save current project to a .ntree.json file.", json!({ "path": { "type": "string" } }), &["path"]),
        tool_def("tree_undo", "Undo the previous edit.", json!({}), &[]),
        tool_def("tree_redo", "Redo an undone edit.", json!({}), &[]),
        tool_def("tree_randomize", "Randomize tree seed and rebuild mesh.", json!({}), &[]),
        tool_def("tree_list_generators", "List all Trunk, Branch, Leaf, Vine, and Mesh generators and their selection state.", json!({}), &[]),
        tool_def("tree_add_generator", "Add a generator: trunk, branch, twig, roots, knots, leaf, frond, flower, wildflowers, bush, hedge, rose_bush, grass, herb, vegetable, vine, ivy, liana, hanging_moss, wisteria, or mesh.", json!({ "kind": { "type": "string" } }), &["kind"]),
        tool_def("tree_generator_action", "Run select, duplicate, delete, rename, or show_only on a generator.", json!({
            "tab": { "type": "string" },
            "action": { "type": "string", "enum": ["select", "duplicate", "delete", "rename", "show_only"] },
            "index": { "type": "integer" },
            "new_name": { "type": "string" }
        }), &["tab", "action"]),
        tool_def("tree_list_parameters", "List all parameters (keys, groups, types, values, ranges, enum options) for a tab (tree, trunk, branch, leaf, vine, mesh).", json!({
            "tab": { "type": "string" },
            "generator_index": { "type": "integer" }
        }), &[]),
        tool_def("tree_set_parameters", "Atomically set one or more parameters on a tab (tree, trunk, branch, leaf, vine, mesh) in <0.05ms per param; optional rebuild.", json!({
            "tab": { "type": "string" },
            "generator_index": { "type": "integer" },
            "values": { "type": "object" },
            "rebuild": { "type": "boolean" }
        }), &["tab", "values"]),
        tool_def("tree_set_curve", "Set control points [[x,y], ...] (normalized 0..1) and optional invert on any curvature profile.", json!({
            "tab": { "type": "string" },
            "curve": { "type": "string" },
            "generator_index": { "type": "integer" },
            "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" } } },
            "invert": { "type": "boolean" }
        }), &["tab", "curve"]),
        tool_def("tree_set_texture", "Assign or clear a PBR texture slot (diffuse, normal, roughness, translucency, or all).", json!({
            "tab": { "type": "string" },
            "slot": { "type": "string" },
            "path": { "type": "string" },
            "generator_index": { "type": "integer" }
        }), &["tab", "slot"]),
        tool_def("tree_load_custom_mesh", "Configure Mesh tab generator with any of 34 built-in primitives (5 basic + 29 botanical fruits/veg/succulents/mushrooms: pumpkin, tomato, corn_ear, bell_pepper, chili_pepper, strawberry, cabbage_head, aloe_rosette, carrot_root, lemon, orange, fig, pomegranate, walnut, coconut, banana_bunch, pineapple, cacao_pod, eggplant, cucumber, zucchini, broccoli_head, artichoke, radish, onion_bulb, grape_cluster, cactus_ribbed, echeveria_rosette, barrel_cactus, amanita_mushroom, etc.) or an external .obj file.", json!({
            "generator_index": { "type": "integer" },
            "primitive": { "type": "string" },
            "obj_path": { "type": "string" },
            "count": { "type": "integer" }
        }), &[]),
        tool_def("tree_calculate_ao", "Bake hemisphere Vertex Ambient Occlusion into vertex alpha/color.", json!({
            "ray_count": { "type": "integer" },
            "strength": { "type": "number" },
            "ray_length": { "type": "number" }
        }), &[]),
        tool_def("tree_clear_ao", "Clear baked Vertex Ambient Occlusion.", json!({}), &[]),
        tool_def("tree_generate_lods", "Generate and export LOD0..LODN reduced meshes to output_dir.", json!({
            "output_dir": { "type": "string" },
            "format": { "type": "string", "enum": ["obj", "fbx", "glb"] },
            "levels": { "type": "integer" }
        }), &["output_dir"]),
        tool_def("tree_generate_imposter", "Render imposter texture and export tapered cross-plane imposter mesh.", json!({
            "output_dir": { "type": "string" },
            "format": { "type": "string", "enum": ["obj", "fbx", "glb"] },
            "size": { "type": "integer" },
            "cross_planes": { "type": "integer" }
        }), &["output_dir"]),
        tool_def("tree_set_view", "Set default render camera preset (perspective, front, side, top, back) and material shading mode.", json!({
            "camera": { "type": "string" },
            "material_mode": { "type": "string" }
        }), &[]),
        tool_def("tree_set_lighting", "Configure sun azimuth/elevation, dynamic sky, and clouds.", json!({
            "sun_azimuth_deg": { "type": "number" },
            "sun_elevation_deg": { "type": "number" },
            "dynamic_sky": { "type": "boolean" },
            "clouds": { "type": "boolean" }
        }), &[]),
        tool_def("tree_set_export_options", "Configure export scale, handedness, UV flips, wind export, and texture copy.", json!({
            "export_textures": { "type": "boolean" },
            "export_wind": { "type": "boolean" },
            "right_hand": { "type": "boolean" },
            "flip_u": { "type": "boolean" },
            "flip_v": { "type": "boolean" },
            "scale": { "type": "number" }
        }), &[]),
        tool_def("tree_render_to_texture", "Headlessly render the active tree to PNG (optional Normal/Roughness/Alpha/SDF maps and optional inline MCP image).", json!({
            "output_path": { "type": "string" },
            "camera": { "type": "string" },
            "size": { "type": "integer" },
            "width": { "type": "integer" },
            "height": { "type": "integer" },
            "yaw_offset_deg": { "type": "number" },
            "pitch_offset_deg": { "type": "number" },
            "transparent": { "type": "boolean" },
            "save_all_maps": { "type": "boolean" },
            "alpha_mask": { "type": "boolean" },
            "signed_distance_field": { "type": "boolean" },
            "return_image": { "type": "boolean" }
        }), &["output_path"]),
        tool_def("tree_export", "Export active 3D tree mesh to Wavefront .obj+.mtl, Autodesk .fbx, or glTF 2.0 binary .glb.", json!({
            "output_path": { "type": "string" },
            "format": { "type": "string", "enum": ["obj", "fbx", "glb"] }
        }), &["output_path"]),
        tool_def("tree_batch_export", "Batch export multiple seed variations to output_dir.", json!({
            "output_dir": { "type": "string" },
            "format": { "type": "string", "enum": ["obj", "fbx", "glb"] },
            "seeds": { "type": "array", "items": { "type": "integer" } }
        }), &["output_dir"]),
        tool_def("tree_benchmark", "Run N randomized verification tests (default 1000) checking <1ms latency, zero NaNs, determinism, exact height law, exports, and 1-to-1 sample cache speed.", json!({
            "cases": { "type": "integer" }
        }), &[]),
        tool_def("tree_set_macro_env", "Configure Age (0..1), Season (0..1), Snow Amount, Leaf Normal Transfer, Branch Collar Weld, Space Colonization crown envelope, and 3D obstacle avoidance boxes.", json!({
            "age": { "type": "number" },
            "season": { "type": "number" },
            "snow_amount": { "type": "number" },
            "leaf_normal_transfer": { "type": "number" },
            "collar_weld": { "type": "number" },
            "space_colonization": { "type": "boolean" },
            "crown_envelope": { "type": "string", "enum": ["sphere", "cone", "dome", "bonsai_cloud", "arch"] },
            "add_obstacle": { "type": "object" },
            "clear_obstacles": { "type": "boolean" }
        }), &[]),
        tool_def("tree_budget_report", "Analyze triangles, draw calls, VRAM MB, and VRChat Quest / VRChat PC / Game Engine performance rank.", json!({
            "target": { "type": "string", "enum": ["quest_world", "pc_vrchat", "game_standard", "hero_cinematic"] }
        }), &[]),
        tool_def("tree_pack_atlas", "Pack all tree textures into a single 1-Draw-Call PBR texture atlas (Diffuse/Normal/Roughness) and generate non-overlapping Lightmap UV2.", json!({
            "output_dir": { "type": "string" },
            "atlas_size": { "type": "integer" },
            "lightmap_uv2": { "type": "boolean" }
        }), &["output_dir"]),
        tool_def("tree_bake_octahedral_imposter", "Bake an NxN (default 8x8) Octahedral Hemisphere Impostor Atlas (Albedo + World-Normal + Depth PNGs + 2-triangle GLB billboard + JSON metadata).", json!({
            "output_dir": { "type": "string" },
            "grid_size": { "type": "integer" },
            "tile_px": { "type": "integer" }
        }), &["output_dir"]),
        tool_def("tree_export_lod_group", "Export LOD0..LODN (+ optional Imposter) into a SINGLE Binary FBX 7.4 or self-contained GLB file ready for Unity LODGroup, Unreal, and Blender.", json!({
            "output_path": { "type": "string" },
            "format": { "type": "string", "enum": ["fbx", "glb"] },
            "levels": { "type": "integer" },
            "include_imposter": { "type": "boolean" }
        }), &["output_path"]),
        tool_def("tree_fit_silhouette", "Inverse procedural fitting: automatically evolve 3D tree parameters in <1s to match a reference silhouette image PNG or parametric shape descriptor.", json!({
            "image_path": { "type": "string" },
            "target_height_m": { "type": "number" },
            "species_hint": { "type": "string" },
            "canopy_aspect": { "type": "number" },
            "canopy_start_frac": { "type": "number" },
            "trunk_lean_deg": { "type": "number" },
            "density": { "type": "number" },
            "eval_budget": { "type": "integer" }
        }), &[]),
        tool_def("tree_breed_mutations", "Generate N mutated sibling variations of the active tree (Breed 3x3) and optionally adopt one by select_index.", json!({
            "count": { "type": "integer" },
            "strength": { "type": "number" },
            "salt": { "type": "integer" },
            "select_index": { "type": "integer" }
        }), &[]),
        tool_def("tree_generate_biome", "Generate a complete cohesive multi-species biome asset pack (temperate_forest, japanese_garden, boreal_taiga, savanna_desert, tropical_jungle, winter_alpine, flower_meadow, overgrown_ruins, kitchen_garden, wild_grassland, mediterranean_orchard, desert_oasis, botanical_conservatory, english_cottage_garden) with manifest JSON.", json!({
            "biome": { "type": "string" },
            "output_dir": { "type": "string" },
            "format": { "type": "string", "enum": ["glb", "fbx", "obj"] },
            "pack_atlas": { "type": "boolean" }
        }), &["output_dir"]),
        tool_def("tree_push_live", "Push the active plant/tree live to an open Botanica Studio GUI window (:47821), Blender MCP (:9876), or Unity MCP (:8080).", json!({
            "target": { "type": "string", "enum": ["studio", "blender", "unity"] }
        }), &[]),
    ]
}
