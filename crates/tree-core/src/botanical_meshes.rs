//! Sculpted 3D botanical flowers (10 new styles + 5 photorealistic hero upgrades)
//! and 22 sculpted 3D botanical primitives (fruits, vegetables, cacti, succulents, fungi, tomato truss).
//!
//! All geometry follows real botanical anatomy, golden-angle (137.508 deg) phyllotaxis,
//! smooth analytical/area-weighted normals, organic vertex AO in `wind[3]`, valid UVs,
//! and strict zero-NaN math guards.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::mesh::{emit_calyx_cup, emit_flower_disc, lerp_rgb, safe_frame, scale_rgb, Vertex};
use crate::params::{FlowerStyle, PrimitiveType};
use crate::rng::Rng;

const GOLDEN_ANGLE: f32 = 2.399_963_2;

// ============================================================================
// Shared Zero-NaN Math & Color Utilities
// ============================================================================

#[inline]
fn safe_pow(x: f32, p: f32) -> f32 {
    x.max(0.0).powf(p)
}

#[inline]
fn safe_div(a: f32, b: f32) -> f32 {
    a / b.max(1e-5)
}

#[inline]
fn clamp_rgb(c: [f32; 3]) -> [f32; 3] {
    [c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0)]
}

#[inline]
fn lerp_rgb3(a: [f32; 3], b: [f32; 3], c: [f32; 3], t: f32, mid_stop: f32) -> [f32; 3] {
    let m = mid_stop.clamp(0.05, 0.95);
    let t = t.clamp(0.0, 1.0);
    if t < m {
        lerp_rgb(a, b, safe_div(t, m))
    } else {
        lerp_rgb(b, c, safe_div(t - m, 1.0 - m))
    }
}

/// Returns `fallback` when the user tint is unset/near-white or black, otherwise honors `tint`.
#[inline]
fn effective_tint(tint: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let white_dist = (tint[0] - 1.0).abs() + (tint[1] - 1.0).abs() + (tint[2] - 1.0).abs();
    let sum = tint[0] + tint[1] + tint[2];
    if white_dist < 0.09 || sum < 0.04 {
        fallback
    } else {
        clamp_rgb(tint)
    }
}

/// Maps `[0..1] x [0..1]` strictly inside the 100% opaque, freckle- and blotch-free upper-center band
/// `u in [0.42..0.58], uv_y in [0.24..0.38]` (corresponding to `py in [0.62..0.76]` in `proc_tex`)
/// so explicit 3D flower parts (trumpets, spathes, stamens, florets, columns, tendrils) never
/// alpha-discard and never inherit throat freckles/blotches.
#[inline]
fn opaque_uv(u: f32, v: f32) -> [f32; 2] {
    [
        0.42 + u.clamp(0.0, 1.0) * 0.16,
        0.24 + v.clamp(0.0, 1.0) * 0.14,
    ]
}

/// Maps `[0..1] x [0..1]` inside the 100% opaque, alpha-safe, micro-veined body of
/// `petal_soft` / `petal_velvet_veined` / `petal_orchid_speckled` (`u_t in [0.27..0.73]`,
/// `uv_y in [0.24..0.76]`) so high-res 3D-silhouetted petals (Rose with rolled 3D edge rim,
/// Sunflower furrowed rays, pointed Daffodil tepals) retain crisp radiating micro-veins &
/// velvet sheen with ZERO alpha-clipping of sculpted 3D edges!
#[inline]
fn veined_opaque_uv(u: f32, v: f32) -> [f32; 2] {
    [
        0.27 + u.clamp(0.0, 1.0) * 0.46,
        0.76 - v.clamp(0.0, 1.0) * 0.52,
    ]
}

/// Deterministic fast hash in `[0, 1)` for subtle micro-organic variation on primitives.
#[inline]
fn hash_f32(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn petal_frame(right: Vec3, fwd: Vec3, up: Vec3, ang: f32, elev: f32) -> (Vec3, Vec3, Vec3, Vec3) {
    let rad = (right * ang.cos() + fwd * ang.sin()).normalize_or(right);
    let tang = (-right * ang.sin() + fwd * ang.cos()).normalize_or(fwd);
    let p_along = (rad * elev.cos() + up * elev.sin()).normalize_or(rad);
    let p_up = p_along.cross(tang).normalize_or(up);
    (rad, tang, p_along, p_up)
}

// ============================================================================
// Shared Sculpted 3D Flower Sub-Part Builders
// ============================================================================

/// High-craft sculpted 3D botanical petal with configurable UV/silhouette mode,
/// transverse cupping, longitudinal arch/recurve, margin ruffles, 3-stop gradient,
/// and smooth finite-difference normals.
///
/// When `pointed_tip == true`, the mesh itself carves a crisp lanceolate/pointed profile
/// and maps UVs inside the opaque core `[0.38..0.62]` so `petal_soft` never clips the tip.
/// When `pointed_tip == false`, the upper quad stays wide (`0.94`) and maps `[u, 1-v]` so
/// `petal_soft` carves silky rounded obovate petal margins.
#[allow(clippy::too_many_arguments)]
fn emit_sculpted_petal(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    wid: f32,
    cup: f32,
    recurve: f32,
    arch_mul: f32,
    ruffle_amp: f32,
    ruffle_freq: f32,
    ruffle_phase: f32,
    claw_narrow: f32,
    pointed_tip: bool,
    seg_u: usize,
    seg_v: usize,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    mid_stop: f32,
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let seg_u = seg_u.max(2);
    let seg_v = seg_v.max(2);
    let stride = seg_u + 1;
    let base_v = verts.len() as u32;

    let mut grid_pos = vec![Vec3::ZERO; (seg_v + 1) * stride];
    let mut grid_col = vec![[1.0f32; 3]; (seg_v + 1) * stride];
    let mut grid_ao = vec![1.0f32; (seg_v + 1) * stride];
    let mut grid_uv = vec![[0.5f32; 2]; (seg_v + 1) * stride];
    let mut grid_v = vec![0.0f32; (seg_v + 1) * stride];

    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        let w_prof = if pointed_tip {
            let env = safe_pow((v * PI).sin(), 0.62);
            let base_blend = claw_narrow * (1.0 - v).max(0.0);
            (env * (1.06 - 0.16 * v) + base_blend * (1.0 - v)).clamp(0.03, 1.0)
        } else {
            let claw = claw_narrow.clamp(0.28, 0.75);
            let swell = safe_pow((v * PI * 0.62).sin().max(0.0), 0.45);
            (claw + (1.0 - claw) * swell * (0.94 + 0.06 * (v * PI).sin().max(0.0))).clamp(claw, 1.0)
        };
        let arch = v * (1.0 - v) * len * arch_mul - v * v * v * len * recurve;
        let base_c = lerp_rgb3(base_col, mid_col, tip_col, v, mid_stop);
        let v_ao = (base_ao + (1.0 - base_ao) * safe_pow(v, 0.72)).clamp(0.32, 1.0);

        for iu in 0..=seg_u {
            let u = iu as f32 / seg_u as f32;
            let cx = (u - 0.5) * 2.0; // -1..+1
            let x_off = cx * (wid * 0.5) * w_prof;
            let cup_z = (1.0 - (cx * PI * 0.5).cos()) * wid * cup * w_prof * 0.60;
            // Margin ruffle strongest near edges and upper half
            let edge_w = cx.abs() * safe_pow(v, 1.15);
            let ruf_z = if ruffle_amp.abs() > 1e-5 {
                (u * ruffle_freq * TAU + v * 3.5 + ruffle_phase).sin() * wid * ruffle_amp * edge_w
            } else {
                0.0
            };
            // Subtle center-vein dip / edge sheen
            let col_mod = 0.96 + 0.06 * cx.abs() * v;
            let col = scale_rgb(base_c, col_mod);
            let p = origin + along * (v * len) + side * x_off + up * (arch + cup_z + ruf_z);
            let idx = iv * stride + iu;
            grid_pos[idx] = p;
            grid_col[idx] = col;
            grid_ao[idx] = v_ao;
            grid_uv[idx] = if pointed_tip { opaque_uv(u, 1.0 - v) } else { [u, 1.0 - v] };
            grid_v[idx] = v;
        }
    }

    for iv in 0..=seg_v {
        for iu in 0..=seg_u {
            let idx = iv * stride + iu;
            let p_l = grid_pos[iv * stride + iu.saturating_sub(1)];
            let p_r = grid_pos[iv * stride + (iu + 1).min(seg_u)];
            let p_b = grid_pos[iv.saturating_sub(1) * stride + iu];
            let p_t = grid_pos[(iv + 1).min(seg_v) * stride + iu];
            let du = p_r - p_l;
            let dv = p_t - p_b;
            // along x side = +up => dv x du = +up
            let local_n = dv.cross(du).normalize_or(up);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            let col = grid_col[idx];
            verts.push(Vertex {
                pos: grid_pos[idx].to_array(),
                normal: n.to_array(),
                uv: grid_uv[idx],
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (grid_v[idx] * flutter_w).clamp(0.0, 1.0), grid_ao[idx]],
            });
        }
    }

    let stride_u32 = stride as u32;
    for iv in 0..seg_v as u32 {
        let r0 = base_v + iv * stride_u32;
        let r1 = r0 + stride_u32;
        for iu in 0..seg_u as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
}

/// Sculpted deeply longitudinally-furrowed *Helianthus annuus* ray floret (`seg_u = 5, seg_v = 7`)
/// with pronounced twin longitudinal vein grooves flanking a puffed central rib, subtle organic
/// ragged/bidentate tip notch & asymmetry, lively axial twist, and micro-veined opaque UVs.
#[allow(clippy::too_many_arguments)]
fn emit_creased_ray_petal(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    wid: f32,
    cup: f32,
    recurve: f32,
    arch_mul: f32,
    twist_rad: f32,
    crease_depth: f32,
    seed: u32,
    seg_u: usize,
    seg_v: usize,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    mid_stop: f32,
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let seg_u = seg_u.max(5);
    let seg_v = seg_v.max(5);
    let stride = seg_u + 1;
    let base_v = verts.len() as u32;

    let mut grid_pos = vec![Vec3::ZERO; (seg_v + 1) * stride];
    let mut grid_col = vec![[1.0f32; 3]; (seg_v + 1) * stride];
    let mut grid_ao = vec![1.0f32; (seg_v + 1) * stride];
    let mut grid_uv = vec![[0.5f32; 2]; (seg_v + 1) * stride];
    let mut grid_v = vec![0.0f32; (seg_v + 1) * stride];

    let asym_side = (hash_f32(seed ^ 0x1A3B) - 0.5) * 0.14;
    let notch_amp = 0.032 + 0.038 * hash_f32(seed ^ 0x5C7D);
    let notch_off = (hash_f32(seed ^ 0x9E21) - 0.5) * 0.34;
    let edge_ph = hash_f32(seed ^ 0x3D4F) * TAU;

    for iv in 0..=seg_v {
        let v_lin = iv as f32 / seg_v as f32;
        let v = (v_lin * (1.07 - 0.07 * v_lin)).clamp(0.0, 1.0);
        let sin_v = (v * PI).sin().max(0.0);
        // Authentic Helianthus oblong-lanceolate ray outline with organic slight edge ripple
        let base_swell = safe_pow(safe_div(v, 0.24).min(1.0), 0.48);
        let tip_k = safe_div((v - 0.54).max(0.0), 0.46).clamp(0.0, 1.0);
        let tip_taper = safe_pow((1.0 - tip_k * tip_k).max(0.0), 0.62);
        let base_claw = 0.34 * (1.0 - v).max(0.0) * (1.0 - v).max(0.0);
        let edge_ripple = 1.0 + 0.045 * (v * 9.0 + edge_ph).sin() * sin_v;
        let w_prof = ((0.98 * base_swell * tip_taper + base_claw) * edge_ripple).clamp(0.075, 1.04);

        let tw = twist_rad * safe_pow(v, 1.08);
        let loc_side = (side * tw.cos() + up * tw.sin()).normalize_or(side);
        let loc_up = along.cross(loc_side).normalize_or(up);
        let arch = v * (1.0 - v) * len * arch_mul - safe_pow(v, 2.45) * len * recurve;
        let row_col = lerp_rgb3(base_col, mid_col, tip_col, v, mid_stop);
        let v_ao = (base_ao + (1.0 - base_ao) * safe_pow(v, 0.58)).clamp(0.42, 1.0);
        let tip_zone = safe_pow(safe_div((v - 0.74).max(0.0), 0.26), 1.65);

        for iu in 0..=seg_u {
            let u = iu as f32 / seg_u as f32;
            let cx = (u - 0.5) * 2.0; // -1..+1
            let x_off = (cx + asym_side * sin_v * (1.0 - cx * cx)) * (wid * 0.5) * w_prof;
            let cup_z = (1.0 - (cx * PI * 0.5).cos()) * wid * cup * w_prof * 0.34;
            // Crisp twin longitudinal Helianthus vein creases flanking a taut puffed central keel rib
            let pleat_d = safe_div((cx.abs() - 0.36).abs(), 0.21).min(1.0);
            let groove_mask = safe_pow((1.0 - pleat_d * pleat_d).max(0.0), 1.35);
            let twin_pleat = -wid * crease_depth * groove_mask * (0.28 + 0.72 * sin_v);
            let center_puff = wid * (crease_depth * 0.68) * safe_pow((1.0 - cx.abs()).max(0.0), 2.0) * sin_v;
            // Subtle secondary outer vein & soft papery longitudinal undulation
            let paper_wave = wid * 0.016 * (v * 5.2 + cx * 2.1 + edge_ph).sin() * cx.abs() * sin_v;
            // Soft organic slight bidentate tip irregularity
            let d_notch = ((cx - notch_off) * 2.2).clamp(-1.0, 1.0);
            let tip_notch_v = -len * (notch_amp * 0.72) * safe_pow((1.0 - d_notch * d_notch).max(0.0), 2.0) * tip_zone;
            let tip_nibble = len * 0.014 * (cx * 4.2 + edge_ph).sin() * tip_zone;
            let pleat_sh = 1.0 - 0.13 * groove_mask * (0.35 + 0.65 * sin_v);
            let col_mod = (0.94 + 0.08 * (1.0 - cx * cx * 0.35) * (0.4 + 0.6 * v)) * pleat_sh;
            let col = scale_rgb(row_col, col_mod);
            let p = origin
                + along * (v * len + tip_notch_v + tip_nibble)
                + loc_side * x_off
                + loc_up * (arch + cup_z + twin_pleat + center_puff + paper_wave);
            let idx = iv * stride + iu;
            grid_pos[idx] = p;
            grid_col[idx] = col;
            grid_ao[idx] = v_ao;
            grid_uv[idx] = veined_opaque_uv(u, v);
            grid_v[idx] = v;
        }
    }

    for iv in 0..=seg_v {
        for iu in 0..=seg_u {
            let idx = iv * stride + iu;
            let p_l = grid_pos[iv * stride + iu.saturating_sub(1)];
            let p_r = grid_pos[iv * stride + (iu + 1).min(seg_u)];
            let p_b = grid_pos[iv.saturating_sub(1) * stride + iu];
            let p_t = grid_pos[(iv + 1).min(seg_v) * stride + iu];
            let local_n = (p_t - p_b).cross(p_r - p_l).normalize_or(up);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            let col = grid_col[idx];
            verts.push(Vertex {
                pos: grid_pos[idx].to_array(),
                normal: n.to_array(),
                uv: grid_uv[idx],
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (grid_v[idx] * flutter_w).clamp(0.0, 1.0), grid_ao[idx]],
            });
        }
    }

    let stride_u32 = stride as u32;
    for iv in 0..seg_v as u32 {
        let r0 = base_v + iv * stride_u32;
        let r1 = r0 + stride_u32;
        for iu in 0..seg_u as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
}

/// True Hybrid Tea Rose smooth rounded velvet goblet petal (`SEG_U = 12, SEG_V = 10` +
/// 2 gentle continuous rolled 3D edge-thickness rings curling smoothly along the broad rounded
/// upper arch so petals have ZERO sharp corners, ZERO jagged polygonal notches, and ZERO harsh
/// dark crease lines!). Uses C1-continuous `sin(v_eff * PI)^0.42` arch outline, ultra-subtle
/// smooth organic undulation (`amplitude <= 0.035`), rich velvety ruby-to-crimson-to-burgundy
/// shading, and soft translucent rim AO (`0.72..1.0`).
#[allow(clippy::too_many_arguments)]
fn emit_rose_petal(
    origin: Vec3,
    rad: Vec3,
    tang: Vec3,
    up: Vec3,
    r_off: f32,
    y_off: f32,
    elev: f32,
    len: f32,
    wid: f32,
    half_arc: f32,
    belly_out: f32,
    bowl_lift: f32,
    roll_out: f32,
    roll_drop: f32,
    swirl_twist: f32,
    wave_amp: f32,
    wave_phase: f32,
    petal_seed: u32,
    outer_rim_w: f32,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    rim_burgundy: [f32; 3],
    mid_stop: f32,
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEG_U: usize = 12;
    const SEG_V: usize = 10;
    const SEG_V_TOTAL: usize = SEG_V + 2; // 2 smooth continuous rolled lip rings at upper arch!
    const STRIDE: usize = SEG_U + 1;
    let base_v = verts.len() as u32;

    let mut grid_pos = [Vec3::ZERO; (SEG_V_TOTAL + 1) * STRIDE];
    let mut grid_col = [[1.0f32; 3]; (SEG_V_TOTAL + 1) * STRIDE];
    let mut grid_ao = [1.0f32; (SEG_V_TOTAL + 1) * STRIDE];
    let mut grid_uv = [[0.5f32; 2]; (SEG_V_TOTAL + 1) * STRIDE];
    let mut grid_v = [0.0f32; (SEG_V_TOTAL + 1) * STRIDE];

    let cos_e = elev.cos();
    let sin_e = elev.sin();
    let base_pt = origin + rad * r_off + up * y_off;
    let arc_clamped = half_arc.clamp(0.28, 1.25);
    let safe_wave = wave_amp.clamp(0.0, 0.035);

    // Gentle per-petal organic asymmetry & soft velvet tonal phases (ZERO jagged notches or creases!)
    let asym_lr = (hash_f32(petal_seed ^ 0x1F2E) - 0.5) * 0.065;
    let ph_b0 = hash_f32(petal_seed ^ 0xB155) * TAU;
    let ph_b1 = hash_f32(petal_seed ^ 0xD367) * TAU;

    for iv in 0..=SEG_V {
        let v_lin = iv as f32 / SEG_V as f32;
        // Gently cluster rings near upper arch for silky curved silhouette resolution
        let v = (0.55 * v_lin + 0.45 * (v_lin * PI * 0.5).sin()).clamp(0.0, 1.0);

        // Silky, continuous, broad rounded arch outline (`sin(v_eff * PI)^0.42` with C1-matched crown drop:
        // narrow claw -> broad plush bowl -> smooth rounded crown arch with ZERO sharp corner vertices!)
        let v_eff = 0.06 + 0.88 * v;
        let arch_w = safe_pow((v_eff * PI).sin().max(0.0), 0.42);
        let claw_blend = 0.50 + 0.50 * safe_pow((v * PI * 0.5).sin().max(0.0), 0.48);
        let w_prof = (arch_w * claw_blend).clamp(0.24, 1.02);

        // Smooth goblet spine curving UPWARD into a plush rounded wine-cup belly
        let belly_r = len * belly_out * (v * PI).sin().max(0.0) * (1.0 - 0.25 * v);
        let bowl_y = len * bowl_lift * safe_pow(v, 0.85) * (1.0 - 0.14 * v);
        // Gentle continuous rolled velvet lip strictly in upper 36% (`v > 0.64`)
        let lip_t = safe_div((v - 0.64).max(0.0), 0.36).clamp(0.0, 1.0);
        let lip_q = lip_t * lip_t;
        let lip_r = len * roll_out * lip_q;
        let lip_y = -len * roll_drop * lip_q * lip_t;

        let r_spine = len * v * cos_e + belly_r + lip_r;
        let y_spine = len * v * sin_e + bowl_y + lip_y;
        let wrap_scale = (1.0 - 0.30 * lip_q).clamp(0.52, 1.0);
        let eff_arc = arc_clamped * wrap_scale;
        let half_w = (wid * 0.5) * w_prof;
        let r_cyl = safe_div(half_w, eff_arc.sin().max(0.18));

        let row_col = lerp_rgb3(base_col, mid_col, tip_col, v, mid_stop);
        // Soft translucent rim AO (`0.72..1.0`) so ZERO harsh black crease lines appear!
        let v_ao = (base_ao.max(0.72) + (1.0 - base_ao.max(0.72)) * safe_pow(v, 0.55)).clamp(0.72, 1.0);

        for iu in 0..=SEG_U {
            let u = iu as f32 / SEG_U as f32;
            let cx = (u - 0.5) * 2.0; // -1..+1
            let cx_asym = (cx * (1.0 + asym_lr * cx.signum())).clamp(-1.05, 1.05);
            let theta = cx_asym * eff_arc;
            let x_tang = r_cyl * theta.sin();
            let r_inward = r_cyl * (1.0 - theta.cos());
            let swirl_r = swirl_twist * half_w * cx * (0.25 + 0.75 * (1.0 - v * 0.42));

            // C1-matched smooth rounded upper crown arch (continuously merges side edges into rounded top!)
            let crown_round = -len * 0.072 * (cx * cx) * safe_pow(v, 2.0);
            // Ultra-subtle single-harmonic smooth organic undulation (amplitude <= 0.035, ZERO spikes!)
            let wave_r = wid
                * safe_wave
                * (cx * PI * 1.05 + v * 1.65 + wave_phase).sin()
                * safe_pow(v, 1.15);
            let wave_y = wid
                * (safe_wave * 0.32)
                * (cx * PI * 1.15 - wave_phase + ph_b0 * 0.3).cos()
                * lip_t;
            let lip_roll_edge = len * roll_out * 0.11 * lip_q * (cx * cx);

            let r_local = r_spine - r_inward + swirl_r + wave_r + lip_roll_edge;
            let y_local = y_spine + crown_round + wave_y;
            let p = base_pt + rad * r_local + tang * x_tang + up * y_local;

            // Soft continuous velvety ruby -> luminous velvet crimson -> subtle dark-burgundy outer rim
            let velvet_mottle = (0.5
                + 0.24 * (cx * 2.6 + v * 3.4 + ph_b0).sin() * (cx * 2.1 - v * 2.8 + ph_b1).cos())
                .clamp(0.0, 1.0);
            let rim_zone = safe_pow(lip_t, 1.35) * (0.55 + 0.45 * cx.abs())
                + safe_pow(cx.abs(), 2.4) * safe_pow(v, 1.1) * 0.25;
            let mut col = lerp_rgb(row_col, tip_col, (rim_zone * 0.35).clamp(0.0, 0.55));
            let rim_w = (rim_zone * outer_rim_w * (0.65 + 0.45 * velvet_mottle)).clamp(0.0, 0.62);
            col = lerp_rgb(col, rim_burgundy, rim_w);
            // Soft luminous velvet glow across plush petal center
            let col_mod = 0.95 + 0.08 * (1.0 - cx * cx * 0.65) * (0.35 + 0.65 * v) + 0.03 * (velvet_mottle - 0.5);

            let idx = iv * STRIDE + iu;
            grid_pos[idx] = p;
            grid_col[idx] = clamp_rgb(scale_rgb(col, col_mod));
            grid_ao[idx] = (v_ao + 0.06 * safe_pow(lip_t, 1.2)).clamp(0.72, 1.0);
            grid_uv[idx] = veined_opaque_uv(u, v);
            grid_v[idx] = v;
        }
    }

    // 2 smooth continuous rolled 3D edge rings (`iv = SEG_V + 1`, `SEG_V + 2`) gently rounding
    // the upper petal lip outward and slightly back with soft continuous velvet shading & AO!
    for iu in 0..=SEG_U {
        let u = iu as f32 / SEG_U as f32;
        let cx = (u - 0.5) * 2.0;
        let p_prev = grid_pos[(SEG_V - 1) * STRIDE + iu];
        let p_rim = grid_pos[SEG_V * STRIDE + iu];
        let p_l = grid_pos[SEG_V * STRIDE + iu.saturating_sub(1)];
        let p_r = grid_pos[SEG_V * STRIDE + (iu + 1).min(SEG_U)];
        let t_v = (p_rim - p_prev).normalize_or(up);
        let t_u = (p_r - p_l).normalize_or(tang);
        let n_back = t_u.cross(t_v).normalize_or(rad);
        // Smoothly taper lip thickness toward lateral corners so transition is seamless
        let edge_taper = (1.0 - 0.52 * cx * cx).clamp(0.38, 1.0);
        let lip_r = (wid * 0.0135).clamp(0.0010, 0.0036) * edge_taper;

        let p_roll1 = p_rim + t_v * (lip_r * 0.85) + n_back * (lip_r * 0.62);
        let p_roll2 = p_rim + t_v * (lip_r * 0.18) + n_back * (lip_r * 1.42);
        let c_rim = grid_col[SEG_V * STRIDE + iu];
        let ao_rim = grid_ao[SEG_V * STRIDE + iu].clamp(0.74, 1.0);

        let idx1 = (SEG_V + 1) * STRIDE + iu;
        grid_pos[idx1] = p_roll1;
        grid_col[idx1] = clamp_rgb(lerp_rgb(c_rim, rim_burgundy, (0.14 * outer_rim_w + 0.06).clamp(0.0, 0.32)));
        grid_ao[idx1] = ao_rim.clamp(0.74, 1.0);
        grid_uv[idx1] = veined_opaque_uv(u, 0.97);
        grid_v[idx1] = 1.0;

        let idx2 = (SEG_V + 2) * STRIDE + iu;
        grid_pos[idx2] = p_roll2;
        grid_col[idx2] = clamp_rgb(scale_rgb(
            lerp_rgb(c_rim, rim_burgundy, (0.24 * outer_rim_w + 0.10).clamp(0.0, 0.45)),
            0.90,
        ));
        grid_ao[idx2] = (ao_rim * 0.94).clamp(0.72, 1.0);
        grid_uv[idx2] = veined_opaque_uv(u, 0.93);
        grid_v[idx2] = 0.98;
    }

    for iv in 0..=SEG_V_TOTAL {
        for iu in 0..=SEG_U {
            let idx = iv * STRIDE + iu;
            let p_l = grid_pos[iv * STRIDE + iu.saturating_sub(1)];
            let p_r = grid_pos[iv * STRIDE + (iu + 1).min(SEG_U)];
            let p_b = grid_pos[iv.saturating_sub(1) * STRIDE + iu];
            let p_t = grid_pos[(iv + 1).min(SEG_V_TOTAL) * STRIDE + iu];
            let du = p_r - p_l;
            let dv = p_t - p_b;
            let fallback = (-rad * sin_e + up * cos_e).normalize_or(up);
            let local_n = dv.cross(du).normalize_or(fallback);
            // Smoothly feather normal blending across the rolled lip so ZERO harsh crease band forms
            let eff_sw = if iv > SEG_V {
                smooth_w * 0.25
            } else if iv == SEG_V {
                smooth_w * 0.55
            } else {
                smooth_w
            };
            let n = local_n.lerp(smooth_n, eff_sw).normalize_or(local_n);
            let col = grid_col[idx];
            verts.push(Vertex {
                pos: grid_pos[idx].to_array(),
                normal: n.to_array(),
                uv: grid_uv[idx],
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (grid_v[idx] * flutter_w).clamp(0.0, 1.0), grid_ao[idx]],
            });
        }
    }

    let st_u32 = STRIDE as u32;
    for iv in 0..SEG_V_TOTAL as u32 {
        let r0 = base_v + iv * st_u32;
        let r1 = r0 + st_u32;
        for iu in 0..SEG_U as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
}

/// Compact 3D tubular sunflower disc floret (supports closed 5-pointed bronze buds,
/// opening ochre-pollen-dusted anther tubes, and lush outer golden-amber scalloped florets
/// with optional curled V-forked stigmas).
#[allow(clippy::too_many_arguments)]
fn emit_sunflower_floret(
    base_pos: Vec3,
    axis: Vec3,
    rad_hint: Vec3,
    r_base: f32,
    r_top: f32,
    height: f32,
    is_open: bool,
    has_fork_stigma: bool,
    rot_phase: f32,
    bot_col: [f32; 3],
    mid_col: [f32; 3],
    top_col: [f32; 3],
    ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SIDES: usize = 5;
    let (fu, fr, fb) = safe_frame(axis, rad_hint);
    let base_v = verts.len() as u32;
    let stride = (SIDES + 1) as u32;

    if !is_open {
        // Tight closed 5-lobed bronze-espresso floret bud (3 rings + pinched 5-star crown apex)
        let rings: [(f32, f32, [f32; 3], f32); 3] = [
            (0.0, r_base * 0.90, bot_col, (ao * 0.78).clamp(0.42, 1.0)),
            (height * 0.56, r_top * 1.06, mid_col, (ao * 0.92).clamp(0.48, 1.0)),
            (height * 0.88, r_top * 0.62, top_col, ao.clamp(0.52, 1.0)),
        ];
        for (ri, &(h, rad, col, r_ao)) in rings.iter().enumerate() {
            let v = ri as f32 / 2.0;
            for si in 0..=SIDES {
                let u = if si == SIDES { 0.0 } else { si as f32 / SIDES as f32 };
                let a = rot_phase + u * TAU;
                let dir_r = (fr * a.cos() + fb * a.sin()).normalize_or(fr);
                let p = base_pos + fu * h + dir_r * rad;
                let n = (dir_r * 0.76 + fu * (0.25 + 0.40 * v)).normalize_or(fu);
                verts.push(Vertex {
                    pos: p.to_array(),
                    normal: n.to_array(),
                    uv: opaque_uv(u, v),
                    color: [col[0], col[1], col[2], 1.0],
                    wind: [phase, wind_w, flutter_w * 0.3, r_ao],
                });
            }
        }
        let tip_idx = verts.len() as u32;
        verts.push(Vertex {
            pos: (base_pos + fu * (height * 1.05)).to_array(),
            normal: fu.to_array(),
            uv: opaque_uv(0.5, 0.5),
            color: [top_col[0], top_col[1], top_col[2], 1.0],
            wind: [phase, wind_w, flutter_w * 0.35, ao.clamp(0.55, 1.0)],
        });
        for ri in 0..2u32 {
            let r0 = base_v + ri * stride;
            let r1 = r0 + stride;
            for si in 0..SIDES as u32 {
                idxs.extend_from_slice(&[r0 + si, r0 + si + 1, r1 + si + 1, r0 + si, r1 + si + 1, r1 + si]);
            }
        }
        let top_row = base_v + 2 * stride;
        for si in 0..SIDES as u32 {
            idxs.extend_from_slice(&[tip_idx, top_row + si, top_row + si + 1]);
        }
        return;
    }

    // Open tubular delicate 5-star flared golden/brown pollen-dusted floret corolla (finely scaled!)
    let rings: [(f32, f32, f32, [f32; 3], f32); 3] = [
        (0.0, r_base * 0.74, 0.0, bot_col, (ao * 0.80).clamp(0.56, 1.0)),
        (height * 0.56, r_base * 0.94, 0.05, mid_col, (ao * 0.92).clamp(0.64, 1.0)),
        (height, r_top * 1.08, 0.14, top_col, ao.clamp(0.70, 1.0)),
    ];
    for (ri, &(h, rad, star_amp, col, r_ao)) in rings.iter().enumerate() {
        let v = ri as f32 / 2.0;
        for si in 0..=SIDES {
            let u = if si == SIDES { 0.0 } else { si as f32 / SIDES as f32 };
            let a = rot_phase + u * TAU;
            let star = 1.0 + star_amp * (if si % 2 == 0 { 1.0 } else { -0.40 });
            let dir_r = (fr * a.cos() + fb * a.sin()).normalize_or(fr);
            let h_off = if ri == 2 && si % 2 == 0 { height * 0.10 } else { 0.0 };
            let p = base_pos + fu * (h + h_off) + dir_r * (rad * star);
            let n = (dir_r * 0.68 + fu * (0.40 + 0.35 * v)).normalize_or(fu);
            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: opaque_uv(u, v),
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, flutter_w * 0.4, r_ao],
            });
        }
    }
    for ri in 0..2u32 {
        let r0 = base_v + ri * stride;
        let r1 = r0 + stride;
        for si in 0..SIDES as u32 {
            idxs.extend_from_slice(&[r0 + si, r0 + si + 1, r1 + si + 1, r0 + si, r1 + si + 1, r1 + si]);
        }
    }

    // Central fuzzy pollen tuft or ultra-fine V-forked golden-amber curled stigma arms
    if has_fork_stigma {
        let f_dir = (fr * rot_phase.cos() + fb * rot_phase.sin()).normalize_or(fr);
        for &sgn in &[-1.0_f32, 1.0_f32] {
            let arm_pts = [
                (base_pos + fu * (height * 0.72), r_base * 0.24, mid_col, ao * 0.90),
                (
                    base_pos + fu * (height * 1.14) + f_dir * (sgn * r_top * 0.46),
                    r_base * 0.17,
                    top_col,
                    ao,
                ),
                (
                    base_pos + fu * (height * 1.22) + f_dir * (sgn * r_top * 0.92),
                    r_base * 0.10,
                    lerp_rgb(top_col, [1.0, 0.86, 0.20], 0.42),
                    1.0,
                ),
            ];
            emit_flower_tube(&arm_pts, 4, true, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);
        }
    } else {
        // Fine central pollen-dusted anther tip peeking out of the delicate floret mouth
        let p_idx = verts.len() as u32;
        let tip_c = lerp_rgb(mid_col, top_col, 0.76);
        verts.push(Vertex {
            pos: (base_pos + fu * (height * 1.10)).to_array(),
            normal: fu.to_array(),
            uv: opaque_uv(0.5, 0.5),
            color: [tip_c[0], tip_c[1], tip_c[2], 1.0],
            wind: [phase, wind_w, flutter_w * 0.4, ao.clamp(0.70, 1.0)],
        });
        let top_row = base_v + 2 * stride;
        for si in 0..SIDES as u32 {
            idxs.extend_from_slice(&[p_idx, top_row + si, top_row + si + 1]);
        }
    }
}

/// Silky high-resolution (`seg_u = 8, seg_v = 8`) *Phalaenopsis* moth-orchid sepal or
/// broad overlapping moth-wing petal with delicate campylodromous longitudinal veining,
/// pearlescent iridescent luminescence, warm creamy-white center glow, and luminous translucent
/// edge AO (`0.84..1.0`).
#[allow(clippy::too_many_arguments)]
fn emit_orchid_petal(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    wid: f32,
    cup: f32,
    recurve: f32,
    arch_mul: f32,
    ruffle_amp: f32,
    ruffle_phase: f32,
    claw_narrow: f32,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    smooth_n: Vec3,
    smooth_w: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEG_U: usize = 8;
    const SEG_V: usize = 8;
    const STRIDE: usize = SEG_U + 1;
    let base_v = verts.len() as u32;

    let mut grid_pos = [Vec3::ZERO; (SEG_V + 1) * STRIDE];
    let mut grid_col = [[1.0f32; 3]; (SEG_V + 1) * STRIDE];
    let mut grid_ao = [1.0f32; (SEG_V + 1) * STRIDE];
    let mut grid_v = [0.0f32; (SEG_V + 1) * STRIDE];

    let claw = claw_narrow.clamp(0.28, 0.68);
    for iv in 0..=SEG_V {
        let v = iv as f32 / SEG_V as f32;
        let swell = safe_pow((v * PI * 0.62).sin().max(0.0), 0.44);
        let w_prof = (claw + (1.0 - claw) * swell * (0.94 + 0.06 * (v * PI).sin().max(0.0))).clamp(claw, 1.0);
        let arch = v * (1.0 - v) * len * arch_mul - v * v * v * len * recurve;
        let row_col = lerp_rgb3(base_col, mid_col, tip_col, v, 0.34);

        for iu in 0..=SEG_U {
            let u = iu as f32 / SEG_U as f32;
            let cx = (u - 0.5) * 2.0; // -1..+1
            let x_off = cx * (wid * 0.5) * w_prof;
            let cup_z = (1.0 - (cx * PI * 0.5).cos()) * wid * cup * w_prof * 0.54;
            let edge_w = cx.abs() * safe_pow(v, 1.10);
            let ruf_z = (u * 1.75 * TAU + v * 3.1 + ruffle_phase).sin() * wid * ruffle_amp * edge_w;
            // Delicate campylodromous longitudinal orchid veins + velvety pearlescent center luminescence
            let vein_wave = 0.5 + 0.5 * (cx * 5.0 * PI + (v * PI).sin() * 0.4).cos();
            let vein_relief = wid * 0.0055 * (vein_wave - 0.5) * (v * PI).sin().max(0.0);
            let p = origin + along * (v * len) + side * x_off + up * (arch + cup_z + ruf_z + vein_relief);

            // Subtle creamy-warm central glow + pearlescent cool-ivory iridescent outer translucency
            let center_glow = (1.0 - cx * cx) * safe_pow((v * PI).sin().max(0.0), 0.75);
            let mut col = lerp_rgb(row_col, [0.99, 0.97, 0.98], center_glow * 0.30);
            let vein_tint = lerp_rgb(col, [0.94, 0.91, 0.96], (1.0 - vein_wave) * 0.14 * (1.0 - v * 0.35));
            // Luminous translucent pearl sheen near edges
            col = lerp_rgb(vein_tint, [1.0, 0.99, 1.0], safe_pow(cx.abs() * v, 1.35) * 0.22);
            let v_ao = (0.84 + 0.16 * (0.45 * safe_pow(v, 0.55) + 0.55 * cx.abs().max(v * 0.7))).clamp(0.84, 1.0);

            let idx = iv * STRIDE + iu;
            grid_pos[idx] = p;
            grid_col[idx] = clamp_rgb(col);
            grid_ao[idx] = v_ao;
            grid_v[idx] = v;
        }
    }

    for iv in 0..=SEG_V {
        for iu in 0..=SEG_U {
            let idx = iv * STRIDE + iu;
            let p_l = grid_pos[iv * STRIDE + iu.saturating_sub(1)];
            let p_r = grid_pos[iv * STRIDE + (iu + 1).min(SEG_U)];
            let p_b = grid_pos[iv.saturating_sub(1) * STRIDE + iu];
            let p_t = grid_pos[(iv + 1).min(SEG_V) * STRIDE + iu];
            let local_n = (p_t - p_b).cross(p_r - p_l).normalize_or(up);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            let col = grid_col[idx];
            verts.push(Vertex {
                pos: grid_pos[idx].to_array(),
                normal: n.to_array(),
                uv: [iu as f32 / SEG_U as f32, 1.0 - grid_v[idx]],
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (grid_v[idx] * flutter_w).clamp(0.0, 1.0), grid_ao[idx]],
            });
        }
    }

    let st_u32 = STRIDE as u32;
    for iv in 0..SEG_V as u32 {
        let r0 = base_v + iv * st_u32;
        let r1 = r0 + st_u32;
        for iu in 0..SEG_U as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
}

/// Sculpted fleshy rounded orchid labellum lobe (`SEG_U = 10, SEG_V = 10`) with plump cushion
/// cross-section, subtle medial nectar-guide keel, softly rolled pale translucent white-pink
/// margin rims (`[0.98, 0.72, 0.82]`), and rich warm mottled golden-yellow throat spotting
/// (`[0.96, 0.78, 0.18]`) blending organically into velvety crimson-rose mid-lobe (`[0.82, 0.08, 0.34]`).
#[allow(clippy::too_many_arguments)]
fn emit_orchid_lobe(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    wid: f32,
    cup: f32,
    recurve: f32,
    arch_mul: f32,
    flesh_puff: f32,
    speckle_str: f32,
    throat_gold: [f32; 3],
    mid_magenta: [f32; 3],
    blush_edge: [f32; 3],
    speckle_col: [f32; 3],
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEG_U: usize = 10;
    const SEG_V: usize = 10;
    const STRIDE: usize = SEG_U + 1;
    let base_v = verts.len() as u32;

    let mut grid_pos = [Vec3::ZERO; (SEG_V + 1) * STRIDE];
    let mut grid_col = [[1.0f32; 3]; (SEG_V + 1) * STRIDE];
    let mut grid_ao = [1.0f32; (SEG_V + 1) * STRIDE];
    let mut grid_v = [0.0f32; (SEG_V + 1) * STRIDE];

    for iv in 0..=SEG_V {
        let v = iv as f32 / SEG_V as f32;
        let w_prof = if v < 0.54 {
            let k = safe_div(v, 0.54);
            0.40 + 0.60 * safe_pow((k * PI * 0.5).sin().max(0.0), 0.60)
        } else {
            let k = safe_div(v - 0.54, 0.46).clamp(0.0, 1.0);
            (0.18 + 0.82 * safe_pow((1.0 - k * k).max(0.0), 0.48)).clamp(0.18, 1.0)
        };
        let arch = v * (1.0 - v) * len * arch_mul - safe_pow(v, 2.35) * len * recurve;
        let row_col = lerp_rgb3(throat_gold, mid_magenta, lerp_rgb(mid_magenta, blush_edge, 0.42), v, 0.44);
        let v_ao = (base_ao + (1.0 - base_ao) * safe_pow(v, 0.54)).clamp(0.68, 1.0);

        for iu in 0..=SEG_U {
            let u = iu as f32 / SEG_U as f32;
            let cx = (u - 0.5) * 2.0; // -1..+1
            let x_off = cx * (wid * 0.5) * w_prof;
            let cup_z = (1.0 - (cx * PI * 0.5).cos()) * wid * cup * w_prof * 0.46;
            let cushion = wid * flesh_puff * safe_pow((1.0 - cx * cx).max(0.0), 1.35) * (v * PI).sin().max(0.0);
            // Delicate central nectar-guide keel crest + soft organic ruffled lateral edge lip
            let keel = wid * 0.022 * safe_pow((1.0 - cx.abs() * 2.4).max(0.0), 2.0) * (v * PI).sin().max(0.0);
            let edge_curl = -wid * 0.052 * safe_pow(cx.abs(), 2.15) * safe_pow(v, 1.15);
            let margin_wave = wid * 0.015 * (v * 7.5 + cx * 3.0).sin() * safe_pow(cx.abs(), 1.8) * v;
            let apex_round_back = -len * 0.042 * safe_pow(v, 2.8) * (1.0 - cx * cx);
            let p = origin
                + along * (v * len + apex_round_back)
                + side * x_off
                + up * (arch + cup_z + cushion + keel + edge_curl + margin_wave);

            // Warm mottled golden-yellow throat -> velvety crimson-rose mid-lobe -> pale translucent white-pink rim
            let throat_reach = (1.0 - safe_div((v - 0.06).max(0.0), 0.52).min(1.0))
                * (0.42 + 0.58 * (1.0 - cx * cx * 0.65));
            let center_velvet = (1.0 - cx * cx) * safe_pow(safe_div((v - 0.24).max(0.0), 0.76), 0.85);
            let mut col = lerp_rgb(row_col, throat_gold, (throat_reach * 0.78).clamp(0.0, 0.88));
            col = lerp_rgb(col, scale_rgb(mid_magenta, 0.76), (center_velvet * 0.32).clamp(0.0, 0.36));

            if speckle_str > 1e-4 {
                // Organic mottled crimson-rose leopard spots & fine radiating tiger veins over golden throat
                let spot_zone = (1.0 - safe_div((v - 0.08).max(0.0), 0.62).min(1.0))
                    * (0.28 + 0.72 * (1.0 - cx.abs() * 0.85));
                let spots = 0.5
                    + 0.30 * (cx * 11.5 + v * 9.0).cos() * (v * 18.0 - cx * 7.5).sin()
                    + 0.20 * (cx * 17.0 - v * 13.0).sin();
                let vein_lines = safe_pow((0.5 + 0.5 * (cx * 9.0 * PI).cos()).max(0.0), 3.0) * (1.0 - v).max(0.0);
                let sp_w = ((safe_pow(spots.clamp(0.0, 1.0), 1.85) * 0.82 + vein_lines * 0.35)
                    * spot_zone
                    * speckle_str)
                    .clamp(0.0, 0.90);
                col = lerp_rgb(col, speckle_col, sp_w);
            }

            // Crisp pale translucent white-pink margin rim framing both lateral edges & rolled lower border
            let side_rim = safe_pow(safe_div((cx.abs() - 0.56).max(0.0), 0.44), 1.55) * (0.35 + 0.65 * safe_pow(v, 0.65));
            let tip_rim = safe_pow(safe_div((v - 0.82).max(0.0), 0.18), 1.65);
            let rim_w = (side_rim * 0.88 + tip_rim * 0.58).clamp(0.0, 0.92);
            col = lerp_rgb(col, blush_edge, rim_w);

            let col_mod = 0.95 + 0.08 * (0.4 + 0.6 * cx.abs()) * (0.45 + 0.55 * v);
            let rim_ao = (v_ao + 0.14 * rim_w).clamp(0.68, 1.0);
            let idx = iv * STRIDE + iu;
            grid_pos[idx] = p;
            grid_col[idx] = clamp_rgb(scale_rgb(col, col_mod));
            grid_ao[idx] = rim_ao;
            grid_v[idx] = v;
        }
    }

    for iv in 0..=SEG_V {
        for iu in 0..=SEG_U {
            let idx = iv * STRIDE + iu;
            let p_l = grid_pos[iv * STRIDE + iu.saturating_sub(1)];
            let p_r = grid_pos[iv * STRIDE + (iu + 1).min(SEG_U)];
            let p_b = grid_pos[iv.saturating_sub(1) * STRIDE + iu];
            let p_t = grid_pos[(iv + 1).min(SEG_V) * STRIDE + iu];
            let local_n = (p_t - p_b).cross(p_r - p_l).normalize_or(up);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            let col = grid_col[idx];
            verts.push(Vertex {
                pos: grid_pos[idx].to_array(),
                normal: n.to_array(),
                uv: opaque_uv(iu as f32 / SEG_U as f32, 1.0 - grid_v[idx]),
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (grid_v[idx] * flutter_w).clamp(0.0, 1.0), grid_ao[idx]],
            });
        }
    }

    let st_u32 = STRIDE as u32;
    for iv in 0..SEG_V as u32 {
        let r0 = base_v + iv * st_u32;
        let r1 = r0 + st_u32;
        for iu in 0..SEG_U as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
}

/// Anatomically sculpted hooded waxy cream-white *Phalaenopsis* column (`gynostemium`) arch
/// with pinkish lateral wings/ridges, recessed shaded stigmatic hollow underneath, and a delicate
/// sculpted pale-golden anther cap dome at the apex (ZERO sphere marble!).
#[allow(clippy::too_many_arguments)]
fn emit_orchid_column_hood(
    base: Vec3,
    face_dir: Vec3,
    f_right: Vec3,
    f_up: Vec3,
    s: f32,
    cream_col: [f32; 3],
    pink_ridge: [f32; 3],
    anther_gold: [f32; 3],
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEG_U: usize = 12;
    const SEG_V: usize = 8;
    const STRIDE: usize = SEG_U + 1;
    let base_v = verts.len() as u32;

    let mut pos_g = [Vec3::ZERO; (SEG_V + 1) * STRIDE];
    let mut col_g = [[1.0f32; 3]; (SEG_V + 1) * STRIDE];
    let mut ao_g = [1.0f32; (SEG_V + 1) * STRIDE];
    let mut fv_g = [0.0f32; (SEG_V + 1) * STRIDE];

    let col_len = s * 0.27;
    for iv in 0..=SEG_V {
        let v = iv as f32 / SEG_V as f32;
        let fwd_d = col_len * v;
        let arch_y = s * (0.025 + 0.046 * (v * PI * 0.85).sin() - 0.018 * safe_pow(v, 2.2));
        let w_arch = s * (0.056 + 0.028 * (v * PI).sin() - 0.026 * safe_pow(v, 2.4)).max(0.014);
        let h_arch = s * (0.048 + 0.020 * (v * PI).sin() - 0.018 * safe_pow(v, 2.6)).max(0.012);

        for iu in 0..=SEG_U {
            let u = iu as f32 / SEG_U as f32;
            let ang = (u - 0.5) * PI * 1.32;
            let ca = ang.cos();
            let sa = ang.sin();
            let ridge_bulge = 1.0 + 0.14 * safe_pow((sa.abs() - 0.55).max(0.0), 1.4) * (v * PI).sin();
            let x_off = w_arch * sa * ridge_bulge;
            let y_off = h_arch * ca;
            let visor = s * 0.028 * safe_pow(v, 2.2) * ca.max(0.0);

            let p = base + face_dir * (fwd_d + visor) + f_right * x_off + f_up * (arch_y + y_off);
            let wing_w = safe_pow(sa.abs(), 1.6) * (0.45 + 0.55 * (1.0 - v * 0.4));
            let base_blush = (1.0 - v).max(0.0) * 0.35;
            let mut col = lerp_rgb(cream_col, pink_ridge, (wing_w * 0.62 + base_blush * 0.45).clamp(0.0, 0.78));
            if v > 0.78 && ca > 0.15 {
                let cap_w = safe_div(v - 0.78, 0.22) * ca;
                col = lerp_rgb(col, anther_gold, (cap_w * 0.72).clamp(0.0, 0.85));
            }
            let under_sh = if ca < 0.0 { 0.76 } else { 1.0 };
            let ao = (base_ao * (0.76 + 0.24 * v) * under_sh).clamp(0.56, 1.0);

            let idx = iv * STRIDE + iu;
            pos_g[idx] = p;
            col_g[idx] = col;
            ao_g[idx] = ao;
            fv_g[idx] = v;
        }
    }

    for iv in 0..=SEG_V {
        for iu in 0..=SEG_U {
            let idx = iv * STRIDE + iu;
            let pl = pos_g[iv * STRIDE + iu.saturating_sub(1)];
            let pr = pos_g[iv * STRIDE + (iu + 1).min(SEG_U)];
            let pb = pos_g[iv.saturating_sub(1) * STRIDE + iu];
            let pt = pos_g[(iv + 1).min(SEG_V) * STRIDE + iu];
            let n = (pt - pb).cross(pr - pl).normalize_or(f_up);
            let c = col_g[idx];
            verts.push(Vertex {
                pos: pos_g[idx].to_array(),
                normal: n.to_array(),
                uv: opaque_uv(iu as f32 / SEG_U as f32, fv_g[idx]),
                color: [c[0], c[1], c[2], 1.0],
                wind: [phase, wind_w, (fv_g[idx] * flutter_w).clamp(0.0, 1.0), ao_g[idx]],
            });
        }
    }
    let st_u32 = STRIDE as u32;
    for iv in 0..SEG_V as u32 {
        let r0 = base_v + iv * st_u32;
        let r1 = r0 + st_u32;
        for iu in 0..SEG_U as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }

    // Sculpted pale-golden bilobed anther cap tucked neatly under the waxy cream visor tip
    let cap_pos = base + face_dir * (col_len * 0.96) + f_up * (s * 0.030);
    emit_flower_ellipsoid(
        cap_pos,
        (face_dir * 0.72 + f_up * 0.69).normalize_or(face_dir),
        f_right,
        f_up,
        s * 0.036,
        s * 0.028,
        s * 0.026,
        7,
        4,
        scale_rgb(anther_gold, 0.86),
        lerp_rgb(anther_gold, [1.0, 0.96, 0.74], 0.38),
        (base_ao * 0.96).clamp(0.75, 1.0),
        phase,
        wind_w,
        flutter_w,
        verts,
        idxs,
    );
}

/// Sculpted ovate-pointed *Narcissus* Daffodil tepal (`SEG_U = 8, SEG_V = 8`) with delicate
/// pointed acuminate tip, subtle delicate longitudinal vein micro-undulation & midrib pleat,
/// luminous backlit AO, and micro-veined opaque UVs.
#[allow(clippy::too_many_arguments)]
fn emit_daffodil_tepal(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    wid: f32,
    cup: f32,
    recurve: f32,
    arch_mul: f32,
    twist_rad: f32,
    wave_phase: f32,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEG_U: usize = 8;
    const SEG_V: usize = 8;
    const STRIDE: usize = SEG_U + 1;
    let base_v = verts.len() as u32;

    let mut grid_pos = [Vec3::ZERO; (SEG_V + 1) * STRIDE];
    let mut grid_col = [[1.0f32; 3]; (SEG_V + 1) * STRIDE];
    let mut grid_ao = [1.0f32; (SEG_V + 1) * STRIDE];
    let mut grid_v = [0.0f32; (SEG_V + 1) * STRIDE];

    const V_STOPS: [f32; SEG_V + 1] = [0.0, 0.11, 0.24, 0.38, 0.52, 0.66, 0.80, 0.91, 1.0];

    for (iv, &v) in V_STOPS.iter().enumerate() {
        let sin_v = (v * PI).sin().max(0.0);
        // Classic Narcissus broad ovate belly narrowing gracefully into a delicate pointed mucronate apex!
        let w_prof = if v < 0.48 {
            let k = safe_div(v, 0.48);
            (0.32 + 0.68 * safe_pow((k * PI * 0.5).sin().max(0.0), 0.56)).clamp(0.30, 1.0)
        } else {
            let k = safe_div(v - 0.48, 0.52).clamp(0.0, 1.0);
            (0.042 + 0.958 * safe_pow((1.0 - safe_pow(k, 1.65)).max(0.0), 0.72)).clamp(0.042, 1.0)
        };
        let tw = twist_rad * safe_pow(v, 1.15);
        let loc_side = (side * tw.cos() + up * tw.sin()).normalize_or(side);
        let loc_up = along.cross(loc_side).normalize_or(up);
        let arch = v * (1.0 - v) * len * arch_mul - safe_pow(v, 2.55) * len * recurve;
        let row_col = lerp_rgb3(base_col, mid_col, tip_col, v, 0.48);
        let v_ao = (base_ao + (1.0 - base_ao) * safe_pow(v, 0.46)).clamp(0.86, 1.0);

        for iu in 0..=SEG_U {
            let u = iu as f32 / SEG_U as f32;
            let cx = (u - 0.5) * 2.0;
            let x_off = cx * (wid * 0.5) * w_prof;
            let cup_z = (1.0 - (cx * PI * 0.5).cos()) * wid * cup * w_prof * 0.40;
            // Subtle crisp longitudinal midrib pleat + delicate parallel satin vein micro-undulation
            let midrib_d = (1.0 - cx.abs()).max(0.0);
            let midrib = -wid * 0.038 * safe_pow(midrib_d, 2.3) * sin_v;
            let vein_osc = (cx * 4.0 * PI).cos();
            let vein_micro = wid * 0.0052 * vein_osc * (1.0 - cx * cx * 0.35) * sin_v;
            let wave = wid * 0.015 * (cx * PI + v * 2.6 + wave_phase).sin() * cx.abs() * v;
            let p = origin
                + along * (v * len)
                + loc_side * x_off
                + loc_up * (arch + cup_z + midrib + vein_micro + wave);
            let midrib_sh = 1.0 - 0.024 * safe_pow(midrib_d, 3.0) * sin_v + 0.014 * vein_osc * sin_v;
            let col_mod = (0.98 + 0.03 * (1.0 - cx * cx * 0.30)) * midrib_sh;
            let idx = iv * STRIDE + iu;
            grid_pos[idx] = p;
            grid_col[idx] = clamp_rgb(scale_rgb(row_col, col_mod));
            grid_ao[idx] = v_ao;
            grid_v[idx] = v;
        }
    }

    for iv in 0..=SEG_V {
        for iu in 0..=SEG_U {
            let idx = iv * STRIDE + iu;
            let p_l = grid_pos[iv * STRIDE + iu.saturating_sub(1)];
            let p_r = grid_pos[iv * STRIDE + (iu + 1).min(SEG_U)];
            let p_b = grid_pos[iv.saturating_sub(1) * STRIDE + iu];
            let p_t = grid_pos[(iv + 1).min(SEG_V) * STRIDE + iu];
            let local_n = (p_t - p_b).cross(p_r - p_l).normalize_or(up);
            let n = local_n.lerp(smooth_n, smooth_w).normalize_or(local_n);
            let col = grid_col[idx];
            verts.push(Vertex {
                pos: grid_pos[idx].to_array(),
                normal: n.to_array(),
                uv: veined_opaque_uv(iu as f32 / SEG_U as f32, grid_v[idx]),
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (grid_v[idx] * flutter_w).clamp(0.0, 1.0), grid_ao[idx]],
            });
        }
    }

    let st_u32 = STRIDE as u32;
    for iv in 0..SEG_V as u32 {
        let r0 = base_v + iv * st_u32;
        let r1 = r0 + st_u32;
        for iu in 0..SEG_U as u32 {
            let a = r0 + iu;
            let b = a + 1;
            let c = r1 + iu + 1;
            let d = r1 + iu;
            idxs.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
}

/// Compact 3D opaque ellipsoid/bud/anther/seed bump for 3D flowers (maps UVs inside opaque core).
#[allow(clippy::too_many_arguments)]
fn emit_flower_ellipsoid(
    center: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    rx: f32,
    ry: f32,
    rz: f32,
    sides: usize,
    segs: usize,
    bot_col: [f32; 3],
    top_col: [f32; 3],
    ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let sides = sides.max(4);
    let segs = segs.max(3);
    // Guarantee right x up = +fwd_rh so triangle winding is ALWAYS outward CCW
    let fwd_rh = if right.cross(up).dot(fwd) < 0.0 { -fwd } else { fwd };
    let base_v = verts.len() as u32;
    let stride = (sides + 1) as u32;
    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        let phi = v * PI; // 0 = +up, PI = -up
        let sp = phi.sin();
        let cp = phi.cos();
        let h01 = (0.5 + 0.5 * cp).clamp(0.0, 1.0);
        let col = lerp_rgb(bot_col, top_col, h01);
        let v_ao = (ao * (0.72 + 0.28 * h01)).clamp(0.32, 1.0);
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let th = u * TAU;
            let ct = th.cos();
            let st = th.sin();
            let p = center + right * (rx * sp * ct) + up * (ry * cp) + fwd_rh * (rz * sp * st);
            let n = (right * (sp * ct / rx.max(1e-5))
                + up * (cp / ry.max(1e-5))
                + fwd_rh * (sp * st / rz.max(1e-5)))
            .normalize_or(up);
            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: opaque_uv(u, v),
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, flutter_w * 0.4, v_ao],
            });
        }
    }
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = base_v + iy * stride + ix;
            idxs.extend_from_slice(&[a, a + 1, a + stride + 1, a, a + stride + 1, a + stride]);
        }
    }
}

/// Swept 3D opaque floral tube (staminal columns, filaments, spadices, capsules) with optional end cap.
#[allow(clippy::too_many_arguments)]
fn emit_flower_tube(
    pts: &[(Vec3, f32, [f32; 3], f32)],
    sides: usize,
    cap_top: bool,
    ruffle_amp: f32,
    ruffle_freq: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    if pts.len() < 2 {
        return;
    }
    let sides = sides.max(4);
    let stride = (sides + 1) as u32;
    let base_v = verts.len() as u32;
    let n_rings = pts.len();
    let mut prev_n = Vec3::X;

    for (ri, &(pos, rad, col, ao)) in pts.iter().enumerate() {
        let t = ri as f32 / (n_rings - 1).max(1) as f32;
        let tang = if ri + 1 < n_rings {
            (pts[ri + 1].0 - pos).normalize_or(Vec3::Y)
        } else {
            (pos - pts[ri - 1].0).normalize_or(Vec3::Y)
        };
        let (tt, nn, bb) = safe_frame(tang, prev_n);
        prev_n = nn;
        let rim_w = safe_pow(t, 2.0);
        for si in 0..=sides {
            let u = si as f32 / sides as f32;
            let a = u * TAU;
            let wave = if ruffle_amp.abs() > 1e-5 {
                (a * ruffle_freq).sin() * ruffle_amp * rim_w
            } else {
                0.0
            };
            let r_eff = (rad * (1.0 + wave)).max(1e-4);
            let axial_wave = if ruffle_amp.abs() > 1e-5 {
                (a * ruffle_freq).cos() * rad * ruffle_amp * 0.45 * rim_w
            } else {
                0.0
            };
            let dir_r = (nn * a.cos() + bb * a.sin()).normalize_or(nn);
            let p = pos + dir_r * r_eff + tt * axial_wave;
            verts.push(Vertex {
                pos: p.to_array(),
                normal: dir_r.to_array(),
                uv: opaque_uv(u, t),
                color: [col[0], col[1], col[2], 1.0],
                wind: [phase, wind_w, (t * flutter_w).clamp(0.0, 1.0), ao.clamp(0.32, 1.0)],
            });
        }
    }

    for ri in 0..(n_rings - 1) as u32 {
        let r0 = base_v + ri * stride;
        let r1 = r0 + stride;
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[r0 + si, r0 + si + 1, r1 + si + 1, r0 + si, r1 + si + 1, r1 + si]);
        }
    }

    if cap_top {
        let last = pts[n_rings - 1];
        let tang = (last.0 - pts[n_rings - 2].0).normalize_or(Vec3::Y);
        let tip_idx = verts.len() as u32;
        verts.push(Vertex {
            pos: (last.0 + tang * (last.1 * 0.65)).to_array(),
            normal: tang.to_array(),
            uv: [0.5, 0.5],
            color: [last.2[0], last.2[1], last.2[2], 1.0],
            wind: [phase, wind_w, flutter_w, last.3.clamp(0.32, 1.0)],
        });
        let last_row = base_v + (n_rings - 1) as u32 * stride;
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[tip_idx, last_row + si, last_row + si + 1]);
        }
    }
}

/// Slender curved stamen filament topped with a plump pollen anther.
#[allow(clippy::too_many_arguments)]
fn emit_stamen(
    base: Vec3,
    dir: Vec3,
    curve_out: Vec3,
    len: f32,
    fil_rad: f32,
    anther_r: f32,
    fil_col: [f32; 3],
    anther_col: [f32; 3],
    ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let p0 = base;
    let p1 = base + dir * (len * 0.52) + curve_out * (len * 0.10);
    let p2 = base + dir * len + curve_out * (len * 0.24);
    let pts = [
        (p0, fil_rad, scale_rgb(fil_col, 0.80), ao * 0.78),
        (p1, fil_rad * 0.85, fil_col, ao * 0.90),
        (p2, fil_rad * 0.70, fil_col, ao),
    ];
    emit_flower_tube(&pts, 4, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);
    let tip_dir = (p2 - p1).normalize_or(dir);
    let (au, ar, af) = safe_frame(tip_dir, curve_out);
    emit_flower_ellipsoid(
        p2 + tip_dir * (anther_r * 0.55),
        au,
        ar,
        af,
        anther_r * 0.72,
        anther_r * 1.45,
        anther_r * 0.58,
        5,
        3,
        scale_rgb(anther_col, 0.78),
        anther_col,
        ao,
        phase,
        wind_w,
        flutter_w,
        verts,
        idxs,
    );
}

// ============================================================================
// PART 1: 10 New 3D Flower Styles + 5 Photorealistic Hero Flower Upgrades
// ============================================================================

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_extra_flower_3d(
    origin: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    size: f32,
    style: FlowerStyle,
    _petal_count: u32,
    petal_color: [f32; 3],
    core_color: [f32; 3],
    smooth_n: Vec3,
    smooth_w: f32,
    base_ao: f32,
    phase: f32,
    wind_w: f32,
    flutter_w: f32,
    rng: &mut Rng,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) -> bool {
    let s = (size * 0.54).clamp(0.020, 0.75);
    let rot0 = rng.f32() * TAU;
    let deep_col = scale_rgb(petal_color, 0.58);
    let bright_col = lerp_rgb(petal_color, [1.0, 0.98, 0.95], 0.26);

    match style {
        // --------------------------------------------------------------------
        // 1. DAHLIA: 5 Fibonacci golden-angle tiers (~48 tubular cupped petals)
        // --------------------------------------------------------------------
        FlowerStyle::Dahlia => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.34, s * 0.18, phase, wind_w, verts, idxs);
            // 6 reflexed green involucral calyx bracts framing underside
            for k in 0..6 {
                let a = rot0 + (k as f32 / 6.0) * TAU;
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, -0.32);
                emit_sculpted_petal(
                    origin + rad * (s * 0.20) - up * (s * 0.04),
                    p_along, tang, p_up,
                    s * 0.44, s * 0.20, 0.18, 0.28, 0.10, 0.0, 0.0, 0.0, 0.52, true, 2, 2,
                    [0.18, 0.38, 0.14], [0.24, 0.48, 0.18], [0.30, 0.54, 0.20], 0.5,
                    smooth_n, smooth_w * 0.5, base_ao * 0.62, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // Tight budded velvety inner core
            let heart_col = scale_rgb(petal_color, 0.32);
            emit_flower_ellipsoid(
                origin + up * (s * 0.24), up, right, fwd,
                s * 0.14, s * 0.13, s * 0.14, 7, 4,
                heart_col, lerp_rgb(heart_col, core_color, 0.35),
                base_ao * 0.52, phase, wind_w, flutter_w, verts, idxs,
            );
            // 5 golden-angle Fibonacci tiers (6 + 8 + 10 + 11 + 13 = 48 petals)
            let tiers: [(usize, f32, f32, f32, f32, f32, f32, f32, f32); 5] = [
                // (count, elev, len_m, wid_m, cup, recurve, r_off, y_off, ao_m)
                (6,  1.34, 0.34, 0.24, 0.88, -0.30, 0.06, 0.20, 0.54),
                (8,  1.06, 0.48, 0.28, 0.80, -0.18, 0.10, 0.16, 0.66),
                (10, 0.74, 0.64, 0.32, 0.70, -0.04, 0.15, 0.12, 0.78),
                (11, 0.40, 0.80, 0.35, 0.58,  0.10, 0.19, 0.07, 0.90),
                (13, 0.08, 0.92, 0.37, 0.46,  0.22, 0.23, 0.02, 0.98),
            ];
            let mut global_idx = 0usize;
            for (ti, &(cnt, elev, lm, wm, cup, rec, roff, yoff, aom)) in tiers.iter().enumerate() {
                let tf = ti as f32 / 4.0;
                let tb = lerp_rgb(heart_col, deep_col, tf * 0.75);
                let tm = lerp_rgb(deep_col, petal_color, 0.35 + tf * 0.65);
                let tt = lerp_rgb(petal_color, bright_col, 0.22 + tf * 0.45);
                for _ in 0..cnt {
                    let a = rot0 + global_idx as f32 * GOLDEN_ANGLE + rng.signed() * 0.03;
                    global_idx += 1;
                    let el = elev + rng.signed() * 0.05;
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, el);
                    emit_sculpted_petal(
                        origin + rad * (s * roff) + up * (s * yoff),
                        p_along, tang, p_up,
                        s * lm * rng.range(0.95, 1.05), s * wm,
                        cup, rec, 0.20, 0.0, 0.0, 0.0, 0.38, true, 2, 3,
                        tb, tm, tt, 0.45,
                        smooth_n, smooth_w * 0.55, base_ao * aom, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            true
        }

        // --------------------------------------------------------------------
        // 2. DAFFODIL (Hero Upgrade): Bent forward-nodding pedicel + swollen ovary (`0.26*s` forward
        //    offset + perianth tube) wrapped at the elbow by a prominent crinkled tan-brown papery
        //    spathe (`12 x 7`) so NO vertical scape can EVER clip a tepal! High-res `64 x 14` dual-wall
        //    luminous sunlit golden-yellow corona trumpet with delicate double-frequency ruffled rim +
        //    2 clearly distinct alternating whorls of 3 pointed creamy-lemon tepals (`6 x 7`)!
        // --------------------------------------------------------------------
        FlowerStyle::Daffodil => {
            // Establish clean horizontal-outward, gently nodding coordinate frame away from vertical scape
            let raw_h = Vec3::new(up.x, 0.0, up.z);
            let face_horiz = if raw_h.length_squared() > 1e-4 {
                raw_h.normalize()
            } else {
                Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::Z)
            };
            let face_dir = (face_horiz * 0.975 - Vec3::Y * 0.22).normalize_or(face_horiz);
            let f_right = Vec3::Y.cross(face_dir).normalize_or(right);
            let f_up = face_dir.cross(f_right).normalize_or(Vec3::Y);

            // Bent forward-nodding curved green pedicel neck + swollen green inferior ovary (`0.26 * s`
            // forward offset) + slender perianth tube placing bloom strictly IN FRONT of the vertical scape!
            let p_scape_join = origin - Vec3::Y * (s * 0.09);
            let p_elbow = origin + Vec3::Y * (s * 0.045) + face_horiz * (s * 0.045);
            let p_ped_mid = origin + Vec3::Y * (s * 0.055) + face_horiz * (s * 0.145);
            let p_ovary = origin + Vec3::Y * (s * 0.025) + face_horiz * (s * 0.260);
            let p_tube_end = origin - Vec3::Y * (s * 0.008) + face_horiz * (s * 0.375);
            let bloom_origin = origin - Vec3::Y * (s * 0.015) + face_horiz * (s * 0.395);

            let ovary_pts = [
                (p_scape_join, s * 0.068, [0.18, 0.38, 0.16], base_ao * 0.70),
                (p_elbow,      s * 0.064, [0.20, 0.42, 0.17], base_ao * 0.78),
                (p_ped_mid,    s * 0.058, [0.22, 0.45, 0.17], base_ao * 0.84),
                (p_ovary,      s * 0.138, [0.24, 0.49, 0.16], base_ao * 0.88),
                (p_tube_end,   s * 0.106, [0.46, 0.62, 0.24], base_ao * 0.90),
                (bloom_origin, s * 0.118, [0.76, 0.82, 0.38], base_ao * 0.90),
            ];
            emit_flower_tube(&ovary_pts, 12, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);

            // Slender, closely wrapped, paper-thin translucent tan-brown papery spathe sheath (`14 x 8`)
            // hugging cleanly along the upper pedicel & ovary neck (ZERO thick chunky clay beak!)
            {
                const SP_U: usize = 14;
                const SP_V: usize = 8;
                const SP_STRIDE: usize = SP_U + 1;
                let mut sp_pos = [Vec3::ZERO; (SP_V + 1) * SP_STRIDE];
                let mut sp_col = [[1.0f32; 3]; (SP_V + 1) * SP_STRIDE];
                let mut sp_ao = [1.0f32; (SP_V + 1) * SP_STRIDE];
                let sp_base_c = [0.72, 0.56, 0.36];
                let sp_mid_c = [0.79, 0.64, 0.43];
                let sp_tip_c = [0.84, 0.70, 0.48];
                let sp_side = f_right;

                for iv in 0..=SP_V {
                    let v = iv as f32 / SP_V as f32; // 0 = clasping elbow base -> 1 = paper-thin point along upper ovary neck
                    // Follows the pedicel-to-ovary spine smoothly and tightly!
                    let (spine_p, axis_dir) = if v < 0.38 {
                        let k = safe_div(v, 0.38);
                        let p = (p_scape_join + Vec3::Y * (s * 0.03)).lerp(p_elbow, k);
                        (p, (p_elbow - p_scape_join).normalize_or(Vec3::Y))
                    } else if v < 0.74 {
                        let k = safe_div(v - 0.38, 0.36);
                        let p = p_elbow.lerp(p_ped_mid, k);
                        (p, (p_ped_mid - p_elbow).normalize_or(face_horiz))
                    } else {
                        let k = safe_div(v - 0.74, 0.26).clamp(0.0, 1.0);
                        let p = p_ped_mid.lerp(p_ovary + Vec3::Y * (s * 0.055), k);
                        (p, (p_ovary - p_ped_mid).normalize_or(face_dir))
                    };
                    let sp_up = axis_dir.cross(sp_side).normalize_or(Vec3::Y);
                    // Tight wrap around lower bend (~2.0 rad) tapering smoothly to a narrow papery lance along upper neck
                    let half_span = (2.05 * (1.0 - 0.90 * safe_pow(v, 1.15))).max(0.08);
                    let r_hug = s * (0.070 + 0.008 * (v * PI).sin() + 0.056 * safe_pow(safe_div((v - 0.65).max(0.0), 0.35), 1.4));
                    let row_c = lerp_rgb3(sp_base_c, sp_mid_c, sp_tip_c, v, 0.50);
                    let row_ao = (0.82 + 0.16 * v).clamp(0.80, 0.98);

                    for iu in 0..=SP_U {
                        let u = iu as f32 / SP_U as f32;
                        let cx = (u - 0.5) * 2.0; // -1..+1
                        let th = cx * half_span;
                        // Subtle smooth papery wrinkle (oversampled on 14 segments, ZERO lumpy clay!)
                        let crinkle = s
                            * 0.0038
                            * ((u * 4.0 * PI + v * 5.0 + rot0).sin()
                                + 0.45 * (u * 6.0 * PI - v * 4.0).cos())
                            * safe_pow(v, 0.80);
                        let r_eff = (r_hug + crinkle).max(s * 0.062);
                        let arch_off = sp_up * (r_eff * th.cos()) + sp_side * (r_eff * th.sin());
                        let idx = iv * SP_STRIDE + iu;
                        sp_pos[idx] = spine_p + arch_off;
                        let vein_stria = 0.94 + 0.08 * (0.5 + 0.5 * (u * 8.0 * PI).cos());
                        sp_col[idx] = clamp_rgb(scale_rgb(row_c, vein_stria));
                        sp_ao[idx] = row_ao;
                    }
                }
                // Paper-thin translucent dual-sided sheath (±0.0008*s separation)
                for side_pass in 0..2 {
                    let flip = side_pass == 1;
                    let sp_base_v = verts.len() as u32;
                    for iv in 0..=SP_V {
                        for iu in 0..=SP_U {
                            let idx = iv * SP_STRIDE + iu;
                            let pl = sp_pos[iv * SP_STRIDE + iu.saturating_sub(1)];
                            let pr = sp_pos[iv * SP_STRIDE + (iu + 1).min(SP_U)];
                            let pb = sp_pos[iv.saturating_sub(1) * SP_STRIDE + iu];
                            let pt = sp_pos[(iv + 1).min(SP_V) * SP_STRIDE + iu];
                            let n_raw = (pr - pl).cross(pt - pb).normalize_or(Vec3::Y);
                            let n = if flip { -n_raw } else { n_raw };
                            let p = sp_pos[idx] + n_raw * (if flip { -s * 0.0008 } else { s * 0.0008 });
                            let c = if flip { scale_rgb(sp_col[idx], 0.90) } else { sp_col[idx] };
                            verts.push(Vertex {
                                pos: p.to_array(),
                                normal: n.to_array(),
                                uv: opaque_uv(iu as f32 / SP_U as f32, iv as f32 / SP_V as f32),
                                color: [c[0], c[1], c[2], 1.0],
                                wind: [phase, wind_w, (iv as f32 / SP_V as f32 * flutter_w * 0.45).clamp(0.0, 1.0), sp_ao[idx]],
                            });
                        }
                    }
                    let st_u32 = SP_STRIDE as u32;
                    for iv in 0..SP_V as u32 {
                        let r0 = sp_base_v + iv * st_u32;
                        let r1 = r0 + st_u32;
                        for iu in 0..SP_U as u32 {
                            if flip {
                                idxs.extend_from_slice(&[r0 + iu, r1 + iu + 1, r0 + iu + 1, r0 + iu, r1 + iu, r1 + iu + 1]);
                            } else {
                                idxs.extend_from_slice(&[r0 + iu, r0 + iu + 1, r1 + iu + 1, r0 + iu, r1 + iu + 1, r1 + iu]);
                            }
                        }
                    }
                }
            }

            // 2 clearly distinct alternating tepal whorls (3 outer slightly broader + 3 inner overlapping,
            // `seg_u = 8, seg_v = 8`) in luminous pale creamy-lemon `[0.99, 0.97, 0.74]` -> `[1.0, 0.99, 0.84]`
            // with delicate pointed tips & longitudinal satin vein micro-undulation!
            let tepal_base = lerp_rgb([0.99, 0.97, 0.74], petal_color, 0.08);
            let tepal_mid = lerp_rgb([0.995, 0.98, 0.79], petal_color, 0.06);
            let tepal_tip = [1.0, 0.99, 0.84];
            for whorl in 0..2 {
                // Whorl 0 = 3 outer broader tepals behind; Whorl 1 = 3 inner slightly narrower overlapping in front!
                let elev_b = if whorl == 0 { 0.12_f32 } else { 0.25_f32 };
                let lm_b = if whorl == 0 { 1.08_f32 } else { 1.00_f32 };
                let wm_b = if whorl == 0 { 0.80_f32 } else { 0.70_f32 };
                let rec_b = if whorl == 0 { 0.12_f32 } else { 0.09_f32 };
                let fwd_z = if whorl == 0 { -0.012_f32 } else { 0.026_f32 };
                for k in 0..3 {
                    let a = rot0 + (k as f32 / 3.0) * TAU + whorl as f32 * (PI / 3.0) + rng.signed() * 0.035;
                    let elev = elev_b + rng.signed() * 0.04;
                    let (rad, tang, p_along, p_up) = petal_frame(f_right, f_up, face_dir, a, elev);
                    let twist = rng.range(0.06, 0.13) * if (k + whorl) % 2 == 0 { 1.0 } else { -1.0 };
                    let lum = rng.range(0.98, 1.02);
                    emit_daffodil_tepal(
                        bloom_origin + rad * (s * (0.098 - whorl as f32 * 0.012)) + face_dir * (s * fwd_z),
                        p_along, tang, p_up,
                        s * lm_b * rng.range(0.96, 1.04),
                        s * wm_b * rng.range(0.96, 1.04),
                        0.18 + whorl as f32 * 0.06,
                        rec_b + rng.signed() * 0.03,
                        0.16,
                        twist,
                        (whorl * 3 + k) as f32 * 1.45,
                        scale_rgb(tepal_base, lum),
                        scale_rgb(tepal_mid, lum),
                        scale_rgb(tepal_tip, lum),
                        face_dir, smooth_w * 0.30, (0.86 + whorl as f32 * 0.05).clamp(0.86, 1.0),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }

            // High-res `64 x 14` dual-walled backlit luminous golden-yellow fluted corona trumpet
            // with silky, smooth, gently undulating finely-ruffled bell flare (amplitude <= 0.028 * s,
            // oversampled 6x & 12x harmonics on 64 segments so ZERO polygonal zig-zags occur!)
            let corona_throat = [1.0, 0.80, 0.04];
            let corona_body = [1.0, 0.90, 0.10];
            let corona_rim = [1.0, 0.74, 0.03];
            let t_sides = 64usize;
            let t_segs = 14usize;
            let t_stride = t_sides + 1;
            let mut t_pos_out = vec![Vec3::ZERO; (t_segs + 1) * t_stride];
            let mut t_pos_in = vec![Vec3::ZERO; (t_segs + 1) * t_stride];
            let mut t_col = vec![[1.0f32; 3]; (t_segs + 1) * t_stride];
            let mut t_ao = vec![1.0f32; (t_segs + 1) * t_stride];
            let mut t_v_arr = vec![0.0f32; (t_segs + 1) * t_stride];
            let ruff_seed = rot0 * 1.37;
            let sunlit_bias = (face_dir * 0.58 + Vec3::Y * 0.81).normalize_or(Vec3::Y);

            for iv in 0..=t_segs {
                let v = iv as f32 / t_segs as f32;
                let rim_w = safe_pow(safe_div((v - 0.62).max(0.0), 0.38), 1.65);
                let flute_env = 0.22 + 0.78 * safe_pow(v, 0.65);
                let lip_curl_t = safe_div((v - 0.72).max(0.0), 0.28).clamp(0.0, 1.0);
                let r_base = s * (0.132 + 0.118 * v + 0.138 * safe_pow(v, 2.3) + 0.088 * lip_curl_t * lip_curl_t);
                let wall_t = s * (0.0046 * (1.0 - 0.55 * v) + 0.0014);
                let row_col = lerp_rgb3(corona_throat, corona_body, corona_rim, v, 0.62);
                // High backlit translucent AO (`0.88..1.0`) so corona glows pure bright daffodil yellow-gold!
                let row_ao = (0.88 + 0.12 * safe_pow(v, 0.48)).clamp(0.88, 1.0);

                for ix in 0..=t_sides {
                    let u = if ix == t_sides { 0.0 } else { ix as f32 / t_sides as f32 };
                    let theta = rot0 + u * TAU;
                    // Smooth silky longitudinal fluting (12x & 6x cleanly oversampled across 64 sides)
                    let flute_wave = 0.62 * (theta * 12.0).sin() + 0.38 * (theta * 6.0 + 0.4).cos();
                    let flute = 1.0 + 0.018 * flute_wave * flute_env;
                    // Silky gently undulating finely-ruffled bell flare (small smooth harmonics, ZERO zig-zag!)
                    let ruff_rad_off = s
                        * (0.015 * (theta * 6.0 + ruff_seed).cos()
                            + 0.009 * (theta * 12.0 - ruff_seed * 0.7).sin()
                            + 0.004 * (theta * 10.0 + 0.5).cos())
                        * rim_w;
                    let r_eff = (r_base * flute + ruff_rad_off).max(1e-4);
                    let r_in_eff = (r_eff - wall_t).max(1e-4);
                    let h_wave = s
                        * (0.014 * (theta * 6.0 + ruff_seed + 0.5).sin()
                            + 0.008 * (theta * 12.0 - ruff_seed).cos())
                        * rim_w;
                    let lip_roll = -s * 0.018 * safe_pow(lip_curl_t, 2.2);
                    let h_eff = s * (0.02 + 0.68 * v) + h_wave + lip_roll;
                    let rad = f_right * theta.cos() + f_up * theta.sin();
                    let pleat_sh = 0.97 + 0.04 * (0.5 + 0.5 * (theta * 12.0).sin());
                    let idx = iv * t_stride + ix;
                    t_pos_out[idx] = bloom_origin + rad * r_eff + face_dir * h_eff;
                    t_pos_in[idx] = bloom_origin + rad * r_in_eff + face_dir * h_eff;
                    t_col[idx] = clamp_rgb(scale_rgb(row_col, pleat_sh));
                    t_ao[idx] = (row_ao * (0.98 + 0.02 * (0.5 + 0.5 * (theta * 12.0).sin()))).clamp(0.88, 1.0);
                    t_v_arr[idx] = v;
                }
            }

            // Emit BOTH outer wall (outward normals) AND inner wall (inward backlit translucent normals)
            let t_out_base = verts.len() as u32;
            for iv in 0..=t_segs {
                let v = iv as f32 / t_segs as f32;
                for ix in 0..=t_sides {
                    let u = ix as f32 / t_sides as f32;
                    let idx = iv * t_stride + ix;
                    let ix_l = if ix == 0 { t_sides - 1 } else { ix - 1 };
                    let ix_r = if ix >= t_sides { 1 } else { ix + 1 };
                    let du = t_pos_out[iv * t_stride + ix_r] - t_pos_out[iv * t_stride + ix_l];
                    let dv = t_pos_out[(iv + 1).min(t_segs) * t_stride + ix]
                        - t_pos_out[iv.saturating_sub(1) * t_stride + ix];
                    let theta = rot0 + u * TAU;
                    let rad = (f_right * theta.cos() + f_up * theta.sin()).normalize_or(f_right);
                    let n_raw = du.cross(dv).normalize_or(rad);
                    let n = n_raw.lerp(sunlit_bias, 0.22).normalize_or(n_raw);
                    let c = t_col[idx];
                    verts.push(Vertex {
                        pos: t_pos_out[idx].to_array(),
                        normal: n.to_array(),
                        uv: opaque_uv(u, v),
                        color: [c[0], c[1], c[2], 1.0],
                        wind: [phase, wind_w, (t_v_arr[idx] * flutter_w).clamp(0.0, 1.0), t_ao[idx]],
                    });
                }
            }
            let t_st_u32 = t_stride as u32;
            for iv in 0..t_segs as u32 {
                let r0 = t_out_base + iv * t_st_u32;
                let r1 = r0 + t_st_u32;
                for ix in 0..t_sides as u32 {
                    idxs.extend_from_slice(&[r0 + ix, r0 + ix + 1, r1 + ix + 1, r0 + ix, r1 + ix + 1, r1 + ix]);
                }
            }

            let t_in_base = verts.len() as u32;
            for iv in 0..=t_segs {
                let v = iv as f32 / t_segs as f32;
                for ix in 0..=t_sides {
                    let u = ix as f32 / t_sides as f32;
                    let idx = iv * t_stride + ix;
                    let ix_l = if ix == 0 { t_sides - 1 } else { ix - 1 };
                    let ix_r = if ix >= t_sides { 1 } else { ix + 1 };
                    let du = t_pos_in[iv * t_stride + ix_r] - t_pos_in[iv * t_stride + ix_l];
                    let dv = t_pos_in[(iv + 1).min(t_segs) * t_stride + ix]
                        - t_pos_in[iv.saturating_sub(1) * t_stride + ix];
                    let theta = rot0 + u * TAU;
                    let rad = (f_right * theta.cos() + f_up * theta.sin()).normalize_or(f_right);
                    let n_in_raw = dv.cross(du).normalize_or(-rad);
                    // Sunlit backlit translucent scatter inside golden trumpet throat so interior glows pure gold!
                    let n = n_in_raw.lerp(sunlit_bias, 0.34).normalize_or(n_in_raw);
                    let c = clamp_rgb(lerp_rgb(t_col[idx], [1.0, 0.93, 0.18], 0.16 * (1.0 - v * 0.4)));
                    verts.push(Vertex {
                        pos: t_pos_in[idx].to_array(),
                        normal: n.to_array(),
                        uv: opaque_uv(u, v),
                        color: [c[0], c[1], c[2], 1.0],
                        wind: [phase, wind_w, (t_v_arr[idx] * flutter_w).clamp(0.0, 1.0), t_ao[idx]],
                    });
                }
            }
            for iv in 0..t_segs as u32 {
                let r0 = t_in_base + iv * t_st_u32;
                let r1 = r0 + t_st_u32;
                for ix in 0..t_sides as u32 {
                    idxs.extend_from_slice(&[r0 + ix, r1 + ix + 1, r0 + ix + 1, r0 + ix, r1 + ix, r1 + ix + 1]);
                }
            }
            // Stitch rounded ruffled lip closing outer & inner walls smoothly at v = 1
            let rim_out_row = t_out_base + t_segs as u32 * t_st_u32;
            let rim_in_row = t_in_base + t_segs as u32 * t_st_u32;
            for ix in 0..t_sides as u32 {
                idxs.extend_from_slice(&[
                    rim_out_row + ix,
                    rim_out_row + ix + 1,
                    rim_in_row + ix + 1,
                    rim_out_row + ix,
                    rim_in_row + ix + 1,
                    rim_in_row + ix,
                ]);
            }

            // 6 delicate slightly curved pale-cream filaments with plump bright-golden pollen anthers
            for k in 0..6 {
                let a = rot0 + (k as f32 / 6.0) * TAU + 0.25 + rng.signed() * 0.08;
                let rad = f_right * a.cos() + f_up * a.sin();
                let tang = -f_right * a.sin() + f_up * a.cos();
                let st_len = s * if k % 2 == 0 { 0.34 } else { 0.26 } * rng.range(0.94, 1.06);
                let base_p = bloom_origin + face_dir * (s * 0.06) + rad * (s * 0.064);
                let mid_p = base_p + face_dir * (st_len * 0.56) + rad * (s * 0.014) + tang * (rng.signed() * s * 0.012);
                let tip_p = base_p + face_dir * st_len - rad * (s * 0.020) + tang * (rng.signed() * s * 0.015);
                let fil_pts = [
                    (base_p, s * 0.0095, [0.97, 0.92, 0.46], 0.86),
                    (mid_p,  s * 0.0080, [0.99, 0.96, 0.62], 0.92),
                    (tip_p,  s * 0.0065, [1.0,  0.97, 0.70], 0.96),
                ];
                emit_flower_tube(&fil_pts, 5, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);
                let tip_dir = (tip_p - mid_p).normalize_or(face_dir);
                let (au, ar, af) = safe_frame((tip_dir * 0.82 - rad * 0.56).normalize_or(face_dir), tang);
                emit_flower_ellipsoid(
                    tip_p + tip_dir * (s * 0.030),
                    au, ar, af,
                    s * 0.024, s * 0.050, s * 0.020,
                    6, 4,
                    [0.98, 0.76, 0.06], [1.0, 0.92, 0.20],
                    0.98, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // Delicate central pale-lemon-green pistil style + tiny 3-lobed creamy stigma tucked inside
            let style_pts = [
                (bloom_origin + face_dir * (s * 0.05), s * 0.018, [0.72, 0.84, 0.36], 0.86),
                (bloom_origin + face_dir * (s * 0.24), s * 0.014, [0.88, 0.92, 0.50], 0.92),
                (bloom_origin + face_dir * (s * 0.43), s * 0.019, [0.99, 0.97, 0.74], 0.98),
            ];
            emit_flower_tube(&style_pts, 6, true, 0.14, 3.0, phase, wind_w, flutter_w, verts, idxs);
            true
        }

        // --------------------------------------------------------------------
        // 3. IRIS: 3 upright cupped standards + 3 drooping ruffled falls + golden beards
        // --------------------------------------------------------------------
        FlowerStyle::Iris => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.18, s * 0.28, phase, wind_w, verts, idxs);
            let throat_col = lerp_rgb(scale_rgb(petal_color, 0.45), [0.96, 0.92, 0.76], 0.28);
            let fall_deep = scale_rgb(petal_color, 0.64);
            let std_bright = lerp_rgb(petal_color, [0.94, 0.92, 1.0], 0.28);
            let beard_gold = lerp_rgb(core_color, [0.98, 0.70, 0.08], 0.65);

            // 3 upright arched cupped inner standard petals forming an airy dome
            for k in 0..3 {
                let a = rot0 + (k as f32 / 3.0) * TAU;
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, 1.14);
                emit_sculpted_petal(
                    origin + up * (s * 0.08) + rad * (s * 0.05),
                    p_along, tang, p_up,
                    s * 0.96, s * 0.58,
                    0.56, -0.34, 0.30, 0.10, 3.5, k as f32 * 1.7, 0.30, false, 4, 5,
                    throat_col, petal_color, std_bright, 0.35,
                    smooth_n, smooth_w * 0.55, base_ao * 0.78, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // 3 gracefully drooping ruffled outer fall petals + fuzzy golden beard crests
            for k in 0..3 {
                let a = rot0 + ((k as f32 + 0.5) / 3.0) * TAU;
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, 0.26);
                let fall_origin = origin + up * (s * 0.05) + rad * (s * 0.07);
                emit_sculpted_petal(
                    fall_origin, p_along, tang, p_up,
                    s * 1.08, s * 0.66,
                    0.22, 0.74, 0.34, 0.13, 4.0, k as f32 * 2.1, 0.32, false, 4, 5,
                    throat_col, fall_deep, petal_color, 0.32,
                    smooth_n, smooth_w * 0.55, base_ao * 0.84, phase, wind_w, flutter_w, verts, idxs,
                );
                // Small arched style arm sheltering the throat above each fall
                let (_, st_t, st_along, st_up) = petal_frame(right, fwd, up, a, 0.62);
                emit_sculpted_petal(
                    origin + up * (s * 0.14) + rad * (s * 0.04),
                    st_along, st_t, st_up,
                    s * 0.44, s * 0.22, 0.38, 0.28, 0.22, 0.0, 0.0, 0.0, 0.40, true, 2, 3,
                    throat_col, std_bright, bright_col, 0.5,
                    smooth_n, smooth_w * 0.5, base_ao * 0.72, phase, wind_w, flutter_w, verts, idxs,
                );
                // Fuzzy golden beard crest: 6 plump golden caterpillar-tuft beads along the fall midline!
                for bi in 0..6 {
                    let t = 0.14 + (bi as f32 / 5.0) * 0.42;
                    let arch_y = t * (1.0 - t) * (s * 1.08) * 0.34 - t * t * t * (s * 1.08) * 0.74;
                    let bpos = fall_origin + p_along * (t * s * 1.08) + p_up * (arch_y + s * 0.045);
                    let r_b = s * (0.044 - 0.012 * (bi as f32 / 5.0));
                    let bcol = lerp_rgb([0.99, 0.82, 0.18], beard_gold, bi as f32 / 5.0);
                    emit_flower_ellipsoid(
                        bpos, p_up, tang, p_along,
                        r_b * 1.15, r_b * 1.25, r_b * 1.35, 5, 3,
                        scale_rgb(bcol, 0.78), bcol,
                        base_ao * 0.92, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            true
        }

        // --------------------------------------------------------------------
        // 4. HIBISCUS: 5 wide overlapping trumpet petals + crimson throat + staminal column
        // --------------------------------------------------------------------
        FlowerStyle::Hibiscus => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.24, s * 0.22, phase, wind_w, verts, idxs);
            let dark_throat = lerp_rgb([0.24, 0.02, 0.06], scale_rgb(petal_color, 0.28), 0.35);
            // 5 wide overlapping curved trumpet petals with deep crimson nectar throat
            for k in 0..5 {
                let a = rot0 + (k as f32 / 5.0) * TAU;
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, 0.44);
                // Subtle pinwheel overlap twist
                let twisted_side = (tang * 0.96 + p_up * 0.26).normalize_or(tang);
                let twisted_up = p_along.cross(twisted_side).normalize_or(p_up);
                emit_sculpted_petal(
                    origin + rad * (s * 0.06) + up * (s * 0.03),
                    p_along, twisted_side, twisted_up,
                    s * 1.08, s * 0.98,
                    0.26, 0.34, 0.24, 0.075, 3.0, k as f32 * 1.3, 0.34, false, 4, 5,
                    dark_throat, petal_color, bright_col, 0.28,
                    smooth_n, smooth_w * 0.55, base_ao * 0.76, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // Long gracefully curved projecting staminal column
            let bend_dir = (right * rot0.cos() + fwd * rot0.sin()).normalize_or(right);
            let col_len = s * 1.16;
            let col_base = lerp_rgb(dark_throat, [0.84, 0.14, 0.24], 0.55);
            let col_tip = lerp_rgb(petal_color, [0.98, 0.76, 0.56], 0.42);
            let mut col_pts = Vec::with_capacity(7);
            for i in 0..=6 {
                let t = i as f32 / 6.0;
                let p = origin + up * (t * col_len) + bend_dir * (t * t * s * 0.26);
                let r = s * (0.048 * (1.0 - 0.38 * t));
                let c = lerp_rgb(col_base, col_tip, t);
                col_pts.push((p, r, c, (base_ao * (0.65 + 0.35 * t)).clamp(0.42, 1.0)));
            }
            emit_flower_tube(&col_pts, 6, true, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);

            // Cluster of 14 golden pollen anthers around upper third of staminal column
            let tip_pos = col_pts[6].0;
            let tip_tang = (col_pts[6].0 - col_pts[5].0).normalize_or(up);
            let (tu, tr, tf) = safe_frame(tip_tang, right);
            let pollen_col = lerp_rgb(core_color, [0.98, 0.80, 0.14], 0.72);
            for ai in 0..14 {
                let frac = ai as f32 / 13.0;
                let u_col = 0.62 + frac * 0.30;
                let base_p = origin + up * (u_col * col_len) + bend_dir * (u_col * u_col * s * 0.26);
                let ang = ai as f32 * GOLDEN_ANGLE;
                let rdir = (tr * ang.cos() + tf * ang.sin()).normalize_or(tr);
                let apos = base_p + rdir * (s * (0.085 + 0.025 * (1.0 - frac))) + tu * (s * 0.02);
                emit_flower_ellipsoid(
                    apos, rdir, tu, rdir.cross(tu).normalize_or(tf),
                    s * 0.028, s * 0.036, s * 0.024, 5, 3,
                    scale_rgb(pollen_col, 0.82), pollen_col,
                    base_ao * 0.94, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // 5 velvet crimson stigma pads crowning the tip in a tight 5-star
            let stigma_col = [0.58, 0.04, 0.12];
            for si in 0..5 {
                let ang = rot0 + (si as f32 / 5.0) * TAU;
                let rdir = (tr * ang.cos() + tf * ang.sin()).normalize_or(tr);
                let spos = tip_pos + tu * (s * 0.055) + rdir * (s * 0.048);
                emit_flower_ellipsoid(
                    spos, tu, rdir, tu.cross(rdir).normalize_or(tf),
                    s * 0.036, s * 0.032, s * 0.036, 5, 3,
                    scale_rgb(stigma_col, 0.65), stigma_col,
                    base_ao, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            true
        }

        // --------------------------------------------------------------------
        // 5. CALLA LILY: True 3D spirally-wrapped smooth trumpet spathe + golden spadix
        // --------------------------------------------------------------------
        FlowerStyle::CallaLily => {
            let green_throat = [0.34, 0.54, 0.22];
            let spathe_ivory = lerp_rgb(petal_color, [0.99, 0.98, 0.95], 0.35);
            let spathe_lip = lerp_rgb(spathe_ivory, [1.0, 1.0, 0.98], 0.35);

            // Continuous parametric 3D spirally-wrapped trumpet spathe
            let seg_u = 22usize;
            let seg_v = 10usize;
            let stride = seg_u + 1;
            let base_v = verts.len() as u32;
            let mut pos_g = vec![Vec3::ZERO; (seg_v + 1) * stride];
            let mut col_g = vec![[1.0f32; 3]; (seg_v + 1) * stride];
            let mut ao_g = vec![1.0f32; (seg_v + 1) * stride];
            let mut uv_g = vec![[0.5f32; 2]; (seg_v + 1) * stride];
            let mut fv_g = vec![0.0f32; (seg_v + 1) * stride];

            let h_base = s * 1.18;
            for iv in 0..=seg_v {
                let v = iv as f32 / seg_v as f32;
                // Smooth trumpet flare profile
                let flare = 0.11 + 0.14 * v + 0.42 * safe_pow(v, 2.2);
                for iu in 0..=seg_u {
                    let u = iu as f32 / seg_u as f32;
                    // Spiral wrap of 1.25 turns so inner edge tucks seamlessly inside outer fold!
                    let theta = rot0 + (u - 0.5) * TAU * 1.22;
                    // Spiral radial offset expands gradually across u so overlap never Z-fights
                    let spiral_r = s * flare * (0.86 + 0.26 * u);
                    // Back apex (u near 0.5) sweeps high and tapers to a curled pointed tip!
                    let apex_bell = safe_pow((u * PI).sin(), 1.65);
                    let h_local = h_base * (0.48 + 0.76 * apex_bell) * v;
                    // Pointed curled-back lip sweep at upper v near apex
                    let curl_out = s * 0.34 * safe_pow(v, 3.0) * (0.35 + 0.65 * apex_bell);
                    let tip_droop = -s * 0.18 * safe_pow(v, 3.4) * apex_bell;
                    // Pinched acuminate tip narrowing near v=1
                    let tip_pinch = if v > 0.72 {
                        let tp = (v - 0.72) / 0.28;
                        1.0 - 0.55 * tp * tp * (1.0 - apex_bell * 0.65)
                    } else {
                        1.0
                    };
                    let r_eff = spiral_r * tip_pinch + curl_out;
                    let rad = right * theta.cos() + fwd * theta.sin();
                    let p = origin + rad * r_eff + up * (h_local + tip_droop);
                    let col = if v < 0.22 {
                        lerp_rgb(green_throat, spathe_ivory, v / 0.22)
                    } else {
                        lerp_rgb(spathe_ivory, spathe_lip, ((v - 0.22) / 0.78).clamp(0.0, 1.0))
                    };
                    let ao = (base_ao * (0.56 + 0.44 * v)).clamp(0.38, 1.0);
                    let idx = iv * stride + iu;
                    pos_g[idx] = p;
                    col_g[idx] = col;
                    ao_g[idx] = ao;
                    uv_g[idx] = opaque_uv(u, v);
                    fv_g[idx] = v;
                }
            }

            for iv in 0..=seg_v {
                for iu in 0..=seg_u {
                    let idx = iv * stride + iu;
                    let pl = pos_g[iv * stride + iu.saturating_sub(1)];
                    let pr = pos_g[iv * stride + (iu + 1).min(seg_u)];
                    let pb = pos_g[iv.saturating_sub(1) * stride + iu];
                    let pt = pos_g[(iv + 1).min(seg_v) * stride + iu];
                    let n = (pr - pl).cross(pt - pb).normalize_or(up);
                    let col = col_g[idx];
                    verts.push(Vertex {
                        pos: pos_g[idx].to_array(),
                        normal: n.to_array(),
                        uv: uv_g[idx],
                        color: [col[0], col[1], col[2], 1.0],
                        wind: [phase, wind_w, (fv_g[idx] * flutter_w).clamp(0.0, 1.0), ao_g[idx]],
                    });
                }
            }
            let st_u32 = stride as u32;
            for iv in 0..seg_v as u32 {
                let r0 = base_v + iv * st_u32;
                let r1 = r0 + st_u32;
                for iu in 0..seg_u as u32 {
                    idxs.extend_from_slice(&[r0 + iu, r0 + iu + 1, r1 + iu + 1, r0 + iu, r1 + iu + 1, r1 + iu]);
                }
            }

            // Bright golden-yellow bumpy upright spadix column inside the funnel
            let spadix_gold = lerp_rgb(core_color, [0.98, 0.78, 0.10], 0.72);
            let spadix_deep = scale_rgb(spadix_gold, 0.78);
            let mut sp_pts = Vec::with_capacity(8);
            for i in 0..=7 {
                let t = i as f32 / 7.0;
                let bump = 1.0 + 0.08 * (i % 2) as f32;
                let r = s * (0.082 * (1.0 - 0.36 * t) * bump);
                let c = if i % 2 == 0 { spadix_gold } else { spadix_deep };
                sp_pts.push((
                    origin + up * (s * (0.12 + 0.76 * t)),
                    r,
                    c,
                    (base_ao * (0.64 + 0.36 * t)).clamp(0.45, 1.0),
                ));
            }
            emit_flower_tube(&sp_pts, 8, true, 0.06, 5.0, phase, wind_w, flutter_w, verts, idxs);
            true
        }

        // --------------------------------------------------------------------
        // 6. PROTEA: King Protea architectural crown (3 bract whorls + silky dome cone)
        // --------------------------------------------------------------------
        FlowerStyle::Protea => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.38, s * 0.24, phase, wind_w, verts, idxs);
            // High domed creamy-rose silky central cone
            let cone_sides = 14usize;
            let cone_segs = 6usize;
            let cone_base_v = verts.len() as u32;
            let cone_stride = (cone_sides + 1) as u32;
            let cone_base_col = lerp_rgb(petal_color, [0.68, 0.42, 0.48], 0.55);
            let cone_cream = lerp_rgb(core_color, [0.97, 0.92, 0.86], 0.65);
            for iy in 0..=cone_segs {
                let v = iy as f32 / cone_segs as f32; // 0 = apex, 1 = base
                let r = s * 0.42 * safe_pow(v, 0.62);
                let h = s * (0.08 + 0.64 * (1.0 - safe_pow(v, 1.35)));
                let c_row = lerp_rgb(cone_cream, cone_base_col, safe_pow(v, 0.85));
                let ao = (base_ao * (0.58 + 0.42 * (1.0 - v))).clamp(0.42, 1.0);
                for ix in 0..=cone_sides {
                    let u = ix as f32 / cone_sides as f32;
                    let a = u * TAU;
                    let silk = 1.0 + 0.04 * (a * 14.0).cos() * v;
                    let rad = right * a.cos() + fwd * a.sin();
                    let p = origin + rad * (r * silk) + up * h;
                    let n = (rad * 0.75 + up * 0.66).normalize_or(up);
                    let col = scale_rgb(c_row, 0.94 + 0.08 * (a * 7.0).sin());
                    verts.push(Vertex {
                        pos: p.to_array(),
                        normal: n.to_array(),
                        uv: opaque_uv(u, v),
                        color: [col[0], col[1], col[2], 1.0],
                        wind: [phase, wind_w, flutter_w * 0.35, ao],
                    });
                }
            }
            for iy in 0..cone_segs as u32 {
                for ix in 0..cone_sides as u32 {
                    let a = cone_base_v + iy * cone_stride + ix;
                    idxs.extend_from_slice(&[a, a + 1, a + cone_stride + 1, a, a + cone_stride + 1, a + cone_stride]);
                }
            }

            // 3 overlapping whorls of silvery-pink velvety pointed lanceolate bracts
            let silver_tip = lerp_rgb(petal_color, [0.95, 0.88, 0.92], 0.58);
            let bract_base = lerp_rgb(scale_rgb(petal_color, 0.62), [0.36, 0.42, 0.30], 0.25);
            let whorls: [(usize, f32, f32, f32, f32, f32, f32, f32); 3] = [
                (10, 1.12, 1.02, 0.28, 0.42, -0.14, 0.32, 0.76),
                (12, 0.78, 1.08, 0.30, 0.34,  0.02, 0.36, 0.88),
                (14, 0.44, 0.92, 0.32, 0.24,  0.14, 0.38, 0.98),
            ];
            for (wi, &(cnt, elev, lm, wm, cup, rec, roff, aom)) in whorls.iter().enumerate() {
                for k in 0..cnt {
                    let a = rot0 + (k as f32 / cnt as f32) * TAU + wi as f32 * (PI / cnt as f32);
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev);
                    emit_sculpted_petal(
                        origin + rad * (s * roff) + up * (s * (0.06 - wi as f32 * 0.02)),
                        p_along, tang, p_up,
                        s * lm, s * wm,
                        cup, rec, 0.16, 0.0, 0.0, 0.0, 0.58, true, 2, 4,
                        bract_base, petal_color, silver_tip, 0.52,
                        smooth_n, smooth_w * 0.45, base_ao * aom, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            true
        }

        // --------------------------------------------------------------------
        // 7. BLEEDING HEART: Plump heart-shaped rose-pink outer petals + white teardrop spur
        // --------------------------------------------------------------------
        FlowerStyle::BleedingHeart => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.14, s * 0.10, phase, wind_w, verts, idxs);
            let heart_deep = scale_rgb(petal_color, 0.68);
            let heart_blush = lerp_rgb(petal_color, [1.0, 0.84, 0.90], 0.38);
            let spur_pearl = [0.98, 0.96, 0.95];

            // 2 plump symmetrical 3D puffed heart-lobe outer shells (left & right along +/-right)
            for &side_sgn in &[-1.0_f32, 1.0_f32] {
                let seg_u = 6usize;
                let seg_v = 7usize;
                let stride = seg_u + 1;
                let base_v = verts.len() as u32;
                let mut pos_g = vec![Vec3::ZERO; (seg_v + 1) * stride];
                let mut col_g = vec![[1.0f32; 3]; (seg_v + 1) * stride];
                let mut ao_g = vec![1.0f32; (seg_v + 1) * stride];

                for iv in 0..=seg_v {
                    let v = iv as f32 / seg_v as f32;
                    // Classic heart silhouette: plump wide rounded shoulder at v~0.25, narrows to cleft, tip curls out!
                    let lobe_out = if v < 0.78 {
                        let tv = v / 0.78;
                        0.12 + 0.52 * safe_pow((tv * PI).sin(), 0.58) * (1.24 - 0.56 * tv)
                    } else {
                        let tv = (v - 0.78) / 0.22;
                        0.16 + 0.24 * tv * tv // delicate outward-flaring lower wing tip
                    };
                    let pouch_depth = 0.30 * safe_pow((v * PI).sin(), 0.65) * (1.15 - 0.55 * v);
                    let y_pos = s * (0.04 + 0.84 * v - 0.08 * (1.0 - v) * (1.0 - v));
                    let c_row = lerp_rgb3(heart_deep, petal_color, heart_blush, v, 0.45);
                    let ao = (base_ao * (0.64 + 0.36 * safe_pow((v * PI).sin(), 0.4))).clamp(0.42, 1.0);

                    for iu in 0..=seg_u {
                        let u = iu as f32 / seg_u as f32; // wraps from front seam -> outer belly -> back seam
                        let ang = (u - 0.5) * PI; // -PI/2 .. +PI/2
                        let x_r = side_sgn * s * (0.04 + lobe_out * ang.cos().max(0.0));
                        let z_f = s * pouch_depth * ang.sin();
                        // Slight heart shoulder puff toward -up at base
                        let shoulder_puff = -s * 0.14 * safe_pow(1.0 - v, 2.2) * ang.cos().max(0.0);
                        let idx = iv * stride + iu;
                        pos_g[idx] = origin + right * x_r + fwd * z_f + up * (y_pos + shoulder_puff);
                        col_g[idx] = scale_rgb(c_row, 0.90 + 0.12 * ang.cos());
                        ao_g[idx] = ao;
                    }
                }

                for iv in 0..=seg_v {
                    for iu in 0..=seg_u {
                        let idx = iv * stride + iu;
                        let pl = pos_g[iv * stride + iu.saturating_sub(1)];
                        let pr = pos_g[iv * stride + (iu + 1).min(seg_u)];
                        let pb = pos_g[iv.saturating_sub(1) * stride + iu];
                        let pt = pos_g[(iv + 1).min(seg_v) * stride + iu];
                        let mut n = (pr - pl).cross(pt - pb).normalize_or(right * side_sgn);
                        if n.dot(right * side_sgn) < 0.0 && iu == seg_u / 2 {
                            n = -n;
                        }
                        let col = col_g[idx];
                        verts.push(Vertex {
                            pos: pos_g[idx].to_array(),
                            normal: n.to_array(),
                            uv: opaque_uv(iu as f32 / seg_u as f32, iv as f32 / seg_v as f32),
                            color: [col[0], col[1], col[2], 1.0],
                            wind: [phase, wind_w, (iv as f32 / seg_v as f32 * flutter_w).clamp(0.0, 1.0), ao_g[idx]],
                        });
                    }
                }
                let st_u32 = stride as u32;
                for iv in 0..seg_v as u32 {
                    let r0 = base_v + iv * st_u32;
                    let r1 = r0 + st_u32;
                    for iu in 0..seg_u as u32 {
                        if side_sgn > 0.0 {
                            idxs.extend_from_slice(&[r0 + iu, r0 + iu + 1, r1 + iu + 1, r0 + iu, r1 + iu + 1, r1 + iu]);
                        } else {
                            idxs.extend_from_slice(&[r0 + iu, r1 + iu + 1, r0 + iu + 1, r0 + iu, r1 + iu, r1 + iu + 1]);
                        }
                    }
                }
            }

            // Protruding pearly-white teardrop inner spur emerging cleanly from the heart cleft
            let spur_pts = [
                (origin + up * (s * 0.56), s * 0.08, lerp_rgb(petal_color, spur_pearl, 0.65), base_ao * 0.72),
                (origin + up * (s * 0.78), s * 0.14, spur_pearl, base_ao * 0.90),
                (origin + up * (s * 0.96), s * 0.11, spur_pearl, base_ao * 0.96),
                (origin + up * (s * 1.12), s * 0.03, lerp_rgb(spur_pearl, petal_color, 0.25), base_ao),
            ];
            emit_flower_tube(&spur_pts, 8, true, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);
            true
        }

        // --------------------------------------------------------------------
        // 8. MAGNOLIA: Waxy goblet 9-tepal (3 rose outer + 6 ivory inner) + fleshy carpel cone
        // --------------------------------------------------------------------
        FlowerStyle::Magnolia => {
            // Velvety olive-taupe receptacle base
            emit_calyx_cup(origin, up, right, fwd, s * 0.24, s * 0.18, phase, wind_w, verts, idxs);
            let outer_rose = lerp_rgb(petal_color, [0.76, 0.28, 0.44], 0.42);
            let ivory_body = lerp_rgb(petal_color, [0.99, 0.97, 0.92], 0.62);
            let ivory_tip = [0.99, 0.98, 0.95];

            // 3 outer rose-flushed waxy sepals
            for k in 0..3 {
                let a = rot0 + (k as f32 / 3.0) * TAU;
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, 0.62);
                emit_sculpted_petal(
                    origin + rad * (s * 0.09), p_along, tang, p_up,
                    s * 1.06, s * 0.58,
                    0.46, 0.10, 0.26, 0.0, 0.0, 0.0, 0.44, false, 4, 5,
                    scale_rgb(outer_rose, 0.74), outer_rose, ivory_body, 0.52,
                    smooth_n, smooth_w * 0.55, base_ao * 0.78, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // 6 creamy-white upright cupped inner tepals (2 staggered whorls of 3)
            for whorl in 0..2 {
                let elev = if whorl == 0 { 0.96_f32 } else { 1.24_f32 };
                let lm = if whorl == 0 { 1.04 } else { 0.92 };
                let cup = if whorl == 0 { 0.56 } else { 0.64 };
                let rec = if whorl == 0 { -0.14 } else { -0.26 };
                for k in 0..3 {
                    let a = rot0 + (k as f32 / 3.0) * TAU + (whorl + 1) as f32 * (PI / 3.0);
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev);
                    emit_sculpted_petal(
                        origin + rad * (s * 0.07) + up * (s * 0.04),
                        p_along, tang, p_up,
                        s * lm, s * 0.60,
                        cup, rec, 0.28, 0.0, 0.0, 0.0, 0.42, false, 4, 5,
                        lerp_rgb(outer_rose, ivory_body, 0.32), ivory_body, ivory_tip, 0.34,
                        smooth_n, smooth_w * 0.55, base_ao * (0.76 - whorl as f32 * 0.08),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            // Central fleshy green/gold carpel cone + collar of creamy stamens
            let cone_pts = [
                (origin + up * (s * 0.08), s * 0.13, [0.58, 0.52, 0.24], base_ao * 0.66),
                (origin + up * (s * 0.22), s * 0.11, [0.56, 0.64, 0.26], base_ao * 0.80),
                (origin + up * (s * 0.38), s * 0.08, [0.64, 0.72, 0.30], base_ao * 0.90),
                (origin + up * (s * 0.52), s * 0.04, [0.84, 0.76, 0.34], base_ao * 0.96),
            ];
            emit_flower_tube(&cone_pts, 8, true, 0.07, 4.0, phase, wind_w, flutter_w, verts, idxs);
            for si in 0..10 {
                let a = rot0 + (si as f32 / 10.0) * TAU;
                let rad = right * a.cos() + fwd * a.sin();
                emit_flower_ellipsoid(
                    origin + up * (s * 0.16) + rad * (s * 0.14),
                    (up * 0.8 + rad * 0.6).normalize_or(up),
                    rad, up.cross(rad).normalize_or(fwd),
                    s * 0.025, s * 0.068, s * 0.025, 4, 3,
                    [0.72, 0.22, 0.30], lerp_rgb(core_color, [0.96, 0.88, 0.56], 0.65),
                    base_ao * 0.78, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            true
        }

        // --------------------------------------------------------------------
        // 9. CAMELLIA: Ultra-symmetrical formal double (4+6+8+10+12 = 40 petals)
        // --------------------------------------------------------------------
        FlowerStyle::Camellia => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.32, s * 0.16, phase, wind_w, verts, idxs);
            let inner_velvet = scale_rgb(petal_color, 0.44);
            let satin_edge = lerp_rgb(petal_color, [1.0, 0.97, 0.98], 0.34);
            // Tiny tight central bud heart
            emit_flower_ellipsoid(
                origin + up * (s * 0.18), up, right, fwd,
                s * 0.11, s * 0.11, s * 0.11, 6, 3,
                inner_velvet, petal_color, base_ao * 0.48, phase, wind_w, flutter_w, verts, idxs,
            );
            // 5 precision imbricate whorls: 4 + 6 + 8 + 10 + 12 = 40 glossy cupped petals
            let whorls: [(usize, f32, f32, f32, f32, f32, f32, f32, f32); 5] = [
                (4,  1.38, 0.42, 0.46, 0.70, -0.28, 0.04, 0.16, 0.50),
                (6,  1.12, 0.56, 0.54, 0.56, -0.16, 0.08, 0.13, 0.64),
                (8,  0.84, 0.70, 0.60, 0.42, -0.02, 0.12, 0.09, 0.78),
                (10, 0.54, 0.84, 0.64, 0.28,  0.10, 0.16, 0.05, 0.90),
                (12, 0.24, 0.95, 0.66, 0.18,  0.20, 0.20, 0.01, 0.98),
            ];
            for (wi, &(cnt, elev, lm, wm, cup, rec, roff, yoff, aom)) in whorls.iter().enumerate() {
                let wf = wi as f32 / 4.0;
                let wb = lerp_rgb(inner_velvet, deep_col, wf * 0.80);
                let wm_col = lerp_rgb(deep_col, petal_color, 0.45 + wf * 0.55);
                let wt = lerp_rgb(petal_color, satin_edge, 0.25 + wf * 0.50);
                let phase_off = wi as f32 * (PI / cnt as f32);
                for k in 0..cnt {
                    let a = rot0 + phase_off + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.015;
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev);
                    emit_sculpted_petal(
                        origin + rad * (s * roff) + up * (s * yoff),
                        p_along, tang, p_up,
                        s * lm, s * wm,
                        cup, rec, 0.24, 0.0, 0.0, 0.0, 0.46, false, 2, 3,
                        wb, wm_col, wt, 0.48,
                        smooth_n, smooth_w * 0.62, base_ao * aom, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            true
        }

        // --------------------------------------------------------------------
        // 10. BIRD OF PARADISE: Horizontal green/red boat spathe + 3 orange spears + 2 cobalt arrows
        // --------------------------------------------------------------------
        FlowerStyle::BirdOfParadise => {
            // Horizontal boat-shaped spathe sweeping along `boat_dir` (angled slightly above horizontal)
            let boat_dir = (fwd * 0.96 + up * 0.26).normalize_or(fwd);
            let boat_up = right.cross(boat_dir).normalize_or(up);
            let boat_right = boat_dir.cross(boat_up).normalize_or(right);

            let seg_u = 6usize;
            let seg_v = 8usize;
            let stride = seg_u + 1;
            let base_v = verts.len() as u32;
            let mut pos_g = vec![Vec3::ZERO; (seg_v + 1) * stride];
            let mut col_g = vec![[1.0f32; 3]; (seg_v + 1) * stride];
            let mut ao_g = vec![1.0f32; (seg_v + 1) * stride];
            let boat_len = s * 1.38;
            let boat_start = origin - boat_dir * (s * 0.26) - boat_up * (s * 0.04);

            for iv in 0..=seg_v {
                let v = iv as f32 / seg_v as f32; // 0 = rounded heel, 1 = sharp pointed beak
                let hull_w = s * 0.16 * safe_pow((v * PI).sin(), 0.55) * (1.28 - 0.65 * v);
                let hull_d = s * 0.20 * safe_pow((v * PI).sin(), 0.50) * (1.25 - 0.72 * v);
                let keel_curve = s * 0.08 * (v * PI).sin();
                for iu in 0..=seg_u {
                    let u = iu as f32 / seg_u as f32; // 0 = left upper rim, 0.5 = bottom keel, 1 = right upper rim
                    let ang = (u - 0.5) * PI; // -PI/2..+PI/2
                    let x_off = hull_w * ang.sin();
                    let y_off = -hull_d * ang.cos() + keel_curve;
                    let rim_mask = safe_pow((u - 0.5).abs() * 2.0, 2.2);
                    // Green boat body with vivid red/scarlet upper rim & beak blush
                    let base_green = lerp_rgb([0.16, 0.40, 0.18], [0.28, 0.52, 0.24], v * 0.6);
                    let red_rim = [0.76, 0.14, 0.18];
                    let col = lerp_rgb(base_green, red_rim, (rim_mask * 0.85 + v * 0.25).clamp(0.0, 1.0));
                    let idx = iv * stride + iu;
                    pos_g[idx] = boat_start + boat_dir * (v * boat_len) + boat_right * x_off + boat_up * y_off;
                    col_g[idx] = col;
                    ao_g[idx] = (base_ao * (0.62 + 0.38 * rim_mask)).clamp(0.42, 1.0);
                }
            }
            for iv in 0..=seg_v {
                for iu in 0..=seg_u {
                    let idx = iv * stride + iu;
                    let pl = pos_g[iv * stride + iu.saturating_sub(1)];
                    let pr = pos_g[iv * stride + (iu + 1).min(seg_u)];
                    let pb = pos_g[iv.saturating_sub(1) * stride + iu];
                    let pt = pos_g[(iv + 1).min(seg_v) * stride + iu];
                    let n = (pr - pl).cross(pt - pb).normalize_or(-boat_up);
                    let col = col_g[idx];
                    verts.push(Vertex {
                        pos: pos_g[idx].to_array(),
                        normal: n.to_array(),
                        uv: opaque_uv(iu as f32 / seg_u as f32, iv as f32 / seg_v as f32),
                        color: [col[0], col[1], col[2], 1.0],
                        wind: [phase, wind_w, (iv as f32 / seg_v as f32 * flutter_w).clamp(0.0, 1.0), ao_g[idx]],
                    });
                }
            }
            let st_u32 = stride as u32;
            for iv in 0..seg_v as u32 {
                let r0 = base_v + iv * st_u32;
                let r1 = r0 + st_u32;
                for iu in 0..seg_u as u32 {
                    idxs.extend_from_slice(&[r0 + iu, r0 + iu + 1, r1 + iu + 1, r0 + iu, r1 + iu + 1, r1 + iu]);
                }
            }

            // 3 bright flame-orange upright spear sepals fanning like crane crest plumes
            let flame_base = [0.92, 0.26, 0.03];
            let flame_mid = lerp_rgb(petal_color, [0.99, 0.50, 0.05], 0.65);
            let flame_tip = [1.0, 0.74, 0.14];
            let spears: [(f32, f32, f32, f32); 3] = [
                // (along_boat_t, pitch_rad, lateral_splay, len_mul)
                (0.28, 1.56, -0.22, 1.08),
                (0.38, 1.32,  0.00, 1.18),
                (0.46, 1.04,  0.22, 1.04),
            ];
            for &(bt, pitch, splay, lm) in &spears {
                let sp_orig = boat_start + boat_dir * (bt * boat_len) + boat_up * (s * 0.04);
                let sp_along = (boat_dir * pitch.cos() + boat_up * pitch.sin() + boat_right * splay).normalize_or(boat_up);
                let sp_side = (boat_right - sp_along * boat_right.dot(sp_along)).normalize_or(boat_right);
                let sp_up = sp_along.cross(sp_side).normalize_or(boat_dir);
                emit_sculpted_petal(
                    sp_orig, sp_along, sp_side, sp_up,
                    s * lm, s * 0.25,
                    0.34, 0.14, 0.14, 0.0, 0.0, 0.0, 0.42, true, 2, 4,
                    flame_base, flame_mid, flame_tip, 0.46,
                    smooth_n, smooth_w * 0.4, base_ao * 0.90, phase, wind_w, flutter_w, verts, idxs,
                );
            }

            // 2 electric cobalt-blue fused arrow petals projecting forward along the boat beak!
            let cobalt_deep = [0.06, 0.16, 0.78];
            let cobalt_bright = [0.16, 0.40, 0.98];
            let arrow_orig = boat_start + boat_dir * (0.48 * boat_len) + boat_up * (s * 0.06);
            let arrow_along = (boat_dir * 0.84 + boat_up * 0.54).normalize_or(boat_dir);
            for &sgn in &[-1.0_f32, 1.0_f32] {
                let raw_side = boat_right * (sgn * 0.92) + boat_up * 0.38;
                let side_v = (raw_side - arrow_along * raw_side.dot(arrow_along)).normalize_or(boat_right * sgn);
                let up_v = arrow_along.cross(side_v).normalize_or(boat_up);
                emit_sculpted_petal(
                    arrow_orig + boat_right * (sgn * s * 0.025),
                    arrow_along, side_v, up_v,
                    s * 0.86, s * 0.22,
                    0.36, -0.06, 0.10, 0.0, 0.0, 0.0, 0.54, true, 2, 4,
                    [0.95, 0.94, 0.98], cobalt_deep, cobalt_bright, 0.22,
                    smooth_n, smooth_w * 0.35, base_ao * 0.92, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            true
        }

        // ====================================================================
        // 5 PHOTOREALISTIC HERO FLOWER UPGRADES (overriding mesh.rs builders!)
        // ====================================================================

        // --------------------------------------------------------------------
        // 11. ROSE (Hero Upgrade): Museum-grade Hybrid Tea Goblet Rose — 44 silky `12x10` +
        //     2 smooth rolled edge-thickness lip rings with C1-continuous broad rounded arches
        //     (ZERO sharp corners, ZERO jagged polygonal notches, ZERO dark crease lines, ZERO
        //     metallic dew spheres!), rich velvety deep ruby base `[0.18, 0.005, 0.012]` ->
        //     luminous velvet crimson body `[0.58, 0.022, 0.048]` -> subtle dark-burgundy outer
        //     rim `[0.34, 0.008, 0.022]` with soft translucent rim AO (`0.72..1.0`), plus 5
        //     sculpted reflexed green calyx sepals around the swollen urn hip!
        // --------------------------------------------------------------------
        FlowerStyle::Rose => {
            // Swollen urn-shaped green receptacle hip (`hypanthium`) directly beneath outer petals
            let hip_pts = [
                (origin - up * (s * 0.48), s * 0.088, [0.13, 0.28, 0.08], base_ao * 0.56),
                (origin - up * (s * 0.34), s * 0.220, [0.16, 0.34, 0.10], base_ao * 0.68),
                (origin - up * (s * 0.18), s * 0.262, [0.18, 0.36, 0.11], base_ao * 0.80),
                (origin - up * (s * 0.05), s * 0.228, [0.22, 0.41, 0.13], base_ao * 0.78),
                (origin + up * (s * 0.02), s * 0.205, [0.24, 0.38, 0.12], base_ao * 0.68),
            ];
            emit_flower_tube(&hip_pts, 12, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);

            // 5 real sculpted reflexed green calyx sepals (`[0.18, 0.36, 0.11]`, slender tapered curved
            // foliaceous leaves curling gracefully DOWNWARD around the swollen urn hip!)
            for k in 0..5 {
                let a = rot0 + (k as f32 / 5.0) * TAU + 0.18 + rng.signed() * 0.06;
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, -0.34 + rng.signed() * 0.07);
                emit_sculpted_petal(
                    origin + rad * (s * 0.210) - up * (s * 0.020),
                    p_along, tang, p_up,
                    s * rng.range(0.84, 0.98), s * rng.range(0.20, 0.24),
                    0.28, 0.72 + rng.f32() * 0.16, 0.22,
                    0.065, 3.6, k as f32 * 1.4, 0.54, true, 4, 6,
                    [0.14, 0.30, 0.09], [0.18, 0.36, 0.11], [0.24, 0.44, 0.13], 0.48,
                    smooth_n, smooth_w * 0.35, base_ao * 0.74, phase, wind_w, flutter_w, verts, idxs,
                );
            }

            // Soft velvety ruby -> luminous velvet crimson -> subtle dark-burgundy outer rim palette
            let is_crimson = petal_color[0] > 0.42 && petal_color[1] < 0.24 && petal_color[2] < 0.24;
            let (velvet_ruby, deep_inner, mid_crimson, body_col, rim_burgundy) = if is_crimson {
                (
                    [0.18, 0.005, 0.012],
                    [0.34, 0.010, 0.024],
                    [0.58, 0.022, 0.048],
                    lerp_rgb([0.58, 0.022, 0.048], petal_color, 0.18),
                    [0.34, 0.008, 0.022],
                )
            } else {
                (
                    scale_rgb(petal_color, 0.44),
                    scale_rgb(petal_color, 0.66),
                    scale_rgb(petal_color, 0.94),
                    petal_color,
                    lerp_rgb(scale_rgb(petal_color, 0.62), [0.46, 0.10, 0.18], 0.28),
                )
            };

            // Tightly-scrolled velvety deep ruby central bud heart nestled inside Tier 0
            emit_flower_ellipsoid(
                origin + up * (s * 0.24), up, right, fwd,
                s * 0.095, s * 0.185, s * 0.095, 10, 6,
                velvet_ruby, deep_inner, (base_ao * 0.76).clamp(0.72, 0.90),
                phase, wind_w, flutter_w, verts, idxs,
            );

            // 6-tier high-centered Hybrid Tea goblet spiral: 4 + 6 + 7 + 8 + 9 + 10 = 44 smooth rounded petals
            let tiers: [(usize, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32); 6] = [
                // (cnt, elev, len_m, wid_m, half_arc, belly, lift, roll_out, roll_drop, r_off, y_off, ao_m)
                (4,  1.38, 0.54, 0.64, 1.12, 0.08, 0.10, 0.06, 0.020, 0.032, 0.160, 0.74),
                (6,  1.26, 0.66, 0.76, 0.96, 0.11, 0.12, 0.13, 0.048, 0.060, 0.135, 0.78),
                (7,  1.15, 0.74, 0.86, 0.82, 0.14, 0.13, 0.21, 0.084, 0.092, 0.102, 0.83),
                (8,  0.98, 0.84, 0.96, 0.70, 0.16, 0.14, 0.28, 0.120, 0.126, 0.074, 0.88),
                (9,  0.80, 0.94, 1.06, 0.60, 0.17, 0.14, 0.34, 0.150, 0.160, 0.048, 0.93),
                (10, 0.62, 1.00, 1.12, 0.52, 0.17, 0.14, 0.38, 0.168, 0.194, 0.022, 0.98),
            ];

            let mut p_idx = 0usize;
            for (ti, &(cnt, elev, lm, wm, harc, belly, lift, r_out, r_drop, roff, yoff, aom)) in
                tiers.iter().enumerate()
            {
                let tf = ti as f32 / 5.0;
                let outer_rim_w = (0.06 + safe_pow(tf, 1.25) * 0.44).clamp(0.06, 0.50);
                let (tb_tier, tm_tier, tt_tier, stop_m) = if ti <= 1 {
                    (
                        velvet_ruby,
                        lerp_rgb(velvet_ruby, deep_inner, 0.45 + ti as f32 * 0.40),
                        lerp_rgb(deep_inner, mid_crimson, 0.48 + ti as f32 * 0.40),
                        0.52,
                    )
                } else {
                    let of = (ti - 2) as f32 / 3.0;
                    (
                        lerp_rgb(velvet_ruby, deep_inner, 0.42 + of * 0.40),
                        lerp_rgb(mid_crimson, body_col, 0.40 + of * 0.60),
                        lerp_rgb(body_col, rim_burgundy, 0.16 + of * 0.30),
                        0.58,
                    )
                };
                for k in 0..cnt {
                    let a = rot0 + ti as f32 * 0.76 + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.09;
                    let rad = (right * a.cos() + fwd * a.sin()).normalize_or(right);
                    let tang = (-right * a.sin() + fwd * a.cos()).normalize_or(fwd);
                    let asym_l = rng.range(0.94, 1.06);
                    let asym_w = rng.range(0.96, 1.06);
                    let asym_e = rng.signed() * 0.05;
                    let lum_jit = rng.range(0.95, 1.05);
                    let swirl = (1.0 - tf) * 0.22 + rng.signed() * 0.025;
                    // Ultra-subtle smooth organic undulation strictly <= 0.032!
                    let wave_amp = (0.008 + tf * 0.020) * rng.range(0.85, 1.15);
                    let petal_seed = (p_idx as u32).wrapping_mul(131) ^ ((rot0 * 1000.0) as u32) ^ 0x5A3C;

                    emit_rose_petal(
                        origin,
                        rad,
                        tang,
                        up,
                        s * (roff + rng.signed() * 0.005),
                        s * (yoff + rng.signed() * 0.005),
                        (elev + asym_e).clamp(0.56, 1.44),
                        s * lm * asym_l,
                        s * wm * asym_w,
                        harc * rng.range(0.95, 1.05),
                        belly,
                        lift,
                        r_out * rng.range(0.90, 1.10),
                        r_drop * rng.range(0.90, 1.10),
                        swirl,
                        wave_amp,
                        p_idx as f32 * 1.47 + rng.f32() * 1.2,
                        petal_seed,
                        outer_rim_w,
                        scale_rgb(tb_tier, lum_jit),
                        scale_rgb(tm_tier, lum_jit),
                        scale_rgb(tt_tier, lum_jit),
                        rim_burgundy,
                        stop_m,
                        smooth_n,
                        smooth_w * 0.24,
                        (base_ao * aom).clamp(0.72, 0.98),
                        phase,
                        wind_w,
                        flutter_w,
                        verts,
                        idxs,
                    );
                    p_idx += 1;
                }
            }
            true
        }

        // --------------------------------------------------------------------
        // 12. SUNFLOWER (Hero Upgrade): Authentic *Helianthus annuus* proportions —
        //     LARGE dense fuzzy velvety dark chocolate-mahogany central disc (`r_disc = 0.45*s`,
        //     domed `h = 0.11*s`, ZERO pitch-black void!) packed with 420 finely-scaled 3D
        //     Fibonacci tubular disc florets transitioning smoothly across 3 developmental zones
        //     (`0.00..0.55` velvety dark chocolate-mahogany closed florets -> `0.55..0.82` brown
        //     opening corollas dusted in golden pollen -> `0.82..0.97` fine golden anther florets)
        //     + 34 crisply longitudinally-creased ray petals (`19 outer + 15 inner`, `7 x 8`) +
        //     24 overlapping pointed green involucral phyllaries in 3 imbricated whorls!
        // --------------------------------------------------------------------
        FlowerStyle::Sunflower => {
            let disc_origin = origin + up * (s * 0.16);
            let disc_r = s * 0.45;
            let dome_h = s * 0.11;

            // Compact rounded-cup dark olive-green receptacle strictly behind `disc_origin`
            let rec_pts = [
                (origin - up * (s * 0.14), s * 0.105, [0.11, 0.26, 0.06], base_ao * 0.48),
                (origin - up * (s * 0.04), s * 0.215, [0.13, 0.30, 0.07], base_ao * 0.56),
                (origin + up * (s * 0.06), s * 0.345, [0.15, 0.34, 0.08], base_ao * 0.64),
                (disc_origin - up * (s * 0.03), s * 0.420, [0.17, 0.37, 0.09], base_ao * 0.70),
                (disc_origin - up * (s * 0.005), disc_r * 0.98, [0.16, 0.35, 0.09], base_ao * 0.64),
            ];
            emit_flower_tube(&rec_pts, 18, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);

            // 24 overlapping pointed green involucral phyllaries (bracts) in 3 staggered imbricated whorls
            let phyllary_whorls: [(f32, f32, f32, f32, f32, f32, f32, f32); 3] = [
                (0.11, 0.145, -0.18, 0.38, 0.24, 0.26, -0.24, 0.00),
                (0.24, 0.095, -0.06, 0.42, 0.23, 0.24,  0.08, PI / 8.0),
                (0.37, 0.036, -0.16, 0.44, 0.20, 0.20,  0.34, PI / 16.0),
            ];
            for (wi, &(r_off, back_z, elev, blen, bwid, cup, rec, ang_off)) in phyllary_whorls.iter().enumerate() {
                let cnt = 8usize;
                for k in 0..cnt {
                    let a = rot0 + ang_off + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.04;
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev + rng.signed() * 0.05);
                    emit_sculpted_petal(
                        disc_origin + rad * (s * r_off) - up * (s * back_z),
                        p_along, tang, p_up,
                        s * blen * rng.range(0.92, 1.08), s * bwid * rng.range(0.94, 1.06),
                        cup, rec + rng.signed() * 0.05, 0.12,
                        0.0, 0.0, 0.0, 0.66, true, 3, 5,
                        [0.14, 0.34, 0.08], [0.19, 0.40, 0.10], [0.24, 0.46, 0.12], 0.50,
                        smooth_n, smooth_w * 0.35, base_ao * (0.56 + wi as f32 * 0.07),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }

            // Rich warm velvety dark chocolate-mahogany receptacle dome (ZERO pitch-black void!)
            let bud_mahogany = [0.20, 0.110, 0.042];
            let bud_chocolate = [0.30, 0.170, 0.062];
            let bud_gold_tip = [0.42, 0.260, 0.080];
            let open_brown = [0.36, 0.210, 0.058];
            let open_pollen = [0.68, 0.440, 0.068];
            let anther_gold = [0.90, 0.650, 0.065];

            let d_sides = 32usize;
            let d_rings = 8usize;
            let d_stride = d_sides + 1;
            let d_base_v = verts.len() as u32;
            let mut d_pos = vec![Vec3::ZERO; (d_rings + 1) * d_stride];
            let mut d_col = vec![[1.0f32; 3]; (d_rings + 1) * d_stride];
            let mut d_ao = vec![1.0f32; (d_rings + 1) * d_stride];
            for iv in 0..=d_rings {
                let fr = iv as f32 / d_rings as f32;
                let r = fr * disc_r;
                let z = dome_h * safe_pow((1.0 - fr * fr).max(0.0), 0.72);
                let row_c = lerp_rgb3([0.16, 0.088, 0.034], bud_chocolate, [0.36, 0.21, 0.055], fr, 0.58);
                let row_ao = (base_ao * (0.72 + 0.24 * fr)).clamp(0.66, 0.96);
                for ix in 0..=d_sides {
                    let u = if ix == d_sides { 0.0 } else { ix as f32 / d_sides as f32 };
                    let theta = rot0 + u * TAU;
                    let rad = right * theta.cos() + fwd * theta.sin();
                    let micro = 0.92 + 0.14 * ((theta * 16.0 + fr * 22.0).sin() * (theta * 11.0 - fr * 15.0).cos()).abs();
                    let idx = iv * d_stride + ix;
                    d_pos[idx] = disc_origin + rad * r + up * z;
                    d_col[idx] = scale_rgb(row_c, micro);
                    d_ao[idx] = row_ao;
                }
            }
            for iv in 0..=d_rings {
                let fr = iv as f32 / d_rings as f32;
                for ix in 0..=d_sides {
                    let u = ix as f32 / d_sides as f32;
                    let idx = iv * d_stride + ix;
                    let n = if iv == 0 {
                        up
                    } else {
                        let ix_l = if ix == 0 { d_sides - 1 } else { ix - 1 };
                        let ix_r = if ix >= d_sides { 1 } else { ix + 1 };
                        let du = d_pos[iv * d_stride + ix_r] - d_pos[iv * d_stride + ix_l];
                        let dv = d_pos[(iv + 1).min(d_rings) * d_stride + ix]
                            - d_pos[iv.saturating_sub(1) * d_stride + ix];
                        dv.cross(du).normalize_or(up)
                    };
                    let c = d_col[idx];
                    verts.push(Vertex {
                        pos: d_pos[idx].to_array(),
                        normal: n.to_array(),
                        uv: opaque_uv(u, fr),
                        color: [c[0], c[1], c[2], 1.0],
                        wind: [phase, wind_w, flutter_w * 0.35, d_ao[idx]],
                    });
                }
            }
            let d_st_u32 = d_stride as u32;
            for iv in 0..d_rings as u32 {
                let r0 = d_base_v + iv * d_st_u32;
                let r1 = r0 + d_st_u32;
                for ix in 0..d_sides as u32 {
                    let a = r0 + ix;
                    let b = a + 1;
                    let c = r1 + ix + 1;
                    let d = r1 + ix;
                    idxs.extend_from_slice(&[a, c, b, a, d, c]);
                }
            }

            // 420 finely-scaled 3D Fibonacci spiral (137.508 deg) tubular disc florets across 3 organic
            // feathered zones (ZERO hard step ring, ZERO chunky coral tubes!):
            //   - `0.00..0.55`: rich warm velvety dark chocolate-mahogany closed florets with subtle golden-brown tips
            //   - `0.55..0.82`: brown opening corollas delicately dusted in golden pollen
            //   - `0.82..0.97`: fine golden anther florets with delicate scattered curled stigmas
            const N_FLORETS: usize = 420;
            for si in 0..N_FLORETS {
                let f = (si as f32 + 0.5) / N_FLORETS as f32;
                let r_frac = (0.022 + f.max(0.0).sqrt() * 0.948).clamp(0.022, 0.97);
                let r = r_frac * disc_r;
                let a = rot0 + si as f32 * GOLDEN_ANGLE;
                let rad = right * a.cos() + fwd * a.sin();
                let z = dome_h * safe_pow((1.0 - r_frac * r_frac).max(0.0), 0.72);
                let base_p = disc_origin + rad * r + up * (z - s * 0.004);
                let tilt_rad = r_frac * 0.40 + if r_frac > 0.78 { (r_frac - 0.78) * 0.54 } else { 0.0 };
                let f_axis = (up * (1.0 - tilt_rad * 0.22) + rad * tilt_rad).normalize_or(up);

                // Soft feathered zone transition so developmental rings blend organically
                let zone_r = (r_frac + rng.signed() * 0.044).clamp(0.0, 1.0);
                let jit = rng.range(0.90, 1.10);
                let rot_p = a + rng.f32() * 0.6;

                if zone_r < 0.55 {
                    let t = safe_div(zone_r, 0.55).clamp(0.0, 1.0);
                    let r_b = s * (0.0195 + 0.0032 * t) * rng.range(0.90, 1.10);
                    let h_b = s * (0.022 + 0.009 * t) * rng.range(0.88, 1.12);
                    let c_bot = scale_rgb(bud_mahogany, jit);
                    let c_mid = scale_rgb(lerp_rgb(bud_mahogany, bud_chocolate, 0.30 + 0.65 * t), jit);
                    let c_top = scale_rgb(lerp_rgb(bud_chocolate, bud_gold_tip, 0.22 + 0.72 * safe_pow(t, 1.25)), jit);
                    emit_sunflower_floret(
                        base_p, f_axis, rad, r_b, r_b * 1.00, h_b,
                        false, false, rot_p,
                        c_bot, c_mid, c_top,
                        (base_ao * (0.72 + 0.18 * t)).clamp(0.66, 0.92),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                } else if zone_r < 0.82 {
                    let t = safe_div(zone_r - 0.55, 0.27).clamp(0.0, 1.0);
                    let r_b = s * (0.0175 + 0.0022 * t) * rng.range(0.90, 1.10);
                    let h_b = s * (0.028 + 0.015 * t) * rng.range(0.88, 1.12);
                    let c_bot = scale_rgb(lerp_rgb(bud_chocolate, open_brown, t), jit);
                    let c_mid = scale_rgb(lerp_rgb(open_brown, open_pollen, safe_pow(t, 1.15) * 0.78), jit);
                    let c_top = scale_rgb(lerp_rgb(bud_gold_tip, open_pollen, 0.25 + 0.75 * safe_pow(t, 0.90)), jit);
                    emit_sunflower_floret(
                        base_p, f_axis, rad, r_b, r_b * (1.02 + 0.06 * t), h_b,
                        true, false, rot_p,
                        c_bot, c_mid, c_top,
                        (base_ao * (0.78 + 0.16 * t)).clamp(0.72, 0.96),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                } else {
                    let t = safe_div(zone_r - 0.82, 0.15).clamp(0.0, 1.0);
                    let r_b = s * (0.0162 - 0.0018 * t) * rng.range(0.90, 1.10);
                    let h_b = s * (0.036 + 0.013 * (t * PI * 0.85).sin()) * rng.range(0.88, 1.12);
                    let c_bot = scale_rgb(lerp_rgb(open_brown, [0.54, 0.34, 0.052], t), jit);
                    let c_mid = scale_rgb(lerp_rgb(open_pollen, anther_gold, 0.35 + 0.55 * t), jit);
                    let c_top = scale_rgb(lerp_rgb(anther_gold, [0.96, 0.76, 0.085], t * 0.65), jit);
                    let has_stigma = si % 3 == 0;
                    emit_sunflower_floret(
                        base_p, f_axis, rad, r_b, r_b * (1.04 + 0.06 * t), h_b,
                        true, has_stigma, rot_p,
                        c_bot, c_mid, c_top,
                        (base_ao * (0.84 + 0.14 * t)).clamp(0.78, 0.98),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }

            // 34 crisply longitudinally-veined ray petals across 2 staggered rows (`19 outer + 15 inner`,
            // `seg_u = 7, seg_v = 8`) in warm cadmium-orange base -> luminous sunflower gold!
            let ray_base = [0.92, 0.46, 0.01];
            let ray_mid = lerp_rgb([0.98, 0.67, 0.025], petal_color, 0.12);
            let ray_tip = [1.0, 0.78, 0.04];
            let ray_rows: [(usize, f32, f32, f32, f32, f32, f32); 2] = [
                // (cnt, elev_b, lm_b, wm_b, r_anc, z_anc, ang_off)
                (19, -0.04, 0.66, 0.248, 0.415, -0.012, 0.0),
                (15,  0.13, 0.57, 0.230, 0.395,  0.014, PI / 15.0),
            ];
            let mut ray_id = 0u32;
            for (row_i, &(cnt, elev_b, lm_b, wm_b, r_anc, z_anc, ang_off)) in ray_rows.iter().enumerate() {
                for k in 0..cnt {
                    ray_id += 1;
                    let a = rot0 + ang_off + (k as f32 / cnt as f32) * TAU + rng.signed() * 0.078;
                    let elev = elev_b + rng.signed() * 0.14;
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev);
                    let lum = rng.range(0.93, 1.05);
                    let warm_jit = rng.f32() * 0.22;
                    let seed = ray_id.wrapping_mul(97) ^ ((rot0 * 512.0) as u32) ^ 0x2F7B;
                    emit_creased_ray_petal(
                        disc_origin + rad * (s * r_anc) + up * (s * z_anc),
                        p_along, tang, p_up,
                        s * (lm_b + rng.signed() * 0.084),
                        s * (wm_b + rng.signed() * 0.030),
                        0.15 + rng.signed() * 0.05,
                        0.18 + rng.f32() * 0.28,
                        0.15 + rng.signed() * 0.06,
                        rng.signed() * 0.30,
                        0.094,
                        seed,
                        7, 8,
                        scale_rgb(lerp_rgb(ray_base, [0.88, 0.38, 0.008], warm_jit), lum),
                        scale_rgb(ray_mid, lum),
                        scale_rgb(ray_tip, lum),
                        0.34,
                        smooth_n, smooth_w * 0.32, (base_ao * (0.86 + row_i as f32 * 0.06)).clamp(0.78, 1.0),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            true
        }

        // --------------------------------------------------------------------
        // 13. ORCHID (Hero Upgrade): Curved green pedicel (`0.24*s`) + slender 6-ribbed ovary
        //     reaching cleanly FORWARD away from the vertical attachment axis with bloom facing
        //     forward/slightly downward (ZERO stem-through-petal clipping!), silky `8 x 8` luminous
        //     veined moth-wing petals & sepals (`AO 0.84..1.0`), nuanced velvety golden-throat ->
        //     magenta-crimson -> rosy-blush rolled trilobed labellum (`8 x 8`), 12-segment hairline
        //     curling golden-cream tendrils, and sculpted waxy hooded column (`12 x 8`)!
        // --------------------------------------------------------------------
        FlowerStyle::Orchid => {
            // Reach cleanly FORWARD in `+X/+Z` away from the vertical/arching spike axis so the
            // vertical stem ALWAYS stays behind the flower and NEVER pierces a petal!
            let raw_h = Vec3::new(up.x, 0.0, up.z);
            let out_horiz = if raw_h.length_squared() > 1e-4 {
                raw_h.normalize()
            } else {
                Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::Z)
            };
            let lat_horiz = Vec3::Y.cross(out_horiz).normalize_or(right);
            let lat_sign = if ((origin.y * 12.0).round() as i32) & 1 == 0 { 1.0_f32 } else { -1.0_f32 };

            let ped_horiz = (out_horiz * 0.94 + lat_horiz * (lat_sign * 0.24)).normalize_or(out_horiz);
            // Face forward and slightly downward so `f_up` leans FORWARD away from the spike!
            let face_dir = (ped_horiz * 0.975 - Vec3::Y * 0.22).normalize_or(ped_horiz);
            let f_right = Vec3::Y.cross(face_dir).normalize_or(lat_horiz);
            let f_up = face_dir.cross(f_right).normalize_or(Vec3::Y);

            // 1) Curved slender green pedicel (`length = 0.24 * s`) arching forward from spike node
            let ped_len = s * 0.24;
            let ped_mid = origin + ped_horiz * (ped_len * 0.54) + Vec3::Y * (s * 0.032);
            let ped_end = origin + ped_horiz * ped_len + Vec3::Y * (s * 0.015);
            let ped_pts = [
                (origin,  s * 0.038, [0.16, 0.34, 0.11], base_ao * 0.66),
                (ped_mid, s * 0.034, [0.20, 0.41, 0.14], base_ao * 0.76),
                (ped_end, s * 0.038, [0.25, 0.47, 0.17], base_ao * 0.82),
            ];
            emit_flower_tube(&ped_pts, 8, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);

            // 2) Slender 6-ribbed inferior ovary (`0.22 * s`) continuing smoothly forward/slightly downward
            //    to the distal bloom tip (`bloom_origin` sits `0.45 * s` cleanly forward of the spike!)
            let bloom_origin = ped_end + face_dir * (s * 0.22);
            let ov_pts = [
                (ped_end,                              s * 0.038, [0.26, 0.48, 0.18], base_ao * 0.82),
                (ped_end + face_dir * (s * 0.08),      s * 0.048, [0.34, 0.54, 0.22], base_ao * 0.86),
                (ped_end + face_dir * (s * 0.16),      s * 0.056, [0.44, 0.59, 0.28], base_ao * 0.88),
                (bloom_origin - face_dir * (s * 0.01), s * 0.052, [0.64, 0.70, 0.52], base_ao * 0.86),
            ];
            emit_flower_tube(&ov_pts, 12, false, 0.085, 6.0, phase, wind_w, flutter_w, verts, idxs);

            // Tiny clasping pale-green nodal bract at the pedicel base on the spike
            let br_along = (ped_horiz * 0.62 + Vec3::Y * 0.78).normalize_or(Vec3::Y);
            let br_side = f_right;
            let br_up = br_along.cross(br_side).normalize_or(face_dir);
            emit_sculpted_petal(
                origin + Vec3::Y * (s * 0.01), br_along, br_side, br_up,
                s * 0.18, s * 0.10, 0.44, 0.10, 0.08, 0.0, 0.0, 0.0, 0.65, true, 2, 2,
                [0.24, 0.44, 0.16], [0.34, 0.54, 0.22], [0.48, 0.62, 0.30], 0.5,
                smooth_n, smooth_w * 0.3, base_ao * 0.74, phase, wind_w, flutter_w, verts, idxs,
            );

            // Luminous creamy-white pearlescent Phalaenopsis petal & nuanced velvety labellum palette
            let creamy_center = lerp_rgb([0.99, 0.97, 0.98], petal_color, 0.25);
            let petal_mid = lerp_rgb(petal_color, [0.99, 0.97, 0.98], 0.45);
            let petal_edge = lerp_rgb(petal_mid, [1.0, 0.99, 1.0], 0.38);
            let sepal_claw = lerp_rgb(creamy_center, [0.92, 0.96, 0.88], 0.22);

            let throat_gold = [0.96, 0.78, 0.18];
            let lip_magenta = lerp_rgb([0.82, 0.08, 0.34], core_color, 0.15);
            let lip_blush = [0.98, 0.72, 0.82];
            let speckle_crimson = [0.54, 0.03, 0.16];

            // Back whorl: 3 silky `8 x 8` overlapping sepals pitching gently forward (zero spike contact!)
            let sepals: [(f32, f32, f32, f32); 3] = [
                (PI * 0.50,  0.96, 0.64, 0.08),
                (-PI * 0.30, 0.90, 0.58, 0.10),
                (-PI * 0.70, 0.90, 0.58, 0.10),
            ];
            for (si, &(ang, lm, wm, rec)) in sepals.iter().enumerate() {
                let (rad, tang, p_along, p_up) = petal_frame(f_right, f_up, face_dir, ang, 0.26);
                let claw_c = if si == 0 { creamy_center } else { sepal_claw };
                emit_orchid_petal(
                    bloom_origin - face_dir * (s * 0.018) + rad * (s * 0.028),
                    p_along, tang, p_up,
                    s * lm, s * wm,
                    0.20, rec, 0.18, 0.024, si as f32 * 1.5, 0.42,
                    claw_c, petal_mid, petal_edge,
                    face_dir, smooth_w * 0.30, phase, wind_w, flutter_w, verts, idxs,
                );
            }

            // Front whorl: 2 wide, silky `8 x 8` overlapping moth-wing lateral petals
            for (wi, &ang) in [0.09_f32, PI - 0.09_f32].iter().enumerate() {
                let (rad, tang, p_along, p_up) = petal_frame(f_right, f_up, face_dir, ang, 0.32);
                emit_orchid_petal(
                    bloom_origin + face_dir * (s * 0.028) + rad * (s * 0.034),
                    p_along, tang, p_up,
                    s * 1.12, s * 1.10,
                    0.22, 0.09, 0.22, 0.032, wi as f32 * 2.1, 0.38,
                    creamy_center, petal_mid, petal_edge,
                    face_dir, smooth_w * 0.30, phase, wind_w, flutter_w, verts, idxs,
                );
            }

            // Nuanced Fleshy 3D Trilobed Labellum (`8 x 8`): warm golden speckled throat ->
            // deep velvety magenta-crimson mid-lobe -> pale rosy-blush softly rolled edges!
            let mid_along = (-f_up * 0.54 + face_dir * 0.84).normalize_or(face_dir);
            let mid_up = mid_along.cross(f_right).normalize_or(f_up);
            let lip_root = bloom_origin + face_dir * (s * 0.068) - f_up * (s * 0.040);
            emit_orchid_lobe(
                lip_root, mid_along, f_right, mid_up,
                s * 0.58, s * 0.46,
                0.28, 0.28, 0.24, 0.095, 0.72,
                throat_gold, lip_magenta, lip_blush, speckle_crimson,
                face_dir, smooth_w * 0.24, (base_ao * 0.88).clamp(0.76, 1.0),
                phase, wind_w, flutter_w, verts, idxs,
            );

            // Twin rounded cupped upright lateral wings speckled warm golden-throat -> rosy-blush rim
            for &sgn in &[-1.0_f32, 1.0_f32] {
                let sl_along = (f_right * (sgn * 0.34) - f_up * 0.12 + face_dir * 0.93).normalize_or(face_dir);
                let sl_side_raw = (f_up * 0.88 + f_right * (sgn * 0.48)) * sgn;
                let sl_side = (sl_side_raw - sl_along * sl_side_raw.dot(sl_along)).normalize_or(f_up * sgn);
                let sl_up = sl_along.cross(sl_side).normalize_or(f_right * (-sgn));
                emit_orchid_lobe(
                    bloom_origin + face_dir * (s * 0.072) + f_right * (sgn * s * 0.074) - f_up * (s * 0.024),
                    sl_along, sl_side, sl_up,
                    s * 0.44, s * 0.41,
                    0.46, -0.18, 0.20, 0.068, 0.92,
                    throat_gold, lip_magenta, lip_blush, speckle_crimson,
                    face_dir, smooth_w * 0.24, (base_ao * 0.84).clamp(0.72, 1.0),
                    phase, wind_w, flutter_w, verts, idxs,
                );
            }

            // Twin fleshy golden-amber speckled callus ridges nestled in throat
            for &sgn in &[-1.0_f32, 1.0_f32] {
                let cal_pos = bloom_origin + face_dir * (s * 0.205) - f_up * (s * 0.070) + f_right * (sgn * s * 0.046);
                emit_flower_ellipsoid(
                    cal_pos, face_dir, f_right, f_up,
                    s * 0.036, s * 0.060, s * 0.052, 8, 5,
                    [0.90, 0.56, 0.06], throat_gold, 0.96, phase, wind_w, flutter_w, verts, idxs,
                );
                for sp_i in 0..3 {
                    let sp_off = face_dir * (s * (0.034 + sp_i as f32 * 0.018))
                        + f_up * (s * (0.018 - sp_i as f32 * 0.018))
                        + f_right * (sgn * s * (0.010 + (sp_i % 2) as f32 * 0.008));
                    emit_flower_ellipsoid(
                        cal_pos + sp_off, face_dir, f_right, f_up,
                        s * 0.010, s * 0.009, s * 0.010, 5, 3,
                        speckle_crimson, lip_magenta, 0.95, phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }

            // Realistic sculpted waxy hooded cream-white column (`12 x 8`) + rosy wings + golden anther cap
            emit_orchid_column_hood(
                bloom_origin + face_dir * (s * 0.032) + f_up * (s * 0.018),
                face_dir, f_right, f_up, s,
                [0.99, 0.98, 0.96],
                lerp_rgb(creamy_center, lip_blush, 0.52),
                [0.98, 0.86, 0.40],
                (base_ao * 0.94).clamp(0.80, 1.0), phase, wind_w, flutter_w, verts, idxs,
            );

            // Twin gossamer-thin pale-blush-gold cirrhi tendrils emerging smoothly & organically right out
            // of the tapered labellum apex along its recurved tangent (ZERO stiff glued beige fishhooks!)
            let lip_len = s * 0.58;
            let apex_root = lip_root + mid_along * (lip_len * 0.90) - mid_up * (lip_len * 0.215);
            let apex_tang = (mid_along * 0.76 - mid_up * 0.65).normalize_or(mid_along);
            for &sgn in &[-1.0_f32, 1.0_f32] {
                let mut w_pts = Vec::with_capacity(11);
                for i in 0..=10usize {
                    let t = i as f32 / 10.0;
                    // Smooth natural whisker sweep continuing out of the labellum apex and curling softly up at tip
                    let curl_t = safe_pow(safe_div((t - 0.52).max(0.0), 0.48), 1.65);
                    let along_d = s * (0.068 * t * (1.0 - 0.25 * t));
                    let out_x = sgn * s * (0.015 + 0.128 * safe_pow(t, 0.92) - 0.024 * curl_t * curl_t);
                    let lift_y = s * (-0.018 * (t * PI * 0.55).sin() + 0.072 * safe_pow(t, 1.85));
                    let p = apex_root + apex_tang * along_d + f_right * out_x + f_up * lift_y;
                    // Seamless soft taper from tiny fleshy apex root to gossamer hair-fine blush-gold tip
                    let rad = s * (0.0072 * safe_pow(1.0 - t, 1.05) + 0.0011);
                    let col = lerp_rgb3(lip_blush, [0.98, 0.83, 0.74], [0.99, 0.91, 0.74], t, 0.48);
                    let ao = (0.90 + 0.10 * t).clamp(0.88, 1.0);
                    w_pts.push((p, rad, col, ao));
                }
                emit_flower_tube(&w_pts, 6, true, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);
            }
            true
        }

        // --------------------------------------------------------------------
        // 14. POPPY (Hero Upgrade): 4 crinkled silk petals + ebony blotches + green capsule star + 16 black stamens
        // --------------------------------------------------------------------
        FlowerStyle::Poppy => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.15, s * 0.10, phase, wind_w, verts, idxs);
            let ebony_blotch = [0.05, 0.02, 0.04];
            let silk_edge = lerp_rgb(petal_color, [1.0, 0.42, 0.24], 0.18);

            // 4 crinkled silk cupped petals (2 inner + 2 outer staggered by 90 deg)
            for k in 0..4 {
                let a = rot0 + (k as f32 / 4.0) * TAU + rng.signed() * 0.06;
                let elev = if k % 2 == 0 { 0.66_f32 } else { 0.48_f32 };
                let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev);
                emit_sculpted_petal(
                    origin + rad * (s * 0.09) + up * (s * 0.03),
                    p_along, tang, p_up,
                    s * 0.98, s * 1.04,
                    0.46, 0.12, 0.26, 0.095, 4.5, k as f32 * 1.9, 0.36, false, 4, 5,
                    ebony_blotch, petal_color, silk_edge, 0.26,
                    smooth_n, smooth_w * 0.50, base_ao * 0.72, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            // Prominent sculpted green capsule ovary pod + radiating 8-ray dark stigmatic star!
            let cap_pts = [
                (origin + up * (s * 0.02), s * 0.10, [0.22, 0.36, 0.14], base_ao * 0.60),
                (origin + up * (s * 0.11), s * 0.18, [0.34, 0.50, 0.20], base_ao * 0.78),
                (origin + up * (s * 0.22), s * 0.17, [0.38, 0.54, 0.22], base_ao * 0.90),
                (origin + up * (s * 0.26), s * 0.19, [0.24, 0.36, 0.16], base_ao * 0.95),
            ];
            emit_flower_tube(&cap_pts, 10, false, 0.05, 8.0, phase, wind_w, flutter_w, verts, idxs);
            emit_flower_disc(
                origin + up * (s * 0.26), up, right, fwd, s * 0.19, s * 0.04, 10,
                [0.14, 0.10, 0.14], [0.38, 0.52, 0.22], base_ao * 0.94, phase, wind_w, flutter_w, verts, idxs,
            );
            // Radiating 8-ray dark purple-ebony stigmatic star ridges on top of the capsule disc
            for ri in 0..8 {
                let a = rot0 + (ri as f32 / 8.0) * TAU;
                let rad = right * a.cos() + fwd * a.sin();
                let r_pts = [
                    (origin + up * (s * 0.305), s * 0.016, [0.10, 0.06, 0.12], base_ao * 0.96),
                    (origin + up * (s * 0.285) + rad * (s * 0.16), s * 0.012, [0.12, 0.08, 0.14], base_ao * 0.96),
                ];
                emit_flower_tube(&r_pts, 4, false, 0.0, 0.0, phase, wind_w, flutter_w, verts, idxs);
            }
            // Dense ring of 16 slender black-purple stamen filaments with dark blue-black anthers
            for si in 0..16 {
                let a = rot0 + (si as f32 / 16.0) * TAU + rng.signed() * 0.05;
                let rad = right * a.cos() + fwd * a.sin();
                let st_dir = (up * 0.78 + rad * 0.62).normalize_or(up);
                emit_stamen(
                    origin + up * (s * 0.07) + rad * (s * 0.15),
                    st_dir, rad, s * rng.range(0.28, 0.36), s * 0.010, s * 0.026,
                    [0.10, 0.06, 0.14], [0.06, 0.07, 0.14],
                    base_ao * 0.72, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            true
        }

        // --------------------------------------------------------------------
        // 15. TULIP (Hero Upgrade): Smooth waxy 6-tepal goblet cup + dark basal blotch + 6 stamens + pistil
        // --------------------------------------------------------------------
        FlowerStyle::Tulip => {
            emit_calyx_cup(origin, up, right, fwd, s * 0.15, s * 0.10, phase, wind_w, verts, idxs);
            let dark_blotch = lerp_rgb([0.10, 0.05, 0.10], scale_rgb(core_color, 0.28), 0.35);
            let waxy_tip = lerp_rgb(petal_color, [1.0, 0.96, 0.88], 0.24);

            // 6 smooth waxy tepals (3 inner + 3 outer staggered by 60 deg)
            for whorl in 0..2 {
                let (elev, lm, wm, cup, rec) = if whorl == 0 {
                    (1.18_f32, 0.96_f32, 0.60_f32, 0.58_f32, -0.28_f32)
                } else {
                    (1.00_f32, 1.00_f32, 0.64_f32, 0.48_f32, -0.14_f32)
                };
                for k in 0..3 {
                    let a = rot0 + (k as f32 / 3.0) * TAU + whorl as f32 * (PI / 3.0);
                    let (rad, tang, p_along, p_up) = petal_frame(right, fwd, up, a, elev);
                    emit_sculpted_petal(
                        origin + rad * (s * (0.05 + whorl as f32 * 0.03)) + up * (s * 0.02),
                        p_along, tang, p_up,
                        s * lm, s * wm,
                        cup, rec, 0.30, 0.0, 0.0, 0.0, 0.44, true, 4, 5,
                        dark_blotch, petal_color, waxy_tip, 0.24,
                        smooth_n, smooth_w * 0.55, base_ao * (0.68 + whorl as f32 * 0.12),
                        phase, wind_w, flutter_w, verts, idxs,
                    );
                }
            }
            // Pale yellow-green central pistil
            let pistil_pts = [
                (origin + up * (s * 0.06), s * 0.065, [0.76, 0.82, 0.42], base_ao * 0.56),
                (origin + up * (s * 0.26), s * 0.055, [0.88, 0.90, 0.52], base_ao * 0.72),
                (origin + up * (s * 0.42), s * 0.075, [0.96, 0.94, 0.64], base_ao * 0.84),
            ];
            emit_flower_tube(&pistil_pts, 6, true, 0.10, 3.0, phase, wind_w, flutter_w, verts, idxs);
            // 6 dark-tipped stamens around the pistil
            for si in 0..6 {
                let a = rot0 + (si as f32 / 6.0) * TAU + 0.15;
                let rad = right * a.cos() + fwd * a.sin();
                let st_dir = (up * 0.94 + rad * 0.28).normalize_or(up);
                emit_stamen(
                    origin + up * (s * 0.08) + rad * (s * 0.09),
                    st_dir, rad, s * 0.34, s * 0.015, s * 0.036,
                    [0.92, 0.86, 0.58], [0.14, 0.10, 0.16],
                    base_ao * 0.74, phase, wind_w, flutter_w, verts, idxs,
                );
            }
            true
        }

        _ => false,
    }
}

// ============================================================================
// Shared Sculpted 3D Primitive Builders (Smooth Normals, Zero Seam Creases)
// ============================================================================

/// Builds a closed-in-U parametric surface `(segs+1) x (sides+1)` with smooth seam-wrapped
/// finite-difference normals. Assumes `v=0` is top pole (+Y) and `v=1` is bottom pole (-Y),
/// `u in [0..1]` sweeps `theta = u * TAU` (`x = cos, z = sin`), yielding outward CCW winding.
fn emit_param_surface<F>(
    sides: usize,
    segs: usize,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
    mut sample: F,
) where
    F: FnMut(f32, f32) -> (Vec3, [f32; 3], f32),
{
    let sides = sides.max(4);
    let segs = segs.max(3);
    let stride = sides + 1;
    let base_v = verts.len() as u32;

    let mut pos = vec![Vec3::ZERO; (segs + 1) * stride];
    let mut col = vec![[1.0f32; 3]; (segs + 1) * stride];
    let mut ao = vec![1.0f32; (segs + 1) * stride];

    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        for ix in 0..=sides {
            let u = if ix == sides { 0.0 } else { ix as f32 / sides as f32 };
            let (p, c, a) = sample(u, v);
            let idx = iy * stride + ix;
            pos[idx] = p;
            col[idx] = clamp_rgb(c);
            ao[idx] = a.clamp(0.32, 1.0);
        }
    }

    for iy in 0..=segs {
        let v = iy as f32 / segs as f32;
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let idx = iy * stride + ix;
            let n = if iy == 0 {
                // Smooth top pole normal from first ring below
                let p0 = pos[idx];
                let mut acc = Vec3::ZERO;
                for k in 0..sides {
                    let a = pos[stride + k] - p0;
                    let b = pos[stride + k + 1] - p0;
                    acc += a.cross(b);
                }
                if acc.length_squared() > 1e-8 {
                    let nn = acc.normalize_or(Vec3::Y);
                    if nn.y < 0.0 { -nn } else { nn }
                } else {
                    Vec3::Y
                }
            } else if iy == segs {
                let p0 = pos[idx];
                let mut acc = Vec3::ZERO;
                let prev_row = (segs - 1) * stride;
                for k in 0..sides {
                    let a = pos[prev_row + k + 1] - p0;
                    let b = pos[prev_row + k] - p0;
                    acc += a.cross(b);
                }
                if acc.length_squared() > 1e-8 {
                    let nn = acc.normalize_or(Vec3::NEG_Y);
                    if nn.y > 0.0 { -nn } else { nn }
                } else {
                    Vec3::NEG_Y
                }
            } else {
                let ix_l = if ix == 0 { sides - 1 } else { ix - 1 };
                let ix_r = if ix >= sides { 1 } else { ix + 1 };
                let du = pos[iy * stride + ix_r] - pos[iy * stride + ix_l];
                let dv = pos[(iy + 1) * stride + ix] - pos[(iy - 1) * stride + ix];
                du.cross(dv).normalize_or(Vec3::Y)
            };
            let c = col[idx];
            verts.push(Vertex {
                pos: pos[idx].to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [c[0], c[1], c[2], 1.0],
                wind: [0.0, 0.0, 0.0, ao[idx]],
            });
        }
    }

    let st_u32 = stride as u32;
    for iy in 0..segs as u32 {
        for ix in 0..sides as u32 {
            let a = base_v + iy * st_u32 + ix;
            idxs.extend_from_slice(&[a, a + 1, a + st_u32 + 1, a, a + st_u32 + 1, a + st_u32]);
        }
    }
}

/// Swept 3D organic curved tube for primitive stems, stalks, bananas, saguaro arms, chili pods, etc.
/// Supports optional radial ribbing (for cacti, cucumbers, bananas) and domed end caps.
#[allow(clippy::too_many_arguments)]
fn emit_prim_tube(
    pts: &[(Vec3, f32, [f32; 3], f32)],
    sides: usize,
    rib_count: f32,
    rib_amp: f32,
    valley_col_mul: f32,
    cap_start: bool,
    cap_end: bool,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    if pts.len() < 2 {
        return;
    }
    let sides = sides.max(4);
    let stride = sides + 1;
    let n_rings = pts.len();
    let base_v = verts.len() as u32;

    let mut pos_g = vec![Vec3::ZERO; n_rings * stride];
    let mut col_g = vec![[1.0f32; 3]; n_rings * stride];
    let mut ao_g = vec![1.0f32; n_rings * stride];
    let mut prev_n = Vec3::X;
    let mut frames = Vec::with_capacity(n_rings);

    for (ri, &(center, rad, base_c, base_ao)) in pts.iter().enumerate() {
        let tang = if ri == 0 {
            (pts[1].0 - center).normalize_or(Vec3::Y)
        } else if ri + 1 == n_rings {
            (center - pts[ri - 1].0).normalize_or(Vec3::Y)
        } else {
            (pts[ri + 1].0 - pts[ri - 1].0).normalize_or(Vec3::Y)
        };
        let (tt, nn, bb) = safe_frame(tang, prev_n);
        prev_n = nn;
        frames.push((tt, nn, bb));

        for si in 0..=sides {
            let u = if si == sides { 0.0 } else { si as f32 / sides as f32 };
            let a = u * TAU;
            let rib_w = if rib_count > 0.5 && rib_amp.abs() > 1e-5 {
                (a * rib_count).cos() // +1 on crest, -1 in valley
            } else {
                0.0
            };
            let r_eff = (rad * (1.0 + rib_amp * rib_w)).max(1e-4);
            let dir_r = nn * a.cos() + bb * a.sin();
            let p = center + dir_r * r_eff;
            let valley_f = (0.5 + 0.5 * rib_w).clamp(0.0, 1.0);
            let c = if rib_count > 0.5 {
                lerp_rgb(scale_rgb(base_c, valley_col_mul), base_c, valley_f)
            } else {
                base_c
            };
            let ao = if rib_count > 0.5 {
                (base_ao * (0.74 + 0.26 * valley_f)).clamp(0.32, 1.0)
            } else {
                base_ao.clamp(0.32, 1.0)
            };
            let idx = ri * stride + si;
            pos_g[idx] = p;
            col_g[idx] = clamp_rgb(c);
            ao_g[idx] = ao;
        }
    }

    for ri in 0..n_rings {
        let v = ri as f32 / (n_rings - 1).max(1) as f32;
        let (_, nn, bb) = frames[ri];
        for si in 0..=sides {
            let u = si as f32 / sides as f32;
            let idx = ri * stride + si;
            let si_l = if si == 0 { sides - 1 } else { si - 1 };
            let si_r = if si >= sides { 1 } else { si + 1 };
            let du = pos_g[ri * stride + si_r] - pos_g[ri * stride + si_l];
            let dv = pos_g[(ri + 1).min(n_rings - 1) * stride + si]
                - pos_g[ri.saturating_sub(1) * stride + si];
            let fallback = (nn * (u * TAU).cos() + bb * (u * TAU).sin()).normalize_or(nn);
            let n = du.cross(dv).normalize_or(fallback);
            let c = col_g[idx];
            verts.push(Vertex {
                pos: pos_g[idx].to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [c[0], c[1], c[2], 1.0],
                wind: [0.0, 0.0, 0.0, ao_g[idx]],
            });
        }
    }

    let st_u32 = stride as u32;
    for ri in 0..(n_rings - 1) as u32 {
        let r0 = base_v + ri * st_u32;
        let r1 = r0 + st_u32;
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[r0 + si, r0 + si + 1, r1 + si + 1, r0 + si, r1 + si + 1, r1 + si]);
        }
    }

    if cap_start {
        let (tt, _, _) = frames[0];
        let p0 = pts[0];
        let c_idx = verts.len() as u32;
        verts.push(Vertex {
            pos: (p0.0 - tt * (p0.1 * 0.35)).to_array(),
            normal: (-tt).to_array(),
            uv: [0.5, 0.0],
            color: [p0.2[0], p0.2[1], p0.2[2], 1.0],
            wind: [0.0, 0.0, 0.0, p0.3.clamp(0.32, 1.0)],
        });
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[c_idx, base_v + si + 1, base_v + si]);
        }
    }
    if cap_end {
        let (tt, _, _) = frames[n_rings - 1];
        let pe = pts[n_rings - 1];
        let c_idx = verts.len() as u32;
        verts.push(Vertex {
            pos: (pe.0 + tt * (pe.1 * 0.45)).to_array(),
            normal: tt.to_array(),
            uv: [0.5, 1.0],
            color: [pe.2[0], pe.2[1], pe.2[2], 1.0],
            wind: [0.0, 0.0, 0.0, pe.3.clamp(0.32, 1.0)],
        });
        let last_row = base_v + (n_rings - 1) as u32 * st_u32;
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[c_idx, last_row + si, last_row + si + 1]);
        }
    }
}

/// Compact oriented 3D ellipsoid (with single-triangle pole caps for lean poly counts).
#[allow(clippy::too_many_arguments)]
fn emit_prim_ellipsoid(
    center: Vec3,
    up: Vec3,
    right: Vec3,
    fwd: Vec3,
    rx: f32,
    ry: f32,
    rz: f32,
    sides: usize,
    segs: usize,
    bump_amp: f32,
    bump_seed: u32,
    bot_col: [f32; 3],
    top_col: [f32; 3],
    ao: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let sides = sides.max(5);
    let segs = segs.max(3);
    // Guarantee right x up = +fwd_rh so ellipsoid triangle winding is ALWAYS outward CCW
    let fwd_rh = if right.cross(up).dot(fwd) < 0.0 { -fwd } else { fwd };
    let top_idx = verts.len() as u32;
    let tc = clamp_rgb(top_col);
    let bc = clamp_rgb(bot_col);
    verts.push(Vertex {
        pos: (center + up * ry).to_array(),
        normal: up.to_array(),
        uv: [0.5, 0.0],
        color: [tc[0], tc[1], tc[2], 1.0],
        wind: [0.0, 0.0, 0.0, ao.clamp(0.35, 1.0)],
    });

    let ring_start = verts.len() as u32;
    let inner_rings = segs - 1;
    let stride = (sides + 1) as u32;
    for iy in 1..segs {
        let v = iy as f32 / segs as f32;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        let h01 = (0.5 + 0.5 * cp).clamp(0.0, 1.0);
        let row_c = lerp_rgb(bc, tc, h01);
        let row_ao = (ao * (0.68 + 0.32 * h01)).clamp(0.35, 1.0);
        for ix in 0..=sides {
            let u = ix as f32 / sides as f32;
            let th = u * TAU;
            let ct = th.cos();
            let st = th.sin();
            let b_val = if bump_amp > 1e-5 {
                let h = hash_f32(bump_seed ^ ((iy as u32) * 31 + (ix % sides) as u32 * 17));
                1.0 + bump_amp * (h * 2.0 - 1.0)
            } else {
                1.0
            };
            let p = center
                + right * (rx * sp * ct * b_val)
                + up * (ry * cp * b_val)
                + fwd_rh * (rz * sp * st * b_val);
            let n = (right * (sp * ct / rx.max(1e-5))
                + up * (cp / ry.max(1e-5))
                + fwd_rh * (sp * st / rz.max(1e-5)))
            .normalize_or(up);
            let c = if bump_amp > 1e-5 {
                scale_rgb(row_c, 0.94 + 0.14 * (b_val - 1.0) / bump_amp.max(0.05) * 0.5)
            } else {
                row_c
            };
            verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [c[0], c[1], c[2], 1.0],
                wind: [0.0, 0.0, 0.0, row_ao],
            });
        }
    }

    let bot_idx = verts.len() as u32;
    verts.push(Vertex {
        pos: (center - up * ry).to_array(),
        normal: (-up).to_array(),
        uv: [0.5, 1.0],
        color: [bc[0], bc[1], bc[2], 1.0],
        wind: [0.0, 0.0, 0.0, (ao * 0.65).clamp(0.32, 1.0)],
    });

    // Top fan
    for ix in 0..sides as u32 {
        idxs.extend_from_slice(&[top_idx, ring_start + ix + 1, ring_start + ix]);
    }
    // Middle quads
    for iy in 0..(inner_rings.saturating_sub(1)) as u32 {
        let r0 = ring_start + iy * stride;
        let r1 = r0 + stride;
        for ix in 0..sides as u32 {
            idxs.extend_from_slice(&[r0 + ix, r0 + ix + 1, r1 + ix + 1, r0 + ix, r1 + ix + 1, r1 + ix]);
        }
    }
    // Bottom fan
    let last_ring = ring_start + (inner_rings - 1) as u32 * stride;
    for ix in 0..sides as u32 {
        idxs.extend_from_slice(&[bot_idx, last_ring + ix, last_ring + ix + 1]);
    }
}

/// Solid 3D thick fleshy curved spoon leaf / succulent leaf / artichoke bract / pine scale / crown sword.
/// Uses a closed 4-point cross section (left margin, concave upper center, right margin, plump convex keel)
/// converging to a crisp pointed mucro tip! Guaranteed outward CCW winding & smooth normals.
#[allow(clippy::too_many_arguments)]
fn emit_fleshy_blade(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    max_wid: f32,
    thick: f32,
    spoon_peak_t: f32,
    curve_up: f32,
    cup_edge: f32,
    segs: usize,
    base_col: [f32; 3],
    mid_col: [f32; 3],
    tip_col: [f32; 3],
    under_mul: f32,
    base_ao: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    let segs = segs.max(2);
    let base_v = verts.len() as u32;
    let peak = spoon_peak_t.clamp(0.20, 0.85);

    // Emit `segs` rings of 4 vertices each (ordered around `along`: +side, +up, -side, -up => outward CCW!)
    for iv in 0..segs {
        let t = iv as f32 / segs as f32;
        // Smooth spoon/obovate/lanceolate width envelope peaking around `peak`
        let w_env = if t < peak {
            let k = safe_div(t, peak);
            0.44 + 0.56 * safe_pow((k * PI * 0.5).sin(), 0.72)
        } else {
            let k = safe_div(t - peak, 1.0 - peak);
            safe_pow((1.0 - k * k).max(0.0), 0.65).max(0.20)
        };
        let hw = max_wid * 0.5 * w_env;
        let th = thick * (1.0 - 0.52 * t * t).max(0.18);
        let bend = curve_up * len * t * t;
        let center = origin + along * (t * len) + up * bend;
        // Local up tilts slightly with longitudinal curve
        let loc_up = (up - along * (curve_up * t * 1.1)).normalize_or(up);
        let col_top = lerp_rgb3(base_col, mid_col, tip_col, t, 0.60);
        let col_edge = lerp_rgb(col_top, tip_col, 0.25 + 0.45 * t);
        let col_bot = scale_rgb(col_top, under_mul);
        let ao = (base_ao + (1.0 - base_ao) * safe_pow(t, 0.72)).clamp(0.35, 1.0);

        // 4 points around cross-section: 0: +side margin, 1: upper concave center, 2: -side margin, 3: bottom plump keel
        let ring = [
            (center + side * hw + loc_up * (th * cup_edge), (side * 0.85 + loc_up * 0.52).normalize_or(side), col_edge),
            (center + loc_up * (th * 0.08), loc_up, col_top),
            (center - side * hw + loc_up * (th * cup_edge), (-side * 0.85 + loc_up * 0.52).normalize_or(-side), col_edge),
            (center - loc_up * th, -loc_up, col_bot),
        ];
        for (pi, &(pos, n, col)) in ring.iter().enumerate() {
            verts.push(Vertex {
                pos: pos.to_array(),
                normal: n.to_array(),
                uv: [pi as f32 * 0.25, t],
                color: [col[0], col[1], col[2], 1.0],
                wind: [0.0, 0.0, 0.0, ao],
            });
        }
    }

    // Crisp pointed/mucro tip vertex
    let tip_idx = verts.len() as u32;
    let tip_pos = origin + along * len + up * (curve_up * len + thick * 0.16);
    let tip_n = (along * 0.72 + up * 0.68).normalize_or(along);
    let tc = clamp_rgb(tip_col);
    verts.push(Vertex {
        pos: tip_pos.to_array(),
        normal: tip_n.to_array(),
        uv: [0.5, 1.0],
        color: [tc[0], tc[1], tc[2], 1.0],
        wind: [0.0, 0.0, 0.0, 1.0],
    });

    // Connect rings (4 quads per segment)
    for iv in 0..(segs - 1) as u32 {
        let r0 = base_v + iv * 4;
        let r1 = r0 + 4;
        for k in 0..4u32 {
            let kn = (k + 1) % 4;
            idxs.extend_from_slice(&[r0 + k, r0 + kn, r1 + kn, r0 + k, r1 + kn, r1 + k]);
        }
    }
    // Connect final ring to pointed tip (4 triangles)
    let last_r = base_v + (segs - 1) as u32 * 4;
    for k in 0..4u32 {
        let kn = (k + 1) % 4;
        idxs.extend_from_slice(&[last_r + k, last_r + kn, tip_idx]);
    }
}

/// True 3D closed plump spatulate/obovate succulent leaf shell (`18`-point C-infinity smooth
/// rounded perimeter x `12` longitudinal rings): 100% razor-smooth outer margins with ZERO
/// polygonal faceting, plump turgid flesh, rich luminous pale jade-sage glaucous farina
/// (`[0.36, 0.52, 0.47]` -> `[0.48, 0.62, 0.54]`), and a crisp delicate translucent rose-crimson
/// marginal edge line (ZERO blotchy brown smears, ZERO opaque dew spheres!).
#[allow(clippy::too_many_arguments)]
fn emit_succulent_spoon_leaf(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    max_wid: f32,
    thick: f32,
    curve_up: f32,
    outer_frac: f32,
    leaf_seed: u32,
    base_sage: [f32; 3],
    farina_upper: [f32; 3],
    under_sage: [f32; 3],
    mucro_rose: [f32; 3],
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const T_STOPS: [f32; 12] = [0.0, 0.10, 0.22, 0.35, 0.48, 0.60, 0.71, 0.80, 0.88, 0.935, 0.972, 0.992];
    let n_rings = T_STOPS.len();
    const CS_SIDES: usize = 18;
    let stride = CS_SIDES + 1;
    let base_v = verts.len() as u32;

    let mut pos_g = vec![Vec3::ZERO; n_rings * stride];
    let mut col_g = vec![[1.0f32; 3]; n_rings * stride];
    let mut ao_g = vec![1.0f32; n_rings * stride];
    let mut fall_n = vec![Vec3::Y; n_rings * stride];

    let s_ph0 = hash_f32(leaf_seed ^ 0x41C6_4E6D) * TAU;
    let s_ph1 = hash_f32(leaf_seed.wrapping_mul(17) ^ 0x9E37_79B9) * TAU;
    // Gentle organic per-leaf asymmetry & natural cupping variation
    let asym_lr = (hash_f32(leaf_seed ^ 0x3E11_A409) - 0.5) * 0.10;
    let lat_sway = (hash_f32(leaf_seed ^ 0x6F23_B117) - 0.5) * 0.065;
    let cup_var = 0.88 + 0.24 * hash_f32(leaf_seed ^ 0x9135_C223);
    let leaf_blush = 0.55 + 0.45 * safe_pow(hash_f32(leaf_seed ^ 0x7711_D331), 0.78);
    let cool_jade = [0.30, 0.47, 0.42];
    let rim_translucent_rose = [0.64, 0.26, 0.30];

    for (ri, &t) in T_STOPS.iter().enumerate() {
        let w_env = if t < 0.65 {
            let k = safe_div(t, 0.65);
            0.42 + 0.58 * safe_pow((k * PI * 0.5).sin().max(0.0), 0.70)
        } else if t < 0.965 {
            let k = safe_div(t - 0.65, 0.315).clamp(0.0, 1.0);
            (0.11 + 0.89 * safe_pow((1.0 - k * k).max(0.0), 0.45)).clamp(0.10, 1.0)
        } else {
            let k = safe_div(t - 0.965, 0.035).clamp(0.0, 1.0);
            (0.11 * (1.0 - k * 0.72)).max(0.026)
        };
        // Ultra-smooth gentle organic margin contour (ZERO polygonal jaggedness!)
        let edge_wav = 1.0 + (0.020 + 0.014 * outer_frac) * (t * 6.0 + s_ph0).sin() * safe_pow(t, 0.82);
        let hw = max_wid * 0.5 * w_env * edge_wav;
        let th_env = (1.0 - 0.18 * t * t) * safe_pow((1.0 - safe_pow(t, 5.2)).max(0.06), 0.36);
        let th = (thick * th_env).max(0.0028);
        let bend = curve_up * len * safe_pow(t, 1.88);
        let sway_off = max_wid * lat_sway * (t * PI * 0.90).sin();
        let center = origin + along * (t * len) + side * sway_off + up * bend;
        let loc_up = (up - along * (curve_up * 1.50 * safe_pow(t, 0.88))).normalize_or(up);
        let axil_ao = ((0.36 + 0.64 * safe_pow(t, 0.58)) * (0.58 + 0.42 * outer_frac)).clamp(0.36, 1.0);

        for ix in 0..=CS_SIDES {
            let u = if ix == CS_SIDES { 0.0 } else { ix as f32 / CS_SIDES as f32 };
            let a = u * TAU;
            let ca = a.cos();
            let sa = a.sin();
            let side_asym = 1.0 + asym_lr * ca;
            let ca_s = ca.signum() * safe_pow(ca.abs(), 0.95);
            let x_l = hw * ca_s * side_asym;
            // Plump fleshy rounded-margin spoon cross-section: gentle concave upper hollow + full convex dorsal keel
            let cup_dip = th * 0.22 * cup_var * (1.0 - ca * ca) * safe_pow(sa.max(0.0), 1.35) * (1.0 - 0.28 * t);
            let keel_bulge = th * 0.24 * (1.0 - ca * ca) * safe_pow((-sa).max(0.0), 1.30);
            let edge_ripple_y = th * 0.032 * ca.abs() * (t * 7.5 + a * 2.0 + s_ph1).sin() * safe_pow(t, 1.1);
            let y_l = th * sa * (0.62 - 0.38 * sa) - cup_dip - keel_bulge + edge_ripple_y;

            let loc_n = (side * ca + loc_up * sa).normalize_or(loc_up);
            let mut p = center + side * x_l + loc_up * y_l;
            if p.y < 0.005 {
                p.y = 0.005;
            }

            // Silky powdery glaucous farina pale jade-sage shading (ZERO muddy brown smears!)
            let farina_mottle = (0.5
                + 0.26 * (t * 6.5 + s_ph0).sin() * (a * 2.0 + s_ph1).cos()
                + 0.16 * (t * 11.0 - a * 3.0 + s_ph0).cos())
                .clamp(0.0, 1.0);
            let soft_bloom_var = (0.5 + 0.5 * (t * 5.2 + s_ph1).sin() * (a * 1.5 - s_ph0).cos()).clamp(0.0, 1.0);
            let top_blend = (0.5 + 0.5 * (sa * 2.4).tanh()).clamp(0.0, 1.0);
            let mut upper_col = lerp_rgb(
                base_sage,
                farina_upper,
                (0.28 + 0.56 * safe_pow(t, 0.62) + 0.16 * farina_mottle).clamp(0.0, 1.0),
            );
            upper_col = lerp_rgb(upper_col, cool_jade, (soft_bloom_var * 0.18 * (0.3 + 0.7 * outer_frac)).clamp(0.0, 0.20));
            let lower_col = lerp_rgb(scale_rgb(base_sage, 0.90), under_sage, safe_pow(t, 0.68));
            let mut face_col = lerp_rgb(lower_col, upper_col, top_blend);

            // Subtle organic dusty-rose blush confined delicately to the apical mucro point & faint tip edge (ZERO neon-pink outline!)
            let edge_band = safe_pow(safe_div((ca.abs() - 0.84).max(0.0), 0.16), 2.0);
            let edge_reach = safe_pow(safe_div((t - 0.68).max(0.0), 0.32), 1.35);
            let edge_mod = 0.55 + 0.45 * (0.5 + 0.5 * (t * 8.0 + s_ph0).sin());
            let margin_line = edge_band * edge_reach * edge_mod * (0.35 + 0.65 * outer_frac) * leaf_blush;
            let mucro_tip = safe_pow(safe_div((t - 0.91).max(0.0), 0.09), 2.1) * (0.45 + 0.55 * leaf_blush);
            let outer_rim_hl = safe_pow(safe_div((ca.abs() - 0.90).max(0.0), 0.10), 1.6);
            let blush_col = lerp_rgb(mucro_rose, rim_translucent_rose, (outer_rim_hl * 0.45).clamp(0.0, 0.55));
            let rose_w = (margin_line * 0.22 + mucro_tip * 0.58).clamp(0.0, 0.66);
            face_col = lerp_rgb(face_col, blush_col, rose_w);

            // Luminous translucent marginal AO lift along the rose edge
            let side_ao = (axil_ao * (0.88 + 0.12 * top_blend) + 0.12 * margin_line).clamp(0.34, 1.0);

            let idx = ri * stride + ix;
            pos_g[idx] = p;
            col_g[idx] = clamp_rgb(face_col);
            ao_g[idx] = side_ao;
            fall_n[idx] = loc_n;
        }
    }

    for ri in 0..n_rings {
        let t = T_STOPS[ri];
        for ix in 0..=CS_SIDES {
            let u = ix as f32 / CS_SIDES as f32;
            let idx = ri * stride + ix;
            let ix_l = if ix == 0 { CS_SIDES - 1 } else { ix - 1 };
            let ix_r = if ix >= CS_SIDES { 1 } else { ix + 1 };
            let du = pos_g[ri * stride + ix_r] - pos_g[ri * stride + ix_l];
            let dv = pos_g[(ri + 1).min(n_rings - 1) * stride + ix]
                - pos_g[ri.saturating_sub(1) * stride + ix];
            let n = du.cross(dv).normalize_or(fall_n[idx]);
            let c = col_g[idx];
            verts.push(Vertex {
                pos: pos_g[idx].to_array(),
                normal: n.to_array(),
                uv: [u, t],
                color: [c[0], c[1], c[2], 1.0],
                wind: [0.0, 0.0, 0.0, ao_g[idx]],
            });
        }
    }

    let st_u32 = stride as u32;
    for ri in 0..(n_rings - 1) as u32 {
        let r0 = base_v + ri * st_u32;
        let r1 = r0 + st_u32;
        for ix in 0..CS_SIDES as u32 {
            idxs.extend_from_slice(&[r0 + ix, r0 + ix + 1, r1 + ix + 1, r0 + ix, r1 + ix + 1, r1 + ix]);
        }
    }

    // Crisp tiny translucent rose-crimson apical mucro tip (ZERO blotchy brown dry blob!)
    let tip_idx = verts.len() as u32;
    let mut tip_pos = origin + along * len + side * (max_wid * lat_sway * 0.25) + up * (curve_up * len + thick * 0.02);
    if tip_pos.y < 0.006 {
        tip_pos.y = 0.006;
    }
    let tip_n = (along * 0.80 + up * 0.60).normalize_or(along);
    let tc = clamp_rgb(lerp_rgb(
        farina_upper,
        rim_translucent_rose,
        (0.45 + 0.45 * leaf_blush * (0.55 + 0.45 * outer_frac)).clamp(0.35, 0.90),
    ));
    verts.push(Vertex {
        pos: tip_pos.to_array(),
        normal: tip_n.to_array(),
        uv: [0.5, 1.0],
        color: [tc[0], tc[1], tc[2], 1.0],
        wind: [0.0, 0.0, 0.0, 0.98],
    });
    let last_r = base_v + (n_rings - 1) as u32 * st_u32;
    for ix in 0..CS_SIDES as u32 {
        idxs.extend_from_slice(&[last_r + ix, last_r + ix + 1, tip_idx]);
    }

    // Closed base cap at t = 0
    let base_c_idx = verts.len() as u32;
    let bc = scale_rgb(base_sage, 0.78);
    verts.push(Vertex {
        pos: origin.to_array(),
        normal: (-along).to_array(),
        uv: [0.5, 0.0],
        color: [bc[0], bc[1], bc[2], 1.0],
        wind: [0.0, 0.0, 0.0, 0.34],
    });
    for ix in 0..CS_SIDES as u32 {
        idxs.extend_from_slice(&[base_c_idx, base_v + ix + 1, base_v + ix]);
    }
}

/// Irregular softly curled shriveled dried basal leaf (`SEG_U = 6, SEG_V = 8`) with organic
/// lateral hook, cupped spoon curl, rounded shriveled tip, and varied parchment-olive-tan drying
/// tones tucked casually beneath the Echeveria rosette (NEVER tidy identical brown triangles!).
#[allow(clippy::too_many_arguments)]
fn emit_withered_basal_leaf(
    origin: Vec3,
    along: Vec3,
    side: Vec3,
    up: Vec3,
    len: f32,
    wid: f32,
    seed: u32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEG_U: usize = 6;
    const SEG_V: usize = 8;
    const STRIDE: usize = SEG_U + 1;
    let ph = hash_f32(seed ^ 0x51A3_29B7) * TAU;
    let twist_s = (hash_f32(seed.wrapping_mul(19) + 5) - 0.5) * 1.15;
    let side_hook = (hash_f32(seed.wrapping_mul(43) + 13) - 0.5) * 0.48;
    let curl_mode = hash_f32(seed.wrapping_mul(31) + 9);
    // Varied curl: some curl gently upward, some fold softly inward/downward along the pebbles
    let tip_curl = -0.05 + 0.24 * curl_mode;
    let cup_str = 0.22 + 0.24 * hash_f32(seed.wrapping_mul(59) + 17);
    let drying_stage = hash_f32(seed.wrapping_mul(71) + 23);
    // Natural range from semi-dry olive-buff to warm parchment-tan (NO uniform dark brown wedges!)
    let col_base = lerp_rgb([0.34, 0.34, 0.22], [0.36, 0.28, 0.19], drying_stage);
    let col_mid = lerp_rgb([0.46, 0.42, 0.29], [0.50, 0.40, 0.27], drying_stage);
    let col_tip = lerp_rgb([0.42, 0.34, 0.22], [0.54, 0.46, 0.34], drying_stage);

    let mut pos_g = [Vec3::ZERO; (SEG_V + 1) * STRIDE];
    let mut col_g = [[1.0f32; 3]; (SEG_V + 1) * STRIDE];
    let mut ao_g = [0.5f32; (SEG_V + 1) * STRIDE];

    for iv in 0..=SEG_V {
        let v = iv as f32 / SEG_V as f32;
        // Softly rounded shriveled spoon silhouette (broad mid-belly, soft rounded curled end — NOT sharp triangle!)
        let v_eff = 0.10 + 0.82 * v;
        let spoon_w = safe_pow((v_eff * PI).sin().max(0.0), 0.52) * (0.86 + 0.18 * (v * 7.5 + ph).sin());
        let w_eff = (spoon_w * (0.62 + 0.38 * (v * PI * 0.5).sin())).clamp(0.16, 1.0);
        let tw = twist_s * safe_pow(v, 1.15);
        let loc_side = (side * tw.cos() + up * tw.sin()).normalize_or(side);
        let loc_up = along.cross(loc_side).normalize_or(up);
        let hook_off = side * (len * side_hook * safe_pow(v, 1.85));
        let arch_y = -len * 0.05 * (v * PI * 0.80).sin() + len * tip_curl * safe_pow(v, 2.2);
        let row_c = lerp_rgb3(col_base, col_mid, col_tip, v, 0.52);
        let ao = (0.48 + 0.36 * v).clamp(0.42, 0.88);

        for iu in 0..=SEG_U {
            let u = iu as f32 / SEG_U as f32;
            let cx = (u - 0.5) * 2.0;
            let x_off = cx * (wid * 0.5) * w_eff;
            let crown_r = -len * 0.065 * cx * cx * safe_pow(v, 2.0);
            let crinkle = wid * cup_str * cx * cx * (0.35 + 0.65 * v)
                + wid * 0.042 * (v * 10.5 + cx * 3.0 + ph).sin() * v;
            let mut p = origin + along * (v * len + crown_r) + hook_off + loc_side * x_off + loc_up * (arch_y + crinkle);
            if p.y < 0.003 {
                p.y = 0.003;
            }
            let idx = iv * STRIDE + iu;
            pos_g[idx] = p;
            col_g[idx] = scale_rgb(row_c, 0.88 + 0.18 * (0.5 + 0.5 * (v * 9.0 + cx * 2.5 + ph).cos()));
            ao_g[idx] = ao;
        }
    }

    for side_pass in 0..2 {
        let flip = side_pass == 1;
        let base_v = verts.len() as u32;
        for iv in 0..=SEG_V {
            for iu in 0..=SEG_U {
                let idx = iv * STRIDE + iu;
                let pl = pos_g[iv * STRIDE + iu.saturating_sub(1)];
                let pr = pos_g[iv * STRIDE + (iu + 1).min(SEG_U)];
                let pb = pos_g[iv.saturating_sub(1) * STRIDE + iu];
                let pt = pos_g[(iv + 1).min(SEG_V) * STRIDE + iu];
                let n_raw = (pt - pb).cross(pr - pl).normalize_or(up);
                let n = if flip { -n_raw } else { n_raw };
                let p = pos_g[idx] + n_raw * (if flip { -0.0010 } else { 0.0010 });
                let c = if flip { scale_rgb(col_g[idx], 0.84) } else { col_g[idx] };
                verts.push(Vertex {
                    pos: p.to_array(),
                    normal: n.to_array(),
                    uv: [iu as f32 / SEG_U as f32, iv as f32 / SEG_V as f32],
                    color: [c[0], c[1], c[2], 1.0],
                    wind: [0.0, 0.0, 0.0, ao_g[idx]],
                });
            }
        }
        let st_u32 = STRIDE as u32;
        for iv in 0..SEG_V as u32 {
            let r0 = base_v + iv * st_u32;
            let r1 = r0 + st_u32;
            for iu in 0..SEG_U as u32 {
                let a = r0 + iu;
                let b = a + 1;
                let c = r1 + iu + 1;
                let d = r1 + iu;
                if flip {
                    idxs.extend_from_slice(&[a, b, c, a, c, d]);
                } else {
                    idxs.extend_from_slice(&[a, c, b, a, d, c]);
                }
            }
        }
    }
}

/// Multi-scale irregular crumbly warm-ivory universal-veil crust fragment for *Amanita muscaria*!
/// Crisp irregular 7-sided flaky crust with split-normal bevel separating pale buff undersides/edges
/// (`[0.78, 0.70, 0.56]`) from the dry cracked creamy warm-ivory top plateau (`[0.94, 0.90, 0.80]`),
/// snugly embedded into cap or volva curvature (ZERO smooth rounded grey clay blobs!).
#[allow(clippy::too_many_arguments)]
fn emit_crumbly_velum_wart(
    surf_pos: Vec3,
    surf_n: Vec3,
    wr: Vec3,
    wf: Vec3,
    w_rad: f32,
    h_flat: f32,
    curv_drop: f32,
    seed: u32,
    base_buff: [f32; 3],
    crust_ivory: [f32; 3],
    ao: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SIDES: usize = 7;
    let ax = 0.68 + 0.62 * hash_f32(seed.wrapping_mul(31) ^ 0x51A3);
    let az = safe_div(1.0, ax.max(0.58));
    let rot_patch = hash_f32(seed.wrapping_mul(17) ^ 0x2B19) * TAU;
    let cr = rot_patch.cos();
    let sr = rot_patch.sin();
    let wf_rh = if wr.cross(wf).dot(surf_n) < 0.0 { -wf } else { wf };
    let pr = wr * cr + wf_rh * sr;
    let pf = -wr * sr + wf_rh * cr;

    let mut p0_arr = [Vec3::ZERO; SIDES];
    let mut p1_arr = [Vec3::ZERO; SIDES];
    let mut n_side = [Vec3::Y; SIDES];

    // Subtle flaky plateau tilt & slight rough crumbly crown irregularity
    let tilt_r = (hash_f32(seed ^ 0x4E11) - 0.5) * 0.24;
    let tilt_f = (hash_f32(seed ^ 0x7A23) - 0.5) * 0.24;
    let top_n_base = (surf_n + pr * tilt_r + pf * tilt_f).normalize_or(surf_n);
    let center_off = pr * ((hash_f32(seed + 71) - 0.5) * w_rad * 0.16)
        + pf * ((hash_f32(seed + 83) - 0.5) * w_rad * 0.16);
    let center_h = h_flat * (0.94 + 0.22 * hash_f32(seed + 97));
    let p_center = surf_pos + center_off + surf_n * center_h;

    for k in 0..SIDES {
        let ku = k as u32;
        let ka = (k as f32 / SIDES as f32) * TAU + (hash_f32(seed + ku * 13) - 0.5) * 0.26;
        let irreg = 0.58 + 0.74 * hash_f32(seed.wrapping_mul(43) + ku * 29 + 7);
        let rk = w_rad * irreg;
        let off = pr * (ka.cos() * ax) + pf * (ka.sin() * az);
        let out_dir = off.normalize_or(wr);

        let drop0 = 0.0025 + curv_drop * rk * rk;
        p0_arr[k] = surf_pos + off * rk - surf_n * drop0;
        n_side[k] = (out_dir * 0.86 + surf_n * 0.50).normalize_or(out_dir);

        // Crisp irregular crumbly flaky shoulder edge (slightly jagged top plateau rim)
        let top_r = rk * (0.74 + 0.16 * hash_f32(seed + ku * 37 + 13));
        let h_rim = h_flat * (0.72 + 0.34 * hash_f32(seed.wrapping_mul(53) + ku * 17 + 11));
        p1_arr[k] = surf_pos + off * top_r + surf_n * (h_rim - curv_drop * top_r * top_r * 0.85);
    }

    // 1. Crisp crumbly vertical/beveled side skirt ring (shared base + shoulder rings: 14 verts)
    let side_base_v = verts.len() as u32;
    let ao_base = (ao * 0.84).clamp(0.74, 0.96);
    let ao_rim = (ao * 0.94).clamp(0.82, 1.0);
    for k in 0..SIDES {
        let sh = 0.94 + 0.10 * hash_f32(seed + k as u32 * 41 + 3);
        let c_bot = clamp_rgb(scale_rgb(base_buff, sh));
        let c_sho = clamp_rgb(scale_rgb(lerp_rgb(base_buff, crust_ivory, 0.70), sh));
        verts.push(Vertex {
            pos: p0_arr[k].to_array(),
            normal: n_side[k].to_array(),
            uv: [k as f32 / SIDES as f32, 0.0],
            color: [c_bot[0], c_bot[1], c_bot[2], 1.0],
            wind: [0.0, 0.0, 0.0, ao_base],
        });
        verts.push(Vertex {
            pos: p1_arr[k].to_array(),
            normal: n_side[k].to_array(),
            uv: [k as f32 / SIDES as f32, 1.0],
            color: [c_sho[0], c_sho[1], c_sho[2], 1.0],
            wind: [0.0, 0.0, 0.0, ao_rim],
        });
    }
    for k in 0..SIDES as u32 {
        let kn = (k + 1) % SIDES as u32;
        let b0 = side_base_v + k * 2;
        let t0 = b0 + 1;
        let b1 = side_base_v + kn * 2;
        let t1 = b1 + 1;
        idxs.extend_from_slice(&[b0, b1, t1, b0, t1, t0]);
    }

    // 2. Crisp dry warm-ivory flaky top plateau (split normal from side skirt => flaky crust, NOT clay blob!)
    let top_center_v = verts.len() as u32;
    let c_center = clamp_rgb(scale_rgb(crust_ivory, 0.98 + 0.04 * hash_f32(seed + 23)));
    let ao_top = ao.clamp(0.88, 1.0);
    verts.push(Vertex {
        pos: p_center.to_array(),
        normal: top_n_base.to_array(),
        uv: [0.5, 0.5],
        color: [c_center[0], c_center[1], c_center[2], 1.0],
        wind: [0.0, 0.0, 0.0, ao_top],
    });
    for k in 0..SIDES {
        let c_edge = clamp_rgb(scale_rgb(crust_ivory, 0.93 + 0.09 * hash_f32(seed + k as u32 * 67 + 9)));
        let n_top = (top_n_base * 0.85 + n_side[k] * 0.15).normalize_or(top_n_base);
        verts.push(Vertex {
            pos: p1_arr[k].to_array(),
            normal: n_top.to_array(),
            uv: [0.5, 0.5],
            color: [c_edge[0], c_edge[1], c_edge[2], 1.0],
            wind: [0.0, 0.0, 0.0, (ao_top * 0.96).clamp(0.84, 1.0)],
        });
    }
    for k in 0..SIDES as u32 {
        let kn = (k + 1) % SIDES as u32;
        idxs.extend_from_slice(&[top_center_v, top_center_v + 1 + k, top_center_v + 1 + kn]);
    }
}

/// Delicate, slender, gracefully curling tapered green tomato calyx sepal (`SEGS = 9`,
/// `wid_max ~ 0.06 * rxy`) hugging tightly over the glossy smooth fruit shoulder before
/// gently lifting into a crisp fine pointed tip (ZERO thick chunky star blocks!).
#[allow(clippy::too_many_arguments)]
fn emit_curly_tomato_sepal(
    fruit_center: Vec3,
    c_up: Vec3,
    rad: Vec3,
    side: Vec3,
    rxy: f32,
    ry: f32,
    slen_frac: f32,
    wid_max: f32,
    curl_lat: f32,
    tip_curl_up: f32,
    verts: &mut Vec<Vertex>,
    idxs: &mut Vec<u32>,
) {
    const SEGS: usize = 9;
    let base_v = verts.len() as u32;
    let col_base = [0.15, 0.36, 0.08];
    let col_mid = [0.22, 0.48, 0.12];
    let col_tip = [0.28, 0.54, 0.14];

    // Hug tightly over the taut glossy tomato shoulder, then gracefully curl the fine slender tip!
    let mut spine = [Vec3::ZERO; SEGS + 1];
    for iv in 0..=SEGS {
        let t = iv as f32 / SEGS as f32;
        let r_out = rxy * (0.025 + t * slen_frac);
        let rn = safe_div(r_out, rxy * 1.02).clamp(0.0, 0.95);
        // Closely tracks the smooth oblate shoulder dome + recessed dimple transition
        let y_dome = ry * safe_pow((1.0 - rn * rn).max(0.05), 0.50);
        let dimple_tuck = if t < 0.22 {
            -ry * 0.075 * safe_pow(1.0 - safe_div(t, 0.22), 1.6)
        } else {
            0.0
        };
        let hug_clear = ry * (0.016 + 0.022 * (t * PI * 0.85).sin());
        let reflex = rxy * tip_curl_up * safe_pow(safe_div((t - 0.56).max(0.0), 0.44), 1.85);
        let lat_s = rxy * curl_lat * safe_pow(t, 1.45) * (t * PI * 1.10).sin();
        spine[iv] = fruit_center + rad * r_out + side * lat_s + c_up * (y_dome + dimple_tuck + hug_clear + reflex);
    }

    for iv in 0..SEGS {
        let t = iv as f32 / SEGS as f32;
        let tang = (spine[iv + 1] - spine[iv.saturating_sub(1)]).normalize_or(rad);
        let loc_side = (side - tang * side.dot(tang)).normalize_or(side);
        let loc_up = tang.cross(loc_side).normalize_or(c_up);
        // Delicate linear-lanceolate taper down to needle-fine tip
        let w_env = (1.0 - safe_pow(t, 0.78) * 0.92).max(0.06);
        let hw = wid_max * 0.5 * w_env;
        let th = wid_max * 0.22 * (1.0 - 0.65 * t).max(0.14);
        let c_top = lerp_rgb3(col_base, col_mid, col_tip, t, 0.50);
        let c_edge = lerp_rgb(c_top, col_tip, 0.24);
        let c_bot = scale_rgb(c_top, 0.76);
        let ao = (0.76 + 0.24 * safe_pow(t, 0.60)).clamp(0.72, 1.0);
        let center = spine[iv];

        let ring = [
            (center + loc_side * hw + loc_up * (th * 0.14), (loc_side * 0.86 + loc_up * 0.50).normalize_or(loc_side), c_edge),
            (center + loc_up * (th * 0.58), loc_up, c_top),
            (center - loc_side * hw + loc_up * (th * 0.14), (-loc_side * 0.86 + loc_up * 0.50).normalize_or(-loc_side), c_edge),
            (center - loc_up * (th * 0.74), -loc_up, c_bot),
        ];
        for (pi, &(pos, n, col)) in ring.iter().enumerate() {
            verts.push(Vertex {
                pos: pos.to_array(),
                normal: n.to_array(),
                uv: [pi as f32 * 0.25, t],
                color: [col[0], col[1], col[2], 1.0],
                wind: [0.0, 0.0, 0.0, ao],
            });
        }
    }

    let tip_idx = verts.len() as u32;
    let tip_tang = (spine[SEGS] - spine[SEGS - 1]).normalize_or(rad);
    verts.push(Vertex {
        pos: spine[SEGS].to_array(),
        normal: tip_tang.to_array(),
        uv: [0.5, 1.0],
        color: [col_tip[0], col_tip[1], col_tip[2], 1.0],
        wind: [0.0, 0.0, 0.0, 1.0],
    });

    for iv in 0..(SEGS - 1) as u32 {
        let r0 = base_v + iv * 4;
        let r1 = r0 + 4;
        for k in 0..4u32 {
            let kn = (k + 1) % 4;
            idxs.extend_from_slice(&[r0 + k, r0 + kn, r1 + kn, r0 + k, r1 + kn, r1 + k]);
        }
    }
    let last_r = base_v + (SEGS - 1) as u32 * 4;
    for k in 0..4u32 {
        let kn = (k + 1) % 4;
        idxs.extend_from_slice(&[last_r + k, last_r + kn, tip_idx]);
    }
}

// ============================================================================
// PART 2: 22 Sculpted 3D Botanical Primitives (21 Extra + Garden Tomato Truss)
// ============================================================================

pub(crate) fn build_extra_primitive(prim: PrimitiveType, tint: [f32; 3]) -> Option<(Vec<Vertex>, Vec<u32>)> {
    match prim {
        PrimitiveType::Apple => Some(build_apple_mesh(tint)),
        PrimitiveType::Citrus => Some(build_citrus_mesh(tint)),
        PrimitiveType::GrapeCluster => Some(build_grape_cluster_mesh(tint)),
        PrimitiveType::BananaBunch => Some(build_banana_bunch_mesh(tint)),
        PrimitiveType::Pineapple => Some(build_pineapple_mesh(tint)),
        PrimitiveType::Eggplant => Some(build_eggplant_mesh(tint)),
        PrimitiveType::ChiliPepper => Some(build_chili_pepper_mesh(tint)),
        PrimitiveType::Cucumber => Some(build_cucumber_mesh(tint)),
        PrimitiveType::Broccoli => Some(build_broccoli_mesh(tint)),
        PrimitiveType::Artichoke => Some(build_artichoke_mesh(tint)),
        PrimitiveType::Radish => Some(build_radish_mesh(tint)),
        PrimitiveType::Onion => Some(build_onion_mesh(tint)),
        PrimitiveType::Fig => Some(build_fig_mesh(tint)),
        PrimitiveType::Pomegranate => Some(build_pomegranate_mesh(tint)),
        PrimitiveType::CherryPair => Some(build_cherry_pair_mesh(tint)),
        PrimitiveType::PineCone => Some(build_pine_cone_mesh(tint)),
        PrimitiveType::SaguaroCactus => Some(build_saguaro_cactus_mesh(tint)),
        PrimitiveType::PricklyPear => Some(build_prickly_pear_mesh(tint)),
        PrimitiveType::BarrelCactus => Some(build_barrel_cactus_mesh(tint)),
        PrimitiveType::EcheveriaRosette => Some(build_echeveria_rosette_mesh(tint)),
        PrimitiveType::MushroomCap => Some(build_mushroom_cap_mesh(tint)),
        PrimitiveType::Tomato => Some(build_tomato_truss_mesh(tint)),
        _ => None,
    }
}

/// 22. Gracefully arching 5-fruit Garden Tomato Truss:
/// - Slender organically tapering arching raceme pedicel vine (`r = 0.015 -> 0.006`, curving
///   smoothly from attachment origin `(0, 0, 0)` outward & downward with ZERO blunt vertical
///   cylinder sticks sticking upward above the fruits!) + slender curved individual fruit pedicels
///   with subtle abscission knuckles joining each tomato cleanly!
/// - 5 plump, taut, smooth subtly-oblate garden tomatoes (`28 x 18` high-res smooth spheres with
///   tiny `1.8%` natural organic asymmetry — ZERO blobby pumpkin ribbing!)
/// - Authentic acropetal ripening progression: 3 glossy rich crimson-scarlet ripe fruits
///   (`[0.78, 0.032, 0.015]`), 1 warm orange-red turning fruit (`[0.86, 0.14, 0.02]`), and
///   1 crisp sunlit glossy green unripe fruit (`[0.34, 0.54, 0.10]`) with pale green-shoulder speckling!
/// - Delicate slender gracefully curling tapered green calyx sepals (`width ~ 0.06 * r`) hugging
///   tightly over every glossy fruit shoulder!
fn build_tomato_truss_mesh(_tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(5600);
    let mut idxs = Vec::with_capacity(24000);

    let stem_dark = [0.16, 0.36, 0.09];
    let stem_mid = [0.22, 0.46, 0.12];
    let stem_tip = [0.28, 0.52, 0.15];

    // 1. Slender, gracefully curving, organically tapering arching raceme pedicel vine
    //    (`r = 0.015 -> 0.006`, sweeping smoothly from `(0, 0, 0)` outward & downward — ZERO blunt sticks!)
    let raceme = [
        (Vec3::new( 0.000,  0.000,  0.000), 0.0150, stem_dark, 0.84),
        (Vec3::new( 0.020, -0.020,  0.070), 0.0142, stem_mid,  0.86),
        (Vec3::new( 0.040, -0.070,  0.120), 0.0132, stem_mid,  0.86),
        (Vec3::new( 0.030, -0.160,  0.150), 0.0120, stem_mid,  0.84),
        (Vec3::new( 0.000, -0.260,  0.170), 0.0106, stem_mid,  0.82),
        (Vec3::new(-0.030, -0.360,  0.165), 0.0092, stem_tip,  0.84),
        (Vec3::new(-0.050, -0.440,  0.150), 0.0076, stem_tip,  0.86),
        (Vec3::new(-0.062, -0.500,  0.135), 0.0060, stem_tip,  0.88),
        (Vec3::new(-0.068, -0.535,  0.128), 0.0032, stem_tip,  0.90),
    ];
    emit_prim_tube(&raceme, 8, 0.0, 0.0, 1.0, true, true, &mut verts, &mut idxs);

    // Authentic realistic ripening progression (NO muddy mustard-yellow!):
    // 3 glossy rich crimson-scarlet ripe + 1 warm orange-red turning + 1 crisp sunlit glossy green unripe!
    let stage_colors: [[f32; 3]; 5] = [
        [0.78, 0.032, 0.015], // proximal #0: glossy rich crimson-scarlet (ripe)
        [0.78, 0.032, 0.015], // proximal #1: glossy rich crimson-scarlet (ripe)
        [0.78, 0.032, 0.015], // mid #2: glossy rich crimson-scarlet (ripe)
        [0.86, 0.140, 0.020], // mid-distal #3: warm orange-red (turning)
        [0.34, 0.540, 0.100], // distal #4: crisp sunlit glossy green (unripe)
    ];

    // 5 plump, well-spaced, non-intersecting garden tomatoes hanging below the graceful arching raceme
    // (center, raceme_anchor, rad_xy, rad_y, tilt_x, tilt_z, phase, lobe_n)
    let fruits: [(Vec3, Vec3, f32, f32, f32, f32, f32, f32); 5] = [
        (Vec3::new(-0.24, -0.14,  0.20), Vec3::new( 0.020, -0.020, 0.070), 0.254, 0.208,  0.10,  0.14, 0.25, 5.0),
        (Vec3::new( 0.28, -0.18, -0.08), Vec3::new( 0.040, -0.070, 0.120), 0.258, 0.212, -0.09, -0.13, 1.50, 6.0),
        (Vec3::new(-0.24, -0.38, -0.28), Vec3::new( 0.030, -0.160, 0.150), 0.248, 0.204, -0.12,  0.11, 2.75, 5.0),
        (Vec3::new( 0.26, -0.45,  0.37), Vec3::new( 0.000, -0.260, 0.170), 0.240, 0.198,  0.13, -0.10, 3.90, 5.0),
        (Vec3::new(-0.18, -0.60,  0.24), Vec3::new(-0.050, -0.440, 0.150), 0.218, 0.182,  0.07,  0.09, 5.15, 6.0),
    ];

    for (fi, &(center, r_anc, rxy, ry, tx, tz, rphase, rib_n)) in fruits.iter().enumerate() {
        let f_col = stage_colors[fi];
        let is_ripe = fi <= 2;
        let is_turning = fi == 3;
        let f_deep = if is_ripe {
            [0.48, 0.014, 0.008]
        } else if is_turning {
            [0.64, 0.065, 0.012]
        } else {
            [0.20, 0.37, 0.065]
        };
        let f_hi = if is_ripe {
            [0.90, 0.090, 0.024]
        } else if is_turning {
            [0.96, 0.280, 0.035]
        } else {
            [0.48, 0.66, 0.16]
        };
        let shoulder_green = if is_ripe {
            [0.36, 0.44, 0.09]
        } else if is_turning {
            [0.40, 0.56, 0.10]
        } else {
            [0.26, 0.46, 0.08]
        };
        let pale_speck = [0.58, 0.72, 0.24];

        // Fruit local tilted upright orthonormal frame (c_right x c_up == +c_fwd)
        let c_up = Vec3::new(tz.sin(), (tz.cos() * tx.cos()).max(0.5), tx.sin()).normalize_or(Vec3::Y);
        let (_, c_right, c_fwd_raw) = safe_frame(c_up, Vec3::X);
        let c_fwd = if c_right.cross(c_up).dot(c_fwd_raw) < 0.0 { -c_fwd_raw } else { c_fwd_raw };

        // Slender curved individual fruit pedicel + subtle abscission knuckle joining cleanly into dimple
        let dimple_pos = center + c_up * (ry * 0.80);
        let knuckle = r_anc.lerp(dimple_pos, 0.52) + Vec3::Y * 0.042;
        let ped = [
            (r_anc, 0.0095, stem_dark, 0.80),
            (r_anc.lerp(knuckle, 0.52), 0.0082, stem_mid, 0.84),
            (knuckle, 0.0142, [0.26, 0.48, 0.14], 0.90), // subtle organic abscission knuckle
            (knuckle.lerp(dimple_pos, 0.54), 0.0085, stem_mid, 0.84),
            (dimple_pos + c_up * 0.018, 0.0115, stem_mid, 0.80),
            (dimple_pos - c_up * 0.012, 0.0145, stem_dark, 0.70),
        ];
        emit_prim_tube(&ped, 7, 0.0, 0.0, 1.0, false, false, &mut verts, &mut idxs);

        // High-res `28 x 18` plump, taut, smooth subtly-oblate garden tomato (tiny `1.8%` natural
        // organic asymmetry — 75% ribbing reduction vs pumpkin-blobby form!)
        let shoulder_reach = if is_ripe {
            0.14_f32
        } else if is_turning {
            0.24_f32
        } else {
            0.52_f32
        };
        emit_param_surface(28, 18, &mut verts, &mut idxs, |u, v| {
            let th = u * TAU;
            let phi = v * PI;
            let sp = phi.sin();
            let cp = phi.cos();
            // Taut smooth garden tomato with ultra-subtle 1.8% organic asymmetry (NO blobby pumpkin lobes!)
            let rib_primary = (th * rib_n + rphase).cos();
            let rib_sub = (th * 3.0 - rphase * 1.3).cos();
            let oval_asym = 1.0 + 0.014 * (th * 2.0 + rphase * 0.7).cos() + 0.006 * (th + rphase).sin();
            let shoulder_bulge = 1.0 + 0.020 * (1.0 - v) * safe_pow(sp, 0.75);
            let lobe = 1.0 + (0.016 * rib_primary + 0.005 * rib_sub) * safe_pow(sp, 0.85) * (1.12 - 0.32 * v);
            // Neat modest recessed stem cavity at top pole
            let top_dimple = if v < 0.22 {
                -0.18 * ry * safe_pow(1.0 - safe_div(v, 0.22), 1.95)
            } else {
                0.0
            };
            let bot_navel = if v > 0.91 {
                0.032 * ry * safe_pow(safe_div(v - 0.91, 0.09), 2.0)
            } else {
                0.0
            };
            let shoulder_tilt_y = 0.014 * ry * (th + rphase * 1.3).sin() * sp * (1.0 - v);
            let r = rxy * sp * lobe * oval_asym * shoulder_bulge;
            let y_l = ry * cp + top_dimple + bot_navel + shoulder_tilt_y;
            let p = center + c_right * (r * th.cos()) + c_up * y_l + c_fwd * (r * th.sin());

            // Glossy taut tomato skin shading with subtle natural cheek sheen & green-shoulder speckling on unripe
            let m1 = (th * 4.0 + v * 7.0 + rphase).sin() * (th * 3.0 - v * 6.0 + fi as f32).cos();
            let mottle = (0.5 + 0.28 * m1).clamp(0.0, 1.0);
            let blush = (0.5 + 0.5 * (th - 0.65 + fi as f32).cos()) * (1.0 - v * 0.35);
            let base_skin = lerp_rgb(
                f_deep,
                lerp_rgb(f_col, f_hi, (blush * 0.42 + mottle * 0.14).clamp(0.0, 1.0)),
                (0.42 + 0.48 * (1.0 - v * 0.42) + 0.10 * mottle).clamp(0.0, 1.0),
            );
            let green_w = safe_pow(safe_div((shoulder_reach - v).max(0.0), shoulder_reach.max(0.08)), 1.35);
            let mut col = if is_ripe {
                lerp_rgb(base_skin, shoulder_green, (green_w * 0.38).clamp(0.0, 0.42))
            } else if is_turning {
                lerp_rgb(base_skin, shoulder_green, (green_w * 0.62).clamp(0.0, 0.68))
            } else {
                // Crisp sunlit glossy green with subtle pale green-shoulder speckling
                let sh_col = lerp_rgb(shoulder_green, f_col, 0.45);
                let mut gcol = lerp_rgb(base_skin, sh_col, (green_w * 0.58).clamp(0.0, 0.64));
                let speck_raw = ((th * 24.0 + v * 30.0 + rphase).sin() * (th * 19.0 - v * 27.0).cos()).abs();
                let speck_w = safe_pow(safe_div((speck_raw - 0.72).max(0.0), 0.28), 1.8) * (0.45 + 0.55 * (1.0 - v));
                gcol = lerp_rgb(gcol, pale_speck, (speck_w * 0.52).clamp(0.0, 0.56));
                gcol
            };
            if v > 0.93 {
                col = lerp_rgb(col, [0.34, 0.26, 0.14], safe_div(v - 0.93, 0.07) * 0.58);
            }
            let ao = if v < 0.20 {
                0.50 + 0.46 * safe_div(v, 0.20)
            } else {
                (0.66 + 0.34 * (1.0 - v * 0.42)).clamp(0.52, 1.0)
            };
            (p, col, ao)
        });

        // Compact neat green calyx button tucked snugly inside the recessed stem dimple
        emit_prim_ellipsoid(
            dimple_pos + c_up * (ry * 0.05), c_up, c_right, c_fwd,
            rxy * 0.105, ry * 0.055, rxy * 0.105, 8, 4, 0.05, fi as u32 * 19 + 3,
            [0.14, 0.34, 0.08], [0.22, 0.48, 0.12], 0.86, &mut verts, &mut idxs,
        );

        // 6 delicate, slender, gracefully curling tapered green calyx sepals (`wid_max ~ 0.06 * rxy`)
        for k in 0..6 {
            let seed = fi as u32 * 41 + k as u32 * 13 + 7;
            let a = rphase + (k as f32 / 6.0) * TAU + (hash_f32(seed) - 0.5) * 0.18;
            let rad = (c_right * a.cos() + c_fwd * a.sin()).normalize_or(c_right);
            let side = c_up.cross(rad).normalize_or(c_fwd);
            let slen_frac = 0.48 + 0.14 * hash_f32(seed + 3);
            let curl_lat = (hash_f32(seed + 5) - 0.5) * 0.26;
            let tip_curl_up = 0.065 + 0.075 * hash_f32(seed + 9);
            emit_curly_tomato_sepal(
                center,
                c_up,
                rad,
                side,
                rxy,
                ry,
                slen_frac,
                rxy * (0.058 + 0.012 * hash_f32(seed + 11)),
                curl_lat,
                tip_curl_up,
                &mut verts,
                &mut idxs,
            );
        }
    }

    (verts, idxs)
}

/// 1. Dimpled oblate orchard Apple with top/bottom basins, woody pedicel stem, and yellow-to-crimson blush.
fn build_apple_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(420);
    let mut idxs = Vec::with_capacity(2000);
    let crimson = effective_tint(tint, [0.80, 0.14, 0.12]);
    let gold_ground = [0.84, 0.72, 0.24];
    let basin_olive = [0.52, 0.56, 0.20];

    emit_param_surface(20, 14, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        // Broader upper shoulders tapering gently to 5-knobbed calyx bottom
        let shoulder = 1.07 - 0.18 * v;
        let five_lobe = 1.0 + 0.032 * (th * 5.0).cos() * safe_pow(v, 0.8) * sp;
        let top_basin = if v < 0.22 { -0.17 * safe_pow(1.0 - v / 0.22, 2.0) } else { 0.0 };
        let bot_basin = if v > 0.82 { 0.11 * safe_pow((v - 0.82) / 0.18, 2.0) } else { 0.0 };
        let r = 0.45 * sp * shoulder * five_lobe;
        let y = 0.41 * cp + top_basin + bot_basin;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());

        // Sun-blush gradient + subtle orchard striping + greenish stem cavity
        let sun = (0.55 + 0.45 * (th - 0.6).cos()).clamp(0.0, 1.0);
        let stripe = 0.5 + 0.5 * (th * 17.0 + (v * 5.0).sin() * 1.4).sin();
        let blush = (sun * 0.78 + stripe * 0.22 * sun).clamp(0.0, 1.0);
        let skin = lerp_rgb(gold_ground, crimson, safe_pow(blush, 0.68));
        let col = if v < 0.18 {
            lerp_rgb(basin_olive, skin, v / 0.18)
        } else if v > 0.90 {
            lerp_rgb(skin, [0.24, 0.18, 0.10], (v - 0.90) / 0.10)
        } else {
            scale_rgb(skin, 0.94 + 0.08 * (1.0 - v))
        };
        let ao = if v < 0.18 {
            0.52 + 0.40 * (v / 0.18)
        } else {
            (0.64 + 0.36 * (1.0 - v * 0.65)).clamp(0.45, 1.0)
        };
        (p, col, ao)
    });

    // Woody curved pedicel stem emerging from the top basin
    let stem = [
        (Vec3::new(0.0, 0.24, 0.0), 0.036, [0.30, 0.20, 0.11], 0.58),
        (Vec3::new(0.015, 0.38, 0.01), 0.026, [0.36, 0.24, 0.13], 0.80),
        (Vec3::new(0.055, 0.50, 0.025), 0.024, [0.42, 0.29, 0.16], 0.94),
        (Vec3::new(0.095, 0.58, 0.035), 0.030, [0.46, 0.32, 0.18], 0.98),
    ];
    emit_prim_tube(&stem, 6, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 2. Ovoid Citrus (lemon/orange) with dimpled micro-peel shading, pointed tip, and green 5-star calyx button.
fn build_citrus_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(420);
    let mut idxs = Vec::with_capacity(2000);
    let peel = effective_tint(tint, [0.95, 0.79, 0.12]);
    let peel_deep = scale_rgb(peel, 0.82);
    let is_lemon = peel[1] > 0.68 && peel[2] < 0.35;

    emit_param_surface(18, 14, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        // Lemon ovoid with subtle pointed umbo tip vs rounder orange
        let nipple = if is_lemon {
            let bot = safe_pow((v - 0.78).max(0.0) / 0.22, 1.8) * 0.09;
            let top = safe_pow((0.18 - v).max(0.0) / 0.18, 1.8) * 0.05;
            top - bot
        } else if v > 0.90 {
            0.03 * safe_pow((v - 0.90) / 0.10, 2.0)
        } else {
            0.0
        };
        let dimple = 1.0 + 0.016 * (th * 14.0).sin() * (v * 28.0).cos() * sp;
        let rx = if is_lemon { 0.36 } else { 0.44 };
        let ry = if is_lemon { 0.45 } else { 0.43 };
        let r = rx * sp * dimple;
        let y = ry * cp + nipple;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let pore = 0.5 + 0.5 * (th * 14.0 + v * 22.0).sin() * (th * 9.0 - v * 19.0).cos();
        let mut col = lerp_rgb(peel_deep, peel, 0.55 + 0.45 * pore);
        if v < 0.14 {
            col = lerp_rgb([0.52, 0.66, 0.20], col, v / 0.14);
        }
        let ao = (0.64 + 0.36 * (1.0 - v * 0.60)).clamp(0.48, 1.0);
        (p, col, ao)
    });

    // Green 5-star calyx button + tiny stem stub on top
    let top_y = if is_lemon { 0.48 } else { 0.42 };
    for k in 0..5 {
        let a = (k as f32 / 5.0) * TAU;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(a.sin(), 0.0, -a.cos()); // Y x rad so rad x side = +Y
        let along = (rad * 0.92 - Vec3::Y * 0.38).normalize_or(rad);
        let up_v = along.cross(side).normalize_or(Vec3::Y);
        emit_fleshy_blade(
            Vec3::new(0.0, top_y, 0.0), along, side, up_v,
            0.13, 0.08, 0.022, 0.40, -0.14, 0.15, 2,
            [0.16, 0.36, 0.12], [0.22, 0.46, 0.15], [0.28, 0.52, 0.18], 0.80, 0.72,
            &mut verts, &mut idxs,
        );
    }
    let stub = [
        (Vec3::new(0.0, top_y - 0.01, 0.0), 0.032, [0.24, 0.40, 0.15], 0.75),
        (Vec3::new(0.01, top_y + 0.07, 0.0), 0.024, [0.32, 0.42, 0.18], 0.92),
    ];
    emit_prim_tube(&stub, 6, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 3. Dense conical hanging GrapeCluster of 30 plump translucent-shaded grapes around branching woody rachis!
fn build_grape_cluster_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(980);
    let mut idxs = Vec::with_capacity(4200);
    let grape_col = effective_tint(tint, [0.34, 0.13, 0.44]);
    let grape_bloom = lerp_rgb(grape_col, [0.56, 0.52, 0.72], 0.40);
    let grape_glow = lerp_rgb(grape_col, [0.68, 0.26, 0.48], 0.32);

    // Main hanging woody-green rachis stem
    let rachis = [
        (Vec3::new(0.0, 0.52, 0.0), 0.032, [0.36, 0.28, 0.16], 0.90),
        (Vec3::new(0.01, 0.36, 0.005), 0.028, [0.32, 0.44, 0.18], 0.80),
        (Vec3::new(-0.01, 0.10, -0.01), 0.022, [0.28, 0.42, 0.16], 0.64),
        (Vec3::new(0.005, -0.22, 0.005), 0.015, [0.26, 0.40, 0.15], 0.58),
    ];
    emit_prim_tube(&rachis, 5, 0.0, 0.0, 1.0, true, true, &mut verts, &mut idxs);

    // 4 short shoulder pedicel branches
    for bi in 0..4 {
        let a = bi as f32 * (TAU * 0.25) + 0.3;
        let y0 = 0.32 - bi as f32 * 0.05;
        let br = [
            (Vec3::new(0.0, y0, 0.0), 0.016, [0.28, 0.42, 0.16], 0.65),
            (Vec3::new(a.cos() * 0.14, y0 - 0.06, a.sin() * 0.14), 0.010, [0.28, 0.42, 0.16], 0.72),
        ];
        emit_prim_tube(&br, 4, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);
    }

    // 30 plump 3D grapes tightly packed in conical Fibonacci phyllotaxis
    let total = 30usize;
    for i in 0..total {
        let f = i as f32 / (total - 1) as f32; // 0 = wide top shoulder, 1 = tapered hanging tip
        let y = 0.35 - f * 0.74;
        let cone_r = if i + 1 == total {
            0.0
        } else {
            let env = (1.0 - safe_pow(f, 0.92) * 0.88).max(0.10);
            let ring_jitter = 0.78 + 0.32 * hash_f32(i as u32 * 23 + 7);
            0.22 * env * ring_jitter
        };
        let ang = i as f32 * GOLDEN_ANGLE;
        let pos = Vec3::new(ang.cos() * cone_r, y, ang.sin() * cone_r);
        let r_g = 0.088 + 0.016 * hash_f32(i as u32 * 13 + 3) - 0.014 * f;
        let hue_jit = 0.88 + 0.22 * hash_f32(i as u32 * 37 + 11);
        let c_top = scale_rgb(grape_bloom, hue_jit);
        let c_bot = scale_rgb(grape_glow, hue_jit);
        let ao = (0.58 + 0.42 * (cone_r / 0.24).clamp(0.0, 1.0)).clamp(0.50, 1.0);
        emit_prim_ellipsoid(
            pos, Vec3::Y, Vec3::X, Vec3::Z,
            r_g, r_g * 1.12, r_g, 7, 4, 0.0, i as u32,
            c_bot, c_top, ao, &mut verts, &mut idxs,
        );
    }
    (verts, idxs)
}

/// 4. Tiered hanging BananaBunch of 14 curved 5-ridged golden bananas + thick stalk + maroon banana heart!
fn build_banana_bunch_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(950);
    let mut idxs = Vec::with_capacity(3800);
    let yellow = effective_tint(tint, [0.95, 0.82, 0.16]);
    let crown_green = [0.46, 0.62, 0.16];
    let tip_dark = [0.22, 0.14, 0.08];

    // Thick curved olive-green stalk
    let stalk = [
        (Vec3::new(0.0, 0.56, 0.0), 0.062, [0.24, 0.40, 0.14], 0.86),
        (Vec3::new(0.01, 0.34, 0.01), 0.056, [0.26, 0.42, 0.15], 0.72),
        (Vec3::new(-0.01, 0.06, 0.0), 0.044, [0.28, 0.40, 0.16], 0.64),
        (Vec3::new(0.0, -0.22, 0.0), 0.028, [0.34, 0.24, 0.18], 0.72),
    ];
    emit_prim_tube(&stalk, 7, 0.0, 0.0, 1.0, true, false, &mut verts, &mut idxs);

    // 3 tiered hanging hands totaling 14 curved 5-ridged bananas (5 + 5 + 4 = 14)
    let hands: [(usize, f32, f32, f32); 3] = [
        (5, 0.34, 0.34, 0.00),
        (5, 0.16, 0.31, 0.62),
        (4, -0.02, 0.27, 1.15),
    ];
    for (hi, &(cnt, hy, blen, rot_off)) in hands.iter().enumerate() {
        for k in 0..cnt {
            let a = rot_off + (k as f32 / cnt as f32) * TAU + (hi as f32) * 0.25;
            let rad = Vec3::new(a.cos(), 0.0, a.sin());
            let base = rad * 0.052 + Vec3::Y * hy;
            // Authentic Musa banana crescent: leaves stalk downward/outward then hooks gracefully upward!
            let mut bpts = Vec::with_capacity(6);
            for s in 0..=5 {
                let t = s as f32 / 5.0;
                let r_out = blen * (0.20 + 0.92 * t - 0.12 * t * t);
                let y_cur = -blen * 0.36 * (t * PI * 0.82).sin() + blen * 0.30 * safe_pow(t, 2.3);
                let r_tube = if s == 0 {
                    0.028
                } else if s == 5 {
                    0.012
                } else {
                    0.056 * (0.75 + 0.30 * (t * PI).sin())
                };
                let col = if s == 0 {
                    crown_green
                } else if s == 5 {
                    tip_dark
                } else {
                    lerp_rgb(crown_green, yellow, (t * 2.2).clamp(0.0, 1.0))
                };
                let ao = (0.58 + 0.42 * t).clamp(0.48, 1.0);
                bpts.push((base + rad * r_out + Vec3::Y * y_cur, r_tube, col, ao));
            }
            emit_prim_tube(&bpts, 5, 5.0, 0.07, 0.84, false, true, &mut verts, &mut idxs);
        }
    }

    // Pendant maroon teardrop banana heart (blossom bud) at bottom of stalk
    let heart_top = Vec3::new(0.0, -0.20, 0.0);
    emit_param_surface(10, 7, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let env = safe_pow((v * PI).sin(), 0.62) * (1.25 - 0.55 * v);
        let r = 0.095 * env;
        let y = heart_top.y - v * 0.28;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let bract = 0.5 + 0.5 * (th * 5.0 + v * 6.0).sin();
        let col = lerp_rgb([0.32, 0.06, 0.14], [0.54, 0.14, 0.22], bract * 0.6 + (1.0 - v) * 0.4);
        (p, col, (0.65 + 0.35 * (1.0 - v * 0.5)).clamp(0.45, 1.0))
    });
    (verts, idxs)
}

/// 5. Diamond-eyed golden-amber Pineapple sorosis fruit topped with multi-tier spiky blue-green crown!
fn build_pineapple_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(820);
    let mut idxs = Vec::with_capacity(3400);
    let gold = effective_tint(tint, [0.88, 0.58, 0.12]);
    let crevice = [0.42, 0.24, 0.08];
    let eye_hi = lerp_rgb(gold, [0.98, 0.82, 0.26], 0.55);

    // Diamond-eyed ovoid sorosis body (Y = 0.0 .. 0.68)
    emit_param_surface(24, 14, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        // Dual helical diamond fruitlet eyes
        let d1 = ((u * 12.0 + v * 7.0) * TAU).cos();
        let d2 = ((u * 12.0 - v * 7.0) * TAU).cos();
        let eye = (0.5 + 0.25 * (d1 + d2)).clamp(0.0, 1.0);
        let bump = 1.0 + 0.065 * safe_pow(eye, 1.2) * sp;
        let r = 0.33 * safe_pow(sp, 0.82) * bump;
        let y = 0.34 + 0.34 * cp;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let mut col = lerp_rgb(crevice, eye_hi, safe_pow(eye, 0.85));
        if v < 0.18 || v > 0.86 {
            col = lerp_rgb(col, [0.36, 0.48, 0.18], 0.42);
        }
        let ao = (0.50 + 0.32 * eye + 0.18 * (1.0 - v)).clamp(0.40, 1.0);
        (p, col, ao)
    });

    // Multi-tier spiky blue-green sword-leaf crown (6 + 7 + 8 = 21 fleshy curved swords)
    let crown_tiers: [(usize, f32, f32, f32, f32, f32); 3] = [
        (6, 1.34, 0.52, 0.10, 0.05, 0.64),
        (7, 0.96, 0.48, 0.11, 0.09, 0.62),
        (8, 0.56, 0.40, 0.11, 0.13, 0.60),
    ];
    let mut g_idx = 0usize;
    for (ti, &(cnt, elev, blen, bwid, roff, y0)) in crown_tiers.iter().enumerate() {
        for _ in 0..cnt {
            let a = g_idx as f32 * GOLDEN_ANGLE;
            g_idx += 1;
            let rad = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(a.sin(), 0.0, -a.cos());
            let along = (rad * elev.cos() + Vec3::Y * elev.sin()).normalize_or(Vec3::Y);
            let up_v = along.cross(side).normalize_or(Vec3::Y);
            emit_fleshy_blade(
                rad * roff + Vec3::Y * y0, along, side, up_v,
                blen, bwid, 0.022, 0.25, -0.20 - ti as f32 * 0.08, 0.35, 3,
                [0.14, 0.36, 0.22], [0.24, 0.48, 0.32], [0.46, 0.34, 0.26], 0.82,
                0.55 + ti as f32 * 0.14, &mut verts, &mut idxs,
            );
        }
    }
    (verts, idxs)
}

/// 6. Glossy pyriform deep aubergine Eggplant crowned with hugging 5-lobed dusty-green calyx cap & curved stem!
fn build_eggplant_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(480);
    let mut idxs = Vec::with_capacity(2200);
    let aubergine = effective_tint(tint, [0.22, 0.06, 0.28]);
    let aub_hi = lerp_rgb(aubergine, [0.44, 0.16, 0.48], 0.36);

    emit_param_surface(18, 14, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        // Pyriform teardrop swelling gracefully toward the plump bottom bulb
        let pear = 0.56 + 0.62 * safe_pow(v, 0.72);
        let r = 0.34 * safe_pow(sp, 0.80) * pear;
        let y = 0.42 - v * 0.87;
        // Subtle natural organic bend
        let bend_x = 0.075 * v * v;
        let p = Vec3::new(r * th.cos() + bend_x, y, r * th.sin());
        let sheen = 0.5 + 0.5 * (th - 0.5).cos();
        let col = if v < 0.14 {
            lerp_rgb([0.62, 0.58, 0.48], aubergine, v / 0.14)
        } else {
            lerp_rgb(aubergine, aub_hi, sheen * 0.55 * (1.0 - v * 0.35))
        };
        let ao = (0.58 + 0.42 * (1.0 - v * 0.55)).clamp(0.42, 1.0);
        (p, col, ao)
    });

    // Thick hugging 5-lobed dusty-green calyx cap wrapping the upper neck
    for k in 0..5 {
        let a = (k as f32 / 5.0) * TAU + 0.2;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(a.sin(), 0.0, -a.cos());
        let along = (rad * 0.64 - Vec3::Y * 0.77).normalize_or(Vec3::NEG_Y);
        let up_v = along.cross(side).normalize_or(rad);
        emit_fleshy_blade(
            Vec3::new(0.0, 0.43, 0.0) + rad * 0.05, along, side, up_v,
            0.28, 0.16, 0.028, 0.32, -0.06, 0.12, 3,
            [0.24, 0.38, 0.18], [0.30, 0.46, 0.22], [0.36, 0.48, 0.24], 0.82, 0.76,
            &mut verts, &mut idxs,
        );
    }
    // Thick curved dusty-green pedicel stem
    let stem = [
        (Vec3::new(0.0, 0.38, 0.0), 0.072, [0.24, 0.38, 0.18], 0.76),
        (Vec3::new(-0.02, 0.49, 0.01), 0.052, [0.28, 0.42, 0.20], 0.88),
        (Vec3::new(-0.07, 0.57, 0.02), 0.042, [0.32, 0.44, 0.20], 0.96),
    ];
    emit_prim_tube(&stem, 7, 5.0, 0.06, 0.85, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 7. Sleek gracefully curved tapered glossy crimson ChiliPepper with green cup calyx & curved pedicel!
fn build_chili_pepper_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(380);
    let mut idxs = Vec::with_capacity(1700);
    let crimson = effective_tint(tint, [0.88, 0.10, 0.08]);
    let deep_tip = scale_rgb(crimson, 0.72);

    let mut pod = Vec::with_capacity(14);
    for i in 0..=13 {
        let t = i as f32 / 13.0; // 0 = plump shoulder, 1 = curved pointed tip
        let y = 0.40 - t * 0.84;
        let x = 0.22 * safe_pow(t, 2.0);
        let z = 0.05 * (t * PI).sin();
        let rad = if i == 0 {
            0.095
        } else if i == 13 {
            0.008
        } else {
            let shoulder = safe_pow((t * PI * 0.92).sin(), 0.35);
            0.165 * shoulder * safe_pow(1.0 - t * 0.88, 0.72)
        };
        let col = lerp_rgb(crimson, deep_tip, safe_pow(t, 1.2));
        let ao = (0.68 + 0.32 * (1.0 - t * 0.45)).clamp(0.50, 1.0);
        pod.push((Vec3::new(x, y, z), rad, col, ao));
    }
    emit_prim_tube(&pod, 12, 3.0, 0.045, 0.88, true, true, &mut verts, &mut idxs);

    // Green cup calyx + hooked slender pedicel stem
    let calyx = [
        (Vec3::new(0.0, 0.35, 0.0), 0.118, [0.18, 0.42, 0.14], 0.74),
        (Vec3::new(0.0, 0.40, 0.0), 0.098, [0.22, 0.48, 0.16], 0.84),
        (Vec3::new(-0.01, 0.45, 0.0), 0.038, [0.24, 0.48, 0.16], 0.90),
        (Vec3::new(-0.05, 0.52, 0.01), 0.024, [0.26, 0.50, 0.17], 0.94),
        (Vec3::new(-0.11, 0.55, 0.02), 0.022, [0.28, 0.52, 0.18], 0.98),
    ];
    emit_prim_tube(&calyx, 8, 5.0, 0.08, 0.86, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 8. Elongated gently curved ribbed bumpy dark-green Cucumber with pale blossom scar & short stem!
fn build_cucumber_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(420);
    let mut idxs = Vec::with_capacity(1950);
    let dark_green = effective_tint(tint, [0.14, 0.38, 0.13]);
    let pale_end = lerp_rgb(dark_green, [0.56, 0.72, 0.28], 0.58);

    let mut body = Vec::with_capacity(16);
    for i in 0..=15 {
        let t = i as f32 / 15.0;
        let y = 0.45 - t * 0.90;
        let x = 0.095 * (t * PI).sin();
        let z = 0.03 * (t * PI).sin();
        let end_round = safe_pow((t * PI).sin(), 0.32);
        let bumpy = 1.0 + 0.038 * (t * 28.0).sin().abs();
        let rad = (0.165 * end_round * bumpy).max(0.018);
        let col = if i == 15 {
            [0.72, 0.68, 0.44] // pale blossom scar
        } else {
            lerp_rgb(dark_green, pale_end, safe_pow(t, 1.5) * 0.72)
        };
        let ao = (0.62 + 0.38 * (1.0 - t * 0.40)).clamp(0.45, 1.0);
        body.push((Vec3::new(x, y, z), rad, col, ao));
    }
    emit_prim_tube(&body, 16, 8.0, 0.055, 0.78, true, true, &mut verts, &mut idxs);

    // Short ribbed stem stub at top
    let stem = [
        (Vec3::new(0.0, 0.43, 0.0), 0.052, [0.24, 0.46, 0.16], 0.78),
        (Vec3::new(-0.02, 0.52, 0.0), 0.036, [0.30, 0.50, 0.19], 0.94),
    ];
    emit_prim_tube(&stem, 6, 5.0, 0.08, 0.85, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 9. Branching pale-green Broccoli stalks supporting 18 clustered dome-shaped micro-bumpy dark-emerald florets!
fn build_broccoli_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(860);
    let mut idxs = Vec::with_capacity(3700);
    let floret_dark = effective_tint(tint, [0.11, 0.30, 0.14]);
    let floret_hi = lerp_rgb(floret_dark, [0.24, 0.48, 0.20], 0.62);
    let stalk_pale = [0.54, 0.72, 0.38];
    let stalk_mid = [0.36, 0.56, 0.24];

    // Main stout fleshy cut stalk rising from Y = 0.0
    let trunk = [
        (Vec3::new(0.0, 0.00, 0.0), 0.16, [0.68, 0.80, 0.52], 0.58),
        (Vec3::new(0.0, 0.18, 0.0), 0.145, stalk_pale, 0.72),
        (Vec3::new(0.0, 0.38, 0.0), 0.135, stalk_mid, 0.82),
        (Vec3::new(0.0, 0.56, 0.0), 0.10, stalk_mid, 0.78),
    ];
    emit_prim_tube(&trunk, 8, 5.0, 0.04, 0.90, true, false, &mut verts, &mut idxs);

    // 7 branching fleshy stalks radiating outward to support the floret crown
    for bi in 0..7 {
        let a = bi as f32 * GOLDEN_ANGLE;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let reach = 0.22 + 0.08 * hash_f32(bi as u32 * 19 + 3);
        let br = [
            (Vec3::new(0.0, 0.30 + (bi % 3) as f32 * 0.06, 0.0), 0.072, stalk_pale, 0.68),
            (rad * (reach * 0.65) + Vec3::Y * 0.54, 0.056, stalk_mid, 0.78),
            (rad * reach + Vec3::Y * 0.68, 0.042, stalk_mid, 0.72),
        ];
        emit_prim_tube(&br, 6, 0.0, 0.0, 1.0, false, false, &mut verts, &mut idxs);
    }

    // 18 clustered dome-shaped dense micro-bumpy dark-emerald floret heads!
    let total_florets = 18usize;
    for fi in 0..total_florets {
        let f = fi as f32 / (total_florets - 1) as f32;
        let ang = fi as f32 * GOLDEN_ANGLE;
        let r_ring = if fi == 0 { 0.0 } else { f.sqrt() * 0.32 };
        let dome_y = 0.76 - 0.16 * (r_ring / 0.34).powi(2) + 0.03 * hash_f32(fi as u32 * 29 + 5);
        let center = Vec3::new(ang.cos() * r_ring, dome_y, ang.sin() * r_ring);
        let dir = Vec3::new(ang.cos() * r_ring * 1.1, 0.55, ang.sin() * r_ring * 1.1).normalize_or(Vec3::Y);
        let (fu, fr, ff) = safe_frame(dir, Vec3::X);
        let sz = 0.155 - 0.032 * f + 0.022 * hash_f32(fi as u32 * 41 + 9);
        let ao = (0.62 + 0.38 * (dome_y - 0.56) / 0.24).clamp(0.48, 1.0);
        emit_prim_ellipsoid(
            center, fu, fr, ff,
            sz, sz * 0.76, sz, 7, 4, 0.11, fi as u32 * 53 + 7,
            scale_rgb(floret_dark, 0.68), floret_hi, ao, &mut verts, &mut idxs,
        );
    }
    (verts, idxs)
}

/// 10. Sculpted globe Artichoke: 4 concentric imbricate tiers of thick fleshy sage/violet bracts on a stout stem!
fn build_artichoke_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(860);
    let mut idxs = Vec::with_capacity(3400);
    let sage = effective_tint(tint, [0.34, 0.48, 0.26]);
    let sage_base = scale_rgb(sage, 0.72);
    let violet_tip = [0.46, 0.26, 0.36];

    // Stout fleshy stem + receptacle collar
    let stem = [
        (Vec3::new(0.0, -0.05, 0.0), 0.115, scale_rgb(sage, 0.80), 0.68),
        (Vec3::new(0.0, 0.12, 0.0), 0.145, sage, 0.76),
        (Vec3::new(0.0, 0.24, 0.0), 0.24, sage_base, 0.62),
    ];
    emit_prim_tube(&stem, 10, 6.0, 0.04, 0.88, true, false, &mut verts, &mut idxs);

    // Tight inner heart core so no gaps show inside the top rosette
    emit_prim_ellipsoid(
        Vec3::new(0.0, 0.52, 0.0), Vec3::Y, Vec3::X, Vec3::Z,
        0.16, 0.22, 0.16, 8, 5, 0.0, 1,
        sage_base, violet_tip, 0.52, &mut verts, &mut idxs,
    );

    // 4 concentric imbricate tiers of thick fleshy cupped pointed bracts (8 + 10 + 9 + 7 = 34 bracts)
    let tiers: [(usize, f32, f32, f32, f32, f32, f32, f32); 4] = [
        // (cnt, y0, r0, elev, len, wid, curve_in, ao)
        (8,  0.18, 0.20, 0.82, 0.38, 0.26, 0.30, 0.72),
        (10, 0.26, 0.24, 0.96, 0.44, 0.25, 0.36, 0.82),
        (9,  0.38, 0.20, 1.14, 0.42, 0.22, 0.42, 0.90),
        (7,  0.50, 0.13, 1.32, 0.34, 0.18, 0.46, 0.96),
    ];
    let mut b_idx = 0usize;
    for (ti, &(cnt, y0, r0, elev, blen, bwid, cin, ao)) in tiers.iter().enumerate() {
        for k in 0..cnt {
            let a = (k as f32 / cnt as f32) * TAU + ti as f32 * (PI / cnt as f32) + b_idx as f32 * 0.04;
            b_idx += 1;
            let rad = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(a.sin(), 0.0, -a.cos());
            let along = (rad * elev.cos() + Vec3::Y * elev.sin()).normalize_or(Vec3::Y);
            let up_v = along.cross(side).normalize_or(Vec3::Y);
            emit_fleshy_blade(
                rad * r0 + Vec3::Y * y0, along, side, up_v,
                blen, bwid, 0.052, 0.52, cin, 0.28, 3,
                sage_base, sage, violet_tip, 0.82, ao * 0.72,
                &mut verts, &mut idxs,
            );
        }
    }
    (verts, idxs)
}

/// 11. Bulbous bright crimson-to-ivory-tip Radish taproot with slender tail!
fn build_radish_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(380);
    let mut idxs = Vec::with_capacity(1700);
    let crimson = effective_tint(tint, [0.86, 0.12, 0.22]);
    let ivory = [0.95, 0.92, 0.85];
    let crown_green = [0.28, 0.54, 0.18];

    // Plump round-turnip globe (Y = +0.34 down to -0.14)
    emit_param_surface(18, 12, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        let subtle_ring = 1.0 - 0.015 * (v * 20.0).sin().abs();
        let r = 0.27 * sp * subtle_ring;
        let y = 0.10 + 0.24 * cp;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let col = if v < 0.10 {
            lerp_rgb(crown_green, crimson, v / 0.10)
        } else if v > 0.64 {
            lerp_rgb(crimson, ivory, ((v - 0.64) / 0.30).clamp(0.0, 1.0))
        } else {
            scale_rgb(crimson, 0.92 + 0.10 * (1.0 - v))
        };
        let ao = (0.54 + 0.46 * (1.0 - v * 0.65)).clamp(0.42, 1.0);
        (p, col, ao)
    });

    // Slender gently-wiggling ivory taproot tail down to Y = -0.52
    let tail = [
        (Vec3::new(0.0, -0.12, 0.0), 0.055, ivory, 0.68),
        (Vec3::new(0.014, -0.24, 0.008), 0.026, ivory, 0.62),
        (Vec3::new(-0.012, -0.38, -0.010), 0.013, [0.88, 0.84, 0.74], 0.56),
        (Vec3::new(0.018, -0.52, 0.006), 0.005, [0.82, 0.78, 0.68], 0.50),
    ];
    emit_prim_tube(&tail, 6, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 12. Copper-gold papery vertically-ribbed flattened globe Onion with tapered neck & basal root tuft!
fn build_onion_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(560);
    let mut idxs = Vec::with_capacity(2300);
    let copper = effective_tint(tint, [0.76, 0.48, 0.18]);
    let vein_dark = scale_rgb(copper, 0.64);
    let neck_straw = lerp_rgb(copper, [0.86, 0.76, 0.46], 0.58);

    // Flattened globe bulb tapering cleanly upward into dry papery neck (Y = -0.04 .. +0.56)
    emit_param_surface(22, 15, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        // v = 0 -> top neck (+0.56), v = 0.25 -> shoulder, v = 0.65 -> wide belly, v = 1.0 -> flat root base (-0.04)
        let (r_prof, y) = if v < 0.26 {
            let t = v / 0.26;
            let r = if v < 1e-4 { 0.0 } else { 0.048 * safe_pow(t, 0.35) + 0.145 * safe_pow(t, 1.7) };
            let y = 0.56 - t * 0.16;
            (r, y)
        } else {
            let t = (v - 0.26) / 0.74;
            let phi = t * PI;
            // Broad flattened lower belly
            let bulge = safe_pow(phi.sin(), 0.72) * (0.82 + 0.34 * t);
            let r = (0.37 * bulge).max(0.005);
            let y = 0.18 + 0.22 * phi.cos();
            (r, y)
        };
        let rib_w = 0.5 + 0.5 * (th * 14.0).cos();
        let rib = 1.0 + 0.026 * (rib_w * 2.0 - 1.0);
        let p = Vec3::new(r_prof * rib * th.cos(), y, r_prof * rib * th.sin());
        let base_c = if v < 0.24 {
            lerp_rgb(neck_straw, copper, v / 0.24)
        } else {
            lerp_rgb(vein_dark, copper, 0.38 + 0.62 * rib_w)
        };
        let col = if v > 0.90 {
            lerp_rgb(base_c, [0.54, 0.44, 0.30], (v - 0.90) / 0.10)
        } else {
            base_c
        };
        let ao = (0.50 + 0.50 * (1.0 - v * 0.60) * (0.85 + 0.15 * rib_w)).clamp(0.40, 1.0);
        (p, col, ao)
    });

    // Fine basal root tuft (10 delicate curved creamy-tan hair roots beneath basal plate)
    for ri in 0..10 {
        let a = (ri as f32 / 10.0) * TAU + hash_f32(ri as u32 * 17) * 0.35;
        let r0 = 0.03 + 0.04 * hash_f32(ri as u32 * 23 + 3);
        let spread = 0.06 + 0.06 * hash_f32(ri as u32 * 31 + 7);
        let drop = 0.11 + 0.06 * hash_f32(ri as u32 * 41 + 5);
        let root = [
            (Vec3::new(a.cos() * r0, -0.03, a.sin() * r0), 0.009, [0.74, 0.66, 0.48], 0.52),
            (Vec3::new(a.cos() * (r0 + spread * 0.55), -0.03 - drop * 0.55, a.sin() * (r0 + spread * 0.55)), 0.006, [0.80, 0.72, 0.54], 0.60),
            (Vec3::new(a.cos() * (r0 + spread), -0.03 - drop, a.sin() * (r0 + spread)), 0.003, [0.84, 0.76, 0.58], 0.65),
        ];
        emit_prim_tube(&root, 4, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);
    }
    (verts, idxs)
}

/// 13. Teardrop deep violet-to-greenish-neck Mediterranean Fig with tiny recessed ostiole!
fn build_fig_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(380);
    let mut idxs = Vec::with_capacity(1750);
    let violet = effective_tint(tint, [0.28, 0.12, 0.30]);
    let neck_green = [0.46, 0.54, 0.22];
    let bloom_tint = lerp_rgb(violet, [0.44, 0.38, 0.56], 0.36);

    emit_param_surface(18, 15, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        // Teardrop profile: slender top neck (v=0..0.32) swelling smoothly into plump heavy bottom belly (v=0.32..1.0)
        let neck_curve = if v < 0.30 {
            let t = v / 0.30;
            0.06 + 0.12 * safe_pow(t, 1.6)
        } else {
            let t = (v - 0.30) / 0.70;
            let swell = safe_pow((t * PI).sin(), 0.68) * (0.72 + 0.48 * t);
            (0.35 * swell + 0.18 * (1.0 - t) * (1.0 - t)).clamp(0.0, 0.38)
        };
        let rib = 1.0 + 0.025 * (th * 10.0).cos() * safe_pow(v, 0.7);
        // Tiny recessed ostiole dimple at very bottom (v > 0.90)
        let ostiole = if v > 0.90 {
            0.055 * safe_pow((v - 0.90) / 0.10, 2.0)
        } else {
            0.0
        };
        let r = neck_curve * rib;
        let y = 0.42 - v * 0.86 + ostiole;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let col = if v < 0.36 {
            lerp_rgb(neck_green, violet, safe_pow(v / 0.36, 1.25))
        } else if v > 0.92 {
            [0.54, 0.22, 0.20] // tiny ruby-tan ostiole rim
        } else {
            let b_mix = 0.5 + 0.5 * (th * 10.0).cos();
            lerp_rgb(violet, bloom_tint, b_mix * 0.42 * (1.0 - (v - 0.36) * 0.5))
        };
        let ao = (0.56 + 0.44 * (1.0 - v * 0.55)).clamp(0.42, 1.0);
        (p, col, ao)
    });

    // Short green stem stub (overlaps neck seamlessly)
    let stem = [
        (Vec3::new(0.0, 0.39, 0.0), 0.066, neck_green, 0.78),
        (Vec3::new(0.015, 0.49, 0.0), 0.036, [0.36, 0.46, 0.18], 0.92),
    ];
    emit_prim_tube(&stem, 6, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);
    (verts, idxs)
}

/// 14. Slightly hexagonal leathery ruby-crimson Pomegranate crowned with a dramatic 6-pointed flared tubular calyx!
fn build_pomegranate_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(580);
    let mut idxs = Vec::with_capacity(2600);
    let ruby = effective_tint(tint, [0.74, 0.12, 0.14]);
    let russet = lerp_rgb(ruby, [0.84, 0.46, 0.20], 0.42);
    let deep_ruby = scale_rgb(ruby, 0.62);

    // Slightly hexagonal leathery globe (Y = -0.42 .. +0.36)
    emit_param_surface(24, 14, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        let hex = 1.0 + 0.048 * (th * 6.0).cos() * safe_pow(sp, 0.8);
        let boxy = safe_pow(sp, 0.88);
        let r = 0.44 * boxy * hex;
        let y = -0.03 + 0.39 * cp;
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let facet = 0.5 + 0.5 * (th * 6.0).cos();
        let blush = (0.5 + 0.5 * (th * 2.0 + v * 3.0).sin()).clamp(0.0, 1.0);
        let col = lerp_rgb(deep_ruby, lerp_rgb(ruby, russet, blush * 0.45), 0.45 + 0.55 * facet);
        let ao = (0.56 + 0.44 * (1.0 - v * 0.55)).clamp(0.42, 1.0);
        (p, col, ao)
    });

    // Dramatic 6-pointed flared tubular calyx crown on top (+0.32 .. +0.56)
    let crown_neck = [
        (Vec3::new(0.0, 0.31, 0.0), 0.14, deep_ruby, 0.66),
        (Vec3::new(0.0, 0.39, 0.0), 0.125, ruby, 0.80),
        (Vec3::new(0.0, 0.45, 0.0), 0.145, russet, 0.90),
    ];
    emit_prim_tube(&crown_neck, 12, 6.0, 0.08, 0.80, false, false, &mut verts, &mut idxs);
    // Recessed dark-brown dry stamen cushion + inner crown cup wall lining
    emit_prim_ellipsoid(
        Vec3::new(0.0, 0.41, 0.0), Vec3::Y, Vec3::X, Vec3::Z,
        0.115, 0.045, 0.115, 8, 3, 0.0, 3,
        [0.24, 0.14, 0.08], [0.36, 0.22, 0.12], 0.55, &mut verts, &mut idxs,
    );
    let inner_base = verts.len() as u32;
    let cup_sides = 12usize;
    for iy in 0..=1usize {
        let (r, y, c, ao) = if iy == 0 {
            (0.140_f32, 0.45_f32, russet, 0.80_f32)
        } else {
            (0.095_f32, 0.405_f32, [0.30, 0.16, 0.10], 0.52_f32)
        };
        for ix in 0..=cup_sides {
            let u = ix as f32 / cup_sides as f32;
            let a = u * TAU;
            let n = Vec3::new(-a.cos() * 0.85, 0.52, -a.sin() * 0.85).normalize_or(Vec3::Y);
            verts.push(Vertex {
                pos: [r * a.cos(), y, r * a.sin()],
                normal: n.to_array(),
                uv: [u, iy as f32],
                color: [c[0], c[1], c[2], 1.0],
                wind: [0.0, 0.0, 0.0, ao],
            });
        }
    }
    let cup_stride = (cup_sides + 1) as u32;
    for ix in 0..cup_sides as u32 {
        let a = inner_base + ix;
        let b = a + 1;
        let c = a + cup_stride + 1;
        let d = a + cup_stride;
        idxs.extend_from_slice(&[a, c, b, a, d, c]);
    }
    // 6 thick outward-flared pointed crown lobes
    for k in 0..6 {
        let a = (k as f32 / 6.0) * TAU;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(a.sin(), 0.0, -a.cos());
        let along = (rad * 0.52 + Vec3::Y * 0.85).normalize_or(Vec3::Y);
        let up_v = along.cross(side).normalize_or(Vec3::Y);
        emit_fleshy_blade(
            rad * 0.11 + Vec3::Y * 0.41, along, side, up_v,
            0.17, 0.11, 0.028, 0.28, -0.24, 0.18, 2,
            deep_ruby, ruby, [0.48, 0.16, 0.12], 0.78, 0.84,
            &mut verts, &mut idxs,
        );
    }
    (verts, idxs)
}

/// 15. Two plump dimpled glossy dark-red Cherries hanging from a crisp Y-shaped bright-green joined pedicel!
fn build_cherry_pair_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(560);
    let mut idxs = Vec::with_capacity(2400);
    let cherry_col = effective_tint(tint, [0.64, 0.04, 0.09]);
    let cherry_hi = lerp_rgb(cherry_col, [0.92, 0.14, 0.16], 0.45);
    let cherry_deep = scale_rgb(cherry_col, 0.56);
    let stem_green = [0.26, 0.56, 0.18];
    let stem_top = [0.34, 0.46, 0.18];

    // Joined top woody-green spur (Y = +0.56 -> +0.46)
    let spur = [
        (Vec3::new(0.0, 0.56, 0.0), 0.026, stem_top, 0.94),
        (Vec3::new(0.0, 0.45, 0.0), 0.024, stem_green, 0.88),
    ];
    emit_prim_tube(&spur, 5, 0.0, 0.0, 1.0, true, false, &mut verts, &mut idxs);

    // Two cherries with slight natural height/angle asymmetry
    let pair: [(Vec3, f32, f32); 2] = [
        (Vec3::new(-0.20, -0.18, 0.03), -0.22, 0.20),
        (Vec3::new(0.21, -0.23, -0.03), 0.20, 0.195),
    ];
    for &(center, tilt_z, rad_c) in &pair {
        let dimple_top = center + Vec3::new(-tilt_z.sin() * (rad_c * 0.72), tilt_z.cos() * (rad_c * 0.72), 0.0);
        // Crisp arching bright-green stalk from Y-fork to cherry dimple
        let mid = Vec3::new(center.x * 0.52, 0.18, center.z * 0.52);
        let stalk = [
            (Vec3::new(0.0, 0.46, 0.0), 0.018, stem_green, 0.88),
            (mid, 0.014, [0.30, 0.60, 0.20], 0.86),
            (dimple_top, 0.018, [0.24, 0.50, 0.16], 0.72),
        ];
        emit_prim_tube(&stalk, 5, 0.0, 0.0, 1.0, false, false, &mut verts, &mut idxs);

        // Plump dimpled glossy cherry tilted gently by `tilt_z`
        let c_up = Vec3::new(-tilt_z.sin(), tilt_z.cos(), 0.0).normalize_or(Vec3::Y);
        let c_right = Vec3::new(tilt_z.cos(), tilt_z.sin(), 0.0).normalize_or(Vec3::X);
        let c_fwd = Vec3::Z;
        emit_param_surface(14, 10, &mut verts, &mut idxs, |u, v| {
            let th = u * TAU;
            let phi = v * PI;
            let sp = phi.sin();
            let cp = phi.cos();
            let dimple = if v < 0.24 { -0.26 * rad_c * safe_pow(1.0 - v / 0.24, 2.0) } else { 0.0 };
            // Subtle heart suture crease along one side
            let heart = 1.0 - 0.05 * safe_pow((th * 0.5).sin().abs(), 6.0) * sp;
            let r = rad_c * 1.04 * sp * heart;
            let y_l = rad_c * 0.94 * cp + dimple;
            let p = center + c_right * (r * th.cos()) + c_up * y_l + c_fwd * (r * th.sin());
            let cheek = (0.5 + 0.5 * (th - 0.8).cos()) * (1.0 - v * 0.5);
            let col = lerp_rgb(cherry_deep, lerp_rgb(cherry_col, cherry_hi, cheek), 0.35 + 0.65 * (1.0 - v * 0.55));
            let ao = if v < 0.22 { 0.54 + 0.40 * (v / 0.22) } else { (0.64 + 0.36 * (1.0 - v * 0.55)).clamp(0.45, 1.0) };
            (p, col, ao)
        });
    }
    (verts, idxs)
}

/// 16. Woody ovoid PineCone built from 5 Fibonacci spiral tiers of overlapping beveled chestnut-brown scales!
fn build_pine_cone_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(940);
    let mut idxs = Vec::with_capacity(3400);
    let chestnut = effective_tint(tint, [0.44, 0.25, 0.13]);
    let dark_core = scale_rgb(chestnut, 0.36);
    let tan_bevel = lerp_rgb(chestnut, [0.68, 0.49, 0.30], 0.58);

    // Solid dark-umber woody core axis + short top woody stalk
    emit_prim_ellipsoid(
        Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::Z,
        0.16, 0.40, 0.16, 8, 5, 0.0, 2,
        dark_core, scale_rgb(chestnut, 0.55), 0.44, &mut verts, &mut idxs,
    );
    let stalk = [
        (Vec3::new(0.0, 0.38, 0.0), 0.045, dark_core, 0.65),
        (Vec3::new(0.02, 0.49, 0.0), 0.032, chestnut, 0.88),
    ];
    emit_prim_tube(&stalk, 5, 0.0, 0.0, 1.0, false, true, &mut verts, &mut idxs);

    // 5 Fibonacci spiral tiers of overlapping beveled woody scales (6 + 9 + 11 + 10 + 7 = 43 scales)
    let tiers: [(usize, f32, f32, f32, f32, f32, f32); 5] = [
        // (cnt, y_center, r_core, pitch_rad, scale_len, scale_wid, ao)
        (6,   0.32, 0.08, -0.35, 0.20, 0.14, 0.70),
        (9,   0.18, 0.12, -0.52, 0.26, 0.17, 0.80),
        (11,  0.00, 0.14, -0.62, 0.28, 0.18, 0.90),
        (10, -0.18, 0.11, -0.78, 0.24, 0.16, 0.86),
        (7,  -0.34, 0.06, -1.08, 0.18, 0.12, 0.78),
    ];
    let mut s_idx = 0usize;
    for &(cnt, yc, rc, pitch, slen, swid, ao) in &tiers {
        for _ in 0..cnt {
            let a = s_idx as f32 * GOLDEN_ANGLE;
            s_idx += 1;
            let rad = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(a.sin(), 0.0, -a.cos());
            let along = (rad * pitch.cos() + Vec3::Y * pitch.sin()).normalize_or(rad);
            let up_v = along.cross(side).normalize_or(Vec3::Y);
            emit_fleshy_blade(
                rad * rc + Vec3::Y * yc, along, side, up_v,
                slen, swid, 0.044, 0.68, 0.16, 0.10, 2,
                dark_core, chestnut, tan_bevel, 0.72, ao * 0.65,
                &mut verts, &mut idxs,
            );
        }
    }
    (verts, idxs)
}

/// 17. Dramatic tall 14-ribbed SaguaroCactus with 2 organically curving upward side arms & pale areole dots!
fn build_saguaro_cactus_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(880);
    let mut idxs = Vec::with_capacity(3800);
    let sage = effective_tint(tint, [0.30, 0.48, 0.24]);
    let valley = [0.13, 0.26, 0.13];
    let areole = [0.78, 0.76, 0.62];

    // Helper for 14-ribbed fluted cactus column with pale spine-areole ridge dots baked along crests!
    let mut emit_cactus_column = |pts: &[(Vec3, f32)], sides: usize, ribs: f32, cap_base: bool| {
        let n_rings = pts.len();
        let stride = sides + 1;
        let base_v = verts.len() as u32;
        let mut pos_g = vec![Vec3::ZERO; n_rings * stride];
        let mut col_g = vec![[1.0f32; 3]; n_rings * stride];
        let mut ao_g = vec![1.0f32; n_rings * stride];
        let mut frames = Vec::with_capacity(n_rings);
        let mut prev_n = Vec3::X;

        for (ri, &(center, rad)) in pts.iter().enumerate() {
            let t = ri as f32 / (n_rings - 1).max(1) as f32;
            let tang = if ri == 0 {
                (pts[1].0 - center).normalize_or(Vec3::Y)
            } else if ri + 1 == n_rings {
                (center - pts[ri - 1].0).normalize_or(Vec3::Y)
            } else {
                (pts[ri + 1].0 - pts[ri - 1].0).normalize_or(Vec3::Y)
            };
            let (tt, nn, bb) = safe_frame(tang, prev_n);
            prev_n = nn;
            frames.push((tt, nn, bb));

            for si in 0..=sides {
                let u = if si == sides { 0.0 } else { si as f32 / sides as f32 };
                let a = u * TAU;
                let rib_cos = (a * ribs).cos(); // +1 crest, -1 deep valley
                let dome_fade = (1.0 - safe_pow(t, 6.0)).clamp(0.15, 1.0);
                let r_eff = (rad * (1.0 + 0.14 * rib_cos * dome_fade)).max(0.01);
                let dir_r = nn * a.cos() + bb * a.sin();
                let p = center + dir_r * r_eff;
                let crest_f = (0.5 + 0.5 * rib_cos).clamp(0.0, 1.0);
                // Pale spine-areole dots spaced cleanly along every rib crest!
                let dot_wave = (t * 14.0 * PI).sin().abs();
                let is_areole = safe_pow(crest_f, 5.0) * safe_pow(dot_wave, 4.0) * dome_fade;
                let base_c = lerp_rgb(valley, sage, safe_pow(crest_f, 0.85));
                let c = lerp_rgb(base_c, areole, (is_areole * 0.72).clamp(0.0, 0.75));
                let ao = ((0.52 + 0.48 * crest_f) * (0.72 + 0.28 * t)).clamp(0.40, 1.0);
                let idx = ri * stride + si;
                pos_g[idx] = p;
                col_g[idx] = c;
                ao_g[idx] = ao;
            }
        }
        for ri in 0..n_rings {
            let v = ri as f32 / (n_rings - 1).max(1) as f32;
            let (_, nn, bb) = frames[ri];
            for si in 0..=sides {
                let u = si as f32 / sides as f32;
                let idx = ri * stride + si;
                let si_l = if si == 0 { sides - 1 } else { si - 1 };
                let si_r = if si >= sides { 1 } else { si + 1 };
                let du = pos_g[ri * stride + si_r] - pos_g[ri * stride + si_l];
                let dv = pos_g[(ri + 1).min(n_rings - 1) * stride + si]
                    - pos_g[ri.saturating_sub(1) * stride + si];
                let fallback = (nn * (u * TAU).cos() + bb * (u * TAU).sin()).normalize_or(nn);
                let n = du.cross(dv).normalize_or(fallback);
                let c = col_g[idx];
                verts.push(Vertex {
                    pos: pos_g[idx].to_array(),
                    normal: n.to_array(),
                    uv: [u, v],
                    color: [c[0], c[1], c[2], 1.0],
                    wind: [0.0, 0.0, 0.0, ao_g[idx]],
                });
            }
        }
        let st_u32 = stride as u32;
        for ri in 0..(n_rings - 1) as u32 {
            let r0 = base_v + ri * st_u32;
            let r1 = r0 + st_u32;
            for si in 0..sides as u32 {
                idxs.extend_from_slice(&[r0 + si, r0 + si + 1, r1 + si + 1, r0 + si, r1 + si + 1, r1 + si]);
            }
        }
        // Rounded dome cap at apex
        let (tt, _, _) = frames[n_rings - 1];
        let last = pts[n_rings - 1];
        let cap_idx = verts.len() as u32;
        verts.push(Vertex {
            pos: (last.0 + tt * (last.1 * 0.55)).to_array(),
            normal: tt.to_array(),
            uv: [0.5, 1.0],
            color: [areole[0] * 0.9, areole[1] * 0.9, areole[2] * 0.85, 1.0],
            wind: [0.0, 0.0, 0.0, 0.96],
        });
        let last_row = base_v + (n_rings - 1) as u32 * st_u32;
        for si in 0..sides as u32 {
            idxs.extend_from_slice(&[cap_idx, last_row + si, last_row + si + 1]);
        }
        if cap_base {
            let b_idx = verts.len() as u32;
            verts.push(Vertex {
                pos: pts[0].0.to_array(),
                normal: [0.0, -1.0, 0.0],
                uv: [0.5, 0.0],
                color: [valley[0], valley[1], valley[2], 1.0],
                wind: [0.0, 0.0, 0.0, 0.45],
            });
            for si in 0..sides as u32 {
                idxs.extend_from_slice(&[b_idx, base_v + si + 1, base_v + si]);
            }
        }
    };

    // Main tall 14-ribbed columnar trunk (Y = 0.0 .. 2.10)
    let mut main_pts = Vec::with_capacity(13);
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let y = t * 2.08;
        let r = if i == 12 {
            0.09
        } else if i == 11 {
            0.18
        } else {
            0.22 + 0.055 * (t * PI).sin()
        };
        main_pts.push((Vec3::new(0.015 * (t * PI).sin(), y, 0.0), r));
    }
    emit_cactus_column(&main_pts, 28, 14.0, true);

    // Right arm: exits at Y = 0.76, curves gracefully outward (+X) and upward to Y = 1.66
    let arm_r = [
        (Vec3::new(0.14, 0.78, 0.02), 0.11),
        (Vec3::new(0.32, 0.79, 0.03), 0.145),
        (Vec3::new(0.46, 0.88, 0.04), 0.165),
        (Vec3::new(0.52, 1.06, 0.04), 0.175),
        (Vec3::new(0.53, 1.32, 0.03), 0.170),
        (Vec3::new(0.52, 1.56, 0.02), 0.140),
        (Vec3::new(0.52, 1.66, 0.02), 0.075),
    ];
    emit_cactus_column(&arm_r, 20, 10.0, false);

    // Left arm: exits higher at Y = 1.06, sweeps opposite (-X, slight +Z twist) and upward to Y = 1.88
    let arm_l = [
        (Vec3::new(-0.14, 1.06, -0.04), 0.105),
        (Vec3::new(-0.32, 1.08, -0.09), 0.140),
        (Vec3::new(-0.44, 1.18, -0.12), 0.155),
        (Vec3::new(-0.48, 1.38, -0.14), 0.160),
        (Vec3::new(-0.47, 1.62, -0.14), 0.152),
        (Vec3::new(-0.46, 1.80, -0.13), 0.125),
        (Vec3::new(-0.46, 1.88, -0.13), 0.068),
    ];
    emit_cactus_column(&arm_l, 20, 10.0, false);
    (verts, idxs)
}

/// 18. Branching cluster of 7 flat obovate fleshy PricklyPear Opuntia pads with glochids & crimson tunas!
fn build_prickly_pear_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(880);
    let mut idxs = Vec::with_capacity(3600);
    let pad_green = effective_tint(tint, [0.28, 0.48, 0.24]);
    let pad_dark = scale_rgb(pad_green, 0.72);
    let glochid = [0.76, 0.64, 0.34];
    let tuna_crimson = [0.78, 0.14, 0.26];

    let mut emit_pad = |base: Vec3, yaw: f32, tilt: f32, h: f32, w: f32, thick: f32, young: bool| -> Vec3 {
        let up_dir = Vec3::new(tilt.sin() * yaw.cos(), tilt.cos(), tilt.sin() * yaw.sin()).normalize_or(Vec3::Y);
        let right_raw = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        let (pu, pr, pf_raw) = safe_frame(up_dir, right_raw);
        // Ensure pr x pu = +pf (same handedness as X x Y = +Z) so emit_param_surface is outward CCW!
        let pf = if pr.cross(pu).dot(pf_raw) < 0.0 { -pf_raw } else { pf_raw };
        let base_c = if young { lerp_rgb(pad_green, [0.40, 0.58, 0.24], 0.45) } else { pad_green };

        emit_param_surface(14, 8, &mut verts, &mut idxs, |u, v| {
            let th = u * TAU;
            let phi = v * PI; // 0 = top rim, 1 = narrow attachment base
            let sp = phi.sin();
            // Obovate paddle silhouette: broader upper half, narrower lower base!
            let obovate = 1.24 - 0.56 * v;
            let rw = w * 0.5 * safe_pow(sp, 0.72) * obovate;
            let rt = thick * 0.5 * safe_pow(sp, 0.78);
            let y_l = h * (0.5 + 0.5 * phi.cos());
            let p = base + pu * y_l + pr * (rw * th.cos()) + pf * (rt * th.sin());
            // Subtle diagonal glochid areole dot grid across pad faces
            let g1 = ((u * 8.0 + v * 5.0) * TAU).cos();
            let g2 = ((u * 8.0 - v * 5.0) * TAU).cos();
            let dot = safe_pow(((g1 + g2) * 0.5).max(0.0), 5.0);
            let col = lerp_rgb(lerp_rgb(pad_dark, base_c, 1.0 - v * 0.45), glochid, dot * 0.68);
            let ao = (0.56 + 0.44 * (1.0 - v * 0.50)).clamp(0.42, 1.0);
            (p, col, ao)
        });
        base + pu * (h * 0.90)
    };

    // 7 branching obovate Opuntia pads growing edge-to-edge in 3D space
    let p0_top = emit_pad(Vec3::new(0.0, 0.0, 0.0), 0.10, 0.06, 0.44, 0.34, 0.095, false);
    let p1_top = emit_pad(p0_top + Vec3::new(-0.11, -0.05, 0.01), 0.35, -0.58, 0.40, 0.30, 0.082, false);
    let p2_top = emit_pad(p0_top + Vec3::new(0.11, -0.04, -0.02), -0.30, 0.55, 0.42, 0.31, 0.084, false);
    let p3_top = emit_pad(p1_top + Vec3::new(-0.08, -0.04, 0.03), 0.85, -0.42, 0.34, 0.25, 0.072, false);
    let p4_top = emit_pad(p1_top + Vec3::new(0.07, -0.02, -0.02), -0.15, 0.26, 0.35, 0.26, 0.072, true);
    let p5_top = emit_pad(p2_top + Vec3::new(0.09, -0.04, 0.04), -0.75, 0.44, 0.34, 0.25, 0.070, false);
    let p6_top = emit_pad(p2_top + Vec3::new(-0.06, -0.02, -0.04), 0.25, -0.22, 0.30, 0.22, 0.064, true);

    // 5 plump crimson pear tunas perched along upper pad rims!
    let tunas = [
        p3_top + Vec3::new(-0.04, 0.04, 0.02),
        p4_top + Vec3::new(0.02, 0.05, 0.0),
        p4_top + Vec3::new(-0.06, 0.02, 0.01),
        p5_top + Vec3::new(0.04, 0.04, 0.02),
        p6_top + Vec3::new(0.0, 0.05, -0.01),
    ];
    for (ti, &tpos) in tunas.iter().enumerate() {
        emit_prim_ellipsoid(
            tpos, Vec3::Y, Vec3::X, Vec3::Z,
            0.048, 0.072, 0.048, 7, 4, 0.0, ti as u32 + 11,
            [0.36, 0.46, 0.22], tuna_crimson, 0.92, &mut verts, &mut idxs,
        );
    }
    (verts, idxs)
}

/// 19. Stout 18-ribbed globose BarrelCactus with deep valleys, golden spine ridges, woolly crown & yellow flowers!
fn build_barrel_cactus_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(840);
    let mut idxs = Vec::with_capacity(3700);
    let cactus_green = effective_tint(tint, [0.22, 0.44, 0.19]);
    let valley_dark = [0.10, 0.24, 0.11];
    let golden_spine = [0.94, 0.80, 0.24];
    let wool_cream = [0.88, 0.82, 0.64];

    // 18-ribbed globose fluted body (Y = 0.0 .. 0.78, sides = 36 => exact 18 crests + 18 valleys!)
    emit_param_surface(36, 12, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        let rib_cos = (th * 18.0).cos();
        let crown_dip = if v < 0.18 { -0.07 * safe_pow(1.0 - v / 0.18, 2.0) } else { 0.0 };
        let r = 0.44 * safe_pow(sp, 0.86) * (1.0 + 0.12 * rib_cos * sp);
        let y = (0.39 + 0.39 * cp + crown_dip).max(0.0);
        let p = Vec3::new(r * th.cos(), y, r * th.sin());

        let crest_f = (0.5 + 0.5 * rib_cos).clamp(0.0, 1.0);
        let areole = safe_pow(crest_f, 4.0) * (0.55 + 0.45 * (v * 18.0 * PI).sin().abs());
        let body_c = lerp_rgb(valley_dark, cactus_green, safe_pow(crest_f, 0.8));
        let col = if v < 0.15 {
            lerp_rgb(wool_cream, golden_spine, v / 0.15)
        } else {
            lerp_rgb(body_c, golden_spine, (areole * 0.76).clamp(0.0, 0.82))
        };
        let ao = ((0.44 + 0.56 * crest_f) * (0.55 + 0.45 * (1.0 - v * 0.65))).clamp(0.36, 1.0);
        (p, col, ao)
    });

    // Woolly golden-cream crown cushion
    emit_prim_ellipsoid(
        Vec3::new(0.0, 0.73, 0.0), Vec3::Y, Vec3::X, Vec3::Z,
        0.16, 0.055, 0.16, 10, 3, 0.08, 17,
        [0.74, 0.66, 0.44], wool_cream, 0.90, &mut verts, &mut idxs,
    );

    // Ring of 9 small sunny-yellow crown flowers around the woolly apex!
    for fi in 0..9 {
        let a = (fi as f32 / 9.0) * TAU;
        let rad = Vec3::new(a.cos(), 0.0, a.sin());
        let fpos = rad * 0.145 + Vec3::Y * 0.755;
        // Each tiny crown blossom: 5 golden petals around a warm saffron center
        let f_axis = (Vec3::Y * 0.88 + rad * 0.46).normalize_or(Vec3::Y);
        let (fu, fr, ff) = safe_frame(f_axis, Vec3::X);
        emit_prim_ellipsoid(
            fpos, fu, fr, ff,
            0.052, 0.042, 0.052, 6, 3, 0.14, fi as u32 * 23 + 5,
            [0.86, 0.56, 0.06], [0.99, 0.86, 0.14], 0.96, &mut verts, &mut idxs,
        );
    }
    (verts, idxs)
}

/// 20. Photorealistic EcheveriaRosette (*Echeveria elegans*): 56..61 razor-smooth (`18 x 12`) closed
/// plump fleshy spatulate succulent leaves in 137.508 deg phyllotaxis with zero self-clipping,
/// ZERO polygonal edge faceting, ZERO opaque dew ball bearings, rich luminous pale jade-sage
/// farina (`[0.36, 0.52, 0.47]` -> `[0.48, 0.62, 0.54]`), crisp delicate translucent rose-crimson
/// marginal edge line, and 9 irregular softly curled dried basal leaves peeking casually beneath!
fn build_echeveria_rosette_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(16500);
    let mut idxs = Vec::with_capacity(72000);

    let mix_val = tint[0] * 997.0 + tint[1] * 541.0 + tint[2] * 313.0;
    let rosette_seed: u32 = ((mix_val * 64.0).round() as i32 as u32)
        .wrapping_mul(0x9E37_79B9)
        ^ ((tint[0] * 4093.0).round() as i32 as u32).wrapping_mul(0x85EB_CA6B)
        ^ ((tint[1] * 3571.0).round() as i32 as u32).wrapping_mul(0xC2B2_AE35)
        ^ ((tint[2] * 2999.0).round() as i32 as u32).wrapping_mul(0x27D4_EB2F);

    let rot0 = hash_f32(rosette_seed ^ 0x1357_9BDF) * TAU;
    let lean_x = (hash_f32(rosette_seed ^ 0x2468_ACE0) - 0.5) * 0.085;
    let lean_z = (hash_f32(rosette_seed ^ 0x369C_F124) - 0.5) * 0.085;
    let ros_up = Vec3::new(lean_x, 1.0, lean_z).normalize_or(Vec3::Y);
    let (_, ros_right, ros_fwd_raw) = safe_frame(ros_up, Vec3::X);
    let ros_fwd = if ros_right.cross(ros_up).dot(ros_fwd_raw) < 0.0 {
        -ros_fwd_raw
    } else {
        ros_fwd_raw
    };

    // Rich luminous pale jade-sage palette:
    // inner `[0.36, 0.52, 0.47]` -> mid `[0.43, 0.58, 0.51]` -> luminous outer jade-sage `[0.48, 0.62, 0.54]`!
    let center_sage = [0.36, 0.52, 0.47];
    let mid_sage = [0.43, 0.58, 0.51];
    let outer_sage = [0.48, 0.62, 0.54];
    let mucro_rose = [0.76, 0.20, 0.28];

    let white_dist = (tint[0] - 1.0).abs() + (tint[1] - 1.0).abs() + (tint[2] - 1.0).abs();
    let tint_sum = tint[0] + tint[1] + tint[2];
    let (c_inner, c_mid, c_outer) = if white_dist > 0.04 && tint_sum > 0.04 {
        let muted_t = [
            (tint[0] * 0.50).clamp(0.28, 0.54),
            (tint[1] * 0.60).clamp(0.38, 0.64),
            (tint[2] * 0.54).clamp(0.32, 0.58),
        ];
        (
            lerp_rgb(center_sage, muted_t, 0.14),
            lerp_rgb(mid_sage, scale_rgb(muted_t, 1.05), 0.14),
            lerp_rgb(outer_sage, muted_t, 0.12),
        )
    } else {
        (center_sage, mid_sage, outer_sage)
    };

    // Concealed dark-shadow succulent caudex stem heart inside tight bud center
    emit_prim_ellipsoid(
        ros_up * 0.075, ros_up, ros_right, ros_fwd,
        0.048, 0.072, 0.048, 8, 4, 0.0, rosette_seed ^ 13,
        scale_rgb(c_inner, 0.50), scale_rgb(c_inner, 0.72), 0.34,
        &mut verts, &mut idxs,
    );

    // 9 irregular, organically clustered, softly curled withered basal leaves (wildly varied
    // size, angle, lateral hook & curl — NEVER a symmetric skirt of identical brown triangles!)
    let mut w_ang = rot0 + hash_f32(rosette_seed ^ 0x41B2) * 1.2;
    for wi in 0..9usize {
        let w_seed = rosette_seed ^ (wi as u32 * 97 + 409);
        // Uneven organic angular steps (some paired closely, some wide natural gaps!)
        w_ang += 0.38 + 0.64 * hash_f32(w_seed ^ 0x19C3);
        let rad = (ros_right * w_ang.cos() + ros_fwd * w_ang.sin()).normalize_or(ros_right);
        let side = (-ros_right * w_ang.sin() + ros_fwd * w_ang.cos()).normalize_or(ros_fwd);
        let elev = -0.04 + 0.11 * hash_f32(w_seed + 5);
        let along = (rad * elev.cos() + ros_up * elev.sin()).normalize_or(rad);
        let up_v = along.cross(side).normalize_or(ros_up);
        let r_anc = 0.160 + 0.070 * hash_f32(w_seed + 11);
        let y_anc = 0.012 + 0.018 * hash_f32(w_seed + 17);
        let wlen = 0.21 + 0.17 * hash_f32(w_seed + 23);
        let wwid = 0.068 + 0.060 * hash_f32(w_seed + 29);
        emit_withered_basal_leaf(
            rad * r_anc + ros_up * y_anc,
            along, side, up_v,
            wlen, wwid, w_seed,
            &mut verts, &mut idxs,
        );
    }

    let total = 56usize + (rosette_seed as usize % 6);
    for i in 0..total {
        let frac = i as f32 / (total - 1) as f32;
        let l_seed = rosette_seed ^ (i as u32 * 73 + 19);
        let h0 = hash_f32(l_seed ^ 0x1B31) - 0.5;
        let h1 = hash_f32(l_seed ^ 0x5C79) - 0.5;
        let h2 = hash_f32(l_seed ^ 0x9E23) - 0.5;
        let h3 = hash_f32(l_seed ^ 0xD457) - 0.5;
        let h4 = hash_f32(l_seed ^ 0x3A8F) - 0.5;

        let ang = rot0 + i as f32 * GOLDEN_ANGLE + h0 * 0.050;
        let rad = (ros_right * ang.cos() + ros_fwd * ang.sin()).normalize_or(ros_right);
        let side_raw = (ros_right * ang.sin() - ros_fwd * ang.cos()).normalize_or(ros_fwd);

        // Strictly monotonic elevation (`1.34 -> 0.12 rad`) + clean vertical caudex spacing => ZERO clipping!
        let elev = (1.34 - safe_pow(frac, 0.78) * 1.22 + h1 * 0.022).clamp(0.115, 1.36);
        let along = (rad * elev.cos() + ros_up * elev.sin()).normalize_or(ros_up);
        let up_raw = along.cross(side_raw).normalize_or(ros_up);
        let roll = h4 * 0.052;
        let side = (side_raw * roll.cos() + up_raw * roll.sin()).normalize_or(side_raw);
        let up_v = along.cross(side).normalize_or(up_raw);

        let r0 = 0.012 + safe_pow(frac, 0.88) * 0.176;
        let y0 = 0.155 - safe_pow(frac, 0.92) * 0.112;
        let blen = (0.140 + safe_pow(frac, 0.72) * 0.375) * (1.0 + h2 * 0.17);
        let bwid = (0.084 + safe_pow(frac, 0.68) * 0.188) * (1.0 + h3 * 0.16);
        // Plumper, thicker fleshy succulent leaves (`* 1.18`)!
        let bthick = (0.023 + safe_pow(frac, 0.84) * 0.025) * 1.18 * (1.0 + h1 * 0.07);
        let curve_up = (0.165 - frac * 0.085 + h0 * 0.018).clamp(0.055, 0.190);

        let tone_jit = 0.95 + (h2 + 0.5) * 0.10;
        let body_sage = lerp_rgb3(c_inner, c_mid, c_outer, frac, 0.52);
        let leaf_base = scale_rgb(body_sage, tone_jit * (0.90 + 0.09 * frac));
        let leaf_farina = scale_rgb(lerp_rgb(body_sage, [0.58, 0.70, 0.65], 0.36 - 0.10 * frac), tone_jit);
        let leaf_under = scale_rgb(lerp_rgb(body_sage, [0.38, 0.52, 0.44], 0.28 * frac), tone_jit * 0.92);

        emit_succulent_spoon_leaf(
            rad * r0 + ros_up * y0,
            along, side, up_v,
            blen, bwid, bthick, curve_up, frac, l_seed,
            leaf_base, leaf_farina, leaf_under, mucro_rose,
            &mut verts, &mut idxs,
        );
    }

    (verts, idxs)
}

/// 21. Museum-grade *Amanita muscaria* MushroomCap (+ single smooth closed young crimson-white button egg):
/// - `56 x 24` rich glossy crimson-to-amber-orange cap (`[0.62, 0.025, 0.010]` crown ->
///   `[0.78, 0.09, 0.015]` mid -> `[0.86, 0.22, 0.025]` striated edge) with subtle organic radial
///   micro-bumps and crisp pectinate margin striations
/// - 150 multi-scale irregular crumbly warm-ivory veil fragments (`[0.94, 0.90, 0.80]` top with
///   subtle pale buff undersides `[0.78, 0.70, 0.56]`, tapering from chunky crown crusts to dense
///   tiny speckled rim flakes — ZERO huge uniform grey clay blobs!)
/// - 64-sided paper-thin softly draped bell skirt annulus (`SIDES = 64, SEGS = 12`) hanging closely
///   and delicately downward along the upper stipe with ultra-fine soft papery vertical pleats and a
///   C-infinity smooth softly undulating organic torn hem (ZERO jagged sawtooth zig-zag cone!)
/// - Softly shaggy creamy-white fibrous stipe (`36 x 22`, `[0.92, 0.88, 0.80]`) tapering into a soft
///   pale creamy-buff bulbous volva base studded with 42 tiny low irregular pale-cream shaggy wart
///   flakes tucked cleanly into the moss (ZERO painted brown clay rings!)
/// - 56 crisp radial underside gill blades (`lamellae`) + single smooth glossy closed young button egg!
fn build_mushroom_cap_mesh(tint: [f32; 3]) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(15500);
    let mut idxs = Vec::with_capacity(42000);

    // Rich glossy scarlet-to-amber-orange Amanita muscaria cuticle palette
    let warm_shift = ((tint[1] - 0.10) * 0.12).clamp(-0.008, 0.014);
    let cap_crown = [0.62, (0.025 + warm_shift * 0.35).clamp(0.018, 0.040), 0.010];
    let cap_mid = [0.78, (0.090 + warm_shift * 0.60).clamp(0.078, 0.120), 0.015];
    let cap_rim = [0.86, (0.220 + warm_shift).clamp(0.195, 0.255), 0.025];
    let cap_damp_dark = [0.46, 0.016, 0.007];
    let cream_stipe = [0.92, 0.88, 0.80];
    let cream_gill = [0.94, 0.91, 0.83];
    let gill_crevice = [0.62, 0.55, 0.44];
    let volva_cream = [0.90, 0.85, 0.74];
    let volva_buff = [0.82, 0.75, 0.62];
    let moss_soil_tuck = [0.64, 0.55, 0.41];
    let wart_ivory = [0.94, 0.90, 0.80];
    let wart_buff = [0.78, 0.70, 0.56];
    let skirt_ivory = [0.94, 0.91, 0.82];

    // Smooth organic curved stipe spine (y = 0.09 .. 0.76)
    let stipe_center = |t: f32| -> Vec3 {
        let x = 0.022 * (t * PI).sin() + 0.014 * t;
        let z = 0.012 * (t * PI * 1.1).sin() + 0.007 * t;
        let y = 0.09 + t * 0.670;
        Vec3::new(x, y, z)
    };
    let stipe_rad_at = |t: f32| -> f32 {
        // Gentle organic swelling into lower bulb rather than dead-straight cone!
        let bulb_flare = 0.018 * safe_pow((1.0 - t).max(0.0), 2.4);
        0.096 * (1.0 - 0.34 * safe_pow(t, 0.90))
            + bulb_flare
            + 0.004 * (1.0 - safe_div((t - 0.80).abs(), 0.14).min(1.0))
    };
    let cap_cx = 0.014_f32;
    let cap_cz = 0.007_f32;

    // 1. Soft pale creamy-buff bulbous volva base sitting cleanly at Y = 0.0 .. 0.225 (ZERO brown clay rings!)
    let bulb_pos_n = |th: f32, v: f32| -> (Vec3, Vec3) {
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        let asym = 1.0 + 0.042 * (th * 2.0 + 0.5).cos() + 0.022 * (th * 3.0 - 0.8).sin();
        let micro = 1.0 + 0.012 * (th * 9.0 + v * 6.0).sin() * sp;
        let r = 0.142 * sp * (0.86 + 0.24 * v) * asym * micro;
        let y = (0.114 + 0.112 * cp).max(0.0);
        let p = Vec3::new(r * th.cos(), y, r * th.sin());
        let n = Vec3::new(sp * th.cos(), cp * 0.90, sp * th.sin()).normalize_or(Vec3::Y);
        (p, n)
    };
    emit_param_surface(32, 14, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let (p, _) = bulb_pos_n(th, v);
        let mottle = 0.5 + 0.5 * (th * 6.0 + v * 11.0).sin() * (th * 4.0 - v * 8.0).cos();
        // Luminous pale creamy-buff volva flesh with gentle moss-tuck tint strictly at very bottom
        let base_c = lerp_rgb(volva_cream, volva_buff, (0.20 + 0.65 * v + 0.15 * mottle).clamp(0.0, 1.0));
        let soil_w = safe_pow(safe_div((v - 0.72).max(0.0), 0.28), 1.35);
        let col = lerp_rgb(base_c, moss_soil_tuck, (soil_w * 0.68).clamp(0.0, 0.72));
        let ao = (0.64 + 0.32 * (1.0 - v * 0.55)).clamp(0.56, 0.96);
        (p, col, ao)
    });

    // 42 tiny low irregular pale-cream shaggy volval wart flakes studded organically around the
    // creamy-buff basal bulb & lower transition tucked into the moss (replaces painted brown clay rings!)
    for vi in 0..42usize {
        let seed = vi as u32 * 67 + 193;
        let band = vi % 3;
        let v_band = match band {
            0 => 0.26 + 0.12 * hash_f32(seed + 1), // upper bulb collar zone
            1 => 0.44 + 0.14 * hash_f32(seed + 1), // mid bulb shaggy band
            _ => 0.62 + 0.14 * hash_f32(seed + 1), // lower bulb moss-tuck band
        };
        let th_v = vi as f32 * GOLDEN_ANGLE + (hash_f32(seed + 3) - 0.5) * 0.34;
        let (vp, vn) = bulb_pos_n(th_v, v_band);
        let (wu, wr, wf) = safe_frame(vn, Vec3::Y);
        let w_rad = (0.011 + 0.011 * hash_f32(seed + 5)) * if band == 0 { 0.88 } else { 1.05 };
        let h_flat = (w_rad * (0.24 + 0.16 * hash_f32(seed + 11))).clamp(0.0022, 0.0068);
        let c_top = scale_rgb([0.93, 0.89, 0.78], 0.94 + 0.09 * hash_f32(seed + 7));
        let c_base = scale_rgb([0.80, 0.73, 0.60], 0.92 + 0.10 * hash_f32(seed + 13));
        emit_crumbly_velum_wart(
            vp, wu, wr, wf,
            w_rad, h_flat, 3.8, seed,
            c_base, c_top, (0.82 + 0.14 * (1.0 - v_band * 0.45)).clamp(0.72, 0.96),
            &mut verts, &mut idxs,
        );
    }

    // 2. Softly shaggy creamy-white fibrous stipe (`36 x 22`, `[0.92, 0.88, 0.80]`) with fine subtle
    //    organic fiber roughness & delicate flocculose veil wisps (ZERO dead-smooth grey cone!)
    {
        let st_sides = 36usize;
        let st_segs = 22usize;
        let st_stride = st_sides + 1;
        let st_base_v = verts.len() as u32;
        let mut s_pos = vec![Vec3::ZERO; (st_segs + 1) * st_stride];
        let mut s_col = vec![[1.0f32; 3]; (st_segs + 1) * st_stride];
        let mut s_ao = vec![1.0f32; (st_segs + 1) * st_stride];

        for iy in 0..=st_segs {
            let t = 1.0 - (iy as f32 / st_segs as f32);
            let c = stipe_center(t);
            let base_r = stipe_rad_at(t);
            let bulb_w = safe_pow(safe_div((0.22 - t).max(0.0), 0.22), 1.45);
            let top_sh = safe_pow(safe_div((t - 0.84).max(0.0), 0.16), 1.35);

            for ix in 0..=st_sides {
                let u = if ix == st_sides { 0.0 } else { ix as f32 / st_sides as f32 };
                let a = u * TAU;
                // Organic ovality + fine longitudinal fungal fiber roughness + soft lower flocculose tufts
                let gentle_oval = 0.018 * (a * 2.0 + 0.6).cos() + 0.008 * (a * 3.0 - 0.7).sin();
                let fiber_rough = 0.0075 * (a * 11.0 + t * 5.0).sin()
                    + 0.0065 * (a * 7.0 + t * 24.0).sin() * (a * 5.0 - t * 17.0).cos()
                    + 0.0055 * (t * 36.0 + a * 4.0).cos() * (1.0 - t * 0.55);
                let r = (base_r * (1.0 + gentle_oval + fiber_rough)).max(0.02);
                let p = c + Vec3::new(r * a.cos(), 0.0, r * a.sin());

                let fib_tone = 0.96 + 0.06 * (0.5 + 0.5 * (a * 11.0 + t * 5.0).sin())
                    + 0.03 * (0.5 + 0.5 * (t * 36.0 + a * 4.0).cos());
                let mut col = scale_rgb(cream_stipe, fib_tone);
                if bulb_w > 1e-4 {
                    col = lerp_rgb(col, volva_buff, (bulb_w * 0.52).clamp(0.0, 0.58));
                }
                if top_sh > 1e-4 {
                    col = lerp_rgb(col, gill_crevice, top_sh * 0.42);
                }
                // Luminous creamy-white stipe AO so stipe never reads dull grey!
                let ao = ((0.76 + 0.22 * (t * PI * 0.85).sin().max(0.0))
                    * (1.0 - 0.28 * top_sh)
                    * (1.0 - 0.12 * bulb_w))
                    .clamp(0.56, 0.98);
                let idx = iy * st_stride + ix;
                s_pos[idx] = p;
                s_col[idx] = clamp_rgb(col);
                s_ao[idx] = ao;
            }
        }
        for iy in 0..=st_segs {
            let v = iy as f32 / st_segs as f32;
            for ix in 0..=st_sides {
                let u = ix as f32 / st_sides as f32;
                let idx = iy * st_stride + ix;
                let ix_l = if ix == 0 { st_sides - 1 } else { ix - 1 };
                let ix_r = if ix >= st_sides { 1 } else { ix + 1 };
                let du = s_pos[iy * st_stride + ix_r] - s_pos[iy * st_stride + ix_l];
                let dv = s_pos[(iy + 1).min(st_segs) * st_stride + ix]
                    - s_pos[iy.saturating_sub(1) * st_stride + ix];
                let fallback = Vec3::new((u * TAU).cos(), 0.0, (u * TAU).sin());
                let n = du.cross(dv).normalize_or(fallback);
                let c = s_col[idx];
                verts.push(Vertex {
                    pos: s_pos[idx].to_array(),
                    normal: n.to_array(),
                    uv: [u, v],
                    color: [c[0], c[1], c[2], 1.0],
                    wind: [0.0, 0.0, 0.0, s_ao[idx]],
                });
            }
        }
        let st_u32 = st_stride as u32;
        for iy in 0..st_segs as u32 {
            let r0 = st_base_v + iy * st_u32;
            let r1 = r0 + st_u32;
            for ix in 0..st_sides as u32 {
                idxs.extend_from_slice(&[r0 + ix, r0 + ix + 1, r1 + ix + 1, r0 + ix, r1 + ix + 1, r1 + ix]);
            }
        }
    }

    // 3. 64-SIDED PAPER-THIN SOFTLY DRAPED BELL SKIRT ANNULUS (`SIDES = 64, SEGS = 12`):
    //    Hangs closely and delicately downward along the upper stipe with ultra-fine soft papery
    //    vertical pleats and a C-infinity smooth softly undulating organic torn hem (ZERO jagged
    //    sawtooth zig-zag origami cone!)
    {
        let ann_sides = 64usize;
        let ann_segs = 12usize;
        let ann_stride = ann_sides + 1;
        let attach_t = 0.81_f32;
        let attach_c = stipe_center(attach_t);
        let r_attach = stipe_rad_at(attach_t);
        let mut a_pos = vec![Vec3::ZERO; (ann_segs + 1) * ann_stride];
        let mut a_col_out = vec![[1.0f32; 3]; (ann_segs + 1) * ann_stride];
        let mut a_col_in = vec![[1.0f32; 3]; (ann_segs + 1) * ann_stride];
        let mut a_ao_out = vec![1.0f32; (ann_segs + 1) * ann_stride];
        let mut a_ao_in = vec![1.0f32; (ann_segs + 1) * ann_stride];

        // Pure C-infinity smooth low-frequency undulating hem drop (ZERO per-vertex hash zig-zags!)
        let mut hem_drop = vec![0.150_f32; ann_stride];
        for ix in 0..=ann_sides {
            let k = if ix == ann_sides { 0usize } else { ix };
            let a = (k as f32 / ann_sides as f32) * TAU;
            let w1 = 0.024 * (a * 3.0 + 0.45).sin();
            let w2 = 0.015 * (a * 5.0 - 0.85).cos();
            let w3 = 0.008 * (a * 7.0 + 1.20).sin();
            hem_drop[ix] = 0.148 + w1 + w2 + w3;
        }

        for iy in 0..=ann_segs {
            let t = iy as f32 / ann_segs as f32; // 0 = snug upper stipe collar -> 1 = soft hanging hem
            let drape_env = safe_pow(t, 0.88);
            for ix in 0..=ann_sides {
                let u = if ix == ann_sides { 0.0 } else { ix as f32 / ann_sides as f32 };
                let a = u * TAU;
                let local_drop = hem_drop[ix] * safe_pow(t, 1.08);
                let st_t = (attach_t - safe_div(local_drop, 0.670)).clamp(0.42, 0.82);
                let c_stipe = stipe_center(st_t);
                // Hangs closely and gracefully along upper stipe (soft S-drape bell, NOT stiff wide cone!)
                let r_local_stipe = stipe_rad_at(st_t);
                let bell_drape = 0.002
                    + 0.030 * safe_pow((t * PI * 0.55).sin().max(0.0), 0.72)
                    + 0.016 * safe_pow(t, 1.85);
                let soft_cloth_fold = (0.0075 * (a * 4.0 + 0.6).sin() + 0.0042 * (a * 6.0 - 0.5).cos()) * drape_env;
                // Ultra-fine soft papery vertical pleats (cleanly oversampled on 64 sides)
                let fine_pleat = (0.0018 * (a * 16.0 + 0.3).cos() + 0.0009 * (a * 24.0 - 0.4).sin())
                    * safe_pow(t, 0.55);
                let r = (r_attach.max(r_local_stipe) + bell_drape + soft_cloth_fold + fine_pleat)
                    .max(r_local_stipe + 0.003);
                let y = attach_c.y - local_drop + 0.0035 * (a * 4.0 + 0.6).cos() * drape_env;
                let p = Vec3::new(c_stipe.x + r * a.cos(), y, c_stipe.z + r * a.sin());

                let pleat_sh = 0.96 + 0.05 * (0.5 + 0.5 * (a * 16.0 + 0.3).cos());
                let hem_col = lerp_rgb(skirt_ivory, [0.87, 0.80, 0.64], safe_pow(t, 1.55) * 0.52);
                let c_out = scale_rgb(hem_col, pleat_sh);
                let c_in = lerp_rgb(gill_crevice, [0.88, 0.83, 0.72], 0.45 + 0.45 * t);

                let idx = iy * ann_stride + ix;
                a_pos[idx] = p;
                a_col_out[idx] = clamp_rgb(c_out);
                a_col_in[idx] = clamp_rgb(c_in);
                a_ao_out[idx] = (0.78 + 0.20 * t * pleat_sh).clamp(0.72, 0.98);
                a_ao_in[idx] = (0.60 + 0.24 * t).clamp(0.54, 0.86);
            }
        }
        // Paper-thin dual-sided membrane (±0.0006 thickness)
        for side_pass in 0..2 {
            let flip = side_pass == 1;
            let ann_base = verts.len() as u32;
            for iy in 0..=ann_segs {
                let v = iy as f32 / ann_segs as f32;
                for ix in 0..=ann_sides {
                    let u = ix as f32 / ann_sides as f32;
                    let idx = iy * ann_stride + ix;
                    let ix_l = if ix == 0 { ann_sides - 1 } else { ix - 1 };
                    let ix_r = if ix >= ann_sides { 1 } else { ix + 1 };
                    let du = a_pos[iy * ann_stride + ix_r] - a_pos[iy * ann_stride + ix_l];
                    let dv = a_pos[(iy + 1).min(ann_segs) * ann_stride + ix]
                        - a_pos[iy.saturating_sub(1) * ann_stride + ix];
                    let n_out = du.cross(dv).normalize_or(Vec3::new((u * TAU).cos(), 0.25, (u * TAU).sin()));
                    let (n, c, ao, off) = if flip {
                        (-n_out, a_col_in[idx], a_ao_in[idx], -0.0006)
                    } else {
                        (n_out, a_col_out[idx], a_ao_out[idx], 0.0006)
                    };
                    verts.push(Vertex {
                        pos: (a_pos[idx] + n_out * off).to_array(),
                        normal: n.to_array(),
                        uv: [u, v],
                        color: [c[0], c[1], c[2], 1.0],
                        wind: [0.0, 0.0, 0.0, ao],
                    });
                }
            }
            let st_u32 = ann_stride as u32;
            for iy in 0..ann_segs as u32 {
                let r0 = ann_base + iy * st_u32;
                let r1 = r0 + st_u32;
                for ix in 0..ann_sides as u32 {
                    if flip {
                        idxs.extend_from_slice(&[r0 + ix, r1 + ix + 1, r0 + ix + 1, r0 + ix, r1 + ix, r1 + ix + 1]);
                    } else {
                        idxs.extend_from_slice(&[r0 + ix, r0 + ix + 1, r1 + ix + 1, r0 + ix, r1 + ix + 1, r1 + ix]);
                    }
                }
            }
        }
    }

    // 4. Rich crimson-orange broadly convex cap (`56 x 24`) with subtle organic radial micro-bumps,
    //    crisp margin striations, and glossy scarlet-to-amber-orange pigment:
    //    `[0.62, 0.025, 0.010]` crown -> `[0.78, 0.09, 0.015]` mid -> `[0.86, 0.22, 0.025]` edge!
    let cap_r = 0.490_f32;
    let cap_rim_y = 0.655_f32;
    let cap_h = 0.238_f32;
    let cap_asym = |th: f32| -> (f32, f32) {
        let asym_r = 1.0 + 0.022 * (th * 2.0 + 0.45).cos() + 0.010 * (th * 3.0 - 0.90).sin();
        let tilt_y = 0.026 * th.cos() - 0.012 * th.sin() + 0.006 * (th * 2.0 - 0.40).sin();
        (asym_r, tilt_y)
    };
    let cap_point = |th: f32, v: f32| -> Vec3 {
        let (asym_r, tilt_y) = cap_asym(th);
        let (r_base, y_base) = if v <= 0.89 {
            let t = safe_div(v, 0.89).clamp(0.0, 1.0);
            let r = cap_r * safe_pow((t * PI * 0.506).sin().max(0.0), 0.78);
            let dome = safe_pow((t * PI * 0.5).cos().max(0.0), 0.78);
            let y = cap_rim_y + cap_h * dome;
            (r, y)
        } else {
            let k = safe_div(v - 0.89, 0.11).clamp(0.0, 1.0);
            let r = cap_r * (1.0 - 0.052 * safe_pow(k, 1.45));
            let y = cap_rim_y - 0.016 * (k * PI * 0.85).sin() + 0.003 * k * k;
            (r, y)
        };
        // Subtle organic radial micro-bumps across dome + crisp pectinate radial margin striations
        let micro_bump = 0.0022
            * ((th * 7.0 + v * 5.0).sin() * (th * 5.0 - v * 9.0).cos())
            * (v * PI).sin().max(0.0);
        let stria_env = safe_pow(safe_div((v - 0.78).max(0.0), 0.22), 1.40);
        let stria_w = (th * 32.0).cos();
        let striation = 0.0042 * stria_w * stria_env;
        let r = r_base * asym_r * (1.0 + striation);
        let y = y_base + tilt_y * safe_pow(v.min(0.92), 1.05) + micro_bump + 0.0022 * stria_w * stria_env;
        Vec3::new(cap_cx + r * th.cos(), y, cap_cz + r * th.sin())
    };
    let cap_pos_normal = |th: f32, v: f32| -> (Vec3, Vec3) {
        let p = cap_point(th, v);
        let dth = 0.020;
        let dv = 0.010;
        let du = cap_point(th + dth, v) - cap_point(th - dth, v);
        let dv_v = cap_point(th, (v + dv).min(0.99)) - cap_point(th, (v - dv).max(0.002));
        let mut n = du.cross(dv_v).normalize_or(Vec3::Y);
        if n.y < -0.2 && v < 0.85 {
            n = -n;
        }
        (p, n)
    };

    emit_param_surface(56, 24, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let p = cap_point(th, v);
        let m1 = (th * 4.0 + v * 8.0).sin() * (th * 6.0 - v * 10.0).cos();
        let m2 = (th * 10.0 - v * 14.0 + 0.8).cos() * (th * 5.0 + v * 12.0).sin();
        let mottle = (0.5 + 0.28 * m1 + 0.16 * m2).clamp(0.0, 1.0);
        let streak = 0.5 + 0.5 * (th * 16.0 + (th * 3.0).sin() * 1.2).sin();
        let damp_patch = safe_pow((1.0 - mottle).max(0.0), 1.85) * (0.38 + 0.62 * (1.0 - v * 0.65));
        let stria_env = safe_pow(safe_div((v - 0.76).max(0.0), 0.24), 1.30);
        let striate_hl = (0.5 + 0.5 * (th * 32.0).cos()) * stria_env;

        let v_norm = safe_div(v.min(0.90), 0.90).clamp(0.0, 1.0);
        let base_grad = lerp_rgb3(cap_crown, cap_mid, cap_rim, safe_pow(v_norm, 1.12), 0.54);
        let mut col = lerp_rgb(base_grad, cap_damp_dark, (damp_patch * 0.28).clamp(0.0, 0.34));
        col = lerp_rgb(col, cap_rim, (streak * 0.12 * v_norm + striate_hl * 0.34).clamp(0.0, 0.46));
        if v > 0.91 {
            let tuck = safe_div(v - 0.91, 0.09).clamp(0.0, 1.0);
            col = lerp_rgb(col, [0.92, 0.84, 0.66], safe_pow(tuck, 1.2) * 0.80);
        }
        let ao = if v > 0.90 {
            (0.70 - 0.12 * safe_div(v - 0.90, 0.10)).clamp(0.54, 0.78)
        } else {
            (0.84 + 0.16 * (1.0 - v * 0.38) * (0.95 + 0.05 * mottle)).clamp(0.68, 1.0)
        };
        (p, col, ao)
    });

    // 5. 150 MULTI-SCALE IRREGULAR CRUMBLY WARM-IVORY VEIL FRAGMENTS:
    //    - 30 inner/crown chunky irregular flaky crusts (`w_rad = 0.017..0.030`)
    //    - 55 mid-dome medium crumbly flakes (`w_rad = 0.010..0.020`)
    //    - 65 dense tiny speckled rim flakes along outer margin (`w_rad = 0.0045..0.011`)
    //    Creamy warm ivory `[0.94, 0.90, 0.80]` with subtle pale buff undersides `[0.78, 0.70, 0.56]`!
    for wi in 0..150usize {
        let seed = wi as u32 * 53 + 29;
        let (v_w, th_w, w_rad, h_ratio) = if wi < 30 {
            let f = (wi as f32 + 0.5) / 30.0;
            let v_loc = (0.035 + f.max(0.0).sqrt() * 0.34 + (hash_f32(seed + 1) - 0.5) * 0.045).clamp(0.025, 0.40);
            let th_loc = wi as f32 * GOLDEN_ANGLE + (hash_f32(seed + 3) - 0.5) * 0.30;
            let r_loc = (0.026 - 0.006 * f) * (0.76 + 0.44 * hash_f32(seed + 5));
            (v_loc, th_loc, r_loc.clamp(0.016, 0.030), 0.24 + 0.14 * hash_f32(seed + 13))
        } else if wi < 85 {
            let li = wi - 30;
            let f = (li as f32 + 0.5) / 55.0;
            let v_loc = (0.34 + f * 0.34 + (hash_f32(seed + 1) - 0.5) * 0.055).clamp(0.30, 0.70);
            let th_loc = (wi as f32) * GOLDEN_ANGLE + 0.42 + (hash_f32(seed + 3) - 0.5) * 0.28;
            let r_loc = (0.0175 - 0.0055 * f) * (0.72 + 0.48 * hash_f32(seed + 5));
            (v_loc, th_loc, r_loc.clamp(0.0095, 0.0205), 0.22 + 0.12 * hash_f32(seed + 13))
        } else {
            let li = wi - 85;
            let f = (li as f32 + 0.5) / 65.0;
            let v_loc = (0.64 + f * 0.23 + (hash_f32(seed + 1) - 0.5) * 0.040).clamp(0.62, 0.885);
            let th_loc = (wi as f32) * GOLDEN_ANGLE + 1.17 + (hash_f32(seed + 3) - 0.5) * 0.24;
            let r_loc = (0.0098 - 0.0042 * f) * (0.70 + 0.46 * hash_f32(seed + 5));
            (v_loc, th_loc, r_loc.clamp(0.0045, 0.0115), 0.18 + 0.10 * hash_f32(seed + 13))
        };
        let (w_pos, surf_n) = cap_pos_normal(th_w, v_w);
        let (wu, wr, wf) = safe_frame(surf_n, Vec3::X);
        let h_flat = (w_rad * h_ratio).clamp(0.0012, 0.0085);
        let p_top = scale_rgb(wart_ivory, 0.96 + 0.07 * hash_f32(seed + 7));
        let p_base = scale_rgb(wart_buff, 0.94 + 0.10 * hash_f32(seed + 11));
        emit_crumbly_velum_wart(
            w_pos, wu, wr, wf,
            w_rad, h_flat, 0.95, seed,
            p_base, p_top, (0.92 + 0.08 * (1.0 - v_w * 0.35)).clamp(0.86, 1.0),
            &mut verts, &mut idxs,
        );
    }

    // 6. Sealed recessed underside cap ceiling + 56 crisp radial creamy-white gill blades (`lamellae`)
    {
        let ceil_sides = 56usize;
        let ceil_rings = 4usize;
        let ceil_base = verts.len() as u32;
        let ceil_stride = (ceil_sides + 1) as u32;
        for ir in 0..=ceil_rings {
            let fr = ir as f32 / ceil_rings as f32;
            for ix in 0..=ceil_sides {
                let u = if ix == ceil_sides { 0.0 } else { ix as f32 / ceil_sides as f32 };
                let a = u * TAU;
                let (asym_r, tilt_y) = cap_asym(a);
                let r_max = cap_r * 0.94 * asym_r;
                let r = 0.064 + fr * (r_max - 0.064);
                let y = 0.762 - 0.108 * safe_pow(fr, 1.25) + tilt_y * safe_pow(fr, 1.05);
                let col = lerp_rgb(gill_crevice, cream_gill, safe_pow(fr, 1.1) * 0.58);
                let ao = (0.34 + 0.34 * fr).clamp(0.32, 0.72);
                verts.push(Vertex {
                    pos: [cap_cx + r * a.cos(), y, cap_cz + r * a.sin()],
                    normal: [0.0, -1.0, 0.0],
                    uv: [u, fr],
                    color: [col[0], col[1], col[2], 1.0],
                    wind: [0.0, 0.0, 0.0, ao],
                });
            }
        }
        for ir in 0..ceil_rings as u32 {
            let row0 = ceil_base + ir * ceil_stride;
            let row1 = row0 + ceil_stride;
            for ix in 0..ceil_sides as u32 {
                let a = row0 + ix;
                let b = a + 1;
                let c = row1 + ix + 1;
                let d = row1 + ix;
                idxs.extend_from_slice(&[a, c, b, a, d, c]);
            }
        }

        // 56 radial creamy-white gill blades (28 full primary lamellae + 28 alternating lamellulae)
        for gi in 0..56usize {
            let a = (gi as f32 / 56.0) * TAU;
            let is_primary = gi % 2 == 0;
            let rad = Vec3::new(a.cos(), 0.0, a.sin());
            let tang = Vec3::new(-a.sin(), 0.0, a.cos());
            let (asym_r, tilt_y) = cap_asym(a);
            let r_in = if is_primary { 0.068 } else { 0.172 };
            let r_out = cap_r * 0.932 * asym_r;
            let g_segs = 3usize;
            let mut top_pts = [Vec3::ZERO; 4];
            let mut bot_pts = [Vec3::ZERO; 4];
            let mut top_ao = [0.36f32; 4];
            let mut bot_ao = [0.76f32; 4];
            for s in 0..=g_segs {
                let fs = s as f32 / g_segs as f32;
                let r = r_in + fs * (r_out - r_in);
                let fr = safe_div(r - 0.064, (cap_r * 0.94 * asym_r - 0.064).max(0.05)).clamp(0.0, 1.0);
                let y_ceil = 0.762 - 0.108 * safe_pow(fr, 1.25) + tilt_y * safe_pow(fr, 1.05);
                let blade_depth = (0.078 * safe_pow((fs * PI).sin().max(0.0), 0.55) + 0.018 * (1.0 - fs))
                    * if is_primary { 1.0 } else { 0.78 };
                let y_edge = (y_ceil - blade_depth).max(0.638 + tilt_y * safe_pow(fr, 1.05));
                top_pts[s] = Vec3::new(cap_cx, 0.0, cap_cz) + rad * r + Vec3::Y * y_ceil;
                bot_pts[s] = Vec3::new(cap_cx, 0.0, cap_cz) + rad * r + Vec3::Y * y_edge;
                top_ao[s] = (0.34 + 0.24 * fr).clamp(0.32, 0.64);
                bot_ao[s] = (0.64 + 0.28 * fr).clamp(0.56, 0.92);
            }
            for &sgn in &[1.0_f32, -1.0_f32] {
                let b = verts.len() as u32;
                let n = (tang * sgn - Vec3::Y * 0.22).normalize_or(tang * sgn);
                let off = tang * (sgn * 0.0018);
                for s in 0..=g_segs {
                    let fs = s as f32 / g_segs as f32;
                    let c_top = lerp_rgb(gill_crevice, cream_gill, 0.26 + 0.28 * fs);
                    let c_bot = lerp_rgb(gill_crevice, cream_gill, 0.70 + 0.28 * fs);
                    verts.push(Vertex {
                        pos: (top_pts[s] + off).to_array(),
                        normal: n.to_array(),
                        uv: [fs, 0.0],
                        color: [c_top[0], c_top[1], c_top[2], 1.0],
                        wind: [0.0, 0.0, 0.0, top_ao[s]],
                    });
                    verts.push(Vertex {
                        pos: (bot_pts[s] + off).to_array(),
                        normal: n.to_array(),
                        uv: [fs, 1.0],
                        color: [c_bot[0], c_bot[1], c_bot[2], 1.0],
                        wind: [0.0, 0.0, 0.0, bot_ao[s]],
                    });
                }
                for s in 0..g_segs as u32 {
                    let t0 = b + s * 2;
                    let b0 = t0 + 1;
                    let t1 = t0 + 2;
                    let b1 = t0 + 3;
                    if sgn > 0.0 {
                        idxs.extend_from_slice(&[t0, b0, b1, t0, b1, t1]);
                    } else {
                        idxs.extend_from_slice(&[t0, b1, b0, t0, t1, b1]);
                    }
                }
            }
        }
    }

    // 7. SINGLE smooth, glossy, closed young crimson-white BUTTON EGG tucked cleanly beside the
    //    basal bulb (distinct emergent developmental egg stage — ZERO duplicated toy-figurine clone!)
    let egg_c = Vec3::new(0.205, 0.088, 0.115);
    let egg_up = Vec3::new(0.18, 0.98, 0.10).normalize_or(Vec3::Y);
    let (eu, er, ef_raw) = safe_frame(egg_up, Vec3::X);
    let ef = if er.cross(eu).dot(ef_raw) < 0.0 { -ef_raw } else { ef_raw };
    let egg_rx = 0.086_f32;
    let egg_ry = 0.098_f32;
    emit_param_surface(26, 16, &mut verts, &mut idxs, |u, v| {
        let th = u * TAU;
        let phi = v * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        // Smooth organic closed ovoid button egg (slightly plumper base emerging from soil veil)
        let ovoid = 0.94 + 0.12 * v;
        let asym = 1.0 + 0.025 * (th * 2.0 + 0.5).cos();
        let veil_lip = 0.0055 * (1.0 - safe_div((v - 0.56).abs(), 0.09).min(1.0));
        let r = (egg_rx * sp * ovoid * asym + veil_lip).max(0.0);
        let y_l = egg_ry * cp;
        let mut p = egg_c + er * (r * th.cos()) + eu * y_l + ef * (r * th.sin());
        if p.y < 0.0 {
            p.y = 0.0;
        }
        // Upper 56%: smooth glossy emerging crimson-scarlet young button;
        // Lower 44%: intact creamy-buff universal veil egg cup with gentle moss-tuck tint at soil!
        let veil_wave = 0.54 + 0.04 * (th * 5.0 + 0.7).sin() + 0.025 * (th * 9.0 - 0.4).cos();
        let col = if v < veil_wave {
            let vn = safe_div(v, veil_wave).clamp(0.0, 1.0);
            let base_g = lerp_rgb(cap_crown, cap_mid, safe_pow(vn, 1.2));
            let tear_w = safe_pow(safe_div((v - (veil_wave - 0.05)).max(0.0), 0.05), 1.6);
            lerp_rgb(base_g, wart_ivory, tear_w * 0.55)
        } else {
            let vn = safe_div(v - veil_wave, 1.0 - veil_wave).clamp(0.0, 1.0);
            let veil_c = lerp_rgb(wart_ivory, volva_cream, 0.35);
            lerp_rgb(veil_c, moss_soil_tuck, safe_pow(vn, 1.45) * 0.56)
        };
        let ao = (0.68 + 0.30 * (1.0 - v * 0.45)).clamp(0.56, 0.98);
        (p, col, ao)
    });

    // 16 tiny low crumbly warm-ivory universal veil flakes breaking open on the emerging crimson egg dome
    for wi in 0..16 {
        let seed = wi as u32 * 59 + 307;
        let f = (wi as f32 + 0.5) / 16.0;
        let phi = (0.14 + f.max(0.0).sqrt() * 1.12 + (hash_f32(seed + 1) - 0.5) * 0.10).clamp(0.10, 1.32);
        let th = wi as f32 * GOLDEN_ANGLE + (hash_f32(seed + 3) - 0.5) * 0.22;
        let sp = phi.sin();
        let cp = phi.cos();
        let v_approx = phi / PI;
        let ovoid = 0.94 + 0.12 * v_approx;
        let asym = 1.0 + 0.025 * (th * 2.0 + 0.5).cos();
        let r_l = egg_rx * sp * ovoid * asym;
        let wp = egg_c + er * (r_l * th.cos()) + eu * (egg_ry * cp) + ef * (r_l * th.sin());
        let surf_n = (er * (sp * th.cos() / egg_rx) + eu * (cp / egg_ry) + ef * (sp * th.sin() / egg_rx))
            .normalize_or(eu);
        let (wu, wr, wf) = safe_frame(surf_n, er);
        let w_rad = (0.015 - 0.005 * f) * (0.80 + 0.40 * hash_f32(seed + 5));
        let h_flat = (w_rad * (0.22 + 0.12 * hash_f32(seed + 11))).clamp(0.0012, 0.0044);
        emit_crumbly_velum_wart(
            wp, wu, wr, wf,
            w_rad, h_flat, 3.2, seed,
            wart_buff, wart_ivory, 0.95,
            &mut verts, &mut idxs,
        );
    }

    (verts, idxs)
}
