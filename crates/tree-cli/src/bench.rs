//! 1,000-case randomized stress, invariant, determinism, export, and <1ms latency verification suite.

use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tree_core::ao::compute_vertex_ao;
use tree_core::export::export_mesh;
use tree_core::imposter::build_imposter_mesh;
use tree_core::lod::generate_lods;
use tree_core::mesh::{generate_tree_mesh, TreeMesh};
use tree_core::params::*;
use tree_core::presets::{build_preset, PRESET_NAMES};
use tree_core::rng::Rng;
use tree_core::sample_cache;
use tree_core::tre_samples;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub cases_requested: usize,
    pub cases_passed: usize,
    pub cases_failed: usize,
    pub pass_rate_pct: f64,
    pub param_set_ops: usize,
    pub param_set_avg_us: f64,
    pub param_set_p95_us: f64,
    pub param_set_p99_us: f64,
    pub param_set_max_us: f64,
    pub mesh_build_avg_us: f64,
    pub mesh_build_p50_us: f64,
    pub mesh_build_p95_us: f64,
    pub mesh_build_p99_us: f64,
    pub mesh_build_max_us: f64,
    pub mesh_build_sub_1ms_pct: f64,
    pub determinism_checked: usize,
    pub determinism_passed: usize,
    pub height_law_checked: usize,
    pub height_law_max_err_mm: f64,
    pub export_checked: usize,
    pub export_passed: usize,
    pub ao_avg_us: f64,
    pub lod_checked: usize,
    pub imposter_checked: usize,
    pub exact_samples_found: usize,
    pub exact_samples_passed: usize,
    pub exact_sample_load_avg_us: f64,
    pub exact_sample_load_max_us: f64,
    pub failures: Vec<String>,
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (((sorted.len() - 1) as f64) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn validate_mesh(mesh: &TreeMesh, label: &str) -> Result<(), String> {
    if mesh.submeshes.is_empty() {
        return Err(format!("{label}: mesh has 0 submeshes"));
    }
    if mesh.stats.total_triangles == 0 || mesh.stats.total_vertices == 0 {
        return Err(format!("{label}: mesh has 0 geometry"));
    }
    if !mesh.bbox.is_valid() {
        return Err(format!("{label}: invalid bounding box"));
    }
    for (si, sm) in mesh.submeshes.iter().enumerate() {
        if sm.indices.len() % 3 != 0 {
            return Err(format!("{label}: submesh {si} indices not divisible by 3"));
        }
        let vlen = sm.vertices.len() as u32;
        for &idx in &sm.indices {
            if idx >= vlen {
                return Err(format!("{label}: submesh {si} index {idx} >= {vlen}"));
            }
        }
        for (vi, v) in sm.vertices.iter().enumerate() {
            for &c in v.pos.iter().chain(v.normal.iter()).chain(v.uv.iter()).chain(v.color.iter()).chain(v.wind.iter()) {
                if !c.is_finite() {
                    return Err(format!("{label}: submesh {si} vertex {vi} contains NaN/Inf"));
                }
            }
            let nlen = (v.normal[0] * v.normal[0] + v.normal[1] * v.normal[1] + v.normal[2] * v.normal[2]).sqrt();
            if !(0.95..=1.05).contains(&nlen) {
                return Err(format!("{label}: submesh {si} vertex {vi} unnormalized normal len={nlen:.4}"));
            }
        }
    }
    Ok(())
}

fn meshes_bit_identical(a: &TreeMesh, b: &TreeMesh) -> bool {
    if a.submeshes.len() != b.submeshes.len() {
        return false;
    }
    for (sa, sb) in a.submeshes.iter().zip(b.submeshes.iter()) {
        if sa.vertices.len() != sb.vertices.len() || sa.indices != sb.indices {
            return false;
        }
        if bytemuck::cast_slice::<_, u8>(&sa.vertices) != bytemuck::cast_slice::<_, u8>(&sb.vertices) {
            return false;
        }
    }
    true
}

pub fn run_benchmark(cases: usize, cache_dir: &Path) -> BenchmarkReport {
    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);
    let mut param_us: Vec<f64> = Vec::with_capacity(cases * 8);
    let mut build_us: Vec<f64> = Vec::with_capacity(cases);
    let mut ao_us: Vec<f64> = Vec::new();
    let mut failures: Vec<String> = Vec::new();

    let mut passed = 0usize;
    let mut det_checked = 0usize;
    let mut det_passed = 0usize;
    let mut height_checked = 0usize;
    let mut height_max_err_mm = 0.0f64;
    let mut export_checked = 0usize;
    let mut export_passed = 0usize;
    let mut lod_checked = 0usize;
    let mut imposter_checked = 0usize;

    let tmp_export_dir = std::env::temp_dir().join("botanica_studio_bench_exports");
    let _ = std::fs::create_dir_all(&tmp_export_dir);

    for i in 0..cases {
        let preset_name = PRESET_NAMES[i % PRESET_NAMES.len()];
        let mut proj = build_preset(preset_name).unwrap_or_default();

        // Time 6 realistic dynamic parameter mutations per case (O(1) parameter API)
        let seed_val = (rng.next_u32() % 99999).max(1) as i64;
        let scale_val = rng.range(80.0, 500.0) as f64;
        let br_count = (rng.next_u32() % 18 + 1) as i64;
        let br_len = rng.range(20.0, 75.0) as f64;
        let lf_count = (rng.next_u32() % 65 + 4) as i64;
        let tr_grav = rng.range(-15.0, 25.0) as f64;

        let mutations: &[(TabKind, &str, ParamValue)] = &[
            (TabKind::Tree, "seed", ParamValue::Int(seed_val)),
            (TabKind::Tree, "global_tree_scale", ParamValue::Float(scale_val)),
            (TabKind::Trunk, "gravity", ParamValue::Float(tr_grav)),
            (TabKind::Branch, "count", ParamValue::Int(br_count)),
            (TabKind::Branch, "length", ParamValue::Float(br_len)),
            (TabKind::Leaf, "count", ParamValue::Int(lf_count)),
        ];

        for (tab, key, val) in mutations {
            // Skip branch/leaf mutations if preset has no branch/leaf generator
            if *tab == TabKind::Branch && proj.branches.is_empty() {
                continue;
            }
            if *tab == TabKind::Leaf && proj.leaves.is_empty() {
                continue;
            }
            let tp = Instant::now();
            let res = proj.set_parameter(*tab, None, key, val);
            let dt = tp.elapsed().as_nanos() as f64 / 1000.0;
            param_us.push(dt);
            if let Err(e) = res {
                failures.push(format!("case {i}: set_parameter({key}) failed: {e}"));
            }
        }

        // Keep per-case complexity realistic for game-ready real-time trees
        for t in &mut proj.trunks {
            t.sides = t.sides.clamp(4, 10);
            t.segments = t.segments.clamp(4, 14);
            t.split_count = (rng.next_u32() % 3).min(t.split_count.max(1));
        }
        for b in &mut proj.branches {
            b.sides = b.sides.clamp(3, 6);
            b.segments = b.segments.clamp(3, 8);
            b.branchlet_count = b.branchlet_count.min(4);
        }
        for l in &mut proj.leaves {
            l.segments = l.segments.clamp(1, 3);
            l.sides = l.sides.clamp(1, 2);
        }

        // Exact height-law check every 20th case (clean straight trunk)
        let check_height = i % 20 == 0;
        let target_height_m = rng.range(1.0, 12.0);
        if check_height {
            proj.trunks.truncate(1);
            proj.branches.clear();
            proj.leaves.clear();
            proj.vines.clear();
            proj.meshes.clear();
            proj.space_colonization.enabled = false;
            proj.macro_env.age = 0.5;
            proj.general.global_tree_scale = target_height_m * 100.0;
            proj.general.scale_xyz = [100.0, 100.0, 100.0];
            let t = &mut proj.trunks[0];
            t.visible = true;
            t.count = 1;
            t.length_mode = DistributionMode::Constant;
            t.length = 100.0;
            t.gravity = 0.0;
            t.seek_sun = 0.0;
            t.crinkliness = 0.0;
            t.crinkliness_x = 0.0;
            t.crinkliness_z = 0.0;
            t.bend_min = 0.0;
            t.bend_max = 0.0;
            t.turn_min = 0.0;
            t.turn_max = 0.0;
            t.sine = 0.0;
            t.sine_xyz = [0.0, 0.0, 0.0];
            t.cosine = 0.0;
            t.cosine_xyz = [0.0, 0.0, 0.0];
            t.split_count = 0;
            t.base_flare = 0.0;
            t.flare_radius = 0.0;
            t.offset = [0.0, 0.0, 0.0];
            t.position_randomize = 0.0;
        }

        let t0 = Instant::now();
        let mut mesh = generate_tree_mesh(&proj);
        let dt_us = t0.elapsed().as_nanos() as f64 / 1000.0;
        build_us.push(dt_us);

        let mut case_ok = true;
        if let Err(e) = validate_mesh(&mesh, &format!("case {i} ({preset_name})")) {
            failures.push(e);
            case_ok = false;
        }

        if check_height {
            height_checked += 1;
            let err_mm = ((mesh.stats.height_m - target_height_m).abs() as f64) * 1000.0;
            if err_mm > height_max_err_mm {
                height_max_err_mm = err_mm;
            }
            if err_mm > 5.0 {
                failures.push(format!(
                    "case {i}: height law error {err_mm:.2}mm (got {:.4}m, expected {:.4}m)",
                    mesh.stats.height_m, target_height_m
                ));
                case_ok = false;
            }
        }

        // Determinism check on 100 cases
        if i % 10 == 0 {
            det_checked += 1;
            let mesh2 = generate_tree_mesh(&proj);
            if meshes_bit_identical(&mesh, &mesh2) {
                det_passed += 1;
            } else {
                failures.push(format!("case {i}: non-deterministic output"));
                case_ok = false;
            }
        }

        // AO + LOD + Imposter + OBJ/FBX/GLB export checks on sampled cases
        if i % 50 == 0 {
            let ta = Instant::now();
            compute_vertex_ao(&mut mesh, &AoSettings { ray_count: 8, strength: 60.0, ray_length: 1.2, baked: true });
            ao_us.push(ta.elapsed().as_nanos() as f64 / 1000.0);

            let lods = generate_lods(&proj);
            if lods.len() >= 2 && lods.iter().all(|(n, m)| validate_mesh(m, n).is_ok()) {
                lod_checked += 1;
            } else {
                failures.push(format!("case {i}: LOD generation invalid"));
                case_ok = false;
            }

            let imp = build_imposter_mesh(&mesh, &proj.imposter, None);
            if validate_mesh(&imp, "imposter").is_ok() {
                imposter_checked += 1;
            } else {
                failures.push(format!("case {i}: imposter invalid"));
                case_ok = false;
            }

            let mut exp_cfg = proj.export.clone();
            exp_cfg.export_textures = false;
            for ext in ["obj", "fbx", "glb"] {
                export_checked += 1;
                let out_p = tmp_export_dir.join(format!("bench_{i}.{ext}"));
                match export_mesh(&mesh, &exp_cfg, &out_p, Some(ext)) {
                    Ok(rep) if rep.primary_bytes > 64 => {
                        export_passed += 1;
                        let _ = std::fs::remove_file(&out_p);
                        if ext == "obj" {
                            let _ = std::fs::remove_file(out_p.with_extension("mtl"));
                        }
                    }
                    Ok(rep) => {
                        failures.push(format!("case {i}: export {ext} too small ({}B)", rep.primary_bytes));
                        case_ok = false;
                    }
                    Err(e) => {
                        failures.push(format!("case {i}: export {ext} failed: {e}"));
                        case_ok = false;
                    }
                }
            }
        }

        if case_ok {
            passed += 1;
        }
    }

    let _ = std::fs::remove_dir_all(&tmp_export_dir);

    // Also benchmark ALL cached 1-to-1 Tree It `.ntreemesh` samples if available!
    let mut sample_us: Vec<f64> = Vec::new();
    let mut exact_found = 0usize;
    let mut exact_passed = 0usize;
    for entry in tre_samples::list_tre_samples(None) {
        let tre_p = Path::new(&entry.path);
        let bin_p = sample_cache::cached_mesh_path(cache_dir, tre_p);
        if bin_p.is_file() {
            exact_found += 1;
            let ts = Instant::now();
            match sample_cache::load_binary_mesh(&bin_p) {
                Ok(m) => {
                    let us = ts.elapsed().as_nanos() as f64 / 1000.0;
                    sample_us.push(us);
                    if validate_mesh(&m, &entry.name).is_ok() {
                        exact_passed += 1;
                    } else {
                        failures.push(format!("sample {}: failed validation", entry.name));
                    }
                }
                Err(e) => failures.push(format!("sample {}: load failed: {e}", entry.name)),
            }
        }
    }

    param_us.sort_by(|a, b| a.total_cmp(b));
    build_us.sort_by(|a, b| a.total_cmp(b));
    sample_us.sort_by(|a, b| a.total_cmp(b));

    let avg = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
    let sub_1ms = build_us.iter().filter(|&&u| u < 1000.0).count();

    BenchmarkReport {
        cases_requested: cases,
        cases_passed: passed,
        cases_failed: cases.saturating_sub(passed),
        pass_rate_pct: if cases > 0 { (passed as f64 / cases as f64) * 100.0 } else { 100.0 },
        param_set_ops: param_us.len(),
        param_set_avg_us: avg(&param_us),
        param_set_p95_us: percentile(&param_us, 0.95),
        param_set_p99_us: percentile(&param_us, 0.99),
        param_set_max_us: *param_us.last().unwrap_or(&0.0),
        mesh_build_avg_us: avg(&build_us),
        mesh_build_p50_us: percentile(&build_us, 0.50),
        mesh_build_p95_us: percentile(&build_us, 0.95),
        mesh_build_p99_us: percentile(&build_us, 0.99),
        mesh_build_max_us: *build_us.last().unwrap_or(&0.0),
        mesh_build_sub_1ms_pct: if build_us.is_empty() { 100.0 } else { (sub_1ms as f64 / build_us.len() as f64) * 100.0 },
        determinism_checked: det_checked,
        determinism_passed: det_passed,
        height_law_checked: height_checked,
        height_law_max_err_mm: height_max_err_mm,
        export_checked,
        export_passed,
        ao_avg_us: avg(&ao_us),
        lod_checked,
        imposter_checked,
        exact_samples_found: exact_found,
        exact_samples_passed: exact_passed,
        exact_sample_load_avg_us: avg(&sample_us),
        exact_sample_load_max_us: *sample_us.last().unwrap_or(&0.0),
        failures: failures.into_iter().take(25).collect(),
    }
}
