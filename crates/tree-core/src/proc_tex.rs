//! Zero-asset built-in procedural PBR texture synthesizer (Diffuse, Normal, Roughness, Translucency).
//! Virtual URIs:
//!   - `proc://bark/oak_fissured`
//!   - `proc://bark/birch_peeling`
//!   - `proc://bark/pine_scaly`
//!   - `proc://bark/beech_smooth`
//!   - `proc://bark/sakura_lenticel`
//!   - `proc://bark/mossy_ancient`
//!   - `proc://leaf/oak_cluster`
//!   - `proc://leaf/spruce_needles`
//!   - `proc://leaf/birch_leaves`
//!   - `proc://leaf/maple_autumn`
//!   - `proc://leaf/sakura_blossom`
//!   - `proc://leaf/palm_frond`
//!   - `proc://leaf/fern_blade`
//! Optional map query suffix: `?map=normal`, `?map=roughness`, `?map=translucency`.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

use image::{Rgba, RgbaImage};

pub const PROC_BARK_URIS: &[&str] = &[
    "proc://bark/oak_fissured",
    "proc://bark/birch_peeling",
    "proc://bark/pine_scaly",
    "proc://bark/beech_smooth",
    "proc://bark/sakura_lenticel",
    "proc://bark/mossy_ancient",
    "proc://bark/vine_green",
];

pub const PROC_LEAF_URIS: &[&str] = &[
    "proc://leaf/oak_cluster",
    "proc://leaf/spruce_needles",
    "proc://leaf/birch_leaves",
    "proc://leaf/maple_autumn",
    "proc://leaf/sakura_blossom",
    "proc://leaf/palm_frond",
    "proc://leaf/fern_blade",
    "proc://leaf/ivy_heart",
    "proc://leaf/boxwood_dense",
    "proc://leaf/rose_foliage",
    "proc://leaf/hanging_moss",
];

pub const PROC_FLOWER_URIS: &[&str] = &[
    "proc://flower/rose_bloom",
    "proc://flower/wisteria_raceme",
    "proc://flower/hydrangea_cluster",
    "proc://flower/daisy_meadow",
    "proc://flower/sunflower_head",
    "proc://flower/lavender_spike",
];

#[derive(Clone)]
pub struct ProceduralPbrSet {
    pub diffuse: Arc<RgbaImage>,
    pub normal: Arc<RgbaImage>,
    pub roughness: Arc<RgbaImage>,
    pub translucency: Arc<RgbaImage>,
}

static PBR_CACHE: OnceLock<Mutex<HashMap<String, ProceduralPbrSet>>> = OnceLock::new();

#[inline]
pub fn is_proc_uri(uri: &str) -> bool {
    uri.trim().starts_with("proc://")
}

/// Strip any `?map=...` query suffix to obtain the canonical base URI.
pub fn base_proc_uri(uri: &str) -> &str {
    uri.split('?').next().unwrap_or(uri).trim()
}

/// Build paired normal/roughness/translucency URIs for a `proc://` diffuse URI.
pub fn companion_uri(base: &str, map_kind: &str) -> String {
    format!("{}?map={map_kind}", base_proc_uri(base))
}

/// Resolve any `proc://...` URI (including `?map=normal|roughness|translucency`) to an RGBA8 image.
pub fn resolve_proc_image(uri: &str) -> Option<Arc<RgbaImage>> {
    if !is_proc_uri(uri) {
        return None;
    }
    let mut parts = uri.trim().splitn(2, '?');
    let base = parts.next().unwrap_or("");
    let query = parts.next().unwrap_or("");
    let set = get_or_synthesize_set(base)?;
    if query.contains("map=normal") {
        Some(set.normal)
    } else if query.contains("map=roughness") {
        Some(set.roughness)
    } else if query.contains("map=translucency") {
        Some(set.translucency)
    } else {
        Some(set.diffuse)
    }
}

/// Load any texture path OR `proc://` URI to an `RgbaImage`.
pub fn load_any_texture_rgba(path_or_uri: &str) -> Option<RgbaImage> {
    if is_proc_uri(path_or_uri) {
        return resolve_proc_image(path_or_uri).map(|arc| (*arc).clone());
    }
    image::open(std::path::Path::new(path_or_uri)).ok().map(|im| im.to_rgba8())
}

/// Encode an `RgbaImage` as PNG bytes in memory.
pub fn encode_png_bytes(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(cursor.into_inner())
}

pub fn get_or_synthesize_set(base_uri: &str) -> Option<ProceduralPbrSet> {
    let key = base_proc_uri(base_uri).to_ascii_lowercase();
    if !key.starts_with("proc://") {
        return None;
    }
    let cache = PBR_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(found) = guard.get(&key) {
            return Some(found.clone());
        }
    }

    let generated = synthesize_set_uncached(&key, 256)?;
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, generated.clone());
    }
    Some(generated)
}

fn synthesize_set_uncached(key: &str, size: u32) -> Option<ProceduralPbrSet> {
    if let Some(style) = key.strip_prefix("proc://bark/") {
        Some(synth_bark(style, size))
    } else if let Some(style) = key.strip_prefix("proc://leaf/") {
        Some(synth_leaf_card(style, size))
    } else if let Some(style) = key.strip_prefix("proc://flower/") {
        Some(synth_leaf_card(style, size))
    } else {
        None
    }
}

// =========================================================================
// Tileable Periodic Noise Helpers
// =========================================================================

