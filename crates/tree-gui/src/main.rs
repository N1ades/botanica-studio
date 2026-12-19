//! `nyades-tree-gui`: Native Rust 3D Tree Studio in the Quota Watch / Apple Liquid Glass 2026 design system.
//! Real-time OpenGL 3.3 GPU Liquid Glass refraction, 5-level Jorge Jimenez Gaussian mipmap blur,
//! Cauchy RGB prism dispersion, continuous squircles & floating capsules, live-refraction Appearance Studio,
//! full 5-tab Tree It generator workflow, and <1 ms exact 1-to-1 Tree It sample display.

mod glass_gl;
mod theme;
mod widgets;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use tree_core::export::save_project_json;
use tree_core::imposter::build_imposter_mesh;
use tree_core::lod::generate_lods;
use tree_core::mesh::TreeMesh;
use tree_core::params::*;
use tree_core::presets::{self, PRESET_NAMES};
use tree_core::render::{CameraPreset, RenderOptions};
use tree_core::TreeSession;

use crate::glass_gl::{
    make_bg_glass_callback, make_modal_glass_callback, GlassCorner, GlassElement, GlassFrameParams, GlassKind,
    LiquidGlassRenderer, OrbitCamera,
};
use crate::theme::{
    apply_egui_theme, apply_win32_dwm_chrome, format_hex, install_liquid_glass_fonts, resolve_theme, u32_to_f32,
    AppThemeSettings, ResolvedTheme, ThemePreset,
};
use crate::widgets::{
    glass_curve_editor, glass_pill_button, glass_primary_button, glass_sidebar_item, glass_slider,
    render_appearance_studio, section_micro_header, semibold_font, soft_border, soft_fill, GlassQueue, SidebarIcon,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum StudioRoute {
    Viewport,
    Samples,
    Presets,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveModal {
    None,
    Appearance,
    ExportTools,
}

#[derive(Clone, Default)]
struct LaunchArgs {
    target: Option<String>,
    theme_override: Option<ThemePreset>,
    glass_preset_override: Option<usize>,
    hue_shift_override: Option<i16>,
    initial_route: Option<StudioRoute>,
    open_appearance: bool,
    reduce_transparency: bool,
    camera: Option<CameraPreset>,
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
                    "samples" => Some(StudioRoute::Samples),
                    "presets" => Some(StudioRoute::Presets),
                    _ => Some(StudioRoute::Viewport),
                };
            }
            "--camera" if i + 1 < args.len() => {
                i += 1;
                out.camera = CameraPreset::parse(&args[i]).ok();
            }
            "--appearance" => out.open_appearance = true,
            "--reduce-transparency" => out.reduce_transparency = true,
            other if !other.starts_with("--") => out.target = Some(other.to_string()),
            _ => {}
        }
        i += 1;
    }
    out
}

struct NyadesTreeLiquidApp {
    session: TreeSession,
    mesh_arc: Arc<TreeMesh>,
    mesh_revision: u64,
    gl_renderer: Arc<Mutex<LiquidGlassRenderer>>,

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
    wind_enabled: bool,
    start_time: Instant,

    prev_glass_elements: Vec<GlassElement>,
    sample_entries: Vec<serde_json::Value>,
    sample_filter: String,
    sample_category: String,
    bark_textures: Vec<String>,
    leaf_textures: Vec<String>,
    status_notice: String,
    last_op_us: u64,
}

impl NyadesTreeLiquidApp {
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

        let mut session = TreeSession::new();
        let mut status_notice = String::from("Ready · Liquid Glass 3D Studio");
        if let Some(ref target) = launch.target {
            let opened_sample = if !target.eq_ignore_ascii_case("spruce_2m_4br") && !target.eq_ignore_ascii_case("branch_only") {
                session.open_any(target).ok()
            } else {
                None
            };
            if let Some(v) = opened_sample {
                let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("loaded");
                status_notice = format!("Loaded '{target}' ({mode})");
            } else if session.load_preset(target).is_ok() {
                status_notice = format!("Loaded preset '{target}'");
            } else {
                status_notice = format!("Could not find '{target}' — loaded default spruce");
            }
        }
        let last_op_us = session.mesh.stats.build_time_us.max(1);

        let mut camera = OrbitCamera::default();
        camera.frame_bbox(session.mesh.bbox, launch.camera.unwrap_or(CameraPreset::Perspective));

        let sample_entries = session.list_tre_samples();
        let lib = presets::scan_texture_library();
        let to_vec = |k: &str| -> Vec<String> {
            lib.get("textures")
                .and_then(|t| t.get(k))
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default()
        };

