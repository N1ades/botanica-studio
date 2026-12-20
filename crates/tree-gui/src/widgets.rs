//! Quota Watch / Apple Liquid Glass UI widgets & Appearance Studio modal.
//! Registers floating optical glass rects into `GlassQueue` for GPU refraction/prism rendering,
//! while painting crisp straight-alpha foreground semantic ink directly on top.

use egui::epaint::{Mesh, Vertex as EguiVertex};
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use tree_core::curve::Curve;

use crate::glass_gl::{GlassCorner, GlassElement, GlassKind, MAX_GLASS_ELEMENTS};
use crate::theme::{
    contrast_ratio_u32, format_hex, hsv_to_rgb, ink_u32, parse_hex, rgb_to_hsv, u32_to_c32, u32_to_f32,
    AppThemeSettings, ResolvedTheme, ThemePreset, CURATED_SWATCHES, GLASS_PRESETS, UI_SCALE_STOPS,
};

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

#[allow(dead_code)]
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Collects floating Liquid Glass surface rects during layout for the GPU optical shader pass.
#[derive(Default)]
pub struct GlassQueue {
    pub elements: Vec<GlassElement>,
}

impl GlassQueue {
    pub fn push(
        &mut self,
        rect: Rect,
        radius: f32,
        corner: GlassCorner,
        kind: GlassKind,
        tint_rgb: [f32; 3],
        tint_strength: f32,
        hover: f32,
        pressed: f32,
        active: f32,
    ) {
        if self.elements.len() < MAX_GLASS_ELEMENTS && rect.width() > 2.0 && rect.height() > 2.0 {
            self.elements.push(GlassElement::from_egui_rect(
                rect,
                radius,
                corner,
                kind,
                tint_rgb,
                tint_strength,
                hover,
                pressed,
                active,
            ));
        }
    }
}

pub fn soft_border(t: ResolvedTheme) -> Color32 {
    if t.solid {
        t.edge
    } else if t.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    } else {
        Color32::from_rgba_unmultiplied(24, 32, 48, 36)
    }
}

pub fn soft_fill(t: ResolvedTheme, alpha_dark: u8, alpha_light: u8) -> Color32 {
    if t.solid {
        t.raised
    } else if t.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha_dark)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha_light)
    }
}

pub fn section_micro_header(ui: &mut Ui, text: &str, t: ResolvedTheme) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(semibold_font(11.0))
            .color(t.muted),
    );
    ui.add_space(2.0);
}

#[derive(Clone, Copy)]
pub enum SidebarIcon {
    Studio,
    Breed,
    Samples,
    Presets,
}

fn draw_sidebar_vector_icon(p: &egui::Painter, icon: SidebarIcon, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    match icon {
        SidebarIcon::Studio => {
            // Minimalist vector pine / studio wireframe
            p.line_segment([Pos2::new(c.x, c.y - 6.5), Pos2::new(c.x - 5.2, c.y + 2.5)], st);
            p.line_segment([Pos2::new(c.x, c.y - 6.5), Pos2::new(c.x + 5.2, c.y + 2.5)], st);
            p.line_segment([Pos2::new(c.x - 5.2, c.y + 2.5), Pos2::new(c.x + 5.2, c.y + 2.5)], st);
            p.line_segment([Pos2::new(c.x, c.y + 2.5), Pos2::new(c.x, c.y + 6.5)], st);
        }
        SidebarIcon::Breed => {
            // Crisp 3x3 evolutionary matrix dots
            for dy in [-4.0f32, 0.0, 4.0] {
                for dx in [-4.0f32, 0.0, 4.0] {
                    let r = if dx == 0.0 && dy == 0.0 { 1.9 } else { 1.3 };
                    p.circle_filled(Pos2::new(c.x + dx, c.y + dy), r, col);
                }
            }
        }
        SidebarIcon::Samples => {
            // Crisp 2x2 rounded micro-grid
            for (dx, dy) in [(-3.4, -3.4), (3.4, -3.4), (-3.4, 3.4), (3.4, 3.4)] {
                let r = Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(4.6));
                p.rect_stroke(r, CornerRadius::same(1), Stroke::new(1.3_f32, col), StrokeKind::Inside);
            }
        }
        SidebarIcon::Presets => {
            // Crisp 4-point spark / layers diamond
            p.line_segment([Pos2::new(c.x, c.y - 6.0), Pos2::new(c.x + 5.5, c.y)], st);
            p.line_segment([Pos2::new(c.x + 5.5, c.y), Pos2::new(c.x, c.y + 6.0)], st);
            p.line_segment([Pos2::new(c.x, c.y + 6.0), Pos2::new(c.x - 5.5, c.y)], st);
            p.line_segment([Pos2::new(c.x - 5.5, c.y), Pos2::new(c.x, c.y - 6.0)], st);
            p.circle_filled(c, 1.8, col);
        }
    }
}

