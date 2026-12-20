#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! `botanica-studio`: Native Rust 3D Botanica Studio in the Apple Liquid Glass design system.
//! Features:
//!   - Real-time OpenGL 3.3 PBR + Normal Mapping + Leaf SSS + 1536px PCF Shadow Map + Ground Shadow Catcher
//!   - Apple Liquid Glass optical compositor (5-level Jorge Jimenez Gaussian pyramid + Cauchy RGB prism dispersion)
//!   - Direct 3D Sculpting (Pick / Freehand Draw / Prune / Bend), A/B Split-Screen Curtain, 1.75m Human Scale & 3x3 Grove
//!   - Live MCP <-> GUI Hot-Sync (:47821), Breed 3x3 Evolutionary Gallery, Inverse Silhouette Fitting
//!   - Binary FBX 7.4, Embedded-Texture GLB, Single-File LODGroup, Octahedral 8x8 Impostor, Lightmap UV2, 1-Draw-Call Atlas
//!   - Direct 1-click Blender (:9876) & Unity MCP (:8080) bridges, native OS `rfd` dialogs, Drag & Drop, and full hotkeys

mod glass_gl;
mod theme;
mod thumbnails;
mod widgets;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use tree_core::atlas::analyze_budget;
use tree_core::export::save_project_json;
use tree_core::fit::breed_mutations;
use tree_core::imposter::build_imposter_mesh;
use tree_core::live_sync::LiveSyncServer;
use tree_core::lod::generate_lods;
use tree_core::mesh::{pick_mesh_ray, PartKind, TreeMesh};
use tree_core::params::*;
use tree_core::presets::{self, preset_category, BIOME_NAMES, PRESET_NAMES};
use tree_core::proc_tex::{PROC_BARK_URIS, PROC_FLOWER_URIS, PROC_LEAF_URIS};
use tree_core::render::{CameraPreset, RenderOptions};
use tree_core::TreeSession;

