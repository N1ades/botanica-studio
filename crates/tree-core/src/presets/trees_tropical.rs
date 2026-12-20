//! 32 new temperate, ornamental, fruit, and tropical trees & palms.

use crate::curve::Curve;
use crate::params::*;
use super::proc_tex_set;

/// Resolve any of the 32 new temperate, ornamental, fruit, or tropical tree & palm presets.
pub fn build_trees_tropical(key: &str) -> Option<TreeProject> {
    match key {
        // 20 Temperate, Fruit & Ornamental Trees
        "english_oak" | "quercus_robur" | "veteran_oak" | "ancient_oak" => Some(preset_english_oak()),
        "silver_birch" | "betula_pendula" | "white_birch" | "paper_birch" => Some(preset_silver_birch()),
        "weeping_willow_hero" | "weeping_willow" | "salix_babylonica" | "salix" => Some(preset_weeping_willow_hero()),
        "magnolia_tree" | "magnolia" | "saucer_magnolia" | "magnolia_soulangeana" => Some(preset_magnolia_tree()),
        "jacaranda" | "jacaranda_tree" | "jacaranda_mimosifolia" => Some(preset_jacaranda()),
        "ginkgo_biloba" | "ginkgo" | "maidenhair_tree" | "golden_ginkgo" => Some(preset_ginkgo_biloba()),
        "olive_tree" | "olive" | "olea_europaea" | "mediterranean_olive" => Some(preset_olive_tree()),
        "lemon_tree" | "lemon" | "citrus_limon" => Some(preset_lemon_tree()),
        "orange_tree" | "orange" | "valencia_orange" | "citrus_sinensis" => Some(preset_orange_tree()),
        "fig_tree" | "fig" | "ficus_carica" | "common_fig" => Some(preset_fig_tree()),
        "pomegranate_tree" | "pomegranate" | "punica_granatum" => Some(preset_pomegranate_tree()),
        "peach_blossom" | "peach_tree" | "prunus_persica" | "peach" => Some(preset_peach_blossom()),
        "cherry_tree" | "sweet_cherry" | "prunus_avium" | "fruiting_cherry" => Some(preset_cherry_tree()),
        "walnut_tree" | "walnut" | "english_walnut" | "juglans_regia" => Some(preset_walnut_tree()),
        "european_beech" | "beech" | "fagus_sylvatica" | "copper_beech" => Some(preset_european_beech()),
        "horse_chestnut" | "aesculus_hippocastanum" | "conker_tree" | "buckeye" => Some(preset_horse_chestnut()),
        "larch_autumn" | "larch" | "european_larch" | "larix_decidua" | "golden_larch" => Some(preset_larch_autumn()),
        "blue_spruce" | "colorado_blue_spruce" | "picea_pungens" => Some(preset_blue_spruce()),
        "cedar_lebanon" | "lebanon_cedar" | "cedrus_libani" | "cedar" => Some(preset_cedar_lebanon()),
        "eucalyptus" | "eucalyptus_regnans" | "gum_tree" | "blue_gum" => Some(preset_eucalyptus()),

        // 12 Tropical Trees, Palms & Architectural Exotics
        "coconut_palm" | "coconut" | "cocos_nucifera" => Some(preset_coconut_palm()),
        "date_palm" | "phoenix_dactylifera" | "phoenix_palm" | "oasis_palm" => Some(preset_date_palm()),
        "banana_plant" | "banana" | "banana_tree" | "musa_paradisiaca" | "musa" => Some(preset_banana_plant()),
        "papaya_tree" | "papaya" | "carica_papaya" | "pawpaw" => Some(preset_papaya_tree()),
        "banyan_tree" | "banyan" | "ficus_benghalensis" | "strangler_fig" => Some(preset_banyan_tree()),
        "mangrove" | "red_mangrove" | "rhizophora_mangle" | "mangrove_tree" => Some(preset_mangrove()),
        "dragon_blood_tree" | "socotra_dragon" | "dracaena_cinnabari" | "dragon_tree" => Some(preset_dragon_blood_tree()),
        "travelers_palm" | "travellers_palm" | "ravenala_madagascariensis" | "ravenala" => Some(preset_travelers_palm()),
        "bird_of_paradise" | "strelitzia" | "strelitzia_reginae" | "crane_flower" => Some(preset_bird_of_paradise()),
        "fiddle_leaf_fig" | "ficus_lyrata" | "fiddle_fig" | "lyrata" => Some(preset_fiddle_leaf_fig()),
        "rubber_plant" | "ficus_elastica" | "rubber_tree" | "burgundy_ficus" => Some(preset_rubber_plant()),
        "cacao_tree" | "cacao" | "cocoa_tree" | "theobroma_cacao" | "chocolate_tree" => Some(preset_cacao_tree()),

        _ => None,
    }
}

// =============================================================================
// PART 1: 20 TEMPERATE, FRUIT & ORNAMENTAL TREES
// =============================================================================

/// 1. Ancient veteran Quercus robur (11.0m tall).
pub fn preset_english_oak() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "English Oak".into();
    p.general.global_tree_scale = 1100.0;
    p.general.seed = 301;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let leaf = proc_tex_set("proc://leaf/oak_cluster");

    p.trunks[0] = TrunkGenerator {
        name: "1) Veteran Oak Trunk".into(),
        sides: 18,
        segments: 22,
        length: 92.0,
        radius: 54.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.16, 0.78],
            [0.50, 0.56],
            [0.84, 0.30],
            [1.0, 0.12],
        ]),
        radius_noise: 8.0,
        crinkliness: 16.0,
        bend_min: -10.0,
        bend_max: 12.0,
        turn_min: -10.0,
        turn_max: 10.0,
        base_flare: 64.0,
        flare_sides: 7,
        flare_radius: 88.0,
        flare_amplitude: 34.0,
        flare_amplitude_freq: 7.0,
        split_count: 3,
        split_min: 34.0,
        split_max: 58.0,
        split_angle: 46.0,
        split_length_min: 66.0,
        split_length_max: 88.0,
        split_radius: 72.0,
        bark_color: [0.27, 0.22, 0.17],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let primary = BranchGenerator {
        name: "1) Sprawling Oak Boughs".into(),
        count: 20,
        sides: 9,
        segments: 14,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 38.0,
        length: 72.0,
        length_curve: Curve::new(vec![[0.0, 1.0], [0.45, 0.92], [0.82, 0.62], [1.0, 0.32]]),
        radius: 70.0,
        position_min: 34.0,
        position_max: 96.0,
        pitch: 67.0,
        pitch_curve: Curve::linear(1.0, 0.50),
        yaw_increment: 137.5,
        crinkliness: 20.0,
        gravity: 12.0,
        seek_sun: 14.0,
        bark_color: [0.28, 0.23, 0.17],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut twigs = BranchGenerator::preset_twig(1);
    twigs.name = "2) Fine Crown Twigs".into();
    twigs.count = 36;
    twigs.sides = 5;
    twigs.segments = 6;
    twigs.length = 26.0;
    twigs.radius = 44.0;
    twigs.position_min = 36.0;
    twigs.position_max = 98.0;
    twigs.pitch = 44.0;
    twigs.crinkliness = 18.0;
    twigs.gravity = 8.0;
    twigs.seek_sun = 14.0;
    twigs.bark_color = [0.30, 0.24, 0.18];
    twigs.texture = bark.clone();

    let mut roots = BranchGenerator::preset_roots(2);
    roots.name = "3) Flared Buttress Roots".into();
    roots.count = 7;
    roots.sides = 8;
    roots.segments = 10;
    roots.length = 22.0;
    roots.radius = 64.0;
    roots.position_min = 0.0;
    roots.position_max = 5.0;
    roots.pitch = 122.0;
    roots.gravity = 32.0;
    roots.crinkliness = 16.0;
    roots.bark_color = [0.25, 0.20, 0.15];
    roots.texture = bark;

    p.branches = vec![primary, twigs, roots];

    let inner_leaves = LeafGenerator {
        name: "1) Dense Oak Canopy".into(),
        count: 300,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 32.0,
        bend: 16.0,
        fold: 16.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 24.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.44, 0.18],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_leaves = inner_leaves.clone();
    outer_leaves.name = "2) Outer Twig Foliage".into();
    outer_leaves.seed = 41;
    outer_leaves.attachment = AttachmentTarget::Branchlet;
    outer_leaves.attachment_layer = 0;
    outer_leaves.count = 240;
    outer_leaves.length = 28.0;
    outer_leaves.width = 26.0;
    outer_leaves.prune_overlap = 16.0;
    outer_leaves.color_tint = [0.30, 0.50, 0.20];
    outer_leaves.texture = leaf.clone();

    let mut twig_leaves = outer_leaves.clone();
    twig_leaves.name = "3) Sunlit Crown Fringe".into();
    twig_leaves.seed = 73;
    twig_leaves.attachment = AttachmentTarget::Branch;
    twig_leaves.attachment_layer = 1;
    twig_leaves.count = 150;
    twig_leaves.length = 25.0;
    twig_leaves.width = 24.0;
    twig_leaves.color_tint = [0.33, 0.52, 0.21];
    twig_leaves.texture = leaf;

    p.leaves = vec![inner_leaves, outer_leaves, twig_leaves];
    p.macro_env.leaf_normal_transfer = 0.72;
    p.macro_env.collar_weld = 0.70;
    p
}

/// 2. Graceful Betula pendula (9.5m tall).
pub fn preset_silver_birch() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Silver Birch".into();
    p.general.global_tree_scale = 950.0;
    p.general.seed = 307;

    let bark = proc_tex_set("proc://bark/birch_peeling");
    let twig_bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/birch_leaves");

    p.trunks[0] = TrunkGenerator {
        name: "1) Peeling White Trunk".into(),
        sides: 16,
        segments: 22,
        length: 100.0,
        radius: 20.0,
        radius_curve: Curve::linear(1.0, 0.08),
        crinkliness: 4.5,
        bend_min: -6.0,
        bend_max: 8.0,
        turn_min: -5.0,
        turn_max: 5.0,
        base_flare: 28.0,
        flare_radius: 42.0,
        split_count: 1,
        split_min: 54.0,
        split_max: 74.0,
        split_angle: 22.0,
        split_length_min: 62.0,
        split_length_max: 82.0,
        split_radius: 62.0,
        bark_color: [0.88, 0.86, 0.82],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let primary = BranchGenerator {
        name: "1) Ascending Limbs".into(),
        count: 24,
        sides: 7,
        segments: 11,
        branchlet_count: 3,
        branchlet_sides: 4,
        branchlet_segments: 7,
        branchlet_length_scale: 48.0,
        branchlet_radius_scale: 46.0,
        branchlet_pitch: 44.0,
        length: 42.0,
        length_curve: Curve::new(vec![[0.0, 0.92], [0.35, 1.0], [0.75, 0.62], [1.0, 0.22]]),
        radius: 44.0,
        position_min: 26.0,
        position_max: 96.0,
        pitch: 42.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 7.0,
        gravity: 14.0,
        seek_sun: 16.0,
        bark_color: [0.82, 0.80, 0.76],
        texture: bark,
        ..BranchGenerator::default()
    };

    let mut pendulous_twigs = BranchGenerator::preset_twig(1);
    pendulous_twigs.name = "2) Drooping Birch Twigs".into();
    pendulous_twigs.count = 44;
    pendulous_twigs.sides = 4;
    pendulous_twigs.segments = 8;
    pendulous_twigs.length = 28.0;
    pendulous_twigs.radius = 38.0;
    pendulous_twigs.position_min = 28.0;
    pendulous_twigs.position_max = 98.0;
    pendulous_twigs.pitch = 56.0;
    pendulous_twigs.crinkliness = 8.0;
    pendulous_twigs.gravity = 58.0;
    pendulous_twigs.seek_sun = 0.0;
    pendulous_twigs.bark_color = [0.34, 0.27, 0.22];
    pendulous_twigs.texture = twig_bark;

    p.branches = vec![primary, pendulous_twigs];

    let main_leaves = LeafGenerator {
        name: "1) Bright Birch Foliage".into(),
        count: 260,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 30.0,
        width: 24.0,
        bend: 22.0,
        fold: 14.0,
        gravity: 28.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 22.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.36, 0.58, 0.22],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut weeping_leaves = main_leaves.clone();
    weeping_leaves.name = "2) Pendulous Twig Leaves".into();
    weeping_leaves.seed = 53;
    weeping_leaves.attachment = AttachmentTarget::Branch;
    weeping_leaves.attachment_layer = 1;
    weeping_leaves.count = 220;
    weeping_leaves.length = 26.0;
    weeping_leaves.width = 21.0;
    weeping_leaves.gravity = 46.0;
    weeping_leaves.color_tint = [0.42, 0.64, 0.24];
    weeping_leaves.texture = leaf;

    p.leaves = vec![main_leaves, weeping_leaves];
    p.macro_env.leaf_normal_transfer = 0.58;
    p.macro_env.collar_weld = 0.55;
    p
}

