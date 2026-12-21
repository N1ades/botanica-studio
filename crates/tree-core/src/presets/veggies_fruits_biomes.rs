//! 16 new vegetable crops, orchard fruits, berries, wetland grasses, fungi & 4 new Biome Packs.

use crate::curve::Curve;
use crate::params::*;
use super::proc_tex_set;

pub fn build_veggies_fruits(key: &str) -> Option<TreeProject> {
    match key {
        "bell_pepper_plant" | "bell_pepper" | "capsicum" => Some(preset_bell_pepper_plant()),
        "chili_pepper_plant" | "chili_pepper" | "chili" | "cayenne" => Some(preset_chili_pepper_plant()),
        "eggplant_bush" | "eggplant" | "aubergine" => Some(preset_eggplant_bush()),
        "cucumber_vine" | "cucumber" => Some(preset_cucumber_vine()),
        "zucchini_plant" | "zucchini" | "courgette" => Some(preset_zucchini_plant()),
        "broccoli_plant" | "broccoli" => Some(preset_broccoli_plant()),
        "artichoke_plant" | "artichoke" => Some(preset_artichoke_plant()),
        "radish_plant" | "radish" => Some(preset_radish_plant()),
        "onion_plant" | "onion" => Some(preset_onion_plant()),
        "pineapple_plant" | "pineapple" => Some(preset_pineapple_plant()),
        "grape_vine" | "grapevine" | "grapes" => Some(preset_grape_vine()),
        "blueberry_bush" | "blueberry" => Some(preset_blueberry_bush()),
        "lavender_english" | "english_lavender" => Some(preset_lavender_english()),
        "papyrus_reed" | "papyrus" => Some(preset_papyrus_reed()),
        "japanese_blood_grass" | "blood_grass" => Some(preset_japanese_blood_grass()),
        "fly_agaric_cluster" | "fly_agaric" | "amanita" | "mushroom_cluster" => Some(preset_fly_agaric_cluster()),
        _ => None,
    }
}

/// 4 cohesive new Biome Packs returning `(preset_name, role_tag, scale_mult, seed_offset)`.
pub fn extra_biome_recipes(key: &str) -> Option<Vec<(&'static str, &'static str, f32, u32)>> {
    match key {
        "mediterranean_orchard" | "mediterranean" | "orchard_biome" => Some(vec![
            ("olive_tree", "ancient_hero", 1.12, 11),
            ("lemon_tree", "citrus_grove", 1.00, 23),
            ("fig_tree", "broad_canopy", 1.05, 37),
            ("pomegranate_tree", "orchard_accent", 0.95, 53),
            ("grape_vine", "trellis_vine", 1.00, 71),
            ("lavender_english", "fragrant_border", 1.05, 89),
            ("bougainvillea", "terracotta_wall", 0.95, 103),
            ("rosemary_herb", "culinary_edge", 1.00, 119),
        ]),
        "desert_oasis" | "desert" | "oasis" | "succulents" => Some(vec![
            ("date_palm", "oasis_canopy", 1.10, 13),
            ("saguaro_cactus", "monolith_hero", 1.05, 29),
            ("prickly_pear", "opuntia_scrub", 1.00, 47),
            ("barrel_cactus", "golden_cluster", 1.00, 61),
            ("agave_blue", "sculptural_accent", 1.05, 79),
            ("aloe_vera", "medicinal_clump", 1.00, 97),
            ("echeveria", "rosette_detail", 1.00, 113),
        ]),
        "botanical_conservatory" | "conservatory" | "houseplants" | "indoor" => Some(vec![
            ("monstera", "tropical_hero", 1.08, 17),
            ("fiddle_leaf_fig", "specimen_tree", 1.02, 31),
            ("bird_of_paradise", "architectural_bloom", 1.00, 43),
            ("orchid", "tabletop_epiphyte", 1.00, 59),
            ("boston_fern", "arching_fountain", 1.05, 73),
            ("calathea", "pinstripe_understory", 1.00, 89),
            ("philodendron", "velvet_foliage", 1.00, 107),
            ("peace_lily", "white_spathe", 1.00, 127),
            ("pothos_hanging", "cascading_drape", 1.00, 149),
        ]),
        "english_cottage_garden" | "cottage_garden" | "cottage" => Some(vec![
            ("red_rose", "garden_centerpiece", 1.05, 19),
            ("blue_delphinium", "back_spire", 1.10, 37),
            ("foxglove", "woodland_spire", 1.05, 53),
            ("lupine", "vertical_accent", 1.00, 71),
            ("peony_bush", "lush_mound", 1.00, 89),
            ("bearded_iris", "mid_border", 1.00, 103),
            ("daffodil", "spring_clump", 1.00, 127),
            ("bleeding_heart", "arching_shade", 1.00, 149),
            ("lavender_english", "front_edging", 1.00, 167),
        ]),
        _ => None,
    }
}

// =========================================================================
// 16 New Vegetables, Orchard Fruits, Berries, Wetland Grasses & Fungi
// =========================================================================

