//! `botanica`: Sub-millisecond native Rust CLI + MCP server for Botanica Studio procedural 3D plants, trees, flowers, vines & crops.

mod bench;
mod mcp;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use clap::{Parser, Subcommand};
use serde_json::json;
use tree_core::export::{export_mesh, save_project_json};
use tree_core::imposter::build_imposter_mesh;
use tree_core::lod::generate_lods;
use tree_core::params::*;
use tree_core::presets::{self, PRESET_NAMES};
use tree_core::render::{CameraPreset, RenderOptions};
use tree_core::sample_cache;
use tree_core::tre_samples;
use tree_core::TreeSession;

#[derive(Parser)]
#[command(name = "botanica", version, about = "Botanica Studio — sub-1ms native 3D procedural botany generator, Tree It 1-to-1 sample engine, CLI, and MCP server")]
struct Cli {
    /// Load an existing .ntree.json project or .tre sample before running the command
    #[arg(long, global = true)]
    project: Option<String>,

    /// Load a built-in species preset before running the command
    #[arg(long, global = true)]
    preset: Option<String>,

    /// Load a Tree It samples Library .tre sample (1-to-1 cached if baked)
    #[arg(long, global = true)]
    sample: Option<String>,

    /// Save the modified project to this .ntree.json path after the command
    #[arg(long, global = true)]
    save_project: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the native sub-millisecond JSON-RPC 2.0 MCP server on stdio
    Mcp,

    /// Launch the native Botanica Studio 3D GUI (`botanica-studio`)
    Gui {
        /// Optional .tre sample, preset, or .ntree.json path to open immediately
        target: Option<String>,
    },

    /// Print status, exact meter dimensions, and polygon counts as JSON
    Info,

    /// Inspect or load built-in presets and installed textures
    Preset {
        #[command(subcommand)]
        action: PresetAction,
    },

    /// List, inspect, load, or bake exact 1-to-1 binary cache for all 46 Tree It samples Library .tre files
    Sample {
        #[command(subcommand)]
        action: SampleAction,
    },

    /// One-shot declarative tree creation, parameter editing, AO baking, rendering, and export
    Generate {
        /// Random seed override
        #[arg(long)]
        seed: Option<u32>,

        /// Set parameters as tab:key=value (repeatable, e.g. --set tree:global_tree_scale=200 --set branch:count=4)
        #[arg(long = "set")]
        sets: Vec<String>,

        /// Set curve as tab:curve=x0,y0;x1,y1;... (repeatable)
        #[arg(long = "curve")]
        curves: Vec<String>,

        /// Add generator kind (trunk, branch, twig, roots, knots, leaf, frond, flower, mesh)
        #[arg(long = "add-gen")]
        add_gens: Vec<String>,

        /// Bake vertex Ambient Occlusion before rendering/exporting
        #[arg(long)]
        ao: bool,

        /// Export 3D mesh to .obj, .fbx, or .glb
        #[arg(long)]
        export: Option<PathBuf>,

        /// Render preview PNG to this path
        #[arg(long)]
        render: Option<PathBuf>,

        /// Render camera preset (perspective, front, side, top, back)
        #[arg(long, default_value = "perspective")]
        camera: String,

        /// Render output resolution (square px)
        #[arg(long, default_value_t = 1024)]
        size: u32,

        /// Render with transparent RGBA background
        #[arg(long)]
        transparent: bool,

        /// Also write _Normal, _Roughness, _Alpha maps
        #[arg(long)]
        save_all_maps: bool,
    },

    /// List or set parameters on a specific tab (tree, trunk, branch, leaf, mesh)
    Param {
        #[command(subcommand)]
        action: ParamAction,
    },

    /// Manage generators (list, add, duplicate, delete, rename, show-only)
    Generator {
        #[command(subcommand)]
        action: GeneratorAction,
    },

    /// Render the active tree headlessly to PNG (+ optional PBR/Alpha/SDF maps)
    Render {
        output: PathBuf,
        #[arg(long, default_value = "perspective")]
        camera: String,
        #[arg(long, default_value_t = 1024)]
        size: u32,
        #[arg(long, default_value_t = 0.0)]
        yaw: f32,
        #[arg(long, default_value_t = 0.0)]
        pitch: f32,
        #[arg(long)]
        transparent: bool,
        #[arg(long)]
        save_all_maps: bool,
        #[arg(long)]
        sdf: bool,
    },

