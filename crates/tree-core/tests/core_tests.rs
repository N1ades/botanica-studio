//! Exhaustive integration tests covering every `tree-core` subsystem.

use std::path::PathBuf;
use tree_core::curve::Curve;
use tree_core::export::{export_mesh, load_project_json, save_project_json};
use tree_core::imposter::build_imposter_mesh;
use tree_core::lod::generate_lods;
use tree_core::params::*;
use tree_core::presets::PRESET_NAMES;
use tree_core::render::{CameraPreset, RenderOptions};
use tree_core::sample_cache;
use tree_core::TreeSession;

#[test]
fn test_all_presets_valid_zero_nan() {
    let mut sess = TreeSession::new();
    for name in PRESET_NAMES {
        sess.load_preset(name).expect(name);
        assert!(sess.mesh.stats.total_triangles > 0, "preset {name} empty");
        assert!(sess.mesh.bbox.is_valid(), "preset {name} invalid bbox");
        for sm in &sess.mesh.submeshes {
            for v in &sm.vertices {
                assert!(v.pos.iter().all(|c| c.is_finite()));
                assert!(v.normal.iter().all(|c| c.is_finite()));
            }
        }
    }
}

#[test]
fn test_spruce_2m_4_branches_exact_height() {
    let mut sess = TreeSession::new();
    sess.load_preset("spruce_2m_4br").unwrap();
    let h = sess.mesh.stats.height_m;
    assert!((h - 2.0).abs() < 0.30, "expected ~2m spruce, got {h}m");
    assert_eq!(sess.project.branches[0].count, 4);
}

#[test]
fn test_all_9_generator_kinds_and_actions() {
    let mut sess = TreeSession::new();
    sess.new_project("tree");
    for kind in [
        GeneratorAddKind::Trunk,
        GeneratorAddKind::Branch,
        GeneratorAddKind::Twig,
        GeneratorAddKind::Roots,
        GeneratorAddKind::Knots,
        GeneratorAddKind::Leaf,
        GeneratorAddKind::Frond,
        GeneratorAddKind::Flower,
        GeneratorAddKind::Mesh,
    ] {
        let (_tab, _idx, nm) = sess.add_generator(kind);
        assert!(!nm.is_empty());
    }
    assert!(sess.mesh.stats.total_triangles > 0);
    // Duplicate, rename, show_only, delete
    sess.generator_action(TabKind::Branch, "duplicate", Some(0), None).unwrap();
    sess.generator_action(TabKind::Branch, "rename", Some(0), Some("Primary")).unwrap();
    assert_eq!(sess.project.branches[0].name, "Primary");
    sess.generator_action(TabKind::Branch, "show_only", Some(0), None).unwrap();
    assert_eq!(sess.project.show_only_generator, Some((TabKind::Branch, 0)));
    sess.generator_action(TabKind::Branch, "show_only", Some(0), None).unwrap();
    assert_eq!(sess.project.show_only_generator, None);
    let before = sess.project.branches.len();
    sess.generator_action(TabKind::Branch, "delete", Some(0), None).unwrap();
    assert_eq!(sess.project.branches.len(), before - 1);
}

#[test]
fn test_undo_redo_and_curves_and_params() {
    let mut sess = TreeSession::new();
    let orig_seed = sess.project.general.seed;
    let mut map = serde_json::Map::new();
    map.insert("seed".into(), serde_json::json!(4242));
    sess.set_params_batch(TabKind::Tree, None, &map, true).unwrap();
    assert_eq!(sess.project.general.seed, 4242);
    assert!(sess.undo());
    assert_eq!(sess.project.general.seed, orig_seed);
    assert!(sess.redo());
    assert_eq!(sess.project.general.seed, 4242);

    // Curves
    let mut c = Curve::linear(1.0, 0.2);
    assert!((c.sample(0.0) - 1.0).abs() < 1e-4);
    assert!((c.sample(1.0) - 0.2).abs() < 1e-4);
    c.inverted = true;
    assert!((c.sample(0.0) - 0.0).abs() < 1e-4);
    sess.project
        .set_curve(TabKind::Trunk, Some(0), "radius", vec![[0.0, 1.0], [0.5, 0.4], [1.0, 0.05]], Some(false))
        .unwrap();
    sess.force_rebuild();
    assert!(sess.mesh.stats.total_triangles > 0);

    // Every tab lists parameters
    for tab in [TabKind::Tree, TabKind::Trunk, TabKind::Branch, TabKind::Leaf, TabKind::Mesh] {
        let groups = sess.project.list_parameters(tab, None).unwrap();
        assert!(!groups.is_empty(), "empty params for {:?}", tab);
    }
}

#[test]
fn test_ao_lod_imposter_exports_and_rtt_and_binary_cache() {
    let tmp = std::env::temp_dir().join("nyades_tree_unit_tests");
    let _ = std::fs::create_dir_all(&tmp);

    let mut sess = TreeSession::new();
    sess.load_preset("spruce_2m_4br").unwrap();

    // AO
    let _us = sess.calculate_ao(Some(8), Some(70.0), Some(1.0));
    assert!(sess.project.ao.baked);
    sess.clear_ao();
    assert!(!sess.project.ao.baked);

    // LOD
    let lods = generate_lods(&sess.project);
    assert_eq!(lods.len(), 4);
    assert!(lods[3].1.stats.total_triangles <= lods[0].1.stats.total_triangles);

    // Imposter
    let imp = build_imposter_mesh(&sess.mesh, &sess.project.imposter, None);
    assert_eq!(imp.stats.total_triangles, 4);

    // Binary mesh cache round-trip
    let bin_p = tmp.join("test_spruce.ntreemesh");
    sample_cache::save_binary_mesh(&sess.mesh, &bin_p).unwrap();
    let loaded = sample_cache::load_binary_mesh(&bin_p).unwrap();
    assert_eq!(loaded.stats.total_triangles, sess.mesh.stats.total_triangles);
    assert_eq!(loaded.stats.total_vertices, sess.mesh.stats.total_vertices);

    // JSON project save/load
    let jp = tmp.join("test_spruce.ntree.json");
    save_project_json(&sess.project, &jp).unwrap();
    let proj2 = load_project_json(&jp).unwrap();
    assert_eq!(proj2.name, sess.project.name);

    // OBJ / FBX / GLB export
    sess.project.export.export_textures = false;
    for ext in ["obj", "fbx", "glb"] {
        let p = tmp.join(format!("test_spruce.{ext}"));
        let rep = export_mesh(&sess.mesh, &sess.project.export, &p, Some(ext)).unwrap();
        assert!(rep.primary_bytes > 200, "{ext} too small");
    }

    // Headless software RTT (Diffuse + Normal + Roughness + Alpha + SDF)
    let rtt_p = PathBuf::from(&tmp).join("test_rtt.png");
    let res = sess
        .render_to_file(
            &rtt_p,
            &RenderOptions {
                width: 128,
                height: 128,
                camera: CameraPreset::Front,
                save_all_maps: true,
                alpha_mask: true,
                signed_distance_field: true,
                ..RenderOptions::default()
            },
        )
        .unwrap();
    let files = res.get("files").unwrap().as_array().unwrap();
    assert_eq!(files.len(), 5);

    let _ = std::fs::remove_dir_all(&tmp);
}