pub fn preset_bell_pepper_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bell Pepper Plant".into();
    p.general.global_tree_scale = 92.0; // ~0.78m bushy Capsicum annuum
    p.general.seed = 401;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Forked Woody Pepper Stem".into(),
        count: 1,
        sides: 8,
        segments: 10,
        length: 76.0,
        radius: 13.0,
        radius_curve: Curve::linear(1.0, 0.44),
        crinkliness: 8.0,
        bend_min: -8.0,
        bend_max: 8.0,
        base_flare: 12.0,
        flare_radius: 30.0,
        split_count: 3,
        split_min: 34.0,
        split_max: 58.0,
        split_angle: 34.0,
        split_length_min: 55.0,
        split_length_max: 76.0,
        split_radius: 70.0,
        bark_color: [0.24, 0.44, 0.19],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Fruiting Pepper Forks".into(),
        count: 18,
        sides: 5,
        segments: 6,
        length: 40.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::linear(1.0, 0.65),
        radius: 62.0,
        position_min: 24.0,
        position_max: 96.0,
        pitch: 52.0,
        yaw_increment: 137.5,
        gravity: 12.0,
        seek_sun: 20.0,
        bark_color: [0.24, 0.48, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Broad Glossy Pepper Leaves".into(),
        count: 135,
        sides: 2,
        segments: 3,
        length: 28.0,
        width: 22.0,
        bend: 24.0,
        fold: 18.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 14.0,
        position_max: 98.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.48, 0.16],
        texture: proc_tex_set("proc://leaf/citrus_glossy"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) White Star Blossoms (3D)".into();
    blossoms.attachment = AttachmentTarget::Branch;
    blossoms.count = 8;
    blossoms.length = 9.0;
    blossoms.width = 9.0;
    blossoms.position_min = 70.0;
    blossoms.position_max = 98.0;
    blossoms.color_tint = [0.98, 0.99, 0.96];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.88, 0.86, 0.42];
    p.leaves.push(blossoms);

    let mut peppers = MeshGenerator::default();
    peppers.name = "1) Glossy Red Bell Peppers (3D)".into();
    peppers.attachment = AttachmentTarget::Branch;
    peppers.primitive = PrimitiveType::BellPepper;
    peppers.count = 10;
    peppers.scale = 135.0;
    peppers.size_xyz = [78.0, 92.0, 78.0];
    peppers.position_min = 26.0;
    peppers.position_max = 82.0;
    peppers.offset_xyz = [0.0, -7.0, 0.0];
    peppers.tint_color = [0.88, 0.12, 0.08];
    p.meshes = vec![peppers];
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_chili_pepper_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Chili Pepper Plant".into();
    p.general.global_tree_scale = 86.0; // ~0.72m Capsicum frutescens cayenne bush
    p.general.seed = 409;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Branched Cayenne Stems".into(),
        count: 2,
        sides: 7,
        segments: 10,
        length: 76.0,
        radius: 10.0,
        radius_curve: Curve::linear(1.0, 0.40),
        crinkliness: 9.0,
        bend_min: -18.0,
        bend_max: 18.0,
        turn_min: -16.0,
        turn_max: 16.0,
        position_randomize: 34.0,
        base_flare: 8.0,
        split_count: 2,
        split_min: 30.0,
        split_max: 56.0,
        split_angle: 36.0,
        split_length_min: 52.0,
        split_length_max: 74.0,
        split_radius: 68.0,
        bark_color: [0.24, 0.46, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Airy Cayenne Shoots".into(),
        count: 22,
        sides: 5,
        segments: 6,
        length: 42.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::linear(1.0, 0.60),
        radius: 56.0,
        position_min: 20.0,
        position_max: 96.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        gravity: 14.0,
        seek_sun: 18.0,
        bark_color: [0.24, 0.50, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Slender Glossy Chili Leaves".into(),
        count: 130,
        sides: 2,
        segments: 3,
        length: 25.0,
        width: 17.0,
        bend: 22.0,
        fold: 14.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 14.0,
        position_max: 98.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.48, 0.16],
        texture: proc_tex_set("proc://leaf/citrus_glossy"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) White Cayenne Blossoms (3D)".into();
    blossoms.attachment = AttachmentTarget::Branch;
    blossoms.count = 7;
    blossoms.length = 8.0;
    blossoms.width = 8.0;
    blossoms.position_min = 72.0;
    blossoms.position_max = 98.0;
    blossoms.color_tint = [0.98, 0.99, 0.96];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.88, 0.84, 0.42];
    p.leaves.push(blossoms);

    let mut chilies = MeshGenerator::default();
    chilies.name = "1) Hanging Scarlet Chili Pods (3D)".into();
    chilies.attachment = AttachmentTarget::Branch;
    chilies.primitive = PrimitiveType::ChiliPepper;
    chilies.count = 18;
    chilies.scale = 155.0;
    chilies.size_xyz = [88.0, 118.0, 88.0];
    chilies.position_min = 28.0;
    chilies.position_max = 92.0;
    chilies.tint_color = [0.92, 0.10, 0.06];
    p.meshes = vec![chilies];
    p.macro_env.leaf_normal_transfer = 0.54;
    p
}