        let appearance_hex = format_hex(theme_settings.custom_slot_u32(3));
        let mesh_arc = Arc::new(session.mesh.clone());
        Self {
            session,
            mesh_arc,
            mesh_revision: 1,
            gl_renderer,
            theme_settings,
            theme,
            dwm_dirty: true,
            persist_theme_on_change,
            active_modal: if launch.open_appearance { ActiveModal::Appearance } else { ActiveModal::None },
            appearance_slot: 3,
            appearance_hex,
            route: launch.initial_route.unwrap_or(StudioRoute::Viewport),
            active_tab: TabKind::Trunk,
            camera,
            show_grid: true,
            wind_enabled: false,
            start_time: Instant::now(),
            prev_glass_elements: Vec::new(),
            sample_entries,
            sample_filter: String::new(),
            sample_category: String::from("All"),
            bark_textures: to_vec("bark"),
            leaf_textures: to_vec("leaves"),
            status_notice,
            last_op_us,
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

    fn default_export_dir() -> PathBuf {
        if let Ok(d) = std::env::var("NYADES_TREE_EXPORT_DIR") {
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

    fn export_quick(&mut self, ext: &str) {
        let out_dir = Self::default_export_dir();
        let _ = std::fs::create_dir_all(&out_dir);
        let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
        let path = out_dir.join(format!("{safe}.{ext}"));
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

                // Brand row (Quota Watch rounded icon + app title)
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter().rect_filled(ir, CornerRadius::same(8), t.accent);
                    ui.painter().text(ir.center(), Align2::CENTER_CENTER, "N", semibold_font(14.5), t.on_accent);
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Nyades Tree").font(semibold_font(15.5)).color(t.fg));
                });

                ui.add_space(12.0);
                section_micro_header(ui, "Studio", t);

                let cached_cnt = self
                    .sample_entries
                    .iter()
                    .filter(|v| v.get("exact_1to1_cached").and_then(|b| b.as_bool()).unwrap_or(false))
                    .count();

                if glass_sidebar_item(ui, glass, SidebarIcon::Studio, "Tree Studio", self.route == StudioRoute::Viewport, None, t).clicked() {
                    self.route = StudioRoute::Viewport;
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
                    self.route = StudioRoute::Samples;
                }
                if glass_sidebar_item(ui, glass, SidebarIcon::Presets, "Presets (13)", self.route == StudioRoute::Presets, None, t).clicked() {
                    self.route = StudioRoute::Presets;
                }

                ui.add_space(10.0);
                section_micro_header(ui, "Add generator", t);
                let col_w = (inner.width() - 6.0) * 0.5;
                egui::Grid::new("qw_gen_add_grid").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                    let gens = [
                        ("+Trunk", GeneratorAddKind::Trunk),
                        ("+Branch", GeneratorAddKind::Branch),
                        ("+Twig", GeneratorAddKind::Twig),
                        ("+Roots", GeneratorAddKind::Roots),
                        ("+Knots", GeneratorAddKind::Knots),
                        ("+Leaf", GeneratorAddKind::Leaf),
                        ("+Frond", GeneratorAddKind::Frond),
                        ("+Flower", GeneratorAddKind::Flower),
                        ("+Mesh", GeneratorAddKind::Mesh),
                    ];
                    for (i, (lbl, kind)) in gens.iter().enumerate() {
                        if glass_pill_button(ui, None, lbl, false, t, col_w, 28.0).clicked() {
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
                    // Fill 10th slot with New Tree
                    if glass_pill_button(ui, None, "New Tree", false, t, col_w, 28.0).clicked() {
                        self.session.new_project("tree");
                        self.route = StudioRoute::Viewport;
                        self.sync_after_edit(true);
                        self.status_notice = "Created new procedural tree".into();
                    }
                    ui.end_row();
                });

                ui.add_space(6.0);
                section_micro_header(ui, "Active generator", t);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let tw = (inner.width() - 10.0) / 3.0;
                    if glass_pill_button(ui, None, "Dup", false, t, tw, 26.0).clicked()
                        && self.session.generator_action(self.active_tab, "duplicate", None, None).is_ok()
                    {
                        self.sync_after_edit(false);
                    }
                    let solo = self.session.project.show_only_generator.is_some();
                    if glass_pill_button(ui, None, "Solo", solo, t, tw, 26.0).clicked()
                        && self.session.generator_action(self.active_tab, "show_only", None, None).is_ok()
                    {
                        self.sync_after_edit(false);
                    }
                    if glass_pill_button(ui, None, "Del", false, t, tw, 26.0).clicked()
                        && self.session.generator_action(self.active_tab, "delete", None, None).is_ok()
                    {
                        self.sync_after_edit(false);
                    }
                });