    /// Export active tree mesh to .obj, .fbx, or .glb
    Export {
        output: PathBuf,
        #[arg(long)]
        format: Option<String>,
    },

    /// Generate LOD0..LODN meshes into an output directory
    Lod {
        output_dir: PathBuf,
        #[arg(long, default_value = "obj")]
        format: String,
        #[arg(long, default_value_t = 3)]
        levels: u32,
    },

    /// Generate tapered cross-plane imposter mesh + texture into an output directory
    Imposter {
        output_dir: PathBuf,
        #[arg(long, default_value = "obj")]
        format: String,
        #[arg(long, default_value_t = 512)]
        size: u32,
        #[arg(long, default_value_t = 2)]
        planes: u32,
    },

    /// Bake or clear Vertex Ambient Occlusion
    Ao {
        #[arg(long)]
        clear: bool,
        #[arg(long, default_value_t = 16)]
        rays: u32,
        #[arg(long, default_value_t = 65.0)]
        strength: f32,
    },

    /// Analyze VRChat Quest/PC & Game Engine polygon/material/VRAM budget
    Budget {
        #[arg(long, default_value = "pc_vrchat")]
        target: String,
    },

    /// Pack all textures into a single 1-Draw-Call PBR Atlas + Lightmap UV2
    Atlas {
        output_dir: PathBuf,
        #[arg(long, default_value_t = 1024)]
        size: u32,
    },

    /// Bake an NxN Octahedral Hemisphere Impostor Atlas (Albedo + Normal + Depth + GLB)
    Octahedral {
        output_dir: PathBuf,
        #[arg(long, default_value_t = 8)]
        grid: u32,
        #[arg(long, default_value_t = 96)]
        tile: u32,
    },

    /// Export LOD0..LOD3 into a SINGLE Binary FBX 7.4 or GLB file
    LodGroup {
        output: PathBuf,
        #[arg(long)]
        format: Option<String>,
        #[arg(long, alias = "impostor")]
        imposter: bool,
    },

    /// Inverse procedural fit: evolve 3D tree parameters in <1s from a silhouette image or aspect descriptor
    Fit {
        #[arg(long)]
        image: Option<PathBuf>,
        #[arg(long, default_value_t = 6.0)]
        height: f32,
        #[arg(long)]
        species: Option<String>,
        #[arg(long, default_value_t = 0.72)]
        aspect: f32,
        #[arg(long, default_value_t = 144)]
        evals: usize,
        #[arg(long)]
        export: Option<PathBuf>,
    },

    /// Generate a complete multi-species biome pack (temperate_forest, japanese_garden, boreal_taiga, savanna_desert, tropical_jungle, winter_alpine)
    Biome {
        biome: String,
        output_dir: PathBuf,
        #[arg(long, default_value = "glb")]
        format: String,
        #[arg(long)]
        atlas: bool,
    },

    /// Push active tree live to Studio GUI (:47821), Blender (:9876), or Unity (:8080)
    Push {
        #[arg(default_value = "studio")]
        target: String,
    },

    /// Run randomized 1,000-case verification suite (latency <1ms, zero NaNs, determinism, height law, exports, exact samples)
    Bench {
        #[arg(long, default_value_t = 1000)]
        cases: usize,
    },
}

#[derive(Subcommand)]
enum PresetAction {
    List,
    Library,
}

#[derive(Subcommand)]
enum SampleAction {
    /// List all 46 .tre samples from Tree It samples Library and their 1-to-1 cache status
    List,
    /// Bake a single exported Tree It OBJ+MTL into a <1ms binary .ntreemesh cache entry
    Bake {
        obj_path: PathBuf,
        tre_path: PathBuf,
        #[arg(long, default_value_t = 0.01)]
        scale: f32,
    },
    /// Convert every OBJ inside sample_cache/raw_obj/* into flat binary sample_cache/*.ntreemesh
    BakeAll {
        #[arg(long, default_value_t = 0.01)]
        scale: f32,
    },
}

