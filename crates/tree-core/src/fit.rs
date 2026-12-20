//! Sub-second Inverse Procedural Fitting (Image Silhouette / Descriptor -> 3D TreeProject)
//! and Evolutionary Breed/Mutate 3x3 Gallery generator.
//! Leverages `tree-core`'s ~137 us procedural rebuild speed to evaluate hundreds of 3D trees in <300 ms!

use std::path::Path;
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::mesh::generate_tree_mesh;
use crate::params::TreeProject;
use crate::presets;
use crate::render::render_silhouette_mask;
use crate::rng::Rng;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SilhouetteDescriptor {
    pub species_hint: Option<String>,
    pub target_height_m: f32,
    pub canopy_aspect: f32,       // width / height ratio (e.g. 0.45 conifer, 0.95 oak)
    pub canopy_start_frac: f32,   // where branches begin along trunk [0.1..0.8]
    pub trunk_lean_deg: f32,      // -35..+35
    pub density: f32,             // 0.2..1.5
}

impl Default for SilhouetteDescriptor {
    fn default() -> Self {
        Self {
            species_hint: None,
            target_height_m: 6.0,
            canopy_aspect: 0.72,
            canopy_start_frac: 0.30,
            trunk_lean_deg: 4.0,
            density: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FitReport {
    pub best_species: String,
    pub iou_score: f32,
    pub candidates_evaluated: usize,
    pub elapsed_ms: f64,
    pub height_m: f32,
    pub width_m: f32,
    pub triangles: usize,
}

/// Extract a 48x48 binary foreground silhouette mask from any PNG/JPG image (uses alpha channel if transparent,
/// otherwise automatic corner-background luminance threshold!).
pub fn load_target_silhouette_from_image(path: &Path, grid: u32) -> Result<Vec<u8>, String> {
    let img = image::open(path)
        .map_err(|e| format!("Failed opening reference image '{}': {e}", path.display()))?
        .to_rgba8();
    let resized = image::imageops::resize(&img, grid, grid, image::imageops::FilterType::Triangle);

    // Detect if image has meaningful alpha transparency
    let transparent_px = resized.pixels().filter(|p| p[3] < 220).count();
    let use_alpha = transparent_px > (grid * grid / 20) as usize;

    let bg_luma = if !use_alpha {
        let corners = [
            resized.get_pixel(0, 0),
            resized.get_pixel(grid - 1, 0),
            resized.get_pixel(0, grid - 1),
            resized.get_pixel(grid - 1, grid - 1),
        ];
        let sum: f32 = corners
            .iter()
            .map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
            .sum();
        sum / 4.0
    } else {
        255.0
    };

    let mut mask = vec![0u8; (grid * grid) as usize];
    for y in 0..grid {
        for x in 0..grid {
            let p = resized.get_pixel(x, y);
            let fg = if use_alpha {
                p[3] >= 96
            } else {
                let luma = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                (luma - bg_luma).abs() > 36.0
            };
            if fg {
                mask[(y * grid + x) as usize] = 1;
            }
        }
    }
    Ok(mask)
}

/// Synthesize a target binary silhouette mask directly from a parametric shape descriptor.
pub fn synthesize_descriptor_mask(desc: &SilhouetteDescriptor, grid: u32) -> Vec<u8> {
    let mut mask = vec![0u8; (grid * grid) as usize];
    let lean_rad = desc.trunk_lean_deg.to_radians();
    let start = desc.canopy_start_frac.clamp(0.10, 0.80);
    let half_w = (desc.canopy_aspect.clamp(0.22, 1.4) * 0.42).min(0.46);
    let is_conifer = desc.species_hint.as_deref().map(|s| {
        let l = s.to_ascii_lowercase();
        l.contains("spruce") || l.contains("pine") || l.contains("fir") || l.contains("cypress")
    }).unwrap_or(desc.canopy_aspect < 0.52);

    for y in 0..grid {
        let yf = 1.0 - (y as f32 + 0.5) / grid as f32; // 0 = ground, 1 = top
        let cx = 0.5 + lean_rad.sin() * yf * 0.35;
        for x in 0..grid {
            let xf = (x as f32 + 0.5) / grid as f32;
            let dx = (xf - cx).abs();
            // Trunk strip
            let trunk_r = 0.032 * (1.0 - yf * 0.72);
            let in_trunk = yf < 0.92 && dx <= trunk_r;
            // Canopy silhouette
            let in_crown = if yf >= start && yf <= 0.96 {
                let ct = (yf - start) / (0.96 - start);
                let env_w = if is_conifer {
                    half_w * (1.0 - ct * 0.92)
                } else {
                    half_w * (ct * std::f32::consts::PI).sin().powf(0.55)
                };
                dx <= env_w
            } else {
                false
            };
            if in_trunk || in_crown {
                mask[(y * grid + x) as usize] = 1;
            }
        }
    }
    mask
}

#[inline]
fn silhouette_iou(a: &[u8], b: &[u8]) -> f32 {
    let mut inter = 0u32;
    let mut uni = 0u32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        if x != 0 && y != 0 {
            inter += 1;
            uni += 1;
        } else if x != 0 || y != 0 {
            uni += 1;
        }
    }
    if uni == 0 { 0.0 } else { inter as f32 / uni as f32 }
}

#[derive(Clone, Copy)]
struct FitGenome {
    species_idx: usize,
    seed: u32,
    trunk_bend: f32,
    branch_len: f32,
    branch_pitch: f32,
    branch_pos_min: f32,
    branch_gravity: f32,
    branch_count: u32,
    leaf_scale: f32,
    leaf_count_mult: f32,
}

const FIT_SPECIES: &[&str] = &["oak", "spruce", "birch", "maple", "pine", "sakura", "willow", "cypress", "acacia"];

fn genome_to_project(g: &FitGenome, target_height_m: f32) -> TreeProject {
    let sp = FIT_SPECIES[g.species_idx % FIT_SPECIES.len()];
    let mut p = presets::build_preset(sp).unwrap_or_default();
    p.name = format!("Fitted {sp}");
    p.general.seed = g.seed.max(1);
    let base_len = p.trunks.first().map(|t| t.length.max(1.0)).unwrap_or(100.0);
    p.general.global_tree_scale = (target_height_m.clamp(0.4, 40.0) * 100.0) * (100.0 / base_len);
    if let Some(tr) = p.trunks.first_mut() {
        tr.bend_min = g.trunk_bend - 3.0;
        tr.bend_max = g.trunk_bend + 3.0;
    }
    if let Some(br) = p.branches.first_mut() {
        br.length = g.branch_len.clamp(12.0, 120.0);
        br.pitch = g.branch_pitch.clamp(18.0, 120.0);
        br.position_min = g.branch_pos_min.clamp(8.0, 82.0);
        br.gravity = g.branch_gravity.clamp(-20.0, 60.0);
        br.count = g.branch_count.clamp(4, 48);
    }
    if let Some(lf) = p.leaves.first_mut() {
        lf.length = (lf.length * g.leaf_scale).clamp(10.0, 120.0);
        lf.width = (lf.width * g.leaf_scale).clamp(10.0, 120.0);
        lf.count = ((lf.count as f32 * g.leaf_count_mult).round() as u32).clamp(24, 380);
    }
    p
}

/// Run a blazing-fast (mu+lambda) evolutionary inverse procedural fit against a binary target silhouette mask.
pub fn fit_tree_to_mask(
    target_mask: &[u8],
    grid: u32,
    target_height_m: f32,
    species_hint: Option<&str>,
    budget_evals: usize,
) -> (TreeProject, FitReport) {
    let t0 = Instant::now();
    let eval_budget = budget_evals.clamp(32, 320);
    let pop_size = 24usize;
    let generations = (eval_budget / pop_size).max(2);

    let forced_species = species_hint.and_then(|h| {
        let hl = h.trim().to_ascii_lowercase();
        FIT_SPECIES.iter().position(|&s| s == hl || hl.contains(s))
    });

    let mut rng = Rng::new(0xF17_78EE_u64);
    let mut pop: Vec<FitGenome> = (0..pop_size)
        .map(|i| FitGenome {
            species_idx: forced_species.unwrap_or(i % FIT_SPECIES.len()),
            seed: (i as u32 * 13 + 7),
            trunk_bend: rng.range(-20.0, 20.0),
            branch_len: rng.range(24.0, 78.0),
            branch_pitch: rng.range(28.0, 92.0),
            branch_pos_min: rng.range(12.0, 65.0),
            branch_gravity: rng.range(-6.0, 34.0),
            branch_count: rng.range(8.0, 38.0).round() as u32,
            leaf_scale: rng.range(0.75, 1.45),
            leaf_count_mult: rng.range(0.65, 1.35),
        })
        .collect();

    let mut best_genome = pop[0];
    let mut best_score = -1.0f32;
    let mut total_evals = 0usize;

    for generation in 0..generations {
        let eval_fn = |g: &FitGenome| -> f32 {
            let proj = genome_to_project(g, target_height_m);
            let mesh = generate_tree_mesh(&proj);
            let mask = render_silhouette_mask(&mesh, grid, grid);
            silhouette_iou(target_mask, &mask)
        };

        #[cfg(not(target_arch = "wasm32"))]
        let scores: Vec<f32> = pop.par_iter().map(eval_fn).collect();
        #[cfg(target_arch = "wasm32")]
        let scores: Vec<f32> = pop.iter().map(eval_fn).collect();

        total_evals += pop.len();

        let mut ranked: Vec<(usize, f32)> = scores.into_iter().enumerate().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

        if ranked[0].1 > best_score {
            best_score = ranked[0].1;
            best_genome = pop[ranked[0].0];
        }

        // Elitist reproduction + shrinking mutation radius
        let sigma = (1.0 - generation as f32 / generations as f32).max(0.18);
        let elite_n = 6usize.min(ranked.len());
        let elites: Vec<FitGenome> = ranked[..elite_n].iter().map(|&(i, _)| pop[i]).collect();

        let mut next_pop = Vec::with_capacity(pop_size);
        next_pop.extend_from_slice(&elites);
        while next_pop.len() < pop_size {
            let p = elites[rng.usize_range(elites.len())];
            let child = FitGenome {
                species_idx: if forced_species.is_some() || rng.f32() > 0.15 * sigma {
                    p.species_idx
                } else {
                    rng.usize_range(FIT_SPECIES.len())
                },
                seed: if rng.f32() < 0.25 * sigma { (rng.next_u32() % 500) + 1 } else { p.seed },
                trunk_bend: (p.trunk_bend + rng.signed() * 14.0 * sigma).clamp(-38.0, 38.0),
                branch_len: (p.branch_len + rng.signed() * 22.0 * sigma).clamp(14.0, 115.0),
                branch_pitch: (p.branch_pitch + rng.signed() * 20.0 * sigma).clamp(18.0, 120.0),
                branch_pos_min: (p.branch_pos_min + rng.signed() * 18.0 * sigma).clamp(8.0, 80.0),
                branch_gravity: (p.branch_gravity + rng.signed() * 14.0 * sigma).clamp(-15.0, 55.0),
                branch_count: ((p.branch_count as f32 + rng.signed() * 10.0 * sigma).round() as i32).clamp(4, 48) as u32,
                leaf_scale: (p.leaf_scale + rng.signed() * 0.30 * sigma).clamp(0.55, 1.85),
                leaf_count_mult: (p.leaf_count_mult + rng.signed() * 0.35 * sigma).clamp(0.45, 1.65),
            };
            next_pop.push(child);
        }
        pop = next_pop;
    }

    let best_proj = genome_to_project(&best_genome, target_height_m);
    let final_mesh = generate_tree_mesh(&best_proj);
    let report = FitReport {
        best_species: FIT_SPECIES[best_genome.species_idx % FIT_SPECIES.len()].to_string(),
        iou_score: (best_score.max(0.0) * 1000.0).round() / 10.0, // percent 0..100
        candidates_evaluated: total_evals,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        height_m: final_mesh.stats.height_m,
        width_m: final_mesh.stats.width_m,
        triangles: final_mesh.stats.total_triangles,
    };
    (best_proj, report)
}

/// Breed `count` mutated sibling variations from a parent `TreeProject` (for 3x3 Studio Breeding Gallery & MCP).
pub fn breed_mutations(parent: &TreeProject, count: usize, strength: f32, salt: u32) -> Vec<TreeProject> {
    let s = strength.clamp(0.05, 0.65);
    let mut rng = Rng::from_seed_pair(parent.general.seed ^ salt, 0xB8EE_D333);
    (0..count)
        .map(|i| {
            let mut c = parent.clone();
            if i == 0 {
                c.name = format!("{} (Parent)", parent.name);
                return c;
            }
            c.general.seed = (rng.next_u32() % 99_999).max(1);
            c.name = format!("{} · Var #{i}", parent.name.split(" · ").next().unwrap_or(&parent.name));
            let scale_j = 1.0 + rng.signed() * s * 0.25;
            c.general.global_tree_scale = (c.general.global_tree_scale * scale_j).clamp(40.0, 2500.0);

            for tr in &mut c.trunks {
                tr.bend_min = (tr.bend_min + rng.signed() * 14.0 * s).clamp(-45.0, 45.0);
                tr.bend_max = (tr.bend_max + rng.signed() * 14.0 * s).clamp(-45.0, 45.0);
                tr.crinkliness = (tr.crinkliness * (1.0 + rng.signed() * s * 0.6)).clamp(0.0, 60.0);
                tr.radius = (tr.radius * (1.0 + rng.signed() * s * 0.30)).clamp(3.0, 120.0);
            }
            for br in &mut c.branches {
                br.length = (br.length * (1.0 + rng.signed() * s * 0.40)).clamp(8.0, 180.0);
                br.pitch = (br.pitch + rng.signed() * 18.0 * s).clamp(15.0, 145.0);
                br.gravity = (br.gravity + rng.signed() * 16.0 * s).clamp(-30.0, 70.0);
                br.count = ((br.count as f32 * (1.0 + rng.signed() * s * 0.35)).round() as u32).clamp(1, 80);
            }
            for lf in &mut c.leaves {
                lf.length = (lf.length * (1.0 + rng.signed() * s * 0.30)).clamp(6.0, 140.0);
                lf.width = (lf.width * (1.0 + rng.signed() * s * 0.30)).clamp(6.0, 140.0);
            }
            c
        })
        .collect()
}
