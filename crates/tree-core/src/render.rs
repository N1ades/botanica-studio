//! Fast pure-Rust headless software PBR rasterizer for Render To Texture (Diffuse, Normal, Roughness, Alpha, SDF).

use std::collections::HashMap;

use glam::{Mat4, Vec3, Vec4};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::mesh::{PartKind, TreeMesh};
use crate::params::LightingSettings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraPreset {
    Perspective,
    Front,
    Side,
    Top,
    Back,
}

impl CameraPreset {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "perspective" | "persp" | "p" => Ok(Self::Perspective),
            "front" | "f" => Ok(Self::Front),
            "side" | "right" | "s" => Ok(Self::Side),
            "top" | "t" => Ok(Self::Top),
            "back" => Ok(Self::Back),
            _ => Err(format!("Unknown camera preset '{s}'. Valid: perspective, front, side, top, back")),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderOptions {
    pub width: u32,
    pub height: u32,
    pub camera: CameraPreset,
    pub yaw_offset_deg: f32,
    pub pitch_offset_deg: f32,
    pub auto_frame: bool,
    pub background: [u8; 4], // default [0,0,0,0] transparent RGBA
    pub save_all_maps: bool,
    pub alpha_mask: bool,
    pub signed_distance_field: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 1024,
            height: 1024,
            camera: CameraPreset::Front,
            yaw_offset_deg: 0.0,
            pitch_offset_deg: 0.0,
            auto_frame: true,
            background: [0, 0, 0, 0],
            save_all_maps: false,
            alpha_mask: false,
            signed_distance_field: false,
        }
    }
}

pub struct RenderOutputs {
    pub diffuse: RgbaImage,
    pub normal: Option<RgbaImage>,
    pub roughness: Option<RgbaImage>,
    pub alpha_mask: Option<RgbaImage>,
    pub sdf: Option<RgbaImage>,
}

struct LoadedTex {
    w: u32,
    h: u32,
    data: Vec<u8>, // RGBA8
}

impl LoadedTex {
    #[inline]
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let uu = u.rem_euclid(1.0);
        let vv = v.rem_euclid(1.0);
        let x = ((uu * (self.w - 1) as f32).round() as u32).min(self.w - 1);
        let y = ((vv * (self.h - 1) as f32).round() as u32).min(self.h - 1);
        let idx = ((y * self.w + x) * 4) as usize;
        [
            self.data[idx] as f32 / 255.0,
            self.data[idx + 1] as f32 / 255.0,
            self.data[idx + 2] as f32 / 255.0,
            self.data[idx + 3] as f32 / 255.0,
        ]
    }
}

fn load_tex_cached<'a>(path: &str, cache: &'a mut HashMap<String, Option<LoadedTex>>) -> Option<&'a LoadedTex> {
    if !cache.contains_key(path) {
        let loaded = crate::proc_tex::load_any_texture_rgba(path).map(|rgba| {
            let (w, h) = rgba.dimensions();
            LoadedTex {
                w: w.max(1),
                h: h.max(1),
                data: rgba.into_raw(),
            }
        });
        cache.insert(path.to_string(), loaded);
    }
    cache.get(path).and_then(|o| o.as_ref())
}