pub fn preset_eggplant_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Eggplant Bush".into();
    p.general.global_tree_scale = 104.0; // ~0.88m Solanum melongena
    p.general.seed = 419;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Stout Purplish-Green Stem".into(),
        count: 1,
        sides: 8,
        segments: 11,
        length: 78.0,
        radius: 16.0,
        radius_curve: Curve::linear(1.0, 0.48),
        crinkliness: 9.0,
        bend_min: -10.0,
        bend_max: 10.0,
        base_flare: 14.0,
        flare_radius: 34.0,
        split_count: 3,
        split_min: 32.0,
        split_max: 58.0,
        split_angle: 36.0,
        split_length_min: 55.0,
        split_length_max: 76.0,
        split_radius: 72.0,
        bark_color: [0.30, 0.30, 0.34],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Velvety Fruiting Branches".into(),
        count: 16,
        sides: 6,
        segments: 7,
        length: 44.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::linear(1.0, 0.62),
        radius: 64.0,
        position_min: 26.0,
        position_max: 94.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        gravity: 16.0,
        seek_sun: 14.0,
        bark_color: [0.28, 0.34, 0.30],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Broad Lobed Aubergine Leaves".into(),
        count: 115,
        sides: 2,
        segments: 3,
        length: 34.0,
        width: 30.0,
        bend: 28.0,
        fold: 20.0,
        prune_overlap: 16.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 14.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.44, 0.24],
        texture: proc_tex_set("proc://leaf/hydrangea_broad"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) Lavender Star Flowers (3D)".into();
    blossoms.attachment = AttachmentTarget::Branch;
    blossoms.count = 7;
    blossoms.length = 11.0;
    blossoms.width = 11.0;
    blossoms.position_min = 68.0;
    blossoms.position_max = 96.0;
    blossoms.color_tint = [0.68, 0.46, 0.90];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.96, 0.80, 0.14];
    p.leaves.push(blossoms);

    let mut eggplants = MeshGenerator::default();
    eggplants.name = "1) Glossy Deep-Purple Eggplants (3D)".into();
    eggplants.attachment = AttachmentTarget::Branch;
    eggplants.primitive = PrimitiveType::Eggplant;
    eggplants.count = 7;
    eggplants.scale = 185.0;
    eggplants.size_xyz = [85.0, 125.0, 85.0];
    eggplants.position_min = 28.0;
    eggplants.position_max = 78.0;
    eggplants.tint_color = [0.20, 0.05, 0.28];
    p.meshes = vec![eggplants];
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_cucumber_vine() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cucumber Vine".into();
    p.general.global_tree_scale = 132.0; // ~1.25m staked Cucumis sativus vine
    p.general.seed = 427;

    p.trunks[0] = TrunkGenerator {
        name: "1) Wooden Trellis Stake".into(),
        count: 1,
        sides: 8,
        segments: 8,
        length: 94.0,
        radius: 10.0,
        radius_curve: Curve::constant(1.0),
        crinkliness: 1.0,
        bend_min: 0.0,
        bend_max: 0.0,
        turn_min: 0.0,
        turn_max: 0.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.56, 0.44, 0.28],
        texture: proc_tex_set("proc://bark/wood_pergola"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    let mut climber = VineGenerator::preset_ivy(0);
    climber.name = "1) Climbing Cucumber Vines".into();
    climber.mode = VineMode::HelicalClimb;
    climber.count = 3;
    climber.segments = 26;
    climber.sides = 6;
    climber.length_m = 1.25;
    climber.radius_mm = 9.0;
    climber.helix_turns = 2.8;
    climber.hug_offset_mm = 10.0;
    climber.crinkliness = 22.0;
    climber.start_pct = 4.0;
    climber.end_pct = 94.0;
    climber.leaves_per_vine = 22;
    climber.leaf_size_m = 0.14;
    climber.flowers_per_vine = 4;
    climber.flower_size_m = 0.08;
    climber.flower_style = FlowerStyle::Daisy;
    climber.stem_color = [0.26, 0.50, 0.18];
    climber.leaf_color = [0.22, 0.48, 0.18];
    climber.flower_color = [0.98, 0.84, 0.10];
    climber.stem_texture = proc_tex_set("proc://bark/vine_green");
    climber.leaf_texture = proc_tex_set("proc://leaf/pumpkin_lobed");
    p.vines = vec![climber];

    let mut cucumbers = MeshGenerator::default();
    cucumbers.name = "1) Hanging Cucumbers (3D)".into();
    cucumbers.attachment = AttachmentTarget::Branch; // binds cleanly onto vine_spines
    cucumbers.primitive = PrimitiveType::Cucumber;
    cucumbers.count = 8;
    cucumbers.scale = 165.0;
    cucumbers.size_xyz = [90.0, 128.0, 90.0];
    cucumbers.position_min = 22.0;
    cucumbers.position_max = 86.0;
    cucumbers.tint_color = [0.18, 0.46, 0.16];
    p.meshes = vec![cucumbers];
    p
}