#[derive(Subcommand)]
enum ParamAction {
    List {
        tab: String,
        #[arg(long)]
        gen_index: Option<usize>,
    },
    Set {
        tab: String,
        #[arg(long)]
        gen_index: Option<usize>,
        pairs: Vec<String>,
    },
}

#[derive(Subcommand)]
enum GeneratorAction {
    List,
    Add { kind: String },
    Duplicate { tab: String, index: Option<usize> },
    Delete { tab: String, index: Option<usize> },
    Rename { tab: String, index: usize, name: String },
    ShowOnly { tab: String, index: Option<usize> },
}

fn parse_scalar(raw: &str) -> serde_json::Value {
    if raw.eq_ignore_ascii_case("true") {
        return json!(true);
    }
    if raw.eq_ignore_ascii_case("false") {
        return json!(false);
    }
    if let Ok(i) = raw.parse::<i64>() {
        return json!(i);
    }
    if let Ok(f) = raw.parse::<f64>() {
        return json!(f);
    }
    json!(raw)
}

fn load_initial_session(cli: &Cli) -> Result<TreeSession, String> {
    let mut s = TreeSession::new();
    if let Some(ref pr) = cli.preset {
        s.load_preset(pr)?;
    }
    if let Some(ref sp) = cli.sample {
        s.open_any(sp)?;
    }
    if let Some(ref p) = cli.project {
        s.open_any(p)?;
    }
    Ok(s)
}