use crate::glass_gl::{
    make_bg_glass_callback, make_modal_glass_callback, GlassCorner, GlassElement, GlassFrameParams, GlassKind,
    LiquidGlassRenderer, OrbitCamera, PhotoBgStyle,
};
use crate::theme::{
    apply_egui_theme, apply_win32_dwm_chrome, format_hex, install_liquid_glass_fonts, resolve_theme, u32_to_f32,
    AppThemeSettings, ResolvedTheme, ThemePreset,
};
use crate::thumbnails::ThumbnailBank;
use crate::widgets::{
    glass_curve_editor, glass_pill_button, glass_primary_button, glass_sidebar_item, glass_slider, glass_toggle,
    render_appearance_studio, section_micro_header, semibold_font, soft_border, soft_fill, GlassQueue, SidebarIcon,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum StudioRoute {
    Viewport,
    Breed,
    Samples,
    Presets,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveModal {
    None,
    Appearance,
    ExportTools,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SculptTool {
    Orbit,
    Pick,
    Draw,
    Prune,
    Bend,
}

impl SculptTool {
    fn label(&self) -> &'static str {
        match self {
            Self::Orbit => "Orbit",
            Self::Pick => "Pick",
            Self::Draw => "Draw",
            Self::Prune => "Prune",
            Self::Bend => "Bend",
        }
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
struct BatchRenderJob {
    #[serde(default = "default_batch_kind")]
    kind: String, // "photo" | "ui"
    preset: Option<String>,
    output: String,
    size: Option<u32>,
    bg: Option<String>,
    theme: Option<String>,
    view: Option<String>,
    tab: Option<String>,
    preset_cat: Option<String>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    zoom: Option<f32>,
    target_y_bias: Option<f32>,
    sun_az: Option<f32>,
    sun_el: Option<f32>,
    soil: Option<bool>,
    dof: Option<f32>,
    fov: Option<f32>,
    seed: Option<u32>,
    samples: Option<u32>,
    companion_preset: Option<String>,
}

fn default_batch_kind() -> String {
    "photo".to_string()
}

#[derive(Clone, Default)]
struct LaunchArgs {
    target: Option<String>,
    theme_override: Option<ThemePreset>,
    glass_preset_override: Option<usize>,
    hue_shift_override: Option<i16>,
    initial_route: Option<StudioRoute>,
    open_appearance: bool,
    open_export: bool,
    reduce_transparency: bool,
    show_split: bool,
    show_human: bool,
    show_grove: bool,
    camera: Option<CameraPreset>,
    initial_tab: Option<TabKind>,
    initial_preset_cat: Option<String>,
    screenshot_out: Option<PathBuf>,
    photo_out: Option<PathBuf>,
    photo_size: Option<u32>,
    photo_bg: Option<String>,
    yaw_deg: Option<f32>,
    pitch_deg: Option<f32>,
    zoom_mult: Option<f32>,
    sun_az_deg: Option<f32>,
    sun_el_deg: Option<f32>,
    headless: bool,
    batch_manifest: Option<PathBuf>,
}

fn parse_launch_args() -> LaunchArgs {
    let mut out = LaunchArgs::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--theme" if i + 1 < args.len() => {
                i += 1;
                out.theme_override = match args[i].to_ascii_lowercase().as_str() {
                    "dark" => Some(ThemePreset::Dark),
                    "light" => Some(ThemePreset::Light),
                    "violet" => Some(ThemePreset::Violet),
                    "rose" => Some(ThemePreset::Rose),
                    "ocean" => Some(ThemePreset::Ocean),
                    "forest" => Some(ThemePreset::Forest),
                    "custom" => Some(ThemePreset::Custom),
                    _ => None,
                };
            }
            "--glass" if i + 1 < args.len() => {
                i += 1;
                out.glass_preset_override = match args[i].to_ascii_lowercase().as_str() {
                    "clear" => Some(0),
                    "frost" => Some(1),
                    "prism" => Some(2),
                    "subtle" => Some(3),
                    _ => None,
                };
            }
            "--hue-shift" if i + 1 < args.len() => {
                i += 1;
                if let Ok(d) = args[i].parse::<i16>() {
                    out.hue_shift_override = Some(d);
                }
            }
            "--view" if i + 1 < args.len() => {
                i += 1;
                out.initial_route = match args[i].to_ascii_lowercase().as_str() {
                    "breed" => Some(StudioRoute::Breed),
                    "samples" => Some(StudioRoute::Samples),
                    "presets" => Some(StudioRoute::Presets),
                    _ => Some(StudioRoute::Viewport),
                };
            }
            "--camera" if i + 1 < args.len() => {
                i += 1;
                out.camera = CameraPreset::parse(&args[i]).ok();
            }
            "--tab" if i + 1 < args.len() => {
                i += 1;
                out.initial_tab = TabKind::parse(&args[i]).ok();
            }
            "--preset-cat" if i + 1 < args.len() => {
                i += 1;
                out.initial_preset_cat = Some(args[i].clone());
            }
            "--screenshot" if i + 1 < args.len() => {
                i += 1;
                out.screenshot_out = Some(PathBuf::from(&args[i]));
                out.headless = true;
            }
            "--photo" if i + 1 < args.len() => {
                i += 1;
                out.photo_out = Some(PathBuf::from(&args[i]));
                out.headless = true;
            }
            "--photo-size" if i + 1 < args.len() => {
                i += 1;
                out.photo_size = args[i].parse::<u32>().ok();
            }
            "--photo-bg" if i + 1 < args.len() => {
                i += 1;
                out.photo_bg = Some(args[i].clone());
            }
            "--yaw" if i + 1 < args.len() => {
                i += 1;
                out.yaw_deg = args[i].parse::<f32>().ok();
            }
            "--pitch" if i + 1 < args.len() => {
                i += 1;
                out.pitch_deg = args[i].parse::<f32>().ok();
            }
            "--zoom" if i + 1 < args.len() => {
                i += 1;
                out.zoom_mult = args[i].parse::<f32>().ok();
            }
            "--sun-az" if i + 1 < args.len() => {
                i += 1;
                out.sun_az_deg = args[i].parse::<f32>().ok();
            }
            "--sun-el" if i + 1 < args.len() => {
                i += 1;
                out.sun_el_deg = args[i].parse::<f32>().ok();
            }
            "--batch-render" if i + 1 < args.len() => {
                i += 1;
                out.batch_manifest = Some(PathBuf::from(&args[i]));
                out.headless = true;
            }
            "--headless" => out.headless = true,
            "--appearance" => out.open_appearance = true,
            "--export-modal" => out.open_export = true,
            "--reduce-transparency" => out.reduce_transparency = true,
            "--split" => out.show_split = true,
            "--human" => out.show_human = true,
            "--grove" => out.show_grove = true,
            other if !other.starts_with("--") => out.target = Some(other.to_string()),
            _ => {}
        }
        i += 1;
    }
    out
}

struct BotanicaStudioApp {
    session: TreeSession,
    mesh_arc: Arc<TreeMesh>,
    mesh_revision: u64,
    gl_renderer: Arc<Mutex<LiquidGlassRenderer>>,
    thumbs: ThumbnailBank,
    live_sync: Option<LiveSyncServer>,
    last_live_updates: u64,

    theme_settings: AppThemeSettings,
    theme: ResolvedTheme,
    dwm_dirty: bool,
    persist_theme_on_change: bool,

    active_modal: ActiveModal,
    appearance_slot: usize,
    appearance_hex: String,

    route: StudioRoute,
    active_tab: TabKind,
    camera: OrbitCamera,
    show_grid: bool,
    show_shadows: bool,
    show_human_scale: bool,
    show_grove: bool,
    split_enabled: bool,
    split_x_frac: f32,
    split_right_mode: MaterialMode,
    wind_enabled: bool,
    start_time: Instant,

    sculpt_tool: SculptTool,
    active_draw_stroke: Vec<[f32; 3]>,
    bending_branch_id: Option<u32>,

    breed_variants: Vec<TreeProject>,
    breed_strength: f32,
    breed_gen: u32,

    prev_glass_elements: Vec<GlassElement>,
    sample_entries: Vec<serde_json::Value>,
    sample_filter: String,
    sample_category: String,
    preset_category_filter: String,
    preset_search: String,
    bark_textures: Vec<String>,
    leaf_textures: Vec<String>,
    status_notice: String,
    last_op_us: u64,
    screenshot_out: Option<PathBuf>,
    screenshot_frames: u32,
    screenshot_done: Arc<std::sync::atomic::AtomicBool>,
    batch_jobs: Vec<BatchRenderJob>,
    batch_idx: usize,
    batch_job_loaded: bool,
    batch_job_frames: u32,
    batch_ui_busy: Arc<std::sync::atomic::AtomicBool>,
    batch_results: Vec<serde_json::Value>,
}

impl BotanicaStudioApp {
    fn new(cc: &eframe::CreationContext<'_>, launch: LaunchArgs) -> Self {
        install_liquid_glass_fonts(&cc.egui_ctx);

        let mut theme_settings = AppThemeSettings::load_or_default();
        let mut persist_theme_on_change = true;
        if let Some(p) = launch.theme_override {
            theme_settings.preset = p;
            persist_theme_on_change = false;
        }
        if let Some(gp) = launch.glass_preset_override {
            theme_settings.apply_glass_preset(gp);
            persist_theme_on_change = false;
        }
        if let Some(deg) = launch.hue_shift_override {
            theme_settings.hue_shift_deg = deg;
            persist_theme_on_change = false;
        }
        if launch.reduce_transparency {
            theme_settings.reduce_transparency = true;
            persist_theme_on_change = false;
        }
        let theme = resolve_theme(&theme_settings);
        apply_egui_theme(&cc.egui_ctx, theme);
        cc.egui_ctx.set_zoom_factor(theme_settings.ui_scale);

        let gl = cc.gl.as_ref().expect("eframe glow backend required");
        let gl_renderer = Arc::new(Mutex::new(LiquidGlassRenderer::new(gl)));
        let live_sync = LiveSyncServer::start();

        let mut session = TreeSession::new();
        let mut status_notice = String::from("Ready · PBR + Liquid Glass Studio v0.8");
        if let Some(ref target) = launch.target {
            let opened_sample = if !target.eq_ignore_ascii_case("spruce_2m_4br")
                && !target.eq_ignore_ascii_case("branch_only")
                && !presets::PRESET_NAMES.iter().any(|p| p.eq_ignore_ascii_case(target))
            {
                session.open_any(target).ok()
            } else {
                None
            };
            if let Some(v) = opened_sample {
                let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("loaded");
                status_notice = format!("Loaded '{target}' ({mode})");
            } else if session.load_preset(target).is_ok() {
                status_notice = format!("Loaded preset '{target}'");
            } else if let Ok(v) = session.open_any(target) {
                let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("loaded");
                status_notice = format!("Loaded '{target}' ({mode})");
            } else {
                status_notice = format!("Could not find '{target}' — loaded default spruce");
            }
        }
        let last_op_us = session.mesh.stats.build_time_us.max(1);

        let mut camera = OrbitCamera::default();
        camera.frame_bbox(session.mesh.bbox, launch.camera.unwrap_or(CameraPreset::Perspective));
        if let Some(y) = launch.yaw_deg {
            camera.yaw = y.to_radians();
        }
        if let Some(p) = launch.pitch_deg {
            camera.pitch = p.to_radians();
        }
        if let Some(z) = launch.zoom_mult {
            camera.distance = (camera.distance * z.clamp(0.25, 3.5)).max(0.15);
        }
        if let Some(sa) = launch.sun_az_deg {
            session.project.lighting.sun_azimuth_deg = sa;
        }
        if let Some(se) = launch.sun_el_deg {
            session.project.lighting.sun_elevation_deg = se;
        }

        let mut batch_jobs: Vec<BatchRenderJob> = Vec::new();
        if let Some(ref mf) = launch.batch_manifest {
            match std::fs::read_to_string(mf) {
                Ok(txt) => match serde_json::from_str::<Vec<BatchRenderJob>>(txt.trim_start_matches('\u{feff}')) {
                    Ok(parsed) => batch_jobs = parsed,
                    Err(e) => {
                        eprintln!("Failed parsing batch manifest {}: {e}", mf.display());
                        std::process::exit(2);
                    }
                },
                Err(e) => {
                    eprintln!("Failed reading batch manifest {}: {e}", mf.display());
                    std::process::exit(2);
                }
            }
        } else if let Some(ref pout) = launch.photo_out {
            batch_jobs.push(BatchRenderJob {
                kind: "photo".to_string(),
                preset: launch.target.clone(),
                output: pout.to_string_lossy().into_owned(),
                size: launch.photo_size,
                bg: launch.photo_bg.clone(),
                theme: None,
                view: None,
                tab: None,
                preset_cat: None,
                yaw: launch.yaw_deg,
                pitch: launch.pitch_deg,
                zoom: launch.zoom_mult,
                target_y_bias: None,
                sun_az: launch.sun_az_deg,
                sun_el: launch.sun_el_deg,
                soil: Some(true),
                dof: Some(1.1),
                fov: Some(36.0),
                seed: None,
                samples: Some(32),
                companion_preset: None,
            });
        }

        let sample_entries = session.list_tre_samples();
        let lib = presets::scan_texture_library();
        let to_vec = |k: &str| -> Vec<String> {
            lib.get("textures")
                .and_then(|t| t.get(k))
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default()
        };

        let breed_variants = breed_mutations(&session.project, 9, 0.28, 1);
        let appearance_hex = format_hex(theme_settings.custom_slot_u32(3));
        let mesh_arc = Arc::new(session.mesh.clone());
        let active_modal = if launch.open_appearance {
            ActiveModal::Appearance
        } else if launch.open_export {
            ActiveModal::ExportTools
        } else {
            ActiveModal::None
        };

        Self {
            session,
            mesh_arc,
            mesh_revision: 1,
            gl_renderer,
            thumbs: ThumbnailBank::new(),
            live_sync,
            last_live_updates: 0,
            theme_settings,
            theme,
            dwm_dirty: true,
            persist_theme_on_change,
            active_modal,
            appearance_slot: 3,
            appearance_hex,
            route: launch.initial_route.unwrap_or(StudioRoute::Viewport),
            active_tab: launch.initial_tab.unwrap_or(TabKind::Trunk),
            camera,
            show_grid: true,
            show_shadows: true,
            show_human_scale: launch.show_human,
            show_grove: launch.show_grove,
            split_enabled: launch.show_split,
            split_x_frac: 0.52,
            split_right_mode: MaterialMode::Wireframe,
            wind_enabled: false,
            start_time: Instant::now(),
            sculpt_tool: SculptTool::Orbit,
            active_draw_stroke: Vec::new(),
            bending_branch_id: None,
            breed_variants,
            breed_strength: 0.28,
            breed_gen: 1,
            prev_glass_elements: Vec::new(),
            sample_entries,
            sample_filter: String::new(),
            sample_category: String::from("All"),
            preset_category_filter: launch.initial_preset_cat.unwrap_or_else(|| String::from("All")),
            preset_search: String::new(),
            bark_textures: to_vec("bark"),
            leaf_textures: {
                let mut v = to_vec("leaves");
                v.extend(to_vec("flowers"));
                v
            },
            status_notice,
            last_op_us,
            screenshot_out: launch.screenshot_out,
            screenshot_frames: 0,
            screenshot_done: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            batch_jobs,
            batch_idx: 0,
            batch_job_loaded: false,
            batch_job_frames: 0,
            batch_ui_busy: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            batch_results: Vec::new(),
        }
    }

    fn sync_after_edit(&mut self, reframe: bool) {
        let t0 = Instant::now();
        self.session.ensure_mesh();
        self.last_op_us = self.session.mesh.stats.build_time_us.max(t0.elapsed().as_micros() as u64);
        self.mesh_arc = Arc::new(self.session.mesh.clone());
        self.mesh_revision = self.mesh_revision.wrapping_add(1).max(1);
        if reframe {
            self.camera.frame_bbox(self.session.mesh.bbox, self.session.camera);
        }
    }

    fn regenerate_breed_gallery(&mut self) {
        self.breed_gen = self.breed_gen.wrapping_add(1);
        self.breed_variants = breed_mutations(&self.session.project, 9, self.breed_strength, self.breed_gen);
        self.thumbs.clear_prefix("breed::");
    }

    fn default_export_dir() -> PathBuf {
        if let Ok(d) = std::env::var("BOTANICA_STUDIO_EXPORT_DIR").or_else(|_| std::env::var("NYADES_TREE_EXPORT_DIR")) {
            return PathBuf::from(d);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                    if root.join("Cargo.toml").is_file() {
                        return root.join("exports");
                    }
                }
                return dir.join("exports");
            }
        }
        PathBuf::from("exports")
    }

    fn export_quick(&mut self, ext: &str, use_dialog: bool) {
        let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
        let path = if use_dialog {
            match rfd::FileDialog::new()
                .set_file_name(format!("{safe}.{ext}"))
                .add_filter(ext.to_ascii_uppercase(), &[ext])
                .save_file()
            {
                Some(p) => p,
                None => return,
            }
        } else {
            let out_dir = Self::default_export_dir();
            let _ = std::fs::create_dir_all(&out_dir);
            out_dir.join(format!("{safe}.{ext}"))
        };
        match self.session.export_to(&path, Some(ext)) {
            Ok(rep) => {
                self.status_notice = format!(
                    "Exported {} ({:.1} KB · {} tris)",
                    path.file_name().unwrap().to_string_lossy(),
                    rep.primary_bytes as f64 / 1024.0,
                    rep.triangles
                );
            }
            Err(e) => self.status_notice = format!("Export failed: {e}"),
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Botanica Studio / Tree It", &["json", "tre", "obj"])
            .pick_file()
        {
            self.handle_dropped_or_picked_file(p);
        }
    }

    fn save_project_dialog(&mut self) {
        let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(format!("{safe}.ntree.json"))
            .add_filter("Botanica Studio Project", &["json"])
            .save_file()
        {
            match save_project_json(&self.session.project, &p) {
                Ok(saved) => self.status_notice = format!("Saved {}", saved.file_name().unwrap().to_string_lossy()),
                Err(e) => self.status_notice = format!("Save failed: {e}"),
            }
        }
    }

    fn handle_dropped_or_picked_file(&mut self, path: PathBuf) {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let path_str = path.to_string_lossy().into_owned();
        match ext.as_str() {
            "json" | "tre" => match self.session.open_any(&path_str) {
                Ok(v) => {
                    let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("loaded");
                    self.last_op_us = self.session.mesh.stats.build_time_us.max(1);
                    self.mesh_arc = Arc::new(self.session.mesh.clone());
                    self.mesh_revision = self.mesh_revision.wrapping_add(1).max(1);
                    self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Perspective);
                    self.route = StudioRoute::Viewport;
                    self.status_notice = format!("Opened {} ({mode})", self.session.project.name);
                }
                Err(e) => self.status_notice = format!("Open failed: {e}"),
            },
            "obj" => {
                if self.session.project.meshes.is_empty() {
                    self.session.add_generator(GeneratorAddKind::Mesh);
                }
                let idx = self.session.project.selected_mesh.min(self.session.project.meshes.len() - 1);
                let mg = &mut self.session.project.meshes[idx];
                mg.primitive = PrimitiveType::CustomObj;
                mg.custom_mesh_path = Some(path_str);
                if mg.count == 0 {
                    mg.count = 16;
                }
                self.active_tab = TabKind::Mesh;
                self.session.mark_dirty();
                self.sync_after_edit(false);
                self.status_notice = format!("Attached custom OBJ {}", path.file_name().unwrap().to_string_lossy());
            }
            "png" | "jpg" | "jpeg" | "bmp" | "tga" => {
                let target_tab = if self.active_tab == TabKind::Leaf { TabKind::Leaf } else { TabKind::Trunk };
                if self.session.set_texture(target_tab, None, "diffuse", Some(path_str)).is_ok() {
                    self.sync_after_edit(false);
                    self.status_notice = format!("Applied texture to {:?}", target_tab);
                }
            }
            _ => self.status_notice = format!("Unsupported dropped file '.{ext}'"),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                if self.active_modal != ActiveModal::None {
                    self.active_modal = ActiveModal::None;
                } else if self.sculpt_tool != SculptTool::Orbit {
                    self.sculpt_tool = SculptTool::Orbit;
                } else if self.route != StudioRoute::Viewport {
                    self.route = StudioRoute::Viewport;
                }
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) && self.session.undo() {
                self.sync_after_edit(false);
                self.status_notice = "Undo".into();
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Y) && self.session.redo() {
                self.sync_after_edit(false);
                self.status_notice = "Redo".into();
            }
            if !i.modifiers.ctrl && !i.modifiers.alt {
                if i.key_pressed(egui::Key::F) {
                    self.camera.frame_bbox(self.session.mesh.bbox, self.session.camera);
                }
                if i.key_pressed(egui::Key::Space) {
                    self.wind_enabled = !self.wind_enabled;
                }
                if i.key_pressed(egui::Key::R) {
                    let s = self.session.randomize_seed();
                    self.sync_after_edit(false);
                    self.status_notice = format!("Randomized seed -> {s}");
                }
                if i.key_pressed(egui::Key::G) {
                    self.show_grid = !self.show_grid;
                }
                if i.key_pressed(egui::Key::W) {
                    self.session.project.general.material_mode = if self.session.project.general.material_mode == MaterialMode::Wireframe {
                        MaterialMode::Textured
                    } else {
                        MaterialMode::Wireframe
                    };
                }
                if i.key_pressed(egui::Key::H) {
                    self.show_human_scale = !self.show_human_scale;
                }
                if i.key_pressed(egui::Key::B) {
                    self.show_grove = !self.show_grove;
                }
                if i.key_pressed(egui::Key::S) {
                    self.split_enabled = !self.split_enabled;
                }
                if i.key_pressed(egui::Key::Num1) {
                    self.session.camera = CameraPreset::Perspective;
                    self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Perspective);
                }
                if i.key_pressed(egui::Key::Num2) {
                    self.session.camera = CameraPreset::Front;
                    self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Front);
                }
                if i.key_pressed(egui::Key::Num3) {
                    self.session.camera = CameraPreset::Side;
                    self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Side);
                }
                if i.key_pressed(egui::Key::Num4) {
                    self.session.camera = CameraPreset::Top;
                    self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Top);
                }
            }
        });
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::O)) {
            self.open_file_dialog();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_project_dialog();
        }
        // Handle OS Drag & Drop files onto the studio window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|df| df.path.clone())
                .collect()
        });
        for p in dropped {
            self.handle_dropped_or_picked_file(p);
        }
    }

    fn draw_sidebar(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, sidebar_rect: Rect) {
        let t = self.theme;
        glass.push(
            sidebar_rect,
            18.0,
            GlassCorner::Squircle,
            GlassKind::Sidebar,
            u32_to_f32(t.panel_u32),
            0.52,
            0.0,
            0.0,
            0.0,
        );

        let inner = sidebar_rect.shrink2(Vec2::new(14.0, 16.0));
        egui::Area::new(Id::new("qw_sidebar_area"))
            .fixed_pos(inner.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());

                // Brand row (rounded icon + app title)
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter().rect_filled(ir, CornerRadius::same(8), t.accent);
                    ui.painter().text(ir.center(), Align2::CENTER_CENTER, "B", semibold_font(14.5), t.on_accent);
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Botanica Studio").font(semibold_font(15.0)).color(t.fg));
                });

                ui.add_space(10.0);
                section_micro_header(ui, "Studio", t);

                let cached_cnt = self
                    .sample_entries
                    .iter()
                    .filter(|v| v.get("exact_1to1_cached").and_then(|b| b.as_bool()).unwrap_or(false))
                    .count();

                if glass_sidebar_item(ui, glass, SidebarIcon::Studio, "3D Viewport", self.route == StudioRoute::Viewport, None, t).clicked() {
                    self.route = StudioRoute::Viewport;
                }
                if glass_sidebar_item(ui, glass, SidebarIcon::Breed, "Breed 3×3", self.route == StudioRoute::Breed, None, t).clicked() {
                    self.route = StudioRoute::Breed;
                }
                let smp_lbl = format!("Samples ({})", self.sample_entries.len());
                if glass_sidebar_item(
                    ui,
                    glass,
                    SidebarIcon::Samples,
                    &smp_lbl,
                    self.route == StudioRoute::Samples,
                    Some(if cached_cnt == self.sample_entries.len() && cached_cnt > 0 { t.ok } else { t.warn }),
                    t,
                )
                .clicked()
                {
                    self.route = if self.route == StudioRoute::Samples {
                        StudioRoute::Viewport
                    } else {
                        StudioRoute::Samples
                    };
                }
                let pre_lbl = format!("Presets ({})", PRESET_NAMES.len());
                if glass_sidebar_item(ui, glass, SidebarIcon::Presets, &pre_lbl, self.route == StudioRoute::Presets, None, t).clicked() {
                    self.route = StudioRoute::Presets;
                }

                if self.route == StudioRoute::Samples {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("SAMPLES LIBRARY").font(semibold_font(10.2)).color(t.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let bc = if cached_cnt == self.sample_entries.len() && cached_cnt > 0 { t.ok } else { t.warn };
                            ui.label(
                                egui::RichText::new(format!("{cached_cnt}/{} · 1:1", self.sample_entries.len()))
                                    .font(semibold_font(10.4))
                                    .color(bc),
                            );
                        });
                    });
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sample_filter)
                            .hint_text("Filter samples...")
                            .desired_width((inner.width() - 4.0).max(120.0)),
                    );
                    ui.add_space(4.0);

                    // Single-row compact kind filter (All / Tree / Branch / Leaf)
                    let kw = ((inner.width() - 12.0) / 4.0).floor().max(42.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (lbl, key) in [("All", "All"), ("Tree", "tree"), ("Branch", "branch"), ("Leaf", "leaf")] {
                            let active = self.sample_category.eq_ignore_ascii_case(key);
                            if glass_pill_button(ui, None, lbl, active, t, kw, 22.0).clicked() {
                                self.sample_category = key.to_string();
                            }
                        }
                    });
                    ui.add_space(5.0);

                    let q = self.sample_filter.to_ascii_lowercase();
                    let cache_dir = self.session.sample_cache_dir.clone();
                    let active_sample = self
                        .session
                        .exact_sample_path
                        .as_deref()
                        .map(|p| p.to_string_lossy().into_owned());

                    // Collect filtered sample list (for click + Up/Down arrow-key browsing)
                    let mut filtered_paths: Vec<(String, String, String, String, bool, u64)> = Vec::new();
                    for entry in &self.sample_entries {
                        let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
                        let cat = entry.get("category").and_then(|v| v.as_str()).unwrap_or("");
                        let kind = entry.get("kind").and_then(|v| v.as_str()).unwrap_or("tree");
                        let path = entry.get("path").and_then(|v| v.as_str()).unwrap_or("");
                        let exact = entry.get("exact_1to1_cached").and_then(|v| v.as_bool()).unwrap_or(false);
                        let tex_n = entry.get("textures").and_then(|v| v.as_u64()).unwrap_or(0);
                        if !self.sample_category.eq_ignore_ascii_case("All")
                            && !self.sample_category.eq_ignore_ascii_case(kind)
                            && !self.sample_category.eq_ignore_ascii_case(cat)
                        {
                            continue;
                        }
                        if !q.is_empty()
                            && !name.to_ascii_lowercase().contains(&q)
                            && !cat.to_ascii_lowercase().contains(&q)
                            && !kind.to_ascii_lowercase().contains(&q)
                        {
                            continue;
                        }
                        filtered_paths.push((
                            path.to_string(),
                            name.to_string(),
                            cat.to_string(),
                            kind.to_string(),
                            exact,
                            tex_n,
                        ));
                    }

                    let mut load_target: Option<String> = None;
                    // Support Up/Down arrow keys to flip through samples live while keeping panel open!
                    if !ctx.wants_keyboard_input() && !filtered_paths.is_empty() {
                        let down = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown));
                        let up = ctx.input(|i| i.key_pressed(egui::Key::ArrowUp));
                        if down || up {
                            let cur_idx = active_sample
                                .as_deref()
                                .and_then(|ap| filtered_paths.iter().position(|(p, ..)| p.eq_ignore_ascii_case(ap)));
                            let next_idx = match (cur_idx, down) {
                                (Some(ci), true) => (ci + 1) % filtered_paths.len(),
                                (Some(ci), false) => (ci + filtered_paths.len() - 1) % filtered_paths.len(),
                                (None, true) => 0,
                                (None, false) => filtered_paths.len() - 1,
                            };
                            load_target = Some(filtered_paths[next_idx].0.clone());
                        }
                    }

                    // Reserve exact bottom footer height so scroll list never overlaps bottom status block
                    let footer_reserve = 64.0;
                    let scroll_h = (ui.available_height() - footer_reserve).max(120.0);
                    let row_w = (inner.width() - 10.0).max(150.0);
                    egui::ScrollArea::vertical()
                        .id_salt("qw_sidebar_samples_scroll")
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            for (path, name, cat, kind, exact, tex_n) in &filtered_paths {
                                let is_selected = active_sample
                                    .as_deref()
                                    .map(|ap| ap.eq_ignore_ascii_case(path))
                                    .unwrap_or(false);
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(row_w, 52.0), Sense::click());
                                if ui.is_rect_visible(r) {
                                    let p = ui.painter();
                                    let bg = if is_selected {
                                        Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), if t.is_dark { 58 } else { 42 })
                                    } else if t.solid {
                                        t.raised
                                    } else if t.is_dark {
                                        if resp.hovered() {
                                            Color32::from_rgba_unmultiplied(32, 42, 60, 178)
                                        } else {
                                            Color32::from_rgba_unmultiplied(14, 18, 26, 132)
                                        }
                                    } else if resp.hovered() {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 215)
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 145)
                                    };
                                    let stroke = if is_selected {
                                        Stroke::new(1.25_f32, t.accent)
                                    } else if resp.hovered() {
                                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 150))
                                    } else {
                                        Stroke::new(0.85_f32, soft_border(t))
                                    };
                                    p.rect_filled(r, CornerRadius::same(11), bg);
                                    p.rect_stroke(r, CornerRadius::same(11), stroke, StrokeKind::Inside);

                                    let thumb_r = Rect::from_min_size(Pos2::new(r.left() + 5.0, r.top() + 5.0), Vec2::splat(42.0));
                                    p.rect_filled(thumb_r, CornerRadius::same(8), Color32::from_rgb(16, 20, 28));
                                    if let Some(tid) = self.thumbs.get_or_request_sample(std::path::Path::new(path), &cache_dir, 96) {
                                        p.image(tid, thumb_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    }

                                    let tx = thumb_r.right() + 9.0;
                                    let text_clip = Rect::from_min_max(Pos2::new(tx, r.top() + 2.0), Pos2::new(r.right() - 6.0, r.bottom() - 2.0));
                                    let cp = p.with_clip_rect(text_clip);
                                    cp.text(
                                        Pos2::new(tx, r.top() + 17.5),
                                        Align2::LEFT_CENTER,
                                        name,
                                        semibold_font(12.8),
                                        t.fg,
                                    );
                                    let bc = if *exact { t.ok } else { t.warn };
                                    cp.circle_filled(Pos2::new(tx + 3.5, r.bottom() - 15.0), 2.8, bc);
                                    cp.text(
                                        Pos2::new(tx + 10.5, r.bottom() - 15.0),
                                        Align2::LEFT_CENTER,
                                        format!("{cat} · {kind} · {tex_n} tex"),
                                        FontId::proportional(10.8),
                                        if is_selected { t.fg } else { t.muted },
                                    );
                                }
                                if resp.clicked() {
                                    load_target = Some(path.clone());
                                }
                            }
                            if filtered_paths.is_empty() {
                                ui.add_space(12.0);
                                ui.label(egui::RichText::new("No matching samples").size(12.0).color(t.muted));
                            }
                        });

                    if let Some(target_path) = load_target {
                        self.load_sample_live(&target_path);
                    }
                } else if self.route == StudioRoute::Viewport {
                    ui.add_space(6.0);
                    section_micro_header(ui, "Add generator", t);
                    ui.set_max_width(inner.width());
                    let col_w = ((inner.width() - 6.0) * 0.5).floor();
                    egui::Grid::new("qw_gen_add_grid")
                        .num_columns(2)
                        .min_col_width(col_w)
                        .max_col_width(col_w)
                        .spacing([6.0, 4.0])
                        .show(ui, |ui| {
                            let gens = [
                                ("+Trunk", GeneratorAddKind::Trunk),
                                ("+Branch", GeneratorAddKind::Branch),
                                ("+Roots", GeneratorAddKind::Roots),
                                ("+Leaf", GeneratorAddKind::Leaf),
                                ("+Flower", GeneratorAddKind::Flower),
                                ("+Bush", GeneratorAddKind::Bush),
                                ("+Grass", GeneratorAddKind::Grass),
                                ("+Herb", GeneratorAddKind::Herb),
                                ("+Veggie", GeneratorAddKind::Vegetable),
                                ("+Vine", GeneratorAddKind::Vine),
                                ("+Wisteria", GeneratorAddKind::Wisteria),
                                ("+Liana", GeneratorAddKind::Liana),
                                ("+Mesh", GeneratorAddKind::Mesh),
                            ];
                            for (i, (lbl, kind)) in gens.iter().enumerate() {
                                if glass_pill_button(ui, None, lbl, false, t, col_w, 22.0).clicked() {
                                    let (tab, _, nm) = self.session.add_generator(*kind);
                                    self.active_tab = tab;
                                    self.route = StudioRoute::Viewport;
                                    self.sync_after_edit(false);
                                    self.status_notice = format!("Added {nm}");
                                }
                                if i % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                            if glass_pill_button(ui, None, "Open...", false, t, col_w, 22.0).clicked() {
                                self.open_file_dialog();
                            }
                            ui.end_row();
                        });

                    ui.add_space(5.0);
                    section_micro_header(ui, "Active generator", t);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let tw = ((inner.width() - 10.0) / 3.0).floor();
                        if glass_pill_button(ui, None, "Dup", false, t, tw, 24.0).clicked()
                            && self.session.generator_action(self.active_tab, "duplicate", None, None).is_ok()
                        {
                            self.sync_after_edit(false);
                        }
                        let solo = self.session.project.show_only_generator.is_some();
                        if glass_pill_button(ui, None, "Solo", solo, t, tw, 24.0).clicked()
                            && self.session.generator_action(self.active_tab, "show_only", None, None).is_ok()
                        {
                            self.sync_after_edit(false);
                        }
                        if glass_pill_button(ui, None, "Del", false, t, tw, 24.0).clicked()
                            && self.session.generator_action(self.active_tab, "delete", None, None).is_ok()
                        {
                            self.sync_after_edit(false);
                        }
                    });
                }

                // Bottom pinned Quota Watch status block + Live MCP Sync indicator (clamped strictly to sidebar width!)
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.set_max_width(inner.width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner.width(), 16.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let sync_txt = if let Some(ref srv) = self.live_sync {
                                format!("MCP Sync :{}", srv.port)
                            } else {
                                "Liquid Glass".into()
                            };
                            ui.label(egui::RichText::new(sync_txt).size(11.0).color(t.muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new("v0.8.0").font(FontId::monospace(10.8)).color(t.muted));
                            });
                        },
                    );
                    let is_exact = self.session.exact_sample_path.is_some();
                    ui.label(
                        egui::RichText::new(if is_exact {
                            format!("Exact 1:1 · {cached_cnt}/{} cached", self.sample_entries.len())
                        } else {
                            format!("PBR + SSS · {} us build", self.last_op_us)
                        })
                        .size(11.5)
                        .color(t.muted),
                    );
                    ui.horizontal(|ui| {
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.8, if is_exact || self.live_sync.is_some() { t.ok } else { t.accent });
                        ui.label(
                            egui::RichText::new(if is_exact { "Tree It 1:1 Cache" } else { "Native Rust Engine" })
                                .font(semibold_font(12.3))
                                .color(t.fg),
                        );
                    });
                });
            });
    }

    fn draw_floating_header(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, header_rect: Rect) {
        let t = self.theme;
        egui::Area::new(Id::new("qw_header_area"))
            .fixed_pos(header_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(header_rect.size());
                ui.set_max_size(header_rect.size());

                let drag_rect = Rect::from_min_max(header_rect.min, Pos2::new(header_rect.right() - 108.0, header_rect.bottom()));
                let drag_resp = ui.interact(drag_rect, Id::new("qw_header_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                }

                ui.horizontal_centered(|ui| {
                    let title = match self.route {
                        StudioRoute::Viewport => "Botanica Studio",
                        StudioRoute::Breed => "Breed Mutations",
                        StudioRoute::Samples => "Samples Library",
                        StudioRoute::Presets => "Species & Biomes",
                    };
                    ui.label(egui::RichText::new(title).font(semibold_font(22.0)).color(t.fg));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;

                        // Minimalist floating caption buttons
                        let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        if cresp.hovered() {
                            ui.painter().circle_filled(cr.center(), 14.0, t.err);
                        }
                        let cc = cr.center();
                        let x_col = if cresp.hovered() { Color32::WHITE } else { t.fg };
                        ui.painter().line_segment([Pos2::new(cc.x - 4.8, cc.y - 4.8), Pos2::new(cc.x + 4.8, cc.y + 4.8)], Stroke::new(1.4_f32, x_col));
                        ui.painter().line_segment([Pos2::new(cc.x + 4.8, cc.y - 4.8), Pos2::new(cc.x - 4.8, cc.y + 4.8)], Stroke::new(1.4_f32, x_col));
                        if cresp.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        let (mr, mresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        if mresp.hovered() {
                            ui.painter().circle_filled(mr.center(), 14.0, soft_fill(t, 26, 175));
                        }
                        let sq = Rect::from_center_size(mr.center(), Vec2::splat(9.5));
                        ui.painter().rect_stroke(sq, CornerRadius::same(2), Stroke::new(1.3_f32, t.fg), StrokeKind::Inside);
                        if mresp.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }

                        let (nr, nresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        if nresp.hovered() {
                            ui.painter().circle_filled(nr.center(), 14.0, soft_fill(t, 26, 175));
                        }
                        ui.painter().line_segment(
                            [Pos2::new(nr.center().x - 5.5, nr.center().y + 1.0), Pos2::new(nr.center().x + 5.5, nr.center().y + 1.0)],
                            Stroke::new(1.4_f32, t.fg),
                        );
                        if nresp.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        // Grouped glass capsule: `Export | Appearance`
                        let (grp_r, _) = ui.allocate_exact_size(Vec2::new(186.0, 34.0), Sense::hover());
                        let left_r = Rect::from_min_max(grp_r.min, Pos2::new(grp_r.left() + 82.0, grp_r.bottom()));
                        let right_r = Rect::from_min_max(Pos2::new(grp_r.left() + 82.0, grp_r.top()), grp_r.max);
                        let exp_resp = ui.interact(left_r, Id::new("qw_hdr_export"), Sense::click());
                        let app_resp = ui.interact(right_r, Id::new("qw_hdr_appear"), Sense::click());
                        let hov = if exp_resp.hovered() || app_resp.hovered() { 1.0 } else { 0.0 };
                        let act = if self.active_modal != ActiveModal::None { 1.0 } else { 0.0 };
                        glass.push(grp_r, 17.0, GlassCorner::Capsule, GlassKind::Capsule, u32_to_f32(t.panel_u32), 0.45, hov, 0.0, act);

                        let p = ui.painter();
                        p.line_segment(
                            [Pos2::new(left_r.right(), grp_r.top() + 8.0), Pos2::new(left_r.right(), grp_r.bottom() - 8.0)],
                            Stroke::new(1.0_f32, soft_border(t)),
                        );
                        p.text(
                            left_r.center(),
                            Align2::CENTER_CENTER,
                            "Export",
                            if self.active_modal == ActiveModal::ExportTools { semibold_font(13.0) } else { FontId::proportional(13.0) },
                            if self.active_modal == ActiveModal::ExportTools { t.accent_text } else { t.fg },
                        );
                        p.text(
                            right_r.center(),
                            Align2::CENTER_CENTER,
                            "Appearance",
                            if self.active_modal == ActiveModal::Appearance { semibold_font(13.0) } else { FontId::proportional(13.0) },
                            if self.active_modal == ActiveModal::Appearance { t.accent_text } else { t.fg },
                        );
                        if exp_resp.clicked() {
                            self.active_modal = if self.active_modal == ActiveModal::ExportTools { ActiveModal::None } else { ActiveModal::ExportTools };
                        }
                        if app_resp.clicked() {
                            self.appearance_hex = format_hex(self.theme_settings.custom_slot_u32(self.appearance_slot));
                            self.active_modal = if self.active_modal == ActiveModal::Appearance { ActiveModal::None } else { ActiveModal::Appearance };
                        }

                        // Live VRChat / Game Budget & Telemetry Glass Capsule
                        let budget = analyze_budget(&self.session.mesh, self.session.project.budget_target);
                        let rank_col = match budget.rank.as_str() {
                            "Excellent" | "Good" => t.ok,
                            "Medium" => t.warn,
                            _ => t.err,
                        };
                        let pill_txt = format!(
                            "{}: {}  ·  {} tris  ·  {} DC  ·  {} us",
                            budget.target,
                            budget.rank,
                            budget.triangles,
                            budget.draw_calls,
                            self.last_op_us
                        );
                        let pill_w = (pill_txt.len() as f32 * 6.5 + 38.0).clamp(260.0, 390.0);
                        let (sr, sresp) = ui.allocate_exact_size(Vec2::new(pill_w, 34.0), Sense::click());
                        glass.push(
                            sr,
                            17.0,
                            GlassCorner::Capsule,
                            GlassKind::Capsule,
                            u32_to_f32(t.panel_u32),
                            0.45,
                            if sresp.hovered() { 1.0 } else { 0.0 },
                            0.0,
                            0.0,
                        );
                        let p = ui.painter();
                        p.circle_filled(Pos2::new(sr.left() + 15.0, sr.center().y), 3.8, rank_col);
                        p.text(
                            Pos2::new(sr.left() + 26.0, sr.center().y),
                            Align2::LEFT_CENTER,
                            pill_txt,
                            semibold_font(12.2),
                            t.fg,
                        );
                        if sresp.clicked() {
                            self.session.project.budget_target = match self.session.project.budget_target {
                                BudgetTarget::QuestWorld => BudgetTarget::PcVrchat,
                                BudgetTarget::PcVrchat => BudgetTarget::GameStandard,
                                BudgetTarget::GameStandard => BudgetTarget::HeroCinematic,
                                BudgetTarget::HeroCinematic => BudgetTarget::QuestWorld,
                            };
                            self.status_notice = format!("Budget target -> {}", self.session.project.budget_target.as_str());
                        }
                    });
                });
            });
    }

    fn draw_viewport_stage(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, stage_rect: Rect, screen_rect: Rect) {
        let t = self.theme;
        let modal_open = self.active_modal != ActiveModal::None;

        // Top floating viewport pill controls (Row 1: Camera + Shading | Undo/Redo/Seed)
        let bar_rect = Rect::from_min_size(stage_rect.min, Vec2::new(stage_rect.width(), 36.0));
        egui::Area::new(Id::new("qw_stage_bar"))
            .fixed_pos(bar_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(bar_rect.size());
                ui.set_max_size(bar_rect.size());
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (lbl, preset) in [
                        ("Persp", CameraPreset::Perspective),
                        ("Front", CameraPreset::Front),
                        ("Side", CameraPreset::Side),
                        ("Top", CameraPreset::Top),
                    ] {
                        if glass_pill_button(ui, Some(glass), lbl, self.session.camera == preset, t, 46.0, 28.0).clicked() {
                            self.session.camera = preset;
                            self.camera.frame_bbox(self.session.mesh.bbox, preset);
                        }
                    }

                    ui.add_space(4.0);
                    for (lbl, mode) in [
                        ("PBR", MaterialMode::Textured),
                        ("Wire", MaterialMode::Wireframe),
                        ("Norm", MaterialMode::Normals),
                        ("AO", MaterialMode::AmbientOcclusion),
                        ("Wind", MaterialMode::Wind),
                        ("UV", MaterialMode::UvChecker),
                    ] {
                        if glass_pill_button(ui, None, lbl, self.session.project.general.material_mode == mode, t, 36.0, 28.0).clicked() {
                            self.session.project.general.material_mode = mode;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if glass_pill_button(ui, None, "Seed", false, t, 42.0, 28.0).clicked() {
                            let s = self.session.randomize_seed();
                            self.sync_after_edit(false);
                            self.status_notice = format!("Randomized seed -> {s}");
                        }
                        if glass_pill_button(ui, None, "Redo", false, t, 40.0, 28.0).clicked() && self.session.redo() {
                            self.sync_after_edit(false);
                        }
                        if glass_pill_button(ui, None, "Undo", false, t, 40.0, 28.0).clicked() && self.session.undo() {
                            self.sync_after_edit(false);
                        }
                    });
                });
            });

        // Secondary floating compact toolbar: Direct 3D Sculpting + Viewport Visual Aids (Shadows, Human Scale, 3x3 Grove, Split A/B, Sway)
        let sub_rect = Rect::from_min_size(Pos2::new(stage_rect.left(), stage_rect.top() + 40.0), Vec2::new(stage_rect.width(), 30.0));
        egui::Area::new(Id::new("qw_stage_subbar"))
            .fixed_pos(sub_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(sub_rect.size());
                ui.set_max_size(sub_rect.size());
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for tool in [SculptTool::Orbit, SculptTool::Pick, SculptTool::Draw, SculptTool::Prune, SculptTool::Bend] {
                        if glass_pill_button(ui, None, tool.label(), self.sculpt_tool == tool, t, 42.0, 24.0).clicked() {
                            self.sculpt_tool = tool;
                            self.active_draw_stroke.clear();
                            self.bending_branch_id = None;
                        }
                    }
                    let has_sculpt = !self.session.project.sculpt.pruned_branch_ids.is_empty()
                        || !self.session.project.sculpt.bend_overrides.is_empty()
                        || !self.session.project.sculpt.drawn_splines.is_empty();
                    if has_sculpt && glass_pill_button(ui, None, "Clear", false, t, 42.0, 24.0).clicked() {
                        self.session.project.sculpt = ManualSculptOverrides::default();
                        self.session.mark_dirty();
                        self.sync_after_edit(false);
                        self.status_notice = "Cleared manual 3D sculpt overrides".into();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if glass_pill_button(ui, None, "Split", self.split_enabled, t, 40.0, 24.0).clicked() {
                            self.split_enabled = !self.split_enabled;
                        }
                        if glass_pill_button(ui, None, "Grove", self.show_grove, t, 44.0, 24.0).clicked() {
                            self.show_grove = !self.show_grove;
                        }
                        if glass_pill_button(ui, None, "1.75m", self.show_human_scale, t, 46.0, 24.0).clicked() {
                            self.show_human_scale = !self.show_human_scale;
                        }
                        if glass_pill_button(ui, None, "Shadow", self.show_shadows, t, 52.0, 24.0).clicked() {
                            self.show_shadows = !self.show_shadows;
                        }
                        if glass_pill_button(ui, None, "Sway", self.wind_enabled, t, 40.0, 24.0).clicked() {
                            self.wind_enabled = !self.wind_enabled;
                        }
                        if glass_pill_button(ui, None, "Grid", self.show_grid, t, 38.0, 24.0).clicked() {
                            self.show_grid = !self.show_grid;
                        }
                    });
                });
            });

        // Interactive 3D Orbit / Pan / Zoom + Direct Sculpting (Pick / Draw / Prune / Bend)
        let interact_rect = Rect::from_min_max(Pos2::new(stage_rect.left(), stage_rect.top() + 74.0), Pos2::new(stage_rect.right(), stage_rect.bottom() - 42.0));
        let stage_gl_rect = [stage_rect.left(), stage_rect.top() + 72.0, stage_rect.width(), (stage_rect.height() - 112.0).max(100.0)];

        if !modal_open {
            egui::Area::new(Id::new("qw_orbit_hit"))
                .fixed_pos(interact_rect.min)
                .order(Order::Middle)
                .show(ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(interact_rect.size(), Sense::click_and_drag());

                    // Right/middle drag always pans; scroll always zooms
                    if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
                        let d = resp.drag_delta();
                        self.camera.pan(d.x, d.y);
                    }
                    if resp.hovered() {
                        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                        if scroll.abs() > 0.01 {
                            let factor = (1.0 - scroll * 0.0016).clamp(0.75, 1.35);
                            self.camera.distance = (self.camera.distance * factor).clamp(0.35, 250.0);
                        }
                    }

                    // Primary button routes to Orbit OR active Direct 3D Sculpt tool
                    match self.sculpt_tool {
                        SculptTool::Orbit => {
                            if resp.dragged_by(egui::PointerButton::Primary) {
                                let d = resp.drag_delta();
                                self.camera.yaw -= d.x * 0.0085;
                                self.camera.pitch = (self.camera.pitch + d.y * 0.0075).clamp(-1.48, 1.52);
                            }
                        }
                        SculptTool::Pick => {
                            if resp.clicked_by(egui::PointerButton::Primary) {
                                if let Some(pos) = resp.interact_pointer_pos() {
                                    let (ro, rd) = self.camera.screen_ray([pos.x, pos.y], screen_rect.width(), screen_rect.height(), stage_gl_rect);
                                    if let Some(hit) = pick_mesh_ray(&self.session.mesh, ro, rd) {
                                        match hit.kind {
                                            PartKind::Trunk => {
                                                self.active_tab = TabKind::Trunk;
                                                self.session.project.selected_trunk = hit.generator_index.min(self.session.project.trunks.len().saturating_sub(1));
                                            }
                                            PartKind::Branch | PartKind::Branchlet => {
                                                self.active_tab = TabKind::Branch;
                                                self.session.project.selected_branch = hit.generator_index.min(self.session.project.branches.len().saturating_sub(1));
                                            }
                                            PartKind::Leaf => {
                                                self.active_tab = TabKind::Leaf;
                                                self.session.project.selected_leaf = hit.generator_index.min(self.session.project.leaves.len().saturating_sub(1));
                                            }
                                            _ => self.active_tab = TabKind::Mesh,
                                        }
                                        self.status_notice = format!("Picked {:?} #{}", hit.kind, hit.generator_index + 1);
                                    }
                                }
                            }
                        }
                        SculptTool::Prune => {
                            if resp.clicked_by(egui::PointerButton::Primary) {
                                if let Some(pos) = resp.interact_pointer_pos() {
                                    let (ro, rd) = self.camera.screen_ray([pos.x, pos.y], screen_rect.width(), screen_rect.height(), stage_gl_rect);
                                    if let Some(hit) = pick_mesh_ray(&self.session.mesh, ro, rd) {
                                        if let Some(bid) = hit.branch_id {
                                            if !self.session.project.sculpt.pruned_branch_ids.contains(&bid) {
                                                self.session.project.sculpt.pruned_branch_ids.push(bid);
                                                self.session.mark_dirty();
                                                self.sync_after_edit(false);
                                                self.status_notice = format!("Pruned branch #{bid}");
                                            }
                                        } else {
                                            self.status_notice = "Click directly on a branch to prune it".into();
                                        }
                                    }
                                }
                            }
                        }
                        SculptTool::Bend => {
                            if resp.drag_started_by(egui::PointerButton::Primary) {
                                if let Some(pos) = resp.interact_pointer_pos() {
                                    let (ro, rd) = self.camera.screen_ray([pos.x, pos.y], screen_rect.width(), screen_rect.height(), stage_gl_rect);
                                    self.bending_branch_id = pick_mesh_ray(&self.session.mesh, ro, rd).and_then(|h| h.branch_id);
                                }
                            }
                            if resp.dragged_by(egui::PointerButton::Primary) {
                                if let Some(bid) = self.bending_branch_id {
                                    let d = resp.drag_delta();
                                    let scale = self.camera.distance * 0.0022;
                                    let fwd = (self.camera.target - self.camera.eye()).normalize_or(glam::Vec3::NEG_Z);
                                    let right = fwd.cross(glam::Vec3::Y).normalize_or(glam::Vec3::X);
                                    let up = right.cross(fwd).normalize_or(glam::Vec3::Y);
                                    let world_delta = (right * d.x - up * d.y) * scale;
                                    if let Some(ov) = self.session.project.sculpt.bend_overrides.iter_mut().find(|b| b.branch_id == bid) {
                                        ov.delta_xyz[0] += world_delta.x;
                                        ov.delta_xyz[1] += world_delta.y;
                                        ov.delta_xyz[2] += world_delta.z;
                                    } else {
                                        self.session.project.sculpt.bend_overrides.push(BranchBendOverride {
                                            branch_id: bid,
                                            delta_xyz: world_delta.to_array(),
                                        });
                                    }
                                    self.session.mark_dirty();
                                    self.sync_after_edit(false);
                                    self.status_notice = format!("Bending branch #{bid}");
                                }
                            }
                            if resp.drag_stopped() {
                                self.bending_branch_id = None;
                            }
                        }
                        SculptTool::Draw => {
                            if resp.dragged_by(egui::PointerButton::Primary) {
                                if let Some(pos) = resp.interact_pointer_pos() {
                                    let (ro, rd) = self.camera.screen_ray([pos.x, pos.y], screen_rect.width(), screen_rect.height(), stage_gl_rect);
                                    // Intersect ray with camera-facing plane passing through camera target
                                    let plane_n = (self.camera.target - self.camera.eye()).normalize_or(glam::Vec3::NEG_Z);
                                    let denom = rd.dot(plane_n);
                                    if denom.abs() > 1e-4 {
                                        let t_hit = (self.camera.target - ro).dot(plane_n) / denom;
                                        if t_hit > 0.05 {
                                            let wp = (ro + rd * t_hit).to_array();
                                            let push = self.active_draw_stroke.last().map(|last| {
                                                let dx = wp[0] - last[0];
                                                let dy = wp[1] - last[1];
                                                let dz = wp[2] - last[2];
                                                dx * dx + dy * dy + dz * dz > 0.008
                                            }).unwrap_or(true);
                                            if push && self.active_draw_stroke.len() < 48 {
                                                self.active_draw_stroke.push(wp);
                                            }
                                        }
                                    }
                                }
                            }
                            if resp.drag_stopped() && self.active_draw_stroke.len() >= 3 {
                                let base_r = (self.session.mesh.stats.height_m * 0.015).clamp(0.012, 0.08);
                                let pts = std::mem::take(&mut self.active_draw_stroke);
                                self.session.project.sculpt.drawn_splines.push(DrawnBranchSpline {
                                    points: pts,
                                    base_radius: base_r,
                                    tip_radius: base_r * 0.16,
                                });
                                self.session.mark_dirty();
                                self.sync_after_edit(false);
                                self.status_notice = "Added sculpted 3D branch spline".into();
                            }
                        }
                    }

                    // A/B Split-Screen draggable divider curtain!
                    if self.split_enabled {
                        let split_x = stage_rect.left() + stage_rect.width() * self.split_x_frac;
                        let p = ui.painter();
                        p.line_segment(
                            [Pos2::new(split_x, interact_rect.top()), Pos2::new(split_x, interact_rect.bottom())],
                            Stroke::new(2.0_f32, t.accent),
                        );
                        let handle_r = Rect::from_center_size(Pos2::new(split_x, interact_rect.center().y), Vec2::new(22.0, 44.0));
                        let hresp = ui.interact(handle_r, Id::new("qw_split_handle"), Sense::drag());
                        if hresp.dragged() {
                            if let Some(pos) = hresp.interact_pointer_pos() {
                                self.split_x_frac = ((pos.x - stage_rect.left()) / stage_rect.width().max(1.0)).clamp(0.10, 0.90);
                            }
                        }
                        p.rect_filled(handle_r, CornerRadius::same(11), t.accent);
                        p.text(handle_r.center(), Align2::CENTER_CENTER, "↔", semibold_font(12.0), t.on_accent);

                        // Right-side split mode cycle pill
                        let mode_r = Rect::from_min_size(Pos2::new(split_x + 10.0, interact_rect.top() + 6.0), Vec2::new(112.0, 24.0));
                        let mresp = ui.interact(mode_r, Id::new("qw_split_mode_pill"), Sense::click());
                        p.rect_filled(mode_r, CornerRadius::same(12), Color32::from_rgba_unmultiplied(12, 16, 24, 195));
                        p.rect_stroke(mode_r, CornerRadius::same(12), Stroke::new(1.0_f32, t.accent), StrokeKind::Inside);
                        p.text(
                            mode_r.center(),
                            Align2::CENTER_CENTER,
                            format!("B: {}", self.split_right_mode.as_str()),
                            semibold_font(11.0),
                            Color32::WHITE,
                        );
                        if mresp.clicked() {
                            self.split_right_mode = match self.split_right_mode {
                                MaterialMode::Wireframe => MaterialMode::Normals,
                                MaterialMode::Normals => MaterialMode::AmbientOcclusion,
                                MaterialMode::AmbientOcclusion => MaterialMode::Wind,
                                MaterialMode::Wind => MaterialMode::UvChecker,
                                _ => MaterialMode::Wireframe,
                            };
                        }
                    }
                });
        }

        // Bottom floating telemetry glass capsule
        let foot_rect = Rect::from_min_max(Pos2::new(stage_rect.left(), stage_rect.bottom() - 36.0), stage_rect.max);
        glass.push(foot_rect, 18.0, GlassCorner::Capsule, GlassKind::Capsule, u32_to_f32(t.panel_u32), 0.44, 0.0, 0.0, 0.0);
        egui::Area::new(Id::new("qw_stage_footer"))
            .fixed_pos(foot_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(foot_rect.size());
                ui.set_max_size(foot_rect.size());
                let st = &self.session.mesh.stats;
                ui.horizontal_centered(|ui| {
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new(&self.session.project.name).font(semibold_font(12.8)).color(t.fg));
                    ui.label(
                        egui::RichText::new(format!(
                            "H {:.2}m · W {:.2}m · D {:.2}m",
                            st.height_m, st.width_m, st.depth_m
                        ))
                        .font(FontId::monospace(11.6))
                        .color(t.accent_text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(14.0);
                        ui.label(egui::RichText::new(&self.status_notice).size(11.6).color(t.muted));
                    });
                });
            });
    }

    fn draw_hierarchy_minimap(&mut self, ui: &mut egui::Ui) {
        let t = self.theme;
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(12), soft_fill(t, 12, 115));
        p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0_f32, soft_border(t)), StrokeKind::Inside);

        let nodes = [
            (TabKind::Trunk, format!("Tr ({})", self.session.project.trunks.len())),
            (TabKind::Branch, format!("Br ({})", self.session.project.branches.len())),
            (TabKind::Leaf, format!("Lf ({})", self.session.project.leaves.len())),
            (TabKind::Vine, format!("Vn ({})", self.session.project.vines.len())),
            (TabKind::Mesh, format!("Ms ({})", self.session.project.meshes.len())),
        ];
        let step = (w - 14.0) / 5.0;
        let cy = rect.center().y;
        for i in 0..4 {
            let x0 = rect.left() + 7.0 + step * (i as f32 + 0.88);
            let x1 = rect.left() + 7.0 + step * ((i + 1) as f32 + 0.12);
            p.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], Stroke::new(1.3_f32, soft_border(t)));
        }
        for (i, (tab, lbl)) in nodes.into_iter().enumerate() {
            let cx = rect.left() + 7.0 + step * (i as f32 + 0.5);
            let nr = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(step - 6.0, 24.0));
            let resp = ui.interact(nr, Id::new(("qw_hnode", i)), Sense::click());
            let active = self.active_tab == tab;
            let fill = if active {
                Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), if t.is_dark { 58 } else { 36 })
            } else if resp.hovered() {
                soft_fill(t, 28, 185)
            } else {
                soft_fill(t, 14, 150)
            };
            p.rect_filled(nr, CornerRadius::same(9), fill);
            p.rect_stroke(nr, CornerRadius::same(9), Stroke::new(1.0_f32, if active { t.accent } else { soft_border(t) }), StrokeKind::Inside);
            p.text(nr.center(), Align2::CENTER_CENTER, lbl, if active { semibold_font(10.8) } else { FontId::proportional(10.6) }, t.fg);
            if resp.clicked() {
                self.active_tab = tab;
            }
        }
    }

    fn draw_inspector_card(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, card_rect: Rect) {
        let t = self.theme;
        glass.push(
            card_rect,
            18.0,
            GlassCorner::Squircle,
            GlassKind::Card,
            u32_to_f32(t.panel_u32),
            0.54,
            0.0,
            0.0,
            0.0,
        );

        let inner = card_rect.shrink2(Vec2::new(14.0, 14.0));
        egui::Area::new(Id::new("qw_inspector_area"))
            .fixed_pos(inner.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());

                // Visual SpeedTree-style Hierarchy Mini-Map
                self.draw_hierarchy_minimap(ui);
                ui.add_space(6.0);

                // 6-tab rounded segmented strip (exact-width pills guaranteed flush inside inspector card)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let tw = (inner.width() - 15.0) / 6.0;
                    for (lbl, tab) in [
                        ("Tree", TabKind::Tree),
                        ("Trunk", TabKind::Trunk),
                        ("Branch", TabKind::Branch),
                        ("Leaf", TabKind::Leaf),
                        ("Vine", TabKind::Vine),
                        ("Mesh", TabKind::Mesh),
                    ] {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(tw, 26.0), Sense::click());
                        let active = self.active_tab == tab;
                        let p = ui.painter();
                        let bg = if active {
                            if t.solid {
                                t.accent_soft
                            } else if t.is_dark {
                                Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 46)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 220)
                            }
                        } else if resp.hovered() {
                            soft_fill(t, 28, 175)
                        } else {
                            soft_fill(t, 14, 118)
                        };
                        let border = if active { t.accent } else if resp.hovered() { t.edge } else { soft_border(t) };
                        p.rect_filled(r, CornerRadius::same(13), bg);
                        p.rect_stroke(r, CornerRadius::same(13), Stroke::new(1.0_f32, border), StrokeKind::Inside);
                        p.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            lbl,
                            if active { semibold_font(11.6) } else { FontId::proportional(11.4) },
                            if active { t.accent_text } else { t.fg },
                        );
                        if resp.clicked() {
                            self.active_tab = tab;
                        }
                    }
                });
                ui.add_space(6.0);

                if let Some(ref sample_path) = self.session.exact_sample_path.clone() {
                    let (br, _) = ui.allocate_exact_size(Vec2::new(inner.width(), 44.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(br, CornerRadius::same(12), Color32::from_rgba_unmultiplied(t.ok.r(), t.ok.g(), t.ok.b(), 26));
                    p.rect_stroke(br, CornerRadius::same(12), Stroke::new(1.0_f32, t.ok), StrokeKind::Inside);
                    let fname = sample_path.file_name().and_then(|s| s.to_str()).unwrap_or("sample.tre");
                    p.text(Pos2::new(br.left() + 12.0, br.top() + 14.0), Align2::LEFT_CENTER, "1:1 EXACT TREE IT SAMPLE", semibold_font(11.0), t.ok);
                    p.text(
                        Pos2::new(br.left() + 12.0, br.top() + 30.0),
                        Align2::LEFT_CENTER,
                        format!("{fname} · {} us load (drag sliders to edit)", self.last_op_us),
                        FontId::proportional(11.2),
                        t.fg,
                    );
                    ui.add_space(6.0);
                }

                let mut changed = false;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((inner.width() - 12.0).max(200.0));
                    ui.spacing_mut().item_spacing.y = 5.0;
                    match self.active_tab {
                        TabKind::Tree => changed |= self.draw_tab_tree(ui),
                        TabKind::Trunk => changed |= self.draw_tab_trunk(ui),
                        TabKind::Branch => changed |= self.draw_tab_branch(ui),
                        TabKind::Leaf => changed |= self.draw_tab_leaf(ui),
                        TabKind::Vine => changed |= self.draw_tab_vine(ui),
                        TabKind::Mesh => changed |= self.draw_tab_mesh(ui),
                    }
                });

                if changed {
                    self.session.mark_dirty();
                    self.sync_after_edit(false);
                }
            });
    }

    fn draw_proc_swatch_picker(
        thumbs: &mut ThumbnailBank,
        ui: &mut egui::Ui,
        uris: &[&str],
        current: &mut TextureSet,
        t: ResolvedTheme,
    ) -> bool {
        let mut ch = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for &uri in uris {
                let short = uri.rsplit('/').next().unwrap_or(uri).replace('_', " ");
                let selected = current.diffuse.as_deref() == Some(uri);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(42.0, 42.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(10), soft_fill(t, 18, 140));
                if let Some(tid) = thumbs.get_or_request_swatch(uri, 48) {
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    p.image(tid, r.shrink(2.0), uv, Color32::WHITE);
                }
                let border = if selected { t.accent } else if resp.hovered() { t.fg } else { soft_border(t) };
                p.rect_stroke(r, CornerRadius::same(10), Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, border), StrokeKind::Inside);
                if resp.on_hover_text(format!("Built-in PBR: {short}")).clicked() {
                    *current = presets::proc_tex_set(uri);
                    ch = true;
                }
            }
        });
        ch
    }

    fn draw_tab_tree(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;

        section_micro_header(ui, "Botany, age & seasons", t);
        let me = &mut self.session.project.macro_env;
        ch |= glass_slider(ui, "Biological Age (0.5=Mature)", &mut me.age, 0.0, 1.0, 2, "", t);
        ch |= glass_slider(ui, "Season (Spr/Sum/Aut/Win)", &mut me.season, 0.0, 1.0, 2, "", t);
        ch |= glass_slider(ui, "Snow Accumulation", &mut me.snow_amount, 0.0, 1.0, 2, "", t);
        ch |= glass_slider(ui, "Leaf Normal Transfer", &mut me.leaf_normal_transfer, 0.0, 1.0, 2, "", t);
        ch |= glass_slider(ui, "Branch Collar Weld", &mut me.collar_weld, 0.0, 1.0, 2, "", t);

        section_micro_header(ui, "Space colonization & obstacles", t);
        let sc = &mut self.session.project.space_colonization;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Enable Space Colonization").size(12.8).color(t.fg));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ch |= glass_toggle(ui, &mut sc.enabled, t);
            });
        });
        if sc.enabled {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (lbl, env) in [
                    ("Sphere", CrownEnvelope::Sphere),
                    ("Cone", CrownEnvelope::Cone),
                    ("Dome", CrownEnvelope::Dome),
                    ("Bonsai", CrownEnvelope::BonsaiCloud),
                    ("Arch", CrownEnvelope::Arch),
                ] {
                    if glass_pill_button(ui, None, lbl, sc.envelope == env, t, 52.0, 24.0).clicked() {
                        sc.envelope = env;
                        ch = true;
                    }
                }
            });
            ch |= glass_slider(ui, "Crown Radius", &mut sc.envelope_radius, 0.4, 6.0, 2, "m", t);
            ch |= glass_slider(ui, "Crown Height", &mut sc.envelope_height, 0.4, 8.0, 2, "m", t);
        }
        ui.horizontal(|ui| {
            let hw = (ui.available_width() - 6.0) * 0.5;
            if glass_pill_button(ui, None, "+ Obstacle Wall", false, t, hw, 26.0).clicked() {
                let n = sc.obstacles.len() + 1;
                sc.obstacles.push(ObstacleBox {
                    name: format!("Wall {n}"),
                    center: [0.95, 1.6, 0.0],
                    half_extents: [0.25, 1.5, 1.1],
                    repel_strength: 1.5,
                });
                ch = true;
            }
            if glass_pill_button(ui, None, &format!("Clear ({})", sc.obstacles.len()), false, t, hw, 26.0).clicked() && !sc.obstacles.is_empty() {
                sc.obstacles.clear();
                ch = true;
            }
        });

        let g = &mut self.session.project.general;
        section_micro_header(ui, "General", t);
        let mut seed_f = g.seed as f32;
        if glass_slider(ui, "Random Seed", &mut seed_f, 1.0, 9999.0, 0, "", t) { g.seed = seed_f.round() as u32; ch = true; }
        ch |= glass_slider(ui, "Global Scale (100=1m)", &mut g.global_tree_scale, 20.0, 1500.0, 0, "%", t);
        ch |= glass_slider(ui, "Tree Poly Reduction", &mut g.tree_poly_reduction, 10.0, 100.0, 0, "%", t);
        ch |= glass_slider(ui, "Leaf Poly Reduction", &mut g.leaf_poly_reduction, 10.0, 100.0, 0, "%", t);

        section_micro_header(ui, "Visibility layers", t);
        ui.horizontal_wrapped(|ui| {
            for (lbl, flag) in [
                ("Trunk", &mut g.show_trunk),
                ("Branches", &mut g.show_branches),
                ("Branchlets", &mut g.show_branchlets),
                ("Leaves", &mut g.show_leaves),
                ("Vines", &mut g.show_vines),
                ("Meshes", &mut g.show_meshes),
            ] {
                if glass_pill_button(ui, None, lbl, *flag, t, 72.0, 25.0).clicked() {
                    *flag = !*flag;
                    ch = true;
                }
            }
        });

        section_micro_header(ui, "Transform & joints", t);
        ch |= glass_slider(ui, "Scale X", &mut g.scale_xyz[0], 10.0, 300.0, 0, "%", t);
        ch |= glass_slider(ui, "Scale Y", &mut g.scale_xyz[1], 10.0, 300.0, 0, "%", t);
        ch |= glass_slider(ui, "Scale Z", &mut g.scale_xyz[2], 10.0, 300.0, 0, "%", t);
        ch |= glass_slider(ui, "Rotation Y", &mut g.rotation_deg[1], -180.0, 180.0, 0, "°", t);
        ch
    }

    fn draw_tab_trunk(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;

        ui.horizontal_wrapped(|ui| {
            for i in 0..self.session.project.trunks.len() {
                let nm = self.session.project.trunks[i].name.clone();
                if glass_pill_button(ui, None, &nm, self.session.project.selected_trunk == i, t, 86.0, 25.0).clicked() {
                    self.session.project.selected_trunk = i;
                }
            }
        });
        let idx = self.session.project.selected_trunk.min(self.session.project.trunks.len().saturating_sub(1));
        let Some(tr) = self.session.project.trunks.get_mut(idx) else { return false };

        section_micro_header(ui, "Creation & geometry", t);
        let mut cnt = tr.count as f32;
        if glass_slider(ui, "Count", &mut cnt, 1.0, 12.0, 0, "", t) { tr.count = cnt as u32; ch = true; }
        let mut sides = tr.sides as f32;
        if glass_slider(ui, "Sides", &mut sides, 3.0, 32.0, 0, "", t) { tr.sides = sides as u32; ch = true; }
        let mut segs = tr.segments as f32;
        if glass_slider(ui, "Segments", &mut segs, 2.0, 48.0, 0, "", t) { tr.segments = segs as u32; ch = true; }
        ch |= glass_slider(ui, "Length", &mut tr.length, 10.0, 300.0, 1, "", t);
        ch |= glass_slider(ui, "Radius", &mut tr.radius, 1.0, 120.0, 1, "", t);
        ch |= glass_slider(ui, "Radius Noise", &mut tr.radius_noise, 0.0, 50.0, 1, "", t);

        section_micro_header(ui, "Curvature profiles", t);
        ch |= glass_curve_editor(ui, "tr_rad_c", "Radius Curvature", &mut tr.radius_curve, t);
        ch |= glass_curve_editor(ui, "tr_flr_c", "Root Flare Profile", &mut tr.flare_curve, t);

        section_micro_header(ui, "Forces, flare & splits", t);
        ch |= glass_slider(ui, "Crinkliness", &mut tr.crinkliness, 0.0, 80.0, 1, "", t);
        ch |= glass_slider(ui, "Bend Max", &mut tr.bend_max, -60.0, 60.0, 1, "°", t);
        ch |= glass_slider(ui, "Gravity", &mut tr.gravity, -50.0, 60.0, 1, "", t);
        ch |= glass_slider(ui, "Seek Sun", &mut tr.seek_sun, 0.0, 60.0, 1, "", t);
        ch |= glass_slider(ui, "Base Flare", &mut tr.base_flare, 0.0, 80.0, 1, "%", t);
        ch |= glass_slider(ui, "Flare Radius", &mut tr.flare_radius, 0.0, 150.0, 1, "%", t);
        let mut sc = tr.split_count as f32;
        if glass_slider(ui, "Split Count", &mut sc, 0.0, 6.0, 0, "", t) { tr.split_count = sc as u32; ch = true; }
        ch |= glass_slider(ui, "Split Angle", &mut tr.split_angle, 5.0, 80.0, 1, "°", t);

        section_micro_header(ui, "Built-in PBR bark swatches", t);
        ch |= Self::draw_proc_swatch_picker(&mut self.thumbs, ui, PROC_BARK_URIS, &mut tr.texture, t);

        let cur_tex = tr.texture.diffuse.as_deref().and_then(|p| p.rsplit(['/', '\\']).next()).unwrap_or("None");
        egui::ComboBox::from_id_salt("qw_bark_tex").selected_text(cur_tex).width(ui.available_width()).show_ui(ui, |ui| {
            if ui.selectable_label(tr.texture.diffuse.is_none(), "None (vertex color)").clicked() {
                tr.texture.clear_all();
                ch = true;
            }
            for tex_p in &self.bark_textures {
                let fname = tex_p.rsplit(['/', '\\']).next().unwrap_or(tex_p);
                if ui.selectable_label(tr.texture.diffuse.as_deref() == Some(tex_p.as_str()), fname).clicked() {
                    if tex_p.starts_with("proc://") {
                        tr.texture = presets::proc_tex_set(tex_p);
                    } else {
                        tr.texture.diffuse = Some(tex_p.clone());
                    }
                    ch = true;
                }
            }
        });
        ch
    }

    fn draw_tab_branch(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;

        ui.horizontal_wrapped(|ui| {
            for i in 0..self.session.project.branches.len() {
                let nm = self.session.project.branches[i].name.clone();
                if glass_pill_button(ui, None, &nm, self.session.project.selected_branch == i, t, 84.0, 25.0).clicked() {
                    self.session.project.selected_branch = i;
                }
            }
        });
        if self.session.project.branches.is_empty() {
            ui.label(egui::RichText::new("No branch generators. Click +Branch in the sidebar.").color(t.muted));
            return false;
        }
        let idx = self.session.project.selected_branch.min(self.session.project.branches.len() - 1);
        let br = &mut self.session.project.branches[idx];

        section_micro_header(ui, "Creation & branchlets", t);
        let mut cnt = br.count as f32;
        if glass_slider(ui, "Branch Count", &mut cnt, 0.0, 80.0, 0, "", t) { br.count = cnt as u32; ch = true; }
        let mut sides = br.sides as f32;
        if glass_slider(ui, "Sides", &mut sides, 3.0, 20.0, 0, "", t) { br.sides = sides as u32; ch = true; }
        let mut segs = br.segments as f32;
        if glass_slider(ui, "Segments", &mut segs, 2.0, 28.0, 0, "", t) { br.segments = segs as u32; ch = true; }
        let mut bl = br.branchlet_count as f32;
        if glass_slider(ui, "Branchlets", &mut bl, 0.0, 16.0, 0, "", t) { br.branchlet_count = bl as u32; ch = true; }

        section_micro_header(ui, "Shape & curvature", t);
        ch |= glass_slider(ui, "Length", &mut br.length, 5.0, 200.0, 1, "", t);
        ch |= glass_slider(ui, "Radius", &mut br.radius, 5.0, 120.0, 1, "%", t);
        ch |= glass_curve_editor(ui, "br_len_c", "Length Distribution", &mut br.length_curve, t);
        ch |= glass_curve_editor(ui, "br_rad_c", "Radius Taper", &mut br.radius_curve, t);

        section_micro_header(ui, "Position, angles & forces", t);
        ch |= glass_slider(ui, "Position Min", &mut br.position_min, 0.0, 100.0, 0, "%", t);
        ch |= glass_slider(ui, "Position Max", &mut br.position_max, 0.0, 100.0, 0, "%", t);
        ch |= glass_slider(ui, "Pitch Angle", &mut br.pitch, 0.0, 150.0, 1, "°", t);
        ch |= glass_slider(ui, "Yaw Step", &mut br.yaw_increment, 0.0, 360.0, 1, "°", t);
        ch |= glass_slider(ui, "Gravity", &mut br.gravity, -50.0, 80.0, 1, "", t);
        ch |= glass_slider(ui, "Seek Sun", &mut br.seek_sun, 0.0, 60.0, 1, "", t);
        ch
    }

    fn draw_tab_leaf(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;

        ui.horizontal_wrapped(|ui| {
            for i in 0..self.session.project.leaves.len() {
                let nm = self.session.project.leaves[i].name.clone();
                if glass_pill_button(ui, None, &nm, self.session.project.selected_leaf == i, t, 84.0, 25.0).clicked() {
                    self.session.project.selected_leaf = i;
                }
            }
        });
        if self.session.project.leaves.is_empty() {
            ui.label(egui::RichText::new("No leaf generators. Click +Leaf in the sidebar.").color(t.muted));
            return false;
        }
        let idx = self.session.project.selected_leaf.min(self.session.project.leaves.len() - 1);
        let lf = &mut self.session.project.leaves[idx];

        section_micro_header(ui, "Foliage geometry", t);
        let mut cnt = lf.count as f32;
        if glass_slider(ui, "Leaf Count", &mut cnt, 0.0, 400.0, 0, "", t) { lf.count = cnt as u32; ch = true; }
        ch |= glass_slider(ui, "Length", &mut lf.length, 5.0, 150.0, 1, "", t);
        ch |= glass_slider(ui, "Width", &mut lf.width, 5.0, 150.0, 1, "", t);
        ch |= glass_slider(ui, "Bend", &mut lf.bend, -80.0, 80.0, 1, "°", t);
        ch |= glass_slider(ui, "Fold", &mut lf.fold, -60.0, 60.0, 1, "°", t);
        ch |= glass_slider(ui, "Gravity", &mut lf.gravity, -40.0, 60.0, 1, "", t);
        ch |= glass_slider(ui, "Prune Overlap", &mut lf.prune_overlap, 0.0, 100.0, 0, "%", t);
        ch |= glass_curve_editor(ui, "lf_len_c", "Leaf Size Curve", &mut lf.length_curve, t);

        section_micro_header(ui, "3D flower corolla geometry", t);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (lbl, st) in [
                ("Card", FlowerStyle::Card),
                ("Rose", FlowerStyle::Rose),
                ("Lily", FlowerStyle::Lily),
                ("Daisy", FlowerStyle::Daisy),
                ("Lotus", FlowerStyle::Lotus),
                ("Sunflw", FlowerStyle::Sunflower),
                ("Hydran", FlowerStyle::Hydrangea),
                ("Tulip", FlowerStyle::Tulip),
                ("Wister", FlowerStyle::Wisteria),
                ("Bell", FlowerStyle::Bell),
                ("Poppy", FlowerStyle::Poppy),
                ("Orchid", FlowerStyle::Orchid),
                ("LavSpk", FlowerStyle::LavenderSpike),
                ("Peony", FlowerStyle::Peony),
                ("Dahlia", FlowerStyle::Dahlia),
                ("Daffod", FlowerStyle::Daffodil),
                ("Iris", FlowerStyle::Iris),
                ("Hibisc", FlowerStyle::Hibiscus),
                ("Calla", FlowerStyle::CallaLily),
                ("Protea", FlowerStyle::Protea),
                ("BldHrt", FlowerStyle::BleedingHeart),
                ("Magnol", FlowerStyle::Magnolia),
                ("Camell", FlowerStyle::Camellia),
                ("BirdPr", FlowerStyle::BirdOfParadise),
            ] {
                if glass_pill_button(ui, None, lbl, lf.flower_style == st, t, 58.0, 23.0).clicked() {
                    lf.flower_style = st;
                    if st != FlowerStyle::Card {
                        lf.color_set_name.clear();
                    }
                    ch = true;
                }
            }
        });
        if lf.flower_style != FlowerStyle::Card {
            let mut pet = lf.flower_petals as f32;
            if glass_slider(ui, "Flower Petals", &mut pet, 4.0, 18.0, 0, "", t) {
                lf.flower_petals = pet as u32;
                ch = true;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                for (lbl, col) in [
                    ("Crimson", [0.92, 0.16, 0.30]),
                    ("Blush", [0.98, 0.56, 0.72]),
                    ("Gold", [0.99, 0.78, 0.10]),
                    ("Lilac", [0.74, 0.56, 0.98]),
                    ("Periwinkle", [0.44, 0.58, 0.96]),
                    ("Coral", [0.98, 0.42, 0.28]),
                    ("Ivory", [0.99, 0.97, 0.92]),
                ] {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                    let c32 = Color32::from_rgb((col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8);
                    ui.painter().circle_filled(r.center(), 9.0, c32);
                    ui.painter().circle_stroke(r.center(), 9.5, Stroke::new(1.2_f32, if resp.hovered() { t.accent } else { soft_border(t) }));
                    if resp.on_hover_text(lbl).clicked() {
                        lf.color_tint = col;
                        lf.color_set_name.clear();
                        ch = true;
                    }
                }
            });
        }

        section_micro_header(ui, "Built-in PBR foliage swatches", t);
        ch |= Self::draw_proc_swatch_picker(&mut self.thumbs, ui, PROC_LEAF_URIS, &mut lf.texture, t);

        section_micro_header(ui, "Built-in PBR flower swatches", t);
        ch |= Self::draw_proc_swatch_picker(&mut self.thumbs, ui, PROC_FLOWER_URIS, &mut lf.texture, t);

        let cur_tex = lf.texture.diffuse.as_deref().and_then(|p| p.rsplit(['/', '\\']).next()).unwrap_or("None");
        egui::ComboBox::from_id_salt("qw_leaf_tex").selected_text(cur_tex).width(ui.available_width()).show_ui(ui, |ui| {
            if ui.selectable_label(lf.texture.diffuse.is_none(), "None (solid tint)").clicked() {
                lf.texture.clear_all();
                ch = true;
            }
            for tex_p in &self.leaf_textures {
                let fname = tex_p.rsplit(['/', '\\']).next().unwrap_or(tex_p);
                if ui.selectable_label(lf.texture.diffuse.as_deref() == Some(tex_p.as_str()), fname).clicked() {
                    if tex_p.starts_with("proc://") {
                        lf.texture = presets::proc_tex_set(tex_p);
                    } else {
                        lf.texture.diffuse = Some(tex_p.clone());
                    }
                    ch = true;
                }
            }
        });
        ch
    }

    fn draw_tab_vine(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for i in 0..self.session.project.vines.len() {
                let nm = self.session.project.vines[i].name.clone();
                if glass_pill_button(ui, None, &nm, self.session.project.selected_vine == i, t, 100.0, 25.0).clicked() {
                    self.session.project.selected_vine = i;
                }
            }
        });

        if self.session.project.vines.is_empty() {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("No vine generators yet. Add one directly:").size(12.2).color(t.muted));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                for (lbl, kind) in [
                    ("+Climbing Ivy", GeneratorAddKind::Ivy),
                    ("+Wisteria", GeneratorAddKind::Wisteria),
                    ("+Jungle Lianas", GeneratorAddKind::Liana),
                    ("+Hanging Moss", GeneratorAddKind::HangingMoss),
                    ("+Ground Creeper", GeneratorAddKind::Vine),
                ] {
                    if glass_pill_button(ui, None, lbl, false, t, 102.0, 26.0).clicked() {
                        self.session.add_generator(kind);
                        ch = true;
                    }
                }
            });
            return ch;
        }

        let idx = self.session.project.selected_vine.min(self.session.project.vines.len() - 1);
        let vn = &mut self.session.project.vines[idx];

        section_micro_header(ui, "Vine growth mode", t);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (lbl, mode) in [
                ("Helical", VineMode::HelicalClimb),
                ("Hanging", VineMode::HangingCurtain),
                ("Bridge", VineMode::CatenaryBridge),
                ("Creeper", VineMode::GroundCreeper),
            ] {
                if glass_pill_button(ui, None, lbl, vn.mode == mode, t, 73.0, 25.0).clicked() {
                    vn.mode = mode;
                    ch = true;
                }
            }
        });

        section_micro_header(ui, "Strand geometry", t);
        let mut cnt = vn.count as f32;
        if glass_slider(ui, "Vine Strands", &mut cnt, 1.0, 64.0, 0, "", t) { vn.count = cnt as u32; ch = true; }
        let mut segs = vn.segments as f32;
        if glass_slider(ui, "Segments", &mut segs, 4.0, 48.0, 0, "", t) { vn.segments = segs as u32; ch = true; }
        ch |= glass_slider(ui, "Length", &mut vn.length_m, 0.3, 6.0, 2, "m", t);
        ch |= glass_slider(ui, "Stem Radius", &mut vn.radius_mm, 2.0, 45.0, 1, "mm", t);
        if vn.mode == VineMode::HelicalClimb {
            ch |= glass_slider(ui, "Helix Turns", &mut vn.helix_turns, 0.2, 8.0, 1, "", t);
            ch |= glass_slider(ui, "Bark Hug Offset", &mut vn.hug_offset_mm, 0.0, 60.0, 1, "mm", t);
        } else if vn.mode == VineMode::GroundCreeper {
            ch |= glass_slider(ui, "Arch Height", &mut vn.arch_height_m, 0.0, 1.8, 2, "m", t);
            ch |= glass_slider(ui, "Sag / Curl", &mut vn.sag, 0.02, 1.1, 2, "", t);
        } else {
            ch |= glass_slider(ui, "Sag / Curl", &mut vn.sag, 0.02, 1.1, 2, "", t);
        }
        ch |= glass_slider(ui, "Crinkliness", &mut vn.crinkliness, 0.0, 60.0, 1, "", t);
        ch |= glass_slider(ui, "Attach Start", &mut vn.start_pct, 0.0, 95.0, 0, "%", t);
        ch |= glass_slider(ui, "Attach End", &mut vn.end_pct, 5.0, 100.0, 0, "%", t);

        section_micro_header(ui, "Vine leaves & 3D blooms", t);
        let mut lv = vn.leaves_per_vine as f32;
        if glass_slider(ui, "Leaves / Strand", &mut lv, 0.0, 60.0, 0, "", t) { vn.leaves_per_vine = lv as u32; ch = true; }
        ch |= glass_slider(ui, "Leaf Size", &mut vn.leaf_size_m, 0.05, 0.65, 2, "m", t);
        let mut fl = vn.flowers_per_vine as f32;
        if glass_slider(ui, "Flowers / Strand", &mut fl, 0.0, 24.0, 0, "", t) { vn.flowers_per_vine = fl as u32; ch = true; }
        if vn.flowers_per_vine > 0 {
            ch |= glass_slider(ui, "Flower Size", &mut vn.flower_size_m, 0.04, 0.48, 2, "m", t);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (lbl, st) in [
                    ("Card", FlowerStyle::Card),
                    ("Wister", FlowerStyle::Wisteria),
                    ("Rose", FlowerStyle::Rose),
                    ("Bell", FlowerStyle::Bell),
                    ("Daisy", FlowerStyle::Daisy),
                    ("Lily", FlowerStyle::Lily),
                    ("Hydran", FlowerStyle::Hydrangea),
                    ("Lotus", FlowerStyle::Lotus),
                    ("Poppy", FlowerStyle::Poppy),
                    ("Orchid", FlowerStyle::Orchid),
                    ("Peony", FlowerStyle::Peony),
                ] {
                    if glass_pill_button(ui, None, lbl, vn.flower_style == st, t, 58.0, 23.0).clicked() {
                        vn.flower_style = st;
                        ch = true;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                for (lbl, col) in [
                    ("Wisteria", [0.76, 0.62, 0.98]),
                    ("Crimson", [0.92, 0.18, 0.34]),
                    ("Coral", [0.96, 0.48, 0.30]),
                    ("Ivory", [0.99, 0.97, 0.92]),
                    ("Gold", [0.99, 0.78, 0.14]),
                    ("Sky", [0.42, 0.58, 0.98]),
                ] {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                    let c32 = Color32::from_rgb((col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8);
                    ui.painter().circle_filled(r.center(), 9.0, c32);
                    ui.painter().circle_stroke(r.center(), 9.5, Stroke::new(1.2_f32, if resp.hovered() { t.accent } else { soft_border(t) }));
                    if resp.on_hover_text(lbl).clicked() {
                        vn.flower_color = col;
                        ch = true;
                    }
                }
            });
        }

        section_micro_header(ui, "Vine foliage PBR swatches", t);
        ch |= Self::draw_proc_swatch_picker(&mut self.thumbs, ui, PROC_LEAF_URIS, &mut vn.leaf_texture, t);
        ch
    }

    fn draw_tab_mesh(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;
        if self.session.project.meshes.is_empty() {
            ui.label(egui::RichText::new("No mesh generators. Click +Mesh in the sidebar.").color(t.muted));
            return false;
        }
        let idx = self.session.project.selected_mesh.min(self.session.project.meshes.len() - 1);
        let m = &mut self.session.project.meshes[idx];

        section_micro_header(ui, "Scattered primitive / OBJ", t);
        let mut cnt = m.count as f32;
        if glass_slider(ui, "Count", &mut cnt, 0.0, 120.0, 0, "", t) { m.count = cnt as u32; ch = true; }
        ch |= glass_slider(ui, "Scale", &mut m.scale, 5.0, 200.0, 1, "%", t);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (lbl, prim) in [
                ("Sphere", PrimitiveType::Sphere),
                ("Box", PrimitiveType::Box),
                ("Cylinder", PrimitiveType::Cylinder),
                ("Cone", PrimitiveType::Cone),
                ("Pumpkin", PrimitiveType::Pumpkin),
                ("Tomato", PrimitiveType::Tomato),
                ("Corn", PrimitiveType::CornEar),
                ("Pepper", PrimitiveType::BellPepper),
                ("Berry", PrimitiveType::Strawberry),
                ("Cabbage", PrimitiveType::CabbageHead),
                ("Aloe", PrimitiveType::AloeRosette),
                ("Carrot", PrimitiveType::CarrotRoot),
                ("Apple", PrimitiveType::Apple),
                ("Citrus", PrimitiveType::Citrus),
                ("Grapes", PrimitiveType::GrapeCluster),
                ("Banana", PrimitiveType::BananaBunch),
                ("Pineap", PrimitiveType::Pineapple),
                ("Eggplt", PrimitiveType::Eggplant),
                ("Chili", PrimitiveType::ChiliPepper),
                ("Cucumb", PrimitiveType::Cucumber),
                ("Brocco", PrimitiveType::Broccoli),
                ("Artich", PrimitiveType::Artichoke),
                ("Radish", PrimitiveType::Radish),
                ("Onion", PrimitiveType::Onion),
                ("Fig", PrimitiveType::Fig),
                ("Pomeg", PrimitiveType::Pomegranate),
                ("Cherry", PrimitiveType::CherryPair),
                ("P.Cone", PrimitiveType::PineCone),
                ("Saguar", PrimitiveType::SaguaroCactus),
                ("Prickl", PrimitiveType::PricklyPear),
                ("Barrel", PrimitiveType::BarrelCactus),
                ("Echev", PrimitiveType::EcheveriaRosette),
                ("Mushrm", PrimitiveType::MushroomCap),
                ("Custom OBJ", PrimitiveType::CustomObj),
            ] {
                if glass_pill_button(ui, None, lbl, m.primitive == prim, t, 68.0, 24.0).clicked() {
                    m.primitive = prim;
                    ch = true;
                }
            }
        });
        if glass_pill_button(ui, None, "Browse Custom .OBJ...", false, t, ui.available_width(), 28.0).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("Wavefront OBJ", &["obj"]).pick_file() {
                m.primitive = PrimitiveType::CustomObj;
                m.custom_mesh_path = Some(p.to_string_lossy().into_owned());
                if m.count == 0 { m.count = 16; }
                ch = true;
            }
        }
        ch
    }

    fn draw_breed_page(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, content_rect: Rect) {
        let t = self.theme;
        glass.push(content_rect, 18.0, GlassCorner::Squircle, GlassKind::Card, u32_to_f32(t.panel_u32), 0.46, 0.0, 0.0, 0.0);
        let inner = content_rect.shrink2(Vec2::new(18.0, 16.0));
        let mut adopt_idx: Option<usize> = None;
        let mut evolve_idx: Option<usize> = None;

        egui::Area::new(Id::new("qw_breed_area"))
            .fixed_pos(inner.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Evolutionary Breed 3×3 Gallery").font(semibold_font(15.5)).color(t.fg));
                    ui.label(egui::RichText::new("Click any sibling to adopt, or Evolve to breed its next generation").size(12.0).color(t.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if glass_primary_button(ui, None, "Re-roll 9", t, 94.0, 30.0).clicked() {
                            self.regenerate_breed_gallery();
                        }
                        ui.add_space(6.0);
                        ui.add_sized([150.0, 28.0], |ui: &mut egui::Ui| {
                            let changed = glass_slider(ui, "Mutation", &mut self.breed_strength, 0.08, 0.55, 2, "", t);
                            if changed {
                                self.regenerate_breed_gallery();
                            }
                            ui.label("")
                        });
                    });
                });
                ui.add_space(10.0);

                let avail_w = ui.available_width().max(540.0);
                let avail_h = ui.available_height().max(420.0);
                let card_w = (avail_w - 24.0) / 3.0;
                let card_h = ((avail_h - 24.0) / 3.0).clamp(138.0, 210.0);

                egui::Grid::new("qw_breed_grid").num_columns(3).spacing([12.0, 12.0]).show(ui, |ui| {
                    for i in 0..self.breed_variants.len().min(9) {
                        let vp = &self.breed_variants[i];
                        let key = format!("breed::{}_{i}", self.breed_gen);
                        let thumb_id = self.thumbs.get_or_request_project(&key, vp, 192);

                        let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                        let p = ui.painter();
                        let bg = if t.is_dark {
                            if resp.hovered() { Color32::from_rgba_unmultiplied(28, 36, 52, 185) } else { Color32::from_rgba_unmultiplied(14, 18, 26, 150) }
                        } else if resp.hovered() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 225)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 165)
                        };
                        p.rect_filled(r, CornerRadius::same(16), bg);
                        p.rect_stroke(r, CornerRadius::same(16), Stroke::new(1.0_f32, if resp.hovered() || i == 0 { t.accent } else { soft_border(t) }), StrokeKind::Inside);

                        let img_s = (card_h - 20.0).min(card_w * 0.48);
                        let img_r = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.top() + 10.0), Vec2::splat(img_s));
                        p.rect_filled(img_r, CornerRadius::same(12), Color32::from_rgb(16, 20, 28));
                        if let Some(tid) = thumb_id {
                            p.image(tid, img_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else {
                            p.text(img_r.center(), Align2::CENTER_CENTER, "Rendering...", FontId::proportional(11.0), t.muted);
                        }

                        let tx = img_r.right() + 12.0;
                        p.text(Pos2::new(tx, r.top() + 24.0), Align2::LEFT_CENTER, &vp.name, semibold_font(13.5), t.fg);
                        p.text(Pos2::new(tx, r.top() + 44.0), Align2::LEFT_CENTER, format!("Seed #{}", vp.general.seed), FontId::monospace(11.5), t.accent_text);
                        p.text(
                            Pos2::new(tx, r.top() + 64.0),
                            Align2::LEFT_CENTER,
                            format!("Scale {:.0}%", vp.general.global_tree_scale),
                            FontId::proportional(11.5),
                            t.muted,
                        );

                        // Evolve button inside bottom-right of card
                        let evo_r = Rect::from_min_size(Pos2::new(tx, r.bottom() - 36.0), Vec2::new((r.right() - tx - 12.0).max(68.0), 26.0));
                        let evo_resp = ui.interact(evo_r, Id::new(("qw_breed_evo", i)), Sense::click());
                        p.rect_filled(evo_r, CornerRadius::same(13), if evo_resp.hovered() { t.accent } else { soft_fill(t, 24, 195) });
                        p.text(evo_r.center(), Align2::CENTER_CENTER, "Evolve →", semibold_font(11.5), if evo_resp.hovered() { t.on_accent } else { t.fg });
                        if evo_resp.clicked() {
                            evolve_idx = Some(i);
                        } else if resp.clicked() {
                            adopt_idx = Some(i);
                        }

                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            });

        if let Some(i) = evolve_idx {
            if let Some(chosen) = self.breed_variants.get(i).cloned() {
                self.session.project = chosen;
                self.session.mark_dirty();
                self.sync_after_edit(false);
                self.regenerate_breed_gallery();
                self.status_notice = format!("Evolved generation #{} from {}", self.breed_gen, self.session.project.name);
            }
        } else if let Some(i) = adopt_idx {
            if let Some(chosen) = self.breed_variants.get(i).cloned() {
                self.session.project = chosen;
                self.session.mark_dirty();
                self.sync_after_edit(true);
                self.route = StudioRoute::Viewport;
                self.status_notice = format!("Adopted {}", self.session.project.name);
            }
        }
    }

    fn load_sample_live(&mut self, target_path: &str) {
        match self.session.open_any(target_path) {
            Ok(v) => {
                let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("loaded");
                self.last_op_us = self.session.mesh.stats.build_time_us.max(1);
                self.mesh_arc = Arc::new(self.session.mesh.clone());
                self.mesh_revision = self.mesh_revision.wrapping_add(1).max(1);
                self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Perspective);
                self.status_notice = format!("Loaded {} ({mode}) in {} us", self.session.project.name, self.last_op_us);
            }
            Err(e) => self.status_notice = format!("Failed loading sample: {e}"),
        }
    }

    fn draw_presets_page(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, content_rect: Rect) {
        let t = self.theme;
        glass.push(content_rect, 18.0, GlassCorner::Squircle, GlassKind::Card, u32_to_f32(t.panel_u32), 0.46, 0.0, 0.0, 0.0);
        let inner = content_rect.shrink2(Vec2::new(18.0, 16.0));
        let mut picked: Option<&'static str> = None;
        let mut biome_export: Option<&'static str> = None;

        egui::Area::new(Id::new("qw_presets_area"))
            .fixed_pos(inner.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} Built-in Procedural Species (Trees, Tropical, Bushes, Grasses, Flowers, Plants, Vines & Veggies)", PRESET_NAMES.len()))
                            .font(semibold_font(14.5))
                            .color(t.fg),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.preset_search).hint_text("Search 156 species...").desired_width(200.0));
                    });
                });
                ui.add_space(6.0);

                // Category filter pills (All, Trees, Tropical, Bushes, Grasses, Flowers, Plants, Vines, Veggies)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    for cat in ["All", "Trees", "Tropical", "Bushes", "Grasses", "Flowers", "Plants", "Vines", "Veggies"] {
                        let cnt = if cat == "All" {
                            PRESET_NAMES.len()
                        } else {
                            PRESET_NAMES.iter().filter(|n| preset_category(n) == cat).count()
                        };
                        let lbl = format!("{cat} ({cnt})");
                        if glass_pill_button(ui, None, &lbl, self.preset_category_filter == cat, t, 84.0, 25.0).clicked() {
                            self.preset_category_filter = cat.to_string();
                        }
                    }
                });
                ui.add_space(6.0);

                // 1-click Biome Pack strip (14 biomes)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    ui.label(egui::RichText::new("Export Biome Pack:").size(12.0).color(t.muted));
                    for &b in BIOME_NAMES {
                        let nice = b.replace('_', " ");
                        if glass_pill_button(ui, None, &nice, false, t, 108.0, 24.0).clicked() {
                            biome_export = Some(b);
                        }
                    }
                });
                ui.add_space(10.0);

                let search_q = self.preset_search.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let avail_w = ui.available_width().max(520.0);
                    let cols = ((avail_w / 255.0).floor() as usize).max(2);
                    let cw = ((avail_w - (cols as f32 - 1.0) * 10.0 - 8.0) / cols as f32).max(200.0);
                    let filtered: Vec<&'static str> = PRESET_NAMES
                        .iter()
                        .copied()
                        .filter(|n| self.preset_category_filter == "All" || preset_category(n) == self.preset_category_filter)
                        .filter(|n| search_q.is_empty() || n.replace('_', " ").contains(&search_q) || preset_category(n).to_ascii_lowercase().contains(&search_q))
                        .collect();
                    egui::Grid::new("qw_presets_grid").num_columns(cols).spacing([10.0, 10.0]).show(ui, |ui| {
                        for (i, name) in filtered.iter().copied().enumerate() {
                            let cat = preset_category(name);
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, 78.0), Sense::click());
                            if ui.is_rect_visible(r) {
                                let p = ui.painter();
                                let bg = if t.is_dark {
                                    if resp.hovered() { Color32::from_rgba_unmultiplied(28, 36, 52, 185) } else { Color32::from_rgba_unmultiplied(14, 18, 26, 140) }
                                } else if resp.hovered() {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 215)
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 145)
                                };
                                p.rect_filled(r, CornerRadius::same(14), bg);
                                p.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0_f32, if resp.hovered() { t.accent } else { soft_border(t) }), StrokeKind::Inside);

                                let thumb_r = Rect::from_min_size(Pos2::new(r.left() + 8.0, r.top() + 8.0), Vec2::splat(62.0));
                                p.rect_filled(thumb_r, CornerRadius::same(10), Color32::from_rgb(16, 20, 28));
                                if let Ok(proj) = presets::build_preset(name) {
                                    let k = format!("pre::{name}");
                                    if let Some(tid) = self.thumbs.get_or_request_project(&k, &proj, 96) {
                                        p.image(tid, thumb_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    }
                                }

                                let tx = thumb_r.right() + 12.0;
                                p.text(Pos2::new(tx, r.top() + 26.0), Align2::LEFT_CENTER, name.replace('_', " "), semibold_font(14.0), t.fg);
                                p.text(Pos2::new(tx, r.top() + 48.0), Align2::LEFT_CENTER, format!("{cat} · Procedural PBR"), FontId::proportional(11.4), t.muted);
                            }
                            if resp.clicked() {
                                picked = Some(name);
                            }
                            if i % cols == cols - 1 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });

        if let Some(name) = picked {
            if self.session.load_preset(name).is_ok() {
                self.sync_after_edit(true);
                self.regenerate_breed_gallery();
                self.route = StudioRoute::Viewport;
                self.status_notice = format!("Loaded preset '{name}' in {} us", self.last_op_us);
            }
        }
        if let Some(biome) = biome_export {
            let out = Self::default_export_dir().join("biomes").join(biome);
            match TreeSession::generate_biome_pack(biome, &out, "glb", false) {
                Ok(m) => {
                    let n = m.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                    self.status_notice = format!("Exported {biome} biome ({n} GLB trees) to exports/biomes/{biome}");
                }
                Err(e) => self.status_notice = format!("Biome export failed: {e}"),
            }
        }
    }

    fn draw_elevated_modal(&mut self, ctx: &egui::Context, screen_rect: Rect, pointer: [f32; 2], focused: bool) {
        if self.active_modal == ActiveModal::None {
            return;
        }
        let t = self.theme;
        let (mw, mh): (f32, f32) = match self.active_modal {
            ActiveModal::Appearance => (804.0, 568.0),
            ActiveModal::ExportTools => (560.0, 568.0),
            ActiveModal::None => return,
        };
        let modal_rect = Rect::from_center_size(screen_rect.center(), Vec2::new(mw.min(screen_rect.width() - 40.0), mh.min(screen_rect.height() - 40.0)));

        let modal_el = GlassElement::from_egui_rect(
            modal_rect,
            22.0,
            GlassCorner::Squircle,
            GlassKind::Modal,
            u32_to_f32(t.panel_u32),
            0.68,
            0.0,
            0.0,
            1.0,
        );
        ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("qw_modal_glass_bg")))
            .add(make_modal_glass_callback(
                self.gl_renderer.clone(),
                t,
                pointer,
                focused,
                vec![modal_el],
                screen_rect,
            ));

        let inner = modal_rect.shrink2(Vec2::new(22.0, 18.0));
        egui::Area::new(Id::new("qw_modal_content"))
            .fixed_pos(inner.min)
            .order(Order::Tooltip)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());

                match self.active_modal {
                    ActiveModal::Appearance => {
                        let (changed, should_close) = render_appearance_studio(
                            ui,
                            &mut self.theme_settings,
                            t,
                            &mut self.appearance_slot,
                            &mut self.appearance_hex,
                        );
                        if changed {
                            self.theme = resolve_theme(&self.theme_settings);
                            apply_egui_theme(ctx, self.theme);
                            ctx.set_zoom_factor(self.theme_settings.ui_scale);
                            self.dwm_dirty = true;
                            if self.persist_theme_on_change {
                                let _ = self.theme_settings.save_atomic();
                            }
                        }
                        if should_close {
                            self.active_modal = ActiveModal::None;
                        }
                    }
                    ActiveModal::ExportTools => {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Export, baking & live bridges").font(semibold_font(18.5)).color(t.fg));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if glass_pill_button(ui, None, "Close", false, t, 64.0, 28.0).clicked() {
                                    self.active_modal = ActiveModal::None;
                                }
                            });
                        });
                        ui.add_space(6.0);

                        section_micro_header(ui, "Engine wind profile & export flags", t);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for (lbl, wp) in [
                                ("Default", WindExportProfile::Default),
                                ("Unity", WindExportProfile::UnityNature),
                                ("Unreal", WindExportProfile::UnrealPivotPainter),
                                ("VRChat", WindExportProfile::VrchatPoiyomi),
                                ("Godot", WindExportProfile::GodotSpatial),
                            ] {
                                if glass_pill_button(ui, None, lbl, self.session.project.export.wind_profile == wp, t, 68.0, 24.0).clicked() {
                                    self.session.project.export.wind_profile = wp;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let e = &mut self.session.project.export;
                            if glass_pill_button(ui, None, "Binary FBX 7.4", e.binary_fbx, t, 114.0, 24.0).clicked() { e.binary_fbx = !e.binary_fbx; }
                            if glass_pill_button(ui, None, "Embed Textures", e.embed_textures, t, 114.0, 24.0).clicked() { e.embed_textures = !e.embed_textures; }
                            if glass_pill_button(ui, None, "Lightmap UV2", e.generate_lightmap_uv2, t, 108.0, 24.0).clicked() { e.generate_lightmap_uv2 = !e.generate_lightmap_uv2; }
                            if glass_pill_button(ui, None, "1-DC Atlas", e.pack_single_atlas, t, 88.0, 24.0).clicked() { e.pack_single_atlas = !e.pack_single_atlas; }
                        });

                        section_micro_header(ui, "3D mesh export (Save As)", t);
                        ui.horizontal(|ui| {
                            let w3 = (inner.width() - 12.0) / 3.0;
                            if glass_primary_button(ui, None, "Binary FBX...", t, w3, 32.0).clicked() {
                                self.export_quick("fbx", true);
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Embedded GLB...", false, t, w3, 32.0).clicked() {
                                self.export_quick("glb", true);
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "OBJ + MTL...", false, t, w3, 32.0).clicked() {
                                self.export_quick("obj", true);
                                self.active_modal = ActiveModal::None;
                            }
                        });

                        section_micro_header(ui, "Baking, LODGroup & Inverse AI Fitting", t);
                        ui.horizontal_wrapped(|ui| {
                            let w2 = (inner.width() - 8.0) * 0.5;
                            if glass_pill_button(ui, None, "Bake BVH Vertex AO", self.session.project.ao.baked, t, w2, 30.0).clicked() {
                                let us = self.session.calculate_ao(Some(16), Some(68.0), Some(1.6));
                                self.sync_after_edit(false);
                                self.status_notice = format!("Baked BVH Vertex AO + Bent Normals in {:.1} ms", us as f64 / 1000.0);
                            }
                            if glass_pill_button(ui, None, "Single-File LODGroup FBX", false, t, w2, 30.0).clicked() {
                                let out = Self::default_export_dir().join(format!("{}_LODGroup.fbx", self.session.project.name.replace(' ', "_")));
                                match self.session.export_lod_group_to(&out, Some("fbx"), true) {
                                    Ok(r) => self.status_notice = format!("Exported LODGroup FBX ({:.1} KB)", r.primary_bytes as f64 / 1024.0),
                                    Err(e) => self.status_notice = format!("LODGroup error: {e}"),
                                }
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Octahedral 8×8 Impostor", false, t, w2, 30.0).clicked() {
                                let out = Self::default_export_dir().join("oct_imposter");
                                match self.session.bake_octahedral_imposter(8, 96, &out) {
                                    Ok(r) => self.status_notice = format!("Baked {}x{} Octahedral Impostor ({}px atlas)", r.grid_size, r.grid_size, r.atlas_px),
                                    Err(e) => self.status_notice = format!("Octahedral error: {e}"),
                                }
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Pack 1-Draw-Call Atlas + UV2", false, t, w2, 30.0).clicked() {
                                let out = Self::default_export_dir().join("atlas");
                                let uv2 = self.session.generate_lightmap_uv2();
                                match self.session.pack_single_atlas(1024, &out, None) {
                                    Ok(r) => {
                                        self.mesh_arc = Arc::new(self.session.mesh.clone());
                                        self.mesh_revision = self.mesh_revision.wrapping_add(1).max(1);
                                        self.status_notice = format!("Packed {} -> 1 draw call ({uv2} UV2 tris)", r.draw_calls_before);
                                    }
                                    Err(e) => self.status_notice = format!("Atlas error: {e}"),
                                }
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Fit From Silhouette Image...", false, t, w2, 30.0).clicked() {
                                if let Some(img) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg"]).pick_file() {
                                    match self.session.fit_to_silhouette_image(&img, 6.0, None, 144) {
                                        Ok(rep) => {
                                            self.sync_after_edit(true);
                                            self.status_notice = format!("Fitted {} ({:.1}% IoU in {:.0} ms)", rep.best_species, rep.iou_score, rep.elapsed_ms);
                                        }
                                        Err(e) => self.status_notice = format!("Fit failed: {e}"),
                                    }
                                    self.active_modal = ActiveModal::None;
                                }
                            }
                            if glass_pill_button(ui, None, "Render To Texture PNG", false, t, w2, 30.0).clicked() {
                                let out_dir = Self::default_export_dir();
                                let _ = std::fs::create_dir_all(&out_dir);
                                let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
                                let p = out_dir.join(format!("{safe}_render.png"));
                                match self.session.render_to_file(&p, &RenderOptions { width: 1024, height: 1024, camera: self.session.camera, background: [16, 18, 24, 255], ..RenderOptions::default() }) {
                                    Ok(_) => self.status_notice = format!("Rendered {}", p.file_name().unwrap().to_string_lossy()),
                                    Err(e) => self.status_notice = format!("Render error: {e}"),
                                }
                                self.active_modal = ActiveModal::None;
                            }
                        });

                        section_micro_header(ui, "Direct ecosystem bridges & project", t);
                        ui.horizontal(|ui| {
                            let w4 = (inner.width() - 18.0) / 4.0;
                            if glass_pill_button(ui, None, "→ Blender", false, t, w4, 30.0).clicked() {
                                let tmp = std::env::temp_dir().join("botanica_studio_live_bridge.glb");
                                if self.session.export_to(&tmp, Some("glb")).is_ok() {
                                    match tree_core::live_sync::push_glb_to_blender(&tmp, &self.session.project.name) {
                                        Ok(_) => self.status_notice = "Sent GLB directly to Blender :9876".into(),
                                        Err(e) => self.status_notice = e,
                                    }
                                }
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "→ Unity", false, t, w4, 30.0).clicked() {
                                let tmp = std::env::temp_dir().join("botanica_studio_live_bridge.fbx");
                                if self.session.export_to(&tmp, Some("fbx")).is_ok() {
                                    match tree_core::live_sync::ping_unity_mcp_import(&tmp) {
                                        Ok(m) => self.status_notice = m,
                                        Err(e) => self.status_notice = e,
                                    }
                                }
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Open...", false, t, w4, 30.0).clicked() {
                                self.open_file_dialog();
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Save...", false, t, w4, 30.0).clicked() {
                                self.save_project_dialog();
                                self.active_modal = ActiveModal::None;
                            }
                        });

                        section_micro_header(ui, "Studio sun lighting", t);
                        let l = &mut self.session.project.lighting;
                        glass_slider(ui, "Sun Azimuth", &mut l.sun_azimuth_deg, 0.0, 360.0, 0, "°", t);
                        glass_slider(ui, "Sun Elevation", &mut l.sun_elevation_deg, 5.0, 88.0, 0, "°", t);
                        let _ = build_imposter_mesh;
                        let _ = generate_lods;
                    }
                    ActiveModal::None => {}
                }
            });
    }
}