pub fn preset_zucchini_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Zucchini Plant".into();
    p.general.global_tree_scale = 92.0; // ~0.72m tall, 1.35m wide Cucurbita pepo bush squash
    p.general.seed = 433;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Bush Squash Crown".into(),
        count: 1,
        sides: 8,
        segments: 4,
        length: 14.0,
        radius: 22.0,
        base_flare: 14.0,
        flare_radius: 36.0,
        bark_color: [0.26, 0.46, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Hollow Radiating Petioles".into(),
        count: 16,
        sides: 6,
        segments: 8,
        length: 62.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 15.0,
        radius_curve: Curve::linear(1.0, 0.65),
        position_mode: PositionMode::Step,
        position_min: 10.0,
        position_max: 96.0,
        pitch: 46.0,
        pitch_curve: Curve::linear(1.0, 0.55),
        yaw_increment: 137.5,
        gravity: 16.0,
        seek_sun: 22.0,
        bark_color: [0.26, 0.50, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Silvery-Marbled Squash Leaves".into(),
        count: 16,
        sides: 3,
        segments: 4,
        length: 56.0,
        width: 54.0,
        bend: 28.0,
        fold: 20.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 95.0,
        position_max: 100.0,
        pitch: 66.0,
        pitch_variance: 14.0,
        color_set_name: String::new(),
        color_tint: [0.90, 0.94, 0.90], // neutral tint preserves silvery marbling
        texture: proc_tex_set("proc://leaf/zucchini_marbled"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) Golden Trumpet Squash Blossoms (3D)".into();
    blossoms.attachment = AttachmentTarget::Branch;
    blossoms.count = 6;
    blossoms.length = 22.0;
    blossoms.width = 22.0;
    blossoms.position_min = 18.0;
    blossoms.position_max = 48.0;
    blossoms.color_tint = [0.98, 0.66, 0.08];
    blossoms.flower_style = FlowerStyle::Lily;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.96, 0.84, 0.14];
    p.leaves.push(blossoms);

    let mut zucchinis = MeshGenerator::default();
    zucchinis.name = "1) Dark-Green Zucchinis (3D)".into();
    zucchinis.attachment = AttachmentTarget::Branch;
    zucchinis.primitive = PrimitiveType::Cucumber;
    zucchinis.count = 5;
    zucchinis.scale = 235.0;
    zucchinis.size_xyz = [105.0, 138.0, 105.0];
    zucchinis.position_min = 16.0;
    zucchinis.position_max = 36.0;
    zucchinis.pitch = 72.0; // nestled nearly horizontal along soil beneath canopy
    zucchinis.tint_color = [0.10, 0.32, 0.12];
    p.meshes = vec![zucchinis];
    p
}

pub fn preset_broccoli_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Broccoli Plant".into();
    p.general.global_tree_scale = 82.0; // ~0.68m Brassica oleracea italica
    p.general.seed = 443;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    // Compact rootstock stem tucked cleanly inside the sculpted Broccoli crown stalk
    p.trunks[0] = TrunkGenerator {
        name: "1) Waxy Blue-Green Stem".into(),
        count: 1,
        sides: 8,
        segments: 5,
        length: 24.0,
        radius: 12.0,
        radius_curve: Curve::linear(1.0, 0.80),
        base_flare: 8.0,
        bark_color: [0.24, 0.46, 0.34],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Cupping Leaf Petioles".into(),
        count: 12,
        sides: 5,
        segments: 6,
        length: 44.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 12.0,
        radius_curve: Curve::linear(1.0, 0.62),
        position_mode: PositionMode::Step,
        position_min: 18.0,
        position_max: 86.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        gravity: 10.0,
        seek_sun: 22.0,
        bark_color: [0.28, 0.50, 0.38],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Waxy Blue-Green Brassica Leaves".into(),
        count: 16,
        sides: 3,
        segments: 4,
        length: 52.0,
        width: 34.0,
        bend: 34.0,
        fold: 28.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 74.0,
        position_max: 100.0,
        pitch: 52.0,
        pitch_variance: 14.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.48, 0.36],
        texture: proc_tex_set("proc://leaf/cabbage_veined"),
        ..LeafGenerator::default()
    };

    let mut head = MeshGenerator::default();
    head.name = "1) Sculpted Broccoli Floret Head (3D)".into();
    head.attachment = AttachmentTarget::Trunk;
    head.primitive = PrimitiveType::Broccoli;
    head.count = 1;
    head.scale = 480.0;
    head.size_xyz = [122.0, 130.0, 122.0];
    head.position_min = 0.0;
    head.position_max = 2.0;
    head.tint_color = [0.14, 0.38, 0.18];
    p.meshes = vec![head];
    p
}

