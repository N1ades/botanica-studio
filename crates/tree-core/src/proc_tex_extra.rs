//! Extended 512px procedural botanical PBR textures (8 bark/ground, 24 foliage, 8 flower/petal sets).
//! All textures synthesize synchronized Diffuse + Normal + Roughness + Translucency maps with
//! NaN-guarded math, realistic organic venation, and 8-pass RGB edge dilation via `LeafCanvas::finalize`.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use image::{Rgba, RgbaImage};

use crate::proc_tex::{
    LeafCanvas, ProceduralPbrSet, hash1, hash2i, height_to_normal, lerp3, scale3, smooth,
    tile_fbm, tile_noise, to_rgba8,
};

// =========================================================================
// Shared Periodic Cellular & Stamping Helpers
// =========================================================================

/// Fast tileable Voronoi/cellular distance & stable cell hash for clods, moss pillows, and bark plates.
#[inline]
fn tile_cellular(u: f32, v: f32, cells_x: i32, cells_y: i32, seed: u32) -> (f32, f32, f32) {
    let px = cells_x.max(1);
    let py = cells_y.max(1);
    let fx = u.rem_euclid(1.0) * px as f32;
    let fy = v.rem_euclid(1.0) * py as f32;
    let ix = fx.floor() as i32;
    let iy = fy.floor() as i32;

    let mut d1 = 9.0f32;
    let mut d2 = 9.0f32;
    let mut best_id = 0.5f32;

    for dy in -1..=1 {
        let cy = iy + dy;
        let cyw = cy.rem_euclid(py);
        for dx in -1..=1 {
            let cx = ix + dx;
            let cxw = cx.rem_euclid(px);
            let jx = hash2i(cxw, cyw, seed);
            let jy = hash2i(cxw, cyw, seed.wrapping_add(577));
            let px_c = cx as f32 + 0.15 + jx * 0.70;
            let py_c = cy as f32 + 0.15 + jy * 0.70;
            let dist = ((fx - px_c).powi(2) + (fy - py_c).powi(2)).max(0.0).sqrt();
            if dist < d1 {
                d2 = d1;
                d1 = dist;
                best_id = hash2i(cxw, cyw, seed.wrapping_add(1303));
            } else if dist < d2 {
                d2 = dist;
            }
        }
    }
    (d1, d2 - d1, best_id)
}

/// Minimum distance from point `p` to a quadratic Bezier curve (sampled smoothly) + parameter `t` in [0, 1].
#[inline]
fn dist_to_quad_bezier(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> (f32, f32) {
    let mut best_d2 = 1e9f32;
    let mut best_t = 0.0f32;
    let steps = 10;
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

/// Smooth polynomial maximum for organic rounded botanical sinuses between palmate lobes.
#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k.max(1e-5);
    a.max(b) + h * h * k * 0.25
}

/// Stamp a smooth quadratic Bezier curved twig/stem/petiole with color gradient.
#[allow(clippy::too_many_arguments)]
fn stamp_curved_stem(
    c: &mut LeafCanvas,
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
        c.stamp_twig(ax, ay, bx, by, wa, wb, col);
        ax = bx;
        ay = by;
    }
}

/// Curved (falcate/sickle) veined leaf stamper with smooth spine curvature and realistic venation.
#[allow(clippy::too_many_arguments)]
fn stamp_curved_leaf(
    c: &mut LeafCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
    curve: f32,
    len: f32,
    wid: f32,
    serrate: f32,
    shape_pow: f32,
    base_col: [f32; 3],
    tip_col: [f32; 3],
    vein_col: [f32; 3],
    rough_base: f32,
    trans_base: f32,
) {
    let ca = angle.cos();
    let sa = angle.sin();
    let pad = wid * 0.8 + len * curve.abs() + 0.02;
    let ex = cx + ca * len;
    let ey = cy + sa * len;
    let (x0, x1, y0, y1) = c.uv_bounds(
        cx.min(ex) - pad,
        cx.max(ex) + pad,
        cy.min(ey) - pad,
        cy.max(ey) + pad,
    );

    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - cx;
            let dy = py - cy;
            let along = dx * ca + dy * sa;
            let across_raw = -dx * sa + dy * ca;
            let u = along / len.max(1e-5);
            if u < -0.04 || u > 1.04 {
                continue;
            }
            let u01 = u.clamp(0.0, 1.0);
            let spine_off = curve * len * u01 * u01;
            let across = across_raw - spine_off;
            let mut profile = (u01 * PI).sin().max(0.0).powf(shape_pow) * (1.0 - 0.16 * u01);
            if serrate > 0.5 {
                let teeth = ((u01 * serrate).fract() - 0.5).abs() * 2.0;
                profile *= 0.90 + 0.12 * teeth;
            }
            let half_w = wid * 0.5 * profile;
            let v = across.abs() / half_w.max(1e-5);
            if v > 1.12 {
                continue;
            }
            let aa = smooth((1.03 - v) / 0.11) * smooth((1.02 - u) / 0.05) * smooth((u + 0.02) / 0.05);
            if aa <= 0.01 {
                continue;
            }
            let midrib = (1.0 - (across.abs() / (wid * 0.042).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
            let chevron = ((u01 * 9.0 - across.abs() / wid.max(1e-5) * 3.0).fract() - 0.5).abs() * 2.0;
            let lat_vein = (1.0 - smooth(chevron / 0.20)) * (1.0 - v * 0.65) * 0.36;
            let tot_v = (midrib * 0.80 + lat_vein).min(1.0);
            let fold = if across > 0.0 { 1.04 } else { 0.96 };
            let mut col = scale3(lerp3(base_col, tip_col, u01 * 0.70 + (1.0 - v) * 0.30), fold);
            col = lerp3(col, vein_col, tot_v * 0.54);
            let h = 0.50 + (1.0 - v * v).max(0.0) * 0.24 + tot_v * 0.16;
            let r = (rough_base + v * 0.10 - tot_v * 0.05).clamp(0.14, 0.92);
            let t = (trans_base - tot_v * 0.26).clamp(0.16, 0.92);
            c.blend_pixel(ix, iy, col, aa, h, r, t);
        }
    }
}

/// Bilobed fan-shaped Ginkgo leaf stamper with wavy outer rim, central sinus notch, and dichotomous veins.
#[allow(clippy::too_many_arguments)]
fn stamp_ginkgo_leaf(
    c: &mut LeafCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
    radius: f32,
    half_fan: f32,
    notch_depth: f32,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    rim_col: [f32; 3],
    shade: f32,
) {
    let pad = radius * 1.15 + 0.015;
    let (x0, x1, y0, y1) = c.uv_bounds(cx - pad, cx + pad, cy - pad, cy + pad);

    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - cx;
            let dy = py - cy;
            let dist = (dx * dx + dy * dy).max(0.0).sqrt();
            if dist > pad || dist < 1e-5 {
                continue;
            }
            let theta = ((dy.atan2(dx) - angle + PI).rem_euclid(TAU)) - PI;
            let ath = theta.abs();
            if ath > half_fan * 1.14 {
                continue;
            }
            // Gently convex fan side edges near petiole flaring cleanly into rounded outer lobes
            let fan_t = ath / half_fan.max(1e-5);
            let side_aa = smooth((1.03 - fan_t) / 0.08);
            if side_aa <= 0.01 {
                continue;
            }
            // Central bilobed cleft notch at theta ≈ 0 + organic wavy scalloped outer margin
            let notch = notch_depth * (-(ath / 0.17).powi(2)).exp();
            let wave = 0.036 * (theta * 11.0).cos() + 0.018 * (theta * 19.0 + 0.8).sin();
            let side_round = 1.0 - 0.14 * fan_t.max(0.0).powf(2.6);
            let max_r = radius * (side_round + wave - notch).max(0.18);
            let rn = dist / max_r.max(1e-5);
            let outer_aa = smooth((1.02 - rn) / 0.065) * smooth((dist - 0.008) / 0.012);
            let aa = side_aa * outer_aa;
            if aa <= 0.01 {
                continue;
            }
            // Fine radiating dichotomous veins (pure fan venation, zero midrib!)
            let v1 = ((theta * 36.0 + (rn * 2.5).sin() * 0.18).cos().abs()).max(0.0).powf(5.0);
            let v2 = ((theta * 72.0).cos().abs()).max(0.0).powf(7.0) * smooth((rn - 0.42) / 0.25);
            let veins = (v1 * 0.65 + v2 * 0.45).min(1.0);

            let base_grad = lerp3(base_col, mid_col, smooth((rn - 0.12) / 0.58));
            let with_rim = lerp3(base_grad, rim_col, smooth((rn - 0.72) / 0.28) * 0.75);
            let mut col = scale3(with_rim, shade * (0.96 + 0.08 * (theta * 2.0).sin().abs()));
            col = lerp3(col, scale3(col, 0.84), veins * 0.34);
            // Subtle warm olive-amber vein highlights near base
            col = lerp3(col, [0.96, 0.84, 0.34], v1 * (1.0 - rn) * 0.22);

            let h = 0.50 + (1.0 - (rn - 0.45).abs()).max(0.0) * 0.18 + veins * 0.12 - notch * 0.25;
            let r = (0.40 + rn * 0.10 - veins * 0.04).clamp(0.28, 0.62);
            let t = (0.70 + rn * 0.16 - veins * 0.18).clamp(0.42, 0.90);
            c.blend_pixel(ix, iy, col, aa, h, r, t);
        }
    }
}

/// Delicate scalloped fan-shaped Adiantum (Maidenhair fern) leaflet stamper.
#[allow(clippy::too_many_arguments)]
fn stamp_maidenhair_pinna(
    c: &mut LeafCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
    radius: f32,
    base_col: [f32; 3],
    tip_col: [f32; 3],
    shade: f32,
) {
    let half_fan = 0.78f32;
    let pad = radius * 1.15 + 0.01;
    let (x0, x1, y0, y1) = c.uv_bounds(cx - pad, cx + pad, cy - pad, cy + pad);
    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - cx;
            let dy = py - cy;
            let dist = (dx * dx + dy * dy).max(0.0).sqrt();
            if dist > pad || dist < 1e-5 {
                continue;
            }
            let theta = ((dy.atan2(dx) - angle + PI).rem_euclid(TAU)) - PI;
            let fan_t = theta.abs() / half_fan;
            if fan_t > 1.12 {
                continue;
            }
            // 4 delicate rounded outer marginal scallops
            let scallop = 0.88 + 0.13 * ((theta * 5.2).cos().abs()).max(0.0).powf(0.55);
            let max_r = radius * scallop * (1.0 - 0.12 * fan_t * fan_t);
            let rn = dist / max_r.max(1e-5);
            let aa = smooth((1.03 - fan_t) / 0.10) * smooth((1.02 - rn) / 0.10) * smooth(dist / 0.008);
            if aa <= 0.01 {
                continue;
            }
            let veins = ((theta * 24.0).cos().abs()).max(0.0).powf(6.0);
            let mut col = scale3(lerp3(base_col, tip_col, rn.max(0.0).powf(0.8)), shade);
            col = lerp3(col, scale3(tip_col, 1.10), veins * 0.22);
            let h = 0.52 + (1.0 - rn * rn).max(0.0) * 0.16 + veins * 0.08;
            c.blend_pixel(ix, iy, col, aa, h, 0.46, 0.82);
        }
    }
}

/// Spiny concave-scalloped glossy holly leaf stamper (Ilex aquifolium).
#[allow(clippy::too_many_arguments)]
fn stamp_holly_leaf(
    c: &mut LeafCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
    len: f32,
    wid: f32,
    base_col: [f32; 3],
    tip_col: [f32; 3],
    shade: f32,
) {
    let ca = angle.cos();
    let sa = angle.sin();
    let pad = wid * 0.85 + 0.02;
    let ex = cx + ca * len;
    let ey = cy + sa * len;
    let (x0, x1, y0, y1) = c.uv_bounds(
        cx.min(ex) - pad,
        cx.max(ex) + pad,
        cy.min(ey) - pad,
        cy.max(ey) + pad,
    );

    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - cx;
            let dy = py - cy;
            let along = dx * ca + dy * sa;
            let across = -dx * sa + dy * ca;
            let u = along / len.max(1e-5);
            if u < -0.03 || u > 1.04 {
                continue;
            }
            let u01 = u.clamp(0.0, 1.0);
            let base_env = (u01 * PI).sin().max(0.0).powf(0.55) * (1.0 - 0.10 * u01);
            // Concave inward arcs meeting at sharp outward spiny tips (authentic holly margin!)
            let spine_phase = (u01 * 4.0 + if across > 0.0 { 0.0 } else { 0.08 }).fract();
            let bay = (spine_phase * PI).sin().max(0.0).powf(0.65);
            let spiny_mod = 1.06 - 0.34 * bay * smooth((0.92 - u01) / 0.12) * smooth((u01 - 0.08) / 0.12);
            let half_w = wid * 0.5 * base_env * spiny_mod;
            let v = across.abs() / half_w.max(1e-5);
            if v > 1.12 {
                continue;
            }
            let aa = smooth((1.03 - v) / 0.09) * smooth((1.02 - u) / 0.04) * smooth((u + 0.02) / 0.04);
            if aa <= 0.01 {
                continue;
            }
            let midrib = (1.0 - (across.abs() / (wid * 0.038).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
            let lateral = ((u01 * 5.0 - across.abs() / wid.max(1e-5) * 2.2).fract() - 0.5).abs() * 2.0;
            let vein = (1.0 - smooth(lateral / 0.16)) * (1.0 - v * 0.5) * 0.34;
            let rim = smooth((v - 0.84) / 0.16);
            let fold = if across > 0.0 { 1.06 } else { 0.93 };
            let mut col = scale3(lerp3(base_col, tip_col, u01 * 0.55 + (1.0 - v) * 0.45), shade * fold);
            col = lerp3(col, [0.46, 0.58, 0.30], (midrib * 0.72 + vein * 0.55).min(1.0) * 0.65);
            col = lerp3(col, [0.56, 0.60, 0.34], rim * 0.32);
            // Wavy 3D sculpted leaf surface height (cupped along bays, upturned at spine points!)
            let wave_h = (spine_phase * TAU).cos() * 0.10 * v;
            let h = 0.52 + (1.0 - v * v).max(0.0) * 0.22 + midrib * 0.16 + wave_h;
            let r = (0.18 + v * 0.04 - midrib * 0.02).clamp(0.14, 0.28);
            c.blend_pixel(ix, iy, col, aa, h, r, 0.26);
        }
    }
}

/// Glossy 3D spherical botanical berry stamper (for holly berry clusters).
fn stamp_berry(
    c: &mut LeafCanvas,
    bx: f32,
    by: f32,
    br: f32,
    dark_col: [f32; 3],
    bright_col: [f32; 3],
) {
    let pad = br * 1.15;
    let (x0, x1, y0, y1) = c.uv_bounds(bx - pad, bx + pad, by - pad, by + pad);
    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = (px - bx) / br.max(1e-5);
            let dy = (py - by) / br.max(1e-5);
            let r2 = dx * dx + dy * dy;
            if r2 > 1.15 {
                continue;
            }
            let r = r2.max(0.0).sqrt();
            let aa = smooth((1.02 - r) / 0.12);
            if aa <= 0.01 {
                continue;
            }
            let nz = (1.0 - r2.min(1.0)).max(0.0).sqrt();
            // Soft upper-left key highlight + rim bounce
            let lit = ((-dx * 0.45 + dy * 0.55 + nz * 0.72) * 0.55 + 0.45).clamp(0.0, 1.0);
            let spec = ((-dx * 0.38 + dy * 0.48 + nz * 0.79).max(0.0)).powf(16.0);
            // Tiny dark botanical calyx dimple at upper-right crown
            let calyx = smooth((0.20 - ((dx - 0.18).powi(2) + (dy - 0.22).powi(2)).max(0.0).sqrt()) / 0.10);
            let mut col = lerp3(dark_col, bright_col, lit);
            col = lerp3(col, [1.0, 0.88, 0.86], spec * 0.52);
            col = lerp3(col, [0.16, 0.06, 0.05], calyx * 0.78);
            let h = 0.65 + nz * 0.32 - calyx * 0.12;
            c.blend_pixel(ix, iy, col, aa, h, 0.14, 0.18);
        }
    }
}

/// Quilted/bullate puckered serrated leaf stamper (for Mint & Sage).
#[allow(clippy::too_many_arguments)]
fn stamp_textured_herb_leaf(
    c: &mut LeafCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
    len: f32,
    wid: f32,
    serrate: f32,
    shape_pow: f32,
    base_col: [f32; 3],
    tip_col: [f32; 3],
    vein_col: [f32; 3],
    rough_base: f32,
    pebble_freq: f32,
    bullate_strength: f32,
    fuzzy_rim: f32,
    shade: f32,
) {
    let ca = angle.cos();
    let sa = angle.sin();
    let pad = wid * 0.75 + 0.015;
    let ex = cx + ca * len;
    let ey = cy + sa * len;
    let (x0, x1, y0, y1) = c.uv_bounds(
        cx.min(ex) - pad,
        cx.max(ex) + pad,
        cy.min(ey) - pad,
        cy.max(ey) + pad,
    );

    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - cx;
            let dy = py - cy;
            let along = dx * ca + dy * sa;
            let across = -dx * sa + dy * ca;
            let u = along / len.max(1e-5);
            if u < -0.03 || u > 1.04 {
                continue;
            }
            let u01 = u.clamp(0.0, 1.0);
            let mut profile = (u01 * PI).sin().max(0.0).powf(shape_pow) * (1.0 - 0.12 * u01);
            if serrate > 0.5 {
                let teeth = ((u01 * serrate).fract() - 0.5).abs() * 2.0;
                profile *= 0.86 + 0.16 * teeth;
            }
            let half_w = wid * 0.5 * profile;
            let v = across.abs() / half_w.max(1e-5);
            if v > 1.10 {
                continue;
            }
            let aa = smooth((1.03 - v) / 0.10) * smooth((1.02 - u) / 0.04) * smooth((u + 0.02) / 0.04);
            if aa <= 0.01 {
                continue;
            }
            let midrib = (1.0 - (across.abs() / (wid * 0.045).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
            let lat_phase = u01 * 7.5 - across.abs() / wid.max(1e-5) * 3.0;
            let lat_line = (lat_phase.fract() - 0.5).abs() * 2.0;
            let lat_vein = (1.0 - smooth(lat_line / 0.22)) * (1.0 - v * 0.50);
            // Quilted / bullate domed pillows between veins + fine cobblestone pebble texture
            let quilt = (lat_phase * TAU).sin().abs().max(0.0).powf(0.55)
                * ((across / wid.max(1e-5) * pebble_freq * PI).sin().abs()).max(0.0).powf(0.55);
            let micro_peb = tile_fbm(px, py, 26, 26, 3, 2111);
            let bump = (quilt * 0.65 + micro_peb * 0.35) * (1.0 - midrib * 0.8);
            let tot_v = (midrib * 0.85 + lat_vein * 0.65).min(1.0);

            let fold = if across > 0.0 { 1.04 } else { 0.96 };
            let mut col = scale3(lerp3(base_col, tip_col, u01 * 0.55 + bump * 0.45), shade * fold);
            // Sunken vein grooves darken slightly, sunlit quilted domes brighten slightly
            col = lerp3(col, vein_col, tot_v * 0.52);
            col = scale3(col, 0.92 + bump * 0.16 * bullate_strength);
            // Silvery trichome velvet sheen toward leaf edges (essential for Sage!)
            if fuzzy_rim > 0.01 {
                let rim_fuzz = smooth((v - 0.55) / 0.45) * fuzzy_rim;
                col = lerp3(col, [0.72, 0.78, 0.72], rim_fuzz * 0.52);
            }
            let h = 0.44 + (1.0 - v * v).max(0.0) * 0.16 + bump * 0.34 * bullate_strength - tot_v * 0.14;
            let r = (rough_base + (1.0 - bump) * 0.08).clamp(0.32, 0.88);
            let t = (0.62 - tot_v * 0.20 - fuzzy_rim * 0.22).clamp(0.28, 0.82);
            c.blend_pixel(ix, iy, col, aa, h, r, t);
        }
    }
}

/// 4-lobed fragrant Lilac (Syringa) star floret stamper.
#[allow(clippy::too_many_arguments)]
fn stamp_lilac_floret(
    c: &mut LeafCanvas,
    fx: f32,
    fy: f32,
    fr: f32,
    rot: f32,
    throat_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    depth: f32,
) {
    let pad = fr * 1.18;
    let (x0, x1, y0, y1) = c.uv_bounds(fx - pad, fx + pad, fy - pad, fy + pad);
    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - fx;
            let dy = py - fy;
            let r = (dx * dx + dy * dy).max(0.0).sqrt();
            if r > pad {
                continue;
            }
            let theta = dy.atan2(dx) + rot;
            // Distinct 4-lobed cross-shaped lilac corolla with soft rounded petal spoons
            let wave = ((theta * 4.0).cos() * 0.5 + 0.5).max(0.0).powf(0.62);
            let rad = fr * (0.34 + 0.66 * wave);
            if r > rad * 1.06 {
                continue;
            }
            let aa = smooth((rad * 1.04 - r) / (fr * 0.15).max(1e-5));
            if aa <= 0.01 {
                continue;
            }
            let t = (r / fr.max(1e-5)).clamp(0.0, 1.0);
            let col_base = if t < 0.35 {
                lerp3(throat_col, mid_col, t / 0.35)
            } else {
                lerp3(mid_col, tip_col, (t - 0.35) / 0.65)
            };
            let crease = ((theta * 4.0).sin().abs()).max(0.0).powf(4.0);
            let col = scale3(col_base, depth * (1.0 - crease * 0.14));
            let h = 0.52 + (1.0 - t) * 0.24 + wave * 0.16;
            c.blend_pixel(ix, iy, col, aa, h, 0.42, 0.82);
        }
    }
}