/// 3. Iconic Salix babylonica weeping willow hero (10.0m tall).
pub fn preset_weeping_willow_hero() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Weeping Willow Hero".into();
    p.general.global_tree_scale = 1000.0;
    p.general.seed = 313;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let willow_leaf = proc_tex_set("proc://leaf/wisteria_pinnate");
    let vine_stem = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Leaning Fissured Trunk".into(),
        sides: 16,
        segments: 20,
        length: 90.0,
        radius: 44.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 12.0,
        bend_min: 8.0,
        bend_max: 16.0,
        turn_min: -8.0,
        turn_max: 8.0,
        base_flare: 54.0,
        flare_sides: 6,
        flare_radius: 78.0,
        split_count: 3,
        split_min: 38.0,
        split_max: 60.0,
        split_angle: 42.0,
        split_length_min: 66.0,
        split_length_max: 86.0,
        split_radius: 68.0,
        bark_color: [0.34, 0.29, 0.23],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let dome_limbs = BranchGenerator {
        name: "1) Wide Dome Limbs".into(),
        count: 18,
        sides: 8,
        segments: 12,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 42.0,
        length: 64.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.45, 1.0], [0.85, 0.68], [1.0, 0.35]]),
        radius: 60.0,
        position_min: 42.0,
        position_max: 96.0,
        pitch: 56.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 12.0,
        gravity: 22.0,
        seek_sun: 12.0,
        bark_color: [0.35, 0.30, 0.23],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut roots = BranchGenerator::preset_roots(1);
    roots.name = "2) Waterside Roots".into();
    roots.count = 6;
    roots.length = 18.0;
    roots.radius = 56.0;
    roots.position_min = 0.0;
    roots.position_max = 4.0;
    roots.pitch = 122.0;
    roots.gravity = 28.0;
    roots.bark_color = [0.32, 0.27, 0.21];
    roots.texture = bark;

    p.branches = vec![dome_limbs, roots];

    p.leaves[0] = LeafGenerator {
        name: "1) Upper Willow Crown".into(),
        count: 240,
        sides: 1,
        segments: 3,
        back_faces: BackFaceMode::CrossQuad,
        length: 38.0,
        width: 24.0,
        bend: 38.0,
        fold: 14.0,
        gravity: 54.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 20.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.40, 0.60, 0.24],
        texture: willow_leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut main_curtain = VineGenerator::preset_hanging_moss(0);
    main_curtain.name = "1) Cascading Willow Curtains".into();
    main_curtain.mode = VineMode::HangingCurtain;
    main_curtain.seed = 67;
    main_curtain.count = 48;
    main_curtain.segments = 16;
    main_curtain.sides = 4;
    main_curtain.length_m = 6.8;
    main_curtain.radius_mm = 7.0;
    main_curtain.sag = 0.24;
    main_curtain.crinkliness = 20.0;
    main_curtain.start_pct = 26.0;
    main_curtain.end_pct = 98.0;
    main_curtain.leaves_per_vine = 26;
    main_curtain.leaf_size_m = 0.44;
    main_curtain.flowers_per_vine = 0;
    main_curtain.stem_color = [0.44, 0.52, 0.22];
    main_curtain.leaf_color = [0.44, 0.64, 0.24];
    main_curtain.stem_texture = vine_stem.clone();
    main_curtain.leaf_texture = willow_leaf.clone();
    main_curtain.wind_strength = 78.0;

    let mut outer_curtain = main_curtain.clone();
    outer_curtain.name = "2) Outer Weeping Fringe".into();
    outer_curtain.seed = 113;
    outer_curtain.count = 24;
    outer_curtain.length_m = 5.4;
    outer_curtain.start_pct = 62.0;
    outer_curtain.end_pct = 100.0;
    outer_curtain.leaves_per_vine = 20;
    outer_curtain.leaf_size_m = 0.40;
    outer_curtain.leaf_color = [0.48, 0.68, 0.26];
    outer_curtain.stem_texture = vine_stem;
    outer_curtain.leaf_texture = willow_leaf;

    p.vines = vec![main_curtain, outer_curtain];
    p.macro_env.leaf_normal_transfer = 0.64;
    p.macro_env.collar_weld = 0.60;
    p
}

/// 4. Sculptural Magnolia × soulangeana (5.5m tall).
pub fn preset_magnolia_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Magnolia Tree".into();
    p.general.global_tree_scale = 550.0;
    p.general.seed = 317;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let petal_tex = proc_tex_set("proc://flower/petal_velvet_veined");
    let leaf_tex = proc_tex_set("proc://leaf/camellia_glossy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Silver-Grey Magnolia Trunk".into(),
        sides: 16,
        segments: 18,
        length: 90.0,
        radius: 30.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 10.0,
        bend_min: -12.0,
        bend_max: 16.0,
        turn_min: -10.0,
        turn_max: 10.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        split_count: 3,
        split_min: 24.0,
        split_max: 48.0,
        split_angle: 44.0,
        split_length_min: 66.0,
        split_length_max: 86.0,
        split_radius: 68.0,
        bark_color: [0.58, 0.56, 0.53],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Spreading Sculptural Limbs".into(),
        count: 18,
        sides: 8,
        segments: 12,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 36.0,
        length: 64.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.45, 1.0], [0.82, 0.68], [1.0, 0.34]]),
        radius: 58.0,
        position_min: 26.0,
        position_max: 96.0,
        pitch: 58.0,
        pitch_curve: Curve::linear(1.0, 0.54),
        yaw_increment: 137.5,
        crinkliness: 12.0,
        gravity: 8.0,
        seek_sun: 18.0,
        bark_color: [0.56, 0.54, 0.51],
        texture: bark,
        ..BranchGenerator::default()
    };

    // Emerging spring foliage tucked lightly behind the sculptural goblet blooms
    let spring_leaves = LeafGenerator {
        name: "1) Emerging Spring Leaves".into(),
        count: 85,
        sides: 2,
        segments: 3,
        back_faces: BackFaceMode::DoubleSided,
        length: 24.0,
        width: 18.0,
        bend: 18.0,
        fold: 16.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 76.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.46, 0.20],
        texture: leaf_tex,
        ..LeafGenerator::default()
    };

    let mut goblet_blooms = LeafGenerator::preset_flower(1);
    goblet_blooms.name = "2) Magnolia Goblet Blooms (3D)".into();
    goblet_blooms.attachment = AttachmentTarget::Branch;
    goblet_blooms.attachment_layer = 0;
    goblet_blooms.count = 96;
    goblet_blooms.length = 6.4;
    goblet_blooms.width = 6.4;
    goblet_blooms.position_min = 40.0;
    goblet_blooms.position_max = 100.0;
    goblet_blooms.prune_overlap = 14.0;
    goblet_blooms.color_set_name = String::new();
    goblet_blooms.color_tint = [0.97, 0.80, 0.87];
    goblet_blooms.flower_style = FlowerStyle::Magnolia;
    goblet_blooms.flower_petals = 9;
    goblet_blooms.flower_core_color = [0.94, 0.78, 0.28];
    goblet_blooms.texture = petal_tex.clone();

    let mut tip_blooms = goblet_blooms.clone();
    tip_blooms.name = "3) Blush Crown Tip Blooms (3D)".into();
    tip_blooms.seed = 89;
    tip_blooms.attachment = AttachmentTarget::Branchlet;
    tip_blooms.attachment_layer = 0;
    tip_blooms.count = 88;
    tip_blooms.length = 5.8;
    tip_blooms.width = 5.8;
    tip_blooms.position_min = 56.0;
    tip_blooms.position_max = 100.0;
    tip_blooms.color_tint = [0.95, 0.72, 0.82];
    tip_blooms.texture = petal_tex;

    p.leaves = vec![spring_leaves, goblet_blooms, tip_blooms];
    p.macro_env.leaf_normal_transfer = 0.55;
    p.macro_env.collar_weld = 0.65;
    p
}

/// 5. Jacaranda mimosifolia (9.0m tall).
pub fn preset_jacaranda() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Jacaranda".into();
    p.general.global_tree_scale = 900.0;
    p.general.seed = 331;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let foliage = proc_tex_set("proc://leaf/wisteria_pinnate");
    let petal = proc_tex_set("proc://flower/petal_soft");

    p.trunks[0] = TrunkGenerator {
        name: "1) Jacaranda Trunk".into(),
        sides: 16,
        segments: 20,
        length: 94.0,
        radius: 30.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 9.0,
        bend_min: -10.0,
        bend_max: 14.0,
        turn_min: -8.0,
        turn_max: 8.0,
        base_flare: 36.0,
        flare_radius: 54.0,
        split_count: 3,
        split_min: 42.0,
        split_max: 66.0,
        split_angle: 46.0,
        split_length_min: 66.0,
        split_length_max: 86.0,
        split_radius: 66.0,
        bark_color: [0.48, 0.44, 0.39],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Wide Umbrella Limbs".into(),
        count: 20,
        sides: 8,
        segments: 12,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 38.0,
        length: 68.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.4, 1.0], [0.85, 0.72], [1.0, 0.40]]),
        radius: 56.0,
        position_min: 46.0,
        position_max: 98.0,
        pitch: 64.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 11.0,
        gravity: 10.0,
        seek_sun: 14.0,
        bark_color: [0.46, 0.42, 0.37],
        texture: bark,
        ..BranchGenerator::default()
    };

    let lacy_leaves = LeafGenerator {
        name: "1) Lacy Bipinnate Foliage".into(),
        count: 210,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 30.0,
        bend: 22.0,
        fold: 14.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 22.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.50, 0.22],
        texture: foliage,
        ..LeafGenerator::default()
    };

    let mut violet_bells = LeafGenerator::preset_flower(1);
    violet_bells.name = "2) Violet-Blue Blossoms (3D)".into();
    violet_bells.attachment = AttachmentTarget::Branch;
    violet_bells.attachment_layer = 0;
    violet_bells.count = 135;
    violet_bells.length = 4.2;
    violet_bells.width = 4.2;
    violet_bells.position_min = 38.0;
    violet_bells.position_max = 100.0;
    violet_bells.color_set_name = String::new();
    violet_bells.color_tint = [0.48, 0.34, 0.94];
    violet_bells.flower_style = FlowerStyle::Bell;
    violet_bells.flower_petals = 5;
    violet_bells.flower_core_color = [0.78, 0.70, 0.99];
    violet_bells.texture = petal.clone();

    let mut canopy_bells = violet_bells.clone();
    canopy_bells.name = "3) Outer Violet Panicles (3D)".into();
    canopy_bells.seed = 107;
    canopy_bells.attachment = AttachmentTarget::Branchlet;
    canopy_bells.attachment_layer = 0;
    canopy_bells.count = 145;
    canopy_bells.length = 3.8;
    canopy_bells.width = 3.8;
    canopy_bells.position_min = 42.0;
    canopy_bells.position_max = 100.0;
    canopy_bells.color_tint = [0.56, 0.42, 0.96];
    canopy_bells.texture = petal;

    p.leaves = vec![lacy_leaves, violet_bells, canopy_bells];
    p.macro_env.leaf_normal_transfer = 0.66;
    p.macro_env.collar_weld = 0.60;
    p
}

/// 6. Golden autumn Ginkgo biloba (10.0m tall).
pub fn preset_ginkgo_biloba() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Ginkgo Biloba".into();
    p.general.global_tree_scale = 1000.0;
    p.general.seed = 337;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let leaf = proc_tex_set("proc://leaf/ginkgo_fan");

    p.trunks[0] = TrunkGenerator {
        name: "1) Pyramidal Ginkgo Trunk".into(),
        sides: 16,
        segments: 20,
        length: 100.0,
        radius: 30.0,
        radius_curve: Curve::linear(1.0, 0.08),
        crinkliness: 5.0,
        bend_min: -4.0,
        bend_max: 4.0,
        turn_min: -3.0,
        turn_max: 3.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        split_count: 1,
        split_min: 66.0,
        split_max: 84.0,
        split_angle: 22.0,
        split_length_min: 55.0,
        split_length_max: 72.0,
        split_radius: 62.0,
        bark_color: [0.42, 0.38, 0.33],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Ascending Ginkgo Limbs".into(),
        count: 26,
        sides: 8,
        segments: 12,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 42.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 36.0,
        length: 50.0,
        length_curve: Curve::spruce_length(),
        radius: 52.0,
        position_mode: PositionMode::Step,
        position_min: 24.0,
        position_max: 96.0,
        pitch: 46.0,
        pitch_curve: Curve::linear(1.0, 0.58),
        yaw_increment: 137.5,
        crinkliness: 8.0,
        gravity: 4.0,
        seek_sun: 20.0,
        bark_color: [0.40, 0.36, 0.31],
        texture: bark,
        ..BranchGenerator::default()
    };

    let gold_main = LeafGenerator {
        name: "1) Golden Ginkgo Fans".into(),
        count: 290,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 32.0,
        bend: 16.0,
        fold: 16.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.96, 0.78, 0.14],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut gold_outer = gold_main.clone();
    gold_outer.name = "2) Luminous Outer Fans".into();
    gold_outer.seed = 61;
    gold_outer.attachment = AttachmentTarget::Branchlet;
    gold_outer.attachment_layer = 0;
    gold_outer.count = 220;
    gold_outer.length = 28.0;
    gold_outer.width = 26.0;
    gold_outer.color_tint = [0.92, 0.68, 0.12];
    gold_outer.texture = leaf;

    p.leaves = vec![gold_main, gold_outer];
    p.macro_env.leaf_normal_transfer = 0.64;
    p.macro_env.collar_weld = 0.55;
    p
}

/// 7. Ancient Mediterranean Olea europaea (4.8m tall).
pub fn preset_olive_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Olive Tree".into();
    p.general.global_tree_scale = 480.0;
    p.general.seed = 347;

    let bark = proc_tex_set("proc://bark/olive_gnarled");
    let leaf = proc_tex_set("proc://leaf/olive_silver");

    p.trunks[0] = TrunkGenerator {
        name: "1) Gnarled Twisted Trunk".into(),
        sides: 18,
        segments: 20,
        length: 76.0,
        radius: 62.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.20, 0.84],
            [0.55, 0.68],
            [0.85, 0.44],
            [1.0, 0.24],
        ]),
        radius_noise: 16.0,
        crinkliness: 24.0,
        bend_min: -20.0,
        bend_max: 24.0,
        turn_min: -18.0,
        turn_max: 18.0,
        twist_min: 48.0,
        twist_max: 96.0,
        base_flare: 74.0,
        flare_sides: 8,
        flare_radius: 96.0,
        flare_amplitude: 42.0,
        flare_amplitude_freq: 8.0,
        split_count: 3,
        split_min: 38.0,
        split_max: 66.0,
        split_angle: 48.0,
        split_length_min: 62.0,
        split_length_max: 84.0,
        split_radius: 68.0,
        bark_color: [0.46, 0.42, 0.37],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let limbs = BranchGenerator {
        name: "1) Knotty Spread Limbs".into(),
        count: 16,
        sides: 8,
        segments: 12,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 40.0,
        length: 64.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.5, 1.0], [0.85, 0.68], [1.0, 0.36]]),
        radius: 62.0,
        position_min: 42.0,
        position_max: 98.0,
        pitch: 62.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 24.0,
        gravity: 10.0,
        seek_sun: 14.0,
        bark_color: [0.44, 0.40, 0.35],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut roots = BranchGenerator::preset_roots(1);
    roots.name = "2) Ancient Olive Roots".into();
    roots.count = 6;
    roots.length = 22.0;
    roots.radius = 60.0;
    roots.position_min = 0.0;
    roots.position_max = 6.0;
    roots.pitch = 122.0;
    roots.gravity = 32.0;
    roots.crinkliness = 20.0;
    roots.bark_color = [0.42, 0.38, 0.33];
    roots.texture = bark;

    p.branches = vec![limbs, roots];

    let inner_sage = LeafGenerator {
        name: "1) Silvery-Sage Olive Crown".into(),
        count: 260,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 32.0,
        width: 26.0,
        bend: 20.0,
        fold: 14.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 22.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.50, 0.58, 0.44],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_silver = inner_sage.clone();
    outer_silver.name = "2) Airy Silver-Leaf Tips".into();
    outer_silver.seed = 79;
    outer_silver.attachment = AttachmentTarget::Branchlet;
    outer_silver.attachment_layer = 0;
    outer_silver.count = 200;
    outer_silver.length = 26.0;
    outer_silver.width = 22.0;
    outer_silver.color_tint = [0.58, 0.66, 0.52];
    outer_silver.texture = leaf;

    p.leaves = vec![inner_sage, outer_silver];
    p.macro_env.leaf_normal_transfer = 0.66;
    p.macro_env.collar_weld = 0.72;
    p
}

