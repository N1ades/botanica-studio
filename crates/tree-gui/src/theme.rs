//! Nyades Liquid Glass Theme System (Quota Watch & Nyades Pulse Edition):
//! - 6 curated Liquid Glass presets + Custom palette (BG, Panel, Text, Accent + derived Sidebar/Controls/Borders)
//! - 4 Apple Liquid Glass optical profiles (Clear, Frost, Prism, Subtle)
//! - Decorative Accent Hue Shift (-180..+180 deg, never alters neutral surfaces or semantic statuses)
//! - Reduce Transparency & Reduce Motion accessibility modes + UI Scale stops
//! - Native Windows Segoe UI + Consolas + BeyondSymbols fonts & DWMWCP_ROUND Win11 chrome.

use std::path::PathBuf;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Style, Visuals};
use serde::{Deserialize, Serialize};

pub const UI_SCALE_STOPS: [f32; 7] = [0.75, 0.85, 0.95, 1.0, 1.10, 1.25, 1.50];

pub const CURATED_SWATCHES: [u32; 12] = [
    0x78_b7ff, 0x06_63cd, 0x5e_ead4, 0x89_dbac, 0xb8_9aff, 0xff_9ac4,
    0xff_9f5a, 0xfb_bf24, 0xf8_7171, 0xff_ffff, 0xd8_dce6, 0x18_1920,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    Dark,
    Light,
    Violet,
    Rose,
    Ocean,
    Forest,
    Custom,
}