/// Pure-Rust software PBR Render To Texture (works 100% headlessly on any machine without GPU/window).
pub fn render_mesh_to_images(
    mesh: &TreeMesh,
    lighting: &LightingSettings,
    opts: &RenderOptions,
) -> RenderOutputs {
    let w = opts.width.clamp(32, 4096);
    let h = opts.height.clamp(32, 4096);
    let npix = (w * h) as usize;

    let mut color_buf = vec![opts.background; npix];
    let mut normal_buf = if opts.save_all_maps { Some(vec![[128u8, 128, 255, 0]; npix]) } else { None };
    let mut rough_buf = if opts.save_all_maps { Some(vec![[180u8, 180, 180, 0]; npix]) } else { None };
    let mut zbuf = vec![f32::INFINITY; npix];

    let center = mesh.bbox.center();
    let sz = mesh.bbox.size();
    let radius = (sz[0].hypot(sz[1]).hypot(sz[2]) * 0.5).max(0.25);

    let (base_yaw, base_pitch, ortho) = match opts.camera {
        CameraPreset::Front => (0.0f32, 0.0f32, true),
        CameraPreset::Side => (90.0, 0.0, true),
        CameraPreset::Back => (180.0, 0.0, true),
        CameraPreset::Top => (0.0, 88.0, true),
        CameraPreset::Perspective => (32.0, 18.0, false),
    };
    let yaw = (base_yaw + opts.yaw_offset_deg).to_radians();
    let pitch = (base_pitch + opts.pitch_offset_deg).clamp(-89.0, 89.0).to_radians();

    let cam_dir = Vec3::new(pitch.cos() * yaw.sin(), pitch.sin(), pitch.cos() * yaw.cos()).normalize_or(Vec3::Z);
    let dist = radius * 3.1;
    let eye = center + cam_dir * dist;
    let up = if cam_dir.y.abs() > 0.98 { Vec3::NEG_Z } else { Vec3::Y };
    let view = Mat4::look_at_rh(eye, center, up);

    let aspect = w as f32 / h as f32;
    let proj = if ortho {
        let half_h = (sz[1].max(sz[0]).max(sz[2]) * 0.56).max(0.25);
        let half_w = half_h * aspect;
        Mat4::orthographic_rh(-half_w, half_w, -half_h, half_h, 0.01, dist * 4.0)
    } else {
        Mat4::perspective_rh(40.0f32.to_radians(), aspect, 0.05, dist * 5.0)
    };
    let vp = proj * view;

    // Sun direction from lighting settings
    let saz = lighting.sun_azimuth_deg.to_radians();
    let sel = lighting.sun_elevation_deg.to_radians();
    let sun_dir = Vec3::new(sel.cos() * saz.sin(), sel.sin(), sel.cos() * saz.cos()).normalize_or(Vec3::Y);
    let sun_col = Vec3::from_array(lighting.sun_color);
    let amb_col = Vec3::from_array(lighting.ambient_color);

    let mut tex_cache: HashMap<String, Option<LoadedTex>> = HashMap::new();

    for sm in &mesh.submeshes {
        // Pre-load diffuse texture if set
        if let Some(ref p) = sm.texture_diffuse {
            let _ = load_tex_cached(p, &mut tex_cache);
        }
        let tex_opt = sm.texture_diffuse.as_deref().and_then(|p| tex_cache.get(p)).and_then(|o| o.as_ref());
        let is_leaf = sm.kind == PartKind::Leaf;

        for tri in sm.indices.chunks_exact(3) {
            let v0 = &sm.vertices[tri[0] as usize];
            let v1 = &sm.vertices[tri[1] as usize];
            let v2 = &sm.vertices[tri[2] as usize];

            let c0 = vp * Vec4::new(v0.pos[0], v0.pos[1], v0.pos[2], 1.0);
            let c1 = vp * Vec4::new(v1.pos[0], v1.pos[1], v1.pos[2], 1.0);
            let c2 = vp * Vec4::new(v2.pos[0], v2.pos[1], v2.pos[2], 1.0);
            if c0.w <= 1e-4 || c1.w <= 1e-4 || c2.w <= 1e-4 {
                continue;
            }
            let inv_w0 = 1.0 / c0.w;
            let inv_w1 = 1.0 / c1.w;
            let inv_w2 = 1.0 / c2.w;

            let s0 = [(c0.x * inv_w0 * 0.5 + 0.5) * w as f32, (0.5 - c0.y * inv_w0 * 0.5) * h as f32, c0.z * inv_w0];
            let s1 = [(c1.x * inv_w1 * 0.5 + 0.5) * w as f32, (0.5 - c1.y * inv_w1 * 0.5) * h as f32, c1.z * inv_w1];
            let s2 = [(c2.x * inv_w2 * 0.5 + 0.5) * w as f32, (0.5 - c2.y * inv_w2 * 0.5) * h as f32, c2.z * inv_w2];

            let area = (s1[0] - s0[0]) * (s2[1] - s0[1]) - (s1[1] - s0[1]) * (s2[0] - s0[0]);
            if area.abs() < 1e-5 {
                continue;
            }
            if !sm.double_sided && area > 0.0 {
                // Keep both windings if slight inconsistency; comment out hard cull for robustness
            }
            let inv_area = 1.0 / area;

            let min_x = s0[0].min(s1[0]).min(s2[0]).floor().max(0.0) as i32;
            let max_x = s0[0].max(s1[0]).max(s2[0]).ceil().min((w - 1) as f32) as i32;
            let min_y = s0[1].min(s1[1]).min(s2[1]).floor().max(0.0) as i32;
            let max_y = s0[1].max(s1[1]).max(s2[1]).ceil().min((h - 1) as f32) as i32;

            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = ((s1[0] - fx) * (s2[1] - fy) - (s1[1] - fy) * (s2[0] - fx)) * inv_area;
                    let w1 = ((s2[0] - fx) * (s0[1] - fy) - (s2[1] - fy) * (s0[0] - fx)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }

                    let z = w0 * s0[2] + w1 * s1[2] + w2 * s2[2];
                    let pidx = (py as u32 * w + px as u32) as usize;
                    if z >= zbuf[pidx] {
                        continue;
                    }

                    let u = w0 * v0.uv[0] + w1 * v1.uv[0] + w2 * v2.uv[0];
                    let v = w0 * v0.uv[1] + w1 * v1.uv[1] + w2 * v2.uv[1];

                    let (albedo, alpha) = if let Some(tex) = tex_opt {
                        let sample = tex.sample(u, v);
                        if sm.alpha_test && sample[3] < 0.35 {
                            continue;
                        }
                        let vc = [
                            w0 * v0.color[0] + w1 * v1.color[0] + w2 * v2.color[0],
                            w0 * v0.color[1] + w1 * v1.color[1] + w2 * v2.color[1],
                            w0 * v0.color[2] + w1 * v1.color[2] + w2 * v2.color[2],
                        ];
                        let is_petal_tex = sm.texture_diffuse.as_deref().map(|d| d.contains("petal_soft")).unwrap_or(false);
                        // If loaded exact sample (vc ~ 1.0), keep texture color rich; if petal_soft, preserve full vivid tint; else gentle blend
                        let mix_vc = if is_petal_tex {
                            vc
                        } else if (vc[0] - 1.0).abs() < 0.02 && (vc[1] - 1.0).abs() < 0.02 {
                            [1.0, 1.0, 1.0]
                        } else {
                            [0.45 + 0.55 * vc[0], 0.45 + 0.55 * vc[1], 0.45 + 0.55 * vc[2]]
                        };
                        (
                            Vec3::new(sample[0] * mix_vc[0], sample[1] * mix_vc[1], sample[2] * mix_vc[2]),
                            if sm.alpha_test { 1.0 } else { sample[3] },
                        )
                    } else {
                        // Procedural bark striations or leaf silhouette fallback!
                        let vc = Vec3::new(
                            w0 * v0.color[0] + w1 * v1.color[0] + w2 * v2.color[0],
                            w0 * v0.color[1] + w1 * v1.color[1] + w2 * v2.color[1],
                            w0 * v0.color[2] + w1 * v1.color[2] + w2 * v2.color[2],
                        );
                        if is_leaf && sm.alpha_test {
                            let dx = (u - 0.5) * 2.0;
                            let dy = (v - 0.5) * 2.0;
                            if dx * dx * 1.3 + dy * dy > 0.92 {
                                continue;
                            }
                            let vein = 0.88 + 0.12 * ((u * 18.0).sin() * (v * 14.0).cos()).abs();
                            (vc * vein, 1.0)
                        } else if is_leaf {
                            // Smooth silky 3D flower petal vertex shading
                            (vc, 1.0)
                        } else {
                            let groove = 0.84 + 0.16 * (u * 26.0 + (v * 8.0).sin() * 1.4).sin().abs();
                            (vc * groove, 1.0)
                        }
                    };

                    zbuf[pidx] = z;

                    let n = Vec3::new(
                        w0 * v0.normal[0] + w1 * v1.normal[0] + w2 * v2.normal[0],
                        w0 * v0.normal[1] + w1 * v1.normal[1] + w2 * v2.normal[1],
                        w0 * v0.normal[2] + w1 * v1.normal[2] + w2 * v2.normal[2],
                    ).normalize_or(Vec3::Y);
                    let ao = (w0 * v0.wind[3] + w1 * v1.wind[3] + w2 * v2.wind[3]).clamp(0.15, 1.0);

                    let ndl = if is_leaf {
                        n.dot(sun_dir).abs() * 0.72 + 0.28
                    } else {
                        n.dot(sun_dir).max(0.0)
                    };
                    let lit = albedo * (amb_col * ao + sun_col * (ndl * 0.88 * ao + 0.12));

                    color_buf[pidx] = [
                        (lit.x.clamp(0.0, 1.0) * 255.0) as u8,
                        (lit.y.clamp(0.0, 1.0) * 255.0) as u8,
                        (lit.z.clamp(0.0, 1.0) * 255.0) as u8,
                        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
                    ];

                    if let Some(ref mut nb) = normal_buf {
                        nb[pidx] = [
                            ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                            ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                            ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                            255,
                        ];
                    }
                    if let Some(ref mut rb) = rough_buf {
                        let r_val = if is_leaf { 155u8 } else { 215u8 };
                        rb[pidx] = [r_val, r_val, r_val, 255];
                    }
                }
            }
        }
    }

    let make_img = |pixels: Vec<[u8; 4]>| -> RgbaImage {
        let mut raw = Vec::with_capacity(pixels.len() * 4);
        for p in pixels {
            raw.extend_from_slice(&p);
        }
        RgbaImage::from_raw(w, h, raw).expect("valid image buffer")
    };

    let alpha_mask = if opts.alpha_mask || opts.save_all_maps {
        let mut im = RgbaImage::new(w, h);
        for (i, p) in color_buf.iter().enumerate() {
            let a = p[3];
            im.put_pixel((i as u32) % w, (i as u32) / w, Rgba([a, a, a, 255]));
        }
        Some(im)
    } else {
        None
    };

    let sdf = if opts.signed_distance_field {
        Some(compute_simple_sdf(&color_buf, w, h))
    } else {
        None
    };

    RenderOutputs {
        diffuse: make_img(color_buf),
        normal: normal_buf.map(make_img),
        roughness: rough_buf.map(make_img),
        alpha_mask,
        sdf,
    }
}