                // Bottom pinned Quota Watch status block
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Liquid Glass").size(11.5).color(t.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("v0.2.0").font(FontId::monospace(11.2)).color(t.muted));
                        });
                    });
                    let is_exact = self.session.exact_sample_path.is_some();
                    ui.label(
                        egui::RichText::new(if is_exact {
                            format!("Exact 1:1 · {cached_cnt}/{} cached", self.sample_entries.len())
                        } else {
                            format!("Procedural · {} us build", self.last_op_us)
                        })
                        .size(11.8)
                        .color(t.muted),
                    );
                    ui.horizontal(|ui| {
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.8, if is_exact { t.ok } else { t.accent });
                        ui.label(
                            egui::RichText::new(if is_exact { "Tree It 1:1 Cache" } else { "Native Rust Engine" })
                                .font(semibold_font(12.5))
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

                // Native window drag handle across empty header space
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
                        StudioRoute::Viewport => "Tree studio",
                        StudioRoute::Samples => "Samples library",
                        StudioRoute::Presets => "Species presets",
                    };
                    ui.label(egui::RichText::new(title).font(semibold_font(22.0)).color(t.fg));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;

                        // Minimalist floating caption buttons (Close, Maximize, Minimize)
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

                        // Quota Watch signature grouped glass capsule: `Export | Appearance`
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

                        // Quota Watch signature status glass capsule (`1:1 Sample · 7,095 tris · 357 µs ›`)
                        let is_exact = self.session.exact_sample_path.is_some();
                        let pill_txt = format!(
                            "{}  ·  {} tris  ·  {} us  ›",
                            if is_exact { "1:1 Sample" } else { "Procedural" },
                            self.session.mesh.stats.total_triangles,
                            self.last_op_us
                        );
                        let pill_w = (pill_txt.len() as f32 * 6.8 + 42.0).max(230.0);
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
                        p.circle_filled(Pos2::new(sr.left() + 16.0, sr.center().y), 3.8, if is_exact { t.ok } else { t.accent });
                        p.text(
                            Pos2::new(sr.left() + 28.0, sr.center().y),
                            Align2::LEFT_CENTER,
                            pill_txt,
                            semibold_font(12.5),
                            t.fg,
                        );
                        if sresp.clicked() {
                            self.route = if self.route == StudioRoute::Samples { StudioRoute::Viewport } else { StudioRoute::Samples };
                        }
                    });
                });
            });
    }

    fn draw_viewport_stage(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, stage_rect: Rect) {
        let t = self.theme;
        let modal_open = self.active_modal != ActiveModal::None;

        // Top floating viewport pill controls (Quota Watch sub-header bar!)
        let bar_rect = Rect::from_min_size(stage_rect.min, Vec2::new(stage_rect.width(), 38.0));
        egui::Area::new(Id::new("qw_stage_bar"))
            .fixed_pos(bar_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(bar_rect.size());
                ui.set_max_size(bar_rect.size());
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    // Camera preset segmented pills
                    for (lbl, preset) in [
                        ("Persp", CameraPreset::Perspective),
                        ("Front", CameraPreset::Front),
                        ("Side", CameraPreset::Side),
                        ("Top", CameraPreset::Top),
                    ] {
                        if glass_pill_button(ui, Some(glass), lbl, self.session.camera == preset, t, 50.0, 29.0).clicked() {
                            self.session.camera = preset;
                            self.camera.frame_bbox(self.session.mesh.bbox, preset);
                        }
                    }

                    ui.add_space(6.0);
                    for (lbl, mode) in [
                        ("Tex", MaterialMode::Textured),
                        ("Wire", MaterialMode::Wireframe),
                        ("Norm", MaterialMode::Normals),
                        ("AO", MaterialMode::AmbientOcclusion),
                    ] {
                        if glass_pill_button(ui, None, lbl, self.session.project.general.material_mode == mode, t, 42.0, 29.0).clicked() {
                            self.session.project.general.material_mode = mode;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if glass_pill_button(ui, None, "Sway", self.wind_enabled, t, 44.0, 29.0).clicked() {
                            self.wind_enabled = !self.wind_enabled;
                        }
                        if glass_pill_button(ui, None, "Grid", self.show_grid, t, 42.0, 29.0).clicked() {
                            self.show_grid = !self.show_grid;
                        }
                        if glass_pill_button(ui, None, "Seed", false, t, 46.0, 29.0).clicked() {
                            let s = self.session.randomize_seed();
                            self.sync_after_edit(false);
                            self.status_notice = format!("Randomized seed -> {s}");
                        }
                        if glass_pill_button(ui, None, "Redo", false, t, 44.0, 29.0).clicked() && self.session.redo() {
                            self.sync_after_edit(false);
                        }
                        if glass_pill_button(ui, None, "Undo", false, t, 44.0, 29.0).clicked() && self.session.undo() {
                            self.sync_after_edit(false);
                        }
                    });
                });
            });

        // Interactive 3D Orbit / Pan / Zoom capture area
        let interact_rect = Rect::from_min_max(Pos2::new(stage_rect.left(), stage_rect.top() + 44.0), Pos2::new(stage_rect.right(), stage_rect.bottom() - 48.0));
        if !modal_open {
            egui::Area::new(Id::new("qw_orbit_hit"))
                .fixed_pos(interact_rect.min)
                .order(Order::Middle)
                .show(ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(interact_rect.size(), Sense::click_and_drag());
                    if resp.dragged_by(egui::PointerButton::Primary) {
                        let d = resp.drag_delta();
                        self.camera.yaw -= d.x * 0.0085;
                        self.camera.pitch = (self.camera.pitch + d.y * 0.0075).clamp(-1.48, 1.52);
                    }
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
                        .font(FontId::monospace(11.8))
                        .color(t.accent_text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(14.0);
                        ui.label(egui::RichText::new(&self.status_notice).size(11.8).color(t.muted));
                    });
                });
            });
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

                // 5-tab rounded segmented strip
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let tw = (inner.width() - 16.0) / 5.0;
                    for (lbl, tab) in [
                        ("Tree", TabKind::Tree),
                        ("Trunk", TabKind::Trunk),
                        ("Branch", TabKind::Branch),
                        ("Leaf", TabKind::Leaf),
                        ("Mesh", TabKind::Mesh),
                    ] {
                        if glass_pill_button(ui, None, lbl, self.active_tab == tab, t, tw, 30.0).clicked() {
                            self.active_tab = tab;
                        }
                    }
                });
                ui.add_space(6.0);

                // Fixed semantic green pill badge when viewing an exact 1:1 Tree It sample
                if let Some(ref sample_path) = self.session.exact_sample_path.clone() {
                    let (br, _) = ui.allocate_exact_size(Vec2::new(inner.width(), 46.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(br, CornerRadius::same(12), Color32::from_rgba_unmultiplied(t.ok.r(), t.ok.g(), t.ok.b(), 26));
                    p.rect_stroke(br, CornerRadius::same(12), Stroke::new(1.0_f32, t.ok), StrokeKind::Inside);
                    let fname = sample_path.file_name().and_then(|s| s.to_str()).unwrap_or("sample.tre");
                    p.text(Pos2::new(br.left() + 12.0, br.top() + 14.0), Align2::LEFT_CENTER, "1:1 EXACT TREE IT SAMPLE", semibold_font(11.2), t.ok);
                    p.text(
                        Pos2::new(br.left() + 12.0, br.top() + 31.0),
                        Align2::LEFT_CENTER,
                        format!("{fname} · {} us load (drag sliders for live edit)", self.last_op_us),
                        FontId::proportional(11.5),
                        t.fg,
                    );
                    ui.add_space(6.0);
                }

                let mut changed = false;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    match self.active_tab {
                        TabKind::Tree => changed |= self.draw_tab_tree(ui),
                        TabKind::Trunk => changed |= self.draw_tab_trunk(ui),
                        TabKind::Branch => changed |= self.draw_tab_branch(ui),
                        TabKind::Leaf => changed |= self.draw_tab_leaf(ui),
                        TabKind::Mesh => changed |= self.draw_tab_mesh(ui),
                    }
                });

                if changed {
                    self.session.mark_dirty();
                    self.sync_after_edit(false);
                }
            });
    }

    fn draw_tab_tree(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;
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
                ("Meshes", &mut g.show_meshes),
            ] {
                if glass_pill_button(ui, None, lbl, *flag, t, 76.0, 26.0).clicked() {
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
        let j = &mut self.session.project.joints;
        ch |= glass_slider(ui, "Joint Length", &mut j.length, 20.0, 250.0, 0, "%", t);
        ch |= glass_slider(ui, "Joint Radius", &mut j.radius_width, 20.0, 250.0, 0, "%", t);
        ch
    }

    fn draw_tab_trunk(&mut self, ui: &mut egui::Ui) -> bool {
        let t = self.theme;
        let mut ch = false;

        ui.horizontal_wrapped(|ui| {
            for i in 0..self.session.project.trunks.len() {
                let nm = self.session.project.trunks[i].name.clone();
                if glass_pill_button(ui, None, &nm, self.session.project.selected_trunk == i, t, 88.0, 26.0).clicked() {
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

        section_micro_header(ui, "Bark texture", t);
        let cur_tex = tr.texture.diffuse.as_deref().and_then(|p| std::path::Path::new(p).file_name()).and_then(|s| s.to_str()).unwrap_or("None");
        egui::ComboBox::from_id_salt("qw_bark_tex").selected_text(cur_tex).width(ui.available_width()).show_ui(ui, |ui| {
            if ui.selectable_label(tr.texture.diffuse.is_none(), "None (vertex color)").clicked() {
                tr.texture.diffuse = None;
                ch = true;
            }
            for tex_p in &self.bark_textures {
                let fname = std::path::Path::new(tex_p).file_name().and_then(|s| s.to_str()).unwrap_or(tex_p);
                if ui.selectable_label(tr.texture.diffuse.as_deref() == Some(tex_p.as_str()), fname).clicked() {
                    tr.texture.diffuse = Some(tex_p.clone());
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
                if glass_pill_button(ui, None, &nm, self.session.project.selected_branch == i, t, 86.0, 26.0).clicked() {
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
                if glass_pill_button(ui, None, &nm, self.session.project.selected_leaf == i, t, 86.0, 26.0).clicked() {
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

        section_micro_header(ui, "Leaf / needle texture", t);
        let cur_tex = lf.texture.diffuse.as_deref().and_then(|p| std::path::Path::new(p).file_name()).and_then(|s| s.to_str()).unwrap_or("None");
        egui::ComboBox::from_id_salt("qw_leaf_tex").selected_text(cur_tex).width(ui.available_width()).show_ui(ui, |ui| {
            if ui.selectable_label(lf.texture.diffuse.is_none(), "None (solid tint)").clicked() {
                lf.texture.diffuse = None;
                ch = true;
            }
            for tex_p in &self.leaf_textures {
                let fname = std::path::Path::new(tex_p).file_name().and_then(|s| s.to_str()).unwrap_or(tex_p);
                if ui.selectable_label(lf.texture.diffuse.as_deref() == Some(tex_p.as_str()), fname).clicked() {
                    lf.texture.diffuse = Some(tex_p.clone());
                    ch = true;
                }
            }
        });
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
            for (lbl, prim) in [
                ("Sphere", PrimitiveType::Sphere),
                ("Box", PrimitiveType::Box),
                ("Cylinder", PrimitiveType::Cylinder),
                ("Cone", PrimitiveType::Cone),
                ("Custom OBJ", PrimitiveType::CustomObj),
            ] {
                if glass_pill_button(ui, None, lbl, m.primitive == prim, t, 76.0, 26.0).clicked() {
                    m.primitive = prim;
                    ch = true;
                }
            }
        });
        ch
    }

    fn draw_samples_page(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, content_rect: Rect) {
        let t = self.theme;
        glass.push(content_rect, 18.0, GlassCorner::Squircle, GlassKind::Card, u32_to_f32(t.panel_u32), 0.46, 0.0, 0.0, 0.0);
        let inner = content_rect.shrink2(Vec2::new(18.0, 16.0));

        let mut load_target: Option<String> = None;
        egui::Area::new(Id::new("qw_samples_area"))
            .fixed_pos(inner.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());

                let cached_cnt = self
                    .sample_entries
                    .iter()
                    .filter(|v| v.get("exact_1to1_cached").and_then(|b| b.as_bool()).unwrap_or(false))
                    .count();

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Tree It CC-BY samples").font(semibold_font(15.5)).color(t.fg));
                    let (br, _) = ui.allocate_exact_size(Vec2::new(152.0, 24.0), Sense::hover());
                    let bc = if cached_cnt == self.sample_entries.len() && cached_cnt > 0 { t.ok } else { t.warn };
                    ui.painter().rect_filled(br, CornerRadius::same(12), Color32::from_rgba_unmultiplied(bc.r(), bc.g(), bc.b(), 28));
                    ui.painter().rect_stroke(br, CornerRadius::same(12), Stroke::new(1.0_f32, bc), StrokeKind::Inside);
                    ui.painter().text(br.center(), Align2::CENTER_CENTER, format!("{cached_cnt}/{} · 1:1 EXACT", self.sample_entries.len()), semibold_font(11.2), bc);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.sample_filter).hint_text("Filter samples...").desired_width(220.0));
                    });
                });
                ui.add_space(8.0);

                let mut cats: Vec<String> = vec!["All".into()];
                for e in &self.sample_entries {
                    if let Some(c) = e.get("category").and_then(|v| v.as_str()) {
                        if !cats.iter().any(|x| x == c) {
                            cats.push(c.to_string());
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    for c in &cats {
                        if glass_pill_button(ui, None, c, &self.sample_category == c, t, 54.0, 25.0).clicked() {
                            self.sample_category = c.clone();
                        }
                    }
                });
                ui.add_space(10.0);

                let q = self.sample_filter.to_ascii_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let avail_w = ui.available_width().max(520.0);
                    let cols = ((avail_w / 248.0).floor() as usize).max(2);
                    let card_w = ((avail_w - (cols as f32 - 1.0) * 10.0 - 10.0) / cols as f32).max(200.0);
                    egui::Grid::new("qw_samples_grid").num_columns(cols).spacing([10.0, 10.0]).show(ui, |ui| {
                        let mut shown = 0usize;
                        for entry in &self.sample_entries {
                            let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let cat = entry.get("category").and_then(|v| v.as_str()).unwrap_or("");
                            let path = entry.get("path").and_then(|v| v.as_str()).unwrap_or("");
                            let exact = entry.get("exact_1to1_cached").and_then(|v| v.as_bool()).unwrap_or(false);
                            let tex_n = entry.get("textures").and_then(|v| v.as_u64()).unwrap_or(0);

                            if self.sample_category != "All" && self.sample_category != cat {
                                continue;
                            }
                            if !q.is_empty() && !name.to_ascii_lowercase().contains(&q) && !cat.to_ascii_lowercase().contains(&q) {
                                continue;
                            }

                            let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 72.0), Sense::click());
                            let p = ui.painter();
                            let bg = if t.solid {
                                t.raised
                            } else if t.is_dark {
                                if resp.hovered() {
                                    Color32::from_rgba_unmultiplied(28, 36, 50, 175)
                                } else {
                                    Color32::from_rgba_unmultiplied(14, 18, 26, 138)
                                }
                            } else if resp.hovered() {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 215)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 145)
                            };
                            p.rect_filled(r, CornerRadius::same(14), bg);
                            p.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0_f32, if resp.hovered() { t.accent } else { soft_border(t) }), StrokeKind::Inside);

                            p.text(Pos2::new(r.left() + 14.0, r.top() + 20.0), Align2::LEFT_CENTER, name, semibold_font(13.8), t.fg);
                            p.text(Pos2::new(r.left() + 14.0, r.top() + 40.0), Align2::LEFT_CENTER, format!("{cat} · {tex_n} textures"), FontId::proportional(11.8), t.muted);

                            let bc = if exact { t.ok } else { t.warn };
                            p.circle_filled(Pos2::new(r.left() + 18.0, r.bottom() - 14.0), 3.2, bc);
                            p.text(
                                Pos2::new(r.left() + 26.0, r.bottom() - 14.0),
                                Align2::LEFT_CENTER,
                                if exact { "1:1 Exact cached" } else { "Procedural" },
                                semibold_font(11.0),
                                bc,
                            );

                            if resp.clicked() {
                                load_target = Some(path.to_string());
                            }
                            shown += 1;
                            if shown % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });

        if let Some(target_path) = load_target {
            match self.session.open_any(&target_path) {
                Ok(v) => {
                    let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("loaded");
                    self.last_op_us = self.session.mesh.stats.build_time_us.max(1);
                    self.mesh_arc = Arc::new(self.session.mesh.clone());
                    self.mesh_revision = self.mesh_revision.wrapping_add(1).max(1);
                    self.camera.frame_bbox(self.session.mesh.bbox, CameraPreset::Perspective);
                    self.route = StudioRoute::Viewport;
                    self.status_notice = format!("Loaded {} ({mode}) in {} us", self.session.project.name, self.last_op_us);
                }
                Err(e) => self.status_notice = format!("Failed loading sample: {e}"),
            }
        }
    }

    fn draw_presets_page(&mut self, ctx: &egui::Context, glass: &mut GlassQueue, content_rect: Rect) {
        let t = self.theme;
        glass.push(content_rect, 18.0, GlassCorner::Squircle, GlassKind::Card, u32_to_f32(t.panel_u32), 0.46, 0.0, 0.0, 0.0);
        let inner = content_rect.shrink2(Vec2::new(18.0, 16.0));
        let mut picked: Option<&'static str> = None;

        egui::Area::new(Id::new("qw_presets_area"))
            .fixed_pos(inner.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.set_min_size(inner.size());
                ui.set_max_size(inner.size());
                ui.label(egui::RichText::new("Built-in procedural species presets (sub-millisecond generation)").font(semibold_font(15.0)).color(t.fg));
                ui.add_space(12.0);

                let avail_w = ui.available_width().max(520.0);
                let cols = 3usize;
                let cw = (avail_w - 20.0) / 3.0;
                egui::Grid::new("qw_presets_grid").num_columns(cols).spacing([10.0, 10.0]).show(ui, |ui| {
                    for (i, &name) in PRESET_NAMES.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, 66.0), Sense::click());
                        let p = ui.painter();
                        p.rect_filled(r, CornerRadius::same(14), if resp.hovered() { soft_fill(t, 28, 210) } else { soft_fill(t, 12, 130) });
                        p.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0_f32, if resp.hovered() { t.accent } else { soft_border(t) }), StrokeKind::Inside);
                        p.text(Pos2::new(r.left() + 16.0, r.top() + 24.0), Align2::LEFT_CENTER, name, semibold_font(14.5), t.fg);
                        p.text(Pos2::new(r.left() + 16.0, r.top() + 44.0), Align2::LEFT_CENTER, "Live parametric preset · <1 ms", FontId::proportional(11.5), t.muted);
                        if resp.clicked() {
                            picked = Some(name);
                        }
                        if i % cols == cols - 1 {
                            ui.end_row();
                        }
                    }
                });
            });

        if let Some(name) = picked {
            if self.session.load_preset(name).is_ok() {
                self.sync_after_edit(true);
                self.route = StudioRoute::Viewport;
                self.status_notice = format!("Loaded preset '{name}' in {} us", self.last_op_us);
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
            ActiveModal::ExportTools => (440.0, 396.0),
            ActiveModal::None => return,
        };
        let modal_rect = Rect::from_center_size(screen_rect.center(), Vec2::new(mw.min(screen_rect.width() - 40.0), mh.min(screen_rect.height() - 40.0)));

        // GPU Live-Framebuffer Modal Refraction Pass on `Order::Foreground` (refracts the REAL live dashboard + 3D tree behind!)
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

        // Modal Foreground Ink & Interactive Controls on `Order::Tooltip` (guaranteed above the modal glass pass!)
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
                            ui.label(egui::RichText::new("Export & studio tools").font(semibold_font(18.5)).color(t.fg));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if glass_pill_button(ui, None, "Close", false, t, 64.0, 28.0).clicked() {
                                    self.active_modal = ActiveModal::None;
                                }
                            });
                        });
                        ui.add_space(10.0);
                        section_micro_header(ui, "3D mesh export", t);
                        ui.horizontal(|ui| {
                            let w3 = (inner.width() - 16.0) / 3.0;
                            if glass_primary_button(ui, None, "Export OBJ", t, w3, 34.0).clicked() {
                                self.export_quick("obj");
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Export FBX", false, t, w3, 34.0).clicked() {
                                self.export_quick("fbx");
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Export GLB", false, t, w3, 34.0).clicked() {
                                self.export_quick("glb");
                                self.active_modal = ActiveModal::None;
                            }
                        });
                        ui.add_space(6.0);
                        section_micro_header(ui, "Generators & maps", t);
                        ui.horizontal_wrapped(|ui| {
                            let w2 = (inner.width() - 8.0) * 0.5;
                            if glass_pill_button(ui, None, "Render To Texture PNG", false, t, w2, 32.0).clicked() {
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
                            if glass_pill_button(ui, None, "Bake Vertex AO", self.session.project.ao.baked, t, w2, 32.0).clicked() {
                                let us = self.session.calculate_ao(Some(16), Some(68.0), Some(1.5));
                                self.sync_after_edit(false);
                                self.status_notice = format!("Baked Vertex AO in {us} us");
                            }
                            if glass_pill_button(ui, None, "Generate LOD0..LOD3", false, t, w2, 32.0).clicked() {
                                let out_dir = Self::default_export_dir().join("lods");
                                let _ = std::fs::create_dir_all(&out_dir);
                                let lods = generate_lods(&self.session.project);
                                let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
                                for (tag, m) in &lods {
                                    let _ = tree_core::export::export_mesh(m, &self.session.project.export, &out_dir.join(format!("{safe}_{tag}.obj")), Some("obj"));
                                }
                                self.status_notice = format!("Exported {} LODs", lods.len());
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Generate Imposter", false, t, w2, 32.0).clicked() {
                                let out_dir = Self::default_export_dir().join("imposter");
                                let _ = std::fs::create_dir_all(&out_dir);
                                let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
                                let tex_p = out_dir.join(format!("{safe}_imposter.png"));
                                let _ = self.session.render_to_file(&tex_p, &RenderOptions { width: 512, height: 512, camera: CameraPreset::Front, ..RenderOptions::default() });
                                let imp = build_imposter_mesh(&self.session.mesh, &self.session.project.imposter, Some(tex_p.to_string_lossy().into_owned()));
                                let _ = tree_core::export::export_mesh(&imp, &self.session.project.export, &out_dir.join(format!("{safe}_imposter.obj")), Some("obj"));
                                self.status_notice = "Generated cross-plane Imposter".into();
                                self.active_modal = ActiveModal::None;
                            }
                            if glass_pill_button(ui, None, "Save .ntree.json", false, t, inner.width(), 30.0).clicked() {
                                let out_dir = Self::default_export_dir();
                                let _ = std::fs::create_dir_all(&out_dir);
                                let safe = self.session.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
                                let p = out_dir.join(format!("{safe}.ntree.json"));
                                if save_project_json(&self.session.project, &p).is_ok() {
                                    self.status_notice = format!("Saved {}", p.file_name().unwrap().to_string_lossy());
                                }
                                self.active_modal = ActiveModal::None;
                            }
                        });

                        ui.add_space(6.0);
                        section_micro_header(ui, "Studio sun lighting", t);
                        let l = &mut self.session.project.lighting;
                        glass_slider(ui, "Sun Azimuth", &mut l.sun_azimuth_deg, 0.0, 360.0, 0, "°", t);
                        glass_slider(ui, "Sun Elevation", &mut l.sun_elevation_deg, 5.0, 88.0, 0, "°", t);
                    }
                    ActiveModal::None => {}
                }
            });
    }
}