#[inline]
fn hash2i(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut n = (ix.wrapping_mul(374761393))
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041) as i32) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    n ^= n >> 16;
    (n & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn tile_noise(u: f32, v: f32, px: i32, py: i32, seed: u32) -> f32 {
    let fx = u.rem_euclid(1.0) * px as f32;
    let fy = v.rem_euclid(1.0) * py as f32;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let x1 = (x0 + 1).rem_euclid(px);
    let y1 = (y0 + 1).rem_euclid(py);
    let x0w = x0.rem_euclid(px);
    let y0w = y0.rem_euclid(py);
    let tx = smooth(fx - fx.floor());
    let ty = smooth(fy - fy.floor());
    let a = hash2i(x0w, y0w, seed);
    let b = hash2i(x1, y0w, seed);
    let c = hash2i(x0w, y1, seed);
    let d = hash2i(x1, y1, seed);
    let ab = a + (b - a) * tx;
    let cd = c + (d - c) * tx;
    ab + (cd - ab) * ty
}

fn tile_fbm(u: f32, v: f32, px: i32, py: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let mut lx = px.max(1);
    let mut ly = py.max(1);
    for o in 0..octaves {
        sum += amp * tile_noise(u, v, lx, ly, seed + o * 97);
        norm += amp;
        amp *= 0.5;
        lx *= 2;
        ly *= 2;
    }
    sum / norm.max(1e-4)
}

fn height_to_normal(height: &[f32], w: u32, h: u32, strength: f32, wrap: bool) -> RgbaImage {
    let mut out = RgbaImage::new(w, h);
    let sample = |x: i32, y: i32| -> f32 {
        let sx = if wrap { x.rem_euclid(w as i32) } else { x.clamp(0, w as i32 - 1) } as usize;
        let sy = if wrap { y.rem_euclid(h as i32) } else { y.clamp(0, h as i32 - 1) } as usize;
        height[sy * w as usize + sx]
    };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let tl = sample(x - 1, y - 1);
            let tc = sample(x, y - 1);
            let tr = sample(x + 1, y - 1);
            let ml = sample(x - 1, y);
            let mr = sample(x + 1, y);
            let bl = sample(x - 1, y + 1);
            let bc = sample(x, y + 1);
            let br = sample(x + 1, y + 1);
            let dx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
            let dy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
            let nx = -dx * strength;
            let ny = -dy * strength;
            let nz = 1.0f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    ((nx * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                    ((ny * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                    ((nz * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    out
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn to_rgba8(rgb: [f32; 3], a: f32) -> Rgba<u8> {
    Rgba([
        (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    ])
}

// =========================================================================
// Procedural Tileable PBR Bark Synthesizer (6 Botanical Species)
// =========================================================================

fn synth_bark(style: &str, size: u32) -> ProceduralPbrSet {
    let mut diff = RgbaImage::new(size, size);
    let mut rough = RgbaImage::new(size, size);
    let trans = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 255]));
    let mut heights = vec![0.5f32; (size * size) as usize];

    for y in 0..size {
        let v = y as f32 / size as f32;
        for x in 0..size {
            let u = x as f32 / size as f32;
            let warp = (tile_fbm(u, v, 4, 4, 3, 19) - 0.5) * 0.08;
            let uw = (u + warp).rem_euclid(1.0);

            let (rgb, h, r) = match style {
                "birch_peeling" => {
                    let paper = tile_fbm(u, v, 6, 12, 4, 101);
                    let lenticel = tile_fbm(u, v, 5, 42, 3, 211);
                    let band = smooth(((lenticel - 0.58) / 0.14).clamp(0.0, 1.0));
                    let dark_patch = smooth(((tile_fbm(u, v, 3, 6, 3, 307) - 0.68) / 0.16).clamp(0.0, 1.0));
                    let peel = (tile_noise(u, v, 4, 18, 409) - 0.5).abs() * 2.0;
                    let base = lerp3([0.78, 0.76, 0.72], [0.92, 0.90, 0.86], paper);
                    let with_lent = lerp3(base, [0.22, 0.19, 0.17], band * 0.82);
                    let col = lerp3(with_lent, [0.16, 0.15, 0.14], dark_patch * 0.88);
                    let h = (0.72 - band * 0.25 - dark_patch * 0.35 + peel * 0.12).clamp(0.0, 1.0);
                    let r = (0.58 + dark_patch * 0.32 + band * 0.18).clamp(0.35, 0.96);
                    (col, h, r)
                }
                "pine_scaly" => {
                    let plates = tile_fbm(uw, v, 10, 6, 4, 521);
                    let crack = (1.0 - ((plates - 0.45).abs() * 6.5).min(1.0)).powf(2.0);
                    let grain = tile_fbm(uw, v, 24, 8, 3, 613);
                    let scale_col = lerp3([0.36, 0.22, 0.14], [0.54, 0.33, 0.20], grain);
                    let col = lerp3(scale_col, [0.14, 0.09, 0.07], crack * 0.85);
                    let h = (0.75 - crack * 0.55 + grain * 0.16).clamp(0.0, 1.0);
                    let r = (0.72 + crack * 0.22).clamp(0.55, 0.98);
                    (col, h, r)
                }
                "beech_smooth" => {
                    let subtle = tile_fbm(u, v, 8, 16, 4, 701);
                    let rings = (v * TAU * 10.0 + subtle * 3.0).sin() * 0.5 + 0.5;
                    let lichen = smooth(((tile_fbm(u, v, 6, 6, 3, 733) - 0.66) / 0.15).clamp(0.0, 1.0));
                    let base = lerp3([0.46, 0.45, 0.43], [0.58, 0.57, 0.54], subtle * 0.7 + rings * 0.3);
                    let col = lerp3(base, [0.50, 0.55, 0.46], lichen * 0.42);
                    let h = (0.55 + subtle * 0.18 + rings * 0.06).clamp(0.0, 1.0);
                    let r = (0.64 + lichen * 0.18).clamp(0.48, 0.92);
                    (col, h, r)
                }
                "sakura_lenticel" => {
                    let sheen = tile_fbm(u, v, 8, 14, 4, 809);
                    let lent = smooth(((tile_fbm(u, v, 4, 38, 3, 853) - 0.60) / 0.14).clamp(0.0, 1.0));
                    let base = lerp3([0.28, 0.19, 0.17], [0.42, 0.28, 0.24], sheen);
                    let col = lerp3(base, [0.56, 0.40, 0.32], lent * 0.72);
                    let h = (0.55 + lent * 0.26 + sheen * 0.10).clamp(0.0, 1.0);
                    let r = (0.52 + (1.0 - lent) * 0.16).clamp(0.38, 0.86);
                    (col, h, r)
                }
                "mossy_ancient" => {
                    let ridge = (uw * TAU * 11.0 + tile_fbm(uw, v, 8, 4, 3, 911) * 5.0).sin() * 0.5 + 0.5;
                    let fine = tile_fbm(uw, v, 24, 12, 4, 947);
                    let crevice = (1.0 - ridge).powf(1.8);
                    let moss = smooth(((tile_fbm(u, v, 5, 5, 4, 991) + crevice * 0.35 - 0.62) / 0.18).clamp(0.0, 1.0));
                    let bark = lerp3([0.16, 0.13, 0.10], [0.36, 0.30, 0.24], ridge * 0.72 + fine * 0.28);
                    let col = lerp3(bark, [0.22, 0.38, 0.16], moss * 0.85);
                    let h = (ridge * 0.68 + fine * 0.22 + moss * 0.12).clamp(0.0, 1.0);
                    let r = (0.78 + crevice * 0.16 + moss * 0.12).clamp(0.60, 0.98);
                    (col, h, r)
                }
                "vine_green" => {
                    let fiber = (uw * TAU * 16.0 + tile_fbm(uw, v, 6, 8, 3, 1013) * 3.0).sin() * 0.5 + 0.5;
                    let fine = tile_fbm(u, v, 14, 18, 4, 1049);
                    let woody = smooth(((tile_fbm(u, v, 4, 4, 3, 1087) - 0.52) / 0.28).clamp(0.0, 1.0));
                    let green_stem = lerp3([0.20, 0.34, 0.14], [0.34, 0.48, 0.20], fiber * 0.65 + fine * 0.35);
                    let col = lerp3(green_stem, [0.34, 0.27, 0.18], woody * 0.58);
                    let h = (0.45 + fiber * 0.32 + fine * 0.18).clamp(0.0, 1.0);
                    let r = (0.56 + woody * 0.26).clamp(0.42, 0.92);
                    (col, h, r)
                }
                _ => {
                    // oak_fissured (default rich bark)
                    let ridge = (uw * TAU * 12.0 + tile_fbm(uw, v, 8, 4, 4, 41) * 5.2).sin() * 0.5 + 0.5;
                    let detail = tile_fbm(uw, v, 28, 10, 4, 73);
                    let furrow = ridge.powf(1.35);
                    let dark_bark = [0.16, 0.12, 0.09];
                    let mid_bark = [0.38, 0.30, 0.23];
                    let hi_bark = [0.49, 0.40, 0.32];
                    let col = lerp3(dark_bark, lerp3(mid_bark, hi_bark, detail), furrow);
                    let h = (furrow * 0.74 + detail * 0.26).clamp(0.0, 1.0);
                    let r = (0.86 - furrow * 0.16 + (1.0 - detail) * 0.10).clamp(0.55, 0.98);
                    (col, h, r)
                }
            };

            heights[(y * size + x) as usize] = h;
            diff.put_pixel(x, y, to_rgba8(rgb, 1.0));
            let rv = (r * 255.0) as u8;
            rough.put_pixel(x, y, Rgba([rv, rv, rv, 255]));
        }
    }

    let strength = match style {
        "beech_smooth" | "sakura_lenticel" => 1.6,
        "birch_peeling" => 2.2,
        _ => 3.8,
    };
    let normal = height_to_normal(&heights, size, size, strength, true);

    ProceduralPbrSet {
        diffuse: Arc::new(diff),
        normal: Arc::new(normal),
        roughness: Arc::new(rough),
        translucency: Arc::new(trans),
    }
}

// =========================================================================
// Procedural Botanical Leaf / Needle / Blossom Card Synthesizer (7 Species)
// =========================================================================

fn dist_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    ((dx * dx + dy * dy).sqrt(), h)
}

struct LeafSample {
    alpha: f32,
    color: [f32; 3],
    height: f32,
    roughness: f32,
    translucency: f32,
}

fn eval_single_leaf(
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    angle: f32,
    len: f32,
    wid: f32,
    lobes: f32,
    base_col: [f32; 3],
    tip_col: [f32; 3],
) -> Option<LeafSample> {
    let dx = px - cx;
    let dy = py - cy;
    let ca = angle.cos();
    let sa = angle.sin();
    // Local coords: u along leaf length [0..1], v perpendicular [-1..1]
    let along = dx * ca + dy * sa;
    let across = -dx * sa + dy * ca;
    let u = along / len.max(1e-4);
    if u < -0.05 || u > 1.05 {
        return None;
    }
    let u01 = u.clamp(0.0, 1.0);
    let profile = (u01 * PI).sin().powf(0.72) * (1.0 - 0.18 * u01);
    let lobe_mod = if lobes > 0.5 {
        0.80 + 0.26 * (u01 * PI * lobes).sin().abs()
    } else {
        1.0
    };
    let half_w = wid * 0.5 * profile * lobe_mod;
    let v = across.abs() / half_w.max(1e-4);
    if v > 1.15 {
        return None;
    }

    let edge_aa = smooth(((1.05 - v) / 0.14).clamp(0.0, 1.0)) * smooth(((1.02 - u) / 0.06).clamp(0.0, 1.0)) * smooth(((u + 0.02) / 0.06).clamp(0.0, 1.0));
    if edge_aa <= 0.01 {
        return None;
    }

    // Midrib & chevron lateral veins
    let midrib = (1.0 - (across.abs() / (wid * 0.045)).min(1.0)).powf(2.0);
    let chevron = ((u01 * 9.0 - across.abs() / wid.max(1e-4) * 3.8).fract() - 0.5).abs() * 2.0;
    let vein = (1.0 - smooth((chevron / 0.20).clamp(0.0, 1.0))) * (1.0 - v * 0.65) * 0.35;
    let total_vein = (midrib * 0.75 + vein).min(1.0);

    let mut col = lerp3(base_col, tip_col, u01 * 0.75 + (1.0 - v) * 0.25);
    col = lerp3(col, [col[0] * 1.16 + 0.04, col[1] * 1.18 + 0.05, col[2] * 0.92], total_vein * 0.65);

    let height = 0.5 + (1.0 - v * v) * 0.28 + total_vein * 0.14;
    let roughness = 0.42 + v * 0.18;
    let translucency = (0.72 - total_vein * 0.32).clamp(0.20, 0.92);
    Some(LeafSample { alpha: edge_aa, color: col, height, roughness, translucency })
}

fn synth_leaf_card(style: &str, size: u32) -> ProceduralPbrSet {
    let mut diff = RgbaImage::new(size, size);
    let mut rough = RgbaImage::new(size, size);
    let mut trans = RgbaImage::new(size, size);
    let mut heights = vec![0.5f32; (size * size) as usize];

    for y in 0..size {
        // Flip v so y=0 is top of leaf cluster (tip), y=size-1 is stem base
        let py = 1.0 - (y as f32 + 0.5) / size as f32;
        for x in 0..size {
            let px = (x as f32 + 0.5) / size as f32;
            let n_var = tile_noise(px, py, 16, 16, 43) * 0.08 - 0.04;

            let mut best: Option<LeafSample> = None;
            let mut merge = |cand: Option<LeafSample>| {
                if let Some(c) = cand {
                    if best.as_ref().map(|b| c.alpha > b.alpha * 0.85).unwrap_or(true) {
                        best = Some(c);
                    }
                }
            };

            // Central twig stem
            let stem_col = match style {
                "sakura_blossom" => [0.34, 0.22, 0.20],
                "maple_autumn" => [0.38, 0.21, 0.14],
                _ => [0.28, 0.22, 0.15],
            };
            let (d_stem, h_stem) = dist_segment(px, py, 0.50, 0.03, 0.50, 0.84);
            let stem_w = 0.018 * (1.0 - h_stem * 0.65);
            if d_stem < stem_w * 1.4 {
                let a = smooth(((stem_w * 1.3 - d_stem) / (stem_w * 0.6)).clamp(0.0, 1.0));
                if a > 0.05 {
                    merge(Some(LeafSample {
                        alpha: a,
                        color: stem_col,
                        height: 0.72,
                        roughness: 0.78,
                        translucency: 0.06,
                    }));
                }
            }

            match style {
                "spruce_needles" => {
                    // Dense herringbone conifer needle spray
                    for i in 0..22 {
                        let t = 0.10 + (i as f32 / 21.0) * 0.80;
                        let taper = (1.0 - (t - 0.25).max(0.0) * 0.72).max(0.32);
                        for side in [-1.0f32, 1.0f32] {
                            let sy = t;
                            let sx = 0.50;
                            let ang = PI * 0.5 - side * (0.72 + 0.15 * (i as f32 * 1.7).sin());
                            let nl = 0.28 * taper;
                            let ex = sx + ang.cos() * nl;
                            let ey = sy + ang.sin() * nl;
                            let (d, ht) = dist_segment(px, py, sx, sy, ex, ey);
                            let nw = 0.016 * (1.0 - ht * 0.5);
                            if d < nw * 1.3 {
                                let a = smooth(((nw * 1.25 - d) / (nw * 0.65)).clamp(0.0, 1.0));
                                let c = lerp3([0.14, 0.29, 0.15], [0.26, 0.44, 0.22], ht * 0.7 + t * 0.3);
                                merge(Some(LeafSample { alpha: a, color: c, height: 0.65, roughness: 0.56, translucency: 0.38 }));
                            }
                        }
                    }
                    // Tip needle tuft
                    for k in -2..=2 {
                        let ang = PI * 0.5 + k as f32 * 0.22;
                        let (d, ht) = dist_segment(px, py, 0.50, 0.82, 0.50 + ang.cos() * 0.14, 0.82 + ang.sin() * 0.14);
                        if d < 0.015 {
                            let a = smooth(((0.015 - d) / 0.007).clamp(0.0, 1.0));
                            merge(Some(LeafSample {
                                alpha: a,
                                color: lerp3([0.18, 0.35, 0.17], [0.30, 0.49, 0.24], ht),
                                height: 0.68,
                                roughness: 0.54,
                                translucency: 0.42,
                            }));
                        }
                    }
                }
                "sakura_blossom" => {
                    // 5 cherry blossom clusters along twig + spring leaves
                    let flowers = [
                        (0.32f32, 0.34f32, 0.14f32, 0.2f32),
                        (0.68, 0.38, 0.14, 0.8),
                        (0.30, 0.62, 0.15, 0.5),
                        (0.70, 0.66, 0.13, 1.1),
                        (0.50, 0.82, 0.15, 0.1),
                        (0.50, 0.52, 0.14, 0.6),
                    ];
                    // Accent green buds
                    for &(lx, ly, ang) in &[(0.46, 0.22, 2.2), (0.54, 0.24, 0.9), (0.48, 0.46, 2.4)] {
                        merge(eval_single_leaf(px, py, lx, ly, ang, 0.20, 0.10, 0.0, [0.32, 0.52, 0.24], [0.46, 0.68, 0.32]));
                    }
                    for &(fx, fy, fr, rot) in &flowers {
                        let dx = px - fx;
                        let dy = py - fy;
                        let r = (dx * dx + dy * dy).sqrt();
                        if r < fr * 1.15 {
                            let theta = dy.atan2(dx) + rot;
                            let petal_wave = (theta * 5.0).cos() * 0.5 + 0.5;
                            let notch = 1.0 - 0.16 * (theta * 10.0).cos().max(0.0);
                            let rad = fr * (0.58 + 0.42 * petal_wave) * notch;
                            if r < rad * 1.08 {
                                let a = smooth(((rad * 1.05 - r) / (fr * 0.16)).clamp(0.0, 1.0));
                                let center_t = (r / fr).clamp(0.0, 1.0);
                                let col = if center_t < 0.24 {
                                    lerp3([0.92, 0.72, 0.28], [0.95, 0.48, 0.60], center_t / 0.24)
                                } else {
                                    lerp3([0.98, 0.72, 0.82], [1.0, 0.91, 0.94], ((center_t - 0.24) / 0.76).powf(0.8))
                                };
                                merge(Some(LeafSample {
                                    alpha: a,
                                    color: col,
                                    height: 0.6 + (1.0 - center_t) * 0.25,
                                    roughness: 0.36,
                                    translucency: 0.85,
                                }));
                            }
                        }
                    }
                }
                "maple_autumn" => {
                    // Palmate 5-point autumn maple cluster (fiery crimson -> amber gold)
                    let leaves = [
                        (0.49f32, 0.36f32, PI * 0.5, 0.34f32, 0.16f32, [0.76, 0.16, 0.10], [0.94, 0.56, 0.16]),
                        (0.49, 0.36, PI * 0.5 - 0.65, 0.30, 0.14, [0.80, 0.22, 0.10], [0.96, 0.64, 0.18]),
                        (0.49, 0.36, PI * 0.5 + 0.65, 0.30, 0.14, [0.72, 0.15, 0.11], [0.92, 0.48, 0.15]),
                        (0.49, 0.34, PI * 0.5 - 1.25, 0.22, 0.11, [0.68, 0.18, 0.10], [0.88, 0.46, 0.16]),
                        (0.49, 0.34, PI * 0.5 + 1.25, 0.22, 0.11, [0.68, 0.18, 0.10], [0.88, 0.46, 0.16]),
                        (0.50, 0.62, PI * 0.5 - 0.35, 0.26, 0.14, [0.84, 0.30, 0.11], [0.97, 0.74, 0.22]),
                        (0.50, 0.62, PI * 0.5 + 0.38, 0.26, 0.14, [0.78, 0.20, 0.12], [0.95, 0.62, 0.18]),
                    ];
                    for &(cx, cy, ang, l, w, c0, c1) in &leaves {
                        merge(eval_single_leaf(px, py, cx, cy, ang, l, w, 3.0, c0, c1));
                    }
                }
                "palm_frond" | "fern_blade" => {
                    let is_fern = style == "fern_blade";
                    let n_pairs = if is_fern { 14 } else { 18 };
                    let c0 = if is_fern { [0.18, 0.42, 0.16] } else { [0.22, 0.44, 0.18] };
                    let c1 = if is_fern { [0.36, 0.64, 0.24] } else { [0.40, 0.58, 0.22] };
                    for i in 0..n_pairs {
                        let t = 0.08 + (i as f32 / (n_pairs - 1) as f32) * 0.84;
                        let env = (t * PI).sin().powf(0.65);
                        let blade_l = (if is_fern { 0.34 } else { 0.44 }) * env.max(0.18);
                        let blade_w = if is_fern { 0.068 * env.max(0.35) } else { 0.042 };
                        for side in [-1.0f32, 1.0f32] {
                            let ang = PI * 0.5 - side * (1.12 - t * 0.35);
                            merge(eval_single_leaf(px, py, 0.50, t, ang, blade_l, blade_w, 0.0, c0, c1));
                        }
                    }
                }
                "birch_leaves" => {
                    let sprig = [
                        (0.49, 0.20, PI * 0.5 - 0.75, 0.26, 0.16),
                        (0.51, 0.24, PI * 0.5 + 0.72, 0.26, 0.16),
                        (0.49, 0.44, PI * 0.5 - 0.65, 0.28, 0.17),
                        (0.51, 0.48, PI * 0.5 + 0.68, 0.27, 0.17),
                        (0.49, 0.66, PI * 0.5 - 0.48, 0.24, 0.15),
                        (0.51, 0.68, PI * 0.5 + 0.46, 0.24, 0.15),
                        (0.50, 0.76, PI * 0.5, 0.22, 0.14),
                    ];
                    for &(cx, cy, ang, l, w) in &sprig {
                        merge(eval_single_leaf(px, py, cx, cy, ang, l, w, 0.0, [0.34, 0.56, 0.20], [0.58, 0.76, 0.30]));
                    }
                }
                "ivy_heart" => {
                    // Glossy 3-lobed emerald English Ivy trailing spray
                    let ivies = [
                        (0.48f32, 0.20f32, PI * 0.5 - 0.92, 0.28f32, 0.24f32),
                        (0.52, 0.26, PI * 0.5 + 0.90, 0.28, 0.24),
                        (0.48, 0.46, PI * 0.5 - 0.72, 0.30, 0.26),
                        (0.52, 0.52, PI * 0.5 + 0.74, 0.29, 0.25),
                        (0.49, 0.72, PI * 0.5 - 0.35, 0.25, 0.22),
                        (0.51, 0.75, PI * 0.5 + 0.32, 0.24, 0.21),
                    ];
                    for &(cx, cy, ang, l, w) in &ivies {
                        merge(eval_single_leaf(px, py, cx, cy, ang, l, w, 3.0, [0.10, 0.32, 0.14], [0.22, 0.50, 0.20]));
                    }
                }
                "boxwood_dense" => {
                    // Tight dense rounded ornamental hedge cluster
                    let pairs = [
                        (0.46, 0.14, PI * 0.5 - 1.0, 0.19, 0.13), (0.54, 0.16, PI * 0.5 + 1.0, 0.19, 0.13),
                        (0.44, 0.30, PI * 0.5 - 0.85, 0.22, 0.15), (0.56, 0.32, PI * 0.5 + 0.85, 0.22, 0.15),
                        (0.43, 0.46, PI * 0.5 - 0.70, 0.23, 0.15), (0.57, 0.48, PI * 0.5 + 0.70, 0.23, 0.15),
                        (0.45, 0.62, PI * 0.5 - 0.55, 0.21, 0.14), (0.55, 0.64, PI * 0.5 + 0.55, 0.21, 0.14),
                        (0.48, 0.76, PI * 0.5 - 0.25, 0.18, 0.12), (0.52, 0.78, PI * 0.5 + 0.25, 0.18, 0.12),
                        (0.32, 0.42, PI * 0.5 - 1.15, 0.20, 0.14), (0.68, 0.44, PI * 0.5 + 1.15, 0.20, 0.14),
                    ];
                    for &(cx, cy, ang, l, w) in &pairs {
                        merge(eval_single_leaf(px, py, cx, cy, ang, l, w, 0.0, [0.14, 0.36, 0.13], [0.34, 0.60, 0.22]));
                    }
                }
                "rose_foliage" => {
                    // Glossy compound rose leaves with subtle reddish-bronze new-growth tips
                    let sprig = [
                        (0.48, 0.22, PI * 0.5 - 0.95, 0.27, 0.16),
                        (0.52, 0.24, PI * 0.5 + 0.95, 0.27, 0.16),
                        (0.48, 0.48, PI * 0.5 - 0.78, 0.29, 0.17),
                        (0.52, 0.50, PI * 0.5 + 0.78, 0.29, 0.17),
                        (0.50, 0.68, PI * 0.5, 0.28, 0.17),
                    ];
                    for &(cx, cy, ang, l, w) in &sprig {
                        merge(eval_single_leaf(px, py, cx, cy, ang, l, w, 6.0, [0.13, 0.32, 0.14], [0.32, 0.44, 0.18]));
                    }
                }
                "hanging_moss" => {
                    // Wispy cascading Spanish moss / lichen tendrils hanging from top to bottom
                    for s in 0..9 {
                        let sx = 0.20 + (s as f32 / 8.0) * 0.60;
                        let wave = (py * 14.0 + s as f32 * 1.9).sin() * 0.032;
                        let dx = (px - (sx + wave)).abs();
                        let len_env = (1.0 - (1.0 - py) * (0.45 + 0.55 * ((s * 37) % 5) as f32 / 4.0)).clamp(0.0, 1.0);
                        let tw = 0.022 * (0.4 + 0.6 * (py * 22.0 + s as f32).sin().abs()) * len_env;
                        if dx < tw * 1.4 && py > 0.08 {
                            let a = smooth(((tw * 1.3 - dx) / (tw * 0.7).max(0.004)).clamp(0.0, 1.0)) * smooth(((py - 0.08) / 0.15).clamp(0.0, 1.0));
                            if a > 0.08 {
                                let col = lerp3([0.36, 0.46, 0.32], [0.64, 0.72, 0.56], py * 0.6 + tile_noise(px, py, 12, 12, 71) * 0.4);
                                merge(Some(LeafSample { alpha: a, color: col, height: 0.60, roughness: 0.85, translucency: 0.55 }));
                            }
                        }
                    }
                }
                "rose_bloom" => {
                    // Layered crimson-velvet spiral rose rosette + emerald sepal leaves
                    for &(ang, l, w) in &[(0.4, 0.38, 0.16), (2.5, 0.38, 0.16), (4.6, 0.38, 0.16), (1.4, 0.34, 0.15), (3.5, 0.34, 0.15)] {
                        merge(eval_single_leaf(px, py, 0.5, 0.5, ang, l, w, 0.0, [0.12, 0.34, 0.14], [0.22, 0.48, 0.18]));
                    }
                    let dx = px - 0.5;
                    let dy = py - 0.5;
                    let r = (dx * dx + dy * dy).sqrt();
                    let theta = dy.atan2(dx);
                    if r < 0.37 {
                        let ring1 = 0.33 + 0.032 * (theta * 5.0).cos();
                        let spiral = ((r * 26.0 - theta * 1.6).sin() * 0.5 + 0.5).powf(0.8);
                        let a = smooth(((ring1 - r) / 0.035).clamp(0.0, 1.0));
                        if a > 0.04 {
                            let core_dark = lerp3([0.42, 0.03, 0.09], [0.88, 0.12, 0.24], (r / 0.32).clamp(0.0, 1.0));
                            let col = lerp3(core_dark, [0.98, 0.38, 0.48], spiral * 0.55);
                            merge(Some(LeafSample { alpha: a, color: col, height: 0.58 + spiral * 0.30, roughness: 0.38, translucency: 0.72 }));
                        }
                    }
                }
                "wisteria_raceme" => {
                    // Cascading lavender-violet-white pendulous Wisteria raceme
                    let mut seed_i = 0u32;
                    for row in 0..11 {
                        let t = row as f32 / 10.0; // 0 = base/top, 1 = tip
                        let cy = 0.88 - t * 0.78;
                        let spread = (1.0 - t * 0.72) * 0.18;
                        let buds = if row < 7 { 3 } else { 2 };
                        for b in 0..buds {
                            seed_i += 1;
                            let bx = 0.50 + ((b as f32 / (buds - 1).max(1) as f32) - 0.5) * 2.0 * spread
                                + ((seed_i as f32 * 2.3).sin() * 0.03);
                            let by = cy + ((seed_i as f32 * 3.1).cos() * 0.025);
                            let fr = (0.075 - t * 0.022).max(0.042);
                            let dx = (px - bx) * 1.15;
                            let dy = py - by;
                            let r = (dx * dx + dy * dy).sqrt();
                            if r < fr {
                                let a = smooth(((fr - r) / (fr * 0.28)).clamp(0.0, 1.0));
                                let col = lerp3(
                                    lerp3([0.46, 0.30, 0.82], [0.76, 0.62, 0.96], t * 0.65 + (r / fr) * 0.35),
                                    [0.98, 0.94, 1.0],
                                    (1.0 - (dy / fr + 0.5).clamp(0.0, 1.0)) * 0.45,
                                );
                                merge(Some(LeafSample { alpha: a, color: col, height: 0.65 + (1.0 - r / fr) * 0.25, roughness: 0.35, translucency: 0.86 }));
                            }
                        }
                    }
                }
                "hydrangea_cluster" => {
                    // Dense spherical sky-blue / periwinkle / lilac 4-petal hydrangea umbel
                    let florets = [
                        (0.50f32, 0.52f32, 0.13f32, 0.2f32, 0.0f32),
                        (0.32, 0.54, 0.125, 0.8, 0.3), (0.68, 0.54, 0.125, 0.5, 0.6),
                        (0.40, 0.70, 0.125, 1.1, 0.8), (0.60, 0.70, 0.125, 0.3, 0.2),
                        (0.38, 0.36, 0.12, 0.6, 0.5), (0.62, 0.36, 0.12, 1.3, 0.9),
                        (0.24, 0.42, 0.11, 0.4, 0.7), (0.76, 0.42, 0.11, 0.9, 0.4),
                        (0.50, 0.80, 0.115, 0.7, 0.1), (0.50, 0.28, 0.11, 1.0, 0.5),
                    ];
                    for &(fx, fy, fr, rot, hue_mix) in &florets {
                        let dx = px - fx;
                        let dy = py - fy;
                        let r = (dx * dx + dy * dy).sqrt();
                        if r < fr * 1.1 {
                            let theta = dy.atan2(dx) + rot;
                            let rad = fr * (0.55 + 0.45 * (theta * 4.0).cos().abs());
                            if r < rad {
                                let a = smooth(((rad - r) / (fr * 0.18)).clamp(0.0, 1.0));
                                let base = lerp3([0.44, 0.66, 0.98], [0.74, 0.58, 0.96], hue_mix);
                                let col = if r < fr * 0.20 {
                                    [0.95, 0.96, 0.82]
                                } else {
                                    lerp3(base, [0.92, 0.95, 1.0], (r / fr) * 0.35)
                                };
                                merge(Some(LeafSample { alpha: a, color: col, height: 0.62 + (1.0 - r / fr) * 0.26, roughness: 0.38, translucency: 0.80 }));
                            }
                        }
                    }
                }
                "daisy_meadow" => {
                    // Crisp white multi-petal daisies + golden centers + green meadow leaves
                    for &(cx, cy, ang) in &[(0.48, 0.18, 2.2), (0.52, 0.20, 0.9), (0.46, 0.40, 2.5), (0.54, 0.42, 0.6)] {
                        merge(eval_single_leaf(px, py, cx, cy, ang, 0.26, 0.11, 0.0, [0.20, 0.46, 0.16], [0.34, 0.64, 0.22]));
                    }
                    for &(fx, fy, fr) in &[(0.50f32, 0.72f32, 0.20f32), (0.28, 0.50, 0.14), (0.72, 0.52, 0.14)] {
                        let dx = px - fx;
                        let dy = py - fy;
                        let r = (dx * dx + dy * dy).sqrt();
                        if r < fr * 1.08 {
                            let theta = dy.atan2(dx);
                            let rad = fr * (0.46 + 0.54 * (theta * 11.0).cos().abs().powf(0.65));
                            if r < rad {
                                let a = smooth(((rad - r) / (fr * 0.12)).clamp(0.0, 1.0));
                                let col = if r < fr * 0.30 {
                                    lerp3([0.96, 0.72, 0.08], [0.82, 0.50, 0.04], r / (fr * 0.30))
                                } else {
                                    lerp3([0.94, 0.96, 0.98], [1.0, 1.0, 1.0], (r / fr).clamp(0.0, 1.0))
                                };
                                merge(Some(LeafSample { alpha: a, color: col, height: 0.66 + (1.0 - r / fr) * 0.22, roughness: 0.36, translucency: 0.78 }));
                            }
                        }
                    }
                }
                "sunflower_head" => {
                    // Radiant golden sunflower double-petal ring + dark spiral seed disc
                    let dx = px - 0.5;
                    let dy = py - 0.5;
                    let r = (dx * dx + dy * dy).sqrt();
                    let theta = dy.atan2(dx);
                    if r < 0.47 {
                        let rad = 0.28 + 0.18 * (theta * 16.0).cos().abs().powf(0.6);
                        if r < rad {
                            let a = smooth(((rad - r) / 0.03).clamp(0.0, 1.0));
                            let col = if r < 0.21 {
                                let seeds = ((r * 62.0 + theta * 5.0).sin() * (r * 62.0 - theta * 8.0).cos()).abs();
                                lerp3([0.16, 0.10, 0.05], [0.40, 0.26, 0.09], seeds * 0.8 + (r / 0.21) * 0.2)
                            } else {
                                lerp3([0.92, 0.58, 0.05], [1.0, 0.86, 0.14], ((r - 0.21) / 0.25).clamp(0.0, 1.0))
                            };
                            merge(Some(LeafSample { alpha: a, color: col, height: 0.58 + (1.0 - r * 1.5).clamp(0.0, 0.35), roughness: 0.45, translucency: 0.65 }));
                        }
                    }
                }
                "lavender_spike" => {
                    // Tall fragrant purple lavender flower spike whorls + silvery stem
                    for i in 0..9 {
                        let t = i as f32 / 8.0;
                        let cy = 0.34 + t * 0.56;
                        let w_rad = (0.095 * (1.0 - t * 0.45)).max(0.045);
                        for side in [-1.0f32, 0.0, 1.0] {
                            let bx = 0.50 + side * w_rad * 0.55;
                            let dx = (px - bx) * 1.2;
                            let dy = (py - cy) * 0.85;
                            let r = (dx * dx + dy * dy).sqrt();
                            if r < w_rad {
                                let a = smooth(((w_rad - r) / (w_rad * 0.26)).clamp(0.0, 1.0));
                                let col = lerp3([0.38, 0.22, 0.72], [0.70, 0.54, 0.96], (1.0 - r / w_rad) * 0.7 + t * 0.3);
                                merge(Some(LeafSample { alpha: a, color: col, height: 0.65 + (1.0 - r / w_rad) * 0.25, roughness: 0.44, translucency: 0.72 }));
                            }
                        }
                    }
                    for side in [-1.0f32, 1.0] {
                        merge(eval_single_leaf(px, py, 0.50, 0.12, PI * 0.5 - side * 0.35, 0.28, 0.045, 0.0, [0.34, 0.46, 0.38], [0.50, 0.62, 0.52]));
                    }
                }
                _ => {
                    // oak_cluster (rich multi-leaf lobed hardwood sprig)
                    let sprig = [
                        (0.49, 0.18, PI * 0.5 - 0.85, 0.30, 0.19),
                        (0.51, 0.22, PI * 0.5 + 0.82, 0.30, 0.19),
                        (0.49, 0.42, PI * 0.5 - 0.68, 0.33, 0.21),
                        (0.51, 0.46, PI * 0.5 + 0.64, 0.32, 0.20),
                        (0.49, 0.64, PI * 0.5 - 0.42, 0.28, 0.18),
                        (0.51, 0.66, PI * 0.5 + 0.42, 0.28, 0.18),
                        (0.50, 0.72, PI * 0.5, 0.26, 0.17),
                    ];
                    for &(cx, cy, ang, l, w) in &sprig {
                        merge(eval_single_leaf(px, py, cx, cy, ang, l, w, 5.0, [0.20, 0.40, 0.15], [0.36, 0.58, 0.22]));
                    }
                }
            }

            if let Some(s) = best {
                let c = [s.color[0] + n_var, s.color[1] + n_var, s.color[2] + n_var * 0.5];
                diff.put_pixel(x, y, to_rgba8(c, s.alpha));
                let rv = (s.roughness.clamp(0.1, 1.0) * 255.0) as u8;
                rough.put_pixel(x, y, Rgba([rv, rv, rv, 255]));
                let tv = (s.translucency.clamp(0.0, 1.0) * 255.0) as u8;
                trans.put_pixel(x, y, Rgba([tv, tv, tv, 255]));
                heights[(y * size + x) as usize] = s.height;
            } else {
                // Edge-bleed green/pink RGB under alpha=0 so bilinear mipmapping never bleeds black halos!
                let bleed = match style {
                    "sakura_blossom" => [0.96, 0.78, 0.84],
                    "rose_bloom" => [0.84, 0.14, 0.26],
                    "wisteria_raceme" | "lavender_spike" => [0.62, 0.46, 0.88],
                    "hydrangea_cluster" => [0.56, 0.70, 0.96],
                    "daisy_meadow" => [0.96, 0.96, 0.94],
                    "sunflower_head" => [0.96, 0.74, 0.12],
                    "hanging_moss" => [0.50, 0.58, 0.44],
                    "maple_autumn" => [0.84, 0.34, 0.14],
                    "spruce_needles" => [0.18, 0.34, 0.17],
                    _ => [0.26, 0.46, 0.18],
                };
                diff.put_pixel(x, y, to_rgba8(bleed, 0.0));
                rough.put_pixel(x, y, Rgba([140, 140, 140, 255]));
                trans.put_pixel(x, y, Rgba([120, 120, 120, 255]));
                heights[(y * size + x) as usize] = 0.5;
            }
        }
    }

    let normal = height_to_normal(&heights, size, size, 2.4, false);
    ProceduralPbrSet {
        diffuse: Arc::new(diff),
        normal: Arc::new(normal),
        roughness: Arc::new(rough),
        translucency: Arc::new(trans),
    }
}
