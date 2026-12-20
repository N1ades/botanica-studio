//! Zero-asset built-in 512×512 procedural PBR texture synthesizer (Diffuse, Normal, Roughness, Translucency).
//! Fast bounding-box twig/leaf stamping + automatic edge-bleed alpha dilation (zero mipmap halos).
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
    "proc://bark/wood_pergola",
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
    "proc://leaf/lily_pad",
    "proc://leaf/sunflower_cordate",
    "proc://leaf/hydrangea_broad",
    "proc://leaf/meadow_grass",
    "proc://leaf/lavender_needles",
    "proc://leaf/wisteria_pinnate",
    "proc://leaf/tropical_canopy",
    "proc://leaf/monstera_fenestrated",
    "proc://leaf/wheat_ear",
    "proc://leaf/pampas_plume",
    "proc://leaf/tomato_pinnate",
    "proc://leaf/pumpkin_lobed",
    "proc://leaf/carrot_feathery",
    "proc://leaf/cabbage_veined",
    "proc://leaf/basil_cupped",
    "proc://leaf/rosemary_needles",
    "proc://leaf/corn_blade",
    "proc://leaf/corn_tassel",
    "proc://leaf/orchid_strap",
    "proc://leaf/strawberry_trifoliate",
    "proc://leaf/snake_leaf",
];