/// Quota Watch floating sidebar navigation pill with crisp vector icon (strictly no side indicator bars).
pub fn glass_sidebar_item(
    ui: &mut Ui,
    glass: &mut GlassQueue,
    icon: SidebarIcon,
    label: &str,
    active: bool,
    dot_color: Option<Color32>,
    t: ResolvedTheme,
) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
    let hovered = if resp.hovered() { 1.0 } else { 0.0 };
    let pressed = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };

    if active {
        glass.push(
            rect,
            18.0,
            GlassCorner::Capsule,
            GlassKind::ActiveBlob,
            u32_to_f32(t.panel_u32),
            0.55,
            hovered,
            pressed,
            1.0,
        );
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if !active && resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(18), soft_fill(t, 16, 100));
        }
        draw_sidebar_vector_icon(p, icon, Pos2::new(rect.left() + 20.0, rect.center().y), if active { t.accent_text } else { t.muted });
        p.text(
            Pos2::new(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if active { semibold_font(13.5) } else { FontId::proportional(13.5) },
            if active { t.fg } else { t.muted },
        );
        if let Some(dc) = dot_color {
            p.circle_filled(Pos2::new(rect.right() - 14.0, rect.center().y), 3.5, dc);
        }
    }
    resp
}

/// Rounded Liquid Glass capsule button (registers into GPU glass pass when `register_glass == true`).
pub fn glass_pill_button(
    ui: &mut Ui,
    glass: Option<&mut GlassQueue>,
    label: &str,
    active: bool,
    t: ResolvedTheme,
    min_w: f32,
    height: f32,
) -> Response {
    let w = min_w.max(label.len() as f32 * 7.2 + 24.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let radius = (height * 0.5).round() as u8;
    let hovered = if resp.hovered() { 1.0 } else { 0.0 };
    let pressed = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };

    if let Some(gq) = glass {
        gq.push(
            rect,
            height * 0.5,
            GlassCorner::Capsule,
            if active { GlassKind::ActiveBlob } else { GlassKind::Button },
            u32_to_f32(t.panel_u32),
            if active { 0.62 } else { 0.42 },
            hovered,
            pressed,
            if active { 1.0 } else { 0.0 },
        );
    } else if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if active {
            if t.solid {
                t.accent_soft
            } else if t.is_dark {
                Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 44)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 215)
            }
        } else if resp.hovered() {
            soft_fill(t, 28, 175)
        } else {
            soft_fill(t, 14, 118)
        };
        let border = if active { t.accent } else if resp.hovered() { t.edge } else { soft_border(t) };
        p.rect_filled(rect, CornerRadius::same(radius), bg);
        p.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if active {
            // Subtle bottom accent catchlight underline (Quota Watch segmented active mark!)
            let ul_w = (rect.width() * 0.36).clamp(16.0, 34.0);
            p.line_segment(
                [Pos2::new(rect.center().x - ul_w * 0.5, rect.bottom() - 2.0), Pos2::new(rect.center().x + ul_w * 0.5, rect.bottom() - 2.0)],
                Stroke::new(2.0_f32, t.accent),
            );
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            if active { semibold_font(12.8) } else { FontId::proportional(12.8) },
            t.fg,
        );
    }
    resp
}

/// Quota Watch luminous jewel-tinted Primary CTA pill (`Done`, `Export OBJ`).
pub fn glass_primary_button(
    ui: &mut Ui,
    glass: Option<&mut GlassQueue>,
    label: &str,
    t: ResolvedTheme,
    min_w: f32,
    height: f32,
) -> Response {
    let w = min_w.max(label.len() as f32 * 7.6 + 28.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let radius = (height * 0.5).round() as u8;
    let hovered = if resp.hovered() { 1.0 } else { 0.0 };
    let pressed = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };

    if let Some(gq) = glass {
        gq.push(
            rect,
            height * 0.5,
            GlassCorner::Capsule,
            GlassKind::PrimaryBtn,
            u32_to_f32(t.accent_u32),
            0.90,
            hovered,
            pressed,
            1.0,
        );
    } else if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            Color32::from_rgb(
                t.accent.r().saturating_add(14),
                t.accent.g().saturating_add(14),
                t.accent.b().saturating_add(14),
            )
        } else {
            t.accent
        };
        p.rect_filled(rect, CornerRadius::same(radius), fill);
        let rim = Color32::from_rgba_unmultiplied(255, 255, 255, if t.is_dark { 120 } else { 150 });
        p.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, rim), StrokeKind::Inside);
    }

    if ui.is_rect_visible(rect) {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            semibold_font(13.0),
            t.on_accent,
        );
    }
    resp
}