impl ThemePreset {
    pub const PRESET_SIX: &'static [ThemePreset] = &[
        ThemePreset::Dark,
        ThemePreset::Light,
        ThemePreset::Violet,
        ThemePreset::Rose,
        ThemePreset::Ocean,
        ThemePreset::Forest,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Violet => "Violet",
            Self::Rose => "Rose",
            Self::Ocean => "Ocean",
            Self::Forest => "Forest",
            Self::Custom => "Custom",
        }
    }

    /// Exact Quota Watch Liquid Glass `[bg, panel, fg, accent]` in `0xRRGGBB`.
    pub fn base_u32(self, custom: &CustomPalette) -> [u32; 4] {
        match self {
            Self::Dark => [0x08_080a, 0x18_181c, 0xf6_f6f8, 0x78_b7ff],
            Self::Light => [0xfa_fafd, 0xff_ffff, 0x18_1920, 0x06_63cd],
            Self::Violet => [0x14_0e21, 0x21_172f, 0xf2_eaff, 0xb8_9aff],
            Self::Rose => [0x21_1018, 0x32_1a26, 0xff_eaf2, 0xff_9ac4],
            Self::Ocean => [0x0b_1724, 0x14_283b, 0xe6_f4ff, 0x73_caff],
            Self::Forest => [0x0d_1c16, 0x19_2e24, 0xe8_fff0, 0x89_dbac],
            Self::Custom => [
                rgb_arr_to_u32(custom.bg),
                rgb_arr_to_u32(custom.panel),
                rgb_arr_to_u32(custom.fg),
                rgb_arr_to_u32(custom.accent),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassOpticalPreset {
    pub name: &'static str,
    pub opacity: u8,
    pub blur: u8,
    pub refraction: u8,
    pub dispersion: u8,
    pub depth: u8,
}

/// Curated Apple Liquid Glass optical profiles from Quota Watch (`src/theme.rs`).
pub const GLASS_PRESETS: [GlassOpticalPreset; 4] = [
    GlassOpticalPreset { name: "Clear",  opacity:  8, blur: 26, refraction: 84, dispersion: 60, depth: 64 },
    GlassOpticalPreset { name: "Frost",  opacity:  9, blur: 69, refraction: 72, dispersion: 52, depth: 58 },
    GlassOpticalPreset { name: "Prism",  opacity:  6, blur: 14, refraction: 96, dispersion: 94, depth: 76 },
    GlassOpticalPreset { name: "Subtle", opacity: 22, blur: 78, refraction: 32, dispersion: 16, depth: 36 },
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomPalette {
    pub bg: [u8; 3],
    pub panel: [u8; 3],
    pub fg: [u8; 3],
    pub accent: [u8; 3],
}

impl Default for CustomPalette {
    fn default() -> Self {
        Self {
            bg: [0x08, 0x08, 0x0A],
            panel: [0x18, 0x18, 0x1C],
            fg: [0xF6, 0xF6, 0xF8],
            accent: [0x78, 0xB7, 0xFF],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppThemeSettings {
    #[serde(default = "default_preset")]
    pub preset: ThemePreset,
    #[serde(default)]
    pub custom: CustomPalette,
    /// Accent hue shift in degrees `[-180, 180]` (decorative only, 0 = off/unrotated).
    #[serde(default)]
    pub hue_shift_deg: i16,
    #[serde(default = "default_opacity")]
    pub background_opacity: u8,
    #[serde(default = "default_blur")]
    pub background_blur: u8,
    #[serde(default = "default_refraction")]
    pub glass_refraction: u8,
    #[serde(default = "default_dispersion")]
    pub glass_dispersion: u8,
    #[serde(default = "default_depth")]
    pub glass_depth: u8,
    #[serde(default)]
    pub reduce_transparency: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
}

fn default_preset() -> ThemePreset { ThemePreset::Dark }
fn default_opacity() -> u8 { 9 }
fn default_blur() -> u8 { 69 }
fn default_refraction() -> u8 { 72 }
fn default_dispersion() -> u8 { 52 }
fn default_depth() -> u8 { 58 }
fn default_ui_scale() -> f32 { 1.0 }

impl Default for AppThemeSettings {
    fn default() -> Self {
        Self {
            preset: ThemePreset::Dark,
            custom: CustomPalette::default(),
            hue_shift_deg: 0,
            background_opacity: 9,
            background_blur: 69,
            glass_refraction: 72,
            glass_dispersion: 52,
            glass_depth: 58,
            reduce_transparency: false,
            reduce_motion: false,
            ui_scale: 1.0,
        }
    }
}

impl AppThemeSettings {
    pub fn settings_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("BotanicaStudio").join("appearance.json")
    }

    fn legacy_settings_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("NyadesTree").join("appearance.json")
    }

    pub fn normalized(mut self) -> Self {
        let mut d = self.hue_shift_deg.clamp(-180, 180);
        if d == -180 {
            d = 180;
        }
        self.hue_shift_deg = d;
        self.background_opacity = self.background_opacity.min(100);
        self.background_blur = self.background_blur.min(100);
        self.glass_refraction = self.glass_refraction.min(100);
        self.glass_dispersion = self.glass_dispersion.min(100);
        self.glass_depth = self.glass_depth.min(100);
        if !self.ui_scale.is_finite() {
            self.ui_scale = 1.0;
        }
        self.ui_scale = self.ui_scale.clamp(0.75, 1.50);
        self
    }

    pub fn load_or_default() -> Self {
        let Ok(txt) = std::fs::read_to_string(Self::settings_path())
            .or_else(|_| std::fs::read_to_string(Self::legacy_settings_path()))
        else {
            return Self::default();
        };
        Self::parse_tolerant(&txt)
    }

    pub fn parse_tolerant(json_txt: &str) -> Self {
        if let Ok(parsed) = serde_json::from_str::<Self>(json_txt) {
            return parsed.normalized();
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json_txt) else {
            return Self::default();
        };
        let mut out = Self::default();
        if let Some(p) = val.get("preset").and_then(|v| serde_json::from_value::<ThemePreset>(v.clone()).ok()) {
            out.preset = p;
        }
        if let Some(c) = val.get("custom").and_then(|v| serde_json::from_value::<CustomPalette>(v.clone()).ok()) {
            out.custom = c;
        }
        out.normalized()
    }

    pub fn save_atomic(&self) -> Result<(), String> {
        let path = Self::settings_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
        }
        let tmp = path.with_extension("json.tmp");
        let clean = self.clone().normalized();
        let payload = serde_json::to_string_pretty(&clean).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, payload).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&path);
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    pub fn apply_glass_preset(&mut self, idx: usize) {
        if let Some(p) = GLASS_PRESETS.get(idx) {
            self.background_opacity = p.opacity;
            self.background_blur = p.blur;
            self.glass_refraction = p.refraction;
            self.glass_dispersion = p.dispersion;
            self.glass_depth = p.depth;
            self.reduce_transparency = false;
        }
    }

    pub fn active_glass_preset(&self) -> Option<usize> {
        if self.reduce_transparency {
            return None;
        }
        GLASS_PRESETS.iter().position(|p| {
            p.opacity == self.background_opacity
                && p.blur == self.background_blur
                && p.refraction == self.glass_refraction
                && p.dispersion == self.glass_dispersion
                && p.depth == self.glass_depth
        })
    }

    pub fn copy_preset_to_custom(&mut self) {
        let [bg, panel, fg, accent] = self.preset.base_u32(&self.custom);
        let acc = hue_rotate(accent, self.hue_shift_deg);
        self.custom = CustomPalette {
            bg: u32_to_rgb_arr(bg),
            panel: u32_to_rgb_arr(panel),
            fg: u32_to_rgb_arr(fg),
            accent: u32_to_rgb_arr(acc),
        };
        self.hue_shift_deg = 0;
        self.preset = ThemePreset::Custom;
    }

    pub fn custom_slot_u32(&self, slot: usize) -> u32 {
        let cur = self.preset.base_u32(&self.custom);
        match slot {
            0 => cur[0],
            1 => cur[1],
            2 => cur[2],
            _ => hue_rotate(cur[3], self.hue_shift_deg),
        }
    }

    pub fn set_custom_slot(&mut self, slot: usize, rgb: u32) {
        if self.preset != ThemePreset::Custom {
            self.copy_preset_to_custom();
        }
        let arr = u32_to_rgb_arr(rgb);
        match slot {
            0 => self.custom.bg = arr,
            1 => self.custom.panel = arr,
            2 => self.custom.fg = arr,
            _ => self.custom.accent = arr,
        }
    }
}

/// Complete resolved Liquid Glass theme snapshot shared by GLSL optics, egui ink, and Win32 DWM chrome.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct ResolvedTheme {
    pub is_dark: bool,
    pub bg_u32: u32,
    pub panel_u32: u32,
    pub fg_u32: u32,
    pub accent_u32: u32,

    pub bg: Color32,
    pub panel: Color32,
    pub sidebar: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub edge: Color32,
    pub fg: Color32,
    pub muted: Color32,

    /// Decorative accent (rotates under Hue Shift; never alters neutral surfaces or semantic tokens)
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,

    /// Fixed semantic colors (NEVER hue-shifted!)
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,

    // Optical uniforms in [0.0, 1.0]
    pub opacity: f32,
    pub blur: f32,
    pub refraction: f32,
    pub dispersion: f32,
    pub depth: f32,
    pub solid: bool,
    pub still: bool,
}

#[inline]
pub fn rgb_arr_to_u32(c: [u8; 3]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

#[inline]
pub fn u32_to_rgb_arr(c: u32) -> [u8; 3] {
    [((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8]
}

#[inline]
pub fn u32_to_c32(c: u32, alpha: u8) -> Color32 {
    let [r, g, b] = u32_to_rgb_arr(c);
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

#[inline]
pub fn u32_to_f32(c: u32) -> [f32; 3] {
    let [r, g, b] = u32_to_rgb_arr(c);
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub fn blend_u32(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let av = ((a >> shift) & 0xFF) as f32;
        let bv = ((b >> shift) & 0xFF) as f32;
        (av + (bv - av) * t).round().clamp(0.0, 255.0) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

pub fn is_dark_u32(rgb: u32) -> bool {
    let [r, g, b] = u32_to_rgb_arr(rgb);
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) < 128.0
}

pub fn contrast_ratio_u32(a: u32, b: u32) -> f32 {
    let lum = |c: u32| {
        let ch = |shift: u32| {
            let x = ((c >> shift) & 0xFF) as f32 / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0) + 0.05
    };
    let la = lum(a);
    let lb = lum(b);
    la.max(lb) / la.min(lb)
}

pub fn ink_u32(fill: u32) -> u32 {
    if contrast_ratio_u32(fill, 0x0B_0D12) >= contrast_ratio_u32(fill, 0xFF_FFFF) {
        0x0B_0D12
    } else {
        0xFF_FFFF
    }
}

pub fn legible_u32(color: u32, layers: &[u32], min_ratio: f32) -> u32 {
    let Some(&first) = layers.first() else { return color };
    let target = ink_u32(first);
    for n in 0..=36 {
        let c = blend_u32(color, target, n as f32 / 36.0);
        if layers.iter().all(|bg| contrast_ratio_u32(*bg, c) >= min_ratio) {
            return c;
        }
    }
    target
}

/// Exact Quota Watch RGB hue wheel rotation (neutral colors seed from cyan `#6DDBD9`).
pub fn hue_rotate(color: u32, degrees: i16) -> u32 {
    let deg = degrees.rem_euclid(360);
    if deg == 0 {
        return color;
    }
    let [ru, gu, bu] = u32_to_rgb_arr(color);
    let (r, g, b) = (ru as f32, gu as f32, bu as f32);
    let hi = r.max(g).max(b);
    let lo = r.min(g).min(b);
    let delta = hi - lo;
    if delta < 8.0 {
        return hue_rotate(0x78_b7ff, degrees);
    }
    let h = if (hi - r).abs() < 1e-4 {
        (g - b) / delta
    } else if (hi - g).abs() < 1e-4 {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let wheel = (h + degrees as f32 / 60.0).rem_euclid(6.0);
    let x = lo + delta * (1.0 - (wheel % 2.0 - 1.0).abs());
    let (r2, g2, b2) = match wheel as u8 {
        0 => (hi, x, lo),
        1 => (x, hi, lo),
        2 => (lo, hi, x),
        3 => (lo, x, hi),
        4 => (x, lo, hi),
        _ => (hi, lo, x),
    };
    ((r2.round().clamp(0.0, 255.0) as u32) << 16)
        | ((g2.round().clamp(0.0, 255.0) as u32) << 8)
        | (b2.round().clamp(0.0, 255.0) as u32)
}

pub fn rgb_to_hsv(rgb: u32) -> (f32, f32, f32) {
    let [ru, gu, bu] = u32_to_rgb_arr(rgb);
    let (r, g, b) = (ru as f32 / 255.0, gu as f32 / 255.0, bu as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-5 {
        0.0
    } else if (max - r).abs() < 1e-5 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-5 {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let s = if max < 1e-5 { 0.0 } else { d / max };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
}

pub fn hsv_to_rgb(h_deg: f32, s: f32, v: f32) -> u32 {
    let h = h_deg.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match (h / 60.0).floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

pub fn format_hex(rgb: u32) -> String {
    format!("#{:06X}", rgb & 0x00FF_FFFF)
}

pub fn parse_hex(s: &str) -> Option<u32> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    u32::from_str_radix(t, 16).ok()
}

pub fn resolve_theme(settings: &AppThemeSettings) -> ResolvedTheme {
    let s = settings.clone().normalized();
    let [bg_u32, panel_u32, raw_fg, base_accent] = s.preset.base_u32(&s.custom);
    let is_dark = is_dark_u32(bg_u32);
    let fg_u32 = legible_u32(raw_fg, &[panel_u32, bg_u32], 4.6);

    // Rotate decorative accent only, and guarantee WCAG >= 4.6:1 against panel + >= 4.5:1 on_accent!
    let rotated = hue_rotate(base_accent, s.hue_shift_deg);
    let accent_u32 = legible_u32(rotated, &[panel_u32], 4.7);
    let on_accent_u32 = ink_u32(accent_u32);
    let accent_text_u32 = legible_u32(accent_u32, &[panel_u32, bg_u32], 4.7);

    let sidebar_u32 = blend_u32(bg_u32, panel_u32, if is_dark { 0.65 } else { 0.45 });
    let raised_u32 = if is_dark { blend_u32(panel_u32, fg_u32, 0.085) } else { blend_u32(panel_u32, bg_u32, 0.45) };
    let line_u32 = blend_u32(panel_u32, fg_u32, if is_dark { 0.16 } else { 0.14 });
    let edge_u32 = blend_u32(panel_u32, fg_u32, if is_dark { 0.34 } else { 0.28 });
    let muted_u32 = blend_u32(panel_u32, fg_u32, if is_dark { 0.62 } else { 0.56 });
    let accent_soft_u32 = blend_u32(panel_u32, accent_u32, if is_dark { 0.26 } else { 0.16 });

    // Fixed semantic colors (NEVER hue-shifted!)
    let (ok_u32, warn_u32, err_u32) = if is_dark {
        (0x34_D399, 0xFB_BF24, 0xF8_7171)
    } else {
        (0x0F_9D58, 0xB4_5309, 0xDC_2626)
    };

    ResolvedTheme {
        is_dark,
        bg_u32,
        panel_u32,
        fg_u32,
        accent_u32,
        bg: u32_to_c32(bg_u32, 255),
        panel: u32_to_c32(panel_u32, 255),
        sidebar: u32_to_c32(sidebar_u32, 255),
        raised: u32_to_c32(raised_u32, 255),
        line: u32_to_c32(line_u32, 255),
        edge: u32_to_c32(edge_u32, 255),
        fg: u32_to_c32(fg_u32, 255),
        muted: u32_to_c32(muted_u32, 255),
        accent: u32_to_c32(accent_u32, 255),
        accent_soft: u32_to_c32(accent_soft_u32, 255),
        accent_text: u32_to_c32(accent_text_u32, 255),
        on_accent: u32_to_c32(on_accent_u32, 255),
        ok: u32_to_c32(ok_u32, 255),
        warn: u32_to_c32(warn_u32, 255),
        err: u32_to_c32(err_u32, 255),
        opacity: s.background_opacity as f32 / 100.0,
        blur: s.background_blur as f32 / 100.0,
        refraction: s.glass_refraction as f32 / 100.0,
        dispersion: s.glass_dispersion as f32 / 100.0,
        depth: s.glass_depth as f32 / 100.0,
        solid: s.reduce_transparency || s.background_opacity >= 100,
        still: s.reduce_motion,
    }
}

/// Load native Windows Segoe UI (Regular, Semibold, Bold) + Consolas + BeyondSymbols fallback into egui.
pub fn install_liquid_glass_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let win_fonts = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let default_prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let default_mono = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();

    fonts.font_data.insert(
        "symbols".into(),
        FontData::from_static(include_bytes!("../../../assets/BeyondSymbols.ttf")).into(),
    );
    let sym_loaded = true;

    let mut reg_chain = Vec::new();
    if let Ok(bytes) = std::fs::read(win_fonts.join("segoeui.ttf")) {
        fonts.font_data.insert("segoe_reg".into(), FontData::from_owned(bytes).into());
        reg_chain.push("segoe_reg".into());
    }
    if sym_loaded {
        reg_chain.push("symbols".into());
    }
    reg_chain.extend(default_prop.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, reg_chain.clone());

    let mut semi_chain = Vec::new();
    if let Ok(bytes) = std::fs::read(win_fonts.join("seguisb.ttf")) {
        fonts.font_data.insert("segoe_semi".into(), FontData::from_owned(bytes).into());
        semi_chain.push("segoe_semi".into());
    }
    semi_chain.extend(reg_chain.iter().cloned());
    fonts.families.insert(FontFamily::Name("semibold".into()), semi_chain.clone());

    let mut bold_chain = Vec::new();
    if let Ok(bytes) = std::fs::read(win_fonts.join("segoeuib.ttf")) {
        fonts.font_data.insert("segoe_bold".into(), FontData::from_owned(bytes).into());
        bold_chain.push("segoe_bold".into());
    }
    bold_chain.extend(semi_chain);
    fonts.families.insert(FontFamily::Name("bold".into()), bold_chain);

    let mut mono_chain = Vec::new();
    for mf in ["CascadiaMono.ttf", "consola.ttf"] {
        if let Ok(bytes) = std::fs::read(win_fonts.join(mf)) {
            fonts.font_data.insert("win_mono".into(), FontData::from_owned(bytes).into());
            mono_chain.push("win_mono".into());
            break;
        }
    }
    mono_chain.extend(default_mono);
    fonts.families.insert(FontFamily::Monospace, mono_chain);

    ctx.set_fonts(fonts);
}

/// Apply Liquid Glass egui visuals: transparent panel fills (so the GPU optical shader paints the glass beneath),
/// crisp rounded capsules, subtle translucent borders, and high-contrast foreground ink.
pub fn apply_egui_theme(ctx: &egui::Context, t: ResolvedTheme) {
    let mut style = Style::default();
    let mut v = if t.is_dark { Visuals::dark() } else { Visuals::light() };

    let glass_bg = if t.solid {
        t.panel
    } else if t.is_dark {
        Color32::from_rgba_unmultiplied(24, 26, 32, 210)
    } else {
        Color32::from_rgba_unmultiplied(250, 251, 254, 224)
    };
    let ctrl_bg = if t.solid {
        t.raised
    } else if t.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 145)
    };
    let ctrl_hover = if t.solid {
        t.raised
    } else if t.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 200)
    };
    let rim = if t.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 42)
    } else {
        Color32::from_rgba_unmultiplied(20, 26, 38, 38)
    };

    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = glass_bg;
    v.extreme_bg_color = ctrl_bg;
    v.faint_bg_color = ctrl_bg;
    v.code_bg_color = ctrl_bg;

    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(14);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.window_stroke = Stroke::new(1.0_f32, rim);

    v.override_text_color = Some(t.fg);
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent);
    v.hyperlink_color = t.accent_text;
    v.warn_fg_color = t.warn;
    v.error_fg_color = t.err;

    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(12);
        w.fg_stroke = Stroke::new(1.0_f32, t.fg);
    }
    v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, rim);

    v.widgets.inactive.bg_fill = ctrl_bg;
    v.widgets.inactive.weak_bg_fill = ctrl_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, rim);

    v.widgets.hovered.bg_fill = ctrl_hover;
    v.widgets.hovered.weak_bg_fill = ctrl_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.accent);
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = t.accent_soft;
    v.widgets.active.weak_bg_fill = t.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent);
    v.widgets.active.expansion = 0.0;

    v.widgets.open.bg_fill = glass_bg;
    v.widgets.open.weak_bg_fill = glass_bg;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, t.accent);

    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(12);
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating = true;

    ctx.set_style(style);
}