/// 8. Compact fruiting Citrus limon (3.2m tall, 18 hanging 3D lemons).
pub fn preset_lemon_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Lemon Tree".into();
    p.general.global_tree_scale = 320.0;
    p.general.seed = 353;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/citrus_glossy");
    let petal = proc_tex_set("proc://flower/petal_soft");

    p.trunks[0] = TrunkGenerator {
        name: "1) Citrus Trunk".into(),
        sides: 14,
        segments: 16,
        length: 84.0,
        radius: 28.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 8.0,
        bend_min: -8.0,
        bend_max: 10.0,
        base_flare: 28.0,
        flare_radius: 44.0,
        split_count: 3,
        split_min: 34.0,
        split_max: 56.0,
        split_angle: 42.0,
        split_length_min: 62.0,
        split_length_max: 82.0,
        split_radius: 64.0,
        bark_color: [0.42, 0.38, 0.31],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Fruiting Citrus Limbs".into(),
        count: 18,
        sides: 7,
        segments: 10,
        branchlet_count: 3,
        branchlet_sides: 4,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 38.0,
        length: 56.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.5, 1.0], [0.85, 0.68], [1.0, 0.34]]),
        radius: 56.0,
        position_min: 34.0,
        position_max: 96.0,
        pitch: 58.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 10.0,
        gravity: 12.0,
        seek_sun: 14.0,
        bark_color: [0.38, 0.36, 0.28],
        texture: bark,
        ..BranchGenerator::default()
    };

    let foliage = LeafGenerator {
        name: "1) Glossy Lemon Foliage".into(),
        count: 230,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 28.0,
        width: 24.0,
        bend: 20.0,
        fold: 16.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 20.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.44, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_foliage = foliage.clone();
    outer_foliage.name = "2) Outer Citrus Shoots".into();
    outer_foliage.seed = 47;
    outer_foliage.attachment = AttachmentTarget::Branchlet;
    outer_foliage.attachment_layer = 0;
    outer_foliage.count = 150;
    outer_foliage.length = 24.0;
    outer_foliage.width = 20.0;
    outer_foliage.color_tint = [0.24, 0.50, 0.18];
    outer_foliage.texture = leaf;

    let mut blossoms = LeafGenerator::preset_flower(2);
    blossoms.name = "3) White Citrus Blossoms (3D)".into();
    blossoms.attachment = AttachmentTarget::Branch;
    blossoms.attachment_layer = 0;
    blossoms.count = 28;
    blossoms.length = 4.4;
    blossoms.width = 4.4;
    blossoms.position_min = 52.0;
    blossoms.position_max = 100.0;
    blossoms.color_set_name = String::new();
    blossoms.color_tint = [0.99, 0.98, 0.94];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.96, 0.80, 0.20];
    blossoms.texture = petal;

    p.leaves = vec![foliage, outer_foliage, blossoms];

    let mut lemons = MeshGenerator::default();
    lemons.name = "1) Hanging Lemons (3D)".into();
    lemons.attachment = AttachmentTarget::Branch;
    lemons.primitive = PrimitiveType::Citrus;
    lemons.count = 18;
    lemons.scale = 160.0;
    lemons.size_xyz = [22.0, 28.0, 22.0];
    lemons.position_min = 36.0;
    lemons.position_max = 96.0;
    lemons.tint_color = [0.97, 0.86, 0.14];
    p.meshes = vec![lemons];

    p.macro_env.leaf_normal_transfer = 0.62;
    p.macro_env.collar_weld = 0.58;
    p
}

/// 9. Valencia Citrus sinensis (3.6m tall, 22 vivid 3D oranges).
pub fn preset_orange_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Orange Tree".into();
    p.general.global_tree_scale = 360.0;
    p.general.seed = 359;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/citrus_glossy");
    let petal = proc_tex_set("proc://flower/petal_soft");

    p.trunks[0] = TrunkGenerator {
        name: "1) Orange Tree Trunk".into(),
        sides: 14,
        segments: 16,
        length: 86.0,
        radius: 30.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 7.0,
        bend_min: -6.0,
        bend_max: 8.0,
        base_flare: 30.0,
        flare_radius: 48.0,
        split_count: 3,
        split_min: 34.0,
        split_max: 56.0,
        split_angle: 40.0,
        split_length_min: 62.0,
        split_length_max: 82.0,
        split_radius: 66.0,
        bark_color: [0.40, 0.35, 0.28],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Rounded Crown Limbs".into(),
        count: 20,
        sides: 7,
        segments: 10,
        branchlet_count: 3,
        branchlet_sides: 4,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 36.0,
        length: 54.0,
        length_curve: Curve::new(vec![[0.0, 0.92], [0.45, 1.0], [0.85, 0.66], [1.0, 0.30]]),
        radius: 56.0,
        position_min: 34.0,
        position_max: 96.0,
        pitch: 58.0,
        pitch_curve: Curve::linear(1.0, 0.54),
        yaw_increment: 137.5,
        crinkliness: 9.0,
        gravity: 10.0,
        seek_sun: 14.0,
        bark_color: [0.38, 0.34, 0.27],
        texture: bark,
        ..BranchGenerator::default()
    };

    let foliage = LeafGenerator {
        name: "1) Dense Glossy Citrus Crown".into(),
        count: 250,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 28.0,
        width: 24.0,
        bend: 20.0,
        fold: 16.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.42, 0.15],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_foliage = foliage.clone();
    outer_foliage.name = "2) Outer Valencia Shoots".into();
    outer_foliage.seed = 61;
    outer_foliage.attachment = AttachmentTarget::Branchlet;
    outer_foliage.attachment_layer = 0;
    outer_foliage.count = 170;
    outer_foliage.length = 24.0;
    outer_foliage.width = 21.0;
    outer_foliage.color_tint = [0.21, 0.48, 0.17];
    outer_foliage.texture = leaf;

    let mut blossoms = LeafGenerator::preset_flower(2);
    blossoms.name = "3) Orange Blossoms (3D)".into();
    blossoms.attachment = AttachmentTarget::Branch;
    blossoms.attachment_layer = 0;
    blossoms.count = 18;
    blossoms.length = 3.8;
    blossoms.width = 3.8;
    blossoms.position_min = 60.0;
    blossoms.position_max = 100.0;
    blossoms.color_set_name = String::new();
    blossoms.color_tint = [0.99, 0.98, 0.95];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.96, 0.80, 0.22];
    blossoms.texture = petal;

    p.leaves = vec![foliage, outer_foliage, blossoms];

    let mut oranges = MeshGenerator::default();
    oranges.name = "1) Valencia Oranges (3D)".into();
    oranges.attachment = AttachmentTarget::Branch;
    oranges.primitive = PrimitiveType::Citrus;
    oranges.count = 22;
    oranges.scale = 152.0;
    oranges.size_xyz = [26.0, 25.0, 26.0];
    oranges.position_min = 34.0;
    oranges.position_max = 96.0;
    oranges.tint_color = [0.96, 0.48, 0.06];
    p.meshes = vec![oranges];

    p.macro_env.leaf_normal_transfer = 0.65;
    p.macro_env.collar_weld = 0.58;
    p
}

/// 10. Spreading Ficus carica (4.5m tall, 16 hanging 3D purple figs).
pub fn preset_fig_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Fig Tree".into();
    p.general.global_tree_scale = 450.0;
    p.general.seed = 367;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/fig_palmate");

    p.trunks[0] = TrunkGenerator {
        name: "1) Pale Multi-Stem Fig Trunks".into(),
        count: 3,
        sides: 14,
        segments: 16,
        length: 80.0,
        radius: 26.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 10.0,
        bend_min: -20.0,
        bend_max: 20.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 26.0,
        base_flare: 34.0,
        flare_radius: 52.0,
        split_count: 2,
        split_min: 40.0,
        split_max: 66.0,
        split_angle: 44.0,
        split_length_min: 60.0,
        split_length_max: 80.0,
        split_radius: 66.0,
        bark_color: [0.62, 0.60, 0.56],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Wide Spreading Limbs".into(),
        count: 18,
        sides: 8,
        segments: 10,
        branchlet_count: 2,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 38.0,
        length: 58.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.5, 1.0], [0.85, 0.68], [1.0, 0.36]]),
        radius: 58.0,
        position_min: 30.0,
        position_max: 96.0,
        pitch: 64.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 12.0,
        gravity: 14.0,
        seek_sun: 12.0,
        bark_color: [0.58, 0.56, 0.52],
        texture: bark,
        ..BranchGenerator::default()
    };

    let big_leaves = LeafGenerator {
        name: "1) 5-Lobed Palmate Fig Canopy".into(),
        count: 190,
        sides: 2,
        segments: 3,
        back_faces: BackFaceMode::DoubleSided,
        length: 42.0,
        width: 40.0,
        bend: 22.0,
        fold: 18.0,
        prune_overlap: 20.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 22.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.44, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut tip_leaves = big_leaves.clone();
    tip_leaves.name = "2) Outer Lobed Fig Leaves".into();
    tip_leaves.seed = 71;
    tip_leaves.attachment = AttachmentTarget::Branchlet;
    tip_leaves.attachment_layer = 0;
    tip_leaves.count = 100;
    tip_leaves.length = 34.0;
    tip_leaves.width = 32.0;
    tip_leaves.color_tint = [0.26, 0.49, 0.18];
    tip_leaves.texture = leaf;

    p.leaves = vec![big_leaves, tip_leaves];

    let mut figs = MeshGenerator::default();
    figs.name = "1) Purple Figs (3D)".into();
    figs.attachment = AttachmentTarget::Branch;
    figs.primitive = PrimitiveType::Fig;
    figs.count = 16;
    figs.scale = 114.0;
    figs.size_xyz = [24.0, 29.0, 24.0];
    figs.position_min = 34.0;
    figs.position_max = 94.0;
    figs.tint_color = [0.34, 0.14, 0.36];
    p.meshes = vec![figs];

    p.macro_env.leaf_normal_transfer = 0.58;
    p.macro_env.collar_weld = 0.62;
    p
}

/// 11. Punica granatum (3.5m tall, scarlet blooms + 16 crowned 3D pomegranates).
pub fn preset_pomegranate_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Pomegranate Tree".into();
    p.general.global_tree_scale = 350.0;
    p.general.seed = 373;

    let bark = proc_tex_set("proc://bark/olive_gnarled");
    let leaf = proc_tex_set("proc://leaf/citrus_glossy");
    let petal = proc_tex_set("proc://flower/petal_soft");

    p.trunks[0] = TrunkGenerator {
        name: "1) Multi-Stem Arching Trunks".into(),
        count: 4,
        sides: 10,
        segments: 15,
        length: 84.0,
        radius: 16.0,
        radius_curve: Curve::linear(1.0, 0.24),
        crinkliness: 12.0,
        bend_min: -26.0,
        bend_max: 26.0,
        turn_min: -18.0,
        turn_max: 18.0,
        position_randomize: 34.0,
        base_flare: 18.0,
        flare_radius: 34.0,
        bark_color: [0.44, 0.38, 0.32],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Slender Arching Branches".into(),
        count: 22,
        sides: 6,
        segments: 10,
        branchlet_count: 3,
        branchlet_sides: 4,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 46.0,
        branchlet_pitch: 36.0,
        length: 54.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.45, 1.0], [0.85, 0.66], [1.0, 0.32]]),
        radius: 50.0,
        position_min: 24.0,
        position_max: 96.0,
        pitch: 54.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 11.0,
        gravity: 22.0,
        seek_sun: 14.0,
        bark_color: [0.42, 0.36, 0.30],
        texture: bark,
        ..BranchGenerator::default()
    };

    let narrow_leaves = LeafGenerator {
        name: "1) Glossy Narrow Foliage".into(),
        count: 240,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 26.0,
        width: 15.0,
        bend: 22.0,
        fold: 14.0,
        prune_overlap: 15.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.48, 0.17],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_leaves = narrow_leaves.clone();
    outer_leaves.name = "2) Bronze-Green Outer Shoots".into();
    outer_leaves.seed = 43;
    outer_leaves.attachment = AttachmentTarget::Branchlet;
    outer_leaves.attachment_layer = 0;
    outer_leaves.count = 130;
    outer_leaves.length = 22.0;
    outer_leaves.width = 13.0;
    outer_leaves.color_tint = [0.30, 0.50, 0.18];
    outer_leaves.texture = leaf;

    let mut blooms = LeafGenerator::preset_flower(2);
    blooms.name = "3) Scarlet Pomegranate Blooms (3D)".into();
    blooms.attachment = AttachmentTarget::Branch;
    blooms.attachment_layer = 0;
    blooms.count = 26;
    blooms.length = 5.6;
    blooms.width = 5.6;
    blooms.position_min = 56.0;
    blooms.position_max = 100.0;
    blooms.color_set_name = String::new();
    blooms.color_tint = [0.92, 0.18, 0.08];
    blooms.flower_style = FlowerStyle::Rose;
    blooms.flower_petals = 6;
    blooms.flower_core_color = [0.98, 0.78, 0.16];
    blooms.texture = petal;

    p.leaves = vec![narrow_leaves, outer_leaves, blooms];

    let mut fruits = MeshGenerator::default();
    fruits.name = "1) Crowned Pomegranates (3D)".into();
    fruits.attachment = AttachmentTarget::Branch;
    fruits.primitive = PrimitiveType::Pomegranate;
    fruits.count = 16;
    fruits.scale = 160.0;
    fruits.size_xyz = [26.0, 26.0, 26.0];
    fruits.position_min = 40.0;
    fruits.position_max = 96.0;
    fruits.tint_color = [0.80, 0.14, 0.16];
    p.meshes = vec![fruits];

    p.macro_env.leaf_normal_transfer = 0.60;
    p.macro_env.collar_weld = 0.55;
    p
}