pub fn preset_artichoke_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Artichoke Plant".into();
    p.general.global_tree_scale = 126.0; // ~1.18m architectural Cynara cardunculus
    p.general.seed = 449;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Stout Ribbed Artichoke Stalks".into(),
        count: 4,
        sides: 8,
        segments: 12,
        length: 84.0,
        radius: 10.5,
        radius_curve: Curve::linear(1.0, 0.56),
        length_mode: DistributionMode::Randomize,
        bend_min: -18.0,
        bend_max: 18.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 125.0,
        base_flare: 10.0,
        bark_color: [0.44, 0.54, 0.46],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Silver-Blue Serrated Fronds".into(),
        kind: LeafKind::Frond,
        count: 34,
        sides: 2,
        segments: 7,
        length: 68.0,
        width: 28.0,
        bend: 54.0,
        fold: 22.0,
        gravity: 22.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 4.0,
        position_max: 44.0,
        pitch: 56.0,
        pitch_variance: 20.0,
        yaw_variance: 180.0,
        color_set_name: String::new(),
        color_tint: [0.46, 0.60, 0.54],
        texture: proc_tex_set("proc://leaf/artichoke_thistle"),
        ..LeafGenerator::default()
    };

    let mut globes = MeshGenerator::default();
    globes.name = "1) Imbricate Artichoke Globes (3D)".into();
    globes.attachment = AttachmentTarget::Trunk;
    globes.primitive = PrimitiveType::Artichoke;
    globes.count = 4;
    globes.position_mode = PositionMode::Step;
    globes.position_min = 98.0;
    globes.position_max = 100.0;
    globes.scale = 135.0;
    globes.size_xyz = [105.0, 120.0, 105.0];
    globes.tint_color = [0.38, 0.54, 0.34];
    p.meshes = vec![globes];
    p
}

pub fn preset_radish_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Radish Plant".into();
    p.general.global_tree_scale = 48.0; // ~0.30m Raphanus sativus cluster
    p.general.seed = 457;

    p.trunks[0] = TrunkGenerator {
        name: "1) Radish Crowns".into(),
        count: 6,
        sides: 5,
        segments: 3,
        length: 4.0,
        radius: 2.5,
        position_randomize: 310.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.50, 0.18],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Radiating Radish Greens".into(),
        count: 42,
        sides: 2,
        segments: 4,
        length: 56.0,
        width: 28.0,
        bend: 42.0,
        fold: 18.0,
        pitch: 52.0,
        pitch_variance: 20.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 45.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.54, 0.18],
        texture: proc_tex_set("proc://leaf/carrot_feathery"),
        ..LeafGenerator::default()
    };

    let mut roots = MeshGenerator::default();
    roots.name = "1) Scarlet-to-White Radishes (3D)".into();
    roots.attachment = AttachmentTarget::Trunk;
    roots.primitive = PrimitiveType::Radish;
    roots.count = 6;
    roots.scale = 230.0;
    roots.size_xyz = [115.0, 125.0, 115.0];
    roots.position_min = 0.0;
    roots.position_max = 4.0;
    roots.tint_color = [0.92, 0.14, 0.24];
    p.meshes = vec![roots];
    p
}

pub fn preset_onion_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Onion Plant".into();
    p.general.global_tree_scale = 70.0; // ~0.58m Allium cepa cluster
    p.general.seed = 463;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Onion Bulb Necks".into(),
        count: 5,
        sides: 6,
        segments: 4,
        length: 12.0,
        radius: 6.5,
        position_randomize: 260.0,
        base_flare: 0.0,
        bark_color: [0.46, 0.62, 0.42],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Hollow Glaucous Onion Spears".into(),
        count: 30,
        sides: 6,
        segments: 9,
        length: 72.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 11.0,
        radius_curve: Curve::linear(1.0, 0.10),
        position_min: 60.0,
        position_max: 100.0,
        pitch: 22.0,
        pitch_curve: Curve::linear(1.0, 0.55),
        yaw_increment: 137.5,
        bend_min: -12.0,
        bend_max: 16.0,
        gravity: 16.0,
        seek_sun: 24.0,
        bark_color: [0.28, 0.56, 0.34],
        texture: stem_tex,
        ..BranchGenerator::default()
    };
    p.leaves[0].count = 0;

    let mut bulbs = MeshGenerator::default();
    bulbs.name = "1) Papery Copper-Gold Onion Bulbs (3D)".into();
    bulbs.attachment = AttachmentTarget::Trunk;
    bulbs.primitive = PrimitiveType::Onion;
    bulbs.count = 5;
    bulbs.scale = 210.0;
    bulbs.size_xyz = [118.0, 110.0, 118.0];
    bulbs.position_min = 0.0;
    bulbs.position_max = 4.0;
    bulbs.tint_color = [0.78, 0.50, 0.22];
    p.meshes = vec![bulbs];
    p
}