/// Apply Windows 11 Liquid Glass rounded frameless chrome (`DWMWCP_ROUND = 2` + immersive dark mode + themed border).
#[cfg(windows)]
pub fn apply_win32_dwm_chrome(frame: &eframe::Frame, t: ResolvedTheme) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const core::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    let Ok(wh) = frame.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = wh.as_raw() else { return };
    let hwnd = win32.hwnd.get();

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWCP_ROUND: u32 = 2;

    let dark_val: i32 = if t.is_dark { 1 } else { 0 };
    let corner_val: u32 = DWMWCP_ROUND;
    let to_colorref = |c: Color32| -> u32 {
        (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
    };
    let border_col = to_colorref(t.edge);
    let caption_col = to_colorref(t.bg);

    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&corner_val as *const u32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark_val as *const i32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&border_col as *const u32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&caption_col as *const u32).cast(), 4);
    }
}

#[cfg(not(windows))]
pub fn apply_win32_dwm_chrome(_frame: &eframe::Frame, _t: ResolvedTheme) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hue_shift_invariants_and_wcag_contrast() {
        for preset in [ThemePreset::Dark, ThemePreset::Light, ThemePreset::Violet, ThemePreset::Ocean] {
            let base = AppThemeSettings { preset, ..Default::default() };
            let t_off = resolve_theme(&base);

            let mut sm180 = base.clone();
            sm180.hue_shift_deg = -180;
            let mut sp180 = base.clone();
            sp180.hue_shift_deg = 180;
            assert_eq!(resolve_theme(&sm180).accent_u32, resolve_theme(&sp180).accent_u32);

            for deg in -180..=180 {
                let mut s = base.clone();
                s.hue_shift_deg = deg;
                let t = resolve_theme(&s);
                assert_eq!(t.bg_u32, t_off.bg_u32);
                assert_eq!(t.panel_u32, t_off.panel_u32);
                assert_eq!(t.fg_u32, t_off.fg_u32);
                assert_eq!(t.ok, t_off.ok);
                assert_eq!(t.warn, t_off.warn);
                assert_eq!(t.err, t_off.err);

                let ratio = contrast_ratio_u32(ink_u32(t.accent_u32), t.accent_u32);
                assert!(ratio >= 4.5, "preset {:?} deg {deg}: on_accent contrast {ratio:.2} < 4.5", preset);
            }
        }
    }

    #[test]
    fn test_hsv_roundtrip_and_tolerant_parse() {
        for rgb in [0x78_b7ff, 0x06_63cd, 0xb8_9aff, 0xff_9ac4, 0x18_181c, 0xff_ffff] {
            let (h, s, v) = rgb_to_hsv(rgb);
            let back = hsv_to_rgb(h, s, v);
            for sh in [16, 8, 0] {
                let a = ((rgb >> sh) & 0xFF) as i32;
                let b = ((back >> sh) & 0xFF) as i32;
                assert!((a - b).abs() <= 1);
            }
        }
        let corrupted = r#"{"preset":"Ocean","hue_shift_deg":"invalid"}"#;
        let parsed = AppThemeSettings::parse_tolerant(corrupted);
        assert_eq!(parsed.preset, ThemePreset::Ocean);
        assert_eq!(parsed.hue_shift_deg, 0);
    }
}