impl eframe::App for BotanicaStudioApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.dwm_dirty {
            apply_win32_dwm_chrome(frame, self.theme);
            self.dwm_dirty = false;
        }

        // Poll Live MCP <-> GUI Hot-Sync Inbox
        let live_incoming = self
            .live_sync
            .as_ref()
            .and_then(|srv| srv.poll_project().map(|p| (p, srv.update_count())));
        if let Some((incoming, cnt)) = live_incoming {
            self.session.project = incoming;
            self.session.mark_dirty();
            self.sync_after_edit(false);
            self.last_live_updates = cnt;
            self.status_notice = format!("Live MCP sync #{}: {}", self.last_live_updates, self.session.project.name);
            ctx.request_repaint();
        }
        if self.live_sync.is_some() {
            // Light 6 Hz heartbeat poll so live MCP updates appear immediately even while window is idle
            ctx.request_repaint_after(std::time::Duration::from_millis(180));
        }

        // Poll async 3D thumbnails & GPU texture decode completions
        if self.thumbs.poll(ctx) || self.thumbs.has_pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        if let Ok(r) = self.gl_renderer.lock() {
            if r.has_pending_textures() {
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
            }
        }
        if self.wind_enabled {
            ctx.request_repaint();
        }

        self.handle_shortcuts(ctx);

        let screen = ctx.screen_rect();
        // Self-heal collapsed/tiny persisted window geometries (e.g. from legacy headless sessions)
        if self.batch_jobs.is_empty() && (screen.width() < 920.0 || screen.height() < 580.0) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1380.0, 860.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(90.0, 50.0)));
            ctx.request_repaint();
        }
        let pad = 12.0;
        let sidebar_w = if self.route == StudioRoute::Samples { 286.0 } else { 216.0 };
        let header_h = 56.0;
        let inspector_w = 362.0;

        let sidebar_rect = Rect::from_min_max(
            Pos2::new(screen.left() + pad, screen.top() + pad),
            Pos2::new(screen.left() + pad + sidebar_w, screen.bottom() - pad),
        );
        let right_origin_x = sidebar_rect.right() + 14.0;
        let header_rect = Rect::from_min_max(
            Pos2::new(right_origin_x, screen.top() + pad),
            Pos2::new(screen.right() - pad, screen.top() + pad + header_h),
        );
        let body_top = header_rect.bottom() + 8.0;
        let body_bottom = screen.bottom() - pad;

        let inspector_rect = Rect::from_min_max(
            Pos2::new((screen.right() - pad - inspector_w).max(right_origin_x + 280.0), body_top),
            Pos2::new(screen.right() - pad, body_bottom),
        );
        let stage_rect = Rect::from_min_max(
            Pos2::new(right_origin_x, body_top),
            Pos2::new((inspector_rect.left() - 14.0).max(right_origin_x + 200.0), body_bottom),
        );
        let full_content_rect = Rect::from_min_max(
            Pos2::new(right_origin_x, body_top),
            Pos2::new(screen.right() - pad, body_bottom),
        );

        let pointer = ctx
            .input(|i| i.pointer.hover_pos())
            .map(|p| [p.x, p.y])
            .unwrap_or([-999.0, -999.0]);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));

        let bg_params = GlassFrameParams {
            theme: self.theme,
            camera: self.camera.clone(),
            material_mode: self.session.project.general.material_mode,
            lighting: self.session.project.lighting.clone(),
            show_3d_scene: matches!(self.route, StudioRoute::Viewport | StudioRoute::Samples),
            show_grid: self.show_grid,
            show_shadows: self.show_shadows,
            show_human_scale: self.show_human_scale,
            show_grove: self.show_grove,
            split_enabled: self.split_enabled,
            split_x_frac: self.split_x_frac,
            split_right_mode: self.split_right_mode,
            wind_enabled: self.wind_enabled,
            time_sec: self.start_time.elapsed().as_secs_f32(),
            pointer_logical: pointer,
            window_focused: focused,
            stage_rect_logical: [stage_rect.left(), stage_rect.top() + 72.0, stage_rect.width(), (stage_rect.height() - 112.0).max(100.0)],
            elements: self.prev_glass_elements.clone(),
            obstacles: self.session.project.space_colonization.obstacles.clone(),
            draw_stroke_preview: self.active_draw_stroke.clone(),
        };
        ctx.layer_painter(LayerId::new(Order::Background, Id::new("qw_glass_bg")))
            .add(make_bg_glass_callback(
                self.gl_renderer.clone(),
                self.mesh_arc.clone(),
                self.mesh_revision,
                bg_params,
                screen,
            ));

        let mut glass_q = GlassQueue::default();
        self.draw_sidebar(ctx, &mut glass_q, sidebar_rect);
        self.draw_floating_header(ctx, &mut glass_q, header_rect);

        match self.route {
            StudioRoute::Viewport | StudioRoute::Samples => {
                self.draw_viewport_stage(ctx, &mut glass_q, stage_rect, screen);
                self.draw_inspector_card(ctx, &mut glass_q, inspector_rect);
            }
            StudioRoute::Breed => {
                self.draw_breed_page(ctx, &mut glass_q, full_content_rect);
            }
            StudioRoute::Presets => {
                self.draw_presets_page(ctx, &mut glass_q, full_content_rect);
            }
        }

        let changed_geom = self.prev_glass_elements.len() != glass_q.elements.len()
            || self.prev_glass_elements.iter().zip(glass_q.elements.iter()).any(|(a, b)| {
                (a.rect[0] - b.rect[0]).abs() > 0.5
                    || (a.rect[1] - b.rect[1]).abs() > 0.5
                    || (a.rect[2] - b.rect[2]).abs() > 0.5
                    || (a.rect[3] - b.rect[3]).abs() > 0.5
                    || (a.state[0] - b.state[0]).abs() > 0.05
                    || (a.state[2] - b.state[2]).abs() > 0.05
            });
        self.prev_glass_elements = glass_q.elements;
        if changed_geom {
            ctx.request_repaint();
        }

        self.draw_elevated_modal(ctx, screen, pointer, focused);

        // High-speed Headless GPU Batch & `--photo` Studio Pipeline (handles both photo & UI frames in 1 process!)
        if !self.batch_jobs.is_empty() {
            if self.batch_ui_busy.load(std::sync::atomic::Ordering::Acquire) {
                ctx.request_repaint();
                return;
            }
            if self.batch_idx >= self.batch_jobs.len() {
                if let Ok(summary) = serde_json::to_string_pretty(&self.batch_results) {
                    println!("{summary}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            let job = self.batch_jobs[self.batch_idx].clone();
            if job.kind.eq_ignore_ascii_case("photo") {
                // Execute photorealistic 2x-SSAA HDR offscreen photo render directly on GPU!
                let preset_name = job.preset.clone().unwrap_or_else(|| self.session.project.name.clone());
                if let Some(ref pn) = job.preset {
                    let _ = self.session.load_preset(pn);
                }
                if let Some(s) = job.seed {
                    self.session.project.general.seed = s;
                    self.session.mark_dirty();
                }
                if let Some(sa) = job.sun_az {
                    self.session.project.lighting.sun_azimuth_deg = sa;
                }
                if let Some(se) = job.sun_el {
                    self.session.project.lighting.sun_elevation_deg = se;
                }
                self.session.ensure_mesh();
                self.mesh_arc = Arc::new(self.session.mesh.clone());
                self.mesh_revision = self.mesh_revision.wrapping_add(1).max(1);

                let mut cam = OrbitCamera::default();
                cam.fov_deg = job.fov.unwrap_or(35.0);
                cam.frame_bbox(self.session.mesh.bbox, CameraPreset::Perspective);
                cam.yaw = job.yaw.unwrap_or(28.0).to_radians();
                cam.pitch = job.pitch.unwrap_or(14.0).to_radians();
                cam.distance = (cam.distance * job.zoom.unwrap_or(0.86)).max(0.14);
                if let Some(yb) = job.target_y_bias {
                    let h = self.session.mesh.bbox.size()[1];
                    cam.target.y += h * yb;
                }

                let bg_style = match job.bg.as_deref() {
                    None | Some("auto") | Some("") => PhotoBgStyle::for_species(&preset_name),
                    Some(other) => PhotoBgStyle::parse(other),
                };
                let out_size = job.size.unwrap_or(1024);
                let show_soil = job.soil.unwrap_or(true);
                let dof_strength = job.dof.unwrap_or(1.15);
                let sample_count = job.samples.unwrap_or(64);
                let bg_seed = (self.batch_idx as f32 + 1.0) * 1.73 + (self.session.project.general.seed as f32 * 0.01);
                let out_path = PathBuf::from(&job.output);
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }

                // Build 3 genuinely distinct-seed 3D background companion variants (ZERO cloned copies!)
                let mut companion_meshes: Vec<TreeMesh> = Vec::new();
                if show_soil && bg_style != PhotoBgStyle::DarkStudio {
                    let base_seed = self.session.project.general.seed;
                    for &seed_off in &[19u32, 53u32, 97u32] {
                        let mut cs = TreeSession::new();
                        let loaded = if let Some(ref cp) = job.companion_preset {
                            cs.load_preset(cp).is_ok()
                        } else if let Some(ref pn) = job.preset {
                            cs.load_preset(pn).is_ok()
                        } else {
                            cs.project = self.session.project.clone();
                            true
                        };
                        if loaded {
                            cs.project.general.seed = base_seed.wrapping_add(seed_off);
                            cs.mark_dirty();
                            cs.ensure_mesh();
                            companion_meshes.push(cs.mesh);
                        }
                    }
                }
                let comp_arc = Arc::new(companion_meshes);

                let renderer = self.gl_renderer.clone();
                let mesh_arc = self.mesh_arc.clone();
                let rev = self.mesh_revision;
                let lighting = self.session.project.lighting.clone();
                let busy = self.batch_ui_busy.clone();
                busy.store(true, std::sync::atomic::Ordering::Release);

                self.batch_results.push(serde_json::json!({
                    "kind": "photo",
                    "preset": preset_name,
                    "output": job.output,
                    "size": out_size,
                    "triangles": self.session.mesh.stats.total_triangles,
                    "height_m": self.session.mesh.stats.height_m,
                }));
                self.batch_idx += 1;
                self.batch_job_loaded = false;

                let cb = egui::PaintCallback {
                    rect: screen,
                    callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_info, painter| {
                        let mut r = renderer.lock().unwrap();
                        r.sync_mesh(painter.gl(), &mesh_arc, rev);
                        r.sync_photo_companions(painter.gl(), &comp_arc);
                        let rgba = r.render_photo_rgba(
                            painter.gl(),
                            out_size,
                            &cam,
                            &lighting,
                            bg_style,
                            show_soil,
                            dof_strength,
                            bg_seed,
                            sample_count,
                        );
                        let _ = image::save_buffer_with_format(
                            &out_path,
                            &rgba,
                            out_size,
                            out_size,
                            image::ColorType::Rgba8,
                            image::ImageFormat::Png,
                        );
                        busy.store(false, std::sync::atomic::Ordering::Release);
                    })),
                };
                ctx.layer_painter(LayerId::new(Order::Debug, Id::new("qw_batch_photo"))).add(cb);
                ctx.request_repaint();
                return;
            } else {
                // Full Liquid Glass UI screenshot job inside batch runner
                if !self.batch_job_loaded {
                    if let Some(ref pn) = job.preset {
                        let _ = self.session.load_preset(pn);
                        self.sync_after_edit(true);
                    }
                    if let Some(ref th) = job.theme {
                        let p = match th.to_ascii_lowercase().as_str() {
                            "light" => ThemePreset::Light,
                            "violet" => ThemePreset::Violet,
                            "rose" => ThemePreset::Rose,
                            "ocean" => ThemePreset::Ocean,
                            "forest" => ThemePreset::Forest,
                            _ => ThemePreset::Dark,
                        };
                        self.theme_settings.preset = p;
                        self.theme = resolve_theme(&self.theme_settings);
                        apply_egui_theme(ctx, self.theme);
                    }
                    if let Some(ref v) = job.view {
                        self.route = match v.to_ascii_lowercase().as_str() {
                            "breed" => StudioRoute::Breed,
                            "samples" => StudioRoute::Samples,
                            "presets" => StudioRoute::Presets,
                            _ => StudioRoute::Viewport,
                        };
                    }
                    if let Some(ref tb) = job.tab {
                        if let Ok(t) = TabKind::parse(tb) {
                            self.active_tab = t;
                        }
                    }
                    if let Some(ref cat) = job.preset_cat {
                        self.preset_category_filter = cat.clone();
                    }
                    if let Some(y) = job.yaw {
                        self.camera.yaw = y.to_radians();
                    }
                    if let Some(p) = job.pitch {
                        self.camera.pitch = p.to_radians();
                    }
                    self.batch_job_loaded = true;
                    self.batch_job_frames = 0;
                    ctx.request_repaint();
                    return;
                }
                self.batch_job_frames += 1;
                if screen.width() < 1000.0 || screen.height() < 600.0 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1380.0, 860.0)));
                    ctx.request_repaint();
                    return;
                }
                let tex_busy = self.gl_renderer.lock().map(|r| r.has_pending_textures()).unwrap_or(false);
                let thumb_busy = self.thumbs.has_pending();
                let min_f = if matches!(self.route, StudioRoute::Presets | StudioRoute::Samples) { 24 } else { 5 };
                let max_f = if matches!(self.route, StudioRoute::Presets | StudioRoute::Samples) { 420 } else { 70 };
                if (self.batch_job_frames >= min_f && !tex_busy && !thumb_busy) || self.batch_job_frames >= max_f {
                    let save_path = PathBuf::from(&job.output);
                    if let Some(parent) = save_path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let busy = self.batch_ui_busy.clone();
                    busy.store(true, std::sync::atomic::Ordering::Release);
                    self.batch_results.push(serde_json::json!({
                        "kind": "ui",
                        "preset": job.preset,
                        "view": job.view,
                        "output": job.output,
                    }));
                    self.batch_idx += 1;
                    self.batch_job_loaded = false;
                    let cb = egui::PaintCallback {
                        rect: screen,
                        callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                            use glow::HasContext as _;
                            let gl = painter.gl();
                            let vp = info.viewport_in_pixels();
                            let w = vp.width_px.max(1) as usize;
                            let h = vp.height_px.max(1) as usize;
                            let mut buf = vec![0u8; w * h * 4];
                            unsafe {
                                gl.finish();
                                gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                                gl.read_pixels(
                                    vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px,
                                    glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)),
                                );
                            }
                            let mut flipped = vec![0u8; w * h * 4];
                            for y in 0..h {
                                let src = &buf[(h - 1 - y) * w * 4..(h - y) * w * 4];
                                let dst = &mut flipped[y * w * 4..(y + 1) * w * 4];
                                dst.copy_from_slice(src);
                                for px in dst.chunks_exact_mut(4) { px[3] = 255; }
                            }
                            let _ = image::save_buffer_with_format(&save_path, &flipped, w as u32, h as u32, image::ColorType::Rgba8, image::ImageFormat::Png);
                            busy.store(false, std::sync::atomic::Ordering::Release);
                        })),
                    };
                    ctx.layer_painter(LayerId::new(Order::Debug, Id::new("qw_batch_ui"))).add(cb);
                }
                ctx.request_repaint();
                return;
            }
        }

        // Built-in GPU glReadPixels `--screenshot <path.png>` capture (works even on locked/headless desktops!)
        if self.screenshot_done.load(std::sync::atomic::Ordering::Acquire) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if let Some(ref out_path) = self.screenshot_out {
            self.screenshot_frames += 1;
            let tex_busy = self.gl_renderer.lock().map(|r| r.has_pending_textures()).unwrap_or(false);
            let thumb_busy = self.thumbs.has_pending();
            let min_frames = if matches!(self.route, StudioRoute::Presets | StudioRoute::Samples) { 36 } else { 6 };
            let max_frames = if matches!(self.route, StudioRoute::Presets | StudioRoute::Samples) { 420 } else { 90 };
            if (self.screenshot_frames >= min_frames && !tex_busy && !thumb_busy) || self.screenshot_frames >= max_frames {
                let save_path = out_path.clone();
                let done_flag = self.screenshot_done.clone();
                self.screenshot_out = None;
                let cb = egui::PaintCallback {
                    rect: screen,
                    callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                        use glow::HasContext as _;
                        let gl = painter.gl();
                        let vp = info.viewport_in_pixels();
                        let w = vp.width_px.max(1) as usize;
                        let h = vp.height_px.max(1) as usize;
                        let mut buf = vec![0u8; w * h * 4];
                        unsafe {
                            gl.finish();
                            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                            gl.read_pixels(
                                vp.left_px,
                                vp.from_bottom_px,
                                vp.width_px,
                                vp.height_px,
                                glow::RGBA,
                                glow::UNSIGNED_BYTE,
                                glow::PixelPackData::Slice(Some(&mut buf)),
                            );
                        }
                        // Flip OpenGL bottom-up rows to standard top-down PNG & force opaque alpha
                        let mut flipped = vec![0u8; w * h * 4];
                        for y in 0..h {
                            let src = &buf[(h - 1 - y) * w * 4..(h - y) * w * 4];
                            let dst = &mut flipped[y * w * 4..(y + 1) * w * 4];
                            dst.copy_from_slice(src);
                            for px in dst.chunks_exact_mut(4) {
                                px[3] = 255;
                            }
                        }
                        let _ = image::save_buffer_with_format(
                            &save_path,
                            &flipped,
                            w as u32,
                            h as u32,
                            image::ColorType::Rgba8,
                            image::ImageFormat::Png,
                        );
                        done_flag.store(true, std::sync::atomic::Ordering::Release);
                    })),
                };
                ctx.layer_painter(LayerId::new(Order::Debug, Id::new("qw_gpu_screenshot"))).add(cb);
            }
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(target_os = "windows")]
    {
        // Attach to parent console when invoked from a terminal without ever spawning a blank console window.
        unsafe extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        unsafe {
            let _ = AttachConsole(0xFFFF_FFFF);
        }
    }
    let launch = parse_launch_args();
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Botanica Studio")
        .with_inner_size([1380.0, 860.0])
        .with_min_inner_size([1080.0, 680.0])
        .with_decorations(false);
    if launch.headless {
        // Only hide from taskbar when running pure offscreen FBO photo jobs; UI captures need standard OS window sizing!
        let has_ui_capture = launch.screenshot_out.is_some()
            || launch.batch_manifest.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| s.contains("\"ui\"")).unwrap_or(false);
        if has_ui_capture {
            vp = vp.with_position([32.0, 32.0]);
        } else {
            vp = vp.with_position([-2600.0, 40.0]).with_taskbar(false).with_active(false);
        }
    }
    let options = eframe::NativeOptions {
        viewport: vp,
        depth_buffer: 24,
        multisampling: 4,
        persist_window: !launch.headless,
        ..Default::default()
    };

    eframe::run_native(
        "Botanica Studio",
        options,
        Box::new(move |cc| Ok(Box::new(BotanicaStudioApp::new(cc, launch)))),
    )
}