/// Ruffled 5-sepal Delphinium floret with crisp contrasting pale-white central "bee".
#[allow(clippy::too_many_arguments)]
fn stamp_delphinium_floret(
    c: &mut LeafCanvas,
    fx: f32,
    fy: f32,
    fr: f32,
    rot: f32,
    bee_col: [f32; 3],
    inner_col: [f32; 3],
    outer_col: [f32; 3],
    depth: f32,
) {
    let pad = fr * 1.18;
    let (x0, x1, y0, y1) = c.uv_bounds(fx - pad, fx + pad, fy - pad, fy + pad);
    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - fx;
            let dy = py - fy;
            let r = (dx * dx + dy * dy).max(0.0).sqrt();
            if r > pad {
                continue;
            }
            let theta = dy.atan2(dx) + rot;
            let petal_wave = ((theta * 5.0).cos() * 0.5 + 0.5).max(0.0).powf(0.58);
            let ruffle = 1.0 + 0.06 * (theta * 15.0).sin();
            let rad = fr * (0.46 + 0.54 * petal_wave) * ruffle;
            if r > rad * 1.06 {
                continue;
            }
            let aa = smooth((rad * 1.04 - r) / (fr * 0.14).max(1e-5));
            if aa <= 0.01 {
                continue;
            }
            let t = (r / fr.max(1e-5)).clamp(0.0, 1.0);
            let vein = ((theta * 20.0).cos().abs()).max(0.0).powf(5.0) * 0.18;
            let mut col = lerp3(inner_col, outer_col, t.max(0.0).powf(0.75));
            col = lerp3(col, scale3(outer_col, 0.72), vein);
            // Contrasting pale-white ruffled central "bee" petals
            let bee_r = fr * (0.26 + 0.08 * ((theta * 4.0 + 0.4).cos() * 0.5 + 0.5));
            let bee_mask = smooth((bee_r - r) / (fr * 0.09).max(1e-5));
            col = lerp3(col, bee_col, bee_mask * 0.94);
            // Tiny warm amber-gold stamen center dot
            let eye = smooth((fr * 0.08 - r) / (fr * 0.05).max(1e-5));
            col = lerp3(col, [0.92, 0.80, 0.32], eye * 0.75);
            col = scale3(col, depth);
            let h = 0.54 + (1.0 - t) * 0.22 + bee_mask * 0.14 + ruffle * 0.06;
            c.blend_pixel(ix, iy, col, aa, h, 0.40, 0.78);
        }
    }
}

/// Papery translucent Bougainvillea bract with bold reticulate crimson vein netting.
#[allow(clippy::too_many_arguments)]
fn stamp_bougainvillea_bract(
    c: &mut LeafCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
    len: f32,
    wid: f32,
    base_col: [f32; 3],
    outer_col: [f32; 3],
    vein_col: [f32; 3],
    shade: f32,
) {
    let ca = angle.cos();
    let sa = angle.sin();
    let pad = wid * 0.80 + 0.02;
    let ex = cx + ca * len;
    let ey = cy + sa * len;
    let (x0, x1, y0, y1) = c.uv_bounds(
        cx.min(ex) - pad,
        cx.max(ex) + pad,
        cy.min(ey) - pad,
        cy.max(ey) + pad,
    );

    for iy in y0..=y1 {
        for ix in x0..=x1 {
            let (px, py) = c.px_to_uv(ix, iy);
            let dx = px - cx;
            let dy = py - cy;
            let along = dx * ca + dy * sa;
            let across = -dx * sa + dy * ca;
            let u = along / len.max(1e-5);
            if u < -0.05 || u > 1.04 {
                continue;
            }
            let u01 = u.clamp(0.0, 1.0);
            let crinkle = 0.96 + 0.04 * (u01 * 14.0 + across * 24.0).sin();
            // Ovate-cordate pointed papery bract profile
            let profile = (u01 * PI).sin().max(0.0).powf(0.52) * (1.16 - 0.34 * u01) * crinkle;
            let half_w = wid * 0.5 * profile;
            let v = across.abs() / half_w.max(1e-5);
            if v > 1.10 {
                continue;
            }
            let aa = smooth((1.03 - v) / 0.09) * smooth((1.02 - u) / 0.045) * smooth((u + 0.04) / 0.06);
            if aa <= 0.01 {
                continue;
            }
            let midrib = (1.0 - (across.abs() / (wid * 0.028).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
            let lat_p = (u01 * 6.5 - across.abs() / wid.max(1e-5) * 2.8).fract();
            let lat_v = (1.0 - smooth(((lat_p - 0.5).abs() * 2.0) / 0.15)) * (1.0 - v * 0.35);
            // Delicate secondary papery vein netting
            let net_n = tile_fbm(px, py, 20, 20, 3, 2971);
            let net_v = (1.0 - smooth(((net_n - 0.5).abs() * 2.0) / 0.14)) * 0.35;
            let tot_v = (midrib * 0.85 + lat_v * 0.65 + net_v).min(1.0);

            let paper_crinkle = (tile_fbm(px, py, 10, 10, 3, 2999) - 0.5) * 0.10;
            let mut col = lerp3(base_col, outer_col, u01 * 0.55 + v * 0.45);
            col = lerp3(col, vein_col, tot_v * 0.62);
            col = scale3(col, shade * (1.0 + paper_crinkle));
            let h = 0.50 + (1.0 - v * v).max(0.0) * 0.16 + tot_v * 0.18 + paper_crinkle * 0.45;
            let r = (0.50 + v * 0.08 - tot_v * 0.06).clamp(0.38, 0.68);
            let t = (0.90 - tot_v * 0.24).clamp(0.54, 0.96);
            c.blend_pixel(ix, iy, col, aa, h, r, t);
        }
    }
}

/// Stamp a seamlessly tileable (toroidal-wrapped) gently curved pine needle, bark flake, or twig shard
/// directly into tileable 512x512 ground PBR buffers (diffuse, height, roughness).
#[allow(clippy::too_many_arguments)]
fn stamp_periodic_fiber(
    rgb_buf: &mut [[f32; 3]],
    h_buf: &mut [f32],
    r_buf: &mut [f32],
    size: usize,
    cx: f32,
    cy: f32,
    angle: f32,
    len: f32,
    wid: f32,
    curve: f32,
    col_base: [f32; 3],
    col_tip: [f32; 3],
    rough_val: f32,
    height_lift: f32,
    shadow_strength: f32,
    taper_tips: bool,
    seed: u32,
) {
    let n = size as i32;
    let inv_size = 1.0 / (size.max(1) as f32);
    let ca = angle.cos();
    let sa = angle.sin();
    let end_x = cx + ca * len;
    let end_y = cy + sa * len;
    let mid_x = cx + ca * len * 0.5 - sa * (curve * len);
    let mid_y = cy + sa * len * 0.5 + ca * (curve * len);
    let pad = wid * 3.4 + 0.008;

    let min_u = cx.min(end_x).min(mid_x) - pad;
    let max_u = cx.max(end_x).max(mid_x) + pad;
    let min_v = cy.min(end_y).min(mid_y) - pad;
    let max_v = cy.max(end_y).max(mid_y) + pad;

    let ix0 = (min_u * size as f32).floor() as i32;
    let ix1 = (max_u * size as f32).ceil() as i32;
    let iy0 = (min_v * size as f32).floor() as i32;
    let iy1 = (max_v * size as f32).ceil() as i32;
    let grain_phase = hash1(seed.wrapping_add(73)) * TAU;

    for iy in iy0..=iy1 {
        let pv = (iy as f32 + 0.5) * inv_size;
        let wy = iy.rem_euclid(n) as usize;
        for ix in ix0..=ix1 {
            let pu = (ix as f32 + 0.5) * inv_size;
            let dx = pu - cx;
            let dy = pv - cy;
            let along = dx * ca + dy * sa;
            let across = -dx * sa + dy * ca;
            let u = along / len.max(1e-5);
            if u < -0.14 || u > 1.14 {
                continue;
            }
            let u01 = u.clamp(0.0, 1.0);
            let ex = if u < 0.0 {
                -along
            } else if u > 1.0 {
                along - len
            } else {
                0.0
            };
            let arch = curve * len * 4.0 * u01 * (1.0 - u01);
            let da = across - arch;
            let dist = (da * da + ex * ex).max(0.0).sqrt();

            let hw = if taper_tips {
                wid * (0.42 + 0.58 * (u01 * PI).sin().max(0.0).powf(0.32))
            } else {
                let jag = 0.78 + 0.34 * ((u01 * 15.0 + grain_phase).sin().abs());
                wid * (0.58 + 0.42 * (u01 * PI).sin().max(0.0).powf(0.42)) * jag
            }
            .max(0.0012);

            if dist > hw * 2.8 {
                continue;
            }

            let wx = ix.rem_euclid(n) as usize;
            let idx = wy * size + wx;

            // Subtle grounded contact shadow beneath the fiber/needle so it rests naturally on the surface
            let s_da = da + hw * 0.55;
            let s_dist = (s_da * s_da + ex * ex).max(0.0).sqrt();
            let sh = smooth((hw * 2.25 - s_dist) / (hw * 1.25).max(0.0015)) * shadow_strength;
            if sh > 0.004 {
                rgb_buf[idx] = scale3(rgb_buf[idx], 1.0 - sh);
                h_buf[idx] = (h_buf[idx] - 0.025 * sh).clamp(0.0, 1.0);
            }

            if dist < hw * 1.28 {
                let aa = smooth((hw * 1.16 - dist) / (hw * 0.42).max(0.0010));
                if aa > 0.01 {
                    let frac = (dist / hw.max(1e-5)).min(1.0);
                    let cyl = (1.0 - frac * frac).max(0.0).sqrt();
                    let stria = 0.92 + 0.14 * ((u01 * 24.0 + da * 260.0 + grain_phase).sin() * 0.5 + 0.5);
                    let mut col = lerp3(col_base, col_tip, u01);
                    col = scale3(col, (0.80 + 0.28 * cyl) * stria);
                    rgb_buf[idx] = lerp3(rgb_buf[idx], col, aa);
                    let h_target = (h_buf[idx] + height_lift * (0.42 + 0.58 * cyl)).clamp(0.0, 1.0);
                    h_buf[idx] = h_buf[idx] * (1.0 - aa) + h_target * aa;
                    let r_here = (rough_val + (1.0 - cyl) * 0.04).clamp(0.52, 0.98);
                    r_buf[idx] = r_buf[idx] * (1.0 - aa) + r_here * aa;
                }
            }
        }
    }
}

/// Photorealistic 512x512 natural sunlit mid-tone sandy-loam garden soil (Round 5 Hero PBR):
/// Natural sunlit sandy-loam earth (`[0.24, 0.185, 0.135]` base -> `[0.42, 0.345, 0.265]` sunlit dry earth
/// crumbs & fine natural quartz/limestone grit grains, with rich medium-dark crevices `[0.13, 0.095, 0.068]`,
/// NEVER pitch-black!), strong fine-grained gritty clod normal map (`strength = 4.6`), and natural
/// matte-to-damp roughness (`0.62..0.94`)!
fn synth_soil_humus(size: u32) -> ProceduralPbrSet {
    let s = size as usize;
    let n = s * s;
    let inv_size = 1.0 / size.max(1) as f32;

    let mut rgb_buf = vec![[0.240f32, 0.185, 0.135]; n];
    let mut h_buf = vec![0.5f32; n];
    let mut r_buf = vec![0.82f32; n];

    let crevice_earth = [0.130f32, 0.095, 0.068];
    let damp_loam = [0.195f32, 0.148, 0.106];
    let base_loam = [0.240f32, 0.185, 0.135];
    let warm_crumb = [0.335f32, 0.268, 0.200];
    let dry_crumb = [0.420f32, 0.345, 0.265];
    let limestone_grit = [0.435f32, 0.375, 0.300];
    let quartz_grit = [0.468f32, 0.412, 0.342];

    for y in 0..s {
        let v = y as f32 * inv_size;
        for x in 0..s {
            let u = x as f32 * inv_size;

            // Strong two-stage seamless toroidal domain warp so sandy-loam clods are organically irregular
            let wx1 = (tile_fbm(u, v, 3, 3, 3, 1801) - 0.5) * 0.135;
            let wy1 = (tile_fbm(u, v, 3, 3, 3, 1811) - 0.5) * 0.135;
            let u1 = (u + wx1).rem_euclid(1.0);
            let v1 = (v + wy1).rem_euclid(1.0);

            let wx2 = (tile_fbm(u1, v1, 7, 7, 3, 1823) - 0.5) * 0.056;
            let wy2 = (tile_fbm(u1, v1, 7, 7, 3, 1831) - 0.5) * 0.056;
            let u2 = (u1 + wx2).rem_euclid(1.0);
            let v2 = (v1 + wy2).rem_euclid(1.0);

            // Multi-scale gritty sandy-loam clod aggregates + fine granular earth crumble
            let (cd1, ce1, cid1) = tile_cellular(u2, v2, 12, 12, 1871);
            let (cd2, ce2, cid2) = tile_cellular(u1, v1, 26, 26, 1889);
            let fbm_macro = tile_fbm(u2, v2, 4, 4, 5, 1847);
            let crag_mid = tile_fbm(u1, v1, 14, 14, 4, 1861);

            let g32 = tile_noise(u2, v2, 32, 32, 1877);
            let g64 = tile_noise(u1, v1, 64, 64, 1889);
            let g128 = tile_noise(u, v, 128, 128, 1901);
            let g192 = tile_noise(u, v, 192, 192, 1907);
            let g256 = tile_noise(u, v, 256, 256, 1913);
            let crumb = (g32 * 0.28 + g64 * 0.26 + g128 * 0.22 + g192 * 0.14 + g256 * 0.10).clamp(0.0, 1.0);
            let crumb_crisp = smooth((crumb - 0.22) / 0.54);

            // Soft natural fine granular sandy-loam micro-crevices (ZERO dark Voronoi cracked-mud canyon lines!)
            let clod_face1 = (1.0 - (cd1 * 1.12).min(1.0)).max(0.0).powf(0.66) * (0.52 + 0.48 * crag_mid);
            let clod_face2 = (1.0 - (cd2 * 1.16).min(1.0)).max(0.0).powf(0.74) * (0.48 + 0.52 * g64);
            let crevice1 = smooth((0.12 - ce1) / 0.10) * (0.38 + 0.22 * (1.0 - g64));
            let crevice2 = smooth((0.11 - ce2) / 0.09) * 0.28;
            let crevice = (crevice1 * 0.36 + crevice2 * 0.22).clamp(0.0, 0.55);

            // Natural sunlit moisture variation: warm dry sandy patches vs lightly damp garden loam
            let damp_zone = smooth((tile_fbm(u, v, 3, 3, 4, 1949) - 0.48) / 0.24);
            let dry_earth = smooth((tile_fbm(u1 + 0.23, v1 + 0.41, 5, 5, 3, 1933) - 0.42) / 0.26)
                * (1.0 - damp_zone * 0.48);

            // Fine natural quartz & limestone mineral grit grains scattered authentically across sandy loam
            let grit_raw = tile_noise(u, v, 112, 112, 1973) * 0.50 + tile_noise(u1, v1, 192, 192, 1987) * 0.50;
            let quartz_speck = smooth((grit_raw - 0.74) / 0.085);
            let (gd1, _gde, gid) = tile_cellular(u1, v1, 42, 42, 1993);
            let grit_r = 0.12 + gid * 0.08;
            let limestone_grain = smooth((grit_r - gd1) / 0.052) * smooth((gid - 0.72) / 0.12);

            // Natural sunlit sandy-loam albedo ([0.24, 0.185, 0.135] -> [0.42, 0.345, 0.265], crevices [0.13, 0.095, 0.068])
            let clod_tone = (cid1 * 0.36 + cid2 * 0.24 + crumb_crisp * 0.40).clamp(0.0, 1.0);
            let mut col = lerp3(base_loam, warm_crumb, (clod_tone * 0.72 + fbm_macro * 0.28).clamp(0.0, 1.0));
            let sunlit_crumb_mask = (dry_earth * 0.62
                + smooth((crumb_crisp - 0.52) / 0.28) * 0.48
                + clod_face1 * 0.22)
                .clamp(0.0, 1.0)
                * (1.0 - crevice * 0.72);
            col = lerp3(col, dry_crumb, sunlit_crumb_mask * 0.78);

            // Slightly deeper damp loam clusters (stays rich earthy mid-brown, NEVER dark crushed void!)
            let damp_clod_mask = smooth((0.46 - cid1) / 0.22) * (0.35 + 0.65 * damp_zone);
            col = lerp3(col, damp_loam, damp_clod_mask * 0.52);
            col = lerp3(col, crevice_earth, (crevice * 0.74).clamp(0.0, 0.80));
            col = scale3(col, 0.96 - damp_zone * 0.07 + g192 * 0.08 + g256 * 0.04);

            // Natural warm limestone & fine quartz sand grit grains
            col = lerp3(col, limestone_grit, limestone_grain * 0.72);
            col = lerp3(col, quartz_grit, quartz_speck * 0.58);

            // Strong fine-grained gritty clod height relief for strength = 4.6 normal map
            let h = (0.36
                + fbm_macro * 0.16
                + clod_face1 * 0.30
                + clod_face2 * 0.20
                + crumb_crisp * 0.20
                + g192 * 0.08
                + g256 * 0.06
                + limestone_grain * 0.14
                + quartz_speck * 0.07
                - crevice1 * 0.32
                - crevice2 * 0.16)
                .clamp(0.04, 0.98);

            // Natural matte-to-damp roughness (0.62..0.94): dry matte sandy crumbs vs slightly damp loam & smooth mineral grit
            let damp_clod = damp_zone * (0.45 + 0.55 * clod_face1) * (1.0 - crevice * 0.65);
            let r = (0.89
                - damp_clod * 0.21
                - damp_zone * 0.06
                - limestone_grain * 0.12
                - quartz_speck * 0.10
                + dry_earth * 0.05
                + crevice * 0.05
                + (g64 - 0.5) * 0.06)
                .clamp(0.62, 0.94);

            let idx = y * s + x;
            rgb_buf[idx] = col;
            h_buf[idx] = h;
            r_buf[idx] = r;
        }
    }

    // Pass 2: Scatter 200 sunlit weathered organic mulch flecks & tiny dry rootlet/bark crumbs (100% seamless!)
    for i in 0..200u32 {
        let seed = i * 53 + 701;
        let cx = hash1(seed);
        let cy = hash1(seed + 11);
        let ang = hash1(seed + 23) * TAU;
        let is_chip = i % 2 == 0;
        let len = if is_chip {
            0.013 + hash1(seed + 31) * 0.022
        } else {
            0.011 + hash1(seed + 31) * 0.018
        };
        let wid = if is_chip {
            0.0038 + hash1(seed + 41) * 0.0040
        } else {
            0.0017 + hash1(seed + 41) * 0.0018
        };
        let curve = (hash1(seed + 53) - 0.5) * 0.26;
        let shade = 0.86 + hash1(seed + 67) * 0.28;
        let is_damp_bit = hash1(seed + 83) < 0.30;
        let (col0, col1, rough_val) = if is_damp_bit {
            (
                scale3([0.195, 0.145, 0.100], shade),
                scale3([0.275, 0.210, 0.148], shade),
                (0.64 + hash1(seed + 79) * 0.12).clamp(0.62, 0.78),
            )
        } else {
            (
                scale3([0.285, 0.220, 0.158], shade),
                scale3([0.405, 0.332, 0.252], shade),
                (0.78 + hash1(seed + 79) * 0.15).clamp(0.76, 0.94),
            )
        };
        let lift = if is_chip { 0.21 } else { 0.14 };
        let sh_str = if is_chip { 0.18 } else { 0.13 };
        stamp_periodic_fiber(
            &mut rgb_buf,
            &mut h_buf,
            &mut r_buf,
            s,
            cx,
            cy,
            ang,
            len,
            wid,
            curve,
            col0,
            col1,
            rough_val,
            lift,
            sh_str,
            false,
            seed,
        );
    }

    let mut diff = RgbaImage::new(size, size);
    let mut rough = RgbaImage::new(size, size);
    let trans = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 255]));
    for y in 0..s {
        for x in 0..s {
            let idx = y * s + x;
            // Guard subtle floor so NO contact shadow can ever crush garden soil into pitch-black!
            let safe_col = [
                rgb_buf[idx][0].max(0.115),
                rgb_buf[idx][1].max(0.084),
                rgb_buf[idx][2].max(0.060),
            ];
            diff.put_pixel(x as u32, y as u32, to_rgba8(safe_col, 1.0));
            let rv = (r_buf[idx].clamp(0.62, 0.94) * 255.0) as u8;
            rough.put_pixel(x as u32, y as u32, Rgba([rv, rv, rv, 255]));
        }
    }
    let normal = height_to_normal(&h_buf, size, size, 4.6, true);
    ProceduralPbrSet {
        diffuse: Arc::new(diff),
        normal: Arc::new(normal),
        roughness: Arc::new(rough),
        translucency: Arc::new(trans),
    }
}