pub fn preset_pineapple_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Pineapple Plant".into();
    p.general.global_tree_scale = 112.0; // ~0.95m Ananas comosus
    p.general.seed = 467;

    p.trunks[0] = TrunkGenerator {
        name: "1) Basal Bromeliad Crown".into(),
        count: 1,
        sides: 5,
        segments: 2,
        length: 4.0,
        radius: 3.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.42, 0.20],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Stiff Arching Bromeliad Swords".into(),
        count: 34,
        sides: 2,
        segments: 6,
        length: 78.0,
        width: 14.0,
        bend: 34.0,
        fold: 32.0,
        gravity: 12.0,
        seek_sun: 14.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 40.0,
        pitch: 48.0,
        pitch_variance: 24.0,
        yaw_variance: 180.0,
        roll_variance: 10.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.48, 0.28],
        texture: proc_tex_set("proc://leaf/snake_leaf"),
        ..LeafGenerator::default()
    };

    let mut fruit = MeshGenerator::default();
    fruit.name = "1) Golden Sculpted Pineapple (3D)".into();
    fruit.attachment = AttachmentTarget::Trunk;
    fruit.primitive = PrimitiveType::Pineapple;
    fruit.count = 1;
    fruit.scale = 480.0;
    fruit.size_xyz = [110.0, 132.0, 110.0];
    fruit.position_min = 0.0;
    fruit.position_max = 2.0;
    fruit.tint_color = [0.92, 0.68, 0.14];
    p.meshes = vec![fruit];
    p
}

pub fn preset_grape_vine() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Grape Vine".into();
    p.general.global_tree_scale = 195.0; // ~1.85m Mediterranean Vitis vinifera
    p.general.seed = 479;
    let bark = proc_tex_set("proc://bark/olive_gnarled");
    let grape_leaf = proc_tex_set("proc://leaf/grape_palmate");

    p.trunks[0] = TrunkGenerator {
        name: "1) Gnarled Vineyard Trunk".into(),
        count: 1,
        sides: 10,
        segments: 14,
        length: 72.0,
        radius: 20.0,
        radius_curve: Curve::linear(1.0, 0.58),
        crinkliness: 18.0,
        bend_min: -12.0,
        bend_max: 14.0,
        twist_min: 35.0,
        twist_max: 65.0,
        base_flare: 36.0,
        flare_radius: 56.0,
        bark_color: [0.34, 0.26, 0.20],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Arched Trellis Cordon Arms".into(),
        count: 10,
        branchlet_count: 2,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 48.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 44.0,
        sides: 7,
        segments: 10,
        length: 58.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius: 62.0,
        position_min: 62.0,
        position_max: 98.0,
        pitch: 74.0,
        yaw_increment: 137.5,
        gravity: 22.0,
        seek_sun: 12.0,
        crinkliness: 14.0,
        bark_color: [0.36, 0.28, 0.20],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) 5-Lobed Palmate Grape Leaves".into(),
        count: 230,
        sides: 2,
        segments: 2,
        length: 13.0,
        width: 13.0,
        bend: 24.0,
        fold: 16.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 18.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.50, 0.18],
        texture: grape_leaf.clone(),
        ..LeafGenerator::default()
    };

    let mut climber = VineGenerator::preset_ivy(0);
    climber.name = "1) Climbing Vineyard Tendrils".into();
    climber.mode = VineMode::HelicalClimb;
    climber.count = 3;
    climber.segments = 22;
    climber.sides = 5;
    climber.length_m = 1.85;
    climber.radius_mm = 9.0;
    climber.helix_turns = 2.2;
    climber.hug_offset_mm = 8.0;
    climber.start_pct = 12.0;
    climber.end_pct = 94.0;
    climber.leaves_per_vine = 16;
    climber.leaf_size_m = 0.14;
    climber.flowers_per_vine = 0;
    climber.stem_color = [0.34, 0.28, 0.18];
    climber.leaf_color = [0.26, 0.52, 0.18];
    climber.stem_texture = bark;
    climber.leaf_texture = grape_leaf;
    p.vines = vec![climber];

    let mut bunches = MeshGenerator::default();
    bunches.name = "1) Hanging Grape Bunches (3D)".into();
    bunches.attachment = AttachmentTarget::Branch;
    bunches.primitive = PrimitiveType::GrapeCluster;
    bunches.count = 12;
    bunches.scale = 130.0;
    bunches.size_xyz = [85.0, 125.0, 85.0];
    bunches.position_min = 28.0;
    bunches.position_max = 88.0;
    bunches.tint_color = [0.26, 0.12, 0.38];
    p.meshes = vec![bunches];
    p.macro_env.leaf_normal_transfer = 0.58;
    p
}

