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
    "proc://bark/palm_ringed",
    "proc://bark/eucalyptus_peeling",
    "proc://bark/olive_gnarled",
    "proc://bark/redwood_fibrous",
    "proc://bark/bamboo_culm",
    "proc://bark/cactus_ribbed",
    "proc://bark/soil_humus",
    "proc://bark/moss_bed",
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
    "proc://leaf/ginkgo_fan",
    "proc://leaf/citrus_glossy",
    "proc://leaf/fig_palmate",
    "proc://leaf/olive_silver",
    "proc://leaf/eucalyptus_sickle",
    "proc://leaf/banana_paddle",
    "proc://leaf/fiddle_fig",
    "proc://leaf/calathea_striped",
    "proc://leaf/philodendron_velvet",
    "proc://leaf/pothos_variegated",
    "proc://leaf/boston_fern_frond",
    "proc://leaf/maidenhair_pinnae",
    "proc://leaf/holly_spiny",
    "proc://leaf/camellia_glossy",
    "proc://leaf/grape_palmate",
    "proc://leaf/mint_crinkled",
    "proc://leaf/sage_velvet",
    "proc://leaf/parsley_curly",
    "proc://leaf/dill_feathery",
    "proc://leaf/zucchini_marbled",
    "proc://leaf/artichoke_thistle",
    "proc://leaf/blood_grass",
    "proc://leaf/papyrus_umbel",
    "proc://leaf/blue_spruce_needles",
];

pub const PROC_FLOWER_URIS: &[&str] = &[
    "proc://flower/rose_bloom",
    "proc://flower/wisteria_raceme",
    "proc://flower/hydrangea_cluster",
    "proc://flower/daisy_meadow",
    "proc://flower/sunflower_head",
    "proc://flower/lavender_spike",
    "proc://flower/petal_soft",
    "proc://flower/petal_velvet_veined",
    "proc://flower/petal_orchid_speckled",
    "proc://flower/petal_iris_bearded",
    "proc://flower/petal_poppy_blotch",
    "proc://flower/petal_hibiscus",
    "proc://flower/lilac_panicle",
    "proc://flower/delphinium_spire",
    "proc://flower/bougainvillea_bract",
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
        Some(crate::proc_tex_extra::synth_extra_bark(style, size).unwrap_or_else(|| synth_bark(style, size)))
    } else if let Some(style) = key.strip_prefix("proc://leaf/") {
        Some(crate::proc_tex_extra::synth_extra_leaf_or_flower(style, size).unwrap_or_else(|| synth_leaf_card(style, size)))
    } else if let Some(style) = key.strip_prefix("proc://flower/") {
        Some(crate::proc_tex_extra::synth_extra_leaf_or_flower(style, size).unwrap_or_else(|| synth_leaf_card(style, size)))
    } else {
        None
    }
}

// =========================================================================
// Tileable Periodic Noise Helpers
// =========================================================================