/// 12. Prunus persica peach blossom in peak spring bloom (4.8m tall).
pub fn preset_peach_blossom() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Peach Blossom".into();
    p.general.global_tree_scale = 480.0;
    p.general.seed = 379;

    let bark = proc_tex_set("proc://bark/sakura_lenticel");
    let blossom_cloud = proc_tex_set("proc://leaf/sakura_blossom");
    let petal = proc_tex_set("proc://flower/petal_soft");

    p.trunks[0] = TrunkGenerator {
        name: "1) Dark Lenticel Peach Trunk".into(),
        sides: 16,
        segments: 18,
        length: 86.0,
        radius: 32.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 11.0,
        bend_min: -14.0,
        bend_max: 18.0,
        turn_min: -10.0,
        turn_max: 10.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        split_count: 3,
        split_min: 32.0,
        split_max: 56.0,
        split_angle: 44.0,
        split_length_min: 62.0,
        split_length_max: 84.0,
        split_radius: 68.0,
        bark_color: [0.30, 0.20, 0.18],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Spreading Orchard Branches".into(),
        count: 18,
        sides: 8,
        segments: 12,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 38.0,
        length: 62.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.45, 1.0], [0.82, 0.68], [1.0, 0.34]]),
        radius: 56.0,
        position_min: 32.0,
        position_max: 96.0,
        pitch: 58.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 12.0,
        gravity: 16.0,
        seek_sun: 12.0,
        bark_color: [0.32, 0.21, 0.19],
        texture: bark,
        ..BranchGenerator::default()
    };

    let cloud_cards = LeafGenerator {
        name: "1) Peach Blossom Clouds".into(),
        count: 240,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 32.0,
        bend: 18.0,
        fold: 16.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 22.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.98, 0.64, 0.78],
        texture: blossom_cloud,
        ..LeafGenerator::default()
    };

    let mut rose_blooms = LeafGenerator::preset_flower(1);
    rose_blooms.name = "2) Magenta Peach Roses (3D)".into();
    rose_blooms.attachment = AttachmentTarget::Branch;
    rose_blooms.attachment_layer = 0;
    rose_blooms.count = 95;
    rose_blooms.length = 5.4;
    rose_blooms.width = 5.4;
    rose_blooms.position_min = 34.0;
    rose_blooms.position_max = 100.0;
    rose_blooms.color_set_name = String::new();
    rose_blooms.color_tint = [0.94, 0.24, 0.56];
    rose_blooms.flower_style = FlowerStyle::Rose;
    rose_blooms.flower_petals = 5;
    rose_blooms.flower_core_color = [0.98, 0.80, 0.26];
    rose_blooms.texture = petal.clone();

    let mut open_blooms = LeafGenerator::preset_flower(2);
    open_blooms.name = "3) Open 5-Petal Blossoms (3D)".into();
    open_blooms.seed = 97;
    open_blooms.attachment = AttachmentTarget::Branchlet;
    open_blooms.attachment_layer = 0;
    open_blooms.count = 85;
    open_blooms.length = 5.0;
    open_blooms.width = 5.0;
    open_blooms.position_min = 42.0;
    open_blooms.position_max = 100.0;
    open_blooms.color_set_name = String::new();
    open_blooms.color_tint = [0.96, 0.40, 0.66];
    open_blooms.flower_style = FlowerStyle::Poppy;
    open_blooms.flower_petals = 5;
    open_blooms.flower_core_color = [0.96, 0.76, 0.22];
    open_blooms.texture = petal;

    p.leaves = vec![cloud_cards, rose_blooms, open_blooms];
    p.macro_env.leaf_normal_transfer = 0.64;
    p.macro_env.collar_weld = 0.60;
    p
}

/// 13. Fruiting Prunus avium sweet cherry tree (6.2m tall, 24 hanging 3D cherry pairs).
pub fn preset_cherry_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cherry Tree".into();
    p.general.global_tree_scale = 620.0;
    p.general.seed = 383;

    let bark = proc_tex_set("proc://bark/sakura_lenticel");
    let leaf = proc_tex_set("proc://leaf/birch_leaves");

    p.trunks[0] = TrunkGenerator {
        name: "1) Glossy Chestnut Trunk".into(),
        sides: 16,
        segments: 18,
        length: 94.0,
        radius: 32.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 7.0,
        bend_min: -8.0,
        bend_max: 10.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        split_count: 3,
        split_min: 38.0,
        split_max: 62.0,
        split_angle: 40.0,
        split_length_min: 64.0,
        split_length_max: 84.0,
        split_radius: 66.0,
        bark_color: [0.36, 0.20, 0.16],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Fruiting Cherry Limbs".into(),
        count: 20,
        sides: 8,
        segments: 11,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 36.0,
        length: 58.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.45, 1.0], [0.85, 0.66], [1.0, 0.32]]),
        radius: 56.0,
        position_min: 36.0,
        position_max: 96.0,
        pitch: 56.0,
        pitch_curve: Curve::linear(1.0, 0.54),
        yaw_increment: 137.5,
        crinkliness: 9.0,
        gravity: 12.0,
        seek_sun: 14.0,
        bark_color: [0.34, 0.20, 0.16],
        texture: bark,
        ..BranchGenerator::default()
    };

    let canopy = LeafGenerator {
        name: "1) Deep Green Serrated Canopy".into(),
        count: 280,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 32.0,
        width: 26.0,
        bend: 22.0,
        fold: 16.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 20.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.42, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer = canopy.clone();
    outer.name = "2) Outer Cherry Foliage".into();
    outer.seed = 67;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 180;
    outer.length = 26.0;
    outer.width = 22.0;
    outer.color_tint = [0.22, 0.47, 0.18];
    outer.texture = leaf;

    p.leaves = vec![canopy, outer];

    let mut cherries = MeshGenerator::default();
    cherries.name = "1) Glossy Red Cherry Pairs (3D)".into();
    cherries.attachment = AttachmentTarget::Branch;
    cherries.primitive = PrimitiveType::CherryPair;
    cherries.count = 24;
    cherries.scale = 108.0;
    cherries.size_xyz = [25.0, 26.0, 25.0];
    cherries.position_min = 34.0;
    cherries.position_max = 96.0;
    cherries.tint_color = [0.76, 0.06, 0.10];
    p.meshes = vec![cherries];

    p.macro_env.leaf_normal_transfer = 0.64;
    p.macro_env.collar_weld = 0.60;
    p
}

/// 14. Broad Juglans regia walnut tree (11.0m tall).
pub fn preset_walnut_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Walnut Tree".into();
    p.general.global_tree_scale = 1100.0;
    p.general.seed = 389;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let leaf = proc_tex_set("proc://leaf/wisteria_pinnate");

    p.trunks[0] = TrunkGenerator {
        name: "1) Stout Furrowed Grey Trunk".into(),
        sides: 16,
        segments: 20,
        length: 96.0,
        radius: 44.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 8.0,
        bend_min: -6.0,
        bend_max: 8.0,
        base_flare: 48.0,
        flare_sides: 6,
        flare_radius: 72.0,
        split_count: 3,
        split_min: 38.0,
        split_max: 60.0,
        split_angle: 44.0,
        split_length_min: 66.0,
        split_length_max: 86.0,
        split_radius: 68.0,
        bark_color: [0.40, 0.38, 0.35],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let limbs = BranchGenerator {
        name: "1) Wide Majestic Limbs".into(),
        count: 18,
        sides: 8,
        segments: 13,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 38.0,
        length: 70.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.45, 1.0], [0.85, 0.66], [1.0, 0.34]]),
        radius: 66.0,
        position_min: 38.0,
        position_max: 96.0,
        pitch: 60.0,
        pitch_curve: Curve::linear(1.0, 0.52),
        yaw_increment: 137.5,
        crinkliness: 14.0,
        gravity: 10.0,
        seek_sun: 14.0,
        bark_color: [0.38, 0.36, 0.33],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut roots = BranchGenerator::preset_roots(1);
    roots.name = "2) Spreading Walnut Roots".into();
    roots.count = 6;
    roots.length = 18.0;
    roots.radius = 58.0;
    roots.position_min = 0.0;
    roots.position_max = 4.0;
    roots.pitch = 122.0;
    roots.gravity = 28.0;
    roots.bark_color = [0.36, 0.34, 0.31];
    roots.texture = bark;

    p.branches = vec![limbs, roots];

    let inner = LeafGenerator {
        name: "1) Lush Pinnate Walnut Crown".into(),
        count: 290,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 38.0,
        width: 34.0,
        bend: 20.0,
        fold: 16.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 20.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.42, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer = inner.clone();
    outer.name = "2) Sunlit Outer Pinnate Sprays".into();
    outer.seed = 83;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 230;
    outer.length = 32.0;
    outer.width = 28.0;
    outer.color_tint = [0.27, 0.48, 0.18];
    outer.texture = leaf;

    p.leaves = vec![inner, outer];
    p.macro_env.leaf_normal_transfer = 0.68;
    p.macro_env.collar_weld = 0.65;
    p
}

/// 15. Majestic Fagus sylvatica European beech (13.0m tall).
pub fn preset_european_beech() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "European Beech".into();
    p.general.global_tree_scale = 1300.0;
    p.general.seed = 397;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/birch_leaves");

    p.trunks[0] = TrunkGenerator {
        name: "1) Smooth Silver Beech Column".into(),
        sides: 18,
        segments: 22,
        length: 100.0,
        radius: 38.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.14, 0.78],
            [0.52, 0.56],
            [0.86, 0.24],
            [1.0, 0.08],
        ]),
        crinkliness: 4.0,
        bend_min: -4.0,
        bend_max: 5.0,
        turn_min: -3.0,
        turn_max: 3.0,
        base_flare: 54.0,
        flare_sides: 6,
        flare_radius: 76.0,
        split_count: 2,
        split_min: 50.0,
        split_max: 72.0,
        split_angle: 30.0,
        split_length_min: 62.0,
        split_length_max: 82.0,
        split_radius: 64.0,
        bark_color: [0.56, 0.55, 0.53],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let tiered = BranchGenerator {
        name: "1) Horizontal Tiered Limbs".into(),
        count: 24,
        sides: 8,
        segments: 12,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 46.0,
        length: 56.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.40, 1.0], [0.80, 0.64], [1.0, 0.26]]),
        radius: 56.0,
        position_mode: PositionMode::Step,
        position_min: 30.0,
        position_max: 96.0,
        pitch: 72.0,
        pitch_curve: Curve::linear(1.0, 0.60),
        yaw_increment: 137.5,
        crinkliness: 7.0,
        gravity: 10.0,
        seek_sun: 8.0,
        bark_color: [0.54, 0.53, 0.50],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut roots = BranchGenerator::preset_roots(1);
    roots.name = "2) Elephant-Skin Roots".into();
    roots.count = 6;
    roots.length = 18.0;
    roots.radius = 58.0;
    roots.position_min = 0.0;
    roots.position_max = 5.0;
    roots.pitch = 122.0;
    roots.gravity = 26.0;
    roots.bark_color = [0.52, 0.51, 0.49];
    roots.texture = bark;

    p.branches = vec![tiered, roots];

    let emerald_inner = LeafGenerator {
        name: "1) Deep Beech Emerald Canopy".into(),
        count: 300,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 28.0,
        bend: 16.0,
        fold: 14.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.42, 0.17],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut copper_outer = emerald_inner.clone();
    copper_outer.name = "2) Copper-Emerald Outer Tiers".into();
    copper_outer.seed = 59;
    copper_outer.attachment = AttachmentTarget::Branchlet;
    copper_outer.attachment_layer = 0;
    copper_outer.count = 240;
    copper_outer.length = 28.0;
    copper_outer.width = 24.0;
    copper_outer.color_tint = [0.38, 0.42, 0.18];
    copper_outer.texture = leaf;

    p.leaves = vec![emerald_inner, copper_outer];
    p.macro_env.leaf_normal_transfer = 0.70;
    p.macro_env.collar_weld = 0.68;
    p
}

/// 16. Aesculus hippocastanum horse chestnut (11.5m tall, upright creamy-white panicles).
pub fn preset_horse_chestnut() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Horse Chestnut".into();
    p.general.global_tree_scale = 1150.0;
    p.general.seed = 401;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let leaf = proc_tex_set("proc://leaf/fig_palmate");

    p.trunks[0] = TrunkGenerator {
        name: "1) Fissured Chestnut Trunk".into(),
        sides: 16,
        segments: 20,
        length: 96.0,
        radius: 44.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 9.0,
        bend_min: -6.0,
        bend_max: 8.0,
        base_flare: 48.0,
        flare_sides: 6,
        flare_radius: 72.0,
        split_count: 3,
        split_min: 36.0,
        split_max: 60.0,
        split_angle: 40.0,
        split_length_min: 66.0,
        split_length_max: 86.0,
        split_radius: 66.0,
        bark_color: [0.33, 0.29, 0.25],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    // Classic Aesculus dipping lower boughs with upturned candle-bearing tips
    p.branches[0] = BranchGenerator {
        name: "1) Broad Domed Chestnut Boughs".into(),
        count: 22,
        sides: 8,
        segments: 13,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 36.0,
        length: 62.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.42, 1.0], [0.82, 0.64], [1.0, 0.28]]),
        radius: 62.0,
        position_min: 32.0,
        position_max: 96.0,
        pitch: 66.0,
        pitch_curve: Curve::linear(1.0, 0.54),
        yaw_increment: 137.5,
        crinkliness: 11.0,
        gravity: 18.0,
        gravity_curve: Curve::new(vec![[0.0, 0.3], [0.5, 1.0], [1.0, 0.2]]),
        seek_sun: 24.0,
        seek_sun_curve: Curve::new(vec![[0.0, 0.0], [0.6, 0.3], [1.0, 1.0]]),
        bark_color: [0.32, 0.28, 0.24],
        texture: bark,
        ..BranchGenerator::default()
    };

    let palmate = LeafGenerator {
        name: "1) Palmate Chestnut Foliage".into(),
        count: 260,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 36.0,
        width: 34.0,
        bend: 22.0,
        fold: 16.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 20.0,
        position_max: 98.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.42, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_palmate = palmate.clone();
    outer_palmate.name = "2) Outer Palmate Canopy".into();
    outer_palmate.seed = 41;
    outer_palmate.attachment = AttachmentTarget::Branchlet;
    outer_palmate.attachment_layer = 0;
    outer_palmate.count = 180;
    outer_palmate.length = 30.0;
    outer_palmate.width = 28.0;
    outer_palmate.color_tint = [0.24, 0.47, 0.18];
    outer_palmate.texture = leaf;

    // Upright conical white Aesculus candle panicles perched above the domed foliage
    let mut candles = LeafGenerator::preset_flower(2);
    candles.name = "3) Creamy-White Flower Panicles (3D)".into();
    candles.attachment = AttachmentTarget::Branch;
    candles.attachment_layer = 0;
    candles.count = 75;
    candles.length = 4.6;
    candles.width = 3.2;
    candles.position_min = 52.0;
    candles.position_max = 100.0;
    candles.color_set_name = String::new();
    candles.color_tint = [0.98, 0.96, 0.90];
    candles.flower_style = FlowerStyle::LavenderSpike;
    candles.flower_petals = 8;
    candles.flower_core_color = [0.90, 0.48, 0.44];

    let mut outer_candles = candles.clone();
    outer_candles.name = "4) Crown Tip Candles (3D)".into();
    outer_candles.seed = 97;
    outer_candles.attachment = AttachmentTarget::Branchlet;
    outer_candles.attachment_layer = 0;
    outer_candles.count = 55;
    outer_candles.length = 4.2;
    outer_candles.width = 3.0;
    outer_candles.position_min = 64.0;
    outer_candles.position_max = 100.0;

    p.leaves = vec![palmate, outer_palmate, candles, outer_candles];
    p.macro_env.leaf_normal_transfer = 0.66;
    p.macro_env.collar_weld = 0.62;
    p
}