fn main() {
    let cli = Cli::parse();
    let t0 = Instant::now();

    if let Commands::Mcp = &cli.command {
        if let Err(e) = mcp::run_mcp_stdio() {
            eprintln!("MCP server error: {e}");
            std::process::exit(1);
        }
        return;
    }

    if let Commands::Gui { target } = &cli.command {
        let gui_name = if cfg!(windows) { "botanica-studio.exe" } else { "botanica-studio" };
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(if cfg!(windows) { "botanica.exe" } else { "botanica" }));
        let gui_exe = exe.with_file_name(gui_name);
        let mut cmd = Command::new(&gui_exe);
        if let Some(t) = target.as_ref().or(cli.sample.as_ref()).or(cli.project.as_ref()) {
            cmd.arg(t);
        }
        match cmd.spawn() {
            Ok(child) => {
                println!("{}", json!({ "launched": gui_exe.to_string_lossy(), "pid": child.id() }));
            }
            Err(e) => {
                eprintln!("Failed launching {}: {e}", gui_exe.display());
                std::process::exit(1);
            }
        }
        return;
    }

    let result: Result<serde_json::Value, String> = (|| {
        match &cli.command {
            Commands::Preset { action } => match action {
                PresetAction::List => Ok(json!({ "presets": PRESET_NAMES })),
                PresetAction::Library => Ok(presets::scan_texture_library()),
            },
            Commands::Sample { action } => {
                let cache_dir = sample_cache::default_sample_cache_dir();
                match action {
                    SampleAction::List => {
                        let s = TreeSession::new();
                        let list = s.list_tre_samples();
                        let cached = list.iter().filter(|x| x.get("exact_1to1_cached").and_then(|v| v.as_bool()).unwrap_or(false)).count();
                        Ok(json!({ "total": list.len(), "exact_1to1_cached_count": cached, "cache_dir": cache_dir.to_string_lossy(), "samples": list }))
                    }
                    SampleAction::Bake { obj_path, tre_path, scale } => {
                        let mesh = sample_cache::import_treeit_obj_to_mesh(obj_path, *scale)?;
                        let dst = sample_cache::cached_mesh_path(&cache_dir, tre_path);
                        sample_cache::save_binary_mesh(&mesh, &dst)?;
                        Ok(json!({
                            "tre": tre_path.to_string_lossy(),
                            "cached_mesh": dst.to_string_lossy(),
                            "stats": mesh.stats,
                            "submeshes": mesh.submeshes.len(),
                        }))
                    }
                    SampleAction::BakeAll { scale } => {
                        let samples = tre_samples::list_tre_samples(None);
                        let mut baked = 0usize;
                        let mut missing = Vec::new();
                        let mut failed = Vec::new();
                        for entry in &samples {
                            let tre_p = Path::new(&entry.path);
                            let obj_p = sample_cache::cached_obj_path(&cache_dir, tre_p);
                            if !obj_p.is_file() {
                                missing.push(entry.name.clone());
                                continue;
                            }
                            match sample_cache::import_treeit_obj_to_mesh(&obj_p, *scale) {
                                Ok(mesh) => {
                                    let dst = sample_cache::cached_mesh_path(&cache_dir, tre_p);
                                    if let Err(e) = sample_cache::save_binary_mesh(&mesh, &dst) {
                                        failed.push(format!("{}: {e}", entry.name));
                                    } else {
                                        baked += 1;
                                    }
                                }
                                Err(e) => failed.push(format!("{}: {e}", entry.name)),
                            }
                        }
                        Ok(json!({
                            "total_samples": samples.len(),
                            "baked": baked,
                            "missing_raw_obj": missing,
                            "failed": failed,
                        }))
                    }
                }
            }
            Commands::Bench { cases } => {
                let cache_dir = sample_cache::default_sample_cache_dir();
                let rep = bench::run_benchmark(*cases, &cache_dir);
                Ok(serde_json::to_value(rep).unwrap())
            }
            _ => {
                let mut session = load_initial_session(&cli)?;
                let out = match &cli.command {
                    Commands::Info => session.status_json(),
                    Commands::Param { action } => match action {
                        ParamAction::List { tab, gen_index } => {
                            let t = TabKind::parse(tab)?;
                            let groups = session.project.list_parameters(t, *gen_index)?;
                            json!({ "tab": t.as_str(), "groups": groups })
                        }
                        ParamAction::Set { tab, gen_index, pairs } => {
                            let t = TabKind::parse(tab)?;
                            let mut map = serde_json::Map::new();
                            for kv in pairs {
                                let (k, v) = kv.split_once('=').ok_or_else(|| format!("Expected key=value, got '{kv}'"))?;
                                map.insert(k.trim().to_string(), parse_scalar(v.trim()));
                            }
                            session.set_params_batch(t, *gen_index, &map, true)?
                        }
                    },
                    Commands::Generator { action } => match action {
                        GeneratorAction::List => session.generators_summary(),
                        GeneratorAction::Add { kind } => {
                            let k = GeneratorAddKind::parse(kind)?;
                            let (tab, idx, nm) = session.add_generator(k);
                            json!({ "tab": tab.as_str(), "index": idx, "name": nm, "stats": session.mesh.stats })
                        }
                        GeneratorAction::Duplicate { tab, index } => {
                            session.generator_action(TabKind::parse(tab)?, "duplicate", *index, None)?
                        }
                        GeneratorAction::Delete { tab, index } => {
                            session.generator_action(TabKind::parse(tab)?, "delete", *index, None)?
                        }
                        GeneratorAction::Rename { tab, index, name } => {
                            session.generator_action(TabKind::parse(tab)?, "rename", Some(*index), Some(name))?
                        }
                        GeneratorAction::ShowOnly { tab, index } => {
                            session.generator_action(TabKind::parse(tab)?, "show_only", *index, None)?
                        }
                    },
                    Commands::Ao { clear, rays, strength } => {
                        if *clear {
                            session.clear_ao();
                            json!({ "ao_baked": false })
                        } else {
                            let us = session.calculate_ao(Some(*rays), Some(*strength), None);
                            json!({ "ao_baked": true, "ao_compute_us": us, "stats": session.mesh.stats })
                        }
                    }
                    Commands::Render { output, camera, size, yaw, pitch, transparent, save_all_maps, sdf } => {
                        let opts = RenderOptions {
                            width: *size,
                            height: *size,
                            camera: CameraPreset::parse(camera)?,
                            yaw_offset_deg: *yaw,
                            pitch_offset_deg: *pitch,
                            background: if *transparent { [0, 0, 0, 0] } else { [20, 22, 26, 255] },
                            save_all_maps: *save_all_maps,
                            signed_distance_field: *sdf,
                            ..RenderOptions::default()
                        };
                        session.render_to_file(output, &opts)?
                    }
                    Commands::Export { output, format } => {
                        let rep = session.export_to(output, format.as_deref())?;
                        serde_json::to_value(rep).unwrap()
                    }
                    Commands::Lod { output_dir, format, levels } => {
                        session.project.lod.levels = (*levels).clamp(1, 3);
                        std::fs::create_dir_all(output_dir).map_err(|e| e.to_string())?;
                        let base = session.project.name.replace([' ', '/', '\\'], "_");
                        let mut items = Vec::new();
                        for (tag, mesh) in generate_lods(&session.project) {
                            let p = output_dir.join(format!("{base}_{tag}.{format}"));
                            let rep = export_mesh(&mesh, &session.project.export, &p, Some(format))?;
                            items.push(json!({ "level": tag, "report": rep }));
                        }
                        json!({ "output_dir": output_dir.to_string_lossy(), "lods": items })
                    }
                    Commands::Imposter { output_dir, format, size, planes } => {
                        session.project.imposter.cross_planes = (*planes).clamp(1, 4);
                        std::fs::create_dir_all(output_dir).map_err(|e| e.to_string())?;
                        let base = session.project.name.replace([' ', '/', '\\'], "_");
                        let tex_p = output_dir.join(format!("{base}_imposter.png"));
                        session.render_to_file(&tex_p, &RenderOptions { width: *size, height: *size, camera: CameraPreset::Front, ..RenderOptions::default() })?;
                        session.ensure_mesh();
                        let imp = build_imposter_mesh(&session.mesh, &session.project.imposter, Some(tex_p.to_string_lossy().into_owned()));
                        let mesh_p = output_dir.join(format!("{base}_imposter.{format}"));
                        let rep = export_mesh(&imp, &session.project.export, &mesh_p, Some(format))?;
                        json!({ "texture": tex_p.to_string_lossy(), "mesh": rep })
                    }
                    Commands::Generate { seed, sets, curves, add_gens, ao, export, render, camera, size, transparent, save_all_maps } => {
                        if let Some(sd) = seed {
                            session.project.general.seed = *sd;
                            session.mark_dirty();
                        }
                        for g in add_gens {
                            let k = GeneratorAddKind::parse(g)?;
                            session.add_generator(k);
                        }
                        for expr in sets {
                            let (tab_s, rest) = expr.split_once(':').ok_or_else(|| format!("Expected tab:key=val, got '{expr}'"))?;
                            let (k, v) = rest.split_once('=').ok_or_else(|| format!("Expected tab:key=val, got '{expr}'"))?;
                            let tab = TabKind::parse(tab_s)?;
                            let pv = ParamValue::from_json(&parse_scalar(v.trim()));
                            session.project.set_parameter(tab, None, k.trim(), &pv)?;
                            session.mark_dirty();
                        }
                        for expr in curves {
                            let (tab_s, rest) = expr.split_once(':').ok_or_else(|| format!("Expected tab:curve=x0,y0;x1,y1, got '{expr}'"))?;
                            let (cname, pts_s) = rest.split_once('=').ok_or_else(|| format!("Expected tab:curve=pts, got '{expr}'"))?;
                            let tab = TabKind::parse(tab_s)?;
                            let mut pts = Vec::new();
                            for tok in pts_s.split(';') {
                                if let Some((xs, ys)) = tok.split_once(',') {
                                    if let (Ok(x), Ok(y)) = (xs.trim().parse::<f32>(), ys.trim().parse::<f32>()) {
                                        pts.push([x, y]);
                                    }
                                }
                            }
                            session.project.set_curve(tab, None, cname.trim(), pts, None)?;
                            session.mark_dirty();
                        }
                        session.ensure_mesh();
                        if *ao {
                            session.calculate_ao(None, None, None);
                        }
                        let mut out_obj = serde_json::Map::new();
                        out_obj.insert("status".into(), session.status_json());
                        if let Some(ep) = export {
                            let rep = session.export_to(ep, None)?;
                            out_obj.insert("export".into(), serde_json::to_value(rep).unwrap());
                        }
                        if let Some(rp) = render {
                            let opts = RenderOptions {
                                width: *size,
                                height: *size,
                                camera: CameraPreset::parse(camera)?,
                                background: if *transparent { [0, 0, 0, 0] } else { [20, 22, 26, 255] },
                                save_all_maps: *save_all_maps,
                                ..RenderOptions::default()
                            };
                            let r = session.render_to_file(rp, &opts)?;
                            out_obj.insert("render".into(), r);
                        }
                        serde_json::Value::Object(out_obj)
                    }
                    Commands::Budget { target } => {
                        let bt = BudgetTarget::parse(target)?;
                        serde_json::to_value(session.budget_report(Some(bt))).unwrap()
                    }
                    Commands::Atlas { output_dir, size } => {
                        let uv2 = session.generate_lightmap_uv2();
                        let rep = session.pack_single_atlas(*size, output_dir, None)?;
                        json!({ "atlas": rep, "lightmap_uv2_triangles": uv2, "budget": session.budget_report(None) })
                    }
                    Commands::Octahedral { output_dir, grid, tile } => {
                        let rep = session.bake_octahedral_imposter(*grid, *tile, output_dir)?;
                        serde_json::to_value(rep).unwrap()
                    }
                    Commands::LodGroup { output, format, imposter } => {
                        let rep = session.export_lod_group_to(output, format.as_deref(), *imposter)?;
                        serde_json::to_value(rep).unwrap()
                    }
                    Commands::Fit { image, height, species, aspect, evals, export } => {
                        let rep = if let Some(img) = image {
                            session.fit_to_silhouette_image(img, *height, species.as_deref(), *evals)?
                        } else {
                            let desc = tree_core::fit::SilhouetteDescriptor {
                                species_hint: species.clone(),
                                target_height_m: *height,
                                canopy_aspect: *aspect,
                                ..Default::default()
                            };
                            session.fit_to_descriptor(&desc, *evals)
                        };
                        let mut res = json!({ "fit": rep, "status": session.status_json() });
                        if let Some(ep) = export {
                            let er = session.export_to(ep, None)?;
                            res["export"] = serde_json::to_value(er).unwrap();
                        }
                        res
                    }
                    Commands::Biome { biome, output_dir, format, atlas } => {
                        TreeSession::generate_biome_pack(biome, output_dir, format, *atlas)?
                    }
                    Commands::Push { target } => match target.to_ascii_lowercase().as_str() {
                        "studio" | "gui" => {
                            let port = tree_core::live_sync::push_project_live_sync(&session.project)?;
                            json!({ "target": "studio", "port": port, "name": session.project.name })
                        }
                        "blender" => {
                            let tmp = std::env::temp_dir().join("botanica_studio_live_bridge.glb");
                            session.export_to(&tmp, Some("glb"))?;
                            let msg = tree_core::live_sync::push_glb_to_blender(&tmp, &session.project.name)?;
                            json!({ "target": "blender", "file": tmp.to_string_lossy(), "response": msg })
                        }
                        "unity" => {
                            let tmp = std::env::temp_dir().join("botanica_studio_live_bridge.fbx");
                            session.export_to(&tmp, Some("fbx"))?;
                            let msg = tree_core::live_sync::ping_unity_mcp_import(&tmp)?;
                            json!({ "target": "unity", "file": tmp.to_string_lossy(), "response": msg })
                        }
                        other => return Err(format!("Unknown push target '{other}'")),
                    },
                    Commands::Mcp | Commands::Gui { .. } | Commands::Preset { .. } | Commands::Sample { .. } | Commands::Bench { .. } => unreachable!(),
                };
                if let Some(ref sp) = cli.save_project {
                    save_project_json(&session.project, sp)?;
                }
                Ok(out)
            }
        }
    })();

    match result {
        Ok(mut val) => {
            let elapsed_us = t0.elapsed().as_micros() as u64;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("cli_elapsed_us".into(), json!(elapsed_us));
            }
            println!("{}", serde_json::to_string_pretty(&val).unwrap());
        }
        Err(e) => {
            eprintln!("{}", json!({ "error": e }));
            std::process::exit(1);
        }
    }
}