/// Quota Watch sleek Liquid Glass thin-track slider with glowing circular crystal jewel thumb.
pub fn glass_slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    decimals: usize,
    suffix: &str,
    t: ResolvedTheme,
) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click_and_drag());
    let mut changed = false;

    let track_l = rect.left() + 8.0;
    let track_r = rect.right() - 8.0;
    let track_y = rect.bottom() - 9.0;

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let norm = ((pos.x - track_l) / (track_r - track_l).max(1.0)).clamp(0.0, 1.0);
            let next = min + norm * (max - min);
            let next = if decimals == 0 { next.round() } else { next };
            if (next - *value).abs() > 1e-5 {
                *value = next;
                changed = true;
            }
        }
    }

    if resp.has_focus() {
        let step = if decimals == 0 { 1.0 } else { (max - min) / 100.0 };
        ui.input(|inp| {
            if inp.key_pressed(egui::Key::ArrowRight) {
                *value = (*value + step).clamp(min, max);
                changed = true;
            } else if inp.key_pressed(egui::Key::ArrowLeft) {
                *value = (*value - step).clamp(min, max);
                changed = true;
            } else if inp.key_pressed(egui::Key::Home) {
                *value = min;
                changed = true;
            } else if inp.key_pressed(egui::Key::End) {
                *value = max;
                changed = true;
            }
        });
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let norm = ((*value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
        let thumb_x = track_l + (track_r - track_l) * norm;

        // Top label + right tabular readout
        p.text(
            Pos2::new(rect.left() + 2.0, rect.top() + 9.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            t.fg,
        );
        let val_txt = format!("{:.*}{}", decimals, *value, suffix);
        p.text(
            Pos2::new(rect.right() - 2.0, rect.top() + 9.0),
            Align2::RIGHT_CENTER,
            val_txt,
            FontId::monospace(12.2),
            t.accent_text,
        );

        // Recessed 5px capsule track
        let track_rect = Rect::from_min_max(Pos2::new(track_l, track_y - 2.5), Pos2::new(track_r, track_y + 2.5));
        let groove = if t.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 32)
        } else {
            Color32::from_rgba_unmultiplied(20, 28, 44, 34)
        };
        p.rect_filled(track_rect, CornerRadius::same(3), groove);

        // Active accent fill
        if thumb_x > track_l + 1.0 {
            let fill_rect = Rect::from_min_max(Pos2::new(track_l, track_y - 2.5), Pos2::new(thumb_x, track_y + 2.5));
            p.rect_filled(fill_rect, CornerRadius::same(3), t.accent);
        }

        // Luminous circular crystal thumb
        let center = Pos2::new(thumb_x, track_y);
        let r = if resp.hovered() || resp.dragged() { 7.8 } else { 6.8 };
        if resp.hovered() || resp.dragged() {
            p.circle_filled(center, r + 3.5, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 52));
        }
        p.circle_filled(center, r, Color32::from_rgb(248, 250, 255));
        p.circle_stroke(center, r, Stroke::new(1.8_f32, t.accent));
    }
    changed
}

/// Quota Watch iOS/macOS rounded pill toggle switch (`42 × 22px`).
pub fn glass_toggle(ui: &mut Ui, on: &mut bool, t: ResolvedTheme) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 22.0), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if *on {
            t.accent
        } else if t.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 34)
        } else {
            Color32::from_rgba_unmultiplied(20, 28, 44, 38)
        };
        p.rect_filled(rect, CornerRadius::same(11), bg);
        p.rect_stroke(rect, CornerRadius::same(11), Stroke::new(1.0_f32, if *on { t.accent } else { soft_border(t) }), StrokeKind::Inside);

        let knob_x = if *on { rect.right() - 11.0 } else { rect.left() + 11.0 };
        let center = Pos2::new(knob_x, rect.center().y);
        p.circle_filled(center, 8.2, Color32::WHITE);
        p.circle_stroke(center, 8.2, Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 35)));
    }
    changed
}