/// Photorealistic 512x512 vibrant natural sunlit woodland forest floor mosaic (Round 5 Hero PBR):
/// ZERO dark mud and ZERO repeating tiles! Rich velvety bryophyte olive-emerald cushions
/// (`[0.14, 0.26, 0.055]` -> `[0.28, 0.42, 0.095]`) interwoven cleanly via strong domain warping with
/// warm sunlit woodland humus/leaf-mold (`[0.22, 0.155, 0.095]` -> `[0.32, 0.23, 0.14]`) and fine dark
/// crevices (`[0.09, 0.075, 0.045]`).
fn synth_moss_bed(size: u32) -> ProceduralPbrSet {
    let s = size as usize;
    let n = s * s;
    let inv_size = 1.0 / size.max(1) as f32;

    let mut rgb_buf = vec![[0.18f32, 0.26, 0.07]; n];
    let mut h_buf = vec![0.5f32; n];
    let mut r_buf = vec![0.85f32; n];
    let mut moss_buf = vec![0.0f32; n];

    let fine_crevice = [0.090f32, 0.075, 0.045];
    let moss_crevice = [0.095f32, 0.165, 0.042];
    let moss_dark = [0.140f32, 0.260, 0.055];
    let moss_mid = [0.210f32, 0.345, 0.076];
    let moss_crown = [0.280f32, 0.420, 0.095];
    let moss_tip_glint = [0.330f32, 0.460, 0.118];

    let humus_base = [0.220f32, 0.155, 0.095];
    let humus_crumb = [0.275f32, 0.198, 0.122];

    let mold_mid = [0.260f32, 0.182, 0.108];
    let mold_sunlit = [0.320f32, 0.230, 0.140];
    let mold_ochre = [0.355f32, 0.260, 0.160];

    for y in 0..s {
        let v = y as f32 * inv_size;
        for x in 0..s {
            let u = x as f32 * inv_size;

            // Strong two-stage seamless macro domain warping (scales 2 & 4) so mosaic zones wind with ZERO repeating tiles!
            let wx1 = (tile_fbm(u, v, 2, 2, 3, 2003) - 0.5) * 0.190;
            let wy1 = (tile_fbm(u, v, 2, 2, 3, 2011) - 0.5) * 0.190;
            let u1 = (u + wx1).rem_euclid(1.0);
            let v1 = (v + wy1).rem_euclid(1.0);

            let wx2 = (tile_fbm(u1, v1, 4, 4, 3, 2017) - 0.5) * 0.078;
            let wy2 = (tile_fbm(u1, v1, 4, 4, 3, 2027) - 0.5) * 0.078;
            let u2 = (u1 + wx2).rem_euclid(1.0);
            let v2 = (v1 + wy2).rem_euclid(1.0);

            // Organic sunlit forest-floor archipelago: ~62% vibrant bryophyte moss cushions vs ~38% warm humus/leaf-mold
            let macro_island = tile_fbm(u1, v1, 2, 2, 4, 2039);
            let mid_island = tile_fbm(u2, v2, 3, 3, 4, 2053);
            let hummock = tile_fbm(u2, v2, 6, 6, 4, 2063);
            let moss_arch = macro_island * 0.56 + mid_island * 0.44;

            // Swirled non-grid bryophyte micro-fronds (direction smoothly rotated by curl warp — ZERO grid lines!)
            let curl_x = (tile_fbm(u, v, 5, 5, 3, 2069) - 0.5) * 0.058;
            let curl_y = (tile_fbm(u, v, 5, 5, 3, 2081) - 0.5) * 0.058;
            let ua = (u + curl_x).rem_euclid(1.0);
            let va = (v + curl_y).rem_euclid(1.0);
            let dir_w = smooth((tile_fbm(u1, v1, 4, 4, 2, 2083) - 0.25) / 0.50);

            let f28 = tile_noise(ua, va, 28, 56, 2087) * dir_w + tile_noise(ua, va, 56, 28, 2099) * (1.0 - dir_w);
            let f60 = tile_noise(ua, va, 60, 112, 2111) * (1.0 - dir_w) + tile_noise(ua, va, 112, 60, 2129) * dir_w;
            let f120 = tile_noise(ua, va, 120, 176, 2137) * dir_w + tile_noise(ua, va, 176, 120, 2143) * (1.0 - dir_w);
            let f192 = tile_noise(u, v, 192, 192, 2153);
            let f256 = tile_noise(u, v, 256, 256, 2161);

            // Organic velvety moss cushion topography (irregular warped domes + crisp feathery fronds)
            let sub_clump = tile_fbm(u2 + 0.19, v2 + 0.37, 13, 13, 3, 2179);
            let bristle = (f60 * 0.30 + f120 * 0.30 + f192 * 0.22 + f256 * 0.18).clamp(0.0, 1.0);
            let tuft_tip = smooth((bristle * 0.62 + f256 * 0.22 + sub_clump * 0.16 - 0.48) / 0.24);
            let moss_velvet = (f28 * 0.26 + bristle * 0.48 + sub_clump * 0.26).clamp(0.0, 1.0);

            // Feathery irregular moss-cushion border creeping naturally over warm sunlit humus & leaf-mold
            let fringe_jit = (sub_clump - 0.5) * 0.088 + (tuft_tip - 0.5) * 0.076;
            let moss_mask = smooth(((moss_arch + fringe_jit) - 0.465) / 0.076);
            let cushion_inner = smooth(((moss_arch + fringe_jit) - 0.495) / 0.14);

            // Vibrant sunlit velvety bryophyte olive-emerald cushions ([0.14, 0.26, 0.055] -> [0.28, 0.42, 0.095])
            let crown_t = (hummock * 0.38 + cushion_inner * 0.34 + moss_velvet * 0.28).clamp(0.0, 1.0);
            let mut moss_col = lerp3(moss_dark, moss_mid, smooth(crown_t / 0.58));
            moss_col = lerp3(moss_col, moss_crown, smooth((crown_t - 0.38) / 0.48));
            let peak_glint = smooth((tuft_tip * 0.55 + crown_t * 0.45 - 0.66) / 0.20);
            moss_col = lerp3(moss_col, moss_tip_glint, peak_glint * 0.52);
            let moss_shadow = smooth((0.36 - moss_velvet * 0.55 - hummock * 0.45) / 0.22);
            moss_col = lerp3(moss_col, moss_crevice, moss_shadow * 0.52);

            // Interwoven warm sunlit woodland humus & leaf-mold ([0.22, 0.155, 0.095] -> [0.32, 0.23, 0.14])
            let peat_crag = tile_fbm(u2, v2, 10, 10, 4, 2203);
            let peat_grain = (tile_noise(u1, v1, 48, 48, 2213) * 0.52 + f120 * 0.28 + f192 * 0.20).clamp(0.0, 1.0);
            let peat_fissure = smooth((0.32 - peat_crag * 0.70 - peat_grain * 0.30) / 0.15);
            let mut humus_col = lerp3(
                humus_base,
                humus_crumb,
                smooth((peat_grain * 0.62 + peat_crag * 0.38 - 0.22) / 0.54),
            );
            humus_col = lerp3(humus_col, fine_crevice, peat_fissure * 0.68);

            // Organic sunlit woodland leaf-mold drifts woven cleanly across the humus
            let mold_macro = tile_fbm(u1 + 0.31, v1 + 0.17, 3, 3, 4, 2243);
            let mold_flakes = tile_fbm(u2 + 0.13, v2 + 0.43, 14, 14, 3, 2267);
            let mold_edge = (mold_flakes - 0.5) * 0.14;
            let mold_mask = smooth(((mold_macro + mold_edge) - 0.450) / 0.140);
            let flake_rib = 1.0 - smooth(((mold_flakes - 0.5).abs() * 2.0) / 0.16);
            let mut mold_col = lerp3(
                mold_mid,
                mold_sunlit,
                smooth((mold_flakes * 0.60 + f60 * 0.40 - 0.20) / 0.56),
            );
            mold_col = lerp3(
                mold_col,
                mold_ochre,
                smooth((mold_flakes * 0.55 + f120 * 0.45 - 0.60) / 0.26) * 0.60,
            );
            mold_col = scale3(mold_col, 0.94 + flake_rib * 0.14);

            let earth_col = lerp3(humus_col, mold_col, mold_mask * 0.88);
            // Gentle shaded crevice rim where plush moss cushions overhang warm woodland humus
            let edge_ao = moss_mask * (1.0 - moss_mask) * 4.0;
            let col = lerp3(lerp3(earth_col, moss_col, moss_mask), fine_crevice, edge_ao * 0.24);

            // Bold sculpted mosaic height: fine humus crevices -> layered leaf-mold -> plush raised moss cushions
            let h_humus = (0.14 + peat_crag * 0.15 + peat_grain * 0.13 - peat_fissure * 0.10).clamp(0.03, 0.42);
            let h_mold = (0.22 + mold_flakes * 0.18 + flake_rib * 0.08 + f60 * 0.06).clamp(0.08, 0.50);
            let h_earth = h_humus * (1.0 - mold_mask * 0.85) + h_mold * (mold_mask * 0.85);
            let h_moss = (0.52
                + hummock * 0.18
                + cushion_inner * 0.12
                + sub_clump * 0.08
                + bristle * 0.09
                + tuft_tip * 0.11
                - moss_shadow * 0.09)
                .clamp(0.36, 0.98);
            let h = (h_earth * (1.0 - moss_mask) + h_moss * moss_mask).clamp(0.03, 0.98);

            // Realistic forest-floor roughness: damp woodland humus vs dry leaf-mold vs velvety matte moss
            let r_humus = (0.72 - (1.0 - peat_grain) * 0.08 + peat_fissure * 0.12).clamp(0.62, 0.84);
            let r_mold = (0.82 + (1.0 - mold_flakes) * 0.08 - flake_rib * 0.04).clamp(0.76, 0.92);
            let r_earth = r_humus * (1.0 - mold_mask) + r_mold * mold_mask;
            let r_moss = (0.92 - peak_glint * 0.08 + moss_shadow * 0.03).clamp(0.82, 0.95);
            let r = (r_earth * (1.0 - moss_mask) + r_moss * moss_mask).clamp(0.62, 0.95);

            let idx = y * s + x;
            rgb_buf[idx] = col;
            h_buf[idx] = h;
            r_buf[idx] = r;
            moss_buf[idx] = moss_mask;
        }
    }

    // Pass 2: Scatter warm sunlit woodland leaf-mold shards & tiny twig/humus flecks ONLY inside exposed earth zones
    for i in 0..150u32 {
        let seed = i * 67 + 2311;
        let cx = hash1(seed);
        let cy = hash1(seed + 13);
        let gx = ((cx * s as f32) as usize).min(s - 1);
        let gy = ((cy * s as f32) as usize).min(s - 1);
        // Only scatter litter fragments on exposed woodland humus / leaf-mold patches (never cluttering moss domes)
        if moss_buf[gy * s + gx] > 0.34 {
            continue;
        }
        let ang = hash1(seed + 29) * TAU;
        let is_mold_shard = i % 3 != 0;
        let len = if is_mold_shard {
            0.014 + hash1(seed + 37) * 0.022
        } else {
            0.012 + hash1(seed + 37) * 0.018
        };
        let wid = if is_mold_shard {
            0.0042 + hash1(seed + 43) * 0.0046
        } else {
            0.0019 + hash1(seed + 43) * 0.0019
        };
        let curve = (hash1(seed + 59) - 0.5) * 0.30;
        let shade = 0.84 + hash1(seed + 71) * 0.30;
        let (col0, col1, rough_val) = if is_mold_shard {
            (
                scale3([0.235, 0.165, 0.098], shade),
                scale3([0.335, 0.242, 0.148], shade),
                (0.78 + hash1(seed + 83) * 0.14).clamp(0.74, 0.92),
            )
        } else {
            (
                scale3([0.190, 0.135, 0.082], shade),
                scale3([0.275, 0.198, 0.122], shade),
                (0.70 + hash1(seed + 83) * 0.16).clamp(0.66, 0.88),
            )
        };
        stamp_periodic_fiber(
            &mut rgb_buf,
            &mut h_buf,
            &mut r_buf,
            s,
            cx,
            cy,
            ang,
            len,
            wid,
            curve,
            col0,
            col1,
            rough_val,
            0.14,
            0.14,
            false,
            seed,
        );
    }

    let mut diff = RgbaImage::new(size, size);
    let mut rough = RgbaImage::new(size, size);
    let trans = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 255]));
    for y in 0..s {
        for x in 0..s {
            let idx = y * s + x;
            let safe_col = [
                rgb_buf[idx][0].max(0.085),
                rgb_buf[idx][1].max(0.070),
                rgb_buf[idx][2].max(0.040),
            ];
            diff.put_pixel(x as u32, y as u32, to_rgba8(safe_col, 1.0));
            let rv = (r_buf[idx].clamp(0.62, 0.95) * 255.0) as u8;
            rough.put_pixel(x as u32, y as u32, Rgba([rv, rv, rv, 255]));
        }
    }

    let normal = height_to_normal(&h_buf, size, size, 4.6, true);
    ProceduralPbrSet {
        diffuse: Arc::new(diff),
        normal: Arc::new(normal),
        roughness: Arc::new(rough),
        translucency: Arc::new(trans),
    }
}

// =========================================================================
// 1. 8 Extended Tileable Bark & Organic Ground PBR Sets
// =========================================================================