/// 17. Golden deciduous alpine Larix decidua (10.5m tall).
pub fn preset_larch_autumn() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Autumn Larch".into();
    p.general.global_tree_scale = 1050.0;
    p.general.seed = 409;

    let bark = proc_tex_set("proc://bark/pine_scaly");
    let needles = proc_tex_set("proc://leaf/spruce_needles");

    p.trunks[0] = TrunkGenerator {
        name: "1) Straight Scaly Larch Trunk".into(),
        sides: 14,
        segments: 22,
        length: 100.0,
        radius: 25.0,
        radius_curve: Curve::linear(1.0, 0.04),
        crinkliness: 2.5,
        bend_min: -2.0,
        bend_max: 2.0,
        turn_min: -2.0,
        turn_max: 2.0,
        base_flare: 30.0,
        flare_radius: 44.0,
        bark_color: [0.38, 0.29, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Drooping Tiered Larch Limbs".into(),
        count: 36,
        sides: 7,
        segments: 11,
        branchlet_count: 2,
        branchlet_sides: 4,
        branchlet_segments: 6,
        branchlet_length_scale: 40.0,
        branchlet_radius_scale: 46.0,
        branchlet_pitch: 44.0,
        length: 44.0,
        length_curve: Curve::spruce_length(),
        radius: 48.0,
        position_mode: PositionMode::Whorl,
        position_min: 18.0,
        position_max: 95.0,
        pitch: 78.0,
        pitch_curve: Curve::linear(1.0, 0.62),
        crinkliness: 4.0,
        gravity: 24.0,
        seek_sun: 12.0,
        seek_sun_curve: Curve::new(vec![[0.0, 0.0], [0.65, 0.2], [1.0, 1.0]]),
        bark_color: [0.36, 0.27, 0.20],
        texture: bark,
        ..BranchGenerator::default()
    };

    let amber_needles = LeafGenerator {
        name: "1) Amber-Gold Larch Needles".into(),
        count: 300,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 26.0,
        bend: 22.0,
        fold: 16.0,
        gravity: 26.0,
        prune_overlap: 14.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 16.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.92, 0.66, 0.14],
        texture: needles.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_gold = amber_needles.clone();
    outer_gold.name = "2) Glowing Golden Tips".into();
    outer_gold.seed = 53;
    outer_gold.attachment = AttachmentTarget::Branchlet;
    outer_gold.attachment_layer = 0;
    outer_gold.count = 160;
    outer_gold.length = 28.0;
    outer_gold.width = 22.0;
    outer_gold.color_tint = [0.96, 0.76, 0.18];
    outer_gold.texture = needles.clone();

    let mut spire_tip = amber_needles.clone();
    spire_tip.name = "3) Golden Spire Apex".into();
    spire_tip.seed = 89;
    spire_tip.attachment = AttachmentTarget::Trunk;
    spire_tip.count = 28;
    spire_tip.length = 22.0;
    spire_tip.width = 18.0;
    spire_tip.position_min = 84.0;
    spire_tip.position_max = 100.0;
    spire_tip.color_tint = [0.95, 0.72, 0.16];
    spire_tip.texture = needles;

    p.leaves = vec![amber_needles, outer_gold, spire_tip];
    p.macro_env.leaf_normal_transfer = 0.56;
    p.macro_env.collar_weld = 0.55;
    p
}

/// 18. Colorado Picea pungens blue spruce (9.5m tall, frosty silvery-cyan needles + hanging 3D cones).
pub fn preset_blue_spruce() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Blue Spruce".into();
    p.general.global_tree_scale = 950.0;
    p.general.seed = 419;

    let bark = proc_tex_set("proc://bark/pine_scaly");
    let needles = proc_tex_set("proc://leaf/blue_spruce_needles");

    p.trunks[0] = TrunkGenerator {
        name: "1) Blue Spruce Spire Trunk".into(),
        sides: 14,
        segments: 22,
        length: 100.0,
        radius: 24.0,
        radius_curve: Curve::linear(1.0, 0.03),
        crinkliness: 1.5,
        bend_min: -1.2,
        bend_max: 1.2,
        turn_min: -1.2,
        turn_max: 1.2,
        base_flare: 28.0,
        flare_radius: 42.0,
        bark_color: [0.36, 0.30, 0.28],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Dense Conical Whorls".into(),
        count: 44,
        sides: 7,
        segments: 10,
        branchlet_count: 2,
        branchlet_sides: 4,
        branchlet_segments: 5,
        branchlet_length_scale: 38.0,
        branchlet_radius_scale: 46.0,
        branchlet_pitch: 42.0,
        length: 42.0,
        length_curve: Curve::spruce_length(),
        radius: 50.0,
        position_mode: PositionMode::Whorl,
        position_min: 10.0,
        position_max: 96.0,
        pitch: 74.0,
        pitch_curve: Curve::linear(1.0, 0.58),
        crinkliness: 2.5,
        gravity: 10.0,
        seek_sun: 8.0,
        bark_color: [0.34, 0.28, 0.26],
        texture: bark,
        ..BranchGenerator::default()
    };

    let main_needles = LeafGenerator {
        name: "1) Frosty Blue Spruce Needles".into(),
        count: 320,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 34.0,
        width: 28.0,
        bend: 14.0,
        fold: 18.0,
        prune_overlap: 14.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 14.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.42, 0.64, 0.68],
        texture: needles.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_frost = main_needles.clone();
    outer_frost.name = "2) Silvery-Cyan Shoot Tips".into();
    outer_frost.seed = 47;
    outer_frost.attachment = AttachmentTarget::Branchlet;
    outer_frost.attachment_layer = 0;
    outer_frost.count = 160;
    outer_frost.length = 28.0;
    outer_frost.width = 24.0;
    outer_frost.color_tint = [0.48, 0.70, 0.74];
    outer_frost.texture = needles.clone();

    let mut crown_tip = main_needles.clone();
    crown_tip.name = "3) Leader Crown Tip".into();
    crown_tip.seed = 71;
    crown_tip.attachment = AttachmentTarget::Trunk;
    crown_tip.count = 26;
    crown_tip.length = 20.0;
    crown_tip.width = 16.0;
    crown_tip.position_min = 86.0;
    crown_tip.position_max = 100.0;
    crown_tip.texture = needles;

    p.leaves = vec![main_needles, outer_frost, crown_tip];

    let mut cones = MeshGenerator::default();
    cones.name = "1) Hanging Spruce Cones (3D)".into();
    cones.attachment = AttachmentTarget::Branch;
    cones.primitive = PrimitiveType::PineCone;
    cones.count = 26;
    cones.scale = 82.0;
    cones.size_xyz = [22.0, 30.0, 22.0];
    cones.position_min = 30.0;
    cones.position_max = 92.0;
    cones.tint_color = [0.56, 0.40, 0.24];
    p.meshes = vec![cones];

    p.macro_env.leaf_normal_transfer = 0.55;
    p.macro_env.collar_weld = 0.55;
    p
}

/// 19. Iconic ancient Cedrus libani cedar of Lebanon (12.0m tall, flat tabular needle tiers + upright cones).
pub fn preset_cedar_lebanon() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cedar of Lebanon".into();
    p.general.global_tree_scale = 1200.0;
    p.general.seed = 421;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let needles = proc_tex_set("proc://leaf/spruce_needles");

    p.trunks[0] = TrunkGenerator {
        name: "1) Massive Forked Cedar Trunk".into(),
        sides: 18,
        segments: 20,
        length: 96.0,
        radius: 52.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.18, 0.80],
            [0.55, 0.58],
            [0.86, 0.34],
            [1.0, 0.16],
        ]),
        radius_noise: 7.0,
        crinkliness: 9.0,
        bend_min: -6.0,
        bend_max: 8.0,
        base_flare: 60.0,
        flare_sides: 7,
        flare_radius: 84.0,
        split_count: 3,
        split_min: 38.0,
        split_max: 66.0,
        split_angle: 26.0,
        split_length_min: 68.0,
        split_length_max: 88.0,
        split_radius: 70.0,
        bark_color: [0.32, 0.27, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    // Dramatic horizontal flat tabular boughs characteristic of ancient Cedrus libani
    let tabular = BranchGenerator {
        name: "1) Flat Tabular Cedar Boughs".into(),
        count: 24,
        sides: 8,
        segments: 13,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 56.0,
        length: 68.0,
        length_curve: Curve::new(vec![[0.0, 1.0], [0.45, 0.92], [0.85, 0.76], [1.0, 0.56]]),
        radius: 64.0,
        position_mode: PositionMode::Whorl,
        position_min: 34.0,
        position_max: 98.0,
        pitch: 88.0,
        pitch_curve: Curve::constant(1.0),
        crinkliness: 8.0,
        gravity: 4.0,
        seek_sun: 2.0,
        bark_color: [0.31, 0.26, 0.21],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut roots = BranchGenerator::preset_roots(1);
    roots.name = "2) Ancient Cedar Roots".into();
    roots.count = 6;
    roots.length = 20.0;
    roots.radius = 60.0;
    roots.position_min = 0.0;
    roots.position_max = 5.0;
    roots.pitch = 122.0;
    roots.gravity = 28.0;
    roots.bark_color = [0.30, 0.25, 0.20];
    roots.texture = bark;

    p.branches = vec![tabular, roots];

    let inner_pads = LeafGenerator {
        name: "1) Tabular Cedar Needle Clouds".into(),
        count: 300,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 36.0,
        width: 34.0,
        bend: 8.0,
        fold: 10.0,
        gravity: 0.0,
        seek_sun: 8.0,
        pitch: 82.0,
        pitch_variance: 12.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 22.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.36, 0.24],
        texture: needles.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_pads = inner_pads.clone();
    outer_pads.name = "2) Outer Cloud Tier Needles".into();
    outer_pads.seed = 67;
    outer_pads.attachment = AttachmentTarget::Branchlet;
    outer_pads.attachment_layer = 0;
    outer_pads.count = 240;
    outer_pads.length = 32.0;
    outer_pads.width = 30.0;
    outer_pads.color_tint = [0.22, 0.42, 0.28];
    outer_pads.texture = needles;

    p.leaves = vec![inner_pads, outer_pads];

    // Attach to Branchlet (strictly canopy tiers, never ground roots) + lift atop flat boughs
    let mut cones = MeshGenerator::default();
    cones.name = "1) Upright Cedar Cones (3D)".into();
    cones.attachment = AttachmentTarget::Branchlet;
    cones.primitive = PrimitiveType::PineCone;
    cones.count = 22;
    cones.scale = 76.0;
    cones.size_xyz = [24.0, 30.0, 24.0];
    cones.position_min = 24.0;
    cones.position_max = 92.0;
    cones.offset_xyz = [0.0, 2.2, 0.0];
    cones.tint_color = [0.48, 0.42, 0.30];
    p.meshes = vec![cones];

    p.macro_env.leaf_normal_transfer = 0.68;
    p.macro_env.collar_weld = 0.66;
    p
}

/// 20. Australian Eucalyptus regnans (14.0m tall, cream-ochre shedding bark & pendulous silvery-blue sickle leaves).
pub fn preset_eucalyptus() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Eucalyptus".into();
    p.general.global_tree_scale = 1400.0;
    p.general.seed = 431;

    let bark = proc_tex_set("proc://bark/eucalyptus_peeling");
    let leaf = proc_tex_set("proc://leaf/eucalyptus_sickle");

    p.trunks[0] = TrunkGenerator {
        name: "1) Shedding Gum Trunk".into(),
        sides: 16,
        segments: 24,
        length: 100.0,
        radius: 28.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.14, 0.74],
            [0.55, 0.50],
            [0.88, 0.22],
            [1.0, 0.08],
        ]),
        crinkliness: 6.0,
        bend_min: -10.0,
        bend_max: 14.0,
        turn_min: -10.0,
        turn_max: 10.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        split_count: 2,
        split_min: 56.0,
        split_max: 74.0,
        split_angle: 30.0,
        split_length_min: 60.0,
        split_length_max: 80.0,
        split_radius: 62.0,
        bark_color: [0.78, 0.68, 0.54],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Open High Crown Limbs".into(),
        count: 16,
        sides: 8,
        segments: 12,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 38.0,
        length: 48.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.5, 1.0], [0.85, 0.68], [1.0, 0.34]]),
        radius: 52.0,
        position_min: 54.0,
        position_max: 98.0,
        pitch: 48.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 12.0,
        gravity: 14.0,
        seek_sun: 14.0,
        bark_color: [0.74, 0.65, 0.52],
        texture: bark,
        ..BranchGenerator::default()
    };

    let pendulous = LeafGenerator {
        name: "1) Pendulous Silvery-Blue Sickles".into(),
        count: 240,
        sides: 1,
        segments: 3,
        back_faces: BackFaceMode::CrossQuad,
        length: 38.0,
        width: 24.0,
        bend: 34.0,
        fold: 14.0,
        gravity: 58.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 24.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.38, 0.56, 0.52],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer = pendulous.clone();
    outer.name = "2) Drooping Blue-Gum Sprays".into();
    outer.seed = 73;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 180;
    outer.length = 34.0;
    outer.width = 21.0;
    outer.gravity = 66.0;
    outer.color_tint = [0.44, 0.62, 0.56];
    outer.texture = leaf;

    p.leaves = vec![pendulous, outer];
    p.macro_env.leaf_normal_transfer = 0.58;
    p.macro_env.collar_weld = 0.55;
    p
}

// =============================================================================
// PART 2: 12 TROPICAL TREES, PALMS & ARCHITECTURAL EXOTICS
// =============================================================================