impl eframe::App for NyadesTreeLiquidApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.dwm_dirty {
            apply_win32_dwm_chrome(frame, self.theme);
            self.dwm_dirty = false;
        }
        if self.wind_enabled {
            ctx.request_repaint();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.active_modal != ActiveModal::None {
                self.active_modal = ActiveModal::None;
            } else if self.route != StudioRoute::Viewport {
                self.route = StudioRoute::Viewport;
            }
        }

        let screen = ctx.screen_rect();
        let pad = 12.0;
        let sidebar_w = 216.0;
        let header_h = 56.0;
        let inspector_w = 348.0;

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

        // 1) Paint full-window GPU Ambient Aurora + 3D Tree + Optical Liquid Glass Pass on Background Layer
        let bg_params = GlassFrameParams {
            theme: self.theme,
            camera: self.camera.clone(),
            material_mode: self.session.project.general.material_mode,
            lighting: self.session.project.lighting.clone(),
            show_3d_scene: self.route == StudioRoute::Viewport,
            show_grid: self.show_grid,
            wind_enabled: self.wind_enabled,
            time_sec: self.start_time.elapsed().as_secs_f32(),
            pointer_logical: pointer,
            window_focused: focused,
            stage_rect_logical: [stage_rect.left(), stage_rect.top() + 40.0, stage_rect.width(), (stage_rect.height() - 80.0).max(100.0)],
            elements: self.prev_glass_elements.clone(),
        };
        ctx.layer_painter(LayerId::new(Order::Background, Id::new("qw_glass_bg")))
            .add(make_bg_glass_callback(
                self.gl_renderer.clone(),
                self.mesh_arc.clone(),
                self.mesh_revision,
                bg_params,
                screen,
            ));

        // 2) Draw crisp straight-alpha foreground UI and record exact GlassElement geometry for GPU pass
        let mut glass_q = GlassQueue::default();
        self.draw_sidebar(ctx, &mut glass_q, sidebar_rect);
        self.draw_floating_header(ctx, &mut glass_q, header_rect);

        match self.route {
            StudioRoute::Viewport => {
                self.draw_viewport_stage(ctx, &mut glass_q, stage_rect);
                self.draw_inspector_card(ctx, &mut glass_q, inspector_rect);
            }
            StudioRoute::Samples => {
                self.draw_samples_page(ctx, &mut glass_q, full_content_rect);
            }
            StudioRoute::Presets => {
                self.draw_presets_page(ctx, &mut glass_q, full_content_rect);
            }
        }

        // Synchronize glass rects for next pass (triggers 1 clean repaint only if geometry changed -> 0% idle CPU!)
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

        // 3) Elevated Modal Sheet with LIVE Framebuffer Liquid Glass Refraction
        self.draw_elevated_modal(ctx, screen, pointer, focused);
    }
}

fn main() -> eframe::Result<()> {
    let launch = parse_launch_args();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Nyades Tree Studio")
            .with_inner_size([1380.0, 860.0])
            .with_min_inner_size([1080.0, 680.0])
            .with_decorations(false),
        depth_buffer: 24,
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        "Nyades Tree Studio",
        options,
        Box::new(move |cc| Ok(Box::new(NyadesTreeLiquidApp::new(cc, launch)))),
    )
}