pub(crate) fn synth_extra_bark(style: &str, size: u32) -> Option<ProceduralPbrSet> {
    if style == "soil_humus" {
        return Some(synth_soil_humus(size));
    }
    if style == "moss_bed" {
        return Some(synth_moss_bed(size));
    }
    let is_extra = matches!(
        style,
        "palm_ringed"
            | "eucalyptus_peeling"
            | "olive_gnarled"
            | "redwood_fibrous"
            | "bamboo_culm"
            | "cactus_ribbed"
    );
    if !is_extra {
        return None;
    }

    let mut diff = RgbaImage::new(size, size);
    let mut rough = RgbaImage::new(size, size);
    let trans = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 255]));
    let mut heights = vec![0.5f32; (size * size) as usize];

    let inv_size = 1.0 / size.max(1) as f32;
    for y in 0..size {
        let v = y as f32 * inv_size;
        for x in 0..size {
            let u = x as f32 * inv_size;
            let warp = (tile_fbm(u, v, 4, 4, 3, 1187) - 0.5) * 0.07;
            let uw = (u + warp).rem_euclid(1.0);

            let (rgb, h, r) = match style {
                "palm_ringed" => {
                    // Horizontal annular leaf-scar rings with staggered diamond scars & warm fibrous grey-brown bark
                    let ring_wave = (tile_fbm(u, v, 4, 6, 3, 1201) - 0.5) * 0.18;
                    // Even ring count (8.0) guarantees 100% seamless alternating diamond parity across v=0/1!
                    let ring_coord = (v * 8.0 + ring_wave).rem_euclid(8.0);
                    let ring_frac = ring_coord.fract();
                    let ring_idx = ring_coord.floor() as i32;
                    // Narrow deep recessed annular leaf-scar groove + raised weathered lip below it
                    let scar_dist = (ring_frac - 0.18).abs().min(1.0 - (ring_frac - 0.18).abs());
                    let groove = smooth((0.10 - scar_dist) / 0.08);
                    let lip = smooth((0.16 - (ring_frac - 0.30).abs()) / 0.12);
                    // Staggered diamond frond-base imbrication pattern
                    let u_shift = (u * 6.0 + (ring_idx.rem_euclid(2)) as f32 * 0.5).fract() - 0.5;
                    let v_diamond = (ring_frac - 0.55).abs();
                    let diamond = (1.0 - (u_shift.abs() * 1.45 + v_diamond * 1.15).min(1.0)).max(0.0).powf(0.85);
                    let fibers = tile_fbm(uw, v, 36, 8, 4, 1217);
                    let h_striation = tile_fbm(u, v, 10, 36, 3, 1231);

                    let internode = lerp3([0.42, 0.36, 0.29], [0.60, 0.53, 0.43], fibers * 0.60 + diamond * 0.40);
                    let with_lip = lerp3(internode, [0.67, 0.61, 0.53], lip * 0.45 * (0.6 + h_striation * 0.4));
                    let col = lerp3(with_lip, [0.21, 0.16, 0.12], groove * 0.85);
                    let h = (0.58 + diamond * 0.18 + lip * 0.14 + fibers * 0.12 - groove * 0.46).clamp(0.0, 1.0);
                    let r = (0.76 + groove * 0.18 + (1.0 - fibers) * 0.08).clamp(0.62, 0.98);
                    (col, h, r)
                }
                "eucalyptus_peeling" => {
                    // Smooth cream, buff, pale ochre, and sage-grey shedding bark ribbons
                    let u_rib = (u + (tile_fbm(u, v, 3, 3, 3, 1301) - 0.5) * 0.14).rem_euclid(1.0);
                    let r1 = tile_fbm(u_rib, v, 7, 2, 4, 1319);
                    let r2 = tile_fbm((u_rib + 0.39).rem_euclid(1.0), v, 5, 2, 3, 1361);
                    let grain = tile_fbm(u_rib, v, 26, 5, 3, 1381);
                    let wash = tile_fbm(u, v, 4, 4, 3, 1399);

                    let m1 = smooth((r1 - 0.47) / 0.040);
                    let m2 = smooth((r2 - 0.55) / 0.036);
                    let edge1 = (1.0 - ((r1 - 0.47).abs() / 0.028).min(1.0)).max(0.0).powf(1.5);
                    let edge2 = (1.0 - ((r2 - 0.55).abs() / 0.026).min(1.0)).max(0.0).powf(1.5);
                    let peel_shadow = (edge1 * 0.70 + edge2 * 0.85).min(1.0);

                    let cream_inner = lerp3([0.84, 0.80, 0.70], [0.75, 0.63, 0.47], wash * 0.70 + grain * 0.30);
                    let sage_mid = lerp3([0.56, 0.60, 0.54], [0.68, 0.67, 0.60], grain * 0.65 + wash * 0.35);
                    let buff_outer = lerp3([0.45, 0.38, 0.31], [0.58, 0.49, 0.39], grain);
                    let layered = lerp3(lerp3(cream_inner, sage_mid, m1), buff_outer, m2 * 0.88);
                    let col = scale3(layered, 1.0 - peel_shadow * 0.36);

                    let h = (0.36 + m1 * 0.24 + m2 * 0.26 + peel_shadow * 0.10 + grain * 0.05).clamp(0.0, 1.0);
                    let r = (0.42 + m1 * 0.14 + m2 * 0.24 + grain * 0.08).clamp(0.32, 0.88);
                    (col, h, r)
                }
                "olive_gnarled" => {
                    // Twisted, deeply fluted silver-grey gnarled Mediterranean olive wood
                    let twist_w = (tile_fbm(u, v, 4, 4, 4, 1409) - 0.5) * 0.20;
                    // Integer shift (+v) preserves 100% seamless vertical & horizontal tiling!
                    let ut = (u + v + twist_w).rem_euclid(1.0);
                    let f1 = (ut * TAU * 8.0 + tile_fbm(ut, v, 6, 4, 3, 1427) * 4.8).sin() * 0.5 + 0.5;
                    let f2 = (ut * TAU * 16.0 + tile_fbm(ut, v, 12, 6, 3, 1451) * 3.2).sin() * 0.5 + 0.5;
                    let flute = (f1 * 0.70 + f2 * 0.30).max(0.0).powf(1.38);
                    let fine = tile_fbm(ut, v, 28, 12, 4, 1471);
                    let lichen = smooth((tile_fbm(u, v, 5, 5, 3, 1493) - 0.73) / 0.12);

                    let dark_cleft = [0.18, 0.17, 0.15];
                    let mid_silver = [0.47, 0.46, 0.42];
                    let crest_ash = [0.65, 0.64, 0.58];
                    let bark = lerp3(dark_cleft, lerp3(mid_silver, crest_ash, fine * 0.6 + f2 * 0.4), flute);
                    let col = lerp3(bark, [0.52, 0.56, 0.44], lichen * 0.38);
                    let h = (flute * 0.74 + fine * 0.22 + lichen * 0.04).clamp(0.0, 1.0);
                    let r = (0.92 - flute * 0.18 + (1.0 - fine) * 0.08).clamp(0.64, 0.98);
                    (col, h, r)
                }
                "redwood_fibrous" => {
                    // Deep vertical cinnamon-reddish-brown fibrous furrowed ridges (Sequoia)
                    let macro_r = (uw * TAU * 9.0 + tile_fbm(uw, v, 6, 3, 4, 1531) * 4.2).sin() * 0.5 + 0.5;
                    let ridge = macro_r.max(0.0).powf(1.42);
                    let fibers = tile_fbm(uw, v, 48, 6, 4, 1559);
                    let check = smooth((tile_noise(uw, v, 14, 10, 1579) - 0.80) / 0.12);

                    let furrow_col = [0.17, 0.08, 0.05];
                    let cinnamon = [0.46, 0.20, 0.12];
                    let sunlit_red = [0.60, 0.30, 0.18];
                    let weathered = [0.54, 0.36, 0.27];
                    let ridge_col = lerp3(cinnamon, lerp3(sunlit_red, weathered, check * 0.45), fibers);
                    let col = lerp3(furrow_col, ridge_col, ridge);
                    let h = (ridge * 0.68 + fibers * 0.28 - check * 0.14).clamp(0.0, 1.0);
                    let r = (0.94 - ridge * 0.12 + (1.0 - fibers) * 0.06).clamp(0.72, 0.98);
                    (col, h, r)
                }
                "bamboo_culm" => {
                    // Smooth glossy waxy yellow-green bamboo internodes with crisp dark/white horizontal nodal rings
                    let node_w = (tile_fbm(u, v, 4, 3, 2, 1601) - 0.5) * 0.016;
                    let seg_v = (v * 3.0 + node_w).rem_euclid(1.0);
                    let dn = (seg_v - 0.50).abs();
                    let groove = smooth((0.014 - dn) / 0.008);
                    let sheath_ring = (1.0 - ((dn - 0.022).abs() / 0.014).min(1.0)).max(0.0).powf(1.5);
                    let upper_ring = (1.0 - ((dn - 0.044).abs() / 0.016).min(1.0)).max(0.0).powf(1.6);
                    let d_below = 0.50 - seg_v;
                    let wax_bloom = if d_below > 0.015 && d_below < 0.135 {
                        smooth((0.060 - (d_below - 0.065).abs()) / 0.042)
                    } else {
                        0.0
                    };

                    let striae = tile_fbm(u, v, 64, 4, 3, 1627);
                    let mottle = tile_fbm(u, v, 6, 4, 3, 1657);
                    let internode = lerp3([0.38, 0.52, 0.20], [0.58, 0.67, 0.28], mottle * 0.65 + striae * 0.35);
                    let with_wax = lerp3(internode, [0.78, 0.81, 0.72], wax_bloom * 0.68);
                    let with_rings = lerp3(with_wax, [0.64, 0.62, 0.42], (sheath_ring * 0.75 + upper_ring * 0.55).min(1.0));
                    let col = lerp3(with_rings, [0.16, 0.18, 0.10], groove * 0.90);

                    let h = (0.50 + striae * 0.04 + sheath_ring * 0.24 + upper_ring * 0.16 - groove * 0.30).clamp(0.0, 1.0);
                    let r = (0.24 + striae * 0.06 + wax_bloom * 0.44 + groove * 0.52).clamp(0.18, 0.88);
                    (col, h, r)
                }
                _ => {
                    // cactus_ribbed: glaucous waxy sage-blue-green epidermis with vertical ribs & pale woolly spine-areole dots
                    let ribs = 8.0f32;
                    let rows = 10.0f32;
                    let rib_wave = (u * TAU * ribs).cos() * 0.5 + 0.5;
                    let rib_idx = ((u * ribs + 0.5).floor() as i32).rem_euclid(ribs as i32);
                    let du = ((u * ribs + 0.5).fract() - 0.5) / ribs;
                    let dv = ((v * rows + (rib_idx & 1) as f32 * 0.5).fract() - 0.5) / rows;
                    let ad = (du * du + dv * dv).max(0.0).sqrt();
                    let areole = smooth((0.017 - ad) / 0.0065);
                    let pore = smooth((0.0052 - ad) / 0.0024);

                    let wax = tile_fbm(u, v, 14, 14, 4, 1709);
                    let micro = tile_noise(u, v, 48, 48, 1733);
                    let trough_col = [0.19, 0.32, 0.26];
                    let crest_col = [0.34, 0.50, 0.40];
                    let bloom_col = [0.44, 0.58, 0.50];
                    let skin = lerp3(trough_col, lerp3(crest_col, bloom_col, wax * 0.55), rib_wave.max(0.0).powf(0.85));
                    let with_areole = lerp3(skin, [0.78, 0.74, 0.63], areole * 0.86);
                    let col = lerp3(with_areole, [0.24, 0.21, 0.16], pore * 0.82);

                    let h = (0.14 + rib_wave.max(0.0).powf(0.85) * 0.66 + areole * 0.18 - pore * 0.08 + micro * 0.03).clamp(0.0, 1.0);
                    let r = (0.40 + (1.0 - rib_wave) * 0.12 + areole * 0.44 + wax * 0.06).clamp(0.32, 0.92);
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
        "eucalyptus_peeling" => 2.4,
        "bamboo_culm" => 2.8,
        "cactus_ribbed" => 3.4,
        "palm_ringed" => 3.6,
        "olive_gnarled" => 4.6,
        "redwood_fibrous" => 4.8,
        _ => 3.8,
    };
    let normal = height_to_normal(&heights, size, size, strength, true);

    Some(ProceduralPbrSet {
        diffuse: Arc::new(diff),
        normal: Arc::new(normal),
        roughness: Arc::new(rough),
        translucency: Arc::new(trans),
    })
}

// =========================================================================
// 2. 24 New Foliage Sets + 8 New Flower/Petal Sets (32 PBR Sets)
// =========================================================================

pub(crate) fn synth_extra_leaf_or_flower(style: &str, size: u32) -> Option<ProceduralPbrSet> {
    let is_extra = matches!(
        style,
        "ginkgo_fan"
            | "citrus_glossy"
            | "fig_palmate"
            | "olive_silver"
            | "eucalyptus_sickle"
            | "banana_paddle"
            | "fiddle_fig"
            | "calathea_striped"
            | "philodendron_velvet"
            | "pothos_variegated"
            | "boston_fern_frond"
            | "maidenhair_pinnae"
            | "holly_spiny"
            | "camellia_glossy"
            | "grape_palmate"
            | "mint_crinkled"
            | "sage_velvet"
            | "parsley_curly"
            | "dill_feathery"
            | "zucchini_marbled"
            | "artichoke_thistle"
            | "blood_grass"
            | "papyrus_umbel"
            | "blue_spruce_needles"
            | "petal_velvet_veined"
            | "petal_orchid_speckled"
            | "petal_iris_bearded"
            | "petal_poppy_blotch"
            | "petal_hibiscus"
            | "lilac_panicle"
            | "delphinium_spire"
            | "bougainvillea_bract"
    );
    if !is_extra {
        return None;
    }

    let mut c = LeafCanvas::new(size);
    let bleed: [f32; 3];
    let norm_str: f32;

    match style {
        // -----------------------------------------------------------------
        // 1. ginkgo_fan — Forked Ginkgo biloba spur-shoot carrying 20 delicate
        //    golden-autumn bilobed fan leaves cleanly inset from all 4 borders
        //    (zero clipped edges, luminous butter-gold margins with zero orange halo!)
        // -----------------------------------------------------------------
        "ginkgo_fan" => {
            bleed = [0.92, 0.80, 0.24];
            norm_str = 2.0;
            c.stamp_twig(0.50, 0.04, 0.50, 0.78, 0.012, 0.0045, [0.46, 0.39, 0.27]);
            c.stamp_twig(0.50, 0.24, 0.24, 0.52, 0.008, 0.0035, [0.48, 0.41, 0.28]);
            c.stamp_twig(0.50, 0.28, 0.76, 0.56, 0.008, 0.0035, [0.48, 0.41, 0.28]);
            c.stamp_twig(0.50, 0.50, 0.30, 0.74, 0.007, 0.0030, [0.48, 0.41, 0.28]);
            c.stamp_twig(0.50, 0.52, 0.70, 0.76, 0.007, 0.0030, [0.48, 0.41, 0.28]);

            let fans: [(f32, f32, f32, f32, f32, f32, f32, f32); 20] = [
                // Lower left & right spur clusters
                (0.46, 0.26, 0.34, 0.22, 2.55, 0.135, 0.24, 0.86),
                (0.54, 0.28, 0.66, 0.24, 0.58, 0.135, 0.24, 0.88),
                (0.36, 0.38, 0.24, 0.34, 2.38, 0.138, 0.26, 0.90),
                (0.64, 0.40, 0.76, 0.36, 0.74, 0.138, 0.25, 0.90),
                // Mid side spurs (kept safely inside 0.08..0.92!)
                (0.28, 0.48, 0.20, 0.50, 2.18, 0.132, 0.26, 0.92),
                (0.72, 0.52, 0.80, 0.54, 0.94, 0.132, 0.25, 0.93),
                (0.32, 0.46, 0.32, 0.56, 1.82, 0.142, 0.28, 0.96),
                (0.68, 0.49, 0.68, 0.58, 1.32, 0.142, 0.26, 0.96),
                // Inner crown sprays
                (0.50, 0.38, 0.42, 0.42, 2.04, 0.145, 0.28, 0.94),
                (0.50, 0.40, 0.58, 0.44, 1.12, 0.145, 0.26, 0.95),
                (0.50, 0.52, 0.41, 0.57, 1.88, 0.146, 0.28, 0.98),
                (0.50, 0.54, 0.59, 0.59, 1.26, 0.146, 0.26, 0.99),
                // Upper forked spurs
                (0.38, 0.64, 0.27, 0.68, 2.02, 0.132, 0.26, 0.98),
                (0.62, 0.66, 0.73, 0.70, 1.10, 0.132, 0.25, 0.98),
                (0.33, 0.70, 0.36, 0.76, 1.72, 0.136, 0.26, 1.01),
                (0.67, 0.72, 0.64, 0.77, 1.42, 0.136, 0.26, 1.01),
                // Apical sunlit rosette
                (0.50, 0.66, 0.44, 0.72, 1.74, 0.138, 0.28, 1.02),
                (0.50, 0.67, 0.56, 0.73, 1.38, 0.138, 0.26, 1.03),
                (0.50, 0.75, 0.46, 0.80, 1.66, 0.128, 0.24, 1.04),
                (0.50, 0.76, 0.54, 0.80, 1.48, 0.128, 0.24, 1.05),
            ];
            for &(tx, ty, lx, ly, ang, rad, notch, sh) in &fans {
                c.stamp_twig(tx, ty, lx, ly, 0.0045, 0.003, [0.74, 0.68, 0.28]);
                stamp_ginkgo_leaf(
                    &mut c,
                    lx,
                    ly,
                    ang,
                    rad,
                    0.96,
                    notch,
                    [0.74, 0.70, 0.22],
                    [0.95, 0.83, 0.22],
                    [0.98, 0.88, 0.30],
                    sh,
                );
            }
        }

        // -----------------------------------------------------------------
        // 2. citrus_glossy
        // -----------------------------------------------------------------
        "citrus_glossy" => {
            bleed = [0.13, 0.35, 0.12];
            norm_str = 2.4;
            c.stamp_twig(0.50, 0.02, 0.50, 0.84, 0.015, 0.006, [0.24, 0.36, 0.14]);
            c.stamp_twig(0.50, 0.26, 0.26, 0.60, 0.010, 0.004, [0.24, 0.38, 0.14]);
            c.stamp_twig(0.50, 0.30, 0.74, 0.64, 0.010, 0.004, [0.24, 0.38, 0.14]);

            let leaves: [(f32, f32, f32, f32, f32, f32); 9] = [
                (0.49, 0.16, PI * 0.5 - 0.96, 0.32, 0.17, 0.84),
                (0.51, 0.19, PI * 0.5 + 0.96, 0.32, 0.17, 0.86),
                (0.32, 0.48, PI * 0.5 + 0.66, 0.30, 0.16, 0.92),
                (0.68, 0.52, PI * 0.5 - 0.66, 0.30, 0.16, 0.92),
                (0.49, 0.42, PI * 0.5 - 0.58, 0.34, 0.18, 0.96),
                (0.51, 0.45, PI * 0.5 + 0.58, 0.34, 0.18, 0.98),
                (0.49, 0.64, PI * 0.5 - 0.42, 0.30, 0.16, 1.02),
                (0.51, 0.66, PI * 0.5 + 0.42, 0.30, 0.16, 1.02),
                (0.50, 0.68, PI * 0.5, 0.30, 0.16, 1.06),
            ];
            for &(cx, cy, ang, l, w, sh) in &leaves {
                // Signature Citrus winged petiole collar at leaf base
                c.stamp_leaf(
                    cx,
                    cy,
                    ang,
                    l * 0.18,
                    w * 0.28,
                    0.0,
                    0.0,
                    0.50,
                    scale3([0.14, 0.36, 0.12], sh),
                    scale3([0.22, 0.44, 0.16], sh),
                    0.22,
                    0.9,
                );
                let bx = cx + ang.cos() * l * 0.12;
                let by = cy + ang.sin() * l * 0.12;
                stamp_curved_leaf(
                    &mut c,
                    bx,
                    by,
                    ang,
                    0.04,
                    l * 0.90,
                    w,
                    0.0,
                    0.56,
                    scale3([0.07, 0.27, 0.10], sh),
                    scale3([0.18, 0.44, 0.15], sh),
                    [0.54, 0.68, 0.30],
                    0.22,
                    0.44,
                );
            }
        }

        // -----------------------------------------------------------------
        // 3. fig_palmate
        // -----------------------------------------------------------------
        "fig_palmate" => {
            bleed = [0.18, 0.38, 0.14];
            norm_str = 3.0;
            c.stamp_twig(0.50, 0.02, 0.50, 0.27, 0.024, 0.017, [0.32, 0.46, 0.20]);
            let hub_x = 0.50f32;
            let hub_y = 0.28f32;
            // 5 Ficus carica lobe axes (angle measured from +Y straight up, length, lobe width)
            let lobes: [(f32, f32, f32); 5] = [
                (0.00, 0.66, 0.165),
                (-0.92, 0.52, 0.145),
                (0.92, 0.52, 0.145),
                (-1.86, 0.34, 0.125),
                (1.86, 0.34, 0.125),
            ];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - hub_x;
                    let dy = py - hub_y;
                    let r_hub = (dx * dx + dy * dy).max(0.0).sqrt();
                    if r_hub > 0.72 {
                        continue;
                    }
                    // Smooth metric signed-distance union of 5 spatula-shaped rounded fig lobes + central palmate web
                    let mut field = 0.20 - r_hub;
                    let mut best_vein = 0.0f32;
                    let mut best_lat = 0.0f32;
                    for &(ang, len, lw) in &lobes {
                        let ax = ang.sin();
                        let ay = ang.cos();
                        let along = dx * ax + dy * ay;
                        let across = (dx * ay - dy * ax).abs();
                        let t = (along / len.max(1e-5)).clamp(0.0, 1.0);
                        // Iconic fig spatula lobe: narrower waist at sinus, wide rounded clubbed tip
                        let waist = 0.62 + 0.44 * smooth((t - 0.28) / 0.42);
                        let wave = 1.0 + 0.055 * (t * 14.0).sin();
                        let cap = (t * PI).sin().max(0.0).powf(0.38);
                        let half_w = lw * waist * cap * wave;
                        let ex_end = (along - len).max(0.0);
                        let ex_start = (-along).max(0.0);
                        let lobe_sd = half_w - (across * across + ex_end * ex_end + ex_start * ex_start).max(0.0).sqrt();
                        field = smax(field, lobe_sd, 0.044);
                        if along > 0.0 && along < len * 0.94 {
                            let pv = (1.0 - (across / (0.017 * (1.0 - t * 0.55)).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
                            if pv > best_vein {
                                best_vein = pv;
                            }
                            let lp = (t * 6.5 - across / lw.max(1e-5) * 1.6).fract();
                            let lv = (1.0 - smooth(((lp - 0.5).abs() * 2.0) / 0.18)) * (1.0 - (across / lw.max(1e-5)).min(1.0) * 0.6);
                            if lv > best_lat {
                                best_lat = lv;
                            }
                        }
                    }
                    // Smooth U-shaped cordate basal sinus cleft around petiole
                    let below = smooth((-dy - 0.01) / 0.065);
                    let basal_cut = 1.0 - below * (1.0 - smooth((dx.abs() - 0.036) / 0.048));
                    let aa = smooth((field + 0.007) / 0.014) * basal_cut;
                    if aa <= 0.01 {
                        continue;
                    }
                    let grain = tile_fbm(px, py, 20, 20, 3, 2141);
                    let tot_v = (best_vein * 0.90 + best_lat * 0.42).min(1.0);
                    let base = lerp3([0.13, 0.33, 0.12], [0.25, 0.46, 0.17], (r_hub / 0.65).clamp(0.0, 1.0) * 0.6 + grain * 0.4);
                    let col = lerp3(base, [0.62, 0.72, 0.38], tot_v * 0.68);
                    let h = 0.48 + (1.0 - (r_hub / 0.72).min(1.0)) * 0.14 + tot_v * 0.28 + grain * 0.08;
                    c.blend_pixel(ix, iy, col, aa, h, 0.58 + (1.0 - tot_v) * 0.06, 0.46 - tot_v * 0.16);
                }
            }
        }

        // -----------------------------------------------------------------
        // 4. olive_silver
        // -----------------------------------------------------------------
        "olive_silver" => {
            bleed = [0.38, 0.46, 0.36];
            norm_str = 2.2;
            let shoots = [
                (0.50f32, 0.02f32, 0.50f32, 0.90f32, 6usize),
                (0.50, 0.22, 0.20, 0.68, 4),
                (0.50, 0.28, 0.80, 0.72, 4),
            ];
            for &(ax, ay, bx, by, _) in &shoots {
                c.stamp_twig(ax, ay, bx, by, 0.012, 0.004, [0.46, 0.45, 0.38]);
            }
            for (si, &(ax, ay, bx, by, pairs)) in shoots.iter().enumerate() {
                let r_ang = (by - ay).atan2(bx - ax);
                for k in 0..pairs {
                    let t = (k as f32 + 0.35) / pairs as f32;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    for side in [-1.0f32, 1.0] {
                        let seed = (si * 43 + k * 11 + if side > 0.0 { 1 } else { 2 }) as u32;
                        let is_silver_under = hash1(seed + 19) > 0.60;
                        let d = 0.86 + hash1(seed) * 0.22;
                        let len = (0.20 + hash1(seed + 5) * 0.07) * (1.0 - t * 0.18);
                        let ang = r_ang - side * (0.58 + hash1(seed + 9) * 0.26);
                        let (c0, c1, vc, r_val) = if is_silver_under {
                            (
                                scale3([0.52, 0.58, 0.50], d),
                                scale3([0.68, 0.73, 0.65], d),
                                [0.76, 0.79, 0.72],
                                0.56,
                            )
                        } else {
                            (
                                scale3([0.24, 0.34, 0.22], d),
                                scale3([0.38, 0.48, 0.34], d),
                                [0.58, 0.64, 0.52],
                                0.42,
                            )
                        };
                        stamp_curved_leaf(
                            &mut c,
                            lx,
                            ly,
                            ang,
                            side * 0.07,
                            len,
                            len * 0.27,
                            0.0,
                            0.62,
                            c0,
                            c1,
                            vc,
                            r_val,
                            0.34,
                        );
                    }
                }
                stamp_curved_leaf(
                    &mut c,
                    bx,
                    by,
                    r_ang,
                    0.03,
                    0.18,
                    0.052,
                    0.0,
                    0.62,
                    [0.32, 0.42, 0.29],
                    [0.52, 0.60, 0.48],
                    [0.64, 0.70, 0.58],
                    0.46,
                    0.34,
                );
            }
        }

        // -----------------------------------------------------------------
        // 5. eucalyptus_sickle
        // -----------------------------------------------------------------
        "eucalyptus_sickle" => {
            bleed = [0.28, 0.46, 0.42];
            norm_str = 2.2;
            stamp_curved_stem(
                &mut c,
                (0.50, 0.02),
                (0.47, 0.44),
                (0.52, 0.88),
                0.013,
                0.005,
                [0.44, 0.25, 0.22],
                [0.54, 0.28, 0.24],
                8,
            );
            c.stamp_twig(0.48, 0.28, 0.26, 0.62, 0.008, 0.004, [0.50, 0.26, 0.22]);
            c.stamp_twig(0.49, 0.34, 0.74, 0.66, 0.008, 0.004, [0.50, 0.26, 0.22]);

            let sickles: [(f32, f32, f32, f32, f32, f32, f32); 13] = [
                (0.49, 0.14, PI * 0.5 - 0.85, -0.32, 0.34, 0.084, 0.82),
                (0.49, 0.18, PI * 0.5 + 0.82, 0.30, 0.34, 0.084, 0.84),
                (0.36, 0.42, PI * 0.5 + 0.52, 0.34, 0.34, 0.082, 0.88),
                (0.64, 0.46, PI * 0.5 - 0.54, -0.34, 0.34, 0.082, 0.88),
                (0.28, 0.58, PI * 0.5 + 0.32, 0.28, 0.30, 0.074, 0.92),
                (0.72, 0.62, PI * 0.5 - 0.34, -0.28, 0.30, 0.074, 0.92),
                (0.48, 0.38, PI * 0.5 - 0.48, -0.26, 0.36, 0.088, 0.94),
                (0.48, 0.44, PI * 0.5 + 0.44, 0.26, 0.36, 0.086, 0.96),
                (0.49, 0.58, PI * 0.5 - 0.36, -0.24, 0.33, 0.080, 0.98),
                (0.50, 0.62, PI * 0.5 + 0.36, 0.24, 0.33, 0.080, 1.00),
                (0.50, 0.74, PI * 0.5 - 0.22, -0.20, 0.28, 0.070, 1.02),
                (0.51, 0.76, PI * 0.5 + 0.22, 0.20, 0.28, 0.070, 1.04),
                (0.52, 0.82, PI * 0.5 - 0.04, -0.18, 0.25, 0.064, 1.06),
            ];
            for &(sx, sy, ang, curv, len, wid, sh) in &sickles {
                // Slender reddish eucalyptus petiole
                let px = sx + ang.cos() * 0.045;
                let py = sy + ang.sin() * 0.045;
                c.stamp_twig(sx, sy, px, py, 0.005, 0.0035, [0.56, 0.24, 0.22]);
                stamp_curved_leaf(
                    &mut c,
                    px,
                    py,
                    ang,
                    curv,
                    len,
                    wid,
                    0.0,
                    0.66,
                    scale3([0.20, 0.38, 0.36], sh),
                    scale3([0.36, 0.55, 0.50], sh),
                    [0.54, 0.66, 0.56],
                    0.46,
                    0.46,
                );
            }
        }

        // -----------------------------------------------------------------
        // 6. banana_paddle
        // -----------------------------------------------------------------
        "banana_paddle" => {
            bleed = [0.20, 0.46, 0.15];
            norm_str = 2.8;
            c.stamp_twig(0.50, 0.01, 0.50, 0.14, 0.032, 0.026, [0.46, 0.62, 0.26]);
            // Authentic asymmetrical wind-torn lateral margin slits following the parallel veins
            let tears: [(f32, f32, f32, f32); 6] = [
                (1.0, 0.24, 0.16, 0.013),
                (-1.0, 0.33, 0.11, 0.016),
                (1.0, 0.46, 0.10, 0.018),
                (-1.0, 0.55, 0.19, 0.013),
                (1.0, 0.67, 0.14, 0.015),
                (-1.0, 0.74, 0.13, 0.014),
            ];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.05 || py > 0.97 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let adx = dx.abs();
                    let t = ((py - 0.06) / 0.90).clamp(0.0, 1.0);
                    let half_w = 0.425 * (t * PI).sin().max(0.0).powf(0.30) * (0.92 + 0.10 * t);
                    let v = adx / half_w.max(0.005);
                    let mut aa = smooth((1.02 - v) / 0.04) * smooth((py - 0.06) / 0.035) * smooth((0.97 - py) / 0.035);
                    if aa <= 0.01 {
                        continue;
                    }
                    let mut tear_edge = 0.0f32;
                    for &(side, ty, start_x, tw) in &tears {
                        if dx * side > 0.0 && adx > start_x {
                            // Tear follows natural upward-arching parallel lateral veins
                            let tear_y = ty + adx * 0.22 + adx * adx * 0.16;
                            let sd = (py - tear_y).abs();
                            let depth_t = smooth((adx - start_x) / 0.06);
                            let w_here = tw * (0.35 + 0.95 * depth_t);
                            let cut = smooth((sd - w_here) / 0.009);
                            aa *= cut;
                            let rim = smooth((w_here + 0.014 - sd) / 0.012) * depth_t;
                            if rim > tear_edge {
                                tear_edge = rim;
                            }
                        }
                    }
                    if aa <= 0.01 {
                        continue;
                    }
                    let mid_w = 0.030 * (1.0 - t * 0.72) + 0.005;
                    let midrib = (1.0 - (adx / mid_w.max(1e-5)).min(1.0)).max(0.0).powf(1.8);
                    let vein_coord = py - adx * 0.22 - adx * adx * 0.16;
                    let lat_major = ((vein_coord * 28.0 * PI).sin().abs()).max(0.0).powf(6.0);
                    let lat_fine = ((vein_coord * 112.0 * PI).sin().abs()).max(0.0).powf(3.0) * 0.22;
                    let fold_sh = if dx >= 0.0 { 1.05 } else { 0.94 };

                    let mottle = tile_fbm(px, py, 8, 12, 3, 2203);
                    let mut col = scale3(lerp3([0.12, 0.38, 0.12], [0.28, 0.56, 0.18], t * 0.55 + mottle * 0.30 + (1.0 - v) * 0.15), fold_sh);
                    col = lerp3(col, [0.44, 0.66, 0.24], (lat_major * 0.30 + lat_fine * 0.22).min(1.0));
                    col = lerp3(col, [0.64, 0.76, 0.38], midrib * 0.78);
                    // Subtle natural bronze-olive healed wind-tear edges
                    col = lerp3(col, [0.42, 0.36, 0.16], tear_edge * 0.52);

                    let h = 0.48 + midrib * 0.34 + lat_major * 0.14 + (1.0 - v * v).max(0.0) * 0.10;
                    let r = (0.26 + v * 0.08 - midrib * 0.04 + tear_edge * 0.28).clamp(0.18, 0.72);
                    let tr = (0.68 - midrib * 0.44 - lat_major * 0.10).clamp(0.20, 0.80);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 7. fiddle_fig
        // -----------------------------------------------------------------
        "fiddle_fig" => {
            bleed = [0.11, 0.30, 0.11];
            norm_str = 3.2;
            c.stamp_twig(0.50, 0.01, 0.50, 0.14, 0.024, 0.018, [0.22, 0.36, 0.14]);
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.04 || py > 0.96 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let adx = dx.abs();
                    let t = ((py - 0.06) / 0.89).clamp(0.0, 1.0);
                    // Sculptural violin / lyre silhouette: rounded narrow base, pinched waist at t≈0.34, flaring broad wavy crown
                    let base_bell = 0.23 * (-((t - 0.16) / 0.17).powi(2)).exp();
                    let upper_crown = 0.43 * (-((t - 0.72) / 0.28).powi(2)).exp();
                    let body = 0.19 * (t * PI).sin().max(0.0).powf(0.45);
                    let lyre_w = (base_bell + upper_crown).max(body) * smooth((1.0 - t) / 0.10) * smooth(t / 0.08).max(0.25);
                    let ruffle = 1.0 + 0.065 * (t * 20.0 + if dx >= 0.0 { 0.4 } else { 1.7 }).sin();
                    let half_w = (lyre_w * ruffle).min(0.455);
                    let v = adx / half_w.max(0.004);
                    // Smooth cordate base notch around petiole
                    let below_b = smooth((0.08 - t) / 0.055);
                    let base_notch = 1.0 - below_b * (1.0 - smooth((adx - 0.018) / 0.044));
                    let aa = smooth((1.02 - v) / 0.045) * smooth((py - 0.05) / 0.03) * smooth((0.96 - py) / 0.035) * base_notch;
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (adx / (0.022 * (1.0 - t * 0.55) + 0.004)).min(1.0)).max(0.0).powf(2.0);
                    // Bold sweeping recessed lateral ribs creating quilted pillowy cushions between ribs
                    let rib_coord = t * 5.2 - adx * 1.9 - adx * adx * 2.2;
                    let rib_frac = rib_coord.fract();
                    let lat_rib = (1.0 - smooth(((rib_frac - 0.5).abs() * 2.0) / 0.16)) * (1.0 - v * 0.25);
                    let pillow = ((rib_frac * PI).sin().max(0.0).powf(0.65)) * (1.0 - midrib * 0.9);
                    let tot_v = (midrib + lat_rib * 0.80).min(1.0);

                    let fold = if dx >= 0.0 { 1.04 } else { 0.96 };
                    let mut col = scale3(lerp3([0.05, 0.22, 0.08], [0.16, 0.39, 0.14], pillow * 0.65 + t * 0.35), fold);
                    col = lerp3(col, [0.46, 0.62, 0.26], tot_v * 0.72);
                    // Recessed veins + raised puffy interveinal pillows + ruffled margin height
                    let h = 0.46 + pillow * 0.32 - lat_rib * 0.18 + midrib * 0.22 + (ruffle - 1.0) * 1.6 * v;
                    let r = (0.22 + v * 0.06 + lat_rib * 0.08).clamp(0.16, 0.42);
                    c.blend_pixel(ix, iy, col, aa, h, r, 0.36 - tot_v * 0.12);
                }
            }
        }

        // -----------------------------------------------------------------
        // 8. calathea_striped
        // -----------------------------------------------------------------
        "calathea_striped" => {
            bleed = [0.16, 0.34, 0.20];
            norm_str = 2.2;
            c.stamp_twig(0.50, 0.01, 0.50, 0.14, 0.018, 0.013, [0.34, 0.16, 0.20]);
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.05 || py > 0.96 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let adx = dx.abs();
                    let t = ((py - 0.06) / 0.89).clamp(0.0, 1.0);
                    let wave = 1.0 + 0.025 * (t * 18.0).sin();
                    let half_w = 0.385 * (t * PI).sin().max(0.0).powf(0.50) * (1.06 - 0.12 * t) * wave;
                    let v = adx / half_w.max(0.004);
                    let aa = smooth((1.02 - v) / 0.045) * smooth((py - 0.05) / 0.03) * smooth((0.96 - py) / 0.035);
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (adx / 0.016).min(1.0)).max(0.0).powf(2.0);
                    // Symmetrical feathery silvery-mint brush strokes along arched lateral veins!
                    let flow = t * 9.5 - adx * 3.8 - adx * adx * 2.5;
                    let stripe_wave = ((flow * TAU).sin() * 0.5 + 0.5).max(0.0);
                    let feather_band = smooth((stripe_wave - 0.36) / 0.24) * smooth((0.84 - v) / 0.18) * smooth((v - 0.07) / 0.08);
                    // Fine feathery silver-mint pinstripe lines inside each stroke
                    let fine_pinstripe = ((flow * TAU * 3.0).cos().abs()).max(0.0).powf(6.0) * smooth((0.88 - v) / 0.14);
                    let brush_noise = tile_fbm(px, py, 16, 24, 3, 2243);
                    let mint_paint = (feather_band * (0.72 + 0.28 * brush_noise) + fine_pinstripe * 0.42).clamp(0.0, 1.0);

                    let dark_forest = lerp3([0.05, 0.19, 0.10], [0.10, 0.28, 0.14], (1.0 - v) * 0.5 + brush_noise * 0.5);
                    let silver_mint = lerp3([0.48, 0.69, 0.54], [0.70, 0.84, 0.72], fine_pinstripe * 0.5 + (1.0 - v) * 0.5);
                    let mut col = lerp3(dark_forest, silver_mint, mint_paint * 0.88);
                    // Pale mint central spine
                    col = lerp3(col, [0.64, 0.80, 0.62], midrib * 0.72);
                    // Subtle deep burgundy-plum outer margin accent
                    let plum_rim = smooth((v - 0.91) / 0.09);
                    col = lerp3(col, [0.24, 0.09, 0.14], plum_rim * 0.55);

                    let h = 0.50 + (1.0 - v * v).max(0.0) * 0.18 + midrib * 0.18 + fine_pinstripe * 0.08;
                    let r = (0.36 + (1.0 - mint_paint) * 0.10).clamp(0.28, 0.52);
                    c.blend_pixel(ix, iy, col, aa, h, r, 0.46 + mint_paint * 0.14);
                }
            }
        }

        // -----------------------------------------------------------------
        // 9. philodendron_velvet
        // -----------------------------------------------------------------
        "philodendron_velvet" => {
            bleed = [0.07, 0.18, 0.11];
            norm_str = 2.8;
            c.stamp_twig(0.50, 0.01, 0.50, 0.24, 0.020, 0.015, [0.14, 0.26, 0.13]);
            // Exact curved crystalline primary lateral veins (paired left/right via adx)
            let lat_veins: [((f32, f32), (f32, f32), (f32, f32)); 6] = [
                ((0.00, 0.25), (0.14, 0.16), (0.28, 0.14)),
                ((0.00, 0.27), (0.19, 0.27), (0.37, 0.34)),
                ((0.00, 0.38), (0.19, 0.43), (0.36, 0.53)),
                ((0.00, 0.52), (0.17, 0.59), (0.31, 0.69)),
                ((0.00, 0.66), (0.13, 0.74), (0.23, 0.82)),
                ((0.00, 0.78), (0.08, 0.85), (0.14, 0.90)),
            ];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.05 || py > 0.97 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let adx = dx.abs();
                    let dy = py - 0.26;
                    let t = ((py - 0.07) / 0.89).clamp(0.0, 1.0);
                    // Deep cordate velvet heart leaf with lush basal ear-lobes and refined pointed drip-tip
                    let below = smooth((0.02 - dy) / 0.07);
                    let basal = (1.0 - below * (1.0 - smooth((adx - 0.016) / 0.052))) * smooth((py - 0.055) / 0.065);
                    let half_w = 0.43 * (t * PI).sin().max(0.0).powf(0.48) * (1.28 - 0.62 * t);
                    let v = adx / half_w.max(0.004);
                    let aa = smooth((1.02 - v) / 0.04) * smooth((0.97 - py) / 0.035) * basal;
                    if aa <= 0.01 {
                        continue;
                    }
                    // Midrib + 6 pairs of luminous crystalline curved primary veins
                    let mid_d = if py >= 0.24 { adx } else { (adx * adx + (py - 0.24).powi(2)).max(0.0).sqrt() };
                    let mid_w = 0.015 * (1.0 - t * 0.55) + 0.004;
                    let midrib = (1.0 - (mid_d / mid_w.max(1e-5)).min(1.0)).max(0.0).powf(1.8);
                    let mut lat_glow = 0.0f32;
                    let mut lat_core = 0.0f32;
                    for &(p0, p1, p2) in &lat_veins {
                        let (d, vt) = dist_to_quad_bezier(adx, py, p0, p1, p2);
                        let vw = 0.012 * (1.0 - vt * 0.60) + 0.003;
                        let core = (1.0 - (d / vw.max(1e-5)).min(1.0)).max(0.0).powf(1.8);
                        let halo = (1.0 - (d / (vw * 2.8).max(1e-5)).min(1.0)).max(0.0).powf(2.2) * 0.45;
                        if core > lat_core {
                            lat_core = core;
                        }
                        if halo > lat_glow {
                            lat_glow = halo;
                        }
                    }
                    let vein_core = (midrib + lat_core).min(1.0);
                    let vein_halo = (lat_glow + midrib * 0.5).min(1.0);
                    let velvet_n = tile_fbm(px, py, 32, 32, 3, 2281);

                    let velvet_dark = [0.04, 0.12, 0.07];
                    let velvet_sheen = [0.10, 0.23, 0.13];
                    let body = lerp3(velvet_dark, velvet_sheen, (1.0 - v * v).max(0.0) * 0.55 + velvet_n * 0.45);
                    let with_halo = lerp3(body, [0.24, 0.44, 0.30], vein_halo * 0.48);
                    let col = lerp3(with_halo, [0.72, 0.87, 0.74], vein_core * 0.86);

                    // Domed velvety cushions between recessed crystalline veins
                    let h = 0.56 + (1.0 - v * v).max(0.0) * 0.16 - vein_core * 0.16 + velvet_n * 0.06;
                    let r = (0.68 + (1.0 - vein_core) * 0.04 - vein_core * 0.18).clamp(0.46, 0.76);
                    c.blend_pixel(ix, iy, col, aa, h, r, 0.36 + vein_core * 0.18);
                }
            }
        }

        // -----------------------------------------------------------------
        // 10. pothos_variegated
        // -----------------------------------------------------------------
        "pothos_variegated" => {
            bleed = [0.24, 0.48, 0.20];
            norm_str = 2.0;
            stamp_curved_stem(
                &mut c,
                (0.48, 0.01),
                (0.50, 0.12),
                (0.50, 0.24),
                0.018,
                0.013,
                [0.24, 0.46, 0.16],
                [0.32, 0.54, 0.20],
                5,
            );
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.05 || py > 0.96 {
                        continue;
                    }
                    // Gentle organic asymmetric pothos heart curve
                    let t = ((py - 0.07) / 0.88).clamp(0.0, 1.0);
                    let spine_x = 0.50 + 0.025 * (t * PI).sin();
                    let dx = px - spine_x;
                    let adx = dx.abs();
                    let dy = py - 0.24;
                    let below = smooth((0.02 - dy) / 0.065);
                    let basal = (1.0 - below * (1.0 - smooth((adx - 0.015) / 0.048))) * smooth((py - 0.055) / 0.065);
                    let half_w = 0.41 * (t * PI).sin().max(0.0).powf(0.46) * (1.24 - 0.56 * t);
                    let v = adx / half_w.max(0.004);
                    let aa = smooth((1.02 - v) / 0.045) * smooth((0.96 - py) / 0.035) * basal;
                    if aa <= 0.01 {
                        continue;
                    }
                    let midrib = (1.0 - (adx / 0.016).min(1.0)).max(0.0).powf(2.0) * smooth((py - 0.20) / 0.06);
                    let lat_p = (t * 6.5 - adx * 3.0).fract();
                    let lat_v = (1.0 - smooth(((lat_p - 0.5).abs() * 2.0) / 0.15)) * (1.0 - v * 0.5) * 0.34;
                    let tot_v = (midrib + lat_v).min(1.0);

                    // Organic marbled creamy-yellow sectoral variegation flowing along lateral veins
                    let flow_u = (px + (py - 0.5) * if dx >= 0.0 { -0.45 } else { 0.45 }).rem_euclid(1.0);
                    let marble_big = tile_fbm(flow_u, py, 5, 9, 4, 2311);
                    let marble_fine = tile_fbm(flow_u, py, 14, 22, 3, 2347);
                    // Sectoral asymmetry (right half slightly more heavily marbled, authentic Epipremnum!)
                    let bias = if dx >= 0.0 { 0.09 } else { -0.05 };
                    let var_raw = marble_big * 0.68 + marble_fine * 0.32 + bias;
                    let gold_splash = smooth((var_raw - 0.52) / 0.11);
                    let cream_splash = smooth((var_raw - 0.64) / 0.09);

                    let emerald = lerp3([0.09, 0.34, 0.12], [0.22, 0.52, 0.17], t * 0.5 + (1.0 - v) * 0.5);
                    let with_gold = lerp3(emerald, [0.76, 0.82, 0.30], gold_splash * 0.84);
                    let with_cream = lerp3(with_gold, [0.94, 0.92, 0.66], cream_splash * 0.92);
                    let col = lerp3(with_cream, [0.64, 0.78, 0.38], tot_v * 0.38);

                    let h = 0.52 + (1.0 - v * v).max(0.0) * 0.18 + tot_v * 0.14;
                    let r = (0.22 + v * 0.06).clamp(0.18, 0.34);
                    let tr = (0.54 + cream_splash * 0.18 - midrib * 0.22).clamp(0.28, 0.82);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 11. boston_fern_frond
        // -----------------------------------------------------------------
        "boston_fern_frond" => {
            bleed = [0.24, 0.50, 0.17];
            norm_str = 2.4;
            stamp_curved_stem(
                &mut c,
                (0.50, 0.02),
                (0.49, 0.48),
                (0.51, 0.95),
                0.013,
                0.003,
                [0.24, 0.44, 0.14],
                [0.36, 0.58, 0.20],
                10,
            );
            // 26 graceful alternating pinnae (13 left + 13 right) tapering cleanly to tip
            for i in 0..26u32 {
                let t = 0.08 + (i as f32 / 25.0) * 0.85;
                let side = if i % 2 == 0 { 1.0f32 } else { -1.0f32 };
                let mt = 1.0 - t;
                let sx = mt * mt * 0.50 + 2.0 * mt * t * 0.49 + t * t * 0.51;
                let env = (t * PI).sin().max(0.0).powf(0.58) * (1.16 - 0.42 * t);
                let plen = (0.39 * env).max(0.055);
                let pwid = (0.068 * env.max(0.32)).max(0.022);
                let ang = PI * 0.5 - side * (1.28 - t * 0.46);
                let d = 0.88 + hash1(i * 23 + 7) * 0.20;
                // Tiny upward-pointing auricle lobe at pinna base (signature Nephrolepis sword fern!)
                if plen > 0.11 {
                    c.stamp_leaf(
                        sx + ang.cos() * 0.028,
                        t + ang.sin() * 0.028,
                        PI * 0.5 - side * 0.42,
                        pwid * 0.72,
                        pwid * 0.46,
                        0.0,
                        0.0,
                        0.55,
                        scale3([0.18, 0.46, 0.15], d),
                        scale3([0.32, 0.60, 0.20], d),
                        0.40,
                        0.7,
                    );
                }
                stamp_curved_leaf(
                    &mut c,
                    sx,
                    t,
                    ang,
                    side * 0.06,
                    plen,
                    pwid,
                    7.0,
                    0.52,
                    scale3([0.16, 0.44, 0.14], d),
                    scale3([0.38, 0.64, 0.22], d),
                    [0.48, 0.68, 0.26],
                    0.40,
                    0.74,
                );
            }
            // Delicate tapered apical pinna
            c.stamp_leaf(0.51, 0.91, PI * 0.5, 0.075, 0.026, 0.0, 4.0, 0.55, [0.24, 0.52, 0.17], [0.40, 0.66, 0.24], 0.40, 0.8);
        }

        // -----------------------------------------------------------------
        // 12. maidenhair_pinnae
        // -----------------------------------------------------------------
        "maidenhair_pinnae" => {
            bleed = [0.24, 0.56, 0.21];
            norm_str = 2.0;
            let ebony = [0.06, 0.05, 0.05];
            // Hair-thin glossy jet-black central zig-zag rachis
            let spine = [
                (0.50f32, 0.02f32),
                (0.49, 0.24),
                (0.51, 0.44),
                (0.49, 0.64),
                (0.51, 0.80),
                (0.50, 0.91),
            ];
            for w in spine.windows(2) {
                c.stamp_twig(w[0].0, w[0].1, w[1].0, w[1].1, 0.0055, 0.0040, ebony);
            }
            // 6 airy alternating lateral branches carrying delicate scalloped fan leaflets
            let branches: [(f32, f32, f32, f32, usize); 6] = [
                (0.49, 0.24, 0.16, 0.44, 5),
                (0.50, 0.30, 0.84, 0.48, 5),
                (0.51, 0.46, 0.18, 0.68, 5),
                (0.50, 0.52, 0.82, 0.72, 5),
                (0.49, 0.66, 0.28, 0.86, 4),
                (0.50, 0.70, 0.72, 0.88, 4),
            ];
            for (bi, &(ax, ay, bx, by, count)) in branches.iter().enumerate() {
                c.stamp_twig(ax, ay, bx, by, 0.0038, 0.0024, ebony);
                let b_ang = (by - ay).atan2(bx - ax);
                for k in 0..count {
                    let t = (k as f32 + 0.38) / count as f32;
                    let sx = ax + (bx - ax) * t;
                    let sy = ay + (by - ay) * t;
                    for side in [-1.0f32, 1.0] {
                        let seed = (bi * 31 + k * 7 + if side > 0.0 { 1 } else { 2 }) as u32;
                        let p_ang = b_ang - side * (0.72 + (hash1(seed) - 0.5) * 0.28);
                        let px = sx + p_ang.cos() * 0.022;
                        let py = sy + p_ang.sin() * 0.022;
                        c.stamp_twig(sx, sy, px, py, 0.0022, 0.0018, ebony);
                        let rad = (0.068 + hash1(seed + 5) * 0.022) * (1.0 - t * 0.22);
                        let sh = 0.86 + hash1(seed + 11) * 0.24;
                        stamp_maidenhair_pinna(
                            &mut c,
                            px,
                            py,
                            p_ang,
                            rad,
                            [0.16, 0.48, 0.18],
                            [0.38, 0.70, 0.28],
                            sh,
                        );
                    }
                }
                stamp_maidenhair_pinna(&mut c, bx, by, b_ang, 0.064, [0.18, 0.50, 0.19], [0.40, 0.72, 0.30], 1.02);
            }
            stamp_maidenhair_pinna(&mut c, 0.50, 0.90, PI * 0.5, 0.068, [0.18, 0.50, 0.19], [0.42, 0.74, 0.30], 1.05);
        }

        // -----------------------------------------------------------------
        // 13. holly_spiny
        // -----------------------------------------------------------------
        "holly_spiny" => {
            bleed = [0.10, 0.28, 0.15];
            norm_str = 2.8;
            c.stamp_twig(0.50, 0.02, 0.50, 0.80, 0.015, 0.006, [0.24, 0.28, 0.16]);
            c.stamp_twig(0.50, 0.26, 0.28, 0.56, 0.010, 0.004, [0.24, 0.28, 0.16]);
            c.stamp_twig(0.50, 0.30, 0.72, 0.58, 0.010, 0.004, [0.24, 0.28, 0.16]);

            let hleaves: [(f32, f32, f32, f32, f32, f32); 7] = [
                (0.49, 0.18, PI * 0.5 - 1.12, 0.36, 0.22, 0.82),
                (0.51, 0.20, PI * 0.5 + 1.12, 0.36, 0.22, 0.84),
                (0.48, 0.42, PI * 0.5 + 0.74, 0.38, 0.23, 0.92),
                (0.52, 0.44, PI * 0.5 - 0.74, 0.38, 0.23, 0.94),
                (0.49, 0.62, PI * 0.5 + 0.48, 0.34, 0.21, 0.98),
                (0.51, 0.64, PI * 0.5 - 0.48, 0.34, 0.21, 1.00),
                (0.50, 0.62, PI * 0.5, 0.35, 0.21, 1.04),
            ];
            for &(cx, cy, ang, l, w, sh) in &hleaves {
                stamp_holly_leaf(&mut c, cx, cy, ang, l, w, [0.04, 0.20, 0.13], [0.12, 0.34, 0.20], sh);
            }
            // Bright glossy scarlet holly berry clusters nestled at the central twig axils!
            let berries: [(f32, f32, f32); 7] = [
                (0.46, 0.36, 0.042),
                (0.55, 0.38, 0.043),
                (0.42, 0.44, 0.041),
                (0.58, 0.46, 0.041),
                (0.50, 0.43, 0.046),
                (0.47, 0.51, 0.040),
                (0.54, 0.52, 0.042),
            ];
            for &(bx, by, br) in &berries {
                stamp_berry(&mut c, bx, by, br, [0.58, 0.03, 0.04], [0.96, 0.14, 0.10]);
            }
        }

        // -----------------------------------------------------------------
        // 14. camellia_glossy
        // -----------------------------------------------------------------
        "camellia_glossy" => {
            bleed = [0.09, 0.28, 0.12];
            norm_str = 2.4;
            c.stamp_twig(0.50, 0.02, 0.50, 0.84, 0.015, 0.006, [0.30, 0.24, 0.17]);
            c.stamp_twig(0.50, 0.24, 0.26, 0.60, 0.010, 0.004, [0.30, 0.24, 0.17]);
            c.stamp_twig(0.50, 0.28, 0.74, 0.62, 0.010, 0.004, [0.30, 0.24, 0.17]);

            let leaves: [(f32, f32, f32, f32, f32, f32); 11] = [
                (0.49, 0.15, PI * 0.5 - 1.05, 0.30, 0.17, 0.80),
                (0.51, 0.18, PI * 0.5 + 1.05, 0.30, 0.17, 0.82),
                (0.32, 0.46, PI * 0.5 + 0.82, 0.28, 0.16, 0.86),
                (0.68, 0.48, PI * 0.5 - 0.82, 0.28, 0.16, 0.88),
                (0.28, 0.58, PI * 0.5 + 0.42, 0.27, 0.15, 0.90),
                (0.72, 0.60, PI * 0.5 - 0.42, 0.27, 0.15, 0.92),
                (0.49, 0.42, PI * 0.5 - 0.62, 0.32, 0.18, 0.96),
                (0.51, 0.45, PI * 0.5 + 0.62, 0.32, 0.18, 0.98),
                (0.49, 0.64, PI * 0.5 - 0.44, 0.29, 0.16, 1.00),
                (0.51, 0.66, PI * 0.5 + 0.44, 0.29, 0.16, 1.02),
                (0.50, 0.68, PI * 0.5, 0.29, 0.16, 1.06),
            ];
            for &(cx, cy, ang, l, w, sh) in &leaves {
                stamp_curved_leaf(
                    &mut c,
                    cx,
                    cy,
                    ang,
                    0.03,
                    l,
                    w,
                    18.0,
                    0.56,
                    scale3([0.05, 0.22, 0.10], sh),
                    scale3([0.14, 0.36, 0.15], sh),
                    [0.36, 0.52, 0.24],
                    0.18,
                    0.30,
                );
            }
        }

        // -----------------------------------------------------------------
        // 15. grape_palmate
        // -----------------------------------------------------------------
        "grape_palmate" => {
            bleed = [0.22, 0.44, 0.15];
            norm_str = 2.8;
            stamp_curved_stem(
                &mut c,
                (0.45, 0.02),
                (0.52, 0.14),
                (0.50, 0.29),
                0.020,
                0.014,
                [0.42, 0.30, 0.18],
                [0.34, 0.44, 0.18],
                6,
            );
            let hub_x = 0.50f32;
            let hub_y = 0.29f32;
            let lobes: [(f32, f32, f32); 5] = [
                (0.00, 0.64, 0.22),
                (-0.86, 0.52, 0.19),
                (0.86, 0.52, 0.19),
                (-1.78, 0.36, 0.16),
                (1.78, 0.36, 0.16),
            ];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - hub_x;
                    let dy = py - hub_y;
                    let r_hub = (dx * dx + dy * dy).max(0.0).sqrt();
                    if r_hub > 0.70 {
                        continue;
                    }
                    let theta = dx.atan2(dy);
                    let mut field = 0.22 - r_hub;
                    let mut best_vein = 0.0f32;
                    let mut best_lat = 0.0f32;
                    for &(ang, len, lw) in &lobes {
                        let ax = ang.sin();
                        let ay = ang.cos();
                        let along = dx * ax + dy * ay;
                        let across = (dx * ay - dy * ax).abs();
                        let t = (along / len.max(1e-5)).clamp(0.0, 1.0);
                        // Coarsely jagged grape leaf teeth along lobe sides
                        let teeth = 0.90 + 0.11 * ((t * 9.0 + theta * 2.5).sin().abs()).max(0.0).powf(0.65);
                        let half_w = lw * (t * PI).sin().max(0.0).powf(0.48) * (1.14 - 0.36 * t) * teeth;
                        let ex_end = (along - len).max(0.0);
                        let ex_start = (-along).max(0.0);
                        let lobe_sd = half_w - (across * across + ex_end * ex_end + ex_start * ex_start).max(0.0).sqrt();
                        field = smax(field, lobe_sd, 0.024);
                        if along > 0.0 && along < len * 0.94 {
                            let pv = (1.0 - (across / (0.015 * (1.0 - t * 0.55)).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
                            if pv > best_vein {
                                best_vein = pv;
                            }
                            let lp = (t * 6.0 - across / lw.max(1e-5) * 2.0).fract();
                            let lv = (1.0 - smooth(((lp - 0.5).abs() * 2.0) / 0.16)) * (1.0 - (across / lw.max(1e-5)).min(1.0) * 0.55);
                            if lv > best_lat {
                                best_lat = lv;
                            }
                        }
                    }
                    // Classic grape leaf smooth basal U-cleft sinus around petiole
                    let below = smooth((-dy - 0.01) / 0.06);
                    let basal_cut = 1.0 - below * (1.0 - smooth((dx.abs() - 0.032) / 0.044));
                    let aa = smooth((field + 0.007) / 0.014) * basal_cut;
                    if aa <= 0.01 {
                        continue;
                    }
                    let crinkle = tile_fbm(px, py, 16, 16, 3, 2377);
                    let tot_v = (best_vein * 0.88 + best_lat * 0.44).min(1.0);
                    let rn = (r_hub / 0.64).clamp(0.0, 1.0);
                    let mut col = lerp3([0.16, 0.38, 0.12], [0.32, 0.54, 0.18], rn * 0.62 + crinkle * 0.38);
                    col = lerp3(col, [0.54, 0.68, 0.28], tot_v * 0.60);
                    let h = 0.48 + tot_v * 0.24 + crinkle * 0.16;
                    c.blend_pixel(ix, iy, col, aa, h, 0.50 + crinkle * 0.08, 0.62 - tot_v * 0.18);
                }
            }
        }

        // -----------------------------------------------------------------
        // 16. mint_crinkled
        // -----------------------------------------------------------------
        "mint_crinkled" => {
            bleed = [0.22, 0.48, 0.18];
            norm_str = 3.4;
            c.stamp_twig(0.50, 0.02, 0.50, 0.78, 0.018, 0.009, [0.26, 0.36, 0.18]);
            let pairs: [(f32, f32, f32, f32, f32, f32); 7] = [
                (0.49, 0.18, PI * 0.5 - 1.05, 0.36, 0.23, 0.86),
                (0.51, 0.20, PI * 0.5 + 1.05, 0.36, 0.23, 0.88),
                (0.49, 0.44, PI * 0.5 - 0.76, 0.38, 0.24, 0.94),
                (0.51, 0.46, PI * 0.5 + 0.76, 0.38, 0.24, 0.96),
                (0.49, 0.64, PI * 0.5 - 0.44, 0.31, 0.20, 1.00),
                (0.51, 0.65, PI * 0.5 + 0.44, 0.31, 0.20, 1.02),
                (0.50, 0.68, PI * 0.5, 0.28, 0.18, 1.06),
            ];
            for &(cx, cy, ang, l, w, sh) in &pairs {
                stamp_textured_herb_leaf(
                    &mut c,
                    cx,
                    cy,
                    ang,
                    l,
                    w,
                    14.0,
                    0.52,
                    [0.14, 0.42, 0.16],
                    [0.32, 0.60, 0.24],
                    [0.24, 0.46, 0.18],
                    0.50,
                    6.0,
                    1.25,
                    0.0,
                    sh,
                );
            }
        }

        // -----------------------------------------------------------------
        // 17. sage_velvet
        // -----------------------------------------------------------------
        "sage_velvet" => {
            bleed = [0.44, 0.53, 0.45];
            norm_str = 2.6;
            c.stamp_twig(0.50, 0.02, 0.50, 0.76, 0.017, 0.008, [0.42, 0.46, 0.38]);
            let leaves: [(f32, f32, f32, f32, f32, f32); 7] = [
                (0.49, 0.16, PI * 0.5 - 0.94, 0.38, 0.14, 0.86),
                (0.51, 0.18, PI * 0.5 + 0.94, 0.38, 0.14, 0.88),
                (0.49, 0.38, PI * 0.5 - 0.62, 0.42, 0.15, 0.94),
                (0.51, 0.40, PI * 0.5 + 0.62, 0.42, 0.15, 0.96),
                (0.49, 0.58, PI * 0.5 - 0.34, 0.36, 0.13, 1.00),
                (0.51, 0.60, PI * 0.5 + 0.34, 0.36, 0.13, 1.02),
                (0.50, 0.60, PI * 0.5, 0.36, 0.13, 1.05),
            ];
            for &(cx, cy, ang, l, w, sh) in &leaves {
                stamp_textured_herb_leaf(
                    &mut c,
                    cx,
                    cy,
                    ang,
                    l,
                    w,
                    0.0,
                    0.46,
                    [0.34, 0.44, 0.36],
                    [0.54, 0.62, 0.54],
                    [0.64, 0.70, 0.62],
                    0.78,
                    12.0,
                    0.85,
                    1.0,
                    sh,
                );
            }
        }

        // -----------------------------------------------------------------
        // 18. parsley_curly
        // -----------------------------------------------------------------
        "parsley_curly" => {
            bleed = [0.18, 0.48, 0.15];
            norm_str = 2.8;
            // Triple-pinnate bright emerald ruffled parsley/cilantro spray
            c.stamp_twig(0.50, 0.02, 0.50, 0.34, 0.015, 0.009, [0.22, 0.48, 0.16]);
            let primary = [
                (0.50f32, 0.32f32, 0.50f32, 0.72f32),
                (0.50, 0.30, 0.24, 0.56),
                (0.50, 0.30, 0.76, 0.56),
            ];
            for (pi, &(ax, ay, bx, by)) in primary.iter().enumerate() {
                c.stamp_twig(ax, ay, bx, by, 0.009, 0.005, [0.22, 0.48, 0.16]);
                let p_ang = (by - ay).atan2(bx - ax);
                let subs: [(f32, f32, f32); 5] = [
                    (0.42, -0.82, 0.14),
                    (0.46, 0.82, 0.14),
                    (0.76, -0.58, 0.13),
                    (0.78, 0.58, 0.13),
                    (1.00, 0.00, 0.14),
                ];
                for (si, &(t, da, sl)) in subs.iter().enumerate() {
                    let sx = ax + (bx - ax) * t;
                    let sy = ay + (by - ay) * t;
                    let sa = p_ang + da;
                    let ex = sx + sa.cos() * sl * 0.55;
                    let ey = sy + sa.sin() * sl * 0.55;
                    c.stamp_twig(sx, sy, ex, ey, 0.005, 0.003, [0.20, 0.46, 0.15]);
                    // Ruffled curly 3-lobe rosette at each tertiary tip
                    for (li, &lda) in [-0.72f32, 0.0, 0.72].iter().enumerate() {
                        let seed = (pi * 53 + si * 13 + li * 3) as u32;
                        let sh = 0.82 + hash1(seed) * 0.32;
                        let rad = sl * (0.95 + hash1(seed + 7) * 0.25);
                        c.stamp_leaf(
                            ex,
                            ey,
                            sa + lda + (hash1(seed + 11) - 0.5) * 0.22,
                            rad,
                            rad * 0.88,
                            3.0,
                            8.0,
                            0.46,
                            scale3([0.11, 0.40, 0.12], sh),
                            scale3([0.28, 0.60, 0.18], sh),
                            0.36,
                            0.8,
                        );
                    }
                }
            }
        }

        // -----------------------------------------------------------------
        // 19. dill_feathery
        // -----------------------------------------------------------------
        "dill_feathery" => {
            bleed = [0.24, 0.50, 0.34];
            norm_str = 1.8;
            stamp_curved_stem(
                &mut c,
                (0.50, 0.02),
                (0.49, 0.46),
                (0.50, 0.86),
                0.011,
                0.004,
                [0.18, 0.42, 0.28],
                [0.28, 0.54, 0.38],
                8,
            );
            // Airy umbellifer branches splitting into ultra-fine filiform blue-green thread sprays
            for b in 0..8u32 {
                let t = 0.16 + (b as f32 / 7.0) * 0.68;
                let side = if b % 2 == 0 { 1.0f32 } else { -1.0f32 };
                let env = (1.12 - t * 0.62).max(0.36);
                let b_ang = PI * 0.5 - side * (0.86 - t * 0.30);
                let blen = 0.26 * env;
                let bx = 0.50 + b_ang.cos() * blen;
                let by = t + b_ang.sin() * blen;
                c.stamp_twig(0.50, t, bx, by, 0.0055, 0.0028, [0.20, 0.46, 0.31]);

                for sub in 1..=4u32 {
                    let st = sub as f32 / 4.0;
                    let sx = 0.50 + (bx - 0.50) * st;
                    let sy = t + (by - t) * st;
                    for s2 in [-1.0f32, 0.0, 1.0] {
                        let seed = b * 47 + sub * 11 + (s2 as i32 + 2) as u32;
                        let fang = b_ang + s2 * (0.64 + (hash1(seed) - 0.5) * 0.22);
                        let flen = (0.12 + hash1(seed + 3) * 0.07) * env;
                        let mx = sx + fang.cos() * flen * 0.55;
                        let my = sy + fang.sin() * flen * 0.55 + 0.015;
                        let ex = sx + fang.cos() * flen;
                        let ey = sy + fang.sin() * flen;
                        let sh = 0.86 + hash1(seed + 9) * 0.24;
                        stamp_curved_stem(
                            &mut c,
                            (sx, sy),
                            (mx, my),
                            (ex, ey),
                            0.0046,
                            0.0028,
                            scale3([0.18, 0.44, 0.30], sh),
                            scale3([0.36, 0.62, 0.44], sh),
                            3,
                        );
                        // Forked terminal filiform hairlets
                        for &fork in &[-0.38f32, 0.38] {
                            let fa2 = fang + fork;
                            let fl2 = flen * 0.55;
                            c.stamp_twig(
                                mx,
                                my,
                                mx + fa2.cos() * fl2,
                                my + fa2.sin() * fl2,
                                0.0034,
                                0.0024,
                                scale3([0.30, 0.58, 0.40], sh),
                            );
                        }
                    }
                }
            }
            // Delicate apical radiating tuft
            for k in 0..7u32 {
                let fa = PI * 0.5 + (k as f32 / 6.0 - 0.5) * 1.3;
                c.stamp_twig(0.50, 0.84, 0.50 + fa.cos() * 0.12, 0.84 + fa.sin() * 0.12, 0.0038, 0.0024, [0.34, 0.60, 0.42]);
            }
        }

        // -----------------------------------------------------------------
        // 20. zucchini_marbled
        // -----------------------------------------------------------------
        "zucchini_marbled" => {
            bleed = [0.18, 0.38, 0.16];
            norm_str = 3.2;
            c.stamp_twig(0.50, 0.01, 0.50, 0.26, 0.026, 0.018, [0.24, 0.44, 0.16]);
            let hub_x = 0.50f32;
            let hub_y = 0.28f32;
            let lobes: [(f32, f32, f32); 5] = [
                (0.00, 0.67, 0.21),
                (-0.84, 0.56, 0.185),
                (0.84, 0.56, 0.185),
                (-1.74, 0.40, 0.16),
                (1.74, 0.40, 0.16),
            ];
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    let dx = px - hub_x;
                    let dy = py - hub_y;
                    let r_hub = (dx * dx + dy * dy).max(0.0).sqrt();
                    if r_hub > 0.72 {
                        continue;
                    }
                    let mut field = 0.22 - r_hub;
                    let mut best_vein = 0.0f32;
                    let mut best_lat = 0.0f32;
                    let mut fork_marble = 0.0f32;
                    for &(ang, len, lw) in &lobes {
                        let ax = ang.sin();
                        let ay = ang.cos();
                        let along = dx * ax + dy * ay;
                        let across = (dx * ay - dy * ax).abs();
                        let t = (along / len.max(1e-5)).clamp(0.0, 1.0);
                        let teeth = 0.89 + 0.12 * ((t * 11.0).sin().abs()).max(0.0).powf(0.65);
                        let half_w = lw * (t * PI).sin().max(0.0).powf(0.46) * (1.16 - 0.38 * t) * teeth;
                        let ex_end = (along - len).max(0.0);
                        let ex_start = (-along).max(0.0);
                        let lobe_sd = half_w - (across * across + ex_end * ex_end + ex_start * ex_start).max(0.0).sqrt();
                        field = smax(field, lobe_sd, 0.030);
                        if along > 0.0 && along < len * 0.94 {
                            let pv = (1.0 - (across / (0.016 * (1.0 - t * 0.50)).max(1e-5)).min(1.0)).max(0.0).powf(2.0);
                            if pv > best_vein {
                                best_vein = pv;
                            }
                            let lp = (t * 5.5 - across / lw.max(1e-5) * 1.8).fract();
                            let lv = (1.0 - smooth(((lp - 0.5).abs() * 2.0) / 0.16)) * (1.0 - (across / lw.max(1e-5)).min(1.0) * 0.55);
                            if lv > best_lat {
                                best_lat = lv;
                            }
                            // Distinctive Cucurbita pepo silvery-white marbling concentrated along primary/secondary vein forks!
                            let fork_band = smooth((0.065 - across) / 0.045)
                                * smooth((0.36 - (lp - 0.5).abs()) / 0.22)
                                * smooth((t - 0.12) / 0.10)
                                * smooth((0.84 - t) / 0.14);
                            if fork_band > fork_marble {
                                fork_marble = fork_band;
                            }
                        }
                    }
                    let below = smooth((-dy - 0.01) / 0.06);
                    let basal_cut = 1.0 - below * (1.0 - smooth((dx.abs() - 0.036) / 0.046));
                    let aa = smooth((field + 0.007) / 0.014) * basal_cut;
                    if aa <= 0.01 {
                        continue;
                    }
                    let m_noise = tile_fbm(px, py, 14, 14, 3, 2411);
                    let camo = smooth((fork_marble * 0.72 + m_noise * 0.45 - 0.46) / 0.14);
                    let tot_v = (best_vein * 0.88 + best_lat * 0.48).min(1.0);
                    let rough_n = tile_fbm(px, py, 24, 24, 3, 2437);

                    let base = lerp3([0.10, 0.31, 0.11], [0.22, 0.45, 0.16], (r_hub / 0.68).clamp(0.0, 1.0) * 0.55 + rough_n * 0.45);
                    let marbled = lerp3(base, [0.74, 0.82, 0.76], camo * 0.78);
                    let col = lerp3(marbled, [0.46, 0.60, 0.28], tot_v * 0.54);
                    let h = 0.48 + tot_v * 0.26 + rough_n * 0.14;
                    c.blend_pixel(ix, iy, col, aa, h, 0.66 + rough_n * 0.08, 0.46 - tot_v * 0.14);
                }
            }
        }

        // -----------------------------------------------------------------
        // 21. artichoke_thistle
        // -----------------------------------------------------------------
        "artichoke_thistle" => {
            bleed = [0.38, 0.52, 0.47];
            norm_str = 2.8;
            // Thick pale silvery-sage central rachis
            c.stamp_twig(0.50, 0.02, 0.50, 0.92, 0.026, 0.008, [0.62, 0.69, 0.63]);
            // Deeply pinnatifid serrated artichoke frond: 7 bold pairs of jagged thistle-toothed lobes + apical tip
            for i in 0..7u32 {
                let t = 0.12 + (i as f32 / 6.0) * 0.70;
                let env = (t * PI).sin().max(0.0).powf(0.52) * (1.15 - 0.35 * t);
                let l_len = (0.40 * env).max(0.14);
                let l_wid = (0.14 * env).max(0.065);
                for side in [-1.0f32, 1.0] {
                    let seed = i * 19 + if side > 0.0 { 1 } else { 2 };
                    let ang = PI * 0.5 - side * (1.02 - t * 0.38);
                    let d = 0.88 + hash1(seed) * 0.20;
                    // Primary serrated lobe
                    c.stamp_leaf(
                        0.50,
                        t,
                        ang,
                        l_len,
                        l_wid,
                        3.0,
                        10.0,
                        0.58,
                        scale3([0.26, 0.41, 0.37], d),
                        scale3([0.48, 0.62, 0.56], d),
                        0.66,
                        1.4,
                    );
                    // Secondary pinnatifid lateral tooth-lobules sprouting off each major lobe
                    for &sub_t in &[0.38f32, 0.68] {
                        let sx = 0.50 + ang.cos() * l_len * sub_t;
                        let sy = t + ang.sin() * l_len * sub_t;
                        c.stamp_leaf(
                            sx,
                            sy,
                            ang + side * 0.55,
                            l_len * 0.36,
                            l_wid * 0.44,
                            0.0,
                            5.0,
                            0.60,
                            scale3([0.30, 0.46, 0.42], d),
                            scale3([0.56, 0.68, 0.62], d),
                            0.68,
                            1.2,
                        );
                    }
                }
            }
            c.stamp_leaf(0.50, 0.78, PI * 0.5, 0.20, 0.11, 3.0, 8.0, 0.56, [0.32, 0.48, 0.43], [0.58, 0.70, 0.64], 0.66, 1.4);
        }

        // -----------------------------------------------------------------
        // 22. blood_grass
        // -----------------------------------------------------------------
        "blood_grass" => {
            bleed = [0.56, 0.22, 0.16];
            norm_str = 2.0;
            // 15 slender upright arching Imperata cylindrica 'Rubra' blades transitioning green base -> ruby-crimson tips!
            for i in 0..15u32 {
                let f = i as f32 / 14.0;
                let bx = 0.20 + f * 0.60 + (hash1(i * 17 + 3) - 0.5) * 0.03;
                let lean = (f - 0.5) * 0.72 + (hash1(i * 31 + 7) - 0.5) * 0.18;
                let blen = 0.66 + hash1(i * 13 + 5) * 0.30;
                let bwid = 0.028 + hash1(i * 23 + 11) * 0.014;
                let shade = 0.84 + hash1(i * 41 + 2) * 0.26;
                let flame_start = 0.30 + hash1(i * 59 + 9) * 0.20;

                let mut px0 = bx;
                let mut py0: f32 = 0.01;
                for s in 1..=9 {
                    let t0 = (s - 1) as f32 / 9.0;
                    let t1 = s as f32 / 9.0;
                    let tm = (t0 + t1) * 0.5;
                    let px1 = bx + lean * t1 * t1 * 0.44;
                    let py1 = 0.01 + blen * t1 * (1.0 - 0.12 * lean.abs() * t1);
                    let w0 = bwid * (1.0 - (t0 - 0.10).max(0.0) * 0.74);
                    let w1 = (bwid * (1.0 - t1 * 0.80)).max(0.007);

                    // Botanical pigment transition: fresh emerald base -> claret-bronze -> glowing ruby-crimson flame tip
                    let col = if tm < flame_start {
                        let g = tm / flame_start.max(1e-5);
                        lerp3([0.16, 0.42, 0.13], [0.34, 0.56, 0.18], g)
                    } else if tm < flame_start + 0.22 {
                        let g = (tm - flame_start) / 0.22;
                        lerp3([0.34, 0.56, 0.18], [0.64, 0.14, 0.14], g)
                    } else {
                        let g = ((tm - flame_start - 0.22) / (1.0 - flame_start - 0.22).max(1e-5)).clamp(0.0, 1.0);
                        lerp3([0.64, 0.14, 0.14], [0.90, 0.15, 0.15], g)
                    };
                    let col_s = scale3(col, shade);
                    // Stamp tapered grass ribbon segment with luminous ruby translucency toward tip
                    let pad = w0.max(w1) * 1.6 + 0.008;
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
                            let h_seg = (((px - px0) * bax + (py - py0) * bay) / denom).clamp(0.0, 1.0);
                            let ddx = px - (px0 + bax * h_seg);
                            let ddy = py - (py0 + bay * h_seg);
                            let d = (ddx * ddx + ddy * ddy).max(0.0).sqrt();
                            let w = w0 + (w1 - w0) * h_seg;
                            if d < w * 1.32 {
                                let aa = smooth((w * 1.28 - d) / (w * 0.48).max(0.002));
                                let v_rib = (1.0 - (d / w.max(1e-5)).min(1.0)).max(0.0);
                                let c_px = scale3(col_s, 0.88 + 0.22 * v_rib);
                                let tr = (0.70 + tm * 0.18).clamp(0.60, 0.90);
                                c.blend_pixel(ix, iy, c_px, aa, 0.54 + v_rib * 0.20, 0.36, tr);
                            }
                        }
                    }
                    px0 = px1;
                    py0 = py1;
                }
            }
        }

        // -----------------------------------------------------------------
        // 23. papyrus_umbel
        // -----------------------------------------------------------------
        "papyrus_umbel" => {
            bleed = [0.28, 0.54, 0.18];
            norm_str = 1.8;
            let hub = (0.50f32, 0.46f32);
            // Slender triangular green culm supporting the umbel hub
            c.stamp_twig(0.50, 0.02, hub.0, hub.1, 0.017, 0.013, [0.22, 0.46, 0.15]);
            // 40 hair-thin radiating bright-green filament bracts bursting like a fountain firework!
            for i in 0..40u32 {
                let f = i as f32 / 40.0;
                let ang = f * TAU + (hash1(i * 19 + 5) - 0.5) * 0.11;
                let rlen = 0.30 + hash1(i * 37 + 3) * 0.18;
                let droop = 0.06 + hash1(i * 23 + 11) * 0.06;
                let mx = hub.0 + ang.cos() * rlen * 0.55;
                let my = hub.1 + ang.sin() * rlen * 0.55 + 0.03;
                let ex = (hub.0 + ang.cos() * rlen).clamp(0.03, 0.97);
                let ey = (hub.1 + ang.sin() * rlen - droop * (0.3 + ang.cos().abs())).clamp(0.04, 0.97);
                let sh = 0.84 + hash1(i * 43 + 7) * 0.28;
                stamp_curved_stem(
                    &mut c,
                    hub,
                    (mx, my),
                    (ex, ey),
                    0.0052,
                    0.0026,
                    scale3([0.18, 0.46, 0.15], sh),
                    scale3([0.44, 0.70, 0.22], sh),
                    5,
                );
                // Delicate golden-olive papyrus spikelet wisps at alternating ray tips
                if i % 2 == 0 {
                    for &da in &[-0.36f32, 0.36] {
                        let ta = ang + da;
                        c.stamp_twig(
                            ex,
                            ey,
                            (ex + ta.cos() * 0.042).clamp(0.02, 0.98),
                            (ey + ta.sin() * 0.042).clamp(0.02, 0.98),
                            0.0032,
                            0.0018,
                            scale3([0.66, 0.64, 0.26], sh),
                        );
                    }
                }
            }
            // Compact golden-green basal involucre rosette hub
            c.stamp_floret(hub.0, hub.1, 0.058, 6.0, 0.3, [0.48, 0.44, 0.20], [0.24, 0.48, 0.16], 1.0);
        }

        // -----------------------------------------------------------------
        // 24. blue_spruce_needles
        // -----------------------------------------------------------------
        "blue_spruce_needles" => {
            bleed = [0.34, 0.54, 0.58];
            norm_str = 2.6;
            let shoots = [
                (0.50f32, 0.03f32, 0.50f32, 0.93f32, 24u32),
                (0.50, 0.22, 0.20, 0.62, 16),
                (0.50, 0.26, 0.80, 0.66, 16),
                (0.50, 0.50, 0.26, 0.84, 13),
                (0.50, 0.52, 0.74, 0.85, 13),
            ];
            for (si, &(ax, ay, bx, by, count)) in shoots.iter().enumerate() {
                c.stamp_twig(ax, ay, bx, by, 0.014, 0.005, [0.42, 0.30, 0.22]);
                let r_ang = (by - ay).atan2(bx - ax);
                for i in 0..count {
                    let t = 0.06 + (i as f32 / (count - 1).max(1) as f32) * 0.90;
                    let lx = ax + (bx - ax) * t;
                    let ly = ay + (by - ay) * t;
                    let taper = (1.0 - (t - 0.25).max(0.0) * 0.58).max(0.38);
                    // Lateral + central forward needles for authentic bottlebrush Colorado Blue Spruce density
                    for &(side, spread, len_m) in &[(-1.0f32, 0.76f32, 1.0f32), (1.0, 0.76, 1.0), (-0.42, 0.45, 0.76), (0.42, 0.45, 0.76)] {
                        let seed = (si as u32) * 97 + i * 13 + ((side * 10.0) as i32 + 20) as u32;
                        let nang = r_ang - side * (spread + (hash1(seed) - 0.5) * 0.16);
                        let nl = 0.165 * taper * len_m * (0.86 + hash1(seed + 5) * 0.24);
                        let frost = t * 0.45 + hash1(seed + 11) * 0.55;
                        let col = lerp3([0.19, 0.36, 0.40], [0.54, 0.74, 0.79], frost);
                        c.stamp_twig(lx, ly, lx + nang.cos() * nl, ly + nang.sin() * nl, 0.0085, 0.0028, col);
                    }
                }
            }
        }

        // -----------------------------------------------------------------
        // 25. petal_velvet_veined (HERO 3D PETAL TEXTURE — Round 5 PBR)
        // -----------------------------------------------------------------
        "petal_velvet_veined" => {
            bleed = [0.95, 0.94, 0.94];
            norm_str = 2.4;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.026 || py > 0.974 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let t = ((py - 0.030) / 0.938).clamp(0.0, 1.0);
                    // Lush smooth obovate petal silhouette: 100% solid opacity across u in 0.25..0.75, py in 0.22..0.85!
                    let base_w = 0.432 * (t * PI).sin().max(0.0).powf(0.38) * (0.82 + 0.26 * smooth(t / 0.56));
                    let margin_wave = (tile_fbm(px, py, 6, 6, 3, 2501) - 0.5) * 0.011
                        + smooth((t - 0.62) / 0.28) * 0.006 * (dx * 20.0 + t * 7.0).sin();
                    let half_w = (base_w + margin_wave).max(0.015);
                    let dist = dx.abs() / half_w;
                    // Smoothly arched wide obovate top crown (no flat clipped top bar!)
                    let top_arch =
                        0.966 - 0.044 * (dx / 0.45).powi(2) + (tile_fbm(px, py, 5, 5, 2, 2507) - 0.5) * 0.006;
                    let aa = smooth((1.006 - dist) / 0.046)
                        * smooth((py - 0.030) / 0.030)
                        * smooth((top_arch - py) / 0.024);
                    if aa <= 0.01 {
                        continue;
                    }

                    // Ultra-fine radiating cellular vascular veins + dense microscopic longitudinal striation relief
                    let wander = (tile_fbm(px, py, 5, 6, 3, 2519) - 0.5) * 0.078;
                    let stream = (dx / (half_w * 0.92).max(0.02)) * (0.50 + 0.50 * t.max(0.0).powf(0.65))
                        + dx.atan2(py + 0.22) * 0.42
                        + wander;
                    let p1 = ((stream * 6.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v_primary = (1.0 - smooth(p1 / (0.115 - t * 0.032).max(0.046))) * (1.0 - dist * 0.16);
                    // Bifurcating secondary vascular ribs emerging above lower quarter
                    let fork_shift = 0.26 * (t * 2.8).sin() * smooth((t - 0.20) / 0.22);
                    let p2 = ((stream * 12.0 + fork_shift).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v_secondary =
                        (1.0 - smooth(p2 / 0.095)) * smooth((t - 0.16) / 0.22) * (1.0 - dist * 0.16);
                    // Delicate tertiary capillaries + microscopic cellular longitudinal striations + fine cross-anastomoses
                    let p3 = ((stream * 24.0 - t * 0.45).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v_tertiary = (1.0 - smooth(p3 / 0.086)) * smooth((t - 0.28) / 0.26) * 0.62;
                    let p4 = ((stream * 48.0 + wander * 4.5).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v_micro = (1.0 - smooth(p4 / 0.115)) * smooth((t - 0.12) / 0.24) * 0.40;
                    let p5 = ((stream * 86.0 - wander * 6.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v_cell_rib = (1.0 - smooth(p5 / 0.16)) * 0.24;
                    let cross = ((t * 28.0 + stream * 5.8).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v_cross = (1.0 - smooth(cross / 0.082)) * 0.24 * smooth((t - 0.18) / 0.28);
                    let veins = (v_primary * 0.80 + v_secondary * 0.58 + v_tertiary + v_micro + v_cell_rib + v_cross)
                        .min(1.0);

                    // Enhanced microscopic velvety epidermal conical-cell grain (anisotropic silk + dense micro-papillae)
                    let silk_grain = tile_noise(px, py, 140, 256, 2531);
                    let cell_a = tile_noise(px, py, 180, 180, 2539);
                    let cell_b = tile_noise(px, py, 256, 256, 2557);
                    let cell_c = tile_noise(px + 0.17, py + 0.31, 360, 360, 2571);
                    let papillae = (silk_grain * 0.26 + cell_a * 0.28 + cell_b * 0.26 + cell_c * 0.20).clamp(0.0, 1.0);
                    let cone_peak = smooth((cell_b * 0.55 + cell_c * 0.45 - 0.52) / 0.24);
                    let edge_soft = smooth((dist - 0.72) / 0.28);

                    // Subtle natural organic mottle & velvety petal drapery
                    let mottle_macro = tile_fbm(px, py, 5, 5, 3, 2579) - 0.5;
                    let mottle_mid = tile_fbm(px + 0.37, py + 0.19, 14, 14, 3, 2587) - 0.5;
                    let body_mottle = (mottle_macro * 0.56 + mottle_mid * 0.44) * 0.056;
                    let radial_fold = (stream * 3.2 + wander * 1.8).sin() * 0.044 * smooth((t - 0.22) / 0.42);

                    let rim_zone = edge_soft.max(smooth((t - 0.80) / 0.20));
                    let edge_var_n = tile_fbm(px + 0.19, py + 0.31, 8, 8, 3, 2591);
                    let edge_tone = rim_zone * (0.35 + 0.65 * smooth((edge_var_n - 0.42) / 0.36));

                    // Subtle anthocyanin-friendly tonal variation strictly within 0.90..0.98 (vivid with any vertex tint!)
                    let base_l = (0.946
                        + 0.016 * t
                        + (papillae - 0.5) * 0.020
                        + body_mottle
                        - 0.046 * veins * (1.0 - t * 0.22)
                        + 0.008 * edge_soft
                        - 0.010 * edge_tone)
                        .clamp(0.905, 0.976);
                    let warm_claw = smooth((0.20 - t) / 0.18) * 0.014;
                    let col = [
                        (base_l + warm_claw + 0.003 * edge_tone).clamp(0.90, 0.98),
                        (base_l + warm_claw * 0.45 - 0.003 * edge_tone).clamp(0.90, 0.98),
                        (base_l - warm_claw * 0.65 - 0.006 * edge_tone).clamp(0.90, 0.98),
                    ];

                    // Enhanced microscopic velvety epidermal grain & ultra-fine cellular vein relief (norm_str = 2.4)
                    let h = (0.46
                        + (1.0 - dist * dist).max(0.0) * 0.14
                        + radial_fold
                        + veins * 0.24
                        + v_primary * 0.055
                        + (papillae - 0.5) * 0.175
                        + (cone_peak - 0.5) * 0.085
                        + body_mottle * 0.55)
                        .clamp(0.04, 0.97);

                    // Velvety conical-cell roughness (0.30..0.54) with crisp microscopic papillae & grazing crown sheen
                    let sheen_zone = (t * 0.55 + dist * 0.45).clamp(0.0, 1.0);
                    let r = (0.49
                        - sheen_zone * 0.10
                        - veins * 0.05
                        - (papillae - 0.5) * 0.15
                        - cone_peak * 0.06
                        + body_mottle * 0.40
                        + smooth((0.22 - t) / 0.20) * 0.03)
                        .clamp(0.30, 0.54);

                    // Silky thin-edge translucency (0.80..0.96)
                    let tr = (0.82 + t * 0.08 + dist * 0.08 - veins * 0.05).clamp(0.80, 0.96);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 26. petal_orchid_speckled (HERO PHALAENOPSIS PETAL — Round 5 PBR)
        // -----------------------------------------------------------------
        "petal_orchid_speckled" => {
            // Pure luminous sparkling snow-white Phalaenopsis blade ([0.97, 0.975, 0.985] -> [1.0, 0.995, 1.0])
            // with ZERO painted grey stripes, <= 2% translucent ivory vein luminance variation, delicate magenta-gold
            // freckling strictly confined to the narrow basal throat (py < 0.24), crisp radiating veins &
            // sparkling crystalline conical-cell micro-glints in Normal (norm_str = 2.0) + Roughness (0.10..0.34)!
            bleed = [0.985, 0.985, 0.992];
            norm_str = 2.0;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.030 || py > 0.970 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let t = ((py - 0.034) / 0.932).clamp(0.0, 1.0);
                    // Smoothly rounded broad ovate orchid petal (100% solid center opacity!)
                    let edge_wave = (tile_fbm(px, py, 5, 5, 3, 2609) - 0.5) * 0.012;
                    let half_w = (0.422
                        * (t * PI).sin().max(0.0).powf(0.42)
                        * (0.86 + 0.18 * (t * PI).sin().max(0.0))
                        + edge_wave)
                        .max(0.015);
                    let dist = dx.abs() / half_w;
                    let aa = smooth((1.008 - dist) / 0.058)
                        * smooth((py - 0.034) / 0.032)
                        * smooth((0.966 - py) / 0.036);
                    if aa <= 0.01 {
                        continue;
                    }

                    // Crisp radiating campylodromous orchid veins (expressed in Normal & Roughness, <= 2% albedo shift!)
                    let wander = (tile_fbm(px, py, 5, 5, 3, 2621) - 0.5) * 0.056;
                    let norm_x = dx / (half_w * 0.94).max(0.02);
                    let claw_ang = dx.atan2(py + 0.11);
                    let fan_coord = norm_x * (0.58 + 0.42 * t.max(0.0).powf(0.75))
                        + claw_ang * 0.36
                        + 0.055 * (norm_x * PI).sin()
                        + wander;
                    let vp1 = ((fan_coord * 6.5).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v1 = (1.0 - smooth(vp1 / 0.084)) * (1.0 - dist * 0.16);
                    let vp2 = ((fan_coord * 13.0 + 0.24 * (t * PI).sin()).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v2 = (1.0 - smooth(vp2 / 0.076)) * smooth((t - 0.16) / 0.22) * (1.0 - dist * 0.15);
                    let vp3 = ((fan_coord * 26.0 - 0.18 * t).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let v3 = (1.0 - smooth(vp3 / 0.080)) * smooth((t - 0.30) / 0.24) * 0.48;
                    let cross = ((t * 26.0 + fan_coord * 4.4).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let vc = (1.0 - smooth(cross / 0.070)) * 0.24 * (1.0 - dist * 0.28);
                    let veins = (v1 * 0.85 + v2 * 0.60 + v3 + vc).min(1.0);
                    let inter_vein_pillow = smooth(vp1 / 0.42) * (1.0 - dist * 0.35);

                    // High-frequency sparkling crystalline conical-cell micro-glints (Phalaenopsis diamond-dust shimmer!)
                    let c_cell = tile_noise(px, py, 168, 168, 2647);
                    let c_spark1 = tile_noise(px, py, 256, 256, 2663);
                    let c_spark2 = tile_noise(px + 0.13, py + 0.27, 352, 352, 2693);
                    let c_spark3 = tile_noise(px + 0.37, py + 0.19, 448, 448, 2707);
                    let glint_b = smooth((c_cell * 0.46 + c_spark1 * 0.54 - 0.53) / 0.15);
                    let glint_a = smooth((c_spark1 * 0.42 + c_spark2 * 0.34 + c_spark3 * 0.24 - 0.60) / 0.10);
                    let micro_sheen = tile_noise(px, py, 96, 96, 2677);

                    // Pure, luminous, sparkling snow-white blade ([0.97, 0.975, 0.985] -> [1.0, 0.995, 1.0])
                    // ZERO painted grey stripes! Only ultra-subtle <= 1.5% translucent ivory vein luminance variation!
                    let snow_t = (t * 0.45 + (1.0 - dist) * 0.30 + glint_b * 0.25).clamp(0.0, 1.0);
                    let mut col = lerp3([0.972, 0.976, 0.986], [0.999, 0.996, 1.000], snow_t);
                    // Ultra-subtle translucent ivory vein whisper (<= 1.5% luminance shift, zero grey bands!)
                    let ivory_vein = [0.968, 0.966, 0.960];
                    col = lerp3(col, ivory_vein, (veins * 0.34).clamp(0.0, 0.36));
                    // Pinpoint crystalline diamond-dust white sparkle lift
                    col = [
                        (col[0] + glint_a * 0.015).clamp(0.970, 1.0),
                        (col[1] + glint_a * 0.014).clamp(0.972, 1.0),
                        (col[2] + glint_a * 0.012).clamp(0.980, 1.0),
                    ];

                    // Delicate magenta-gold freckling & warm basal claw blush STRICTLY confined to narrow throat (py < 0.24)!
                    let mut dot_sum = 0.0f32;
                    if py < 0.24 {
                        let throat_gate = smooth((0.24 - py) / 0.095)
                            * smooth((py - 0.040) / 0.032)
                            * smooth((0.175 - dx.abs()) / 0.095);
                        // Warm golden callus glow strictly right at the narrow claw (py < 0.165)
                        let callus_glow = smooth((0.165 - py) / 0.085) * smooth((0.105 - dx.abs()) / 0.065);
                        col = lerp3(col, [0.99, 0.90, 0.48], callus_glow * 0.42);

                        // Delicate fine short basal nectar-guide striations strictly inside py < 0.21
                        let throat_ang = claw_ang + wander * 0.60;
                        let tv_a = 1.0 - smooth((((throat_ang * 16.0).rem_euclid(1.0) - 0.5).abs() * 2.0) / 0.11);
                        let fine_stria = tv_a * smooth((0.21 - py) / 0.085) * smooth((0.12 - dx.abs()) / 0.075);
                        let stria_col = lerp3([0.84, 0.32, 0.62], [0.94, 0.72, 0.34], callus_glow);
                        col = lerp3(col, stria_col, (fine_stria * 0.32).clamp(0.0, 0.34));

                        // Two-scale delicate organic magenta-gold freckles strictly confined to py < 0.24!
                        let fx_w = px * 1.55 + (tile_fbm(px, py, 8, 8, 2, 2683) - 0.5) * 0.040;
                        let fy_w = py * 1.40 + (tile_fbm(px, py, 8, 8, 2, 2689) - 0.5) * 0.040;
                        let (fd1, _fe1, fid1) = tile_cellular(fx_w, fy_w, 26, 26, 2617);
                        let (fd2, _fe2, fid2) = tile_cellular(fx_w * 1.18, fy_w * 1.18, 52, 52, 2699);
                        let dot_r1 = 0.095 + fid1 * 0.115;
                        let dot_r2 = 0.110 + fid2 * 0.105;
                        let dot1 = smooth((dot_r1 - fd1) / 0.050) * throat_gate * smooth((fid1 - 0.28) / 0.14);
                        let dot2 = smooth((dot_r2 - fd2) / 0.055)
                            * throat_gate
                            * smooth((0.215 - py) / 0.08)
                            * smooth((fid2 - 0.32) / 0.14);
                        let freckle_col1 = lerp3([0.74, 0.16, 0.48], [0.90, 0.46, 0.68], fid1);
                        let freckle_col2 = lerp3([0.92, 0.70, 0.22], [0.80, 0.26, 0.56], fid2);
                        col = lerp3(col, freckle_col1, (dot1 * 0.72).clamp(0.0, 0.76));
                        col = lerp3(col, freckle_col2, (dot2 * 0.58).clamp(0.0, 0.62));
                        dot_sum = (dot1 + dot2 * 0.6).min(1.0);
                    }

                    // Crisp radiating veins + sparkling crystalline conical-cell micro-facets in Normal (norm_str = 2.0)!
                    let h = (0.46
                        + (1.0 - dist * dist).max(0.0) * 0.14
                        + inter_vein_pillow * 0.055
                        + veins * 0.175
                        + v1 * 0.055
                        + (c_spark1 - 0.5) * 0.145
                        + (c_spark2 - 0.5) * 0.115
                        + (c_spark3 - 0.5) * 0.075
                        + glint_a * 0.135)
                        .clamp(0.03, 0.98);

                    // Crystalline dappled roughness map (0.10..0.34): pinpoint diamond-dust conical glints across snow-white silk!
                    let r = (0.325
                        - t * 0.025
                        - glint_b * 0.085
                        - glint_a * 0.180
                        - veins * 0.035
                        + (micro_sheen - 0.5) * 0.045)
                        .clamp(0.10, 0.34);

                    // Luminous translucent snow-white orchid petal
                    let tr = (0.85 + t * 0.08 + dist * 0.04 + veins * 0.02 - dot_sum * 0.10).clamp(0.72, 0.96);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 27. petal_iris_bearded
        // -----------------------------------------------------------------
        "petal_iris_bearded" => {
            bleed = [0.95, 0.94, 0.96];
            norm_str = 2.0;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.02 || py > 0.98 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let t = ((py - 0.03) / 0.94).clamp(0.0, 1.0);
                    // Softly ruffled C-infinity smooth spoon-obovate Iris petal (100% opaque on [0.32..0.68]²)
                    let ruffle_amp = smooth((t - 0.42) / 0.32) * 0.036;
                    let ruffle_wave = (t * 22.0 + dx * 16.0).sin() * ruffle_amp;
                    let base_w = 0.395 * (t * PI).sin().max(0.0).powf(0.46) * (0.76 + 0.32 * smooth(t / 0.64));
                    let half_w = (base_w + ruffle_wave).max(0.015);
                    let dist = dx.abs() / half_w;
                    let aa = smooth((1.0 - dist) / 0.065) * smooth((py - 0.03) / 0.035) * smooth((0.97 - py) / 0.035);
                    if aa <= 0.01 {
                        continue;
                    }
                    let ang = dx.atan2(py + 0.16);
                    let long_v = ((ang * 16.0).cos().abs()).max(0.0).powf(6.0);
                    // Iconic fine reticulated Iris throat veining near lower half (hafts)
                    let throat = smooth((0.48 - t) / 0.24);
                    let web_a = ((ang * 12.0 + t * 9.0).sin().abs()).max(0.0).powf(5.0);
                    let web_b = ((ang * 12.0 - t * 9.0).sin().abs()).max(0.0).powf(5.0);
                    let retic = (web_a.max(web_b) * 0.75 + long_v * 0.65).min(1.0) * throat;
                    // Radial silk drapery folds along ruffled upper rim
                    let drapery = (dx * 26.0 + (t * 6.0).sin()).sin() * smooth((dist - 0.52) / 0.42) * smooth((t - 0.38) / 0.30);

                    let frost = tile_noise(px, py, 84, 84, 2713);
                    let base_l = (0.95 - long_v * 0.045 + drapery * 0.025).clamp(0.0, 1.0);
                    let base_col = [base_l, base_l * 0.995, (base_l + 0.01).clamp(0.0, 1.0)];
                    // Delicate neutral-violet reticulated throat veining (tints smoothly with any iris petal color)
                    let col = lerp3(base_col, [0.58, 0.52, 0.66], retic * 0.46);
                    let h = 0.50 + (1.0 - dist * dist).max(0.0) * 0.16 + drapery * 0.14 + (long_v + retic * 0.5) * 0.09 + frost * 0.02;
                    let r = (0.58 - t * 0.12 + frost * 0.04).clamp(0.44, 0.62);
                    let tr = (0.78 + t * 0.12 + dist * 0.06 - retic * 0.10).clamp(0.68, 0.94);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 28. petal_poppy_blotch
        // -----------------------------------------------------------------
        "petal_poppy_blotch" => {
            bleed = [0.94, 0.93, 0.92];
            norm_str = 2.3;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.02 || py > 0.98 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let t = ((py - 0.03) / 0.94).clamp(0.0, 1.0);
                    // Wide C-infinity smooth fan-rounded poppy silk petal (100% opaque on [0.32..0.68]²)
                    let crepe_edge = (tile_fbm(px, py, 10, 6, 3, 2801) - 0.5) * 0.026;
                    let base_w = 0.415 * (t * PI).sin().max(0.0).powf(0.42) * (0.72 + 0.36 * smooth(t / 0.58));
                    let half_w = (base_w + crepe_edge).max(0.015);
                    let dist = dx.abs() / half_w;
                    let aa = smooth((1.0 - dist) / 0.065) * smooth((py - 0.03) / 0.035) * smooth((0.97 - py) / 0.035);
                    if aa <= 0.01 {
                        continue;
                    }
                    // Authentic delicately crinkled crepe-paper silk folds!
                    let warp = tile_fbm(px, py, 10, 5, 4, 2819);
                    let ang = dx.atan2(py + 0.14);
                    let crepe_pleat = ((ang * 18.0 + warp * 5.2).sin() * 0.5 + 0.5).max(0.0).powf(0.75);
                    let micro_crinkle = ((px * 44.0 + warp * 6.0 - py * 12.0).sin() * 0.5 + 0.5).max(0.0);
                    let crepe_h = crepe_pleat * 0.65 + micro_crinkle * 0.35;

                    // Neutral luminous silk base (vertex color brings vivid scarlet/orange/salmon!)
                    let silk_l = (0.91 + 0.06 * crepe_h + 0.02 * t).clamp(0.0, 1.0);
                    let mut col = [silk_l, silk_l * 0.99, silk_l * 0.98];

                    // Authentic Papaver dark charcoal-black basal blotch near py < 0.28 with feathery brushstroke upper edge!
                    let streak = (ang * 26.0 + warp * 3.0).sin() * 0.035 + (warp - 0.5) * 0.045;
                    let blotch_top = 0.26 + streak - dx.abs() * 0.34;
                    let blotch_x = smooth((0.25 - dx.abs()) / 0.05);
                    let blotch_y = smooth((blotch_top - py) / 0.045);
                    let blotch = (blotch_x * blotch_y).clamp(0.0, 1.0);
                    // Deep velvety charcoal-plum black blotch with subtle pale halo rim
                    let halo = smooth((blotch_top + 0.028 - py) / 0.025) * (1.0 - blotch) * blotch_x;
                    col = lerp3(col, [0.99, 0.98, 0.95], halo * 0.35);
                    col = lerp3(col, [0.07, 0.06, 0.08], blotch * 0.94);

                    let h = 0.46 + (1.0 - dist * dist).max(0.0) * 0.14 + crepe_h * 0.28;
                    let r = (0.38 + (1.0 - crepe_h) * 0.12 + blotch * 0.22).clamp(0.34, 0.72);
                    let tr = (0.86 + dist * 0.08 + t * 0.04 - blotch * 0.62).clamp(0.22, 0.96);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 29. petal_hibiscus
        // -----------------------------------------------------------------
        "petal_hibiscus" => {
            bleed = [0.93, 0.91, 0.91];
            norm_str = 2.2;
            for iy in 0..c.h {
                for ix in 0..c.w {
                    let (px, py) = c.px_to_uv(ix, iy);
                    if py < 0.02 || py > 0.98 {
                        continue;
                    }
                    let dx = px - 0.50;
                    let t = ((py - 0.03) / 0.94).clamp(0.0, 1.0);
                    // Wide C-infinity smooth softly scalloped hibiscus petal (100% opaque on [0.32..0.68]²)
                    let scallop = smooth((t - 0.62) / 0.22) * 0.024 * ((dx * 22.0).cos());
                    let base_w = 0.415 * (t * PI).sin().max(0.0).powf(0.43) * (0.74 + 0.34 * smooth(t / 0.60));
                    let half_w = (base_w + scallop).max(0.015);
                    let dist = dx.abs() / half_w;
                    let top_edge = 0.965 + scallop * 0.65;
                    let aa = smooth((1.0 - dist) / 0.065) * smooth((py - 0.03) / 0.035) * smooth((top_edge - py) / 0.04);
                    if aa <= 0.01 {
                        continue;
                    }
                    // Prominent radiating vascular veins fanning boldly from claw to scalloped rim
                    let wander = (tile_fbm(px, py, 6, 6, 3, 2903) - 0.5) * 0.05;
                    let ang = dx.atan2(py + 0.15) + wander;
                    let v_bold = ((ang * 11.0).cos().abs()).max(0.0).powf(7.0);
                    let v_sub = ((ang * 22.0).cos().abs()).max(0.0).powf(9.0) * smooth((t - 0.30) / 0.25);
                    let cross = ((t * 28.0 + (ang * 4.0).sin()).sin().abs()).max(0.0).powf(8.0) * 0.18;
                    let veins = (v_bold * 0.85 + v_sub * 0.45 + cross).min(1.0);

                    // Deeper dramatic neutral-velvet throat darkening radiating up along primary veins
                    let eye_reach = 0.29 + v_bold * 0.11 - dx.abs() * 0.38;
                    let throat_dark = smooth((eye_reach - py) / 0.14);

                    let base_l = (0.95 - veins * 0.11 + (1.0 - dist) * 0.02).clamp(0.0, 1.0);
                    let neutral = [base_l, base_l * 0.985, base_l * 0.985];
                    // Deeper throat shading (neutral-warm dark so red/coral/yellow/pink vertex colors stay rich!)
                    let col = lerp3(neutral, [0.38, 0.28, 0.30], throat_dark * 0.78);
                    let h = 0.48 + (1.0 - dist * dist).max(0.0) * 0.16 + veins * 0.22 + scallop * 1.4;
                    let r = (0.44 + throat_dark * 0.14 + (1.0 - veins) * 0.04).clamp(0.40, 0.62);
                    let tr = (0.82 + t * 0.11 + dist * 0.05 - throat_dark * 0.30 - veins * 0.10).clamp(0.46, 0.95);
                    c.blend_pixel(ix, iy, col, aa, h, r, tr);
                }
            }
        }

        // -----------------------------------------------------------------
        // 30. lilac_panicle (36 4-lobed lavender-lilac star florets!)
        // -----------------------------------------------------------------
        "lilac_panicle" => {
            bleed = [0.68, 0.54, 0.90];
            norm_str = 2.4;
            c.stamp_twig(0.50, 0.02, 0.50, 0.88, 0.014, 0.004, [0.28, 0.40, 0.18]);
            // Subtle pair of tiny basal bracts at stem base
            c.stamp_leaf(0.49, 0.10, PI * 0.5 + 0.95, 0.15, 0.08, 0.0, 0.0, 0.55, [0.18, 0.38, 0.14], [0.32, 0.52, 0.18], 0.40, 0.8);
            c.stamp_leaf(0.51, 0.10, PI * 0.5 - 0.95, 0.15, 0.08, 0.0, 0.0, 0.55, [0.18, 0.38, 0.14], [0.32, 0.52, 0.18], 0.40, 0.8);

            // Dense conical pyramidal spray of 36 tiny 4-lobed fragrant lavender-lilac star florets
            // 9 conical tiers: 6 + 6 + 5 + 5 + 4 + 4 + 3 + 2 + 1 = 36 florets!
            let tier_counts: [u32; 9] = [6, 6, 5, 5, 4, 4, 3, 2, 1];
            let mut idx = 0u32;
            for (ti, &count) in tier_counts.iter().enumerate() {
                let t = ti as f32 / 8.0; // 0 = wide lush base, 1 = pointed spire tip
                let cy = 0.20 + t * 0.72;
                let spread = (1.0 - t * 0.88).max(0.03) * 0.34;
                for k in 0..count {
                    let seed = idx * 37 + 13;
                    idx += 1;
                    let kf = if count > 1 {
                        k as f32 / (count - 1) as f32 - 0.5
                    } else {
                        0.0
                    };
                    let fx = 0.50 + kf * 2.0 * spread + (hash1(seed) - 0.5) * 0.048;
                    let fy = cy + (hash1(seed + 5) - 0.5) * 0.036;
                    let fr = (0.072 - t * 0.028 + (hash1(seed + 9) - 0.5) * 0.012).clamp(0.038, 0.078);
                    let rot = hash1(seed + 13) * TAU;
                    let depth = 0.82 + (1.0 - kf.abs()) * 0.22 + (hash1(seed + 17) - 0.5) * 0.08;
                    // Lower open blooms are airy pastel lavender-lilac; apical buds richer violet-lilac
                    let throat = lerp3([0.42, 0.24, 0.68], [0.34, 0.16, 0.58], t);
                    let mid = lerp3([0.66, 0.50, 0.90], [0.56, 0.36, 0.82], t);
                    let tip = lerp3([0.88, 0.80, 0.98], [0.74, 0.58, 0.94], t);
                    stamp_lilac_floret(&mut c, fx, fy, fr, rot, throat, mid, tip, depth);
                }
            }
        }

        // -----------------------------------------------------------------
        // 31. delphinium_spire
        // -----------------------------------------------------------------
        "delphinium_spire" => {
            bleed = [0.30, 0.32, 0.86];
            norm_str = 2.4;
            c.stamp_twig(0.50, 0.02, 0.50, 0.93, 0.015, 0.005, [0.22, 0.44, 0.17]);
            // Tall stately raceme of 24 ruffled cobalt-violet florets with crisp white bee centers
            let rows: [(f32, u32, f32, f32); 10] = [
                (0.16, 3, 0.16, 0.105),
                (0.25, 3, 0.15, 0.102),
                (0.34, 3, 0.14, 0.098),
                (0.43, 3, 0.13, 0.092),
                (0.52, 3, 0.11, 0.086),
                (0.61, 2, 0.09, 0.080),
                (0.70, 2, 0.08, 0.072),
                (0.78, 2, 0.06, 0.064),
                (0.85, 2, 0.04, 0.054),
                (0.91, 1, 0.00, 0.048),
            ];
            let mut idx = 0u32;
            for (ri, &(ry, count, spread, base_r)) in rows.iter().enumerate() {
                let t = ri as f32 / 9.0;
                for k in 0..count {
                    let seed = idx * 41 + 19;
                    idx += 1;
                    let kf = if count > 1 {
                        k as f32 / (count - 1) as f32 - 0.5
                    } else {
                        0.0
                    };
                    let fx = 0.50 + kf * 2.0 * spread + (hash1(seed) - 0.5) * 0.032;
                    let fy = ry + (hash1(seed + 3) - 0.5) * 0.024;
                    let fr = base_r * (0.92 + hash1(seed + 7) * 0.16);
                    let rot = hash1(seed + 11) * TAU;
                    let depth = 0.84 + (1.0 - kf.abs()) * 0.22;
                    let inner = lerp3([0.38, 0.26, 0.86], [0.28, 0.20, 0.76], t);
                    let outer = lerp3([0.18, 0.34, 0.92], [0.22, 0.26, 0.82], t);
                    let bee = lerp3([0.97, 0.96, 0.93], [0.84, 0.86, 0.96], t * 0.45);
                    stamp_delphinium_floret(&mut c, fx, fy, fr, rot, bee, inner, outer, depth);
                }
            }
        }

        // -----------------------------------------------------------------
        // 32. bougainvillea_bract
        // -----------------------------------------------------------------
        _ => {
            // bougainvillea_bract: vibrant translucent papery magenta-crimson 3-bract cluster with dark vein netting + cream central flowers
            bleed = [0.88, 0.10, 0.46];
            norm_str = 2.4;
            c.stamp_twig(0.50, 0.02, 0.50, 0.48, 0.015, 0.008, [0.30, 0.36, 0.18]);
            // Subtle pair of small dark-emerald vine leaves tucked behind the bract cluster
            c.stamp_leaf(0.49, 0.18, PI * 0.5 + 0.95, 0.22, 0.14, 0.0, 0.0, 0.54, [0.10, 0.32, 0.12], [0.22, 0.48, 0.17], 0.32, 0.9);
            c.stamp_leaf(0.51, 0.20, PI * 0.5 - 0.95, 0.22, 0.14, 0.0, 0.0, 0.54, [0.10, 0.32, 0.12], [0.22, 0.48, 0.17], 0.32, 0.9);

            // 3 unmistakable papery magenta-crimson bracts fanning in a botanical 120° triad around (0.50, 0.50)
            let bracts: [(f32, f32, f32, f32, f32, f32); 3] = [
                (0.50, 0.49, PI * 0.5 + 0.05, 0.46, 0.36, 0.96),
                (0.48, 0.50, PI * 0.5 + 2.12, 0.44, 0.35, 0.92),
                (0.52, 0.50, PI * 0.5 - 2.08, 0.44, 0.35, 1.02),
            ];
            for &(cx, cy, ang, len, wid, sh) in &bracts {
                stamp_bougainvillea_bract(
                    &mut c,
                    cx,
                    cy,
                    ang,
                    len,
                    wid,
                    [0.72, 0.05, 0.34],
                    [0.96, 0.14, 0.54],
                    [0.44, 0.03, 0.22],
                    sh,
                );
            }
            // 3 tiny iconic cream-white tubular star true flowers nestled in the center of the 3 bracts!
            for &(fx, fy, fr, rot) in &[
                (0.46f32, 0.48f32, 0.052f32, 0.3f32),
                (0.54, 0.49, 0.052, 1.1),
                (0.50, 0.54, 0.058, 0.7),
            ] {
                c.stamp_floret(fx, fy, fr, 5.0, rot, [0.92, 0.82, 0.28], [0.99, 0.97, 0.88], 1.02);
            }
        }
    }

    Some(c.finalize(bleed, norm_str))
}