fn compute_simple_sdf(pixels: &[[u8; 4]], w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    let max_r = 12i32;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let inside = pixels[(y as u32 * w + x as u32) as usize][3] >= 128;
            let mut best_d2 = (max_r * max_r) as f32;
            for dy in -max_r..=max_r {
                let ny = y + dy;
                if ny < 0 || ny >= h as i32 {
                    continue;
                }
                for dx in -max_r..=max_r {
                    let nx = x + dx;
                    if nx < 0 || nx >= w as i32 {
                        continue;
                    }
                    let n_in = pixels[(ny as u32 * w + nx as u32) as usize][3] >= 128;
                    if n_in != inside {
                        let d2 = (dx * dx + dy * dy) as f32;
                        if d2 < best_d2 {
                            best_d2 = d2;
                        }
                    }
                }
            }
            let d = best_d2.sqrt() / max_r as f32;
            let v = if inside { 0.5 + 0.5 * d } else { 0.5 - 0.5 * d };
            let b = (v.clamp(0.0, 1.0) * 255.0) as u8;
            img.put_pixel(x as u32, y as u32, Rgba([b, b, b, 255]));
        }
    }
    img
}

/// Render orthographic Albedo, World-Normal, and Normalized Depth from an arbitrary unit `view_dir`
/// (used by the 8x8 Octahedral Hemisphere Impostor Atlas baker).
pub fn render_mesh_from_direction(
    mesh: &TreeMesh,
    lighting: &LightingSettings,
    view_dir: Vec3,
    opts: &RenderOptions,
) -> (RgbaImage, RgbaImage, RgbaImage) {
    let w = opts.width.clamp(16, 1024);
    let h = opts.height.clamp(16, 1024);
    let npix = (w * h) as usize;
    let mut color_buf = vec![[0u8; 4]; npix];
    let mut normal_buf = vec![[128u8, 255, 128, 0]; npix];
    let mut depth_buf = vec![[255u8, 255, 255, 0]; npix];
    let mut zbuf = vec![f32::INFINITY; npix];

    let center = mesh.bbox.center();
    let mut max_r2 = 0.0_f32;
    for sm in &mesh.submeshes {
        for v in &sm.vertices {
            let d = Vec3::from_array(v.pos) - center;
            max_r2 = max_r2.max(d.length_squared());
        }
    }
    let radius = max_r2.sqrt().max(0.25);
    let dir = view_dir.normalize_or(Vec3::Z);
    let dist = radius * 2.5;
    let eye = center + dir * dist;
    let up = if dir.y.abs() > 0.96 { Vec3::NEG_Z } else { Vec3::Y };
    let view = Mat4::look_at_rh(eye, center, up);
    let half = radius * 1.02;
    let proj = Mat4::orthographic_rh(-half, half, -half, half, 0.01, dist * 3.0);
    let vp = proj * view;

    let saz = lighting.sun_azimuth_deg.to_radians();
    let sel = lighting.sun_elevation_deg.to_radians();
    let sun_dir = Vec3::new(sel.cos() * saz.sin(), sel.sin(), sel.cos() * saz.cos()).normalize_or(Vec3::Y);
    let sun_col = Vec3::from_array(lighting.sun_color);
    let amb_col = Vec3::from_array(lighting.ambient_color);
    let mut tex_cache: HashMap<String, Option<LoadedTex>> = HashMap::new();

    for sm in &mesh.submeshes {
        if let Some(ref p) = sm.texture_diffuse {
            let _ = load_tex_cached(p, &mut tex_cache);
        }
        let tex_opt = sm.texture_diffuse.as_deref().and_then(|p| tex_cache.get(p)).and_then(|o| o.as_ref());
        let is_leaf = sm.kind == PartKind::Leaf;

        for tri in sm.indices.chunks_exact(3) {
            let v0 = &sm.vertices[tri[0] as usize];
            let v1 = &sm.vertices[tri[1] as usize];
            let v2 = &sm.vertices[tri[2] as usize];
            let c0 = vp * Vec4::new(v0.pos[0], v0.pos[1], v0.pos[2], 1.0);
            let c1 = vp * Vec4::new(v1.pos[0], v1.pos[1], v1.pos[2], 1.0);
            let c2 = vp * Vec4::new(v2.pos[0], v2.pos[1], v2.pos[2], 1.0);
            let s0 = [(c0.x * 0.5 + 0.5) * w as f32, (0.5 - c0.y * 0.5) * h as f32, c0.z];
            let s1 = [(c1.x * 0.5 + 0.5) * w as f32, (0.5 - c1.y * 0.5) * h as f32, c1.z];
            let s2 = [(c2.x * 0.5 + 0.5) * w as f32, (0.5 - c2.y * 0.5) * h as f32, c2.z];
            let area = (s1[0] - s0[0]) * (s2[1] - s0[1]) - (s1[1] - s0[1]) * (s2[0] - s0[0]);
            if area.abs() < 1e-5 { continue; }
            let inv_area = 1.0 / area;

            let min_x = s0[0].min(s1[0]).min(s2[0]).floor().max(0.0) as i32;
            let max_x = s0[0].max(s1[0]).max(s2[0]).ceil().min((w - 1) as f32) as i32;
            let min_y = s0[1].min(s1[1]).min(s2[1]).floor().max(0.0) as i32;
            let max_y = s0[1].max(s1[1]).max(s2[1]).ceil().min((h - 1) as f32) as i32;

            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = ((s1[0] - fx) * (s2[1] - fy) - (s1[1] - fy) * (s2[0] - fx)) * inv_area;
                    let w1 = ((s2[0] - fx) * (s0[1] - fy) - (s2[1] - fy) * (s0[0] - fx)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 { continue; }
                    let z = w0 * s0[2] + w1 * s1[2] + w2 * s2[2];
                    let pidx = (py as u32 * w + px as u32) as usize;
                    if z >= zbuf[pidx] { continue; }

                    let u = w0 * v0.uv[0] + w1 * v1.uv[0] + w2 * v2.uv[0];
                    let v = w0 * v0.uv[1] + w1 * v1.uv[1] + w2 * v2.uv[1];
                    let albedo = if let Some(tex) = tex_opt {
                        let sample = tex.sample(u, v);
                        if sm.alpha_test && sample[3] < 0.35 { continue; }
                        Vec3::new(sample[0] * sm.base_color[0], sample[1] * sm.base_color[1], sample[2] * sm.base_color[2])
                    } else {
                        Vec3::new(
                            w0 * v0.color[0] + w1 * v1.color[0] + w2 * v2.color[0],
                            w0 * v0.color[1] + w1 * v1.color[1] + w2 * v2.color[1],
                            w0 * v0.color[2] + w1 * v1.color[2] + w2 * v2.color[2],
                        )
                    };
                    zbuf[pidx] = z;

                    let n = Vec3::new(
                        w0 * v0.normal[0] + w1 * v1.normal[0] + w2 * v2.normal[0],
                        w0 * v0.normal[1] + w1 * v1.normal[1] + w2 * v2.normal[1],
                        w0 * v0.normal[2] + w1 * v1.normal[2] + w2 * v2.normal[2],
                    ).normalize_or(Vec3::Y);
                    let ao = (w0 * v0.wind[3] + w1 * v1.wind[3] + w2 * v2.wind[3]).clamp(0.18, 1.0);
                    let ndl = if is_leaf { n.dot(sun_dir).abs() * 0.72 + 0.28 } else { n.dot(sun_dir).max(0.0) };
                    let lit = albedo * (amb_col * ao + sun_col * (ndl * 0.85 * ao + 0.15));

                    color_buf[pidx] = [
                        (lit.x.clamp(0.0, 1.0) * 255.0) as u8,
                        (lit.y.clamp(0.0, 1.0) * 255.0) as u8,
                        (lit.z.clamp(0.0, 1.0) * 255.0) as u8,
                        255,
                    ];
                    normal_buf[pidx] = [
                        ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                        ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                        ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                        255,
                    ];
                    let dz = ((z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    depth_buf[pidx] = [dz, dz, dz, 255];
                }
            }
        }
    }

    let make = |pixels: Vec<[u8; 4]>| -> RgbaImage {
        let mut raw = Vec::with_capacity(pixels.len() * 4);
        for p in pixels { raw.extend_from_slice(&p); }
        RgbaImage::from_raw(w, h, raw).expect("valid")
    };
    (make(color_buf), make(normal_buf), make(depth_buf))
}

/// Ultra-fast binary front-silhouette rasterizer (~30 us at 48x48) used by Inverse Silhouette Fitting.
pub fn render_silhouette_mask(mesh: &TreeMesh, w: u32, h: u32) -> Vec<u8> {
    let mut mask = vec![0u8; (w * h) as usize];
    if !mesh.bbox.is_valid() {
        return mask;
    }
    let sz = mesh.bbox.size();
    let max_h = sz[1].max(0.25);
    let max_w = sz[0].max(sz[2]).max(max_h * 0.5);
    let span = max_h.max(max_w) * 1.08;
    let cx = 0.5 * (mesh.bbox.min[0] + mesh.bbox.max[0]);
    let y0 = mesh.bbox.min[1];

    for sm in &mesh.submeshes {
        for tri in sm.indices.chunks_exact(3) {
            let p0 = sm.vertices[tri[0] as usize].pos;
            let p1 = sm.vertices[tri[1] as usize].pos;
            let p2 = sm.vertices[tri[2] as usize].pos;
            let to_px = |p: [f32; 3]| -> [f32; 2] {
                let u = ((p[0] - cx) / span + 0.5) * w as f32;
                let v = (1.0 - ((p[1] - y0) / span)) * h as f32;
                [u, v]
            };
            let s0 = to_px(p0);
            let s1 = to_px(p1);
            let s2 = to_px(p2);
            let area = (s1[0] - s0[0]) * (s2[1] - s0[1]) - (s1[1] - s0[1]) * (s2[0] - s0[0]);
            if area.abs() < 1e-4 {
                // Still stamp tiny twig vertices
                for s in [s0, s1, s2] {
                    let ix = s[0].round() as i32;
                    let iy = s[1].round() as i32;
                    if ix >= 0 && ix < w as i32 && iy >= 0 && iy < h as i32 {
                        mask[(iy as u32 * w + ix as u32) as usize] = 1;
                    }
                }
                continue;
            }
            let inv_a = 1.0 / area;
            let min_x = s0[0].min(s1[0]).min(s2[0]).floor().max(0.0) as i32;
            let max_x = s0[0].max(s1[0]).max(s2[0]).ceil().min((w - 1) as f32) as i32;
            let min_y = s0[1].min(s1[1]).min(s2[1]).floor().max(0.0) as i32;
            let max_y = s0[1].max(s1[1]).max(s2[1]).ceil().min((h - 1) as f32) as i32;
            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = ((s1[0] - fx) * (s2[1] - fy) - (s1[1] - fy) * (s2[0] - fx)) * inv_a;
                    let w1 = ((s2[0] - fx) * (s0[1] - fy) - (s2[1] - fy) * (s0[0] - fx)) * inv_a;
                    if w0 >= -0.02 && w1 >= -0.02 && (1.0 - w0 - w1) >= -0.02 {
                        mask[(py as u32 * w + px as u32) as usize] = 1;
                    }
                }
            }
        }
    }
    mask
}