/// 21. Sweeping coastal Cocos nucifera (9.5m tall, 14 arching fronds + tight coconut cluster under crown).
pub fn preset_coconut_palm() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Coconut Palm".into();
    p.general.global_tree_scale = 950.0;
    p.general.seed = 433;

    let bark = proc_tex_set("proc://bark/palm_ringed");
    let frond_tex = proc_tex_set("proc://leaf/palm_frond");

    p.trunks[0] = TrunkGenerator {
        name: "1) Curved Ringed Palm Trunk".into(),
        sides: 14,
        segments: 24,
        length: 100.0,
        radius: 18.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.14, 0.74],
            [0.58, 0.56],
            [1.0, 0.44],
        ]),
        bellow: 10.0,
        bellow_freq: 24.0,
        crinkliness: 2.0,
        bend_min: 24.0,
        bend_max: 32.0,
        bend_curve: Curve::new(vec![[0.0, 1.0], [0.55, 0.65], [1.0, 0.10]]),
        turn_min: -5.0,
        turn_max: 5.0,
        base_flare: 44.0,
        flare_sides: 5,
        flare_radius: 62.0,
        bark_color: [0.56, 0.49, 0.41],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    // Short woody coconut spadix stalks clustered tightly under the frond crown
    p.branches[0] = BranchGenerator {
        name: "1) Coconut Spadix Stalks".into(),
        count: 5,
        sides: 6,
        segments: 5,
        length: 6.5,
        length_mode: DistributionMode::Constant,
        radius: 22.0,
        position_mode: PositionMode::Step,
        position_min: 93.0,
        position_max: 96.0,
        pitch: 112.0,
        pitch_curve: Curve::constant(1.0),
        yaw_increment: 72.0,
        crinkliness: 4.0,
        gravity: 38.0,
        seek_sun: 0.0,
        bark_color: [0.46, 0.42, 0.22],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut fronds = LeafGenerator::preset_frond(0);
    fronds.name = "1) Arching Coconut Fronds".into();
    fronds.count = 14;
    fronds.sides = 2;
    fronds.segments = 8;
    fronds.length = 46.0;
    fronds.width = 16.0;
    fronds.bend = 58.0;
    fronds.fold = 26.0;
    fronds.gravity = 28.0;
    fronds.attachment = AttachmentTarget::Trunk;
    fronds.position_mode = PositionMode::Step;
    fronds.position_min = 95.0;
    fronds.position_max = 100.0;
    fronds.pitch = 48.0;
    fronds.pitch_variance = 34.0;
    fronds.color_set_name = String::new();
    fronds.color_tint = [0.26, 0.52, 0.18];
    fronds.texture = frond_tex.clone();

    let mut inner_spears = fronds.clone();
    inner_spears.name = "2) Emerging Crown Fronds".into();
    inner_spears.seed = 41;
    inner_spears.count = 5;
    inner_spears.length = 34.0;
    inner_spears.width = 12.0;
    inner_spears.bend = 28.0;
    inner_spears.gravity = 10.0;
    inner_spears.position_min = 98.0;
    inner_spears.position_max = 100.0;
    inner_spears.pitch = 20.0;
    inner_spears.pitch_variance = 12.0;
    inner_spears.color_tint = [0.34, 0.58, 0.20];
    inner_spears.texture = frond_tex;

    p.leaves = vec![fronds, inner_spears];

    let mut brown_coconuts = MeshGenerator::default();
    brown_coconuts.name = "1) Ripe Brown Coconuts (3D)".into();
    brown_coconuts.attachment = AttachmentTarget::Branch;
    brown_coconuts.primitive = PrimitiveType::Sphere;
    brown_coconuts.primitive_sides = 10;
    brown_coconuts.primitive_segments = 8;
    brown_coconuts.count = 6;
    brown_coconuts.position_min = 55.0;
    brown_coconuts.position_max = 100.0;
    brown_coconuts.scale = 92.0;
    brown_coconuts.size_xyz = [24.0, 29.0, 24.0];
    brown_coconuts.tint_color = [0.40, 0.26, 0.14];
    brown_coconuts.texture = bark;

    let mut green_coconuts = MeshGenerator::default();
    green_coconuts.name = "2) Young Green Coconuts (3D)".into();
    green_coconuts.seed = 37;
    green_coconuts.attachment = AttachmentTarget::Branch;
    green_coconuts.primitive = PrimitiveType::Sphere;
    green_coconuts.primitive_sides = 10;
    green_coconuts.primitive_segments = 8;
    green_coconuts.count = 5;
    green_coconuts.position_min = 38.0;
    green_coconuts.position_max = 90.0;
    green_coconuts.scale = 86.0;
    green_coconuts.size_xyz = [24.0, 28.0, 24.0];
    green_coconuts.tint_color = [0.36, 0.50, 0.18];

    p.meshes = vec![brown_coconuts, green_coconuts];
    p
}

/// 22. Phoenix dactylifera date palm (10.0m tall, 22-frond silvery-green crown + hanging golden date clusters).
pub fn preset_date_palm() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Date Palm".into();
    p.general.global_tree_scale = 1000.0;
    p.general.seed = 439;

    let bark = proc_tex_set("proc://bark/palm_ringed");
    let frond_tex = proc_tex_set("proc://leaf/palm_frond");

    p.trunks[0] = TrunkGenerator {
        name: "1) Diamond-Scar Palm Trunk".into(),
        sides: 16,
        segments: 24,
        length: 100.0,
        radius: 30.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.18, 0.86],
            [0.82, 0.80],
            [1.0, 0.72],
        ]),
        bellow: 16.0,
        bellow_freq: 28.0,
        crinkliness: 2.0,
        bend_min: -6.0,
        bend_max: 8.0,
        base_flare: 30.0,
        flare_radius: 44.0,
        bark_color: [0.44, 0.35, 0.26],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    // Arching golden date panicle stalks with drooping branchlet fruit strands
    p.branches[0] = BranchGenerator {
        name: "1) Golden Date Panicle Stalks".into(),
        count: 6,
        sides: 6,
        segments: 8,
        branchlet_count: 5,
        branchlet_sides: 4,
        branchlet_segments: 6,
        branchlet_length_scale: 58.0,
        branchlet_radius_scale: 42.0,
        branchlet_pitch: 26.0,
        length: 13.0,
        length_mode: DistributionMode::Constant,
        radius: 18.0,
        position_mode: PositionMode::Step,
        position_min: 90.0,
        position_max: 95.0,
        pitch: 104.0,
        pitch_curve: Curve::constant(1.0),
        yaw_increment: 60.0,
        crinkliness: 6.0,
        gravity: 54.0,
        seek_sun: 0.0,
        bark_color: [0.78, 0.56, 0.16],
        texture: bark,
        ..BranchGenerator::default()
    };

    let mut fronds = LeafGenerator::preset_frond(0);
    fronds.name = "1) Silvery-Green Feather Crown".into();
    fronds.count = 22;
    fronds.sides = 2;
    fronds.segments = 8;
    fronds.length = 42.0;
    fronds.width = 14.0;
    fronds.bend = 44.0;
    fronds.fold = 24.0;
    fronds.gravity = 22.0;
    fronds.attachment = AttachmentTarget::Trunk;
    fronds.position_mode = PositionMode::Step;
    fronds.position_min = 93.0;
    fronds.position_max = 100.0;
    fronds.pitch = 54.0;
    fronds.pitch_variance = 36.0;
    fronds.color_set_name = String::new();
    fronds.color_tint = [0.34, 0.52, 0.36];
    fronds.texture = frond_tex.clone();

    let mut rising = fronds.clone();
    rising.name = "2) Inner Upright Feather Fronds".into();
    rising.seed = 59;
    rising.count = 8;
    rising.length = 30.0;
    rising.width = 11.0;
    rising.bend = 22.0;
    rising.gravity = 8.0;
    rising.position_min = 97.0;
    rising.position_max = 100.0;
    rising.pitch = 20.0;
    rising.pitch_variance = 14.0;
    rising.color_tint = [0.38, 0.56, 0.40];
    rising.texture = frond_tex;

    p.leaves = vec![fronds, rising];

    let mut dates = MeshGenerator::default();
    dates.name = "1) Hanging Golden Date Clusters (3D)".into();
    dates.attachment = AttachmentTarget::Branchlet;
    dates.primitive = PrimitiveType::Sphere;
    dates.primitive_sides = 7;
    dates.primitive_segments = 5;
    dates.count = 72;
    dates.position_min = 25.0;
    dates.position_max = 98.0;
    dates.scale = 36.0;
    dates.size_xyz = [18.0, 28.0, 18.0];
    dates.tint_color = [0.88, 0.56, 0.12];
    p.meshes = vec![dates];

    p
}

/// 23. Tropical Musa paradisiaca banana plant (3.4m tall, giant split paddle leaves + 3D BananaBunch).
pub fn preset_banana_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Banana Plant".into();
    p.general.global_tree_scale = 340.0;
    p.general.seed = 443;

    let culm_tex = proc_tex_set("proc://bark/bamboo_culm");
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let paddle_tex = proc_tex_set("proc://leaf/banana_paddle");

    p.trunks[0] = TrunkGenerator {
        name: "1) Green Banana Pseudostem".into(),
        sides: 14,
        segments: 14,
        length: 68.0,
        radius: 40.0,
        radius_curve: Curve::linear(1.0, 0.62),
        bellow: 6.0,
        bellow_freq: 8.0,
        crinkliness: 3.0,
        bend_min: -4.0,
        bend_max: 6.0,
        base_flare: 24.0,
        flare_radius: 40.0,
        bark_color: [0.30, 0.50, 0.20],
        texture: culm_tex,
        ..TrunkGenerator::default()
    };

    // Layer 0 FIRST so branch_spines[0] is deterministically the drooping fruit peduncle for BananaBunch!
    let fruit_stalk = BranchGenerator {
        name: "1) Drooping Fruiting Peduncle".into(),
        count: 1,
        sides: 7,
        segments: 9,
        length: 22.0,
        length_mode: DistributionMode::Constant,
        radius: 28.0,
        position_mode: PositionMode::Step,
        position_min: 90.0,
        position_max: 92.0,
        pitch: 112.0,
        pitch_curve: Curve::constant(1.0),
        yaw: 30.0,
        crinkliness: 4.0,
        gravity: 64.0,
        seek_sun: 0.0,
        bark_color: [0.34, 0.44, 0.18],
        texture: stem_tex.clone(),
        ..BranchGenerator::default()
    };

    // Layer 1 = stout radiating midrib petioles bearing the giant split banana paddle blades
    let petioles = BranchGenerator {
        name: "2) Arching Banana Petioles".into(),
        count: 11,
        sides: 6,
        segments: 7,
        length: 24.0,
        length_mode: DistributionMode::Constant,
        radius: 30.0,
        position_mode: PositionMode::Step,
        position_min: 76.0,
        position_max: 100.0,
        pitch: 66.0,
        pitch_curve: Curve::linear(1.0, 0.28),
        yaw_increment: 137.5,
        crinkliness: 3.0,
        gravity: 24.0,
        seek_sun: 12.0,
        bark_color: [0.28, 0.50, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.branches = vec![fruit_stalk, petioles];

    let mut paddles = LeafGenerator::preset_frond(0);
    paddles.name = "1) Ribbed Split Banana Leaves".into();
    paddles.count = 11;
    paddles.sides = 3;
    paddles.segments = 7;
    paddles.length = 68.0;
    paddles.width = 28.0;
    paddles.bend = 52.0;
    paddles.fold = 22.0;
    paddles.gravity = 26.0;
    paddles.back_faces = BackFaceMode::DoubleSided;
    paddles.attachment = AttachmentTarget::Branch;
    paddles.attachment_layer = 1;
    paddles.position_mode = PositionMode::Step;
    paddles.position_min = 82.0;
    paddles.position_max = 100.0;
    paddles.pitch = 22.0;
    paddles.pitch_variance = 16.0;
    paddles.color_set_name = String::new();
    paddles.color_tint = [0.24, 0.54, 0.18];
    paddles.texture = paddle_tex;
    p.leaves = vec![paddles];

    let mut bunch = MeshGenerator::default();
    bunch.name = "1) Hanging Banana Bunch (3D)".into();
    bunch.attachment = AttachmentTarget::Branch;
    bunch.primitive = PrimitiveType::BananaBunch;
    bunch.count = 1;
    bunch.position_mode = PositionMode::Step;
    bunch.position_min = 86.0;
    bunch.position_max = 98.0;
    bunch.scale = 280.0;
    bunch.size_xyz = [28.0, 38.0, 28.0];
    bunch.tint_color = [0.94, 0.80, 0.16];
    p.meshes = vec![bunch];

    p.macro_env.leaf_normal_transfer = 0.48;
    p
}

/// 24. Carica papaya (4.2m tall, straight scarred pale-green stem, palmate umbrella crown & trunk-hugging papayas).
pub fn preset_papaya_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Papaya Tree".into();
    p.general.global_tree_scale = 420.0;
    p.general.seed = 449;

    let bark = proc_tex_set("proc://bark/palm_ringed");
    let petiole_tex = proc_tex_set("proc://bark/vine_green");
    let leaf = proc_tex_set("proc://leaf/fig_palmate");

    p.trunks[0] = TrunkGenerator {
        name: "1) Scarred Pale-Green Papaya Stem".into(),
        sides: 14,
        segments: 18,
        length: 88.0,
        radius: 28.0,
        radius_curve: Curve::linear(1.0, 0.54),
        bellow: 10.0,
        bellow_freq: 16.0,
        crinkliness: 2.0,
        bend_min: -3.0,
        bend_max: 3.0,
        base_flare: 24.0,
        flare_radius: 40.0,
        bark_color: [0.54, 0.58, 0.42],
        texture: bark,
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Long Umbrella Petioles".into(),
        count: 18,
        sides: 6,
        segments: 8,
        length: 34.0,
        length_mode: DistributionMode::Constant,
        radius: 22.0,
        position_mode: PositionMode::Step,
        position_min: 82.0,
        position_max: 100.0,
        pitch: 75.0,
        pitch_curve: Curve::linear(1.0, 0.30),
        yaw_increment: 137.5,
        crinkliness: 3.0,
        gravity: 16.0,
        seek_sun: 10.0,
        bark_color: [0.36, 0.54, 0.22],
        texture: petiole_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Palmate Papaya Umbrella Leaves".into(),
        count: 18,
        sides: 2,
        segments: 3,
        back_faces: BackFaceMode::DoubleSided,
        length: 34.0,
        width: 34.0,
        bend: 24.0,
        fold: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_mode: PositionMode::Step,
        position_min: 90.0,
        position_max: 100.0,
        pitch: 46.0,
        pitch_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.50, 0.18],
        texture: leaf,
        ..LeafGenerator::default()
    };

    let mut golden_papayas = MeshGenerator::default();
    golden_papayas.name = "1) Ripe Golden Papayas (3D)".into();
    golden_papayas.attachment = AttachmentTarget::Trunk;
    golden_papayas.primitive = PrimitiveType::Citrus;
    golden_papayas.count = 10;
    golden_papayas.position_mode = PositionMode::Step;
    golden_papayas.position_min = 66.0;
    golden_papayas.position_max = 80.0;
    golden_papayas.scale = 138.0;
    golden_papayas.size_xyz = [22.0, 34.0, 22.0];
    golden_papayas.tint_color = [0.84, 0.68, 0.14];

    let mut green_papayas = golden_papayas.clone();
    green_papayas.name = "2) Young Green Papayas (3D)".into();
    green_papayas.seed = 43;
    green_papayas.count = 8;
    green_papayas.position_min = 78.0;
    green_papayas.position_max = 88.0;
    green_papayas.scale = 112.0;
    green_papayas.size_xyz = [22.0, 32.0, 22.0];
    green_papayas.tint_color = [0.44, 0.62, 0.18];

    p.meshes = vec![golden_papayas, green_papayas];
    p.macro_env.leaf_normal_transfer = 0.54;
    p
}