pub fn preset_blueberry_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Blueberry Bush".into();
    p.general.global_tree_scale = 148.0; // ~1.25m Vaccinium corymbosum
    p.general.seed = 487;
    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf_tex = proc_tex_set("proc://leaf/camellia_glossy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Multi-Stemmed Woody Canes".into(),
        count: 7,
        sides: 6,
        segments: 10,
        length: 68.0,
        radius: 7.5,
        radius_curve: Curve::linear(1.0, 0.34),
        length_mode: DistributionMode::Randomize,
        crinkliness: 10.0,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 72.0,
        base_flare: 6.0,
        bark_color: [0.34, 0.26, 0.20],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Fine Woody Fruiting Twigs".into(),
        count: 30,
        branchlet_count: 2,
        branchlet_sides: 4,
        branchlet_segments: 5,
        branchlet_length_scale: 46.0,
        branchlet_radius_scale: 52.0,
        branchlet_pitch: 38.0,
        sides: 5,
        segments: 7,
        length: 40.0,
        position_min: 14.0,
        position_max: 96.0,
        pitch: 52.0,
        yaw_increment: 137.5,
        gravity: 10.0,
        seek_sun: 22.0,
        bark_color: [0.36, 0.28, 0.20],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Elliptical Foliage".into(),
        count: 195,
        length: 20.0,
        width: 17.0,
        prune_overlap: 13.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 12.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.44, 0.22],
        texture: leaf_tex.clone(),
        ..LeafGenerator::default()
    };

    let mut tips = LeafGenerator {
        name: "2) Autumn-Red Flushed Tips".into(),
        seed: 37,
        count: 95,
        length: 18.0,
        width: 15.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branchlet,
        position_min: 35.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.64, 0.20, 0.16],
        texture: leaf_tex,
        ..LeafGenerator::default()
    };
    tips.fold = 16.0;
    p.leaves.push(tips);

    let mut inner_berries = MeshGenerator::default();
    inner_berries.name = "1) Dusty-Blue Berry Clusters (3D)".into();
    inner_berries.attachment = AttachmentTarget::Branch;
    inner_berries.primitive = PrimitiveType::Sphere;
    inner_berries.primitive_sides = 8;
    inner_berries.primitive_segments = 6;
    inner_berries.count = 48;
    inner_berries.scale = 15.0;
    inner_berries.size_xyz = [26.0, 23.0, 26.0];
    inner_berries.position_min = 34.0;
    inner_berries.position_max = 96.0;
    inner_berries.tint_color = [0.26, 0.34, 0.62];

    let mut outer_berries = inner_berries.clone();
    outer_berries.name = "2) Outer Blueberry Clusters (3D)".into();
    outer_berries.seed = 53;
    outer_berries.attachment = AttachmentTarget::Branchlet;
    outer_berries.primitive_sides = 7;
    outer_berries.primitive_segments = 5;
    outer_berries.count = 36;
    outer_berries.scale = 13.5;
    outer_berries.size_xyz = [25.0, 22.0, 25.0];
    outer_berries.position_min = 30.0;
    outer_berries.position_max = 96.0;
    outer_berries.tint_color = [0.32, 0.42, 0.70];

    p.meshes = vec![inner_berries, outer_berries];
    p.macro_env.leaf_normal_transfer = 0.62;
    p
}

pub fn preset_lavender_english() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "English Lavender".into();
    p.general.global_tree_scale = 76.0; // ~0.68m ultra-lush Lavandula angustifolia hero cushion
    p.general.seed = 491;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) English Lavender Flowering Wands".into(),
        count: 48,
        sides: 5,
        segments: 9,
        length: 78.0,
        radius: 2.3,
        radius_curve: Curve::linear(1.0, 0.42),
        length_mode: DistributionMode::Randomize,
        bend_min: -48.0,
        bend_max: 48.0,
        turn_min: -30.0,
        turn_max: 30.0,
        position_randomize: 115.0,
        base_flare: 0.0,
        bark_color: [0.48, 0.56, 0.52],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Dense Silvery-Grey Needle Mound".into(),
        count: 185,
        length: 32.0,
        width: 14.0,
        bend: 28.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 48.0,
        pitch: 58.0,
        pitch_variance: 24.0,
        color_set_name: String::new(),
        color_tint: [0.54, 0.64, 0.58],
        texture: proc_tex_set("proc://leaf/lavender_needles"),
        ..LeafGenerator::default()
    };

    let mut spikes = LeafGenerator::preset_flower(1);
    spikes.name = "2) Velvety Deep-Violet Spikes (3D)".into();
    spikes.attachment = AttachmentTarget::Trunk;
    spikes.count = 48;
    spikes.length = 21.0;
    spikes.width = 14.0;
    spikes.position_mode = PositionMode::Step;
    spikes.position_min = 95.0;
    spikes.position_max = 100.0;
    spikes.color_tint = [0.42, 0.22, 0.84];
    spikes.flower_style = FlowerStyle::LavenderSpike;
    spikes.flower_petals = 8;
    spikes.flower_core_color = [0.28, 0.14, 0.66];
    p.leaves.push(spikes);
    p.macro_env.leaf_normal_transfer = 0.58;
    p
}