pub const PROC_FLOWER_URIS: &[&str] = &[
    "proc://flower/rose_bloom",
    "proc://flower/wisteria_raceme",
    "proc://flower/hydrangea_cluster",
    "proc://flower/daisy_meadow",
    "proc://flower/sunflower_head",
    "proc://flower/lavender_spike",
    "proc://flower/petal_soft",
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

    let generated = synthesize_set_uncached(&key, 512)?;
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
fn hash1(i: u32) -> f32 {
    let mut n = i.wrapping_mul(747796405).wrapping_add(2891336453);
    n = ((n >> ((n >> 28) + 4)) ^ n).wrapping_mul(277803737);
    n ^= n >> 22;
    (n & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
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
fn scale3(c: [f32; 3], k: f32) -> [f32; 3] {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0)]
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
// Procedural Tileable 512x512 PBR Bark Synthesizer (8 Botanical Species)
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
                    let band = smooth((lenticel - 0.58) / 0.14);
                    let dark_patch = smooth((tile_fbm(u, v, 3, 6, 3, 307) - 0.68) / 0.16);
                    let peel = (tile_noise(u, v, 4, 18, 409) - 0.5).abs() * 2.0;
                    let base = lerp3([0.78, 0.76, 0.72], [0.93, 0.91, 0.87], paper);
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
                    let scale_col = lerp3([0.40, 0.25, 0.16], [0.58, 0.37, 0.23], grain);
                    let col = lerp3(scale_col, [0.16, 0.10, 0.08], crack * 0.82);
                    let h = (0.75 - crack * 0.55 + grain * 0.16).clamp(0.0, 1.0);
                    let r = (0.72 + crack * 0.22).clamp(0.55, 0.98);
                    (col, h, r)
                }
                "beech_smooth" => {
                    let subtle = tile_fbm(u, v, 8, 16, 4, 701);
                    let rings = (v * TAU * 10.0 + subtle * 3.0).sin() * 0.5 + 0.5;
                    let lichen = smooth((tile_fbm(u, v, 6, 6, 3, 733) - 0.66) / 0.15);
                    let base = lerp3([0.48, 0.47, 0.44], [0.62, 0.60, 0.57], subtle * 0.7 + rings * 0.3);
                    let col = lerp3(base, [0.52, 0.58, 0.46], lichen * 0.42);
                    let h = (0.55 + subtle * 0.18 + rings * 0.06).clamp(0.0, 1.0);
                    let r = (0.64 + lichen * 0.18).clamp(0.48, 0.92);
                    (col, h, r)
                }
                "sakura_lenticel" => {
                    let sheen = tile_fbm(u, v, 8, 14, 4, 809);
                    let lent = smooth((tile_fbm(u, v, 4, 38, 3, 853) - 0.60) / 0.14);
                    let base = lerp3([0.32, 0.22, 0.20], [0.46, 0.31, 0.27], sheen);
                    let col = lerp3(base, [0.62, 0.45, 0.36], lent * 0.74);
                    let h = (0.55 + lent * 0.26 + sheen * 0.10).clamp(0.0, 1.0);
                    let r = (0.52 + (1.0 - lent) * 0.16).clamp(0.38, 0.86);
                    (col, h, r)
                }
                "mossy_ancient" => {
                    let ridge = (uw * TAU * 12.0 + tile_fbm(uw, v, 8, 4, 3, 911) * 5.2).sin() * 0.5 + 0.5;
                    let fine = tile_fbm(uw, v, 28, 14, 4, 947);
                    let crevice = (1.0 - ridge).powf(1.8);
                    let moss = smooth((tile_fbm(u, v, 5, 5, 4, 991) + crevice * 0.32 - 0.60) / 0.18);
                    let bark = lerp3([0.20, 0.16, 0.12], [0.44, 0.37, 0.30], ridge * 0.72 + fine * 0.28);
                    let col = lerp3(bark, [0.26, 0.44, 0.18], moss * 0.82);
                    let h = (ridge * 0.68 + fine * 0.22 + moss * 0.12).clamp(0.0, 1.0);
                    let r = (0.76 + crevice * 0.18 + moss * 0.10).clamp(0.58, 0.98);
                    (col, h, r)
                }
                "vine_green" => {
                    let fiber = (uw * TAU * 16.0 + tile_fbm(uw, v, 6, 8, 3, 1013) * 3.0).sin() * 0.5 + 0.5;
                    let fine = tile_fbm(u, v, 14, 18, 4, 1049);
                    let woody = smooth((tile_fbm(u, v, 4, 4, 3, 1087) - 0.54) / 0.28);
                    let green_stem = lerp3([0.22, 0.38, 0.14], [0.38, 0.54, 0.22], fiber * 0.65 + fine * 0.35);
                    let col = lerp3(green_stem, [0.42, 0.33, 0.22], woody * 0.55);
                    let h = (0.45 + fiber * 0.32 + fine * 0.18).clamp(0.0, 1.0);
                    let r = (0.54 + woody * 0.26).clamp(0.40, 0.90);
                    (col, h, r)
                }
                "wood_pergola" => {
                    let grain = (v * TAU * 22.0 + tile_fbm(u, v, 4, 16, 4, 1123) * 4.5).sin() * 0.5 + 0.5;
                    let knot = tile_fbm(u, v, 6, 12, 3, 1171);
                    let col = lerp3([0.32, 0.24, 0.17], [0.54, 0.42, 0.30], grain * 0.65 + knot * 0.35);
                    let h = (0.45 + grain * 0.35 + knot * 0.18).clamp(0.0, 1.0);
                    let r = (0.72 + (1.0 - grain) * 0.18).clamp(0.55, 0.95);
                    (col, h, r)
                }
                _ => {
                    // oak_fissured (deep contrasted furrowed hardwood bark)
                    let ridge = (uw * TAU * 13.0 + tile_fbm(uw, v, 8, 4, 4, 41) * 5.5).sin() * 0.5 + 0.5;
                    let detail = tile_fbm(uw, v, 32, 12, 4, 73);
                    let furrow = ridge.powf(1.3);
                    let dark_bark = [0.20, 0.15, 0.11];
                    let mid_bark = [0.44, 0.36, 0.28];
                    let hi_bark = [0.58, 0.49, 0.39];
                    let col = lerp3(dark_bark, lerp3(mid_bark, hi_bark, detail), furrow);
                    let h = (furrow * 0.74 + detail * 0.26).clamp(0.0, 1.0);
                    let r = (0.88 - furrow * 0.20 + (1.0 - detail) * 0.10).clamp(0.55, 0.98);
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
        "beech_smooth" | "sakura_lenticel" => 1.8,
        "birch_peeling" => 2.5,
        _ => 4.2,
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
// Fast Bounding-Box Stamped 512x512 Botanical Foliage & Flower Canvas
// =========================================================================

struct LeafCanvas {
    w: usize,
    h: usize,
    rgb: Vec<[f32; 3]>,
    alpha: Vec<f32>,
    height: Vec<f32>,
    rough: Vec<f32>,
    trans: Vec<f32>,
}

impl LeafCanvas {
    fn new(size: u32) -> Self {
        let n = (size * size) as usize;
        Self {
            w: size as usize,
            h: size as usize,
            rgb: vec![[0.0; 3]; n],
            alpha: vec![0.0; n],
            height: vec![0.5; n],
            rough: vec![0.52; n],
            trans: vec![0.50; n],
        }
    }

    #[inline]
    fn px_to_uv(&self, ix: usize, iy: usize) -> (f32, f32) {
        let px = (ix as f32 + 0.5) / self.w as f32;
        let py = 1.0 - (iy as f32 + 0.5) / self.h as f32;
        (px, py)
    }

    #[inline]
    fn uv_bounds(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> (usize, usize, usize, usize) {
        let x0 = ((min_x * self.w as f32).floor() as i32).clamp(0, self.w as i32 - 1) as usize;
        let x1 = ((max_x * self.w as f32).ceil() as i32).clamp(0, self.w as i32 - 1) as usize;
        // Note py = 1 - y/h => min_y corresponds to larger iy
        let y0 = (((1.0 - max_y) * self.h as f32).floor() as i32).clamp(0, self.h as i32 - 1) as usize;
        let y1 = (((1.0 - min_y) * self.h as f32).ceil() as i32).clamp(0, self.h as i32 - 1) as usize;
        (x0, x1, y0, y1)
    }

    #[inline]
    fn blend_pixel(&mut self, ix: usize, iy: usize, col: [f32; 3], a: f32, h: f32, r: f32, t: f32) {
        if a <= 0.01 {
            return;
        }
        let idx = iy * self.w + ix;
        let dst_a = self.alpha[idx];
        let out_a = (a + dst_a * (1.0 - a)).clamp(0.0, 1.0);
        if out_a <= 1e-4 {
            return;
        }
        // Subtle AO darkening of underlying pixel when a higher leaf overlaps it
        let inv = 1.0 / out_a;
        for c in 0..3 {
            self.rgb[idx][c] = (col[c] * a + self.rgb[idx][c] * dst_a * (1.0 - a)) * inv;
        }
        self.alpha[idx] = out_a;
        self.height[idx] = h * a + self.height[idx] * (1.0 - a);
        self.rough[idx] = r * a + self.rough[idx] * (1.0 - a);
        self.trans[idx] = t * a + self.trans[idx] * (1.0 - a);
    }

    fn stamp_twig(&mut self, ax: f32, ay: f32, bx: f32, by: f32, w0: f32, w1: f32, col: [f32; 3]) {
        let pad = w0.max(w1) * 1.6 + 0.008;
        let (x0, x1, y0, y1) = self.uv_bounds(ax.min(bx) - pad, ax.max(bx) + pad, ay.min(by) - pad, ay.max(by) + pad);
        let bax = bx - ax;
        let bay = by - ay;
        let denom = (bax * bax + bay * bay).max(1e-6);
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let (px, py) = self.px_to_uv(ix, iy);
                let h = (((px - ax) * bax + (py - ay) * bay) / denom).clamp(0.0, 1.0);
                let dx = px - (ax + bax * h);
                let dy = py - (ay + bay * h);
                let d = (dx * dx + dy * dy).sqrt();
                let w = w0 + (w1 - w0) * h;
                if d < w * 1.35 {
                    let a = smooth((w * 1.30 - d) / (w * 0.55).max(0.002));
                    let shade = 0.85 + 0.30 * (1.0 - (d / w.max(1e-4)).min(1.0));
                    self.blend_pixel(ix, iy, scale3(col, shade), a, 0.72, 0.78, 0.06);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stamp_leaf(
        &mut self,
        cx: f32,
        cy: f32,
        angle: f32,
        len: f32,
        wid: f32,
        lobes: f32,
        serrate: f32,
        shape_pow: f32,
        base_col: [f32; 3],
        tip_col: [f32; 3],
        rough_base: f32,
        vein_bright: f32,
    ) {
        let ca = angle.cos();
        let sa = angle.sin();
        let rad = len.hypot(wid * 0.65) + 0.015;
        let min_x = cx.min(cx + ca * len) - wid * 0.7 - 0.01;
        let max_x = cx.max(cx + ca * len) + wid * 0.7 + 0.01;
        let min_y = cy.min(cy + sa * len) - wid * 0.7 - 0.01;
        let max_y = cy.max(cy + sa * len) + wid * 0.7 + 0.01;
        let _ = rad;
        let (x0, x1, y0, y1) = self.uv_bounds(min_x, max_x, min_y, max_y);

        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let (px, py) = self.px_to_uv(ix, iy);
                let dx = px - cx;
                let dy = py - cy;
                let along = dx * ca + dy * sa;
                let across = -dx * sa + dy * ca;
                let u = along / len.max(1e-4);
                if u < -0.04 || u > 1.04 {
                    continue;
                }
                let u01 = u.clamp(0.0, 1.0);
                let mut profile = (u01 * PI).sin().powf(shape_pow) * (1.0 - 0.14 * u01);
                if lobes > 0.5 {
                    profile *= 0.76 + 0.30 * (u01 * PI * lobes).sin().abs();
                }
                if serrate > 0.5 {
                    let teeth = ((u01 * serrate).fract() - 0.5).abs() * 2.0;
                    profile *= 0.89 + 0.13 * teeth;
                }
                let half_w = wid * 0.5 * profile;
                let v = across.abs() / half_w.max(1e-4);
                if v > 1.12 {
                    continue;
                }
                let aa = smooth((1.04 - v) / 0.13) * smooth((1.02 - u) / 0.05) * smooth((u + 0.02) / 0.05);
                if aa <= 0.01 {
                    continue;
                }
                let midrib = (1.0 - (across.abs() / (wid * 0.036)).min(1.0)).powf(2.0);
                let chevron = ((u01 * 8.5 - across.abs() / wid.max(1e-4) * 3.4).fract() - 0.5).abs() * 2.0;
                let vein = (1.0 - smooth(chevron / 0.22)) * (1.0 - v * 0.65) * 0.38;
                let total_vein = (midrib * 0.75 + vein).min(1.0);

                // Subtle 3D leaf half-fold shading (one half slightly warmer/brighter across midrib)
                let fold_sh = if across > 0.0 { 1.04 } else { 0.96 };
                let mut col = scale3(lerp3(base_col, tip_col, u01 * 0.72 + (1.0 - v) * 0.28), fold_sh);
                col = lerp3(
                    col,
                    [col[0] * 1.15 + 0.04 * vein_bright, col[1] * 1.18 + 0.05 * vein_bright, col[2] * 0.94 + 0.03 * vein_bright],
                    total_vein * 0.58,
                );
                let h = 0.50 + (1.0 - v * v) * 0.28 + total_vein * 0.16;
                let r = (rough_base + v * 0.14 - total_vein * 0.06).clamp(0.18, 0.88);
                let t = (0.76 - total_vein * 0.35).clamp(0.20, 0.92);
                self.blend_pixel(ix, iy, col, aa, h, r, t);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stamp_floret(&mut self, fx: f32, fy: f32, fr: f32, petals: f32, rot: f32, center_col: [f32; 3], outer_col: [f32; 3], depth_mod: f32) {
        let pad = fr * 1.18;
        let (x0, x1, y0, y1) = self.uv_bounds(fx - pad, fx + pad, fy - pad, fy + pad);
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let (px, py) = self.px_to_uv(ix, iy);
                let dx = px - fx;
                let dy = py - fy;
                let r = (dx * dx + dy * dy).sqrt();
                if r > pad {
                    continue;
                }
                let theta = dy.atan2(dx) + rot;
                let wave = (theta * petals).cos() * 0.5 + 0.5;
                let rad = fr * (0.54 + 0.46 * wave.powf(0.75));
                if r < rad * 1.06 {
                    let a = smooth((rad * 1.04 - r) / (fr * 0.16));
                    let t = (r / fr).clamp(0.0, 1.0);
                    let col = scale3(lerp3(center_col, outer_col, t.powf(0.75)), depth_mod);
                    self.blend_pixel(ix, iy, col, a, 0.60 + (1.0 - t) * 0.30, 0.36, 0.84);
                }
            }
        }
    }

    /// Dilate RGB outward into alpha=0 texels (4-pass neighbor bleed) so mipmaps never show dark halos!
    fn finalize(self, fallback_bleed: [f32; 3], normal_strength: f32) -> ProceduralPbrSet {
        let w = self.w;
        let h = self.h;
        let mut bleed_rgb = self.rgb.clone();
        let mut filled: Vec<bool> = self.alpha.iter().map(|&a| a > 0.08).collect();
        for _pass in 0..8 {
            let prev_rgb = bleed_rgb.clone();
            let prev_fill = filled.clone();
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    if prev_fill[i] {
                        continue;
                    }
                    let mut sum = [0.0f32; 3];
                    let mut cnt = 0.0f32;
                    for dy in -1i32..=1 {
                        let ny = y as i32 + dy;
                        if ny < 0 || ny >= h as i32 {
                            continue;
                        }
                        for dx in -1i32..=1 {
                            let nx = x as i32 + dx;
                            if nx < 0 || nx >= w as i32 {
                                continue;
                            }
                            let ni = ny as usize * w + nx as usize;
                            if prev_fill[ni] {
                                sum[0] += prev_rgb[ni][0];
                                sum[1] += prev_rgb[ni][1];
                                sum[2] += prev_rgb[ni][2];
                                cnt += 1.0;
                            }
                        }
                    }
                    if cnt > 0.0 {
                        bleed_rgb[i] = [sum[0] / cnt, sum[1] / cnt, sum[2] / cnt];
                        filled[i] = true;
                    }
                }
            }
        }

        let mut diff = RgbaImage::new(w as u32, h as u32);
        let mut rough = RgbaImage::new(w as u32, h as u32);
        let mut trans = RgbaImage::new(w as u32, h as u32);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let a = self.alpha[i];
                let n = (tile_noise(x as f32 / w as f32, y as f32 / h as f32, 24, 24, 43) - 0.5) * 0.05;
                let col = if filled[i] {
                    [bleed_rgb[i][0] + n, bleed_rgb[i][1] + n, bleed_rgb[i][2] + n * 0.5]
                } else {
                    fallback_bleed
                };
                diff.put_pixel(x as u32, y as u32, to_rgba8(col, a));
                let rv = (self.rough[i].clamp(0.12, 0.98) * 255.0) as u8;
                rough.put_pixel(x as u32, y as u32, Rgba([rv, rv, rv, 255]));
                let tv = (self.trans[i].clamp(0.0, 1.0) * 255.0) as u8;
                trans.put_pixel(x as u32, y as u32, Rgba([tv, tv, tv, 255]));
            }
        }
        let normal = height_to_normal(&self.height, w as u32, h as u32, normal_strength, false);
        ProceduralPbrSet {
            diffuse: Arc::new(diff),
            normal: Arc::new(normal),
            roughness: Arc::new(rough),
            translucency: Arc::new(trans),
        }
    }
}