/// 25. Ancient Ficus benghalensis banyan tree (10.0m tall, wide horizontal boughs + hanging aerial prop roots).
pub fn preset_banyan_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Banyan Tree".into();
    p.general.global_tree_scale = 1000.0;
    p.general.seed = 457;

    let bark = proc_tex_set("proc://bark/mossy_ancient");
    let leaf = proc_tex_set("proc://leaf/tropical_canopy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Fluted Banyan Trunk".into(),
        sides: 18,
        segments: 20,
        length: 82.0,
        radius: 62.0,
        radius_curve: Curve::new(vec![
            [0.0, 1.0],
            [0.18, 0.84],
            [0.54, 0.64],
            [0.86, 0.38],
            [1.0, 0.18],
        ]),
        radius_noise: 10.0,
        crinkliness: 14.0,
        bend_min: -8.0,
        bend_max: 10.0,
        base_flare: 76.0,
        flare_sides: 8,
        flare_radius: 96.0,
        flare_amplitude: 40.0,
        flare_amplitude_freq: 8.0,
        split_count: 3,
        split_min: 32.0,
        split_max: 54.0,
        split_angle: 52.0,
        split_length_min: 66.0,
        split_length_max: 86.0,
        split_radius: 72.0,
        bark_color: [0.42, 0.36, 0.28],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let boughs = BranchGenerator {
        name: "1) Wide Horizontal Banyan Boughs".into(),
        count: 16,
        sides: 9,
        segments: 13,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 7,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 42.0,
        length: 84.0,
        length_curve: Curve::new(vec![[0.0, 1.0], [0.45, 0.94], [0.85, 0.70], [1.0, 0.42]]),
        radius: 66.0,
        position_min: 38.0,
        position_max: 94.0,
        pitch: 78.0,
        pitch_curve: Curve::linear(1.0, 0.62),
        yaw_increment: 137.5,
        crinkliness: 16.0,
        gravity: 12.0,
        seek_sun: 8.0,
        bark_color: [0.40, 0.34, 0.26],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let mut buttresses = BranchGenerator::preset_roots(1);
    buttresses.name = "2) Buttress Roots".into();
    buttresses.count = 8;
    buttresses.length = 28.0;
    buttresses.radius = 74.0;
    buttresses.position_min = 0.0;
    buttresses.position_max = 6.0;
    buttresses.pitch = 122.0;
    buttresses.gravity = 32.0;
    buttresses.bark_color = [0.38, 0.32, 0.24];
    buttresses.texture = bark.clone();

    p.branches = vec![boughs, buttresses];

    let inner = LeafGenerator {
        name: "1) Glossy Banyan Canopy".into(),
        count: 310,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 36.0,
        width: 34.0,
        bend: 18.0,
        fold: 14.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 20.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.44, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer = inner.clone();
    outer.name = "2) Outer Tropical Banyan Foliage".into();
    outer.seed = 61;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 240;
    outer.length = 30.0;
    outer.width = 28.0;
    outer.color_tint = [0.23, 0.49, 0.18];
    outer.texture = leaf;

    p.leaves = vec![inner, outer];

    // Grounded pillar aerial prop roots (length_m = 16m guarantees every pillar descends to y = 0.06m!)
    let mut pillars = VineGenerator::preset_hanging_moss(0);
    pillars.name = "1) Grounded Aerial Prop Roots".into();
    pillars.mode = VineMode::HangingCurtain;
    pillars.seed = 83;
    pillars.count = 22;
    pillars.segments = 16;
    pillars.sides = 6;
    pillars.length_m = 16.0;
    pillars.radius_mm = 40.0;
    pillars.sag = 0.14;
    pillars.crinkliness = 24.0;
    pillars.start_pct = 24.0;
    pillars.end_pct = 88.0;
    pillars.leaves_per_vine = 0;
    pillars.flowers_per_vine = 0;
    pillars.stem_color = [0.38, 0.31, 0.23];
    pillars.stem_texture = bark.clone();
    pillars.wind_strength = 12.0;

    // Younger dangling aerial root filaments hanging down from outer boughs
    let mut filaments = pillars.clone();
    filaments.name = "2) Dangling Aerial Root Curtains".into();
    filaments.seed = 127;
    filaments.count = 28;
    filaments.segments = 14;
    filaments.sides = 4;
    filaments.length_m = 4.6;
    filaments.radius_mm = 13.0;
    filaments.sag = 0.22;
    filaments.crinkliness = 36.0;
    filaments.start_pct = 38.0;
    filaments.end_pct = 96.0;
    filaments.stem_color = [0.44, 0.36, 0.26];
    filaments.stem_texture = bark;
    filaments.wind_strength = 48.0;

    p.vines = vec![pillars, filaments];
    p.macro_env.leaf_normal_transfer = 0.68;
    p.macro_env.collar_weld = 0.72;
    p
}

/// 26. Coastal Rhizophora mangle red mangrove (5.5m tall, arching stilt root tangle at base).
pub fn preset_mangrove() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Mangrove".into();
    p.general.global_tree_scale = 550.0;
    p.general.seed = 461;

    let bark = proc_tex_set("proc://bark/mossy_ancient");
    let leaf = proc_tex_set("proc://leaf/citrus_glossy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Coastal Mangrove Trunk".into(),
        sides: 14,
        segments: 18,
        length: 92.0,
        radius: 26.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 14.0,
        bend_min: -14.0,
        bend_max: 18.0,
        turn_min: -12.0,
        turn_max: 12.0,
        base_flare: 12.0,
        flare_radius: 24.0,
        split_count: 2,
        split_min: 40.0,
        split_max: 64.0,
        split_angle: 42.0,
        split_length_min: 62.0,
        split_length_max: 82.0,
        split_radius: 66.0,
        bark_color: [0.38, 0.33, 0.28],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    // High arching Rhizophora mangle stilt prop roots plunging outward to tidal mud
    let mut high_stilts = BranchGenerator::preset_roots(0);
    high_stilts.name = "1) Arching Stilt Roots".into();
    high_stilts.count = 14;
    high_stilts.sides = 7;
    high_stilts.segments = 12;
    high_stilts.branchlet_count = 2;
    high_stilts.branchlet_sides = 5;
    high_stilts.branchlet_segments = 6;
    high_stilts.branchlet_length_scale = 45.0;
    high_stilts.branchlet_radius_scale = 55.0;
    high_stilts.branchlet_pitch = 38.0;
    high_stilts.position_mode = PositionMode::Step;
    high_stilts.position_min = 6.0;
    high_stilts.position_max = 26.0;
    high_stilts.length = 42.0;
    high_stilts.length_mode = DistributionMode::Increase;
    high_stilts.radius = 52.0;
    high_stilts.pitch = 118.0;
    high_stilts.pitch_curve = Curve::linear(0.88, 1.0);
    high_stilts.yaw_increment = 137.5;
    high_stilts.gravity = 56.0;
    high_stilts.seek_sun = 0.0;
    high_stilts.crinkliness = 14.0;
    high_stilts.bark_color = [0.34, 0.24, 0.20];
    high_stilts.texture = bark.clone();

    let mut low_stilts = BranchGenerator::preset_roots(1);
    low_stilts.name = "2) Lower Prop Root Tangle".into();
    low_stilts.count = 10;
    low_stilts.sides = 6;
    low_stilts.segments = 9;
    low_stilts.position_min = 2.0;
    low_stilts.position_max = 14.0;
    low_stilts.length = 24.0;
    low_stilts.radius = 44.0;
    low_stilts.pitch = 114.0;
    low_stilts.yaw_increment = 137.5;
    low_stilts.gravity = 52.0;
    low_stilts.seek_sun = 0.0;
    low_stilts.crinkliness = 16.0;
    low_stilts.bark_color = [0.32, 0.22, 0.18];
    low_stilts.texture = bark.clone();

    let canopy_branches = BranchGenerator {
        name: "3) Curved Canopy Branches".into(),
        count: 18,
        sides: 7,
        segments: 11,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 50.0,
        branchlet_pitch: 38.0,
        length: 58.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.45, 1.0], [0.85, 0.66], [1.0, 0.34]]),
        radius: 56.0,
        position_min: 42.0,
        position_max: 96.0,
        pitch: 60.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 16.0,
        gravity: 14.0,
        seek_sun: 14.0,
        bark_color: [0.36, 0.31, 0.26],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.branches = vec![high_stilts, low_stilts, canopy_branches];

    // Strictly attachment_layer = 2 so ZERO leaves ever spawn on the tidal stilt roots!
    let main_canopy = LeafGenerator {
        name: "1) Glossy Dark Mangrove Canopy".into(),
        count: 240,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 30.0,
        width: 26.0,
        bend: 20.0,
        fold: 16.0,
        prune_overlap: 16.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 2,
        position_min: 20.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.15, 0.38, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer_canopy = main_canopy.clone();
    outer_canopy.name = "2) Outer Leathery Leaves".into();
    outer_canopy.seed = 79;
    outer_canopy.attachment = AttachmentTarget::Branchlet;
    outer_canopy.attachment_layer = 2;
    outer_canopy.count = 160;
    outer_canopy.length = 26.0;
    outer_canopy.width = 22.0;
    outer_canopy.color_tint = [0.20, 0.44, 0.18];
    outer_canopy.texture = leaf;

    p.leaves = vec![main_canopy, outer_canopy];
    p.macro_env.leaf_normal_transfer = 0.62;
    p.macro_env.collar_weld = 0.65;
    p
}

/// 27. Socotra Dracaena cinnabari dragon blood tree (6.5m tall, dichotomous candelabra + mushroom-dome umbrella crown).
pub fn preset_dragon_blood_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Dragon Blood Tree".into();
    p.general.global_tree_scale = 650.0;
    p.general.seed = 463;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let rosette_tex = proc_tex_set("proc://leaf/lavender_needles");
    let cap_tex = proc_tex_set("proc://leaf/spruce_needles");

    p.trunks[0] = TrunkGenerator {
        name: "1) Pale Socotra Trunk".into(),
        sides: 16,
        segments: 16,
        length: 56.0,
        radius: 48.0,
        radius_curve: Curve::linear(1.0, 0.72),
        crinkliness: 4.0,
        bend_min: -4.0,
        bend_max: 4.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        split_count: 4,
        split_min: 82.0,
        split_max: 98.0,
        split_angle: 44.0,
        split_length_min: 50.0,
        split_length_max: 66.0,
        split_radius: 62.0,
        bark_color: [0.62, 0.57, 0.50],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    let candelabra = BranchGenerator {
        name: "1) Dichotomous Fork Limbs".into(),
        count: 18,
        sides: 7,
        segments: 10,
        branchlet_count: 4,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 48.0,
        branchlet_radius_scale: 56.0,
        branchlet_pitch: 30.0,
        length: 42.0,
        length_curve: Curve::new(vec![[0.0, 1.0], [0.5, 0.92], [1.0, 0.78]]),
        radius: 62.0,
        position_min: 66.0,
        position_max: 100.0,
        pitch: 50.0,
        pitch_curve: Curve::linear(1.0, 0.62),
        yaw_increment: 137.5,
        crinkliness: 4.0,
        gravity: -8.0,
        seek_sun: 22.0,
        bark_color: [0.60, 0.55, 0.48],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    let terminal_forks = BranchGenerator {
        name: "2) Terminal Umbrella Forks".into(),
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        count: 48,
        sides: 5,
        segments: 6,
        length: 22.0,
        length_mode: DistributionMode::Constant,
        radius: 52.0,
        position_min: 72.0,
        position_max: 100.0,
        pitch: 28.0,
        pitch_curve: Curve::constant(1.0),
        yaw_increment: 137.5,
        crinkliness: 3.0,
        gravity: -12.0,
        seek_sun: 30.0,
        bark_color: [0.58, 0.54, 0.47],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.branches = vec![candelabra, terminal_forks];

    let spiky_rosettes = LeafGenerator {
        name: "1) Spiky Terminal Rosettes".into(),
        count: 320,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 26.0,
        width: 18.0,
        bend: 12.0,
        fold: 18.0,
        gravity: 0.0,
        seek_sun: 48.0,
        pitch: 20.0,
        pitch_variance: 26.0,
        prune_overlap: 14.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 1,
        position_min: 76.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.44, 0.24],
        texture: rosette_tex,
        ..LeafGenerator::default()
    };

    let dome_cap = LeafGenerator {
        name: "2) Mushroom-Dome Rosette Cap".into(),
        seed: 71,
        count: 240,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 24.0,
        width: 20.0,
        bend: 10.0,
        fold: 16.0,
        gravity: 0.0,
        seek_sun: 52.0,
        pitch: 16.0,
        pitch_variance: 24.0,
        prune_overlap: 14.0,
        attachment: AttachmentTarget::Branchlet,
        attachment_layer: 0,
        position_min: 72.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.40, 0.22],
        texture: cap_tex,
        ..LeafGenerator::default()
    };

    p.leaves = vec![spiky_rosettes, dome_cap];
    p.macro_env.leaf_normal_transfer = 0.78;
    p.macro_env.collar_weld = 0.65;
    p
}

/// 28. Ravenala madagascariensis traveler's palm (6.8m tall, huge planar hand-fan arrangement).
pub fn preset_travelers_palm() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Traveler's Palm".into();
    p.general.global_tree_scale = 680.0;
    p.general.seed = 467;

    let bark = proc_tex_set("proc://bark/palm_ringed");
    let petiole_tex = proc_tex_set("proc://bark/vine_green");
    let paddle_tex = proc_tex_set("proc://leaf/banana_paddle");

    p.trunks[0] = TrunkGenerator {
        name: "1) Ringed Ravenala Trunk".into(),
        sides: 14,
        segments: 18,
        length: 64.0,
        radius: 28.0,
        radius_curve: Curve::linear(1.0, 0.72),
        bellow: 14.0,
        bellow_freq: 22.0,
        crinkliness: 1.5,
        bend_min: -3.0,
        bend_max: 3.0,
        base_flare: 28.0,
        flare_radius: 44.0,
        bark_color: [0.50, 0.44, 0.36],
        texture: bark,
        ..TrunkGenerator::default()
    };

    // Distichous 2-ranked planar petioles alternating 180 deg in ONE vertical plane to form the unmistakable hand-fan!
    p.branches[0] = BranchGenerator {
        name: "1) Planar Hand-Fan Petioles".into(),
        count: 16,
        sides: 6,
        segments: 8,
        length: 38.0,
        length_mode: DistributionMode::Constant,
        radius: 30.0,
        position_mode: PositionMode::Step,
        position_min: 76.0,
        position_max: 100.0,
        pitch: 88.0,
        pitch_curve: Curve::linear(1.0, 0.14),
        yaw: 0.0,
        yaw_increment: 180.0,
        bend_min: -2.0,
        bend_max: 2.0,
        turn_min: -2.0,
        turn_max: 2.0,
        crinkliness: 1.5,
        gravity: 4.0,
        seek_sun: 4.0,
        bark_color: [0.28, 0.48, 0.20],
        texture: petiole_tex,
        ..BranchGenerator::default()
    };

    let mut fan_blades = LeafGenerator::preset_frond(0);
    fan_blades.name = "1) Broad Planar Fan Fronds".into();
    fan_blades.count = 16;
    fan_blades.sides = 2;
    fan_blades.segments = 6;
    fan_blades.length = 42.0;
    fan_blades.width = 16.0;
    fan_blades.bend = 18.0;
    fan_blades.fold = 16.0;
    fan_blades.gravity = 6.0;
    fan_blades.back_faces = BackFaceMode::DoubleSided;
    fan_blades.attachment = AttachmentTarget::Branch;
    fan_blades.attachment_layer = 0;
    fan_blades.position_mode = PositionMode::Step;
    fan_blades.position_min = 82.0;
    fan_blades.position_max = 100.0;
    fan_blades.pitch = 6.0;
    fan_blades.pitch_variance = 6.0;
    fan_blades.yaw = 0.0;
    fan_blades.yaw_variance = 10.0;
    fan_blades.roll = 0.0;
    fan_blades.roll_variance = 10.0;
    fan_blades.color_set_name = String::new();
    fan_blades.color_tint = [0.22, 0.50, 0.20];
    fan_blades.texture = paddle_tex;
    p.leaves = vec![fan_blades];

    p.macro_env.leaf_normal_transfer = 0.45;
    p.macro_env.collar_weld = 0.50;
    p
}