pub fn preset_papyrus_reed() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Papyrus Reed".into();
    p.general.global_tree_scale = 205.0; // ~1.85m Egyptian Cyperus papyrus
    p.general.seed = 499;
    let reed_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Triangular Papyrus Stalks".into(),
        count: 18,
        sides: 3, // Authentic 3-sided triangular Cyperus sedge culms
        segments: 12,
        length: 84.0,
        radius: 4.0,
        radius_curve: Curve::linear(1.0, 0.44),
        length_mode: DistributionMode::Randomize,
        bend_min: -18.0,
        bend_max: 18.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 95.0,
        base_flare: 0.0,
        bark_color: [0.28, 0.56, 0.20],
        texture: reed_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Basal Marsh Sheaths".into(),
        count: 34,
        sides: 1,
        segments: 4,
        length: 28.0,
        width: 6.5,
        bend: 34.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 16.0,
        pitch: 32.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.48, 0.18],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let plumes = LeafGenerator {
        name: "2) Radial Firework Papyrus Plumes".into(),
        seed: 29,
        count: 36, // 2 orthogonal CrossQuad bursts per culm tip for lush 360° firework heads
        sides: 2,
        segments: 3,
        length: 24.0,
        width: 24.0,
        bend: 26.0,
        fold: 16.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_mode: PositionMode::Step,
        position_min: 96.0,
        position_max: 100.0,
        pitch: 24.0,
        pitch_variance: 22.0,
        yaw_variance: 180.0,
        roll_variance: 65.0,
        color_set_name: String::new(),
        color_tint: [0.34, 0.64, 0.22],
        texture: proc_tex_set("proc://leaf/papyrus_umbel"),
        ..LeafGenerator::default()
    };
    p.leaves.push(plumes);
    p
}

pub fn preset_japanese_blood_grass() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Japanese Blood Grass".into();
    p.general.global_tree_scale = 68.0; // ~0.58m Imperata cylindrica 'Red Baron'
    p.general.seed = 503;

    p.trunks[0] = TrunkGenerator {
        name: "1) Grass Tussock Crown".into(),
        count: 18,
        sides: 4,
        segments: 4,
        length: 14.0,
        radius: 1.4,
        position_randomize: 145.0,
        base_flare: 0.0,
        bark_color: [0.20, 0.42, 0.16],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Fiery Red Baron Blades".into(),
        count: 140,
        sides: 1,
        segments: 6,
        length: 84.0,
        width: 14.0,
        bend: 26.0,
        gravity: 10.0,
        seek_sun: 48.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 35.0,
        pitch: 18.0,
        pitch_variance: 18.0,
        yaw_variance: 180.0,
        roll_variance: 22.0,
        color_set_name: String::new(),
        color_tint: [0.96, 0.96, 0.94], // neutral tint preserves deep-emerald to ruby-crimson gradient
        texture: proc_tex_set("proc://leaf/blood_grass"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.46;
    p
}

pub fn preset_fly_agaric_cluster() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Fly Agaric Cluster".into();
    p.general.global_tree_scale = 82.0; // Authentic ~0.22m hero Amanita muscaria woodland duo
    p.general.seed = 509;

    // Single tiny concealed central anchor buried completely inside the hero Amanita volva
    p.trunks = vec![TrunkGenerator {
        name: "1) Concealed Center Anchor".into(),
        count: 1,
        sides: 4,
        segments: 2,
        length: 1.0,
        radius: 0.4,
        base_flare: 0.0,
        end_segment: EndCapMode::Tapered,
        bark_color: [0.22, 0.16, 0.09],
        ..TrunkGenerator::default()
    }];
    p.branches[0].count = 0;
    // Remove ALL flat leaf/needle/grass cards (3D moss sprigs, curled oak leaves & twigs render on the 3D forest floor)
    p.leaves.clear();

    // 1 heroic tall mature Amanita muscaria with warm scarlet-vermilion cap and slight organic lean
    let mut hero = MeshGenerator::default();
    hero.name = "1) Tall Mature Hero Amanita (3D)".into();
    hero.attachment = AttachmentTarget::Trunk;
    hero.primitive = PrimitiveType::MushroomCap;
    hero.count = 1;
    hero.scale = 240.0;
    hero.size_xyz = [105.0, 125.0, 105.0];
    hero.position_min = 0.0;
    hero.position_max = 2.0;
    hero.offset_xyz = [0.0, 0.0, 0.0];
    hero.pitch = 4.0;
    hero.roll = -2.0;
    hero.tint_color = [1.0, 0.98, 0.96];

    // 1 medium tilted younger deeper-crimson companion Amanita cleanly offset to left-back (ZERO 3rd toy figurine!)
    let mut comp = hero.clone();
    comp.name = "2) Companion Tilted Amanita (3D)".into();
    comp.seed = 29;
    comp.scale = 155.0;
    comp.size_xyz = [96.0, 104.0, 96.0];
    comp.offset_xyz = [-22.5, 0.0, -11.5];
    comp.yaw = 138.0;
    comp.pitch = 12.0;
    comp.roll = -5.0;
    comp.tint_color = [0.96, 0.88, 0.84];

    p.meshes = vec![hero, comp];
    p
}