fn synth_leaf_card(style: &str, size: u32) -> ProceduralPbrSet {
    let mut c = LeafCanvas::new(size);
    #[allow(unused_assignments)]
    let mut bleed = [0.24, 0.44, 0.16];
    let mut norm_str = 2.6f32;

    match style {
        "petal_soft" => {
            // Reusable silky micro-veined 3D flower petal PBR map (white-neutral so vertex colors tint 100% vividly!)
            bleed = [0.96, 0.94, 0.94];
            norm_str = 1.6;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (u, v) = c.px_to_uv(ix, iy); // u across [0..1], v along [0..1]
                    let cx = (u - 0.5) * 2.0; // -1..+1
                    // Smooth natural obovate rounded petal silhouette (soft notched-round tip, tapered claw)
                    let width_prof = if v < 0.12 {
                        0.28 + (v / 0.12) * 0.40
                    } else if v > 0.78 {
                        let t = ((v - 0.78) / 0.22).clamp(0.0, 1.0);
                        (1.0 - t * t).max(0.0).sqrt() * 0.96
                    } else {
                        0.68 + 0.30 * (((v - 0.12) / 0.66) * PI * 0.65).sin()
                    };
                    let radial_n = (tile_noise(u, v, 8, 8, 91) - 0.5) * 0.04;
                    let dist = cx.abs() / (width_prof + radial_n).max(0.04);
                    let aa = smooth((1.0 - dist) / 0.08) * smooth(v / 0.04) * smooth((1.0 - v) / 0.04);
                    if aa <= 0.01 {
                        continue;
                    }
                    // Delicate fan of radiating micro-veins from claw to margin
                    let ang = cx.atan2(v + 0.22);
                    let veins = ((ang * 24.0).sin() * 0.5 + 0.5).powf(2.0);
                    let sheen = 0.88 + 0.12 * v - 0.06 * veins * (1.0 - v * 0.5);
                    let h = 0.52 + (1.0 - dist * dist).max(0.0) * 0.20 + veins * 0.08;
                    // Velvety matte botanical petal/disc surface (zero shiny plastic/chocolate eyeball highlights!)
                    let r = 0.78 + 0.16 * (1.0 - v) + 0.04 * veins;
                    let t = (0.62 + 0.28 * v + 0.06 * dist).clamp(0.40, 0.96);
                    c.blend_pixel(ix, iy, [sheen, sheen, sheen], aa, h, r, t);
                }
            }
        }
        "lily_pad" => {
            // Circular peltate glossy emerald water-lily pad with authentic V-notch cleft & radial veins!
            bleed = [0.18, 0.42, 0.18];
            norm_str = 2.2;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let dy = py - 0.50;
                    let r = (dx * dx + dy * dy).sqrt();
                    let theta = dy.atan2(dx);
                    // Classic bottom V-notch sinus around -PI/2
                    let notch_diff = ((theta + PI * 0.5 + PI).rem_euclid(TAU) - PI).abs();
                    let notch_cut = smooth((notch_diff - 0.14) / 0.08);
                    let rim_wave = 0.455 + 0.012 * (theta * 9.0).sin() + 0.008 * (theta * 5.0 + 1.2).cos();
                    let a = smooth((rim_wave - r) / 0.018) * notch_cut;
                    if a <= 0.01 {
                        continue;
                    }
                    let rn = (r / rim_wave).clamp(0.0, 1.0);
                    // Radiating primary & forked secondary veins from central hub
                    let v1 = ((theta * 14.0 + (rn * 3.0).sin() * 0.2).cos().abs()).powf(12.0);
                    let v2 = ((theta * 28.0).cos().abs()).powf(14.0) * smooth((rn - 0.45) / 0.25);
                    let veins = (v1 * (1.0 - rn * 0.35) + v2 * 0.45).min(1.0);
                    let mottle = tile_fbm(px, py, 10, 10, 3, 509);
                    let base = lerp3([0.13, 0.35, 0.15], [0.24, 0.47, 0.20], rn * 0.65 + mottle * 0.35);
                    // Delicate natural bronze-olive outer lip instead of harsh cartoon ring
                    let with_rim = lerp3(base, [0.34, 0.26, 0.16], smooth((rn - 0.90) / 0.10) * 0.32);
                    let col = lerp3(with_rim, [0.36, 0.54, 0.24], veins * 0.26);
                    let h = 0.55 + veins * 0.14 + smooth((rn - 0.90) / 0.10) * 0.12;
                    let rough = 0.36 + (1.0 - veins) * 0.12;
                    c.blend_pixel(ix, iy, col, a, h, rough, 0.42);
                }
            }
        }
        "sunflower_cordate" => {
            // Single broad rough heart-shaped (cordate) serrated sunflower leaf + sturdy petiole!
            bleed = [0.22, 0.44, 0.15];
            c.stamp_twig(0.50, 0.02, 0.50, 0.24, 0.028, 0.020, [0.26, 0.44, 0.16]);
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let dy = py - 0.24;
                    if dy < -0.14 || dy > 0.74 {
                        continue;
                    }
                    // Heart-shaped cordate basal lobes dipping slightly below petiole join (dy = 0)
                    let t = ((dy + 0.10) / 0.80).clamp(0.0, 1.0);
                    let basal_lobe = if dy < 0.02 {
                        let notch = smooth((dx.abs() - 0.03) / 0.07);
                        notch * smooth((dy + 0.10) / 0.12)
                    } else {
                        1.0
                    };
                    let teeth = 0.94 + 0.06 * ((t * 22.0).sin().abs());
                    let half_w = 0.42 * (t * PI).sin().powf(0.58) * (1.28 - 0.55 * t) * teeth;
                    let v = dx.abs() / half_w.max(0.005);
                    let aa = smooth((1.02 - v) / 0.05) * smooth((0.72 - dy) / 0.04) * basal_lobe;
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (dx.abs() / 0.022).min(1.0)).powf(2.0) * (1.0 - t * 0.5);
                    let lat = ((t * 7.0 - dx.abs() * 3.2).fract() - 0.5).abs() * 2.0;
                    let vein = (1.0 - smooth(lat / 0.16)) * (1.0 - v * 0.55) * 0.45;
                    let tot_v = (midrib + vein).min(1.0);
                    let rough_n = tile_fbm(px, py, 16, 16, 3, 211);
                    let mut col = lerp3([0.18, 0.38, 0.13], [0.30, 0.52, 0.18], t * 0.6 + rough_n * 0.4);
                    col = lerp3(col, [0.48, 0.62, 0.24], tot_v * 0.55);
                    c.blend_pixel(ix, iy, col, aa, 0.50 + tot_v * 0.25 + rough_n * 0.10, 0.64, 0.55);
                }
            }
        }
        "hydrangea_broad" => {
            // Pair of glossy coarsely-serrated opposite broad hydrangea leaves with pale recessed veins
            bleed = [0.16, 0.38, 0.15];
            c.stamp_twig(0.50, 0.03, 0.50, 0.72, 0.016, 0.008, [0.24, 0.38, 0.16]);
            let leaves = [
                (0.49, 0.18, PI * 0.5 - 0.72, 0.42, 0.30),
                (0.51, 0.22, PI * 0.5 + 0.72, 0.42, 0.30),
                (0.49, 0.48, PI * 0.5 - 0.46, 0.40, 0.28),
                (0.51, 0.50, PI * 0.5 + 0.48, 0.40, 0.28),
                (0.50, 0.62, PI * 0.5, 0.36, 0.26),
            ];
            for (i, &(cx, cy, ang, l, w)) in leaves.iter().enumerate() {
                let d = 0.86 + (i as f32 / leaves.len() as f32) * 0.20;
                c.stamp_leaf(cx, cy, ang, l, w, 0.0, 14.0, 0.60, scale3([0.12, 0.34, 0.14], d), scale3([0.24, 0.52, 0.20], d), 0.30, 1.3);
            }
        }
        "meadow_grass" => {
            // Mipmap-safe lush fan of 15 substantial arching Poaceae grass blades (zero floating alpha-confetti!)
            bleed = [0.24, 0.46, 0.16];
            for i in 0..15u32 {
                let f = i as f32 / 14.0;
                let bx = 0.20 + f * 0.60 + (hash1(i * 17 + 3) - 0.5) * 0.03;
                let lean = (f - 0.5) * 0.78 + (hash1(i * 31 + 7) - 0.5) * 0.20;
                let blen = 0.64 + hash1(i * 13 + 5) * 0.30;
                // Wide mip-safe ribbons so grass tips never break into disconnected alpha dots at distance
                let bwid = 0.032 + hash1(i * 23 + 11) * 0.016;
                let shade = 0.80 + hash1(i * 41 + 2) * 0.30;
                let c0 = scale3([0.16, 0.36, 0.13], shade);
                let c1 = if i % 5 == 0 { scale3([0.48, 0.56, 0.22], shade) } else { scale3([0.34, 0.58, 0.20], shade) };
                let mut px0 = bx;
                let mut py0 = 0.01;
                for s in 1..=7 {
                    let t = s as f32 / 7.0;
                    let px1 = bx + lean * t * t * 0.46;
                    let py1 = 0.01 + blen * t * (1.0 - 0.14 * lean.abs() * t);
                    let w0 = bwid * (1.0 - (t - 0.12).max(0.0) * 0.72);
                    let w1 = (bwid * (1.0 - t * 0.78)).max(0.008);
                    let col = lerp3(c0, c1, t);
                    c.stamp_twig(px0, py0, px1, py1, w0, w1, col);
                    px0 = px1;
                    py0 = py1;
                }
            }
        }
        "lavender_needles" => {
            // Silvery-sage Lavandula narrow linear needle sprays (32 slender opposite silver-green needles)
            bleed = [0.38, 0.48, 0.40];
            c.stamp_twig(0.50, 0.04, 0.50, 0.86, 0.014, 0.006, [0.34, 0.36, 0.28]);
            for i in 0..16u32 {
                let t = 0.08 + (i as f32 / 15.0) * 0.78;
                let taper = (1.0 - t * 0.45).max(0.45);
                for side in [-1.0f32, 1.0] {
                    let ang = PI * 0.5 - side * (0.48 + 0.22 * (1.0 - t) + (hash1(i * 19 + if side > 0.0 { 1 } else { 2 }) - 0.5) * 0.14);
                    let d = 0.85 + t * 0.22;
                    c.stamp_leaf(0.50, t, ang, 0.24 * taper, 0.032, 0.0, 0.0, 0.65, scale3([0.32, 0.44, 0.36], d), scale3([0.52, 0.62, 0.54], d), 0.62, 0.8);
                }
            }
        }
        "wisteria_pinnate" => {
            // Compound pinnate wisteria branch with 22 delicate opposite lanceolate leaflets on forked rachises
            bleed = [0.22, 0.46, 0.18];
            c.stamp_twig(0.50, 0.03, 0.50, 0.90, 0.014, 0.005, [0.30, 0.34, 0.18]);
            c.stamp_twig(0.50, 0.22, 0.24, 0.62, 0.009, 0.004, [0.28, 0.38, 0.18]);
            c.stamp_twig(0.50, 0.28, 0.76, 0.66, 0.009, 0.004, [0.28, 0.38, 0.18]);
            let rachises = [
                (0.50f32, 0.16f32, 0.50f32, 0.90f32, 7usize),
                (0.50, 0.22, 0.22, 0.66, 5),
                (0.50, 0.28, 0.78, 0.70, 5),
            ];
            for (ri, &(ax, ay, bx, by, np)) in rachises.iter().enumerate() {
                let r_ang = (by - ay).atan2(bx - ax);
                for k in 0..np {
                    let t = (k as f32 + 0.5) / np as f32;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    let sz = (0.15 + 0.05 * (t * PI).sin()) * if ri == 0 { 1.0 } else { 0.85 };
                    for side in [-1.0f32, 1.0] {
                        let d = 0.86 + hash1((ri * 37 + k * 7 + if side > 0.0 { 1 } else { 2 }) as u32) * 0.24;
                        c.stamp_leaf(lx, ly, r_ang - side * 0.88, sz, sz * 0.42, 0.0, 0.0, 0.65, scale3([0.18, 0.42, 0.16], d), scale3([0.36, 0.62, 0.24], d), 0.36, 1.0);
                    }
                }
                c.stamp_leaf(bx, by, r_ang, 0.16, 0.068, 0.0, 0.0, 0.65, [0.22, 0.46, 0.18], [0.40, 0.66, 0.26], 0.36, 1.0);
            }
        }
        "tropical_canopy" => {
            // Dense rainforest Ficus/Kapok branch with 24 glossy drip-tip elliptic tropical leaves
            bleed = [0.14, 0.38, 0.14];
            c.stamp_twig(0.50, 0.02, 0.50, 0.84, 0.018, 0.006, [0.28, 0.22, 0.15]);
            c.stamp_twig(0.50, 0.26, 0.22, 0.64, 0.012, 0.004, [0.28, 0.22, 0.15]);
            c.stamp_twig(0.50, 0.32, 0.78, 0.68, 0.012, 0.004, [0.28, 0.22, 0.15]);
            for i in 0..24u32 {
                let branch = i % 3;
                let t = 0.15 + ((i / 3) as f32 / 7.5) * 0.80;
                let (bx, by, base_a) = match branch {
                    0 => (0.50, 0.10 + t * 0.76, PI * 0.5),
                    1 => (0.50 - t * 0.28, 0.26 + t * 0.38, PI * 0.5 + 0.58),
                    _ => (0.50 + t * 0.28, 0.32 + t * 0.36, PI * 0.5 - 0.58),
                };
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let ang = base_a - side * (0.45 + hash1(i * 19 + 5) * 0.52);
                let l = 0.19 + hash1(i * 29 + 3) * 0.09;
                let w = l * 0.48;
                let d = 0.78 + (i as f32 / 24.0) * 0.32;
                c.stamp_leaf(bx, by, ang, l, w, 0.0, 0.0, 0.58, scale3([0.10, 0.32, 0.13], d), scale3([0.24, 0.52, 0.20], d), 0.26, 1.1);
            }
        }
        "monstera_fenestrated" => {
            // Iconic Monstera deliciosa glossy heart leaf with authentic deep lateral splits AND inner oval perforations!
            bleed = [0.12, 0.36, 0.14];
            norm_str = 2.4;
            c.stamp_twig(0.50, 0.01, 0.50, 0.20, 0.022, 0.016, [0.16, 0.38, 0.15]);
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let dy = py - 0.22;
                    if dy < -0.14 || dy > 0.76 {
                        continue;
                    }
                    let t = ((dy + 0.12) / 0.86).clamp(0.0, 1.0);
                    let basal = if dy < 0.04 { smooth((dx.abs() - 0.02) / 0.06) * smooth((dy + 0.12) / 0.10) } else { 1.0 };
                    let half_w = 0.44 * (t * PI).sin().powf(0.52) * (1.22 - 0.42 * t);
                    let v = dx.abs() / half_w.max(0.005);
                    let mut aa = smooth((1.02 - v) / 0.04) * smooth((0.74 - dy) / 0.04) * basal;
                    if aa <= 0.01 {
                        continue;
                    }
                    // Organic asymmetrical curved Monstera fenestrations (not parallel venetian-blind slits!)
                    let adx = dx.abs();
                    let side_off = if dx >= 0.0 { 0.045 } else { -0.025 };
                    let curve_y = adx * 0.32 + adx * adx * 0.68;
                    for &(sy, sw, start_x) in &[(0.14f32, 0.028f32, 0.14f32), (0.33, 0.032, 0.12), (0.52, 0.026, 0.15)] {
                        let slit_y = sy + side_off + curve_y;
                        let sd = (dy - slit_y).abs();
                        if adx > start_x {
                            let rounded = smooth((adx - start_x) / 0.04);
                            let cut = smooth((sd - sw * rounded) / 0.015);
                            aa *= cut;
                        }
                    }
                    // Asymmetrical inner oval Swiss-cheese perforations
                    let holes = if dx >= 0.0 {
                        [(0.11f32, 0.25f32, 0.028f32, 0.046f32), (0.12, 0.45, 0.025, 0.040)]
                    } else {
                        [(0.105, 0.20, 0.026, 0.042), (0.115, 0.39, 0.028, 0.044)]
                    };
                    for &(hx, hy, rx, ry) in &holes {
                        let hd = (((adx - hx) / rx).powi(2) + ((dy - hy) / ry).powi(2)).sqrt();
                        aa *= smooth((hd - 0.92) / 0.20);
                    }
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (adx / 0.020).min(1.0)).powf(2.0);
                    let rib = ((dy - adx * 0.42) * 6.25).fract();
                    let lat_rib = (1.0 - smooth(((rib - 0.5).abs() * 2.0) / 0.14)) * 0.42;
                    let tot_v = (midrib + lat_rib).min(1.0);
                    let col = lerp3(
                        lerp3([0.08, 0.28, 0.12], [0.18, 0.46, 0.18], t * 0.55 + (1.0 - v) * 0.45),
                        [0.34, 0.58, 0.24],
                        tot_v * 0.48,
                    );
                    c.blend_pixel(ix, iy, col, aa, 0.55 + tot_v * 0.22, 0.22, 0.45);
                }
            }
        }
        "wheat_ear" => {
            // Dense braided golden Triticum wheat spike: 20 tightly-imbricated plump kernels + straight fine upward awns!
            bleed = [0.86, 0.72, 0.30];
            c.stamp_twig(0.50, 0.01, 0.50, 0.72, 0.018, 0.010, [0.82, 0.68, 0.28]);
            for i in 0..20u32 {
                let t = i as f32 / 19.0;
                let gy = 0.16 + t * 0.56;
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let gx = 0.50 + side * (0.042 * (1.0 - t * 0.38));
                // Fine straight upward bearded wheat awn bristle (parallel, zero forked antlers!)
                let awn_end_x = gx + side * (0.022 + 0.012 * (1.0 - t));
                let awn_end_y = (gy + 0.26).min(0.98);
                c.stamp_twig(gx, gy + 0.03, awn_end_x, awn_end_y, 0.004, 0.002, [0.94, 0.84, 0.44]);
                // Plump overlapping golden grain spikelet hugging the rachis tightly
                let ang = PI * 0.5 - side * 0.22;
                c.stamp_leaf(gx, gy, ang, 0.125 * (1.0 - t * 0.28), 0.068, 0.0, 0.0, 0.52, [0.78, 0.58, 0.18], [0.97, 0.84, 0.42], 0.48, 0.7);
            }
            // Central terminal grain crown
            c.stamp_leaf(0.50, 0.68, PI * 0.5, 0.12, 0.064, 0.0, 0.0, 0.52, [0.82, 0.64, 0.22], [0.98, 0.86, 0.44], 0.48, 0.7);
        }
        "pampas_plume" => {
            // Silky billowing creamy-champagne Cortaderia pampas grass plume panicle!
            bleed = [0.92, 0.88, 0.78];
            c.stamp_twig(0.50, 0.02, 0.50, 0.86, 0.012, 0.004, [0.76, 0.68, 0.52]);
            for i in 0..95u32 {
                let t = i as f32 / 94.0;
                let sy = 0.14 + t * 0.78;
                let env = (t * PI).sin().powf(0.55) * (1.15 - 0.55 * t);
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let flen = (0.14 + 0.24 * env) * (0.80 + 0.40 * hash1(i * 37 + 3));
                let ang = PI * 0.5 - side * (0.28 + 0.58 * (1.0 - t * 0.65) + (hash1(i * 17 + 9) - 0.5) * 0.25);
                let ex = 0.50 + ang.cos() * flen;
                let ey = sy + ang.sin() * flen;
                let warm = hash1(i * 53 + 1);
                let col = lerp3([0.84, 0.77, 0.64], [0.99, 0.96, 0.90], t * 0.55 + warm * 0.45);
                c.stamp_twig(0.50, sy, ex, ey, 0.012 * (0.6 + env * 0.6), 0.003, col);
            }
        }
        "tomato_pinnate" => {
            // Aromatic deeply-cleft serrated Solanum tomato compound leaf sprig
            bleed = [0.18, 0.40, 0.14];
            c.stamp_twig(0.50, 0.03, 0.50, 0.88, 0.016, 0.006, [0.22, 0.42, 0.15]);
            let leaflets = [
                (0.49, 0.18, PI * 0.5 - 1.15, 0.30, 0.17), (0.51, 0.20, PI * 0.5 + 1.15, 0.30, 0.17),
                (0.49, 0.36, PI * 0.5 - 1.05, 0.24, 0.13), (0.51, 0.38, PI * 0.5 + 1.05, 0.24, 0.13),
                (0.49, 0.54, PI * 0.5 - 0.92, 0.32, 0.18), (0.51, 0.56, PI * 0.5 + 0.92, 0.32, 0.18),
                (0.49, 0.72, PI * 0.5 - 0.62, 0.22, 0.13), (0.51, 0.74, PI * 0.5 + 0.62, 0.22, 0.13),
                (0.50, 0.74, PI * 0.5, 0.26, 0.16),
            ];
            for (i, &(cx, cy, ang, l, w)) in leaflets.iter().enumerate() {
                let d = 0.85 + (i as f32 / leaflets.len() as f32) * 0.22;
                c.stamp_leaf(cx, cy, ang, l, w, 4.0, 12.0, 0.64, scale3([0.14, 0.34, 0.12], d), scale3([0.26, 0.48, 0.17], d), 0.58, 0.9);
            }
        }
        "pumpkin_lobed" => {
            // Broad 5-lobed palmate rough Cucurbita pumpkin leaf with bold radial ribs
            bleed = [0.18, 0.42, 0.14];
            c.stamp_twig(0.50, 0.02, 0.50, 0.30, 0.026, 0.018, [0.24, 0.44, 0.16]);
            let lobes = [
                (PI * 0.5, 0.58, 0.36),
                (PI * 0.5 - 0.68, 0.50, 0.30),
                (PI * 0.5 + 0.68, 0.50, 0.30),
                (PI * 0.5 - 1.32, 0.36, 0.24),
                (PI * 0.5 + 1.32, 0.36, 0.24),
            ];
            for &(ang, l, w) in &lobes {
                c.stamp_leaf(0.50, 0.30, ang, l, w, 0.0, 10.0, 0.56, [0.14, 0.36, 0.13], [0.28, 0.52, 0.18], 0.62, 1.3);
            }
        }
        "carrot_feathery" => {
            // Finely-dissected lacy multi-pinnate umbellifer carrot frond
            bleed = [0.20, 0.46, 0.15];
            c.stamp_twig(0.50, 0.02, 0.50, 0.92, 0.014, 0.004, [0.24, 0.48, 0.16]);
            for i in 0..10u32 {
                let t = 0.14 + (i as f32 / 9.0) * 0.74;
                let env = (1.0 - t * 0.62).max(0.28);
                for side in [-1.0f32, 1.0] {
                    let ang = PI * 0.5 - side * (0.98 - t * 0.32);
                    let pl = 0.36 * env;
                    let ex = 0.50 + ang.cos() * pl;
                    let ey = t + ang.sin() * pl;
                    c.stamp_twig(0.50, t, ex, ey, 0.007, 0.003, [0.22, 0.46, 0.15]);
                    for sub in 1..=5 {
                        let st = sub as f32 / 5.0;
                        let sx = 0.50 + (ex - 0.50) * st;
                        let sy = t + (ey - t) * st;
                        for s2 in [-1.0f32, 1.0] {
                            c.stamp_leaf(sx, sy, ang - s2 * 0.68, 0.085 * env, 0.032 * env, 0.0, 0.0, 0.62, [0.16, 0.44, 0.14], [0.34, 0.62, 0.22], 0.46, 0.6);
                        }
                    }
                }
            }
        }
        "cabbage_veined" => {
            // Crinkled waxy blue-green Brassica cabbage leaf with bold creamy-white midrib & lateral veins
            bleed = [0.28, 0.52, 0.34];
            norm_str = 3.0;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let t = ((py - 0.05) / 0.88).clamp(0.0, 1.0);
                    if py < 0.05 || py > 0.94 {
                        continue;
                    }
                    let crinkle = 0.93 + 0.07 * (t * 18.0 + dx * 20.0).sin();
                    let half_w = 0.44 * (t * PI).sin().powf(0.45) * (0.72 + 0.36 * t) * crinkle;
                    let v = dx.abs() / half_w.max(0.005);
                    let aa = smooth((1.02 - v) / 0.05) * smooth((py - 0.05) / 0.04) * smooth((0.94 - py) / 0.04);
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (dx.abs() / (0.048 * (1.0 - t * 0.65))).min(1.0)).powf(1.8);
                    let net = tile_fbm(px, py, 14, 14, 3, 419);
                    let lat = ((t * 6.0 - dx.abs() * 2.6 + net * 0.4).fract() - 0.5).abs() * 2.0;
                    let vein = (1.0 - smooth(lat / 0.18)) * (1.0 - v * 0.45) * 0.65;
                    let tot_v = (midrib + vein).min(1.0);
                    let base = lerp3([0.22, 0.46, 0.32], [0.42, 0.66, 0.42], t * 0.65 + net * 0.35);
                    let col = lerp3(base, [0.84, 0.90, 0.76], tot_v * 0.72);
                    c.blend_pixel(ix, iy, col, aa, 0.48 + tot_v * 0.32 + net * 0.12, 0.38, 0.58);
                }
            }
        }
        "basil_cupped" => {
            // Iconic broad, domed, glossy-veined Ocimum basilicum sweet basil opposite decussate leaf pair!
            bleed = [0.16, 0.46, 0.14];
            c.stamp_twig(0.50, 0.02, 0.50, 0.62, 0.022, 0.014, [0.24, 0.50, 0.16]);
            // Two huge broad rounded spoon-cupped sweet basil leaves + two smaller upper apical pair
            c.stamp_leaf(0.49, 0.24, PI * 0.5 - 0.72, 0.54, 0.42, 0.0, 0.0, 0.42, [0.12, 0.42, 0.13], [0.30, 0.64, 0.20], 0.18, 1.4);
            c.stamp_leaf(0.51, 0.24, PI * 0.5 + 0.72, 0.54, 0.42, 0.0, 0.0, 0.42, [0.14, 0.44, 0.14], [0.32, 0.66, 0.22], 0.18, 1.4);
            c.stamp_leaf(0.50, 0.54, PI * 0.5 - 0.26, 0.42, 0.34, 0.0, 0.0, 0.44, [0.16, 0.46, 0.15], [0.34, 0.68, 0.22], 0.18, 1.2);
            c.stamp_leaf(0.50, 0.54, PI * 0.5 + 0.26, 0.42, 0.34, 0.0, 0.0, 0.44, [0.16, 0.46, 0.15], [0.34, 0.68, 0.22], 0.18, 1.2);
        }
        "rosemary_needles" => {
            // Woody square rosemary sprig packed with 44 silvery-green acicular needles
            bleed = [0.22, 0.38, 0.24];
            c.stamp_twig(0.50, 0.03, 0.50, 0.92, 0.016, 0.007, [0.38, 0.30, 0.22]);
            for i in 0..22u32 {
                let t = 0.08 + (i as f32 / 21.0) * 0.82;
                let taper = (1.0 - t * 0.38).max(0.48);
                for side in [-1.0f32, 1.0] {
                    let ang = PI * 0.5 - side * (0.58 + (i % 3) as f32 * 0.14);
                    let col0 = if i % 3 == 0 { [0.46, 0.56, 0.48] } else { [0.14, 0.34, 0.18] };
                    let col1 = if i % 3 == 0 { [0.64, 0.72, 0.64] } else { [0.28, 0.48, 0.28] };
                    c.stamp_leaf(0.50, t, ang, 0.22 * taper, 0.028, 0.0, 0.0, 0.70, col0, col1, 0.44, 0.5);
                }
            }
        }
        "corn_blade" => {
            // Long arching parallel-veined Zea mays maize blade with bold pale creamy midrib
            bleed = [0.22, 0.48, 0.16];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let t = ((py - 0.02) / 0.96).clamp(0.0, 1.0);
                    let half_w = 0.24 * (1.0 - t * 0.85) * smooth(t / 0.10).max(0.55);
                    let v = dx.abs() / half_w.max(0.004);
                    let aa = smooth((1.02 - v) / 0.08) * smooth((py - 0.02) / 0.02) * smooth((0.98 - py) / 0.03);
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (dx.abs() / (0.028 * (1.0 - t * 0.5))).min(1.0)).powf(2.0);
                    let pvein = ((dx * 95.0).sin() * 0.5 + 0.5).powf(2.0) * 0.28;
                    let base = lerp3([0.18, 0.42, 0.14], [0.38, 0.60, 0.20], t * 0.7 + v * 0.3);
                    let col = lerp3(base, [0.78, 0.84, 0.56], (midrib * 0.82 + pvein * 0.25).min(1.0));
                    c.blend_pixel(ix, iy, col, aa, 0.50 + midrib * 0.28 + pvein * 0.08, 0.34, 0.62);
                }
            }
        }
        "strawberry_trifoliate" => {
            // Authentic 3-leaflet deeply-toothed Fragaria strawberry foliage
            bleed = [0.18, 0.44, 0.15];
            c.stamp_twig(0.50, 0.04, 0.50, 0.38, 0.016, 0.010, [0.28, 0.46, 0.16]);
            c.stamp_leaf(0.50, 0.38, PI * 0.5, 0.46, 0.32, 0.0, 12.0, 0.56, [0.14, 0.38, 0.14], [0.28, 0.58, 0.20], 0.42, 1.2);
            c.stamp_leaf(0.49, 0.36, PI * 0.5 - 1.02, 0.42, 0.29, 0.0, 11.0, 0.56, [0.13, 0.36, 0.13], [0.26, 0.54, 0.19], 0.42, 1.2);
            c.stamp_leaf(0.51, 0.36, PI * 0.5 + 1.02, 0.42, 0.29, 0.0, 11.0, 0.56, [0.15, 0.39, 0.14], [0.29, 0.56, 0.20], 0.42, 1.2);
        }
        "corn_tassel" => {
            // Airy branched golden-tan Zea mays open panicle corn tassel (NOT a solid white pampas plume!)
            bleed = [0.76, 0.64, 0.32];
            c.stamp_twig(0.50, 0.02, 0.50, 0.94, 0.015, 0.005, [0.68, 0.58, 0.26]);
            let spikes = [
                (0.50f32, 0.24f32, 0.24f32, 0.62f32),
                (0.50, 0.28, 0.76, 0.64),
                (0.50, 0.40, 0.20, 0.76),
                (0.50, 0.44, 0.80, 0.78),
                (0.50, 0.56, 0.30, 0.86),
                (0.50, 0.58, 0.70, 0.88),
            ];
            for (si, &(ax, ay, bx, by)) in spikes.iter().enumerate() {
                c.stamp_twig(ax, ay, bx, by, 0.010, 0.004, [0.74, 0.62, 0.28]);
                for k in 0..9u32 {
                    let t = (k as f32 + 0.5) / 9.0;
                    let sx = ax + (bx - ax) * t;
                    let sy = ay + (by - ay) * t;
                    let d = 0.85 + hash1(si as u32 * 29 + k * 7) * 0.25;
                    c.stamp_twig(sx, sy, sx + (if k % 2 == 0 { 0.028 } else { -0.028 }), sy - 0.022, 0.009, 0.004, scale3([0.84, 0.70, 0.34], d));
                }
            }
            for k in 0..12u32 {
                let t = 0.36 + (k as f32 / 11.0) * 0.58;
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                c.stamp_twig(0.50, t, 0.50 + side * 0.032, t + 0.024, 0.011, 0.005, [0.88, 0.74, 0.36]);
            }
        }
        "orchid_strap" => {
            // Smooth, thick, glossy, rounded oval Phalaenopsis moth orchid basal strap leaf (zero serration!)
            bleed = [0.14, 0.38, 0.16];
            norm_str = 1.6;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let t = ((py - 0.04) / 0.90).clamp(0.0, 1.0);
                    if py < 0.04 || py > 0.95 {
                        continue;
                    }
                    let half_w = 0.34 * (t * PI).sin().powf(0.42) * (0.78 + 0.32 * t);
                    let v = dx.abs() / half_w.max(0.004);
                    let aa = smooth((1.02 - v) / 0.06) * smooth((py - 0.04) / 0.04) * smooth((0.95 - py) / 0.04);
                    if aa <= 0.01 {
                        continue;
                    }
                    let crease = (1.0 - (dx.abs() / 0.026).min(1.0)).powf(2.0);
                    let base = lerp3([0.10, 0.32, 0.13], [0.22, 0.48, 0.19], t * 0.55 + (1.0 - v * v) * 0.45);
                    let col = lerp3(base, [0.34, 0.56, 0.24], crease * 0.32);
                    c.blend_pixel(ix, iy, col, aa, 0.55 - crease * 0.14 + (1.0 - v * v) * 0.12, 0.22, 0.36);
                }
            }
        }
        "snake_leaf" => {
            // Authentic Sansevieria trifasciata Laurentii sword: mottled horizontal tiger cross-bands + soft gold margin!
            bleed = [0.16, 0.36, 0.18];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - 0.50;
                    let t = ((py - 0.01) / 0.97).clamp(0.0, 1.0);
                    let half_w = 0.26 * (1.0 - t * 0.62).max(0.02) * smooth((1.0 - t) / 0.14).max(0.0);
                    let v = dx.abs() / half_w.max(0.003);
                    let aa = smooth((1.02 - v) / 0.07) * smooth((py - 0.01) / 0.015);
                    if aa <= 0.01 {
                        continue;
                    }
                    let warp = tile_fbm(px, py, 6, 10, 3, 731);
                    let zebra = ((t * 22.0 + warp * 3.8 + dx.abs() * 5.0).sin() * 0.5 + 0.5).powf(1.2);
                    let fine_mottle = tile_fbm(px, py, 16, 24, 3, 913);
                    let band_mix = (zebra * 0.72 + fine_mottle * 0.28).clamp(0.0, 1.0);
                    let body = lerp3([0.07, 0.22, 0.12], [0.34, 0.54, 0.36], band_mix);
                    // Soft organic variegated yellow-chartreuse margin (no harsh painted wireframe line!)
                    let gold_edge = smooth((v - (0.74 + warp * 0.08)) / 0.16);
                    let col = lerp3(body, [0.76, 0.74, 0.24], gold_edge * 0.72);
                    c.blend_pixel(ix, iy, col, aa, 0.56 + (1.0 - v * v).max(0.0) * 0.18, 0.30, 0.28);
                }
            }
        }
        "boxwood_dense" => {
            // 64 tiny glossy rounded oval Buxus boxwood leaves packed on 5 fine forked twigs!
            bleed = [0.18, 0.42, 0.14];
            c.stamp_twig(0.50, 0.02, 0.50, 0.88, 0.014, 0.005, [0.30, 0.26, 0.18]);
            let twigs = [
                (0.50f32, 0.12f32, 0.50f32, 0.90f32),
                (0.50, 0.18, 0.20, 0.66),
                (0.50, 0.20, 0.80, 0.68),
                (0.50, 0.42, 0.24, 0.86),
                (0.50, 0.44, 0.76, 0.86),
            ];
            for &(ax, ay, bx, by) in &twigs {
                c.stamp_twig(ax, ay, bx, by, 0.009, 0.003, [0.28, 0.30, 0.16]);
            }
            for (ti, &(ax, ay, bx, by)) in twigs.iter().enumerate() {
                let r_ang = (by - ay).atan2(bx - ax);
                let pairs = if ti == 0 { 8 } else { 6 };
                for k in 0..pairs {
                    let t = (k as f32 + 0.4) / pairs as f32;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    for side in [-1.0f32, 1.0] {
                        let seed = (ti * 53 + k * 13 + if side > 0.0 { 1 } else { 2 }) as u32;
                        let d = 0.76 + hash1(seed) * 0.36;
                        let ang = r_ang - side * (0.68 + (hash1(seed + 7) - 0.5) * 0.35);
                        let sz = 0.105 + hash1(seed + 11) * 0.035;
                        c.stamp_leaf(lx, ly, ang, sz, sz * 0.72, 0.0, 0.0, 0.48, scale3([0.12, 0.34, 0.11], d), scale3([0.30, 0.56, 0.19], d), 0.26, 0.8);
                    }
                }
            }
        }
        "rose_foliage" => {
            // Pinnate thorny rose branch carrying 21 sharply serrated glossy leaflets with bronze-crimson tip tint
            bleed = [0.16, 0.38, 0.14];
            c.stamp_twig(0.50, 0.02, 0.50, 0.86, 0.015, 0.006, [0.26, 0.34, 0.16]);
            let shoots = [
                (0.50f32, 0.14f32, 0.50f32, 0.88f32, 4usize),
                (0.50, 0.24, 0.22, 0.62, 3),
                (0.50, 0.28, 0.78, 0.66, 3),
            ];
            for (si, &(ax, ay, bx, by, np)) in shoots.iter().enumerate() {
                c.stamp_twig(ax, ay, bx, by, 0.010, 0.004, [0.28, 0.36, 0.16]);
                let r_ang = (by - ay).atan2(bx - ax);
                for k in 0..np {
                    let t = (k as f32 + 0.5) / np as f32;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    for side in [-1.0f32, 1.0] {
                        let seed = (si * 41 + k * 11 + if side > 0.0 { 1 } else { 2 }) as u32;
                        let d = 0.80 + hash1(seed) * 0.28;
                        let sz = 0.16 + hash1(seed + 3) * 0.05;
                        c.stamp_leaf(lx, ly, r_ang - side * 0.92, sz, sz * 0.62, 0.0, 14.0, 0.62, scale3([0.11, 0.32, 0.12], d), scale3([0.28, 0.44, 0.16], d), 0.28, 0.9);
                    }
                }
                c.stamp_leaf(bx, by, r_ang, 0.18, 0.11, 0.0, 14.0, 0.62, [0.14, 0.34, 0.13], [0.34, 0.44, 0.18], 0.28, 0.9);
            }
        }
        "ivy_heart" => {
            // True 5-lobed palmate Hedera helix English ivy cluster (ZERO fern herringbone symmetry!)
            bleed = [0.12, 0.34, 0.14];
            c.stamp_twig(0.50, 0.02, 0.46, 0.48, 0.016, 0.010, [0.22, 0.32, 0.14]);
            c.stamp_twig(0.46, 0.48, 0.54, 0.92, 0.010, 0.005, [0.22, 0.32, 0.14]);
            let ivy_nodes: [(f32, f32, f32, f32); 11] = [
                (0.32, 0.20, 0.24, 2.25), (0.68, 0.24, 0.23, 0.85),
                (0.48, 0.34, 0.25, 1.50), (0.26, 0.46, 0.22, 2.55),
                (0.72, 0.48, 0.23, 0.60), (0.46, 0.56, 0.24, 1.75),
                (0.30, 0.68, 0.21, 2.15), (0.68, 0.70, 0.20, 0.95),
                (0.50, 0.78, 0.20, 1.45), (0.38, 0.88, 0.16, 1.90),
                (0.60, 0.89, 0.16, 1.18),
            ];
            for (i, &(cx, cy, sz, rot)) in ivy_nodes.iter().enumerate() {
                let d = 0.78 + hash1(i as u32 * 31 + 7) * 0.32;
                let c0 = scale3([0.08, 0.26, 0.11], d);
                let c1 = scale3([0.19, 0.46, 0.18], d);
                // 5 radiating palmate English ivy lobes (central main lobe + 2 wide lateral lobes + 2 basal lobes)
                for &(da, lm, wm) in &[
                    (0.0f32, 1.0f32, 0.56f32),
                    (-0.82, 0.80, 0.48),
                    (0.82, 0.80, 0.48),
                    (-1.52, 0.52, 0.38),
                    (1.52, 0.52, 0.38),
                ] {
                    c.stamp_leaf(cx, cy, rot + da, sz * lm, sz * wm, 0.0, 0.0, 0.54, c0, c1, 0.24, 1.6);
                }
            }
        }
        "birch_leaves" => {
            // Forked slender birch branch carrying 26 serrated diamond birch leaves
            bleed = [0.34, 0.54, 0.20];
            let twigs = [
                (0.50f32, 0.02f32, 0.50f32, 0.90f32),
                (0.50, 0.24, 0.20, 0.68),
                (0.50, 0.30, 0.80, 0.72),
            ];
            for &(ax, ay, bx, by) in &twigs {
                c.stamp_twig(ax, ay, bx, by, 0.012, 0.004, [0.36, 0.30, 0.24]);
            }
            for (ti, &(ax, ay, bx, by)) in twigs.iter().enumerate() {
                let r_ang = (by - ay).atan2(bx - ax);
                let n = if ti == 0 { 5 } else { 4 };
                for k in 0..n {
                    let t = (k as f32 + 0.45) / n as f32;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    for side in [-1.0f32, 1.0] {
                        let seed = (ti * 47 + k * 9 + if side > 0.0 { 1 } else { 2 }) as u32;
                        let d = 0.80 + hash1(seed) * 0.32;
                        let sz = 0.15 + hash1(seed + 5) * 0.05;
                        c.stamp_leaf(lx, ly, r_ang - side * (0.65 + hash1(seed + 13) * 0.3), sz, sz * 0.68, 0.0, 12.0, 0.68, scale3([0.26, 0.48, 0.17], d), scale3([0.50, 0.68, 0.26], d), 0.38, 1.0);
                    }
                }
            }
        }
        "spruce_needles" => {
            // Layered dense conifer spruce shoot with 3 forked needle sprays
            bleed = [0.16, 0.32, 0.16];
            let shoots = [
                (0.50f32, 0.03f32, 0.50f32, 0.92f32),
                (0.50, 0.22, 0.22, 0.66),
                (0.50, 0.26, 0.78, 0.68),
            ];
            for &(ax, ay, bx, by) in &shoots {
                c.stamp_twig(ax, ay, bx, by, 0.015, 0.005, [0.30, 0.22, 0.15]);
                let r_ang = (by - ay).atan2(bx - ax);
                for i in 0..20u32 {
                    let t = 0.08 + (i as f32 / 19.0) * 0.88;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    let taper = (1.0 - (t - 0.2).max(0.0) * 0.65).max(0.35);
                    for side in [-1.0f32, 1.0] {
                        let nang = r_ang - side * (0.68 + 0.14 * (i as f32 * 1.7).sin());
                        let nl = 0.18 * taper;
                        let col = lerp3([0.12, 0.27, 0.14], [0.24, 0.42, 0.20], t * 0.6 + 0.2);
                        c.stamp_twig(lx, ly, lx + nang.cos() * nl, ly + nang.sin() * nl, 0.009, 0.003, col);
                    }
                }
            }
        }
        "sakura_blossom" => {
            bleed = [0.96, 0.78, 0.86];
            c.stamp_twig(0.50, 0.03, 0.50, 0.86, 0.016, 0.006, [0.34, 0.22, 0.20]);
            c.stamp_twig(0.50, 0.30, 0.24, 0.68, 0.010, 0.004, [0.34, 0.22, 0.20]);
            c.stamp_twig(0.50, 0.34, 0.76, 0.72, 0.010, 0.004, [0.34, 0.22, 0.20]);
            for &(lx, ly, ang) in &[(0.46, 0.18, 2.2), (0.54, 0.20, 0.9), (0.34, 0.52, 2.5), (0.66, 0.54, 0.6)] {
                c.stamp_leaf(lx, ly, ang, 0.18, 0.09, 0.0, 10.0, 0.62, [0.26, 0.46, 0.20], [0.42, 0.64, 0.28], 0.38, 0.9);
            }
            let blooms = [
                (0.28f32, 0.42f32, 0.125f32, 0.2f32), (0.72, 0.44, 0.125, 0.8),
                (0.24, 0.66, 0.13, 0.5), (0.76, 0.68, 0.125, 1.1),
                (0.42, 0.56, 0.135, 0.4), (0.58, 0.58, 0.13, 0.9),
                (0.50, 0.82, 0.14, 0.1), (0.36, 0.78, 0.115, 0.7), (0.64, 0.79, 0.115, 1.3),
            ];
            for (i, &(fx, fy, fr, rot)) in blooms.iter().enumerate() {
                c.stamp_floret(fx, fy, fr, 5.0, rot, [0.96, 0.58, 0.68], [1.0, 0.92, 0.95], 0.88 + (i as f32 / blooms.len() as f32) * 0.14);
            }
        }
        "maple_autumn" => {
            bleed = [0.86, 0.34, 0.14];
            c.stamp_twig(0.50, 0.02, 0.50, 0.84, 0.015, 0.005, [0.38, 0.22, 0.14]);
            let clusters = [(0.50f32, 0.32f32, 0.22f32), (0.28, 0.56, 0.20), (0.72, 0.58, 0.20), (0.50, 0.74, 0.19)];
            for (ci, &(cx, cy, sz)) in clusters.iter().enumerate() {
                let d = 0.84 + ci as f32 * 0.06;
                for &(da, lm) in &[(0.0f32, 1.0f32), (-0.65, 0.88), (0.65, 0.88), (-1.28, 0.62), (1.28, 0.62)] {
                    c.stamp_leaf(cx, cy, PI * 0.5 + da, sz * lm, sz * 0.45 * lm, 3.0, 0.0, 0.65, scale3([0.74, 0.16, 0.10], d), scale3([0.96, 0.60, 0.16], d), 0.42, 0.8);
                }
            }
        }
        "palm_frond" | "fern_blade" => {
            let is_fern = style == "fern_blade";
            bleed = [0.20, 0.44, 0.16];
            c.stamp_twig(0.50, 0.02, 0.50, 0.92, 0.018, 0.004, [0.26, 0.42, 0.16]);
            let n_pairs = if is_fern { 15 } else { 20 };
            let c0 = if is_fern { [0.16, 0.40, 0.15] } else { [0.20, 0.42, 0.16] };
            let c1 = if is_fern { [0.34, 0.62, 0.22] } else { [0.38, 0.58, 0.20] };
            for i in 0..n_pairs {
                let t = 0.08 + (i as f32 / (n_pairs - 1) as f32) * 0.84;
                let env = (t * PI).sin().powf(0.62);
                let bl = (if is_fern { 0.36 } else { 0.44 }) * env.max(0.18);
                let bw = if is_fern { 0.072 * env.max(0.32) } else { 0.038 };
                for side in [-1.0f32, 1.0] {
                    let ang = PI * 0.5 - side * (1.10 - t * 0.34);
                    c.stamp_leaf(0.50, t, ang, bl, bw, if is_fern { 5.0 } else { 0.0 }, 0.0, 0.66, c0, c1, 0.36, 0.9);
                }
            }
        }
        "hanging_moss" => {
            bleed = [0.50, 0.58, 0.44];
            for s in 0..15u32 {
                let f = s as f32 / 14.0;
                let sx = 0.12 + f * 0.76;
                let max_drop = 0.45 + hash1(s * 37 + 5) * 0.50;
                let mut px0 = sx;
                let mut py0 = 0.96;
                for k in 1..=12 {
                    let u = k as f32 / 12.0;
                    let py1 = 0.96 - u * max_drop;
                    let px1 = sx + (u * 9.0 + s as f32 * 1.7).sin() * 0.035;
                    let w = (0.018 * (1.0 - u * 0.65) * (0.65 + 0.55 * (u * 19.0 + s as f32).sin().abs())).max(0.004);
                    let col = lerp3([0.46, 0.56, 0.40], [0.68, 0.74, 0.60], u * 0.5 + hash1(s * 13 + k as u32) * 0.4);
                    c.stamp_twig(px0, py0, px1, py1, w, w * 0.85, col);
                    px0 = px1;
                    py0 = py1;
                }
            }
        }
        "wisteria_raceme" => {
            // Lush 68-floret cascading Wisteria chandelier: WIDE lush shoulder at base (py=0 -> top of hanging strand)
            // tapering gracefully DOWN to a delicate pointed pale-lilac bud tip at py=1 (bottom of strand)!
            bleed = [0.60, 0.44, 0.88];
            c.stamp_twig(0.50, 0.02, 0.50, 0.90, 0.012, 0.005, [0.30, 0.40, 0.20]);
            for row in 0..17u32 {
                let t = row as f32 / 16.0; // 0 = top attachment (wide lush shoulder), 1 = bottom hanging bud tip (narrow point!)
                let cy = 0.08 + t * 0.86;
                let spread = (1.0 - t * 0.82).max(0.06) * 0.32;
                let buds = if row < 6 { 5 } else if row < 12 { 4 } else if row < 15 { 2 } else { 1 };
                for b in 0..buds {
                    let bf = if buds > 1 { b as f32 / (buds - 1) as f32 - 0.5 } else { 0.0 };
                    let seed = row * 31 + b * 7 + 3;
                    let bx = 0.50 + bf * 2.0 * spread + (hash1(seed) - 0.5) * 0.05;
                    let by = cy + (hash1(seed + 5) - 0.5) * 0.03;
                    let fr = (0.096 - t * 0.052).max(0.034);
                    let deep = lerp3([0.34, 0.18, 0.74], [0.62, 0.44, 0.94], t * 0.65);
                    let light = lerp3([0.74, 0.58, 0.98], [0.96, 0.92, 1.0], t * 0.45 + 0.22);
                    c.stamp_floret(bx, by, fr, 5.0, hash1(seed + 11) * TAU, deep, light, 0.82 + (1.0 - bf.abs()) * 0.22);
                }
            }
        }
        "rose_bloom" => {
            bleed = [0.84, 0.14, 0.26];
            for &(ang, l, w) in &[(0.4, 0.38, 0.16), (2.5, 0.38, 0.16), (4.6, 0.38, 0.16), (1.4, 0.34, 0.15), (3.5, 0.34, 0.15)] {
                c.stamp_leaf(0.50, 0.50, ang, l, w, 0.0, 10.0, 0.62, [0.12, 0.34, 0.14], [0.24, 0.48, 0.18], 0.32, 0.9);
            }
            for tier in 0..4u32 {
                let fr = 0.34 - tier as f32 * 0.065;
                let c0 = lerp3([0.52, 0.05, 0.12], [0.34, 0.02, 0.07], tier as f32 / 3.0);
                let c1 = lerp3([0.96, 0.28, 0.40], [0.84, 0.12, 0.24], tier as f32 / 3.0);
                c.stamp_floret(0.50, 0.50, fr, 5.0, tier as f32 * 0.62, c0, c1, 0.88 + tier as f32 * 0.04);
            }
        }
        "hydrangea_cluster" => {
            bleed = [0.56, 0.70, 0.96];
            for i in 0..22u32 {
                let ang = i as f32 * 2.399_963_2;
                let r = ((i as f32 + 0.5) / 22.0).sqrt() * 0.34;
                let fx = 0.50 + ang.cos() * r;
                let fy = 0.50 + ang.sin() * r;
                let mix_h = hash1(i * 19 + 3);
                let outer = lerp3([0.46, 0.68, 0.98], [0.76, 0.56, 0.96], mix_h);
                let depth = 0.80 + (1.0 - r / 0.36) * 0.24;
                c.stamp_floret(fx, fy, 0.095, 4.0, ang, [0.96, 0.95, 0.84], outer, depth);
            }
        }
        "daisy_meadow" => {
            bleed = [0.96, 0.96, 0.94];
            c.stamp_twig(0.50, 0.04, 0.50, 0.72, 0.014, 0.008, [0.22, 0.44, 0.16]);
            for &(cx, cy, ang) in &[(0.48, 0.18, 2.2), (0.52, 0.20, 0.9), (0.46, 0.38, 2.5), (0.54, 0.40, 0.6)] {
                c.stamp_leaf(cx, cy, ang, 0.24, 0.10, 0.0, 0.0, 0.65, [0.18, 0.44, 0.15], [0.32, 0.62, 0.22], 0.40, 0.8);
            }
            for &(fx, fy, fr) in &[(0.50f32, 0.74f32, 0.20f32), (0.28, 0.52, 0.14), (0.72, 0.54, 0.14)] {
                c.stamp_floret(fx, fy, fr, 12.0, 0.2, [0.95, 0.70, 0.08], [1.0, 0.99, 0.97], 1.0);
            }
        }
        "sunflower_head" => {
            bleed = [0.96, 0.74, 0.12];
            c.stamp_floret(0.50, 0.50, 0.46, 18.0, 0.0, [0.92, 0.56, 0.04], [1.0, 0.88, 0.16], 1.0);
            c.stamp_floret(0.50, 0.50, 0.22, 12.0, 0.3, [0.16, 0.09, 0.05], [0.38, 0.22, 0.08], 1.0);
        }
        "lavender_spike" => {
            bleed = [0.56, 0.42, 0.86];
            c.stamp_twig(0.50, 0.04, 0.50, 0.90, 0.012, 0.005, [0.34, 0.44, 0.34]);
            for i in 0..10u32 {
                let t = i as f32 / 9.0;
                let cy = 0.28 + t * 0.64;
                let wr = (0.072 * (1.0 - t * 0.48)).max(0.032);
                for side in [-1.0f32, 0.0, 1.0] {
                    c.stamp_floret(0.50 + side * wr * 0.55, cy, wr, 5.0, i as f32, [0.34, 0.20, 0.64], [0.68, 0.52, 0.95], 0.90 + t * 0.12);
                }
            }
        }
        _ => {
            // oak_cluster: dense Megascans/SpeedTree-style forked hardwood twig carrying 28 varied lobed oak leaves!
            bleed = [0.22, 0.42, 0.15];
            let twigs = [
                (0.50f32, 0.02f32, 0.50f32, 0.86f32),
                (0.50, 0.24, 0.20, 0.64),
                (0.50, 0.28, 0.80, 0.68),
                (0.50, 0.50, 0.26, 0.84),
                (0.50, 0.52, 0.74, 0.84),
            ];
            for &(ax, ay, bx, by) in &twigs {
                c.stamp_twig(ax, ay, bx, by, 0.014, 0.004, [0.32, 0.25, 0.17]);
            }
            for (ti, &(ax, ay, bx, by)) in twigs.iter().enumerate() {
                let r_ang = (by - ay).atan2(bx - ax);
                let n = if ti == 0 { 4 } else { 3 };
                for k in 0..n {
                    let t = (k as f32 + 0.4) / n as f32;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    for side in [-1.0f32, 1.0] {
                        let seed = (ti * 61 + k * 13 + if side > 0.0 { 1 } else { 2 }) as u32;
                        let d = 0.74 + hash1(seed) * 0.36;
                        let sz = 0.165 + hash1(seed + 5) * 0.055;
                        let ang = r_ang - side * (0.58 + hash1(seed + 11) * 0.42);
                        c.stamp_leaf(lx, ly, ang, sz, sz * 0.62, 5.0, 0.0, 0.64, scale3([0.16, 0.36, 0.13], d), scale3([0.34, 0.56, 0.20], d), 0.40, 1.1);
                    }
                }
            }
        }
    }

    c.finalize(bleed, norm_str)
}