/// 29. Strelitzia reginae bird of paradise (1.6m tall, clump of upright stalks + 6 orange-and-cobalt crane blooms).
pub fn preset_bird_of_paradise() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bird of Paradise".into();
    p.general.global_tree_scale = 160.0;
    p.general.seed = 479;

    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let paddle_tex = proc_tex_set("proc://leaf/banana_paddle");
    let petal_tex = proc_tex_set("proc://flower/petal_soft");

    // Layer 0 = stout upright foliage petioles; Layer 1 = 6 tall upright crane-flower scapes
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Stout Leaf Stalks".into(),
            count: 14,
            sides: 7,
            segments: 10,
            length: 64.0,
            radius: 12.0,
            radius_curve: Curve::linear(1.0, 0.52),
            length_mode: DistributionMode::Randomize,
            crinkliness: 3.0,
            bend_min: -26.0,
            bend_max: 26.0,
            turn_min: -18.0,
            turn_max: 18.0,
            position_randomize: 58.0,
            base_flare: 10.0,
            bark_color: [0.22, 0.44, 0.22],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Upright Flower Scapes".into(),
            count: 6,
            sides: 7,
            segments: 11,
            length: 92.0,
            radius: 9.5,
            radius_curve: Curve::linear(1.0, 0.58),
            length_mode: DistributionMode::Randomize,
            crinkliness: 2.0,
            bend_min: -14.0,
            bend_max: 14.0,
            turn_min: -12.0,
            turn_max: 12.0,
            position_randomize: 52.0,
            base_flare: 8.0,
            bark_color: [0.24, 0.46, 0.24],
            texture: stem_tex,
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    let paddles = LeafGenerator {
        name: "1) Glossy Strelitzia Paddle Leaves".into(),
        count: 14,
        sides: 2,
        segments: 5,
        back_faces: BackFaceMode::DoubleSided,
        length: 54.0,
        width: 22.0,
        bend: 32.0,
        fold: 22.0,
        gravity: 14.0,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 0,
        position_mode: PositionMode::Step,
        position_min: 84.0,
        position_max: 100.0,
        pitch: 24.0,
        pitch_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.46, 0.28],
        texture: paddle_tex,
        ..LeafGenerator::default()
    };

    let mut crane_blooms = LeafGenerator::preset_flower(1);
    crane_blooms.name = "2) Bird of Paradise Blooms (3D)".into();
    crane_blooms.attachment = AttachmentTarget::Trunk;
    crane_blooms.attachment_layer = 1;
    crane_blooms.count = 6;
    crane_blooms.length = 24.0;
    crane_blooms.width = 24.0;
    crane_blooms.position_mode = PositionMode::Step;
    crane_blooms.position_min = 96.0;
    crane_blooms.position_max = 100.0;
    crane_blooms.color_set_name = String::new();
    crane_blooms.color_tint = [0.98, 0.46, 0.06];
    crane_blooms.flower_style = FlowerStyle::BirdOfParadise;
    crane_blooms.flower_petals = 6;
    crane_blooms.flower_core_color = [0.14, 0.28, 0.88];
    crane_blooms.texture = petal_tex;

    p.leaves = vec![paddles, crane_blooms];
    p.macro_env.leaf_normal_transfer = 0.42;
    p
}

/// 30. Architectural Ficus lyrata fiddle-leaf fig (2.4m tall).
pub fn preset_fiddle_leaf_fig() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Fiddle Leaf Fig".into();
    p.general.global_tree_scale = 240.0;
    p.general.seed = 487;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/fiddle_fig");

    p.trunks[0] = TrunkGenerator {
        name: "1) Slender Woody Stem".into(),
        sides: 12,
        segments: 16,
        length: 86.0,
        radius: 16.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 5.0,
        bend_min: -6.0,
        bend_max: 8.0,
        base_flare: 16.0,
        flare_radius: 30.0,
        split_count: 2,
        split_min: 54.0,
        split_max: 74.0,
        split_angle: 30.0,
        split_length_min: 58.0,
        split_length_max: 76.0,
        split_radius: 62.0,
        bark_color: [0.44, 0.36, 0.28],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Clean Upper Crown Branches".into(),
        count: 9,
        sides: 7,
        segments: 9,
        branchlet_count: 2,
        branchlet_sides: 5,
        branchlet_segments: 5,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 34.0,
        length: 38.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.5, 1.0], [1.0, 0.56]]),
        radius: 52.0,
        position_min: 52.0,
        position_max: 98.0,
        pitch: 42.0,
        pitch_curve: Curve::linear(1.0, 0.62),
        yaw_increment: 137.5,
        crinkliness: 6.0,
        gravity: 4.0,
        seek_sun: 18.0,
        bark_color: [0.40, 0.34, 0.26],
        texture: bark,
        ..BranchGenerator::default()
    };

    let main_leaves = LeafGenerator {
        name: "1) Sculptural Fiddle Leaves".into(),
        count: 68,
        sides: 3,
        segments: 4,
        back_faces: BackFaceMode::DoubleSided,
        length: 21.0,
        width: 16.0,
        bend: 24.0,
        fold: 22.0,
        pitch: 48.0,
        pitch_variance: 26.0,
        prune_overlap: 20.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.42, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut upper_leaves = main_leaves.clone();
    upper_leaves.name = "2) Upper New-Growth Leaves".into();
    upper_leaves.seed = 53;
    upper_leaves.attachment = AttachmentTarget::Branchlet;
    upper_leaves.attachment_layer = 0;
    upper_leaves.count = 36;
    upper_leaves.length = 18.0;
    upper_leaves.width = 14.0;
    upper_leaves.color_tint = [0.20, 0.48, 0.18];
    upper_leaves.texture = leaf;

    p.leaves = vec![main_leaves, upper_leaves];
    p.macro_env.leaf_normal_transfer = 0.50;
    p.macro_env.collar_weld = 0.55;
    p
}

/// 31. Ficus elastica rubber plant (2.2m tall, multi-stem indoor tree with deep burgundy-emerald waxy leaves).
pub fn preset_rubber_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Rubber Plant".into();
    p.general.global_tree_scale = 220.0;
    p.general.seed = 491;

    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf = proc_tex_set("proc://leaf/camellia_glossy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Glossy Multi-Stem Canes".into(),
        count: 3,
        sides: 10,
        segments: 14,
        length: 84.0,
        radius: 15.0,
        radius_curve: Curve::linear(1.0, 0.42),
        crinkliness: 4.0,
        bend_min: -14.0,
        bend_max: 16.0,
        turn_min: -10.0,
        turn_max: 10.0,
        position_randomize: 24.0,
        base_flare: 12.0,
        flare_radius: 24.0,
        bark_color: [0.38, 0.30, 0.25],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Upright Rubber Branches".into(),
        count: 12,
        sides: 6,
        segments: 8,
        length: 38.0,
        length_curve: Curve::new(vec![[0.0, 0.94], [0.5, 1.0], [1.0, 0.58]]),
        radius: 52.0,
        position_min: 34.0,
        position_max: 96.0,
        pitch: 38.0,
        pitch_curve: Curve::linear(1.0, 0.62),
        yaw_increment: 137.5,
        crinkliness: 4.0,
        gravity: 4.0,
        seek_sun: 22.0,
        bark_color: [0.36, 0.26, 0.22],
        texture: bark,
        ..BranchGenerator::default()
    };

    let branch_leaves = LeafGenerator {
        name: "1) Burgundy-Emerald Waxy Leaves".into(),
        count: 95,
        sides: 2,
        segments: 4,
        back_faces: BackFaceMode::DoubleSided,
        length: 18.0,
        width: 12.5,
        bend: 22.0,
        fold: 18.0,
        pitch: 46.0,
        pitch_variance: 28.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 14.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.24, 0.17],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut stem_leaves = branch_leaves.clone();
    stem_leaves.name = "2) Deep Forest-Plum Stem Leaves".into();
    stem_leaves.seed = 67;
    stem_leaves.attachment = AttachmentTarget::Trunk;
    stem_leaves.count = 42;
    stem_leaves.length = 16.0;
    stem_leaves.width = 11.5;
    stem_leaves.position_min = 24.0;
    stem_leaves.position_max = 98.0;
    stem_leaves.color_tint = [0.28, 0.16, 0.18];
    stem_leaves.texture = leaf;

    p.leaves = vec![branch_leaves, stem_leaves];
    p.macro_env.leaf_normal_transfer = 0.48;
    p.macro_env.collar_weld = 0.52;
    p
}

/// 32. Theobroma cacao (4.8m tall, understory tropical tree with golden & crimson cauliflorous cacao pods).
pub fn preset_cacao_tree() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cacao Tree".into();
    p.general.global_tree_scale = 480.0;
    p.general.seed = 499;

    let bark = proc_tex_set("proc://bark/oak_fissured");
    let leaf = proc_tex_set("proc://leaf/tropical_canopy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Pod-Bearing Cacao Trunk".into(),
        sides: 14,
        segments: 18,
        length: 84.0,
        radius: 28.0,
        radius_curve: Curve::taper_trunk(),
        crinkliness: 9.0,
        bend_min: -8.0,
        bend_max: 10.0,
        base_flare: 32.0,
        flare_radius: 50.0,
        split_count: 3,
        split_min: 38.0,
        split_max: 58.0,
        split_angle: 46.0,
        split_length_min: 62.0,
        split_length_max: 82.0,
        split_radius: 68.0,
        bark_color: [0.38, 0.29, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Jorquette Main Limbs".into(),
        count: 16,
        sides: 8,
        segments: 11,
        branchlet_count: 3,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 44.0,
        branchlet_radius_scale: 48.0,
        branchlet_pitch: 38.0,
        length: 60.0,
        length_curve: Curve::new(vec![[0.0, 0.96], [0.45, 1.0], [0.85, 0.66], [1.0, 0.34]]),
        radius: 58.0,
        position_min: 42.0,
        position_max: 96.0,
        pitch: 62.0,
        pitch_curve: Curve::linear(1.0, 0.56),
        yaw_increment: 137.5,
        crinkliness: 11.0,
        gravity: 14.0,
        seek_sun: 12.0,
        bark_color: [0.36, 0.28, 0.21],
        texture: bark,
        ..BranchGenerator::default()
    };

    let canopy = LeafGenerator {
        name: "1) Broad Tropical Cacao Canopy".into(),
        count: 230,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 38.0,
        width: 26.0,
        bend: 28.0,
        fold: 16.0,
        gravity: 24.0,
        prune_overlap: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 24.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.44, 0.16],
        texture: leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut outer = canopy.clone();
    outer.name = "2) Outer Rainforest Cacao Leaves".into();
    outer.seed = 73;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 150;
    outer.length = 32.0;
    outer.width = 22.0;
    outer.color_tint = [0.24, 0.48, 0.18];
    outer.texture = leaf;

    p.leaves = vec![canopy, outer];

    // Cauliflorous golden & crimson cacao pods growing directly from trunk bark and thick inner limbs!
    let mut golden_pods = MeshGenerator::default();
    golden_pods.name = "1) Golden Trunk Cacao Pods (3D)".into();
    golden_pods.attachment = AttachmentTarget::Trunk;
    golden_pods.primitive = PrimitiveType::Citrus;
    golden_pods.count = 12;
    golden_pods.position_mode = PositionMode::Step;
    golden_pods.position_min = 24.0;
    golden_pods.position_max = 84.0;
    golden_pods.scale = 120.0;
    golden_pods.size_xyz = [18.0, 34.0, 18.0];
    golden_pods.tint_color = [0.92, 0.72, 0.12];

    let mut crimson_pods = MeshGenerator::default();
    crimson_pods.name = "2) Crimson Limb Cacao Pods (3D)".into();
    crimson_pods.seed = 59;
    crimson_pods.attachment = AttachmentTarget::Branch;
    crimson_pods.primitive = PrimitiveType::Citrus;
    crimson_pods.count = 14;
    crimson_pods.position_min = 8.0;
    crimson_pods.position_max = 56.0;
    crimson_pods.scale = 112.0;
    crimson_pods.size_xyz = [18.0, 34.0, 18.0];
    crimson_pods.tint_color = [0.72, 0.14, 0.16];

    p.meshes = vec![golden_pods, crimson_pods];
    p.macro_env.leaf_normal_transfer = 0.62;
    p.macro_env.collar_weld = 0.60;
    p
}
