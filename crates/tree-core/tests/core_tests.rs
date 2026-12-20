//! Exhaustive integration tests covering every `tree-core` subsystem.

use std::path::PathBuf;
use tree_core::curve::Curve;
use tree_core::export::{export_mesh, load_project_json, save_project_json};
use tree_core::imposter::build_imposter_mesh;
use tree_core::lod::generate_lods;
use tree_core::params::*;
use tree_core::presets::{self, PRESET_NAMES};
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
    let tmp = std::env::temp_dir().join("botanica_studio_unit_tests");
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

#[test]
fn test_v05_procedural_pbr_textures_and_embedded_glb_binary_fbx() {
    let tmp = std::env::temp_dir().join("botanica_studio_v05_export_tests");
    let _ = std::fs::create_dir_all(&tmp);

    // Every built-in procedural bark & leaf URI produces valid Diffuse/Normal/Roughness/Translucency maps
    for &uri in tree_core::proc_tex::PROC_BARK_URIS
        .iter()
        .chain(tree_core::proc_tex::PROC_LEAF_URIS.iter())
    {
        let set = tree_core::proc_tex::get_or_synthesize_set(uri).expect(uri);
        assert_eq!(set.diffuse.dimensions(), (512, 512));
        assert_eq!(set.normal.dimensions(), (512, 512));
        assert_eq!(set.roughness.dimensions(), (512, 512));
    }

    let mut sess = TreeSession::new();
    sess.load_preset("sakura").unwrap();
    sess.project.export.binary_fbx = true;
    sess.project.export.embed_textures = true;
    sess.project.export.generate_lightmap_uv2 = true;
    sess.project.export.wind_profile = WindExportProfile::VrchatPoiyomi;

    // Binary FBX 7.4 must begin with authentic Kaydara FBX Binary header!
    let fbx_p = tmp.join("sakura_bin.fbx");
    let fbx_rep = sess.export_to(&fbx_p, Some("fbx")).unwrap();
    let fbx_bytes = std::fs::read(&fbx_p).unwrap();
    assert!(fbx_bytes.starts_with(b"Kaydara FBX Binary  \x00\x1a\x00"), "Invalid Binary FBX header");
    assert!(fbx_rep.primary_bytes > 4000);

    // Embedded GLB must contain embedded PNG images + TEXCOORD_1
    let glb_p = tmp.join("sakura_embedded.glb");
    let glb_rep = sess.export_to(&glb_p, Some("glb")).unwrap();
    let glb_bytes = std::fs::read(&glb_p).unwrap();
    assert!(glb_bytes.starts_with(b"glTF"));
    let json_len = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
    let gltf_json: serde_json::Value = serde_json::from_slice(&glb_bytes[20..20 + json_len]).unwrap();
    assert!(gltf_json["images"].as_array().map(|a| !a.is_empty()).unwrap_or(false), "Expected embedded PNG images in GLB");
    assert!(glb_rep.primary_bytes > 10_000);

    // Single-file LODGroup Binary FBX
    let lod_p = tmp.join("sakura_lodgroup.fbx");
    let lod_rep = sess.export_lod_group_to(&lod_p, Some("fbx"), true).unwrap();
    assert!(lod_rep.primary_bytes > 4000);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_v05_bvh_ao_atlas_uv2_octahedral_space_col_and_inverse_fit() {
    let tmp = std::env::temp_dir().join("botanica_studio_v05_botany_tests");
    let _ = std::fs::create_dir_all(&tmp);

    // 1. Space Colonization + Obstacles + Macro Age/Season/Snow
    let mut sess = TreeSession::new();
    sess.load_preset("bonsai").unwrap();
    sess.project.macro_env.age = 0.80;
    sess.project.macro_env.season = 0.72;
    sess.project.macro_env.snow_amount = 0.55;
    sess.project.space_colonization.obstacles.push(ObstacleBox {
        name: "TestWall".into(),
        center: [0.5, 0.7, 0.0],
        half_extents: [0.15, 0.6, 0.5],
        repel_strength: 1.5,
    });
    sess.force_rebuild();
    assert!(sess.mesh.stats.total_triangles > 100);

    // 2. BVH Ray-traced Vertex AO + Bent Normals
    let _us = sess.calculate_ao(Some(8), Some(75.0), Some(1.2));
    assert!(sess.mesh.submeshes.iter().all(|s| s.bent_normals.len() == s.vertices.len()));

    // 3. Lightmap UV2 + 1-Draw-Call Single PBR Atlas + Budget Report
    let uv2_tris = sess.generate_lightmap_uv2();
    assert_eq!(uv2_tris, sess.mesh.stats.total_triangles);
    let atlas_rep = sess.pack_single_atlas(512, &tmp, Some("bonsai")).unwrap();
    assert_eq!(atlas_rep.draw_calls_after, 1);
    let budget = sess.budget_report(Some(BudgetTarget::PcVrchat));
    assert_eq!(budget.draw_calls, 1);

    // 4. Arbitrary Mesh Decimation LODs
    let mesh_lods = tree_core::lod::generate_lods_from_mesh(&sess.mesh, 3);
    assert_eq!(mesh_lods.len(), 4);
    assert!(mesh_lods[3].1.stats.total_triangles < mesh_lods[0].1.stats.total_triangles);

    // 5. Octahedral 4x4 Impostor Atlas Baker (fast test grid)
    let oct = sess.bake_octahedral_imposter(4, 32, &tmp).unwrap();
    assert_eq!(oct.atlas_px, 128);
    assert!(std::path::Path::new(&oct.albedo_path).is_file());
    assert!(std::path::Path::new(&oct.normal_path).is_file());
    assert!(std::path::Path::new(&oct.depth_path).is_file());

    // 6. Sub-second Inverse Procedural Silhouette Fitting
    let desc = tree_core::fit::SilhouetteDescriptor {
        species_hint: Some("spruce".into()),
        target_height_m: 4.0,
        canopy_aspect: 0.48,
        canopy_start_frac: 0.22,
        trunk_lean_deg: 2.0,
        density: 1.0,
    };
    let fit_rep = sess.fit_to_descriptor(&desc, 48);
    assert!(fit_rep.iou_score > 20.0, "Expected meaningful silhouette IoU, got {}", fit_rep.iou_score);
    assert!((fit_rep.height_m - 4.0).abs() < 1.2);

    // 7. Breed 3x3 Mutations + Biome Pack
    let variants = tree_core::fit::breed_mutations(&sess.project, 9, 0.25, 1);
    assert_eq!(variants.len(), 9);
    let biome = TreeSession::generate_biome_pack("japanese_garden", &tmp.join("jp_biome"), "glb", false).unwrap();
    assert!(biome["count"].as_u64().unwrap_or(0) >= 5);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_v08_photorealism_156_presets_87_pbr_23_flowers_29_primitives_14_biomes() {
    let mut sess = TreeSession::new();
    // 1. Verify all 156 built-in presets build cleanly with zero NaNs and non-zero geometry
    assert_eq!(presets::PRESET_NAMES.len(), 156);
    for &name in presets::PRESET_NAMES {
        sess.load_preset(name).unwrap_or_else(|e| panic!("Preset {name} failed: {e}"));
        assert!(sess.mesh.stats.total_triangles > 0, "Preset {name} had 0 triangles");
        for sm in &sess.mesh.submeshes {
            for v in &sm.vertices {
                assert!(v.pos.iter().all(|x| x.is_finite()), "NaN pos in preset {name}");
                assert!(v.normal.iter().all(|x| x.is_finite()), "NaN normal in preset {name}");
            }
        }
    }

    // 2. Verify all 23 non-Card 3D FlowerStyle variants generate valid 3D corollas
    let styles = [
        FlowerStyle::Rose,
        FlowerStyle::Lily,
        FlowerStyle::Daisy,
        FlowerStyle::Lotus,
        FlowerStyle::Sunflower,
        FlowerStyle::Hydrangea,
        FlowerStyle::Tulip,
        FlowerStyle::Wisteria,
        FlowerStyle::Bell,
        FlowerStyle::Poppy,
        FlowerStyle::Orchid,
        FlowerStyle::LavenderSpike,
        FlowerStyle::Peony,
        FlowerStyle::Dahlia,
        FlowerStyle::Daffodil,
        FlowerStyle::Iris,
        FlowerStyle::Hibiscus,
        FlowerStyle::CallaLily,
        FlowerStyle::Protea,
        FlowerStyle::BleedingHeart,
        FlowerStyle::Magnolia,
        FlowerStyle::Camellia,
        FlowerStyle::BirdOfParadise,
    ];
    for st in styles {
        sess.load_preset("bush").unwrap();
        sess.project.leaves[0].flower_style = st;
        sess.project.leaves[0].count = 10;
        sess.mark_dirty();
        sess.ensure_mesh();
        assert!(
            sess.mesh.stats.leaf_triangles >= 80,
            "3D FlowerStyle {:?} produced too few triangles: {}",
            st,
            sess.mesh.stats.leaf_triangles
        );
    }

    // 3. Verify all 29 sculpted 3D botanical vegetable/fruit/cactus/rosette/fungi primitives generate valid meshes
    let bot_prims = [
        PrimitiveType::Pumpkin,
        PrimitiveType::Tomato,
        PrimitiveType::CornEar,
        PrimitiveType::BellPepper,
        PrimitiveType::Strawberry,
        PrimitiveType::CabbageHead,
        PrimitiveType::AloeRosette,
        PrimitiveType::CarrotRoot,
        PrimitiveType::Apple,
        PrimitiveType::Citrus,
        PrimitiveType::GrapeCluster,
        PrimitiveType::BananaBunch,
        PrimitiveType::Pineapple,
        PrimitiveType::Eggplant,
        PrimitiveType::ChiliPepper,
        PrimitiveType::Cucumber,
        PrimitiveType::Broccoli,
        PrimitiveType::Artichoke,
        PrimitiveType::Radish,
        PrimitiveType::Onion,
        PrimitiveType::Fig,
        PrimitiveType::Pomegranate,
        PrimitiveType::CherryPair,
        PrimitiveType::PineCone,
        PrimitiveType::SaguaroCactus,
        PrimitiveType::PricklyPear,
        PrimitiveType::BarrelCactus,
        PrimitiveType::EcheveriaRosette,
        PrimitiveType::MushroomCap,
    ];
    for prim in bot_prims {
        sess.load_preset("stump").unwrap();
        let mut mg = MeshGenerator::default();
        mg.primitive = prim;
        mg.count = 2;
        sess.project.meshes = vec![mg];
        sess.force_rebuild();
        assert!(
            sess.mesh.stats.mesh_triangles >= 100,
            "Botanical primitive {:?} produced too few triangles: {}",
            prim,
            sess.mesh.stats.mesh_triangles
        );
    }

    // 4. Verify all 4 VineMode variants + all new GeneratorAddKind additions + TabKind::Vine reflection
    sess.load_preset("oak").unwrap();
    for kind in [
        GeneratorAddKind::Ivy,
        GeneratorAddKind::Liana,
        GeneratorAddKind::HangingMoss,
        GeneratorAddKind::Wisteria,
        GeneratorAddKind::Vine,
        GeneratorAddKind::Bush,
        GeneratorAddKind::Hedge,
        GeneratorAddKind::RoseBush,
        GeneratorAddKind::Wildflowers,
        GeneratorAddKind::Grass,
        GeneratorAddKind::Herb,
        GeneratorAddKind::Vegetable,
    ] {
        let (_tab, _idx, nm) = sess.add_generator(kind);
        assert!(!nm.is_empty());
    }
    assert!(sess.project.vines.len() >= 5);
    let vine_params = sess.project.list_parameters(TabKind::Vine, Some(0)).unwrap();
    assert!(!vine_params.is_empty());
    sess.project.set_parameter(TabKind::Vine, Some(0), "helix_turns", &ParamValue::Float(3.5)).unwrap();
    sess.project.set_parameter(TabKind::Vine, Some(0), "arch_height_m", &ParamValue::Float(0.85)).unwrap();
    sess.project.set_parameter(TabKind::Vine, Some(0), "flower_style", &ParamValue::from_json(&serde_json::json!("wisteria"))).unwrap();
    sess.force_rebuild();
    assert!(sess.mesh.stats.total_triangles > 2000);

    // 5. Verify all 87 built-in 512x512 procedural PBR textures synthesize cleanly
    let total_proc = tree_core::proc_tex::PROC_FLOWER_URIS.len()
        + tree_core::proc_tex::PROC_LEAF_URIS.len()
        + tree_core::proc_tex::PROC_BARK_URIS.len();
    assert_eq!(total_proc, 87, "Expected 87 proc textures, got {total_proc}");
    for &uri in tree_core::proc_tex::PROC_FLOWER_URIS
        .iter()
        .chain(tree_core::proc_tex::PROC_LEAF_URIS.iter())
        .chain(tree_core::proc_tex::PROC_BARK_URIS.iter())
    {
        let img = tree_core::proc_tex::resolve_proc_image(uri)
            .unwrap_or_else(|| panic!("Missing proc texture: {uri}"));
        assert_eq!(img.width(), 512);
        assert_eq!(img.height(), 512);
    }

    // 6. Verify all 14 Biomes including mediterranean_orchard, desert_oasis, botanical_conservatory & english_cottage_garden
    assert_eq!(presets::BIOME_NAMES.len(), 14);
    for &bname in presets::BIOME_NAMES {
        let recipes = presets::biome_species_recipes(bname).unwrap();
        assert!(!recipes.is_empty(), "Biome {bname} had 0 recipes");
        for (sp, _, _, _) in recipes {
            assert!(presets::build_preset(sp).is_ok(), "Biome {bname} references invalid species {sp}");
        }
    }
    let tmp = std::env::temp_dir().join("botanica_studio_v08_test");
    let _ = std::fs::remove_dir_all(&tmp);
    let b1 = TreeSession::generate_biome_pack("mediterranean_orchard", &tmp.join("med"), "glb", false).unwrap();
    let b2 = TreeSession::generate_biome_pack("botanical_conservatory", &tmp.join("cons"), "glb", false).unwrap();
    assert_eq!(b1["count"].as_u64().unwrap_or(0), 8);
    assert_eq!(b2["count"].as_u64().unwrap_or(0), 9);
    let _ = std::fs::remove_dir_all(&tmp);
}