#[inline]
pub(crate) fn hash2i(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut n = (ix.wrapping_mul(374761393))
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041) as i32) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    n ^= n >> 16;
    (n & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
pub(crate) fn hash1(i: u32) -> f32 {
    let mut n = i.wrapping_mul(747796405).wrapping_add(2891336453);
    n = ((n >> ((n >> 28) + 4)) ^ n).wrapping_mul(277803737);
    n ^= n >> 22;
    (n & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth polynomial minimum for organic rounded botanical junctions & fenestration fillets.
#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let k = k.max(1e-5);
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Euclidean distance from point `(px, py)` to a quadratic Bezier curve + curve parameter `t` in `[0, 1]`.
#[inline]
fn quad_bezier_dist(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> (f32, f32) {
    let mut best_d2 = 1e9f32;
    let mut best_t = 0.0f32;
    let steps = 12;
    let mut ax = p0.0;
    let mut ay = p0.1;
    for i in 1..=steps {
        let t1 = i as f32 / steps as f32;
        let mt = 1.0 - t1;
        let bx = mt * mt * p0.0 + 2.0 * mt * t1 * p1.0 + t1 * t1 * p2.0;
        let by = mt * mt * p0.1 + 2.0 * mt * t1 * p1.1 + t1 * t1 * p2.1;
        let bax = bx - ax;
        let bay = by - ay;
        let denom = (bax * bax + bay * bay).max(1e-6);
        let h = (((px - ax) * bax + (py - ay) * bay) / denom).clamp(0.0, 1.0);
        let dx = px - (ax + bax * h);
        let dy = py - (ay + bay * h);
        let d2 = dx * dx + dy * dy;
        if d2 < best_d2 {
            best_d2 = d2;
            let t0 = (i - 1) as f32 / steps as f32;
            best_t = t0 + (t1 - t0) * h;
        }
        ax = bx;
        ay = by;
    }
    (best_d2.max(0.0).sqrt(), best_t)
}

pub(crate) fn tile_noise(u: f32, v: f32, px: i32, py: i32, seed: u32) -> f32 {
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

pub(crate) fn tile_fbm(u: f32, v: f32, px: i32, py: i32, octaves: u32, seed: u32) -> f32 {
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

pub(crate) fn height_to_normal(height: &[f32], w: u32, h: u32, strength: f32, wrap: bool) -> RgbaImage {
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
pub(crate) fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
pub(crate) fn scale3(c: [f32; 3], k: f32) -> [f32; 3] {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0)]
}

#[inline]
pub(crate) fn to_rgba8(rgb: [f32; 3], a: f32) -> Rgba<u8> {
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

pub(crate) struct LeafCanvas {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) rgb: Vec<[f32; 3]>,
    pub(crate) alpha: Vec<f32>,
    pub(crate) height: Vec<f32>,
    pub(crate) rough: Vec<f32>,
    pub(crate) trans: Vec<f32>,
}

impl LeafCanvas {
    pub(crate) fn new(size: u32) -> Self {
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
    pub(crate) fn px_to_uv(&self, ix: usize, iy: usize) -> (f32, f32) {
        let px = (ix as f32 + 0.5) / self.w as f32;
        let py = 1.0 - (iy as f32 + 0.5) / self.h as f32;
        (px, py)
    }

    #[inline]
    pub(crate) fn uv_bounds(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> (usize, usize, usize, usize) {
        let x0 = ((min_x * self.w as f32).floor() as i32).clamp(0, self.w as i32 - 1) as usize;
        let x1 = ((max_x * self.w as f32).ceil() as i32).clamp(0, self.w as i32 - 1) as usize;
        // Note py = 1 - y/h => min_y corresponds to larger iy
        let y0 = (((1.0 - max_y) * self.h as f32).floor() as i32).clamp(0, self.h as i32 - 1) as usize;
        let y1 = (((1.0 - min_y) * self.h as f32).ceil() as i32).clamp(0, self.h as i32 - 1) as usize;
        (x0, x1, y0, y1)
    }

    #[inline]
    pub(crate) fn blend_pixel(&mut self, ix: usize, iy: usize, col: [f32; 3], a: f32, h: f32, r: f32, t: f32) {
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

    pub(crate) fn stamp_twig(&mut self, ax: f32, ay: f32, bx: f32, by: f32, w0: f32, w1: f32, col: [f32; 3]) {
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
    pub(crate) fn stamp_leaf(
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
    pub(crate) fn stamp_floret(&mut self, fx: f32, fy: f32, fr: f32, petals: f32, rot: f32, center_col: [f32; 3], outer_col: [f32; 3], depth_mod: f32) {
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

    /// Stamp a smooth quadratic Bezier curved petiole/rachis with start-to-end color gradient.
    #[allow(clippy::too_many_arguments)]
    fn stamp_curved_twig(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        w0: f32,
        w1: f32,
        col0: [f32; 3],
        col1: [f32; 3],
        segs: usize,
    ) {
        let n = segs.max(2);
        let mut ax = p0.0;
        let mut ay = p0.1;
        for i in 1..=n {
            let t0 = (i - 1) as f32 / n as f32;
            let t1 = i as f32 / n as f32;
            let mt = 1.0 - t1;
            let bx = mt * mt * p0.0 + 2.0 * mt * t1 * p1.0 + t1 * t1 * p2.0;
            let by = mt * mt * p0.1 + 2.0 * mt * t1 * p1.1 + t1 * t1 * p2.1;
            let wa = w0 + (w1 - w0) * t0;
            let wb = w0 + (w1 - w0) * t1;
            let col = lerp3(col0, col1, (t0 + t1) * 0.5);
            self.stamp_twig(ax, ay, bx, by, wa, wb, col);
            ax = bx;
            ay = by;
        }
    }

    /// Authentic Hybrid Tea Rose leaflet stamper (Round 5 Hero PBR):
    /// Razor-crisp forward-hooked sawtooth serration (`serrate = 16.0`), sunlit garden emerald cuticle
    /// (`[0.10, 0.28, 0.06]` -> `[0.20, 0.42, 0.11]`) with subtle burgundy tooth tips, deep recessed
    /// pinnate + reticulate vein relief (`norm_str = 4.0`), and crisp glossy waxy cuticle roughness (`0.08..0.20`)!
    #[allow(clippy::too_many_arguments)]
    fn stamp_rose_leaflet(
        &mut self,
        cx: f32,
        cy: f32,
        angle: f32,
        curve: f32,
        len: f32,
        wid: f32,
        serrate: f32,
        shade: f32,
        seed: u32,
    ) {
        let ca = angle.cos();
        let sa = angle.sin();
        let pad = wid * 0.78 + len * curve.abs() + 0.02;
        let ex = cx + ca * len;
        let ey = cy + sa * len;
        let (x0, x1, y0, y1) = self.uv_bounds(
            cx.min(ex) - pad,
            cx.max(ex) + pad,
            cy.min(ey) - pad,
            cy.max(ey) + pad,
        );
        let tooth_shift = hash1(seed.wrapping_add(17)) * 0.35;
        let antho_bias = 0.80 + hash1(seed.wrapping_add(41)) * 0.38;

        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let (px, py) = self.px_to_uv(ix, iy);
                let dx = px - cx;
                let dy = py - cy;
                let along = dx * ca + dy * sa;
                let across_raw = -dx * sa + dy * ca;
                let u = along / len.max(1e-5);
                if u < -0.03 || u > 1.04 {
                    continue;
                }
                let u01 = u.clamp(0.0, 1.0);
                let spine_off = curve * len * u01 * u01;
                let across = across_raw - spine_off;

                // Broad ovate-acuminate rose leaflet silhouette: rounded lower belly tapering to crisp acuminate tip
                let base_bell = smooth(u01 / 0.24).max(0.0).powf(0.46);
                let tip_taper = (1.0 - u01).max(0.0).powf(0.84) * (1.0 + 0.42 * u01 * (1.0 - u01));
                let mut profile = base_bell * (0.20 + 0.80 * tip_taper) * 1.18;

                // Sharp asymmetric forward-hooked sawtooth rose serration (`serrate = 16.0`)
                let side_off = if across >= 0.0 { 0.0 } else { 0.32 };
                let s_phase = (u01 * serrate + side_off + tooth_shift).fract();
                let saw = if s_phase < 0.75 {
                    (s_phase / 0.75).max(0.0).powf(0.66)
                } else {
                    ((1.0 - s_phase) / 0.25).max(0.0).powf(1.12)
                };
                let tooth_env = smooth((u01 - 0.06) / 0.08) * smooth((0.95 - u01) / 0.07);
                profile *= 1.0 - 0.125 * tooth_env + 0.175 * saw * tooth_env;

                let half_w = wid * 0.5 * profile;
                let v = across.abs() / half_w.max(1e-5);
                if v > 1.10 {
                    continue;
                }
                let aa = smooth((1.015 - v) / 0.048) * smooth((1.02 - u) / 0.032) * smooth((u + 0.02) / 0.038);
                if aa <= 0.01 {
                    continue;
                }

                // Deep recessed primary midrib + arched pinnate lateral veins + crisp reticulate vein web
                let adx = across.abs();
                let mid_w = wid * (0.032 * (1.0 - u01 * 0.55) + 0.007);
                let mid_trough = (1.0 - (adx / (mid_w * 2.2).max(1e-5)).min(1.0)).max(0.0).powf(1.45);
                let midrib = (1.0 - (adx / mid_w.max(1e-5)).min(1.0)).max(0.0).powf(2.0);
                let mid_core = (1.0 - (adx / (mid_w * 0.42).max(1e-5)).min(1.0)).max(0.0).powf(1.6);

                let vn = adx / wid.max(1e-5);
                let lat_warp = (tile_fbm(px, py, 10, 10, 2, seed.wrapping_add(251)) - 0.5) * 0.19;
                let lat_coord = u01 * (serrate * 0.46) - vn * 2.15 - vn * vn * 1.85 + lat_warp;
                let lat_frac = lat_coord.rem_euclid(1.0);
                let lat_d = (lat_frac - 0.5).abs() * 2.0;
                let lat_vein = (1.0 - smooth(lat_d / 0.145)) * (1.0 - v * 0.24) * smooth((u01 - 0.04) / 0.08);
                let lat_valley = (1.0 - smooth(lat_d / 0.34)) * (1.0 - v * 0.28) * smooth((u01 - 0.04) / 0.08);
                let cushion = (lat_frac * PI).sin().max(0.0).powf(0.56) * (1.0 - midrib * 0.88);

                // Crisp two-tier reticulated botanical vein webbing & plump glossy waxy micro-cell domes
                let net_a = tile_fbm(px, py, 24, 24, 3, seed.wrapping_add(311));
                let net_b = tile_fbm(px + 0.31, py + 0.19, 44, 44, 3, seed.wrapping_add(359));
                let da = (net_a - 0.5).abs() * 2.0;
                let db = (net_b - 0.5).abs() * 2.0;
                let r_a = 1.0 - smooth(da / 0.145);
                let r_b = 1.0 - smooth(db / 0.155);
                let retic = (r_a * 0.70 + r_b * 0.46).min(1.0) * (1.0 - midrib * 0.88);
                let fine_domes = (smooth(da / 0.36) * 0.58 + smooth(db / 0.40) * 0.42)
                    * (1.0 - midrib * 0.86)
                    * (1.0 - lat_vein * 0.62);

                // Sunlit garden emerald rose cuticle ([0.10, 0.28, 0.06] -> [0.20, 0.42, 0.11])
                let fold = if across >= 0.0 { 1.035 } else { 0.965 };
                let cuticle_var = tile_fbm(px, py, 14, 14, 3, seed.wrapping_add(419));
                let micro_wax = tile_noise(px, py, 64, 64, seed.wrapping_add(467));
                let mut col = scale3(
                    lerp3(
                        [0.100, 0.280, 0.060],
                        [0.200, 0.420, 0.110],
                        (u01 * 0.26 + (1.0 - v * 0.52) * 0.20 + cushion * 0.22 + fine_domes * 0.18 + cuticle_var * 0.14)
                            .clamp(0.0, 1.0),
                    ),
                    shade * fold,
                );
                // Recessed vein crevice shading + crisp olive-emerald midrib/lateral veins (basal midrib wine-tinted)
                col = scale3(col, 0.92 + cushion * 0.10 + fine_domes * 0.06 - retic * 0.07);
                let basal_red = smooth((0.40 - u01) / 0.32);
                let vein_col = lerp3([0.22, 0.42, 0.12], [0.38, 0.14, 0.11], basal_red * 0.52);
                col = lerp3(col, vein_col, (mid_core * 0.64 + lat_vein * 0.26 + retic * 0.12).min(1.0));

                // Subtle burgundy tooth tips & faint apex anthocyanin wash
                let antho_var = smooth((tile_fbm(px + 0.17, py + 0.29, 9, 9, 2, seed.wrapping_add(523)) - 0.34) / 0.44);
                let tooth_tip = smooth((v - 0.78) / 0.22) * (0.28 + 0.72 * saw.max(0.0).powf(1.05));
                let apex_blush = smooth((u01 - 0.86) / 0.14) * 0.42;
                let rim_antho = ((tooth_tip + apex_blush) * (0.55 + 0.45 * antho_var) * antho_bias).clamp(0.0, 1.0);
                let antho_col = lerp3([0.31, 0.078, 0.085], [0.42, 0.105, 0.108], saw);
                col = lerp3(col, antho_col, (rim_antho * 0.58).clamp(0.0, 0.62));

                // Deep recessed pinnate + reticulate vein relief (norm_str = 4.0)
                let h = (0.46
                    + (1.0 - v * v).max(0.0) * 0.14
                    + cushion * 0.24
                    + fine_domes * 0.17
                    - mid_trough * 0.10
                    - midrib * 0.28
                    + mid_core * 0.07
                    - lat_valley * 0.10
                    - lat_vein * 0.23
                    - retic * 0.17
                    + (cuticle_var - 0.5) * 0.032)
                    .clamp(0.04, 0.98);
                // Crisp glossy dark-emerald rose cuticle roughness (0.08..0.20)
                let wax_breakup = smooth((cuticle_var - 0.58) / 0.26) * 0.024;
                let groove_r = (midrib * 0.062 + lat_vein * 0.055 + retic * 0.040).min(0.088);
                let r = (0.108
                    - cushion * 0.022
                    - fine_domes * 0.014
                    + groove_r
                    + rim_antho * 0.026
                    + wax_breakup
                    + (micro_wax - 0.5) * 0.018)
                    .clamp(0.08, 0.20);
                let tr = (0.48 + cushion * 0.09 - midrib * 0.22 - lat_vein * 0.10 - rim_antho * 0.08).clamp(0.22, 0.64);
                self.blend_pixel(ix, iy, col, aa, h, r, tr);
            }
        }
    }

    /// Authentic crinkled, deeply-incised, puckered Solanum tomato leaflet stamper (Round 5 Hero PBR):
    /// Crisp high-frequency quilted bullate & rugose reticulate vein relief (`norm_str = 4.8`), lifted
    /// sunlit olive-green foliage (`[0.16, 0.34, 0.08]` -> `[0.28, 0.48, 0.13]`), crisp jagged incised
    /// margins, subtle anthocyanin edge tinges, and varied raised-dome gloss vs matte vein furrows
    /// (`roughness = 0.22..0.68`)!
    #[allow(clippy::too_many_arguments)]
    fn stamp_tomato_leaflet(
        &mut self,
        cx: f32,
        cy: f32,
        angle: f32,
        curve: f32,
        len: f32,
        wid: f32,
        lobes: f32,
        serrate: f32,
        shade: f32,
        seed: u32,
    ) {
        let ca = angle.cos();
        let sa = angle.sin();
        let pad = wid * 0.84 + len * curve.abs() + 0.02;
        let ex = cx + ca * len;
        let ey = cy + sa * len;
        let (x0, x1, y0, y1) = self.uv_bounds(
            cx.min(ex) - pad,
            cx.max(ex) + pad,
            cy.min(ey) - pad,
            cy.max(ey) + pad,
        );
        let phase_j = hash1(seed.wrapping_add(23)) * 0.5;
        let leaflet_antho = 0.42 + hash1(seed.wrapping_add(907)) * 0.76;

        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let (px, py) = self.px_to_uv(ix, iy);
                let dx = px - cx;
                let dy = py - cy;
                let along = dx * ca + dy * sa;
                let across_raw = -dx * sa + dy * ca;
                let u = along / len.max(1e-5);
                if u < -0.03 || u > 1.04 {
                    continue;
                }
                let u01 = u.clamp(0.0, 1.0);
                let spine_off = curve * len * u01 * u01;
                let across = across_raw - spine_off;

                // Ovate-lanceolate base envelope with crisp deeply-incised jagged Solanum lobes + irregular teeth
                let mut profile = (u01 * PI).sin().max(0.0).powf(0.55) * (1.17 - 0.34 * u01);
                let side_off = if across >= 0.0 { 0.0 } else { 0.27 };
                let mut tooth_val = 0.0f32;
                if lobes > 0.5 {
                    let lobe_env = smooth((u01 - 0.06) / 0.09) * smooth((0.92 - u01) / 0.11);
                    let lobe_u = u01 * lobes + side_off + phase_j;
                    let lp = lobe_u.fract();
                    let l_idx = lobe_u.floor();
                    let l_irreg = 0.84 + 0.30 * ((l_idx * 2.13 + seed as f32 * 0.37).sin() * 0.5 + 0.5);
                    // Crisp forward-angled deeply incised asymmetrical clefts
                    let cleft = if lp < 0.74 {
                        (lp / 0.74).max(0.0).powf(0.58)
                    } else {
                        ((1.0 - lp) / 0.26).max(0.0).powf(0.86)
                    };
                    profile *= 1.0 - 0.46 * lobe_env + 0.50 * cleft * l_irreg * lobe_env;
                }
                if serrate > 0.5 {
                    let t_coord = u01 * serrate + side_off * 1.4;
                    let tp = t_coord.fract();
                    let t_idx = t_coord.floor();
                    let t_irreg = 0.76 + 0.42 * ((t_idx * 3.17 + side_off * 5.0).sin() * 0.5 + 0.5);
                    let tooth = if tp < 0.68 {
                        (tp / 0.68).max(0.0).powf(0.72)
                    } else {
                        ((1.0 - tp) / 0.32).max(0.0).powf(0.85)
                    };
                    tooth_val = tooth;
                    let t_env = smooth((u01 - 0.05) / 0.07) * smooth((0.96 - u01) / 0.06);
                    profile *= 1.0 - 0.12 * t_env + 0.175 * tooth * t_irreg * t_env;
                }

                let half_w = wid * 0.5 * profile;
                let v = across.abs() / half_w.max(1e-5);
                if v > 1.10 {
                    continue;
                }
                let aa = smooth((1.015 - v) / 0.048) * smooth((1.02 - u) / 0.032) * smooth((u + 0.02) / 0.036);
                if aa <= 0.01 {
                    continue;
                }

                // Crisp high-frequency quilted bullate blister surface & deeply recessed primary/lateral/reticulate veins
                let adx = across.abs();
                let mid_w = wid * (0.042 * (1.0 - u01 * 0.54) + 0.009);
                let mid_valley = (1.0 - (adx / (mid_w * 2.2).max(1e-5)).min(1.0)).max(0.0).powf(1.45);
                let midrib = (1.0 - (adx / mid_w.max(1e-5)).min(1.0)).max(0.0).powf(2.0);
                let mid_core = (1.0 - (adx / (mid_w * 0.40).max(1e-5)).min(1.0)).max(0.0).powf(1.6);

                let vn = adx / wid.max(1e-5);
                let lat_warp = (tile_fbm(px, py, 12, 12, 2, seed.wrapping_add(487)) - 0.5) * 0.28;
                let lat_coord = u01 * lobes.max(3.5) * 1.44 - vn * 2.25 - vn * vn * 1.55 + lat_warp;
                let lat_frac = lat_coord.rem_euclid(1.0);
                let lat_d = (lat_frac - 0.5).abs() * 2.0;
                let lat_vein = (1.0 - smooth(lat_d / 0.165)) * (1.0 - v * 0.22);
                let lat_valley = (1.0 - smooth(lat_d / 0.34)) * (1.0 - v * 0.26);

                // 3-tier crisp high-frequency quilted bullate blisters + rugose reticulate vein channels
                let crinkle_a = tile_fbm(px, py, 20, 20, 3, seed.wrapping_add(509));
                let crinkle_b = tile_fbm(px + 0.23, py + 0.41, 38, 38, 3, seed.wrapping_add(613));
                let crinkle_c = tile_fbm(px + 0.47, py + 0.13, 68, 68, 2, seed.wrapping_add(677));
                let fuzz_n = tile_noise(px, py, 108, 108, seed.wrapping_add(733)) * 0.56
                    + tile_noise(px, py, 180, 180, seed.wrapping_add(811)) * 0.44;

                let da = (crinkle_a - 0.5).abs() * 2.0;
                let db = (crinkle_b - 0.5).abs() * 2.0;
                let dc = (crinkle_c - 0.5).abs() * 2.0;
                let retic_a = 1.0 - smooth(da / 0.155);
                let retic_b = 1.0 - smooth(db / 0.165);
                let retic_c = 1.0 - smooth(dc / 0.175);
                let retic = (retic_a * 0.64 + retic_b * 0.48 + retic_c * 0.30).min(1.0) * (1.0 - midrib * 0.85);

                let blister = (smooth(da / 0.32).max(0.0).powf(0.62) * 0.46
                    + smooth(db / 0.36).max(0.0).powf(0.68) * 0.34
                    + smooth(dc / 0.40).max(0.0).powf(0.74) * 0.20)
                    .clamp(0.0, 1.0);
                let quilt = ((lat_frac * PI).sin().max(0.0).powf(0.46) * 0.42 + blister * 0.58)
                    * (1.0 - midrib * 0.88)
                    * (1.0 - lat_vein * 0.64);

                // Lifted crisp sunlit olive-green foliage ([0.16, 0.34, 0.08] -> [0.28, 0.48, 0.13])
                let fold = if across >= 0.0 { 1.04 } else { 0.96 };
                let mut col = scale3(
                    lerp3(
                        [0.160, 0.340, 0.080],
                        [0.280, 0.480, 0.130],
                        (quilt * 0.56 + u01 * 0.20 + blister * 0.16 + fuzz_n * 0.08).clamp(0.0, 1.0),
                    ),
                    shade * fold,
                );
                // Crisp recessed olive-shadow venation & bright central midrib cord
                let dark_crevice = (lat_vein * 0.52 + retic * 0.46 + mid_valley * 0.26).clamp(0.0, 0.80);
                col = lerp3(col, [0.095, 0.225, 0.052], dark_crevice * 0.58);
                col = scale3(col, 0.91 + quilt * 0.17);
                col = lerp3(col, [0.30, 0.46, 0.16], mid_core * 0.48);

                // Subtle purple-burgundy anthocyanin vein & margin stress tinges
                let stress_n = tile_fbm(px + 0.13, py + 0.37, 6, 6, 3, seed.wrapping_add(881));
                let stress_patch = smooth((stress_n - 0.58) / 0.19);
                let edge_zone = (smooth((v - 0.68) / 0.30) * (0.48 + 0.52 * tooth_val)
                    + smooth((u01 - 0.82) / 0.18) * 0.44)
                    .clamp(0.0, 1.0);
                let antho_edge = (edge_zone * stress_patch * leaflet_antho).clamp(0.0, 1.0);
                let antho_vein = (midrib * smooth((0.46 - u01) / 0.34) * 0.48
                    + (lat_vein * 0.55 + retic * 0.45) * stress_patch * 0.42)
                    .clamp(0.0, 1.0);
                col = lerp3(col, [0.250, 0.098, 0.160], (antho_edge * 0.54).clamp(0.0, 0.58));
                col = lerp3(col, [0.225, 0.115, 0.160], (antho_vein * 0.40).clamp(0.0, 0.44));

                // Subtle glandular trichome fuzz along outer margin
                let rim_fuzz = smooth((v - 0.78) / 0.22) * (0.55 + 0.45 * fuzz_n);
                col = lerp3(col, [0.34, 0.47, 0.22], (rim_fuzz * 0.22).clamp(0.0, 0.26));

                // High-frequency quilted bullate & rugose reticulate height relief for norm_str = 4.8
                let h = (0.38
                    + (1.0 - v * v).max(0.0) * 0.10
                    + quilt * 0.48
                    - mid_valley * 0.11
                    - midrib * 0.30
                    + mid_core * 0.07
                    - lat_valley * 0.10
                    - lat_vein * 0.25
                    - retic * 0.23
                    + (fuzz_n - 0.5) * 0.06)
                    .clamp(0.03, 0.99);
                // Varied raised-dome gloss vs matte vein furrows (roughness = 0.22..0.68)!
                let furrow_r = (midrib * 0.22 + lat_vein * 0.20 + retic * 0.18).min(0.28);
                let r = (0.44
                    - quilt * 0.21
                    + furrow_r
                    + rim_fuzz * 0.12
                    + antho_edge * 0.04
                    + (fuzz_n - 0.5) * 0.08)
                    .clamp(0.22, 0.68);
                // Warm sunlit garden translucency (0.58..0.86)
                let tr = (0.74 + quilt * 0.10 + v * 0.04 - midrib * 0.14 - lat_vein * 0.08 - antho_edge * 0.10)
                    .clamp(0.56, 0.86);
                self.blend_pixel(ix, iy, col, aa, h, r, tr);
            }
        }
    }

    /// Dilate RGB outward into alpha=0 texels (8-pass neighbor bleed) so mipmaps never show dark halos!
    pub(crate) fn finalize(mut self, fallback_bleed: [f32; 3], normal_strength: f32) -> ProceduralPbrSet {
        let w = self.w;
        let h = self.h;

        // Global UV-wrap & quad-edge clipping protection for ALL non-tileable alpha-cutout foliage cards:
        // 1) If opaque foliage touches within 5px of ANY of the 4 borders (excluding petal_* maps which have
        //    calibrated opaque_uv coordinates), softly scale the canvas inward by 6% so NO leaf tip is ever
        //    guillotined flat against the quad edge!
        // 2) Clear a 3px transparent perimeter on ALL 4 sides so bilinear filtering never wraps or bleeds.
        let mut border_sum = 0.0f32;
        let border_cnt = (w * 2 + h * 2).max(1) as f32;
        for x in 0..w {
            border_sum += self.alpha[x] + self.alpha[(h - 1) * w + x];
        }
        for y in 0..h {
            border_sum += self.alpha[y * w] + self.alpha[y * w + (w - 1)];
        }
        if (border_sum / border_cnt) < 0.50 && w >= 16 && h >= 16 {
            let mut touches_edge = false;
            let margin = 5usize;
            for x in 0..w {
                for y in 0..margin {
                    if self.alpha[y * w + x] > 0.18 || self.alpha[(h - 1 - y) * w + x] > 0.18 {
                        touches_edge = true;
                        break;
                    }
                }
                if touches_edge {
                    break;
                }
            }
            if !touches_edge {
                for y in 0..h {
                    for x in 0..margin {
                        if self.alpha[y * w + x] > 0.18 || self.alpha[y * w + (w - 1 - x)] > 0.18 {
                            touches_edge = true;
                            break;
                        }
                    }
                    if touches_edge {
                        break;
                    }
                }
            }
            if touches_edge {
                // Bilinearly inset by 5.5% around bottom-center stem anchor (0.5, 0.98) so twigs stay grounded
                // while outer leaves pull cleanly inside the 0.03..0.97 safe margin!
                let old_rgb = self.rgb.clone();
                let old_a = self.alpha.clone();
                let old_h = self.height.clone();
                let old_r = self.rough.clone();
                let old_t = self.trans.clone();
                let inv_scale = 1.0f32 / 0.91f32;
                let cx = (w as f32) * 0.5;
                let cy = (h as f32) * 0.94;
                for y in 0..h {
                    let sy = (y as f32 - cy) * inv_scale + cy;
                    for x in 0..w {
                        let sx = (x as f32 - cx) * inv_scale + cx;
                        let i = y * w + x;
                        if sx < 0.0 || sx >= (w - 1) as f32 || sy < 0.0 || sy >= (h - 1) as f32 {
                            self.alpha[i] = 0.0;
                            self.height[i] = 0.5;
                            continue;
                        }
                        let x0 = sx.floor() as usize;
                        let y0 = sy.floor() as usize;
                        let fx = sx - x0 as f32;
                        let fy = sy - y0 as f32;
                        let i00 = y0 * w + x0;
                        let i10 = i00 + 1;
                        let i01 = i00 + w;
                        let i11 = i01 + 1;
                        let w00 = (1.0 - fx) * (1.0 - fy);
                        let w10 = fx * (1.0 - fy);
                        let w01 = (1.0 - fx) * fy;
                        let w11 = fx * fy;
                        let a_val = old_a[i00] * w00 + old_a[i10] * w10 + old_a[i01] * w01 + old_a[i11] * w11;
                        self.alpha[i] = a_val;
                        if a_val > 1e-4 {
                            let wa00 = old_a[i00] * w00;
                            let wa10 = old_a[i10] * w10;
                            let wa01 = old_a[i01] * w01;
                            let wa11 = old_a[i11] * w11;
                            let inv_wa = 1.0 / (wa00 + wa10 + wa01 + wa11).max(1e-5);
                            for ch in 0..3 {
                                self.rgb[i][ch] = (old_rgb[i00][ch] * wa00
                                    + old_rgb[i10][ch] * wa10
                                    + old_rgb[i01][ch] * wa01
                                    + old_rgb[i11][ch] * wa11)
                                    * inv_wa;
                            }
                        }
                        self.height[i] = old_h[i00] * w00 + old_h[i10] * w10 + old_h[i01] * w01 + old_h[i11] * w11;
                        self.rough[i] = old_r[i00] * w00 + old_r[i10] * w10 + old_r[i01] * w01 + old_r[i11] * w11;
                        self.trans[i] = old_t[i00] * w00 + old_t[i10] * w10 + old_t[i01] * w01 + old_t[i11] * w11;
                    }
                }
            }
            for x in 0..w {
                for y in 0..3 {
                    self.alpha[y * w + x] = 0.0;
                    self.alpha[(h - 1 - y) * w + x] = 0.0;
                }
                self.alpha[3 * w + x] *= 0.5;
                self.alpha[(h - 4) * w + x] *= 0.5;
            }
            for y in 0..h {
                for x in 0..3 {
                    self.alpha[y * w + x] = 0.0;
                    self.alpha[y * w + (w - 1 - x)] = 0.0;
                }
                self.alpha[y * w + 3] *= 0.5;
                self.alpha[y * w + (w - 4)] *= 0.5;
            }
        }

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
                let raw_n = (tile_noise(x as f32 / w as f32, y as f32 / h as f32, 24, 24, 43) - 0.5) * 0.05;
                let col = if filled[i] {
                    // Attenuate low-frequency yellow-blue tint noise on luminous pure-white petals (e.g. orchid/velvet petals)
                    let min_ch = bleed_rgb[i][0].min(bleed_rgb[i][1]).min(bleed_rgb[i][2]);
                    let n = raw_n * (1.0 - smooth((min_ch - 0.86) / 0.10) * 0.86);
                    [bleed_rgb[i][0] + n, bleed_rgb[i][1] + n, bleed_rgb[i][2] + n * 0.5]
                } else {
                    fallback_bleed
                };
                diff.put_pixel(x as u32, y as u32, to_rgba8(col, a));
                let rv = (self.rough[i].clamp(0.06, 0.98) * 255.0) as u8;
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
            // Broad heart-shaped (cordate) sunlit olive-green Helianthus annuus leaf (Round 5 Hero PBR):
            // Crisp sunlit high-frequency quilted bullate & rugose reticulate vein relief (norm_str = 4.8),
            // lifted crisp sunlit olive-green foliage ([0.16, 0.34, 0.08] -> [0.28, 0.48, 0.13]),
            // varied raised-dome gloss vs matte vein furrows (roughness = 0.22..0.68), and tiny sun specks!
            bleed = [0.21, 0.40, 0.10];
            norm_str = 4.8;
            c.stamp_curved_twig(
                (0.494, 0.032),
                (0.499, 0.14),
                (0.50, 0.258),
                0.025,
                0.018,
                [0.20, 0.36, 0.10],
                [0.29, 0.47, 0.14],
                6,
            );
            // Signature Helianthus 3-nerved palmate-pinnate vein architecture (evaluated with subtle organic warp)
            let primary_3nerve: [((f32, f32), (f32, f32), (f32, f32), f32); 2] = [
                // Suprabasal main lateral nerve sweeping from cordate hub toward mid-upper margin
                ((0.00, 0.265), (0.19, 0.34), (0.31, 0.58), 0.015),
                // Lower basal auricle branch sweeping down-out into the heart lobe
                ((0.06, 0.285), (0.17, 0.22), (0.31, 0.25), 0.011),
            ];
            let sec_veins: [((f32, f32), (f32, f32), (f32, f32), f32); 6] = [
                ((0.00, 0.42), (0.15, 0.49), (0.28, 0.64), 0.010),
                ((0.00, 0.56), (0.12, 0.62), (0.21, 0.74), 0.009),
                ((0.00, 0.69), (0.08, 0.75), (0.14, 0.84), 0.008),
                ((0.00, 0.81), (0.04, 0.85), (0.07, 0.90), 0.0065),
                // Outer downward-branching twigs off the big suprabasal nerve
                ((0.15, 0.33), (0.26, 0.33), (0.38, 0.40), 0.0085),
                ((0.22, 0.42), (0.30, 0.46), (0.35, 0.52), 0.0075),
            ];

            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.09 || py > 0.962 {
                        continue;
                    }
                    let spine_x = 0.50 + 0.008 * (((py - 0.25) / 0.70).clamp(0.0, 1.0) * PI).sin();
                    let dx = px - spine_x;
                    let adx = dx.abs();
                    let t = ((py - 0.125) / 0.825).clamp(0.0, 1.0);

                    // True cordate heart basal sinus curving down to lush ear-lobes at |dx| ≈ 0.17
                    let sb = (adx / 0.38).clamp(0.0, 1.0);
                    let y_bottom = 0.258 - 0.132 * (sb * PI).sin().max(0.0).powf(0.84) + 0.044 * sb * sb;
                    let basal_aa = smooth((py - y_bottom) / 0.018);
                    if basal_aa <= 0.01 {
                        continue;
                    }

                    // Broad lush heart shoulders at py ≈ 0.32 tapering to natural softly pointed acuminate tip at py = 0.95
                    let base_w = if py >= 0.32 {
                        let u_up = ((py - 0.32) / 0.63).clamp(0.0, 1.0);
                        let tip_pinch = 1.0 - 0.12 * smooth((u_up - 0.66) / 0.34);
                        0.418 * (1.0 - u_up.max(0.0).powf(1.56)) * tip_pinch
                    } else {
                        let u_lo = ((0.32 - py) / 0.195).clamp(0.0, 1.0);
                        0.418 * (1.0 - 0.54 * u_lo * u_lo)
                    };

                    // Organically irregular natural dentate-serrate Helianthus teeth
                    let side_off = if dx >= 0.0 { 0.0 } else { 0.37 };
                    let tooth_u = t * 11.5 + side_off;
                    let ph = tooth_u.fract();
                    let t_idx = tooth_u.floor();
                    let irreg = 0.78 + 0.38 * ((t_idx * 2.37 + side_off * 4.5).sin() * 0.5 + 0.5);
                    let saw_raw = if ph < 0.65 {
                        ph / 0.65
                    } else {
                        (1.0 - ph) / 0.35
                    };
                    let saw = smooth(saw_raw).max(0.0).powf(0.84);
                    let tooth_env = smooth((py - 0.16) / 0.08) * smooth((0.91 - py) / 0.08);
                    let half_w = (base_w * (1.0 - 0.058 * tooth_env + 0.100 * saw * irreg * tooth_env)).max(0.003);

                    let v = adx / half_w;
                    if v > 1.08 {
                        continue;
                    }
                    let aa = smooth((1.02 - v) / 0.044) * smooth((0.955 - py) / 0.026) * basal_aa;
                    if aa <= 0.01 {
                        continue;
                    }

                    // Deep recessed primary central midrib + subtly organic-warped 3-nerved veins & arched secondaries
                    let mid_d = if py >= 0.25 {
                        adx
                    } else {
                        (adx * adx + (py - 0.25).powi(2)).max(0.0).sqrt()
                    };
                    let mid_w = (0.021 * (1.0 - t * 0.66) + 0.0045).max(1e-5);
                    let mid_valley = (1.0 - (mid_d / (mid_w * 2.3).max(1e-5)).min(1.0)).max(0.0).powf(1.4);
                    let midrib = (1.0 - (mid_d / mid_w).min(1.0)).max(0.0).powf(1.9);
                    let mid_core = (1.0 - (mid_d / (mid_w * 0.40).max(1e-5)).min(1.0)).max(0.0).powf(1.6);

                    // Continuous organic lateral vein warp (vanishes at midrib so center hub joins seamlessly)
                    let asym_fade = smooth((adx - 0.015) / 0.055);
                    let w_vx = (tile_fbm(px, py, 6, 6, 2, 203) - 0.5) * 0.016 * asym_fade;
                    let w_vy = (tile_fbm(px + 0.29, py + 0.17, 6, 6, 2, 209) - 0.5) * 0.020 * asym_fade;
                    let qx = (adx + w_vx).max(0.0);
                    let qy = py + w_vy;

                    let mut v_prim = midrib;
                    let mut v_prim_valley = mid_valley;
                    for &(p0, p1, p2, wv) in &primary_3nerve {
                        let (d, vt) = quad_bezier_dist(qx, qy, p0, p1, p2);
                        let vw = (wv * (1.0 - vt * 0.60) + 0.0032).max(1e-5);
                        let g = (1.0 - (d / vw).min(1.0)).max(0.0).powf(1.85);
                        let gv = (1.0 - (d / (vw * 2.3).max(1e-5)).min(1.0)).max(0.0).powf(1.4);
                        if g > v_prim {
                            v_prim = g;
                        }
                        if gv > v_prim_valley {
                            v_prim_valley = gv;
                        }
                    }
                    let mut v_sec = 0.0f32;
                    for &(p0, p1, p2, wv) in &sec_veins {
                        let (d, vt) = quad_bezier_dist(qx, qy, p0, p1, p2);
                        let vw = (wv * (1.0 - vt * 0.56) + 0.0026).max(1e-5);
                        let g = (1.0 - (d / vw).min(1.0)).max(0.0).powf(1.85);
                        if g > v_sec {
                            v_sec = g;
                        }
                    }

                    // 3-tier crisp high-frequency quilted bullate & rugose reticulate cell pockets + hispid hair grain
                    let n1 = tile_fbm(px, py, 16, 16, 3, 211);
                    let n2 = tile_fbm(px + 0.23, py + 0.37, 32, 32, 3, 229);
                    let n3 = tile_fbm(px + 0.41, py + 0.13, 60, 60, 2, 239);
                    let hispid = tile_noise(px, py, 96, 96, 241) * 0.55 + tile_noise(px, py, 168, 168, 257) * 0.45;

                    let r1 = (n1 - 0.5).abs() * 2.0;
                    let r2 = (n2 - 0.5).abs() * 2.0;
                    let r3 = (n3 - 0.5).abs() * 2.0;
                    let retic1 = 1.0 - smooth(r1 / 0.155);
                    let retic2 = 1.0 - smooth(r2 / 0.165);
                    let retic3 = 1.0 - smooth(r3 / 0.180);
                    let retic = (retic1 * 0.62 + retic2 * 0.48 + retic3 * 0.30).min(1.0) * (1.0 - v_prim * 0.85);

                    let pocket1 = smooth(r1 / 0.34).max(0.0).powf(0.62);
                    let pocket2 = smooth(r2 / 0.38).max(0.0).powf(0.68);
                    let pocket3 = smooth(r3 / 0.42).max(0.0).powf(0.74);
                    let bullate = (pocket1 * 0.46 + pocket2 * 0.34 + pocket3 * 0.20)
                        * (1.0 - v_prim * 0.92)
                        * (1.0 - v_sec * 0.70);

                    // Lifted crisp sunlit olive-green foliage ([0.16, 0.34, 0.08] -> [0.28, 0.48, 0.13])
                    let fold = if dx >= 0.0 { 1.035 } else { 0.965 };
                    let mut col = scale3(
                        lerp3(
                            [0.160, 0.340, 0.080],
                            [0.280, 0.480, 0.130],
                            (bullate * 0.56 + t * 0.24 + hispid * 0.20).clamp(0.0, 1.0),
                        ),
                        fold,
                    );
                    // Deep crevice AO + lifted sunlit quilted blisters + crisp sage-olive reticulated venation
                    col = scale3(col, 0.89 + bullate * 0.18 - retic * 0.09);
                    col = lerp3(
                        col,
                        [0.40, 0.53, 0.22],
                        (v_prim * 0.64 + v_sec * 0.46 + retic * 0.26).min(1.0),
                    );

                    // Subtle tiny organic brown sun-blemish specks & aged weathered tooth tips
                    let speck_raw = tile_noise(px, py, 28, 28, 277) * 0.55 + tile_noise(px, py, 56, 56, 281) * 0.45;
                    let speck_cluster = smooth((tile_fbm(px + 0.17, py + 0.29, 7, 7, 3, 283) - 0.52) / 0.24);
                    let sun_spot = smooth((speck_raw - 0.75) / 0.08)
                        * speck_cluster
                        * smooth((0.90 - v) / 0.16)
                        * (1.0 - v_prim * 0.80);
                    let speck_halo = smooth((speck_raw - 0.68) / 0.10) * speck_cluster * (1.0 - sun_spot) * 0.35;
                    let edge_wear_n = tile_fbm(px, py, 7, 7, 3, 293);
                    let aged_tip = (smooth((v - 0.84) / 0.16)
                        * saw.max(0.0).powf(1.35)
                        * smooth((edge_wear_n - 0.44) / 0.24)
                        + smooth((py - 0.895) / 0.060) * smooth((edge_wear_n - 0.42) / 0.24) * 0.72)
                        .clamp(0.0, 1.0);
                    col = lerp3(col, [0.35, 0.42, 0.13], speck_halo);
                    col = lerp3(col, [0.31, 0.195, 0.082], (sun_spot * 0.68).clamp(0.0, 0.72));
                    col = lerp3(col, [0.36, 0.250, 0.105], (aged_tip * 0.52).clamp(0.0, 0.58));

                    // Subtle dusty silvery-olive hispid fuzz right on extreme rim
                    let edge_fuzz = smooth((v - 0.78) / 0.22) * hispid;
                    col = lerp3(col, [0.34, 0.46, 0.20], edge_fuzz * 0.20);

                    // Crisp high-frequency quilted bullate & rugose reticulate vein relief for norm_str = 4.8
                    let h = (0.40
                        + (1.0 - v * v).max(0.0) * 0.10
                        + bullate * 0.46
                        - v_prim_valley * 0.15
                        - v_prim * 0.30
                        + mid_core * 0.07
                        - v_sec * 0.23
                        - retic * 0.22
                        + (hispid - 0.5) * 0.08)
                        .clamp(0.03, 0.99);
                    // Varied raised-dome gloss vs matte vein furrows (roughness = 0.22..0.68)!
                    let sheen_patch = tile_fbm(px + 0.11, py + 0.43, 8, 8, 3, 263);
                    let furrow_r = (v_prim * 0.24 + v_sec * 0.20 + retic * 0.18).min(0.30);
                    let r = (0.45
                        - bullate * 0.22
                        + furrow_r
                        + (hispid - 0.5) * 0.09
                        + (sheen_patch - 0.5) * 0.06
                        + (sun_spot + aged_tip) * 0.14)
                        .clamp(0.22, 0.68);
                    let tr = (0.58 - v_prim * 0.26 - v_sec * 0.14 + bullate * 0.10 - sun_spot * 0.16).clamp(0.24, 0.72);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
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
            // Mipmap-safe lush fan of 15 arching Poaceae grass blades with central keel, satin-translucent
            // PBR leaf shading, and strict clean 0-alpha safety margin at py < 0.025 and py > 0.97!
            bleed = [0.16, 0.34, 0.10];
            norm_str = 2.0;
            for i in 0..15u32 {
                let f = i as f32 / 14.0;
                let bx = 0.20 + f * 0.60 + (hash1(i * 17 + 3) - 0.5) * 0.03;
                let lean = (f - 0.5) * 0.72 + (hash1(i * 31 + 7) - 0.5) * 0.18;
                let blen = 0.60 + hash1(i * 13 + 5) * 0.28;
                let bwid = 0.028 + hash1(i * 23 + 11) * 0.014;
                let shade = 0.82 + hash1(i * 41 + 2) * 0.28;
                let c0 = scale3([0.095, 0.245, 0.070], shade);
                let c1 = if i % 5 == 0 {
                    scale3([0.30, 0.42, 0.13], shade)
                } else {
                    scale3([0.19, 0.39, 0.11], shade)
                };
                let mut px0 = bx;
                let mut py0 = 0.032f32;
                for s in 1..=9 {
                    let t0 = (s - 1) as f32 / 9.0;
                    let t1 = s as f32 / 9.0;
                    let tm = (t0 + t1) * 0.5;
                    let px1 = (bx + lean * t1 * t1 * 0.42).clamp(0.04, 0.96);
                    let py1 = (0.032 + blen * t1 * (1.0 - 0.12 * lean.abs() * t1)).min(0.945);
                    let w0 = bwid * (1.0 - (t0 - 0.10).max(0.0) * 0.76);
                    let w1 = (bwid * (1.0 - t1 * 0.84)).max(0.006);
                    let col_seg = lerp3(c0, c1, tm);

                    let pad = w0.max(w1) * 1.5 + 0.008;
                    let (x0, x1, y0, y1) = c.uv_bounds(
                        px0.min(px1) - pad,
                        px0.max(px1) + pad,
                        py0.min(py1) - pad,
                        py0.max(py1) + pad,
                    );
                    let bax = px1 - px0;
                    let bay = py1 - py0;
                    let denom = (bax * bax + bay * bay).max(1e-6);
                    for iy in y0..=y1 {
                        for ix in x0..=x1 {
                            let (px, py) = c.px_to_uv(ix, iy);
                            if py <= 0.022 || py >= 0.970 {
                                continue;
                            }
                            let h_seg = (((px - px0) * bax + (py - py0) * bay) / denom).clamp(0.0, 1.0);
                            let ddx = px - (px0 + bax * h_seg);
                            let ddy = py - (py0 + bay * h_seg);
                            let d = (ddx * ddx + ddy * ddy).max(0.0).sqrt();
                            let w = (w0 + (w1 - w0) * h_seg).max(1e-5);
                            if d < w * 1.30 {
                                let aa = smooth((w * 1.24 - d) / (w * 0.48).max(0.002));
                                let v_rib = (1.0 - (d / w).min(1.0)).max(0.0);
                                let keel = v_rib.max(0.0).powf(2.2);
                                let stria = ((d / w * 10.0 * PI).cos().abs()).max(0.0).powf(2.0) * 0.12;
                                let mut c_px = scale3(col_seg, 0.86 + 0.22 * v_rib + stria);
                                c_px = lerp3(c_px, [0.34, 0.48, 0.17], keel * 0.26);
                                let h = (0.48 + v_rib * 0.22 + keel * 0.12).clamp(0.0, 1.0);
                                let r = (0.44 - v_rib * 0.08).clamp(0.32, 0.50);
                                let tr = (0.62 + tm * 0.16 - keel * 0.14).clamp(0.42, 0.82);
                                c.blend_pixel(ix, iy, c_px, aa, h, r, tr);
                            }
                        }
                    }
                    px0 = px1;
                    py0 = py1;
                }
            }
            // Enforce clean 0.025 UV (~12px) soft zero-alpha safety margin at top & bottom so GL_REPEAT never bleeds!
            for iy in 0..c.h {
                let (_, py) = c.px_to_uv(0, iy);
                let guard = smooth((py - 0.022) / 0.018) * smooth((0.970 - py) / 0.018);
                if guard < 0.999 {
                    let row = iy * c.w;
                    for ix in 0..c.w {
                        c.alpha[row + ix] *= guard;
                    }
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
            // Photorealistic mature Monstera deliciosa lush glossy heart-ovate blade (Round 5 Hero PBR):
            // Sculpted normal map corrugation (norm_str = 5.0 deep arched lateral ribs + puffy convex lobe
            // cushions) with ultra-glossy waxy cuticle (roughness = 0.06..0.14 on raised lamina cushions vs
            // 0.24..0.34 in recessed veins) so bright sky HDRI reflections gleam across every pleated lobe,
            // and lush sunlit deep tropical emerald ([0.08, 0.26, 0.05] -> [0.16, 0.36, 0.08])!
            bleed = [0.11, 0.30, 0.065];
            norm_str = 5.0;
            // Curved thick cylindrical green petiole meeting the smooth U-shaped cordate sinus hub
            c.stamp_curved_twig(
                (0.486, 0.030),
                (0.495, 0.132),
                (0.500, 0.245),
                0.024,
                0.017,
                [0.10, 0.27, 0.06],
                [0.16, 0.36, 0.085],
                7,
            );

            // Curved primary lateral veins bisecting each broad rounded lobe cleanly (NEVER crossing a split or hole!)
            let right_veins: [((f32, f32), (f32, f32), (f32, f32)); 4] = [
                ((0.00, 0.245), (0.14, 0.192), (0.33, 0.245)),
                ((0.00, 0.402), (0.20, 0.440), (0.42, 0.515)),
                ((0.00, 0.588), (0.19, 0.628), (0.38, 0.712)),
                ((0.00, 0.755), (0.12, 0.802), (0.24, 0.880)),
            ];
            let left_veins: [((f32, f32), (f32, f32), (f32, f32)); 4] = [
                ((0.00, 0.240), (0.14, 0.178), (0.32, 0.218)),
                ((0.00, 0.358), (0.20, 0.392), (0.42, 0.465)),
                ((0.00, 0.542), (0.20, 0.584), (0.39, 0.668)),
                ((0.00, 0.715), (0.13, 0.768), (0.26, 0.855)),
            ];

            // Asymmetrically staggered organic teardrop/ovoid fenestration splits (zero sterile geometric mirror!)
            let right_splits: [((f32, f32), (f32, f32), (f32, f32), f32, f32); 3] = [
                ((0.185, 0.330), (0.31, 0.354), (0.49, 0.402), 0.026, 0.021),
                ((0.198, 0.526), (0.32, 0.558), (0.48, 0.620), 0.028, 0.023),
                ((0.162, 0.706), (0.27, 0.745), (0.43, 0.812), 0.021, 0.018),
            ];
            let left_splits: [((f32, f32), (f32, f32), (f32, f32), f32, f32); 3] = [
                ((0.205, 0.292), (0.31, 0.312), (0.49, 0.355), 0.023, 0.019),
                ((0.178, 0.486), (0.30, 0.518), (0.48, 0.578), 0.027, 0.023),
                ((0.176, 0.668), (0.28, 0.706), (0.43, 0.774), 0.024, 0.020),
            ];

            // Asymmetric plump rotated ovoid inner perforations (3 on right, 2 on left — living specimen variety!)
            let right_holes: [(f32, f32, f32, f32, f32); 3] = [
                (0.092, 0.316, 0.036, 0.021, 0.17),
                (0.096, 0.502, 0.039, 0.022, 0.27),
                (0.084, 0.678, 0.025, 0.014, 0.36),
            ];
            let left_holes: [(f32, f32, f32, f32, f32); 2] = [
                (0.095, 0.278, 0.038, 0.020, 0.13),
                (0.088, 0.462, 0.033, 0.022, 0.24),
            ];

            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.075 || py > 0.962 {
                        continue;
                    }
                    let spine_x = 0.50
                        + 0.011 * (((py - 0.20) / 0.74).clamp(0.0, 1.0) * PI).sin()
                        - 0.004 * smooth((py - 0.65) / 0.30);
                    let dx = px - spine_x;
                    let adx = dx.abs();
                    let t = ((py - 0.105) / 0.835).clamp(0.0, 1.0);

                    // Broad, rounded, subtly asymmetric heart-ovate silhouette (ZERO sterile CAD symmetry!)
                    let side_asym = if dx >= 0.0 { 1.018 } else { 0.978 };
                    let margin_wob = (tile_fbm(px, py, 5, 5, 2, 907) - 0.5) * 0.016;
                    let ey = (py - 0.535) / 0.405;
                    let rx_local = (0.448 * side_asym * (1.0 - 0.08 * smooth((ey - 0.05) / 0.95)) + margin_wob).max(0.05);
                    let nx = adx / rx_local;
                    let er = (nx * nx + ey * ey).max(0.0).sqrt();
                    let mut sd = (1.0 - er) * 0.415;

                    // Plush rounded lower cordate auricle lobes flanking the basal petiole sinus
                    let aur_y = if dx >= 0.0 { 0.258 } else { 0.250 };
                    let d_aur = ((adx - 0.195).powi(2) + (py - aur_y).powi(2)).max(0.0).sqrt();
                    let sd_aur = 0.155 - d_aur;
                    sd = -smin(-sd, -sd_aur, 0.055);
                    if sd < -0.030 {
                        continue;
                    }

                    // Smooth U-shaped cordate basal sinus curving up to petiole hub at (0.0, 0.238)
                    let (d_sin, t_sin) = quad_bezier_dist(adx, py, (0.0, 0.02), (0.0, 0.11), (0.0, 0.190));
                    let r_sin = 0.078 - 0.032 * t_sin;
                    let sd_sin = r_sin - d_sin;
                    sd = smin(sd, -sd_sin, 0.034);

                    // Subtle organic fenestration wobble so split & hole outlines feel naturally grown
                    let fen_wob = (tile_fbm(px, py, 8, 8, 2, 919) - 0.5) * 0.008;
                    let splits = if dx >= 0.0 { &right_splits } else { &left_splits };
                    for &(p0, p1, p2, r_in, r_out) in splits {
                        let (d_seg, st) = quad_bezier_dist(adx, py, p0, p1, p2);
                        let belly = 1.0 + 0.34 * (-((st - 0.12) / 0.22).powi(2)).exp();
                        let r_here = (r_in + (r_out - r_in) * smooth((st - 0.35) / 0.55)) * belly + fen_wob;
                        let sd_split = r_here - d_seg;
                        sd = smin(sd, -sd_split, 0.032);
                    }

                    let holes: &[(f32, f32, f32, f32, f32)] = if dx >= 0.0 { &right_holes } else { &left_holes };
                    for &(hx, hy, rx, ry, tilt) in holes {
                        let ct = tilt.cos();
                        let st = tilt.sin();
                        let lx = adx - hx;
                        let ly = py - hy;
                        let ex = (lx * ct + ly * st) / rx.max(1e-5);
                        let ey_h = (-lx * st + ly * ct) / ry.max(1e-5);
                        let e_dist = (ex * ex + ey_h * ey_h).max(0.0).sqrt();
                        let sd_hole = (1.0 - e_dist) * ry + fen_wob * 0.5;
                        sd = smin(sd, -sd_hole, 0.010);
                    }

                    let aa = smooth((sd + 0.004) / 0.009);
                    if aa <= 0.01 {
                        continue;
                    }

                    // Sculpted deep arched lateral ribs + puffy convex lobe cushions (norm_str = 5.0)!
                    let mid_d = if py >= 0.24 {
                        adx
                    } else {
                        (adx * adx + (py - 0.24).powi(2)).max(0.0).sqrt()
                    };
                    let mid_w = (0.020 * (1.0 - t * 0.58) + 0.0045).max(1e-5);
                    let mid_valley = (1.0 - (mid_d / (mid_w * 2.5).max(1e-5)).min(1.0)).max(0.0).powf(1.40);
                    let mid_groove = (1.0 - (mid_d / mid_w).min(1.0)).max(0.0).powf(1.9);
                    let mid_core = (1.0 - (mid_d / (mid_w * 0.42).max(1e-5)).min(1.0)).max(0.0).powf(1.6);

                    let veins = if dx >= 0.0 { &right_veins } else { &left_veins };
                    let mut min_v_dist = 1.0f32;
                    let mut lat_valley = 0.0f32;
                    let mut lat_groove = 0.0f32;
                    let mut lat_core = 0.0f32;
                    for &(p0, p1, p2) in veins {
                        let (d_v, vt) = quad_bezier_dist(adx, py, p0, p1, p2);
                        if d_v < min_v_dist {
                            min_v_dist = d_v;
                        }
                        let vw = (0.0170 * (1.0 - vt * 0.52) + 0.0036).max(1e-5);
                        let gv = (1.0 - (d_v / (vw * 2.6).max(1e-5)).min(1.0)).max(0.0).powf(1.38);
                        if gv > lat_valley {
                            lat_valley = gv;
                        }
                        let g = (1.0 - (d_v / vw).min(1.0)).max(0.0).powf(1.85);
                        if g > lat_groove {
                            lat_groove = g;
                        }
                        let gc = (1.0 - (d_v / (vw * 0.42).max(1e-5)).min(1.0)).max(0.0).powf(1.6);
                        if gc > lat_core {
                            lat_core = gc;
                        }
                    }

                    // Puffy convex lobe cushions arching cleanly between every lateral rib & pleated margin!
                    let edge_bevel = smooth(sd / 0.036).max(0.0).powf(0.58);
                    let pillow_vein = smooth((min_v_dist - 0.007) / 0.056).max(0.0).powf(0.52);
                    let pillow_mid = smooth((mid_d - 0.010) / 0.044).max(0.0).powf(0.60);
                    let lobe_pillow = pillow_vein * pillow_mid * (0.38 + 0.62 * edge_bevel);

                    let cuticle_macro = tile_fbm(px, py, 9, 9, 3, 941);
                    let sub_blister = tile_fbm(px + 0.17, py + 0.31, 16, 16, 3, 961);
                    let cuticle_micro = tile_noise(px, py, 56, 56, 953);
                    let sec_wave = (adx * 26.0 - py * 10.0 + (cuticle_macro - 0.5) * 2.2).sin() * 0.5 + 0.5;
                    let fine_net = (1.0 - smooth(((tile_fbm(px, py, 24, 24, 3, 967) - 0.5).abs() * 2.0) / 0.13)) * 0.16;

                    // Lush sunlit deep tropical emerald ([0.08, 0.26, 0.05] -> [0.16, 0.36, 0.08]) — NEVER dark mud green!
                    let fold = if dx >= 0.0 { 1.028 } else { 0.972 };
                    let tone_t = (cuticle_macro * 0.40 + t * 0.22 + lobe_pillow * 0.26 + edge_bevel * 0.12).clamp(0.0, 1.0);
                    let mut col = scale3(lerp3([0.080, 0.260, 0.050], [0.160, 0.360, 0.080], tone_t), fold);
                    // Clean emerald valley shading + cohesive subtly lighter vascular ribs
                    col = scale3(col, 1.0 - lat_valley * 0.06 - mid_valley * 0.08 + lobe_pillow * 0.07);
                    let vein_mask = (mid_core * 0.60 + lat_core * 0.32).clamp(0.0, 1.0);
                    let vein_col = [
                        (col[0] * 1.18 + 0.014 * mid_core).clamp(0.0, 1.0),
                        (col[1] * 1.16 + 0.018 * mid_core).clamp(0.0, 1.0),
                        (col[2] * 1.12 + 0.008 * mid_core).clamp(0.0, 1.0),
                    ];
                    col = lerp3(col, vein_col, vein_mask);

                    // Faint restrained organic edge/tip wear on tiny living-specimen margin sections
                    let wear_n = tile_fbm(px + 0.23, py + 0.41, 8, 8, 3, 983);
                    let margin_wear = smooth((0.013 - sd) / 0.011) * smooth((wear_n - 0.65) / 0.16);
                    let apex_wear = smooth((py - 0.885) / 0.070) * smooth((wear_n - 0.60) / 0.18);
                    let edge_wear = (margin_wear * 0.46 + apex_wear * 0.42).clamp(0.0, 0.38);
                    col = lerp3(col, [0.24, 0.195, 0.078], edge_wear * 0.50);

                    // Sculpted high-relief corrugation for norm_str = 5.0 (gleaming sky HDRI reflections across pleated lobes!)
                    let h = (0.36
                        + edge_bevel * 0.15
                        + lobe_pillow * 0.44
                        + sec_wave * lobe_pillow * 0.075
                        + (sub_blister - 0.5) * 0.060 * lobe_pillow
                        - lat_valley * 0.17
                        - lat_groove * 0.26
                        - mid_valley * 0.18
                        - mid_groove * 0.28
                        + mid_core * 0.09
                        + lat_core * 0.04
                        - fine_net * 0.032
                        + (cuticle_micro - 0.5) * 0.015)
                        .clamp(0.02, 0.99);

                    // Ultra-glossy waxy cuticle roughness:
                    // 0.06..0.14 on raised convex lamina cushions vs 0.24..0.34 in recessed veins!
                    let dust_patch = smooth((tile_fbm(px, py, 12, 12, 3, 977) - 0.58) / 0.22);
                    let spot_raw = tile_fbm(px + 0.37, py + 0.19, 18, 18, 2, 991);
                    let water_ring = (1.0 - smooth((spot_raw - 0.64).abs() / 0.045))
                        * smooth((tile_noise(px, py, 10, 10, 997) - 0.50) / 0.26);
                    let groove_mask = (lat_groove * 0.94 + mid_groove + lat_valley * 0.20 + mid_valley * 0.24).clamp(0.0, 1.0);
                    let pillow_r = (0.088
                        - lobe_pillow * 0.026
                        + dust_patch * 0.032
                        + water_ring * 0.026
                        + (cuticle_micro - 0.5) * 0.016)
                        .clamp(0.06, 0.14);
                    let groove_r = (0.285 + (cuticle_micro - 0.5) * 0.036 + dust_patch * 0.030).clamp(0.24, 0.34);
                    let r = (pillow_r + (groove_r - pillow_r) * groove_mask + edge_wear * 0.12).clamp(0.06, 0.34);
                    let tr = (0.46 + lobe_pillow * 0.09 - mid_groove * 0.24 - lat_groove * 0.12 - edge_wear * 0.10)
                        .clamp(0.18, 0.58);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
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
            // Authentic crinkled deeply-incised olive-green interrupted-pinnate Solanum tomato frond (Round 5 Hero PBR):
            // Crisp high-frequency quilted bullate & rugose reticulate vein relief (norm_str = 4.8), lifted crisp sunlit
            // olive-green foliage ([0.16, 0.34, 0.08] -> [0.28, 0.48, 0.13]), varied raised-dome gloss vs matte vein
            // furrows (roughness = 0.22..0.68)!
            bleed = [0.21, 0.40, 0.10];
            norm_str = 4.8;
            // Slightly curving fuzzy glandular olive-green rachis with subtle basal anthocyanin tint
            c.stamp_curved_twig(
                (0.50, 0.032),
                (0.494, 0.38),
                (0.502, 0.72),
                0.016,
                0.006,
                [0.24, 0.28, 0.15],
                [0.27, 0.45, 0.13],
                8,
            );
            // Tiny intercalary (foliolule) leaflet pairs nestled between the major pairs — signature tomato botany!
            let intercalary: [(f32, f32, f32, f32, f32, f32, f32, u32); 4] = [
                (0.494, 0.34, PI * 0.5 + 1.24, 0.05, 0.115, 0.072, 0.92, 71),
                (0.502, 0.36, PI * 0.5 - 1.22, -0.05, 0.115, 0.072, 0.94, 73),
                (0.496, 0.59, PI * 0.5 + 1.12, 0.04, 0.105, 0.066, 0.97, 79),
                (0.504, 0.61, PI * 0.5 - 1.10, -0.04, 0.105, 0.066, 0.98, 83),
            ];
            for &(cx, cy, ang, curv, l, w, sh, sd) in &intercalary {
                c.stamp_tomato_leaflet(cx, cy, ang, curv, l, w, 2.0, 7.0, sh, sd);
            }

            // 3 opposite/sub-opposite pairs of large deeply-incised crinkled leaflets + 1 large 3-lobed terminal leaflet
            let major_leaflets: [(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, u32); 7] = [
                // Lower major pair
                (0.494, 0.20, 0.455, 0.21, PI * 0.5 + 1.16, 0.07, 0.34, 0.21, 3.5, 0.90, 101),
                (0.504, 0.22, 0.542, 0.23, PI * 0.5 - 1.14, -0.07, 0.34, 0.21, 3.5, 0.92, 103),
                // Middle major pair (widest lush incised leaflets)
                (0.494, 0.47, 0.456, 0.48, PI * 0.5 + 1.02, 0.06, 0.37, 0.22, 4.0, 0.96, 107),
                (0.504, 0.49, 0.542, 0.50, PI * 0.5 - 1.00, -0.06, 0.37, 0.22, 4.0, 0.98, 109),
                // Upper major pair
                (0.496, 0.69, 0.466, 0.70, PI * 0.5 + 0.76, 0.05, 0.27, 0.165, 3.0, 1.01, 113),
                (0.504, 0.70, 0.534, 0.71, PI * 0.5 - 0.76, -0.05, 0.27, 0.165, 3.0, 1.03, 127),
                // Large deeply-lobed terminal leaflet
                (0.502, 0.71, 0.502, 0.725, PI * 0.5 - 0.02, 0.03, 0.235, 0.195, 3.0, 1.05, 131),
            ];
            for &(rx, ry, lx, ly, ang, curv, l, w, lobes, sh, sd) in &major_leaflets {
                c.stamp_twig(rx, ry, lx, ly, 0.008, 0.006, [0.26, 0.44, 0.13]);
                c.stamp_tomato_leaflet(lx, ly, ang, curv, l, w, lobes, 12.0, sh, sd);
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
            // Smooth, thick, glossy waxy Phalaenopsis moth orchid basal strap leaf with central folded keel,
            // fine parallel monocot striations, and strict zero-alpha safety margin at py < 0.032 and py > 0.968!
            bleed = [0.10, 0.30, 0.10];
            norm_str = 1.8;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py <= 0.032 || py >= 0.968 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let t = ((py - 0.042) / 0.916).clamp(0.0, 1.0);
                    let half_w = (0.34 * (t * PI).sin().max(0.0).powf(0.42) * (0.78 + 0.30 * t)).max(0.004);
                    let v = dx.abs() / half_w;
                    let aa = smooth((1.02 - v) / 0.06)
                        * smooth((py - 0.032) / 0.032)
                        * smooth((0.968 - py) / 0.032);
                    if aa <= 0.01 {
                        continue;
                    }
                    let crease = (1.0 - (dx.abs() / 0.028).min(1.0)).max(0.0).powf(2.0);
                    let para = ((dx * 92.0).cos().abs()).max(0.0).powf(3.0) * 0.12 * (1.0 - v * 0.5);
                    let wax_n = tile_fbm(px, py, 12, 12, 3, 619);
                    let fold = if dx >= 0.0 { 1.04 } else { 0.96 };
                    let base = scale3(
                        lerp3([0.075, 0.250, 0.085], [0.165, 0.390, 0.135], (t * 0.50 + (1.0 - v * v).max(0.0) * 0.35 + wax_n * 0.15).clamp(0.0, 1.0)),
                        fold,
                    );
                    let col = lerp3(base, [0.24, 0.46, 0.17], (crease * 0.32 + para * 0.40).min(1.0));
                    let h = (0.55 - crease * 0.16 + (1.0 - v * v).max(0.0) * 0.14 + para * 0.04).clamp(0.0, 1.0);
                    let r = (0.20 + crease * 0.05 + (wax_n - 0.5) * 0.04).clamp(0.18, 0.28);
                    c.blend_pixel(ix, iy, col, aa, h, r, 0.34 - crease * 0.10);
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
            // Authentic 5-leaflet imparipinnate Hybrid Tea Rose compound leaf (Round 5 Hero PBR):
            // Crisp glossy dark-emerald leaflets ([0.10, 0.28, 0.06] -> [0.20, 0.42, 0.11]) with sharp serrated
            // teeth, subtle burgundy tooth tips, deep recessed pinnate + reticulate veins (norm_str = 4.0), and
            // crisp glossy waxy cuticle roughness (0.08..0.20)!
            bleed = [0.14, 0.34, 0.08];
            norm_str = 4.0;
            // Central reddish-olive woody rose rachis from base petiole up to terminal leaflet
            c.stamp_curved_twig(
                (0.50, 0.032),
                (0.496, 0.32),
                (0.500, 0.585),
                0.014,
                0.007,
                [0.36, 0.18, 0.12],
                [0.26, 0.30, 0.11],
                7,
            );
            // Classic winged Rosa adnate basal stipules flanking the lower petiole
            c.stamp_leaf(0.495, 0.048, PI * 0.5 + 0.42, 0.115, 0.036, 0.0, 8.0, 0.60, [0.22, 0.32, 0.10], [0.38, 0.14, 0.11], 0.14, 0.8);
            c.stamp_leaf(0.505, 0.048, PI * 0.5 - 0.42, 0.115, 0.036, 0.0, 8.0, 0.60, [0.22, 0.32, 0.10], [0.38, 0.14, 0.11], 0.14, 0.8);

            // 5 imparipinnate leaflets: lower lateral pair + upper lateral pair + large apical terminal leaflet
            let rose_leaflets: [(f32, f32, f32, f32, f32, f32, f32, f32, f32, u32); 5] = [
                // Lower opposite lateral pair
                (0.496, 0.27, 0.455, 0.28, PI * 0.5 + 1.18, 0.06, 0.345, 0.225, 0.93, 211),
                (0.504, 0.28, 0.545, 0.29, PI * 0.5 - 1.18, -0.06, 0.345, 0.225, 0.95, 223),
                // Upper opposite lateral pair
                (0.496, 0.49, 0.456, 0.50, PI * 0.5 + 1.00, 0.05, 0.370, 0.242, 0.98, 227),
                (0.504, 0.50, 0.544, 0.51, PI * 0.5 - 1.00, -0.05, 0.370, 0.242, 1.00, 229),
                // Large terminal apical leaflet (tips cleanly at py ≈ 0.950)
                (0.500, 0.57, 0.500, 0.578, PI * 0.5 + 0.02, -0.03, 0.372, 0.258, 1.04, 233),
            ];
            for &(rx, ry, lx, ly, ang, curv, len, wid, sh, sd) in &rose_leaflets {
                // Short reddish-olive rose petiolule
                c.stamp_twig(rx, ry, lx, ly, 0.008, 0.0055, [0.36, 0.21, 0.13]);
                c.stamp_rose_leaflet(lx, ly, ang, curv, len, wid, 16.0, sh, sd);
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