/// Smooth full-spectrum rainbow horizontal bar painted with vertex-colored `egui::Mesh`.
fn paint_rainbow_bar(ui: &Ui, rect: Rect) {
    let mut mesh = Mesh::default();
    let stops = 24usize;
    for i in 0..=stops {
        let frac = i as f32 / stops as f32;
        let x = rect.left() + rect.width() * frac;
        let rgb = hsv_to_rgb(frac * 360.0, 0.92, 0.98);
        let col = u32_to_c32(rgb, 255);
        mesh.vertices.push(EguiVertex { pos: Pos2::new(x, rect.top()), uv: egui::epaint::WHITE_UV, color: col });
        mesh.vertices.push(EguiVertex { pos: Pos2::new(x, rect.bottom()), uv: egui::epaint::WHITE_UV, color: col });
        if i > 0 {
            let b = (i * 2) as u32;
            mesh.indices.extend_from_slice(&[b - 2, b - 1, b, b - 1, b + 1, b]);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Quota Watch rainbow Accent Hue slider (`-180..=180 deg`).
pub fn glass_rainbow_hue_slider(ui: &mut Ui, deg: &mut i16, t: ResolvedTheme) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click_and_drag());
    let mut changed = false;

    let bar = Rect::from_min_max(Pos2::new(rect.left() + 6.0, rect.center().y - 5.0), Pos2::new(rect.right() - 6.0, rect.center().y + 5.0));
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
            let next = ((frac * 360.0) - 180.0).round() as i16;
            if next != *deg {
                *deg = next;
                changed = true;
            }
        }
    }
    if ui.is_rect_visible(rect) {
        paint_rainbow_bar(ui, bar);
        ui.painter().rect_stroke(bar, CornerRadius::same(5), Stroke::new(1.0_f32, soft_border(t)), StrokeKind::Inside);
        let frac = ((*deg as f32 + 180.0) / 360.0).clamp(0.0, 1.0);
        let cx = bar.left() + bar.width() * frac;
        let c = Pos2::new(cx, rect.center().y);
        ui.painter().circle_filled(c, 8.5, Color32::WHITE);
        ui.painter().circle_filled(c, 5.5, t.accent);
        ui.painter().circle_stroke(c, 8.5, Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 90)));
    }
    changed
}

/// Interactive rounded Liquid Glass 2D Curvature Editor widget with 1-click shape presets.
pub fn glass_curve_editor(ui: &mut Ui, id_salt: &str, title: &str, curve: &mut Curve, t: ResolvedTheme) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(12.2).color(t.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if glass_pill_button(ui, None, if curve.inverted { "Inverted" } else { "Flip" }, curve.inverted, t, 46.0, 20.0).clicked() {
                curve.invert();
                changed = true;
            }
        });
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let pw = ((ui.available_width() - 12.0) / 4.0).max(40.0);
        if glass_pill_button(ui, None, "Linear", false, t, pw, 20.0).clicked() {
            curve.points = vec![[0.0, 1.0], [1.0, 0.25]];
            curve.inverted = false;
            changed = true;
        }
        if glass_pill_button(ui, None, "Cone", false, t, pw, 20.0).clicked() {
            curve.points = vec![[0.0, 1.0], [0.55, 0.52], [1.0, 0.08]];
            curve.inverted = false;
            changed = true;
        }
        if glass_pill_button(ui, None, "Bell", false, t, pw, 20.0).clicked() {
            curve.points = vec![[0.0, 0.15], [0.35, 0.95], [0.70, 0.85], [1.0, 0.15]];
            curve.inverted = false;
            changed = true;
        }
        if glass_pill_button(ui, None, "S-Curve", false, t, pw, 20.0).clicked() {
            curve.points = vec![[0.0, 0.15], [0.32, 0.25], [0.68, 0.85], [1.0, 0.95]];
            curve.inverted = false;
            changed = true;
        }
    });

    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 66.0), Sense::click_and_drag());
    let drag_id = ui.make_persistent_id((id_salt, "active_pt"));
    let mut active_pt: Option<usize> = ui.data(|d| d.get_temp(drag_id));

    let pad = 6.0;
    let inner = rect.shrink(pad);
    let to_screen = |pt: [f32; 2]| -> Pos2 {
        Pos2::new(
            inner.left() + pt[0].clamp(0.0, 1.0) * inner.width(),
            inner.bottom() - pt[1].clamp(0.0, 1.0) * inner.height(),
        )
    };
    let from_screen = |pos: Pos2| -> [f32; 2] {
        [
            ((pos.x - inner.left()) / inner.width().max(1.0)).clamp(0.0, 1.0),
            ((inner.bottom() - pos.y) / inner.height().max(1.0)).clamp(0.0, 1.0),
        ]
    };

    if resp.drag_started() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let mut best: Option<(usize, f32)> = None;
            for (i, &pt) in curve.points.iter().enumerate() {
                let d = to_screen(pt).distance(pos);
                if d < 12.0 && best.map(|b| d < b.1).unwrap_or(true) {
                    best = Some((i, d));
                }
            }
            if let Some((idx, _)) = best {
                active_pt = Some(idx);
            } else if resp.clicked() && curve.points.len() < 10 {
                let np = from_screen(pos);
                curve.points.push(np);
                curve.points.sort_by(|a, b| a[0].total_cmp(&b[0]));
                changed = true;
            }
        }
    }
    if resp.secondary_clicked() && curve.points.len() > 2 {
        if let Some(pos) = resp.interact_pointer_pos() {
            if let Some((idx, _)) = curve
                .points
                .iter()
                .enumerate()
                .skip(1)
                .take(curve.points.len().saturating_sub(2))
                .map(|(i, &pt)| (i, to_screen(pt).distance(pos)))
                .find(|(_, d)| *d < 12.0)
            {
                curve.points.remove(idx);
                changed = true;
            }
        }
    }
    if resp.dragged() {
        if let (Some(idx), Some(pos)) = (active_pt, resp.interact_pointer_pos()) {
            if idx < curve.points.len() {
                let mut np = from_screen(pos);
                if idx == 0 {
                    np[0] = 0.0;
                } else if idx == curve.points.len() - 1 {
                    np[0] = 1.0;
                } else {
                    let lo = curve.points[idx - 1][0] + 0.02;
                    let hi = curve.points[idx + 1][0] - 0.02;
                    np[0] = np[0].clamp(lo, hi);
                }
                curve.points[idx] = np;
                changed = true;
            }
        }
    }
    if resp.drag_stopped() {
        active_pt = None;
    }
    ui.data_mut(|d| {
        if let Some(i) = active_pt { d.insert_temp(drag_id, i); } else { d.remove_temp::<usize>(drag_id); }
    });

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if t.is_dark { Color32::from_rgba_unmultiplied(10, 12, 18, 120) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 130) };
        p.rect_filled(rect, CornerRadius::same(12), bg);

        let grid_col = if t.is_dark { Color32::from_rgba_unmultiplied(255, 255, 255, 18) } else { Color32::from_rgba_unmultiplied(20, 30, 46, 22) };
        for q in 1..4 {
            let fx = inner.left() + inner.width() * (q as f32 * 0.25);
            let fy = inner.top() + inner.height() * (q as f32 * 0.25);
            p.line_segment([Pos2::new(fx, inner.top()), Pos2::new(fx, inner.bottom())], Stroke::new(1.0_f32, grid_col));
            p.line_segment([Pos2::new(inner.left(), fy), Pos2::new(inner.right(), fy)], Stroke::new(1.0_f32, grid_col));
        }

        let steps = 40;
        let mut pts = Vec::with_capacity(steps + 1);
        for s in 0..=steps {
            let x = s as f32 / steps as f32;
            pts.push(to_screen([x, curve.sample(x)]));
        }
        p.add(egui::Shape::line(pts, Stroke::new(2.2_f32, t.accent)));

        for &pt in &curve.points {
            let y_disp = if curve.inverted { 1.0 - pt[1] } else { pt[1] };
            let c = to_screen([pt[0], y_disp]);
            p.circle_filled(c, 4.5, Color32::WHITE);
            p.circle_stroke(c, 4.5, Stroke::new(1.8_f32, t.accent));
        }
        p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0_f32, if resp.hovered() { t.accent } else { soft_border(t) }), StrokeKind::Inside);
    }
    changed
}

/// 1-to-1 Quota Watch Appearance Studio Modal (`760 × 520px`, 2-column Palette + Apple Liquid Glass Optics).
/// Returns `(settings_changed, should_close)`.
pub fn render_appearance_studio(
    ui: &mut Ui,
    settings: &mut AppThemeSettings,
    t: ResolvedTheme,
    selected_slot: &mut usize,
    hex_buf: &mut String,
) -> (bool, bool) {
    let mut changed = false;
    let mut close = false;

    // Header row
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                egui::RichText::new(format!("Appearance  ·  {}", settings.preset.label()))
                    .font(semibold_font(19.0))
                    .color(t.fg),
            );
            ui.label(
                egui::RichText::new("Apple Liquid Glass refraction, Cauchy RGB prism dispersion, blur, and visual palette studio")
                    .size(12.2)
                    .color(t.muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            if xresp.hovered() {
                ui.painter().circle_filled(xr.center(), 14.0, soft_fill(t, 28, 170));
            }
            let c = xr.center();
            ui.painter().line_segment([Pos2::new(c.x - 5.0, c.y - 5.0), Pos2::new(c.x + 5.0, c.y + 5.0)], Stroke::new(1.5_f32, t.fg));
            ui.painter().line_segment([Pos2::new(c.x + 5.0, c.y - 5.0), Pos2::new(c.x - 5.0, c.y + 5.0)], Stroke::new(1.5_f32, t.fg));
            if xresp.clicked() {
                close = true;
            }
        });
    });

    ui.add_space(10.0);

    // 2-Column Studio Body with generous 26px center gutter so UI Scale pills never touch right-column toggles
    let col_gap = 26.0;
    let col_w = (ui.available_width() - col_gap) * 0.5;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = col_gap;

        // ── LEFT COLUMN ──
        ui.allocate_ui_with_layout(Vec2::new(col_w, 424.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 7.0);

            ui.label(egui::RichText::new("THEME PRESET").font(semibold_font(11.0)).color(t.muted));

            let cw = (col_w - 16.0) / 3.0;
            egui::Grid::new("qw_preset_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                for (idx, &preset) in ThemePreset::PRESET_SIX.iter().enumerate() {
                    let active = settings.preset == preset;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(cw, 30.0), Sense::click());
                    let p = ui.painter();
                    let bg = if active {
                        if t.is_dark { Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 36) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 225) }
                    } else if resp.hovered() {
                        soft_fill(t, 24, 175)
                    } else {
                        soft_fill(t, 12, 120)
                    };
                    p.rect_filled(rect, CornerRadius::same(15), bg);
                    p.rect_stroke(rect, CornerRadius::same(15), Stroke::new(1.0_f32, if active { t.accent } else { soft_border(t) }), StrokeKind::Inside);

                    let cols3 = preset.base_u32(&settings.custom);
                    let sx = rect.left() + 10.0;
                    let sy = rect.center().y - 6.0;
                    for (k, c32) in [cols3[0], cols3[3], cols3[2]].iter().enumerate() {
                        let sr = Rect::from_min_size(Pos2::new(sx + k as f32 * 4.5, sy), Vec2::new(4.0, 12.0));
                        p.rect_filled(sr, CornerRadius::same(1), u32_to_c32(*c32, 255));
                    }
                    p.text(
                        Pos2::new(sx + 20.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        preset.label(),
                        if active { semibold_font(12.5) } else { FontId::proportional(12.5) },
                        t.fg,
                    );
                    if resp.clicked() {
                        settings.preset = preset;
                        settings.hue_shift_deg = 0;
                        *hex_buf = format_hex(settings.custom_slot_u32(*selected_slot));
                        changed = true;
                    }
                    if idx % 3 == 2 {
                        ui.end_row();
                    }
                }
            });

            ui.horizontal(|ui| {
                let hw = (col_w - 8.0) * 0.5;
                if glass_pill_button(ui, None, "Custom", settings.preset == ThemePreset::Custom, t, hw, 30.0).clicked() {
                    settings.preset = ThemePreset::Custom;
                    *hex_buf = format_hex(settings.custom_slot_u32(*selected_slot));
                    changed = true;
                }
                if glass_pill_button(ui, None, "Copy preset -> Custom", false, t, hw, 30.0).clicked() {
                    settings.copy_preset_to_custom();
                    *hex_buf = format_hex(settings.custom_slot_u32(*selected_slot));
                    changed = true;
                }
            });

            ui.horizontal(|ui| {
                let sw = (col_w - 24.0) / 4.0;
                for (slot, name) in [(0usize, "BG"), (1, "Panel"), (2, "Text"), (3, "Accent")] {
                    let active = *selected_slot == slot;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(sw, 28.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(rect, CornerRadius::same(14), if active { soft_fill(t, 28, 210) } else { soft_fill(t, 10, 115) });
                    p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0_f32, if active { t.accent } else { soft_border(t) }), StrokeKind::Inside);
                    let dot_c = u32_to_c32(settings.custom_slot_u32(slot), 255);
                    p.circle_filled(Pos2::new(rect.left() + 12.0, rect.center().y), 4.5, dot_c);
                    p.circle_stroke(Pos2::new(rect.left() + 12.0, rect.center().y), 4.5, Stroke::new(0.8_f32, soft_border(t)));
                    p.text(Pos2::new(rect.left() + 22.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.2), t.fg);
                    if resp.clicked() {
                        *selected_slot = slot;
                        *hex_buf = format_hex(settings.custom_slot_u32(slot));
                    }
                }
            });

            let cur_rgb = settings.custom_slot_u32(*selected_slot);
            let (mut h_deg, mut sat, mut val) = rgb_to_hsv(cur_rgb);
            let (sv_rect, sv_resp) = ui.allocate_exact_size(Vec2::new(col_w, 108.0), Sense::click_and_drag());
            if sv_resp.dragged() || sv_resp.clicked() {
                if let Some(pos) = sv_resp.interact_pointer_pos() {
                    sat = ((pos.x - sv_rect.left()) / sv_rect.width().max(1.0)).clamp(0.0, 1.0);
                    val = (1.0 - (pos.y - sv_rect.top()) / sv_rect.height().max(1.0)).clamp(0.0, 1.0);
                    let next_rgb = hsv_to_rgb(h_deg, sat, val);
                    settings.set_custom_slot(*selected_slot, next_rgb);
                    *hex_buf = format_hex(next_rgb);
                    changed = true;
                }
            }
            if ui.is_rect_visible(sv_rect) {
                let mut mesh = Mesh::default();
                let gx = 12usize;
                let gy = 8usize;
                for iy in 0..=gy {
                    let v = 1.0 - iy as f32 / gy as f32;
                    let y = sv_rect.top() + sv_rect.height() * (iy as f32 / gy as f32);
                    for ix in 0..=gx {
                        let s = ix as f32 / gx as f32;
                        let x = sv_rect.left() + sv_rect.width() * s;
                        let col = u32_to_c32(hsv_to_rgb(h_deg, s, v), 255);
                        mesh.vertices.push(EguiVertex { pos: Pos2::new(x, y), uv: egui::epaint::WHITE_UV, color: col });
                    }
                }
                let row = (gx + 1) as u32;
                for iy in 0..gy as u32 {
                    for ix in 0..gx as u32 {
                        let i0 = iy * row + ix;
                        let i1 = i0 + 1;
                        let i2 = i0 + row;
                        let i3 = i2 + 1;
                        mesh.indices.extend_from_slice(&[i0, i1, i3, i0, i3, i2]);
                    }
                }
                ui.painter().add(egui::Shape::mesh(mesh));
                ui.painter().rect_stroke(sv_rect, CornerRadius::same(8), Stroke::new(1.0_f32, soft_border(t)), StrokeKind::Inside);

                let cursor = Pos2::new(sv_rect.left() + sat * sv_rect.width(), sv_rect.top() + (1.0 - val) * sv_rect.height());
                ui.painter().circle_filled(cursor, 7.0, u32_to_c32(cur_rgb, 255));
                ui.painter().circle_stroke(cursor, 7.0, Stroke::new(2.0_f32, Color32::WHITE));
            }

            let (hb_rect, hb_resp) = ui.allocate_exact_size(Vec2::new(col_w, 18.0), Sense::click_and_drag());
            let hbar = Rect::from_min_max(Pos2::new(hb_rect.left() + 4.0, hb_rect.center().y - 5.0), Pos2::new(hb_rect.right() - 4.0, hb_rect.center().y + 5.0));
            if hb_resp.dragged() || hb_resp.clicked() {
                if let Some(pos) = hb_resp.interact_pointer_pos() {
                    let frac = ((pos.x - hbar.left()) / hbar.width().max(1.0)).clamp(0.0, 1.0);
                    h_deg = frac * 359.0;
                    let next_rgb = hsv_to_rgb(h_deg, sat.max(0.25), val.max(0.25));
                    settings.set_custom_slot(*selected_slot, next_rgb);
                    *hex_buf = format_hex(next_rgb);
                    changed = true;
                }
            }
            if ui.is_rect_visible(hb_rect) {
                paint_rainbow_bar(ui, hbar);
                let cx = hbar.left() + (h_deg / 360.0).clamp(0.0, 1.0) * hbar.width();
                ui.painter().circle_filled(Pos2::new(cx, hb_rect.center().y), 7.5, Color32::WHITE);
                ui.painter().circle_filled(Pos2::new(cx, hb_rect.center().y), 4.8, u32_to_c32(hsv_to_rgb(h_deg, 1.0, 1.0), 255));
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.5;
                for &sw_rgb in &CURATED_SWATCHES {
                    let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                    let active_sw = (sw_rgb & 0x00FF_FFFF) == (cur_rgb & 0x00FF_FFFF);
                    ui.painter().circle_filled(dr.center(), if active_sw { 8.5 } else { 7.5 }, u32_to_c32(sw_rgb, 255));
                    ui.painter().circle_stroke(
                        dr.center(),
                        if active_sw { 9.5 } else { 7.5 },
                        Stroke::new(if active_sw { 2.0_f32 } else { 1.0_f32 }, if active_sw { Color32::WHITE } else { soft_border(t) }),
                    );
                    if dresp.clicked() {
                        settings.set_custom_slot(*selected_slot, sw_rgb);
                        *hex_buf = format_hex(sw_rgb);
                        changed = true;
                    }
                }
            });

            ui.horizontal(|ui| {
                let te = ui.add(
                    egui::TextEdit::singleline(hex_buf)
                        .font(FontId::monospace(12.5))
                        .desired_width(94.0),
                );
                if te.changed() {
                    if let Some(parsed) = parse_hex(hex_buf) {
                        settings.set_custom_slot(*selected_slot, parsed);
                        changed = true;
                    }
                }
                let ratio_v = contrast_ratio_u32(cur_rgb, t.panel_u32);
                let slot_name = ["BG", "Panel", "Text", "Accent"][(*selected_slot).min(3)];
                let (br, _) = ui.allocate_exact_size(Vec2::new((col_w - 106.0).max(120.0), 28.0), Sense::hover());
                ui.painter().rect_filled(br, CornerRadius::same(14), u32_to_c32(cur_rgb, 255));
                ui.painter().rect_stroke(br, CornerRadius::same(14), Stroke::new(1.0_f32, soft_border(t)), StrokeKind::Inside);
                ui.painter().text(
                    br.center(),
                    Align2::CENTER_CENTER,
                    format!("{slot_name}  ·  {ratio_v:.1}:1"),
                    semibold_font(12.5),
                    u32_to_c32(ink_u32(cur_rgb), 255),
                );
            });

            ui.add_space(2.0);
            ui.label(egui::RichText::new("UI SCALE (CTRL + WHEEL)").font(semibold_font(11.0)).color(t.muted));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let pill_w = (col_w - 24.0) / 7.0;
                for &sc in &UI_SCALE_STOPS {
                    let active = (settings.ui_scale - sc).abs() < 0.02;
                    let lbl = format!("{}%", (sc * 100.0).round() as i32);
                    if glass_pill_button(ui, None, &lbl, active, t, pill_w, 26.0).clicked() {
                        settings.ui_scale = sc;
                        changed = true;
                    }
                }
            });
        });

        // ── RIGHT COLUMN ──
        ui.allocate_ui_with_layout(Vec2::new(col_w, 424.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Accent hue").size(13.0).color(t.fg));
                ui.label(egui::RichText::new(format!("{}°", settings.hue_shift_deg)).font(FontId::monospace(12.5)).color(t.accent_text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_pill_button(ui, None, "Reset hue", false, t, 82.0, 26.0).clicked() {
                        settings.hue_shift_deg = 0;
                        changed = true;
                    }
                });
            });
            if glass_rainbow_hue_slider(ui, &mut settings.hue_shift_deg, t) {
                changed = true;
            }

            ui.add_space(4.0);
            ui.label(egui::RichText::new("APPLE LIQUID GLASS OPTICS").font(semibold_font(11.0)).color(t.muted));

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let active_opt = settings.active_glass_preset();
                let pw = (col_w - 18.0) / 4.0;
                for (idx, gp) in GLASS_PRESETS.iter().enumerate() {
                    if glass_pill_button(ui, None, gp.name, active_opt == Some(idx), t, pw, 28.0).clicked() {
                        settings.apply_glass_preset(idx);
                        changed = true;
                    }
                }
            });

            let mut op = settings.background_opacity as f32;
            if glass_slider(ui, "Background opacity", &mut op, 0.0, 100.0, 0, "%", t) {
                settings.background_opacity = op.round() as u8;
                changed = true;
            }
            let mut bl = settings.background_blur as f32;
            if glass_slider(ui, "Background blur", &mut bl, 0.0, 100.0, 0, "%", t) {
                settings.background_blur = bl.round() as u8;
                changed = true;
            }
            let mut rf = settings.glass_refraction as f32;
            if glass_slider(ui, "Refraction", &mut rf, 0.0, 100.0, 0, "%", t) {
                settings.glass_refraction = rf.round() as u8;
                changed = true;
            }
            let mut dp = settings.glass_dispersion as f32;
            if glass_slider(ui, "Dispersion (RGB prism)", &mut dp, 0.0, 100.0, 0, "%", t) {
                settings.glass_dispersion = dp.round() as u8;
                changed = true;
            }
            let mut gd = settings.glass_depth as f32;
            if glass_slider(ui, "Glass depth & rim", &mut gd, 0.0, 100.0, 0, "%", t) {
                settings.glass_depth = gd.round() as u8;
                changed = true;
            }

            ui.label(
                egui::RichText::new("Real-time curved squircle glass refraction & Cauchy RGB prism over live 3D studio.")
                    .size(11.5)
                    .color(t.muted),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Reduce transparency").size(13.0).color(t.fg));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_toggle(ui, &mut settings.reduce_transparency, t) {
                        changed = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Reduce motion").size(13.0).color(t.fg));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_toggle(ui, &mut settings.reduce_motion, t) {
                        changed = true;
                    }
                });
            });
        });
    });

    ui.add_space(12.0);
    // Footer row: Reset appearance (left) + luminous jewel Done button (right)
    ui.horizontal(|ui| {
        if glass_pill_button(ui, None, "Reset appearance", false, t, 140.0, 32.0).clicked() {
            *settings = AppThemeSettings::default();
            *hex_buf = format_hex(settings.custom_slot_u32(*selected_slot));
            changed = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if glass_primary_button(ui, None, "Done", t, 96.0, 32.0).clicked() {
                close = true;
            }
        });
    });

    (changed, close)
}
