//! 30 new flowering shrubs and photorealistic garden, wild, and exotic flowers.
//!
//! Includes 10 ornamental flowering/evergreen shrubs and 20 photorealistic garden,
//! meadow, woodland, and exotic flowers (including hero Turing-test `red_rose` and `daffodil`).

use crate::curve::Curve;
use crate::params::*;
use super::proc_tex_set;

/// Resolve any of the 30 shrub & flower preset keys (lowercase) plus common botanical aliases.
pub fn build_shrubs_flowers(key: &str) -> Option<TreeProject> {
    match key {
        // 10 Flowering & Ornamental Shrubs
        "camellia_bush" | "camellia" => Some(preset_camellia_bush()),
        "rhododendron" | "rhodo" => Some(preset_rhododendron()),
        "lilac_bush" | "lilac" | "syringa" => Some(preset_lilac_bush()),
        "forsythia" | "forsythia_bush" => Some(preset_forsythia()),
        "hibiscus_shrub" | "hibiscus" => Some(preset_hibiscus_shrub()),
        "bougainvillea" | "bougainvillea_shrub" => Some(preset_bougainvillea()),
        "jasmine_bush" | "jasmine" | "star_jasmine" => Some(preset_jasmine_bush()),
        "oleander" | "nerium_oleander" => Some(preset_oleander()),
        "holly_bush" | "holly" | "english_holly" => Some(preset_holly_bush()),
        "juniper_shrub" | "juniper" | "creeping_juniper" => Some(preset_juniper_shrub()),

        // 20 Photorealistic Garden, Wild & Exotic Flowers
        "red_rose" | "rose" | "hybrid_tea_rose" => Some(preset_red_rose()),
        "white_lily" | "lily" | "madonna_lily" => Some(preset_white_lily()),
        "dahlia" | "dinnerplate_dahlia" => Some(preset_dahlia()),
        "chrysanthemum" | "mum" | "garden_mum" => Some(preset_chrysanthemum()),
        "red_tulip" | "tulip" | "tulips" => Some(preset_red_tulip()),
        "daffodil" | "daffodils" | "narcissus" => Some(preset_daffodil()),
        "bearded_iris" | "iris" => Some(preset_bearded_iris()),
        "blue_delphinium" | "delphinium" | "larkspur" => Some(preset_blue_delphinium()),
        "foxglove" | "digitalis" => Some(preset_foxglove()),
        "lupine" | "lupin" | "lupinus" => Some(preset_lupine()),
        "marigold" | "tagetes" => Some(preset_marigold()),
        "gerbera_daisy" | "gerbera" | "daisy" => Some(preset_gerbera_daisy()),
        "carnation" | "dianthus" => Some(preset_carnation()),
        "anemone" | "poppy_anemone" => Some(preset_anemone()),
        "protea_king" | "protea" | "king_protea" => Some(preset_protea_king()),
        "calla_lily" | "calla" | "zantedeschia" => Some(preset_calla_lily()),
        "bleeding_heart" | "lamprocapnos" | "dicentra" => Some(preset_bleeding_heart()),
        "snowdrop" | "snowdrops" | "galanthus" => Some(preset_snowdrop()),
        "crocus" | "crocuses" => Some(preset_crocus()),
        "water_lily_pink" | "pink_water_lily" | "nymphaea" => Some(preset_water_lily_pink()),

        _ => None,
    }
}

// =========================================================================
// 10 FLOWERING & ORNAMENTAL SHRUBS
// =========================================================================

pub fn preset_camellia_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Camellia Bush".into();
    p.general.global_tree_scale = 160.0; // ~1.6m evergreen shrub
    p.general.seed = 301;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Woody Camellia Stems".into(),
        count: 5,
        sides: 7,
        segments: 11,
        length: 62.0,
        radius: 7.4,
        radius_curve: Curve::linear(1.0, 0.34),
        crinkliness: 9.0,
        bend_min: -26.0,
        bend_max: 26.0,
        turn_min: -20.0,
        turn_max: 20.0,
        position_randomize: 52.0,
        base_flare: 10.0,
        bark_color: [0.34, 0.28, 0.23],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Camellia Shoots".into(),
        count: 26,
        branchlet_count: 1,
        sides: 5,
        segments: 7,
        length: 44.0,
        radius: 56.0,
        position_min: 14.0,
        position_max: 96.0,
        pitch: 54.0,
        yaw_increment: 137.5,
        gravity: 10.0,
        seek_sun: 22.0,
        crinkliness: 7.0,
        bark_color: [0.31, 0.27, 0.21],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Dark Camellia Foliage".into(),
        count: 240,
        sides: 2,
        segments: 2,
        length: 23.0,
        width: 20.0,
        bend: 18.0,
        fold: 14.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 10.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.14, 0.36, 0.16],
        texture: proc_tex_set("proc://leaf/camellia_glossy"),
        ..LeafGenerator::default()
    };

    let mut blooms = LeafGenerator::preset_flower(1);
    blooms.name = "2) Crimson-Pink Camellias (3D)".into();
    blooms.attachment = AttachmentTarget::Branch;
    blooms.count = 18;
    blooms.length = 10.2;
    blooms.width = 10.2;
    blooms.position_mode = PositionMode::Step;
    blooms.position_min = 95.0;
    blooms.position_max = 100.0;
    blooms.color_tint = [0.84, 0.12, 0.30];
    blooms.flower_style = FlowerStyle::Camellia;
    blooms.flower_petals = 10;
    blooms.flower_core_color = [0.96, 0.76, 0.16];
    blooms.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(blooms);

    p.macro_env.leaf_normal_transfer = 0.64;
    p
}

pub fn preset_rhododendron() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Rhododendron".into();
    p.general.global_tree_scale = 210.0; // ~2.1m woodland/alpine shrub
    p.general.seed = 307;
    let bark = proc_tex_set("proc://bark/olive_gnarled");

    p.trunks[0] = TrunkGenerator {
        name: "1) Gnarled Rhododendron Stems".into(),
        count: 5,
        sides: 7,
        segments: 12,
        length: 64.0,
        radius: 8.5,
        radius_curve: Curve::linear(1.0, 0.36),
        crinkliness: 20.0,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 64.0,
        base_flare: 14.0,
        bark_color: [0.28, 0.22, 0.17],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Woodland Boughs".into(),
        count: 24,
        branchlet_count: 1,
        sides: 5,
        segments: 7,
        length: 44.0,
        radius: 58.0,
        position_min: 18.0,
        position_max: 96.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        gravity: 14.0,
        seek_sun: 20.0,
        crinkliness: 14.0,
        bark_color: [0.27, 0.21, 0.16],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Leathery Evergreen Rosettes".into(),
        count: 230,
        sides: 2,
        segments: 3,
        length: 26.0,
        width: 20.0,
        bend: 28.0,
        fold: 16.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 18.0,
        position_max: 92.0,
        color_set_name: String::new(),
        color_tint: [0.13, 0.34, 0.16],
        texture: proc_tex_set("proc://leaf/camellia_glossy"),
        ..LeafGenerator::default()
    };

    let mut trusses = LeafGenerator::preset_flower(1);
    trusses.name = "2) Magenta-Violet Trusses (3D)".into();
    trusses.attachment = AttachmentTarget::Branch;
    trusses.count = 16;
    trusses.length = 14.5;
    trusses.width = 14.5;
    trusses.position_mode = PositionMode::Step;
    trusses.position_min = 95.0;
    trusses.position_max = 100.0;
    trusses.color_tint = [0.76, 0.16, 0.64];
    trusses.flower_style = FlowerStyle::Hydrangea;
    trusses.flower_petals = 10;
    trusses.flower_core_color = [0.96, 0.80, 0.92];
    trusses.texture = proc_tex_set("proc://flower/petal_velvet_veined");

    let mut violet_accents = trusses.clone();
    violet_accents.name = "3) Orchid-Violet Trusses (3D)".into();
    violet_accents.seed = 53;
    violet_accents.attachment = AttachmentTarget::Branchlet;
    violet_accents.count = 8;
    violet_accents.length = 12.2;
    violet_accents.width = 12.2;
    violet_accents.position_min = 94.0;
    violet_accents.color_tint = [0.62, 0.22, 0.78];

    p.leaves.push(trusses);
    p.leaves.push(violet_accents);
    p.macro_env.leaf_normal_transfer = 0.65;
    p
}

pub fn preset_lilac_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Lilac Bush".into();
    p.general.global_tree_scale = 260.0; // ~2.6m arching Syringa vulgaris
    p.general.seed = 313;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Arching Lilac Stems".into(),
        count: 7,
        sides: 7,
        segments: 12,
        length: 72.0,
        radius: 6.5,
        radius_curve: Curve::linear(1.0, 0.34),
        crinkliness: 10.0,
        bend_min: -30.0,
        bend_max: 30.0,
        turn_min: -20.0,
        turn_max: 20.0,
        gravity: 10.0,
        seek_sun: 14.0,
        position_randomize: 62.0,
        base_flare: 8.0,
        bark_color: [0.38, 0.34, 0.29],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Flowering Lilac Branches".into(),
        count: 32,
        branchlet_count: 1,
        sides: 5,
        segments: 7,
        length: 40.0,
        radius: 52.0,
        position_min: 22.0,
        position_max: 96.0,
        pitch: 48.0,
        yaw_increment: 137.5,
        gravity: 12.0,
        seek_sun: 22.0,
        crinkliness: 8.0,
        bark_color: [0.36, 0.32, 0.26],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Heart-Shaped Lilac Leaves".into(),
        count: 250,
        sides: 2,
        segments: 2,
        length: 11.5,
        width: 10.5,
        bend: 20.0,
        fold: 14.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 14.0,
        position_max: 90.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.46, 0.22],
        texture: proc_tex_set("proc://leaf/sunflower_cordate"),
        ..LeafGenerator::default()
    };

    let panicles = LeafGenerator {
        name: "2) Conical Violet-Lavender Panicles".into(),
        kind: LeafKind::Flower,
        seed: 23,
        count: 32,
        sides: 1,
        segments: 3,
        length: 13.5,
        width: 9.2,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 94.0,
        position_max: 100.0,
        pitch: 20.0,
        pitch_variance: 18.0,
        bend: 16.0,
        seek_sun: 55.0,
        gravity: 8.0,
        color_set_name: String::new(),
        color_tint: [0.68, 0.50, 0.94],
        texture: proc_tex_set("proc://flower/lilac_panicle"),
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };

    let mut upper_panicles = panicles.clone();
    upper_panicles.name = "3) Pale Lavender Upper Panicles".into();
    upper_panicles.seed = 47;
    upper_panicles.attachment = AttachmentTarget::Branchlet;
    upper_panicles.count = 18;
    upper_panicles.length = 10.8;
    upper_panicles.width = 7.6;
    upper_panicles.color_tint = [0.80, 0.66, 0.98];

    p.leaves.push(panicles);
    p.leaves.push(upper_panicles);
    p.macro_env.leaf_normal_transfer = 0.62;
    p
}

pub fn preset_forsythia() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Forsythia".into();
    p.general.global_tree_scale = 200.0; // ~2.0m golden arching spring fountain
    p.general.seed = 317;
    let cane_tex = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Arching Fountain Canes".into(),
        count: 12,
        sides: 6,
        segments: 13,
        length: 88.0,
        radius: 4.8,
        radius_curve: Curve::linear(1.0, 0.25),
        length_mode: DistributionMode::Randomize,
        crinkliness: 8.0,
        bend_min: 28.0,
        bend_max: 58.0,
        turn_min: -18.0,
        turn_max: 18.0,
        gravity: 34.0,
        seek_sun: 12.0,
        position_randomize: 55.0,
        base_flare: 4.0,
        bark_color: [0.42, 0.34, 0.22],
        texture: cane_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Cascading Golden Twigs".into(),
        count: 34,
        sides: 5,
        segments: 7,
        length: 42.0,
        radius: 48.0,
        position_min: 14.0,
        position_max: 92.0,
        pitch: 52.0,
        yaw_increment: 137.5,
        gravity: 32.0,
        seek_sun: 8.0,
        crinkliness: 7.0,
        bark_color: [0.44, 0.36, 0.22],
        texture: cane_tex,
        ..BranchGenerator::default()
    };

    // Emerging early-spring green leaf buds tucked inside the golden fountain
    p.leaves[0] = LeafGenerator {
        name: "1) Early Spring Bud Foliage".into(),
        count: 85,
        length: 14.0,
        width: 11.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 10.0,
        position_max: 68.0,
        color_set_name: String::new(),
        color_tint: [0.34, 0.56, 0.18],
        texture: proc_tex_set("proc://leaf/birch_leaves"),
        ..LeafGenerator::default()
    };

    let mut bells = LeafGenerator::preset_flower(1);
    bells.name = "2) Golden Forsythia Bells (3D)".into();
    bells.attachment = AttachmentTarget::Branch;
    bells.count = 110;
    bells.length = 6.4;
    bells.width = 6.4;
    bells.position_mode = PositionMode::Random;
    bells.position_min = 12.0;
    bells.position_max = 100.0;
    bells.color_tint = [0.99, 0.84, 0.08];
    bells.flower_style = FlowerStyle::Bell;
    bells.flower_petals = 4;
    bells.flower_core_color = [0.94, 0.62, 0.04];
    bells.texture = proc_tex_set("proc://flower/petal_velvet_veined");

    let mut stars = LeafGenerator::preset_flower(2);
    stars.name = "3) Canary-Yellow Cane Blossoms (3D)".into();
    stars.seed = 29;
    stars.attachment = AttachmentTarget::Trunk;
    stars.count = 55;
    stars.length = 5.6;
    stars.width = 5.6;
    stars.position_mode = PositionMode::Random;
    stars.position_min = 22.0;
    stars.position_max = 100.0;
    stars.color_tint = [0.99, 0.88, 0.12];
    stars.flower_style = FlowerStyle::Daisy;
    stars.flower_petals = 4;
    stars.flower_core_color = [0.92, 0.58, 0.04];
    stars.texture = proc_tex_set("proc://flower/petal_velvet_veined");

    p.leaves.push(bells);
    p.leaves.push(stars);
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_hibiscus_shrub() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Hibiscus Shrub".into();
    p.general.global_tree_scale = 180.0; // ~1.8m tropical Hibiscus rosa-sinensis
    p.general.seed = 323;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Tropical Hibiscus Stems".into(),
        count: 5,
        sides: 7,
        segments: 11,
        length: 64.0,
        radius: 7.0,
        radius_curve: Curve::linear(1.0, 0.36),
        crinkliness: 9.0,
        bend_min: -30.0,
        bend_max: 30.0,
        turn_min: -22.0,
        turn_max: 22.0,
        position_randomize: 56.0,
        base_flare: 8.0,
        bark_color: [0.34, 0.28, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Glossy Flowering Shoots".into(),
        count: 26,
        branchlet_count: 1,
        sides: 5,
        segments: 7,
        length: 46.0,
        radius: 54.0,
        position_min: 12.0,
        position_max: 96.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        gravity: 12.0,
        seek_sun: 22.0,
        crinkliness: 8.0,
        bark_color: [0.28, 0.34, 0.18],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Serrated Hibiscus Leaves".into(),
        count: 230,
        sides: 2,
        segments: 2,
        length: 22.0,
        width: 20.0,
        bend: 22.0,
        fold: 14.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 8.0,
        position_max: 94.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.42, 0.16],
        texture: proc_tex_set("proc://leaf/camellia_glossy"),
        ..LeafGenerator::default()
    };

    let mut blooms = LeafGenerator::preset_flower(1);
    blooms.name = "2) Scarlet-Coral Hibiscus Trumpets (3D)".into();
    blooms.attachment = AttachmentTarget::Branch;
    blooms.count = 18;
    blooms.length = 12.5;
    blooms.width = 12.5;
    blooms.position_mode = PositionMode::Step;
    blooms.position_min = 95.0;
    blooms.position_max = 100.0;
    blooms.color_tint = [0.92, 0.14, 0.16];
    blooms.flower_style = FlowerStyle::Hibiscus;
    blooms.flower_petals = 5;
    blooms.flower_core_color = [0.98, 0.80, 0.14];
    blooms.texture = proc_tex_set("proc://flower/petal_hibiscus");
    p.leaves.push(blooms);

    p.macro_env.leaf_normal_transfer = 0.62;
    p
}

pub fn preset_bougainvillea() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bougainvillea".into();
    p.general.global_tree_scale = 240.0; // ~2.4m Mediterranean cascading shrub
    p.general.seed = 331;
    let bark = proc_tex_set("proc://bark/olive_gnarled");
    let leaf_tex = proc_tex_set("proc://leaf/camellia_glossy");
    let bract_tex = proc_tex_set("proc://flower/bougainvillea_bract");

    p.trunks[0] = TrunkGenerator {
        name: "1) Thorny Woody Bougainvillea Stems".into(),
        count: 5,
        sides: 7,
        segments: 12,
        length: 74.0,
        radius: 7.5,
        radius_curve: Curve::linear(1.0, 0.34),
        crinkliness: 18.0,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 58.0,
        base_flare: 12.0,
        bark_color: [0.38, 0.30, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Cascading Shrub Limbs".into(),
        count: 28,
        branchlet_count: 1,
        sides: 5,
        segments: 8,
        length: 48.0,
        radius: 52.0,
        position_min: 18.0,
        position_max: 96.0,
        pitch: 62.0,
        yaw_increment: 137.5,
        gravity: 24.0,
        seek_sun: 12.0,
        crinkliness: 14.0,
        bark_color: [0.36, 0.28, 0.20],
        texture: bark.clone(),
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Deep Green Bougainvillea Leaves".into(),
        count: 180,
        length: 18.0,
        width: 16.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 8.0,
        position_max: 90.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.42, 0.16],
        texture: leaf_tex.clone(),
        ..LeafGenerator::default()
    };

    let bracts = LeafGenerator {
        name: "2) Papery Magenta Bract Clusters".into(),
        kind: LeafKind::Flower,
        seed: 29,
        count: 135,
        sides: 2,
        segments: 2,
        length: 19.0,
        width: 18.0,
        bend: 20.0,
        fold: 18.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 38.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.92, 0.10, 0.56],
        texture: bract_tex.clone(),
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };
    p.leaves.push(bracts);

    let mut canes = VineGenerator::preset_creeper(0);
    canes.name = "1) Arching Bougainvillea Canes".into();
    canes.count = 10;
    canes.segments = 20;
    canes.sides = 5;
    canes.length_m = 2.35;
    canes.arch_height_m = 1.15;
    canes.radius_mm = 12.0;
    canes.crinkliness = 30.0;
    canes.leaves_per_vine = 16;
    canes.leaf_size_m = 0.22;
    canes.leaf_color = [0.18, 0.42, 0.16];
    canes.leaf_texture = leaf_tex;
    canes.flowers_per_vine = 12;
    canes.flower_size_m = 0.28;
    canes.flower_style = FlowerStyle::Card;
    canes.flower_color = [0.94, 0.12, 0.58];
    canes.flower_texture = bract_tex;
    canes.stem_color = [0.36, 0.28, 0.20];
    canes.stem_texture = bark;
    p.vines = vec![canes];

    p.macro_env.leaf_normal_transfer = 0.65;
    p
}

pub fn preset_jasmine_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Jasmine Bush".into();
    p.general.global_tree_scale = 150.0; // ~1.5m Star Jasmine shrub
    p.general.seed = 337;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Twining Jasmine Stems".into(),
        count: 8,
        sides: 6,
        segments: 11,
        length: 62.0,
        radius: 5.0,
        radius_curve: Curve::linear(1.0, 0.32),
        crinkliness: 16.0,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -28.0,
        turn_max: 28.0,
        position_randomize: 68.0,
        base_flare: 4.0,
        bark_color: [0.30, 0.25, 0.19],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Twining Jasmine Shoots".into(),
        count: 32,
        branchlet_count: 1,
        sides: 5,
        segments: 7,
        length: 42.0,
        radius: 50.0,
        position_min: 8.0,
        position_max: 96.0,
        pitch: 58.0,
        yaw_increment: 137.5,
        gravity: 16.0,
        seek_sun: 18.0,
        crinkliness: 12.0,
        bark_color: [0.26, 0.34, 0.18],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Star Jasmine Foliage".into(),
        count: 260,
        sides: 2,
        segments: 2,
        length: 19.0,
        width: 16.0,
        bend: 20.0,
        fold: 12.0,
        prune_overlap: 13.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 4.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.13, 0.36, 0.15],
        texture: proc_tex_set("proc://leaf/camellia_glossy"),
        ..LeafGenerator::default()
    };

    let mut stars = LeafGenerator::preset_flower(1);
    stars.name = "2) Snow-White Star Jasmine Blooms (3D)".into();
    stars.attachment = AttachmentTarget::Branch;
    stars.count = 68;
    stars.length = 6.0;
    stars.width = 6.0;
    stars.position_mode = PositionMode::Random;
    stars.position_min = 38.0;
    stars.position_max = 100.0;
    stars.color_tint = [0.99, 0.99, 0.96];
    stars.flower_style = FlowerStyle::Daisy;
    stars.flower_petals = 5;
    stars.flower_core_color = [0.94, 0.84, 0.24];
    stars.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(stars);

    p.macro_env.leaf_normal_transfer = 0.66;
    p
}

pub fn preset_oleander() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Oleander".into();
    p.general.global_tree_scale = 230.0; // ~2.3m upright Nerium oleander
    p.general.seed = 347;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Upright Oleander Stems".into(),
        count: 9,
        sides: 7,
        segments: 12,
        length: 76.0,
        radius: 6.2,
        radius_curve: Curve::linear(1.0, 0.38),
        crinkliness: 8.0,
        bend_min: -22.0,
        bend_max: 22.0,
        turn_min: -16.0,
        turn_max: 16.0,
        seek_sun: 18.0,
        position_randomize: 48.0,
        base_flare: 6.0,
        bark_color: [0.40, 0.36, 0.30],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Willow-Like Flowering Shoots".into(),
        count: 30,
        sides: 5,
        segments: 7,
        length: 42.0,
        radius: 52.0,
        position_min: 24.0,
        position_max: 96.0,
        pitch: 36.0,
        yaw_increment: 137.5,
        gravity: 8.0,
        seek_sun: 28.0,
        crinkliness: 6.0,
        bark_color: [0.34, 0.36, 0.24],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Narrow Lanceolate Oleander Leaves".into(),
        count: 250,
        sides: 1,
        segments: 3,
        length: 22.0,
        width: 12.0,
        bend: 22.0,
        fold: 10.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 14.0,
        position_max: 92.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.40, 0.20],
        texture: proc_tex_set("proc://leaf/eucalyptus_sickle"),
        ..LeafGenerator::default()
    };

    let mut clusters = LeafGenerator::preset_flower(1);
    clusters.name = "2) Rose-Pink Terminal Clusters (3D)".into();
    clusters.attachment = AttachmentTarget::Branch;
    clusters.count = 26;
    clusters.length = 10.2;
    clusters.width = 10.2;
    clusters.position_mode = PositionMode::Step;
    clusters.position_min = 95.0;
    clusters.position_max = 100.0;
    clusters.color_tint = [0.96, 0.56, 0.70];
    clusters.flower_style = FlowerStyle::Hydrangea;
    clusters.flower_petals = 8;
    clusters.flower_core_color = [0.98, 0.84, 0.88];
    clusters.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(clusters);

    p.macro_env.leaf_normal_transfer = 0.60;
    p
}

pub fn preset_holly_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Holly Bush".into();
    p.general.global_tree_scale = 220.0; // ~2.2m pyramidal Ilex aquifolium
    p.general.seed = 353;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Pyramidal Holly Stems".into(),
        count: 3,
        sides: 8,
        segments: 13,
        length: 86.0,
        radius: 9.0,
        radius_curve: Curve::linear(1.0, 0.16),
        crinkliness: 6.0,
        bend_min: -8.0,
        bend_max: 8.0,
        turn_min: -8.0,
        turn_max: 8.0,
        position_randomize: 26.0,
        base_flare: 18.0,
        bark_color: [0.36, 0.34, 0.30],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Pyramidal Evergreen Boughs".into(),
        count: 34,
        branchlet_count: 1,
        sides: 5,
        segments: 7,
        length: 44.0,
        length_curve: Curve::spruce_length(),
        radius: 54.0,
        position_mode: PositionMode::Whorl,
        position_min: 10.0,
        position_max: 96.0,
        pitch: 66.0,
        pitch_curve: Curve::linear(1.0, 0.58),
        gravity: 10.0,
        seek_sun: 12.0,
        crinkliness: 6.0,
        bark_color: [0.32, 0.32, 0.24],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Mirror-Gloss Spine-Toothed Holly Leaves".into(),
        count: 270,
        sides: 2,
        segments: 2,
        length: 20.0,
        width: 18.0,
        bend: 16.0,
        fold: 18.0,
        prune_overlap: 13.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 6.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.12, 0.34, 0.14],
        texture: proc_tex_set("proc://leaf/holly_spiny"),
        ..LeafGenerator::default()
    };

    let mut berries_a = MeshGenerator::default();
    berries_a.name = "1) Scarlet Holly Berries A".into();
    berries_a.attachment = AttachmentTarget::Branch;
    berries_a.primitive = PrimitiveType::Sphere;
    berries_a.primitive_sides = 8;
    berries_a.primitive_segments = 6;
    berries_a.count = 52;
    berries_a.scale = 13.0;
    berries_a.size_xyz = [22.0, 22.0, 22.0];
    berries_a.position_min = 22.0;
    berries_a.position_max = 92.0;
    berries_a.tint_color = [0.88, 0.06, 0.08];

    let mut berries_b = berries_a.clone();
    berries_b.name = "2) Scarlet Holly Berries B".into();
    berries_b.seed = 73;
    berries_b.count = 38;
    berries_b.scale = 11.5;
    berries_b.position_min = 26.0;
    berries_b.position_max = 90.0;
    berries_b.offset_xyz = [1.5, 1.0, 1.5];
    berries_b.tint_color = [0.80, 0.05, 0.07];

    p.meshes = vec![berries_a, berries_b];
    p.macro_env.leaf_normal_transfer = 0.72;
    p
}

pub fn preset_juniper_shrub() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Juniper Shrub".into();
    p.general.global_tree_scale = 85.0; // ~0.85m tall, wide sprawling Juniperus horizontalis
    p.general.seed = 359;
    let bark = proc_tex_set("proc://bark/pine_scaly");
    let needles = proc_tex_set("proc://leaf/blue_spruce_needles");

    p.trunks[0] = TrunkGenerator {
        name: "1) Low Creeping Juniper Stems".into(),
        count: 5,
        sides: 7,
        segments: 10,
        length: 54.0,
        radius: 10.5,
        radius_curve: Curve::linear(1.0, 0.32),
        crinkliness: 18.0,
        bend_min: 32.0,
        bend_max: 62.0,
        turn_min: -28.0,
        turn_max: 28.0,
        gravity: 16.0,
        position_randomize: 85.0,
        base_flare: 14.0,
        bark_color: [0.36, 0.26, 0.20],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Sprawling Prostrate Limbs".into(),
        count: 32,
        branchlet_count: 2,
        sides: 5,
        segments: 8,
        length: 92.0,
        length_curve: Curve::linear(1.0, 0.55),
        radius: 54.0,
        position_min: 8.0,
        position_max: 96.0,
        pitch: 76.0,
        yaw_increment: 137.5,
        gravity: 12.0,
        seek_sun: 14.0,
        crinkliness: 12.0,
        bark_color: [0.38, 0.28, 0.21],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Frosty Blue-Sage Juniper Needles".into(),
        count: 280,
        sides: 1,
        segments: 3,
        length: 34.0,
        width: 26.0,
        bend: 16.0,
        fold: 18.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 10.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.34, 0.54, 0.54],
        texture: needles.clone(),
        ..LeafGenerator::default()
    };

    let mut tips = p.leaves[0].clone();
    tips.name = "2) Outer Glaucous Plume Tips".into();
    tips.seed = 89;
    tips.attachment = AttachmentTarget::Branchlet;
    tips.count = 140;
    tips.length = 26.0;
    tips.width = 20.0;
    tips.color_tint = [0.40, 0.60, 0.60];
    tips.texture = needles;
    p.leaves.push(tips);

    let mut berries = MeshGenerator::default();
    berries.name = "1) Waxy Blue Juniper Berries".into();
    berries.attachment = AttachmentTarget::Branch;
    berries.primitive = PrimitiveType::Sphere;
    berries.primitive_sides = 7;
    berries.primitive_segments = 5;
    berries.count = 28;
    berries.scale = 19.0;
    berries.size_xyz = [18.0, 18.0, 18.0];
    berries.position_min = 30.0;
    berries.position_max = 90.0;
    berries.tint_color = [0.36, 0.48, 0.60];
    p.meshes = vec![berries];

    p.macro_env.leaf_normal_transfer = 0.70;
    p
}

// =========================================================================
// 20 PHOTOREALISTIC GARDEN, WILD & EXOTIC FLOWERS
// =========================================================================

/// HERO TURING-TEST SPECIMEN: Hybrid Tea Red Rose (*Rosa* 'Papa Meilland', ~0.60m tall).
pub fn preset_red_rose() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Red Rose".into();
    p.general.global_tree_scale = 60.0; // Authentic ~0.60m Hybrid Tea rose bush portrait
    p.general.seed = 367;
    let cane_tex = proc_tex_set("proc://bark/vine_green");
    let petal_tex = proc_tex_set("proc://flower/petal_velvet_veined");

    // Layer 0: Hero central thorny olive-burgundy rose cane + Layer 1: 2 gracefully curving companion canes
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Hero Central Rose Cane".into(),
            count: 1,
            sides: 10,
            segments: 16,
            length: 84.0,
            radius: 5.2,
            radius_curve: Curve::linear(1.0, 0.58),
            bellow: 10.0,
            bellow_freq: 7.0,
            radius_noise: 12.0,
            crinkliness: 11.0,
            bend_min: 11.0,
            bend_max: 18.0,
            turn_min: -10.0,
            turn_max: 10.0,
            sine: 12.0,
            sine_freq: 1.0,
            offset: [0.0, 0.0, 0.0],
            base_flare: 6.0,
            end_segment: EndCapMode::Tapered,
            bark_color: [0.24, 0.28, 0.13],
            texture: cane_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Companion Rose Canes".into(),
            count: 2,
            sides: 9,
            segments: 15,
            length: 76.0,
            length_mode: DistributionMode::Decrease,
            radius: 4.6,
            radius_curve: Curve::linear(1.0, 0.56),
            bellow: 9.0,
            bellow_freq: 6.0,
            radius_noise: 12.0,
            crinkliness: 11.0,
            bend_min: 20.0,
            bend_max: 30.0,
            turn_min: -16.0,
            turn_max: 16.0,
            sine: 10.0,
            sine_freq: 1.0,
            position_randomize: 96.0,
            base_flare: 5.0,
            end_segment: EndCapMode::Tapered,
            bark_color: [0.24, 0.28, 0.13],
            texture: cane_tex.clone(),
            ..TrunkGenerator::default()
        },
    ];

    // Authentic subtle downward-hooked reddish rose thorns along all 3 woody rose canes
    p.branches[0] = BranchGenerator {
        name: "1) Reddish Rose Thorns".into(),
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 99,
        count: 26,
        sides: 5,
        segments: 4,
        length: 3.2,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: true,
        radius: 18.0,
        radius_curve: Curve::taper_branch(),
        end_segment: EndCapMode::Tapered,
        position_mode: PositionMode::Step,
        position_min: 10.0,
        position_max: 84.0,
        pitch: 108.0,
        pitch_curve: Curve::constant(1.0),
        yaw_increment: 137.5,
        bend_min: 6.0,
        bend_max: 14.0,
        turn_min: -4.0,
        turn_max: 4.0,
        gravity: 18.0,
        seek_sun: 0.0,
        crinkliness: 0.0,
        flare_weld: true,
        flare_radius: 35.0,
        bark_color: [0.36, 0.16, 0.14],
        texture: cane_tex,
        ..BranchGenerator::default()
    };

    // Sculpted 3D curved glossy 5-leaflet serrated rose foliage framing right beneath the hero goblet rose
    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Serrated 5-Leaflet Rose Foliage".into(),
        count: 48,
        sides: 3,
        segments: 5,
        length: 32.0,
        width: 30.0,
        noise: 18.0,
        bend: 30.0,
        fold: 16.0,
        gravity: 14.0,
        seek_sun: 8.0,
        prune_overlap: 8.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 99,
        position_mode: PositionMode::Step,
        position_min: 14.0,
        position_max: 86.0,
        pitch: 56.0,
        pitch_variance: 24.0,
        yaw_variance: 180.0,
        roll: -90.0,
        roll_variance: 28.0,
        color_set_name: String::new(),
        color_tint: [0.54, 0.70, 0.48],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    // Hero central deeply-cupped velvety deep-crimson 'Papa Meilland' hybrid tea rose
    let mut hero_rose = LeafGenerator::preset_flower(1);
    hero_rose.name = "2) Hero Ruby-Crimson Hybrid Tea Rose (3D)".into();
    hero_rose.attachment = AttachmentTarget::Trunk;
    hero_rose.attachment_layer = 0;
    hero_rose.count = 1;
    hero_rose.length = 38.0;
    hero_rose.width = 38.0;
    hero_rose.noise = 0.0;
    hero_rose.position_mode = PositionMode::Step;
    hero_rose.position_min = 99.0;
    hero_rose.position_max = 100.0;
    hero_rose.color_tint = [0.56, 0.018, 0.040];
    hero_rose.flower_style = FlowerStyle::Rose;
    hero_rose.flower_petals = 9;
    hero_rose.flower_core_color = [0.10, 0.003, 0.008];
    hero_rose.texture = petal_tex.clone();

    // Two staggered slightly smaller companion crimson roses on curving side canes
    let mut companions = hero_rose.clone();
    companions.name = "3) Companion Ruby Rose Blooms (3D)".into();
    companions.seed = 43;
    companions.attachment_layer = 1;
    companions.count = 2;
    companions.length = 26.0;
    companions.width = 26.0;
    companions.noise = 16.0;
    companions.position_min = 99.0;
    companions.color_tint = [0.56, 0.018, 0.040];
    companions.flower_petals = 7;
    companions.flower_core_color = [0.10, 0.003, 0.008];
    companions.texture = petal_tex;

    p.leaves.push(hero_rose);
    p.leaves.push(companions);
    p.macro_env.leaf_normal_transfer = 0.45;
    p
}

pub fn preset_white_lily() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "White Lily".into();
    p.general.global_tree_scale = 95.0; // ~0.95m Lilium candidum
    p.general.seed = 373;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Upright Lily Stalks".into(),
        count: 5,
        sides: 7,
        segments: 12,
        length: 88.0,
        radius: 4.5,
        radius_curve: Curve::linear(1.0, 0.52),
        length_mode: DistributionMode::Randomize,
        bend_min: -14.0,
        bend_max: 14.0,
        turn_min: -12.0,
        turn_max: 12.0,
        position_randomize: 135.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.26, 0.48, 0.20],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Whorled Glossy Lily Leaves".into(),
        count: 85,
        sides: 2,
        segments: 3,
        length: 20.0,
        width: 9.0,
        bend: 32.0,
        fold: 16.0,
        pitch: 56.0,
        pitch_variance: 18.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 8.0,
        position_max: 78.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.46, 0.18],
        texture: proc_tex_set("proc://leaf/orchid_strap"),
        ..LeafGenerator::default()
    };

    let mut lilies = LeafGenerator::preset_flower(1);
    lilies.name = "2) Snow-White Lily Trumpets (3D)".into();
    lilies.attachment = AttachmentTarget::Trunk;
    lilies.count = 5;
    lilies.length = 19.0;
    lilies.width = 19.0;
    lilies.position_mode = PositionMode::Step;
    lilies.position_min = 98.5;
    lilies.position_max = 100.0;
    lilies.color_tint = [0.99, 0.99, 0.96];
    lilies.flower_style = FlowerStyle::Lily;
    lilies.flower_petals = 6;
    lilies.flower_core_color = [0.96, 0.58, 0.06];
    lilies.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(lilies);
    p
}

pub fn preset_dahlia() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Dahlia".into();
    p.general.global_tree_scale = 85.0; // ~0.85m Hero Dinnerplate Dahlia
    p.general.seed = 379;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Sturdy Dahlia Stems".into(),
        count: 5,
        sides: 7,
        segments: 11,
        length: 84.0,
        radius: 6.2,
        radius_curve: Curve::linear(1.0, 0.50),
        length_mode: DistributionMode::Randomize,
        bend_min: -22.0,
        bend_max: 22.0,
        turn_min: -16.0,
        turn_max: 16.0,
        position_randomize: 115.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.28, 0.44, 0.20],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Bushy Foliage Shoots".into(),
        count: 14,
        sides: 5,
        segments: 6,
        length: 36.0,
        radius: 52.0,
        position_min: 14.0,
        position_max: 72.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        seek_sun: 22.0,
        bark_color: [0.26, 0.44, 0.19],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Bushy Pinnate Dahlia Foliage".into(),
        count: 110,
        length: 32.0,
        width: 28.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 8.0,
        position_max: 92.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.42, 0.17],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut dahlias = LeafGenerator::preset_flower(1);
    dahlias.name = "2) Dinnerplate Dahlias (3D)".into();
    dahlias.attachment = AttachmentTarget::Trunk;
    dahlias.count = 5;
    dahlias.length = 26.0;
    dahlias.width = 26.0;
    dahlias.position_mode = PositionMode::Step;
    dahlias.position_min = 98.5;
    dahlias.position_max = 100.0;
    dahlias.color_tint = [0.88, 0.22, 0.24];
    dahlias.flower_style = FlowerStyle::Dahlia;
    dahlias.flower_petals = 16;
    dahlias.flower_core_color = [0.98, 0.72, 0.12];
    dahlias.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(dahlias);

    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_chrysanthemum() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Chrysanthemum".into();
    p.general.global_tree_scale = 55.0; // ~0.55m tight Autumn Garden Mum dome
    p.general.seed = 383;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let petal_tex = proc_tex_set("proc://flower/petal_velvet_veined");

    p.trunks[0] = TrunkGenerator {
        name: "1) Dome Mum Stems".into(),
        count: 10,
        sides: 5,
        segments: 8,
        length: 72.0,
        radius: 5.5,
        radius_curve: Curve::linear(1.0, 0.45),
        bend_min: -42.0,
        bend_max: 42.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 64.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.24, 0.40, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Outer Dome Shoots".into(),
        count: 14,
        sides: 5,
        segments: 6,
        length: 44.0,
        radius: 50.0,
        position_min: 22.0,
        position_max: 94.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        seek_sun: 24.0,
        bark_color: [0.24, 0.42, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Lobed Dark Mum Foliage".into(),
        count: 160,
        length: 28.0,
        width: 26.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 8.0,
        position_max: 86.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.36, 0.15],
        texture: proc_tex_set("proc://leaf/tomato_pinnate"),
        ..LeafGenerator::default()
    };

    // 14 golden-amber + 10 burnt-copper = 24 rich autumn garden mum blooms at shoot tips
    let mut amber = LeafGenerator::preset_flower(1);
    amber.name = "2) Golden-Amber Mums (3D)".into();
    amber.attachment = AttachmentTarget::Branch;
    amber.count = 14;
    amber.length = 17.5;
    amber.width = 17.5;
    amber.position_mode = PositionMode::Step;
    amber.position_min = 96.5;
    amber.position_max = 100.0;
    amber.color_tint = [0.95, 0.64, 0.10];
    amber.flower_style = FlowerStyle::Dahlia;
    amber.flower_petals = 14;
    amber.flower_core_color = [0.74, 0.30, 0.06];
    amber.texture = petal_tex.clone();

    let mut copper = amber.clone();
    copper.name = "3) Burnt-Copper Mums (3D)".into();
    copper.seed = 67;
    copper.attachment = AttachmentTarget::Trunk;
    copper.count = 10;
    copper.length = 18.5;
    copper.width = 18.5;
    copper.position_min = 97.0;
    copper.color_tint = [0.82, 0.30, 0.08];
    copper.flower_core_color = [0.96, 0.72, 0.14];
    copper.texture = petal_tex;

    p.leaves.push(amber);
    p.leaves.push(copper);
    p.macro_env.leaf_normal_transfer = 0.64;
    p
}

pub fn preset_red_tulip() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Red Tulip".into();
    p.general.global_tree_scale = 48.0; // ~0.48m cluster of 9 crimson Tulipa
    p.general.seed = 389;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Smooth Tulip Stalks".into(),
        count: 9,
        sides: 7,
        segments: 10,
        length: 84.0,
        radius: 4.8,
        radius_curve: Curve::linear(1.0, 0.72),
        length_mode: DistributionMode::Randomize,
        bend_min: -10.0,
        bend_max: 10.0,
        turn_min: -8.0,
        turn_max: 8.0,
        position_randomize: 210.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.24, 0.48, 0.28],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Glaucous Blue-Green Strap Leaves".into(),
        count: 24,
        sides: 2,
        segments: 5,
        length: 62.0,
        width: 20.0,
        bend: 26.0,
        fold: 24.0,
        pitch: 24.0,
        pitch_variance: 14.0,
        seek_sun: 55.0,
        gravity: 10.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 12.0,
        color_set_name: String::new(),
        color_tint: [0.26, 0.50, 0.34],
        texture: proc_tex_set("proc://leaf/orchid_strap"),
        ..LeafGenerator::default()
    };

    let mut tulips = LeafGenerator::preset_flower(1);
    tulips.name = "2) Crimson Tulip Goblets (3D)".into();
    tulips.attachment = AttachmentTarget::Trunk;
    tulips.count = 9;
    tulips.length = 23.5;
    tulips.width = 23.5;
    tulips.position_mode = PositionMode::Step;
    tulips.position_min = 98.5;
    tulips.position_max = 100.0;
    tulips.color_tint = [0.86, 0.08, 0.14];
    tulips.flower_style = FlowerStyle::Tulip;
    tulips.flower_petals = 6;
    tulips.flower_core_color = [0.14, 0.10, 0.08];
    tulips.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(tulips);
    p
}

/// HERO TURING-TEST SPECIMEN: Organic Spring Garden Drift of 11 Daffodils (*Narcissus pseudonarcissus*, ~0.46m tall).
pub fn preset_daffodil() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Daffodil".into();
    p.general.global_tree_scale = 46.0; // Authentic ~0.46m spring Narcissus pseudonarcissus drift
    p.general.seed = 397;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let strap_tex = proc_tex_set("proc://leaf/meadow_grass");

    // 11 glaucous blue-green daffodil scapes with gentle outward fanning & subtle organic curvature
    p.trunks[0] = TrunkGenerator {
        name: "1) Glaucous Arching Daffodil Scapes".into(),
        count: 11,
        sides: 8,
        segments: 16,
        length: 88.0,
        radius: 10.5,
        radius_curve: Curve::linear(1.0, 0.62),
        flatten: 22.0,
        length_mode: DistributionMode::Randomize,
        crinkliness: 5.0,
        bend_min: -24.0,
        bend_max: 28.0,
        turn_min: -18.0,
        turn_max: 18.0,
        sine: 10.0,
        sine_freq: 0.9,
        gravity: 12.0,
        position_randomize: 260.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.28, 0.54, 0.34],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    // 68 slender deeply U-channeled sunlit glaucous-emerald strap leaves arching gracefully outward
    p.leaves[0] = LeafGenerator {
        name: "1) Sunlit Glaucous-Emerald Strap Leaves".into(),
        count: 68,
        sides: 4,
        segments: 6,
        length: 68.0,
        width: 7.5,
        noise: 24.0,
        bend: 52.0,
        fold: 38.0,
        pitch: 24.0,
        pitch_variance: 24.0,
        yaw_variance: 180.0,
        roll: -90.0,
        roll_variance: 42.0,
        seek_sun: 10.0,
        gravity: 16.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 6.0,
        color_set_name: String::new(),
        color_tint: [0.36, 0.66, 0.42],
        texture: strap_tex.clone(),
        ..LeafGenerator::default()
    };

    // 10 subtle older straw-tipped lower strap leaves for genuine outdoor botanical imperfection
    let aged_leaves = LeafGenerator {
        name: "2) Aging Straw-Tipped Lower Strap Leaves".into(),
        seed: 59,
        count: 10,
        sides: 4,
        segments: 6,
        length: 52.0,
        width: 7.0,
        noise: 22.0,
        bend: 62.0,
        fold: 36.0,
        pitch: 42.0,
        pitch_variance: 18.0,
        yaw_variance: 180.0,
        roll: -90.0,
        roll_variance: 38.0,
        seek_sun: 0.0,
        gravity: 24.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 4.0,
        color_set_name: String::new(),
        color_tint: [0.58, 0.54, 0.26],
        texture: strap_tex,
        ..LeafGenerator::default()
    };

    // 11 luminous backlit golden-cream Narcissus blooms facing organically outward/forward toward sun & camera
    let mut daffodils = LeafGenerator::preset_flower(2);
    daffodils.name = "3) Luminous Golden-Cream Daffodils (3D)".into();
    daffodils.attachment = AttachmentTarget::Trunk;
    daffodils.count = 11;
    daffodils.length = 26.0;
    daffodils.width = 26.0;
    daffodils.noise = 10.0;
    daffodils.position_mode = PositionMode::Step;
    daffodils.position_min = 99.0;
    daffodils.position_max = 100.0;
    daffodils.pitch = 58.0;
    daffodils.pitch_variance = 18.0;
    daffodils.yaw = 0.0;
    daffodils.yaw_variance = 78.0;
    daffodils.color_tint = [1.0, 0.96, 0.56];
    daffodils.flower_style = FlowerStyle::Daffodil;
    daffodils.flower_petals = 6;
    daffodils.flower_core_color = [1.0, 0.80, 0.04];
    daffodils.texture = proc_tex_set("proc://flower/petal_velvet_veined");

    p.leaves.push(aged_leaves);
    p.leaves.push(daffodils);

    p.macro_env.leaf_normal_transfer = 0.42;
    p
}

pub fn preset_bearded_iris() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bearded Iris".into();
    p.general.global_tree_scale = 82.0; // ~0.82m Iris germanica
    p.general.seed = 401;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Tall Iris Flower Stalks".into(),
        count: 5,
        sides: 7,
        segments: 11,
        length: 88.0,
        radius: 4.8,
        radius_curve: Curve::linear(1.0, 0.56),
        length_mode: DistributionMode::Randomize,
        bend_min: -10.0,
        bend_max: 10.0,
        turn_min: -8.0,
        turn_max: 8.0,
        position_randomize: 130.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.30, 0.48, 0.36],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Glaucous Sword-Shaped Leaf Fan".into(),
        count: 26,
        sides: 2,
        segments: 5,
        length: 66.0,
        width: 14.0,
        bend: 12.0,
        fold: 18.0,
        pitch: 14.0,
        pitch_variance: 14.0,
        seek_sun: 82.0,
        gravity: 0.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 6.0,
        color_set_name: String::new(),
        color_tint: [0.34, 0.54, 0.46],
        texture: proc_tex_set("proc://leaf/snake_leaf"),
        ..LeafGenerator::default()
    };

    let mut irises = LeafGenerator::preset_flower(1);
    irises.name = "2) Royal-Violet Bearded Irises (3D)".into();
    irises.attachment = AttachmentTarget::Trunk;
    irises.count = 5;
    irises.length = 19.5;
    irises.width = 19.5;
    irises.position_mode = PositionMode::Step;
    irises.position_min = 98.0;
    irises.position_max = 100.0;
    irises.color_tint = [0.36, 0.14, 0.72];
    irises.flower_style = FlowerStyle::Iris;
    irises.flower_petals = 6;
    irises.flower_core_color = [0.98, 0.74, 0.08]; // Golden fuzzy beard
    irises.texture = proc_tex_set("proc://flower/petal_iris_bearded");
    p.leaves.push(irises);
    p
}

pub fn preset_blue_delphinium() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Blue Delphinium".into();
    p.general.global_tree_scale = 145.0; // ~1.45m architectural Delphinium elatum
    p.general.seed = 409;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Tall Cottage Delphinium Stalks".into(),
        count: 5,
        sides: 7,
        segments: 14,
        length: 92.0,
        radius: 4.2,
        radius_curve: Curve::linear(1.0, 0.32),
        length_mode: DistributionMode::Randomize,
        bend_min: -8.0,
        bend_max: 8.0,
        turn_min: -6.0,
        turn_max: 6.0,
        position_randomize: 115.0,
        base_flare: 0.0,
        bark_color: [0.26, 0.48, 0.22],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Basal Palmate Delphinium Foliage".into(),
        count: 48,
        length: 24.0,
        width: 24.0,
        pitch: 62.0,
        bend: 28.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 32.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.46, 0.19],
        texture: proc_tex_set("proc://leaf/grape_palmate"),
        ..LeafGenerator::default()
    };

    let spires = LeafGenerator {
        name: "2) Cobalt-Blue Delphinium Spires".into(),
        kind: LeafKind::Flower,
        seed: 17,
        count: 5,
        sides: 1,
        segments: 4,
        length: 54.0,
        width: 14.0,
        pitch: 3.0,
        pitch_variance: 3.0,
        bend: 4.0,
        gravity: 0.0,
        seek_sun: 85.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_mode: PositionMode::Step,
        position_min: 48.0,
        position_max: 50.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.34, 0.92],
        texture: proc_tex_set("proc://flower/delphinium_spire"),
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };

    let mut upper_buds = LeafGenerator::preset_flower(2);
    upper_buds.name = "3) Upper Cobalt Spire Buds (3D)".into();
    upper_buds.seed = 37;
    upper_buds.attachment = AttachmentTarget::Trunk;
    upper_buds.count = 25;
    upper_buds.length = 7.5;
    upper_buds.width = 7.5;
    upper_buds.length_curve = Curve::linear(1.0, 0.52);
    upper_buds.width_curve = Curve::linear(1.0, 0.52);
    upper_buds.position_mode = PositionMode::Step;
    upper_buds.position_min = 62.0;
    upper_buds.position_max = 98.0;
    upper_buds.color_tint = [0.16, 0.32, 0.90];
    upper_buds.flower_style = FlowerStyle::Bell;
    upper_buds.flower_core_color = [0.96, 0.96, 0.98];
    upper_buds.texture = proc_tex_set("proc://flower/petal_velvet_veined");

    p.leaves.push(spires);
    p.leaves.push(upper_buds);
    p
}

pub fn preset_foxglove() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Foxglove".into();
    p.general.global_tree_scale = 125.0; // ~1.25m woodland Digitalis purpurea
    p.general.seed = 419;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Arching Foxglove Spires".into(),
        count: 4,
        sides: 7,
        segments: 14,
        length: 92.0,
        radius: 4.5,
        radius_curve: Curve::linear(1.0, 0.28),
        length_mode: DistributionMode::Randomize,
        bend_min: 14.0,
        bend_max: 24.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 110.0,
        base_flare: 0.0,
        bark_color: [0.28, 0.44, 0.24],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Soft Woolly Basal Rosette".into(),
        count: 34,
        sides: 2,
        segments: 3,
        length: 26.0,
        width: 16.0,
        pitch: 66.0,
        bend: 34.0,
        fold: 14.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 22.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.48, 0.26],
        texture: proc_tex_set("proc://leaf/sage_velvet"),
        ..LeafGenerator::default()
    };

    let mut bells = LeafGenerator::preset_flower(1);
    bells.name = "2) Speckled Rose-Purple Foxglove Bells (3D)".into();
    bells.attachment = AttachmentTarget::Trunk;
    bells.count = 68;
    bells.length = 9.2;
    bells.width = 9.2;
    bells.length_curve = Curve::linear(1.0, 0.48);
    bells.width_curve = Curve::linear(1.0, 0.48);
    bells.position_mode = PositionMode::Step;
    bells.position_min = 44.0;
    bells.position_max = 98.0;
    bells.color_tint = [0.76, 0.22, 0.54];
    bells.flower_style = FlowerStyle::Bell;
    bells.flower_core_color = [0.96, 0.84, 0.90];
    bells.texture = proc_tex_set("proc://flower/petal_orchid_speckled");
    p.leaves.push(bells);
    p
}

pub fn preset_lupine() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Lupine".into();
    p.general.global_tree_scale = 90.0; // ~0.90m Lupinus polyphyllus
    p.general.seed = 421;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    // Two stem groups for lush indigo-violet + rose-pink Russell Lupine cottage palette
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Indigo Lupine Stalks".into(),
            count: 3,
            sides: 6,
            segments: 10,
            length: 62.0,
            radius: 5.0,
            radius_curve: Curve::linear(1.0, 0.55),
            length_mode: DistributionMode::Randomize,
            bend_min: -10.0,
            bend_max: 10.0,
            turn_min: -10.0,
            turn_max: 10.0,
            position_randomize: 140.0,
            base_flare: 0.0,
            bark_color: [0.24, 0.46, 0.20],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Rose-Pink Lupine Stalks".into(),
            count: 3,
            sides: 6,
            segments: 10,
            length: 56.0,
            radius: 4.8,
            radius_curve: Curve::linear(1.0, 0.55),
            length_mode: DistributionMode::Randomize,
            bend_min: -12.0,
            bend_max: 12.0,
            turn_min: -10.0,
            turn_max: 10.0,
            position_randomize: 160.0,
            base_flare: 0.0,
            bark_color: [0.26, 0.48, 0.22],
            texture: stem_tex,
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Palmate Lupine Basal Foliage".into(),
        count: 56,
        length: 26.0,
        width: 26.0,
        pitch: 58.0,
        bend: 26.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 99,
        position_min: 2.0,
        position_max: 44.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.48, 0.22],
        texture: proc_tex_set("proc://leaf/grape_palmate"),
        ..LeafGenerator::default()
    };

    let mut indigo_spikes = LeafGenerator::preset_flower(1);
    indigo_spikes.name = "2) Indigo-Violet Lupine Spikes (3D)".into();
    indigo_spikes.attachment = AttachmentTarget::Trunk;
    indigo_spikes.attachment_layer = 0;
    indigo_spikes.count = 3;
    indigo_spikes.length = 38.0;
    indigo_spikes.width = 34.0;
    indigo_spikes.position_mode = PositionMode::Step;
    indigo_spikes.position_min = 96.0;
    indigo_spikes.position_max = 100.0;
    indigo_spikes.color_tint = [0.34, 0.20, 0.78];
    indigo_spikes.flower_style = FlowerStyle::LavenderSpike;
    indigo_spikes.flower_petals = 10;
    indigo_spikes.flower_core_color = [0.58, 0.44, 0.94];

    let mut rose_spikes = indigo_spikes.clone();
    rose_spikes.name = "3) Rose-Pink Lupine Spikes (3D)".into();
    rose_spikes.seed = 51;
    rose_spikes.attachment_layer = 1;
    rose_spikes.length = 35.0;
    rose_spikes.width = 32.0;
    rose_spikes.color_tint = [0.88, 0.28, 0.58];
    rose_spikes.flower_core_color = [0.98, 0.72, 0.84];

    p.leaves.push(indigo_spikes);
    p.leaves.push(rose_spikes);
    p
}

pub fn preset_marigold() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Marigold".into();
    p.general.global_tree_scale = 45.0; // ~0.45m French/African Tagetes
    p.general.seed = 431;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let petal_tex = proc_tex_set("proc://flower/petal_velvet_veined");

    p.trunks[0] = TrunkGenerator {
        name: "1) Bushy Marigold Stems".into(),
        count: 6,
        sides: 6,
        segments: 8,
        length: 68.0,
        radius: 5.5,
        radius_curve: Curve::linear(1.0, 0.46),
        bend_min: -30.0,
        bend_max: 30.0,
        turn_min: -22.0,
        turn_max: 22.0,
        position_randomize: 65.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.22, 0.42, 0.16],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Flowering Tagetes Shoots".into(),
        count: 10,
        sides: 5,
        segments: 6,
        length: 44.0,
        radius: 50.0,
        position_min: 20.0,
        position_max: 94.0,
        pitch: 52.0,
        yaw_increment: 137.5,
        seek_sun: 24.0,
        bark_color: [0.22, 0.44, 0.16],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Feathery Deep-Green Foliage".into(),
        count: 130,
        length: 32.0,
        width: 26.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 6.0,
        position_max: 86.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.40, 0.14],
        texture: proc_tex_set("proc://leaf/carrot_feathery"),
        ..LeafGenerator::default()
    };

    // 10 tangerine-orange + 6 golden = 16 glowing ruffled marigold pompons
    let mut orange = LeafGenerator::preset_flower(1);
    orange.name = "2) Tangerine Marigolds (3D)".into();
    orange.attachment = AttachmentTarget::Branch;
    orange.count = 10;
    orange.length = 18.5;
    orange.width = 18.5;
    orange.position_mode = PositionMode::Step;
    orange.position_min = 96.5;
    orange.position_max = 100.0;
    orange.color_tint = [0.98, 0.44, 0.04];
    orange.flower_style = FlowerStyle::Dahlia;
    orange.flower_petals = 16;
    orange.flower_core_color = [0.96, 0.72, 0.06];
    orange.texture = petal_tex.clone();

    let mut gold = orange.clone();
    gold.name = "3) Golden Marigolds (3D)".into();
    gold.seed = 47;
    gold.attachment = AttachmentTarget::Trunk;
    gold.count = 6;
    gold.length = 19.5;
    gold.width = 19.5;
    gold.position_min = 97.5;
    gold.color_tint = [0.99, 0.72, 0.04];
    gold.flower_core_color = [0.94, 0.38, 0.04];
    gold.texture = petal_tex;

    p.leaves.push(orange);
    p.leaves.push(gold);
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_gerbera_daisy() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Gerbera Daisy".into();
    p.general.global_tree_scale = 46.0; // ~0.46m Gerbera jamesonii
    p.general.seed = 433;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let petal_tex = proc_tex_set("proc://flower/petal_velvet_veined");

    p.trunks = vec![
        TrunkGenerator {
            name: "1) Coral Gerbera Scapes".into(),
            count: 4,
            sides: 7,
            segments: 10,
            length: 88.0,
            radius: 4.8,
            radius_curve: Curve::linear(1.0, 0.65),
            length_mode: DistributionMode::Randomize,
            bend_min: -16.0,
            bend_max: 16.0,
            turn_min: -12.0,
            turn_max: 12.0,
            position_randomize: 175.0,
            base_flare: 0.0,
            end_segment: EndCapMode::Caped,
            bark_color: [0.28, 0.50, 0.22],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Sunny Gerbera Scapes".into(),
            count: 3,
            sides: 7,
            segments: 10,
            length: 82.0,
            radius: 4.6,
            radius_curve: Curve::linear(1.0, 0.65),
            length_mode: DistributionMode::Randomize,
            bend_min: -18.0,
            bend_max: 18.0,
            turn_min: -12.0,
            turn_max: 12.0,
            position_randomize: 195.0,
            base_flare: 0.0,
            end_segment: EndCapMode::Caped,
            bark_color: [0.28, 0.52, 0.22],
            texture: stem_tex,
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Lobed Basal Leaf Rosette".into(),
        count: 26,
        sides: 2,
        segments: 3,
        length: 44.0,
        width: 24.0,
        pitch: 72.0,
        bend: 34.0,
        fold: 12.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 99,
        position_min: 1.0,
        position_max: 12.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.46, 0.18],
        texture: proc_tex_set("proc://leaf/tomato_pinnate"),
        ..LeafGenerator::default()
    };

    let mut coral = LeafGenerator::preset_flower(1);
    coral.name = "2) Coral-Pink Gerbera Daisies (3D)".into();
    coral.attachment = AttachmentTarget::Trunk;
    coral.attachment_layer = 0;
    coral.count = 4;
    coral.length = 27.0;
    coral.width = 27.0;
    coral.position_mode = PositionMode::Step;
    coral.position_min = 98.5;
    coral.position_max = 100.0;
    coral.color_tint = [0.98, 0.30, 0.44];
    coral.flower_style = FlowerStyle::Daisy;
    coral.flower_petals = 24;
    coral.flower_core_color = [0.22, 0.16, 0.08];
    coral.texture = petal_tex.clone();

    let mut sunny = coral.clone();
    sunny.name = "3) Sunny-Yellow Gerbera Daisies (3D)".into();
    sunny.seed = 59;
    sunny.attachment_layer = 1;
    sunny.count = 3;
    sunny.length = 26.0;
    sunny.width = 26.0;
    sunny.color_tint = [0.99, 0.80, 0.10];
    sunny.flower_core_color = [0.46, 0.28, 0.06];
    sunny.texture = petal_tex;

    p.leaves.push(coral);
    p.leaves.push(sunny);
    p
}

pub fn preset_carnation() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Carnation".into();
    p.general.global_tree_scale = 52.0; // ~0.52m Dianthus caryophyllatus
    p.general.seed = 439;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Jointed Blue-Green Carnation Stems".into(),
        count: 9,
        sides: 6,
        segments: 12,
        length: 84.0,
        radius: 4.0,
        radius_curve: Curve::linear(1.0, 0.60),
        bellow: 16.0,
        bellow_freq: 6.0, // Signature swollen Dianthus stem nodes
        length_mode: DistributionMode::Randomize,
        bend_min: -18.0,
        bend_max: 18.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 155.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.32, 0.52, 0.42],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Narrow Grass-Like Glaucous Leaves".into(),
        count: 72,
        length: 34.0,
        width: 14.0,
        bend: 28.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 4.0,
        position_max: 68.0,
        color_set_name: String::new(),
        color_tint: [0.34, 0.54, 0.46],
        texture: proc_tex_set("proc://leaf/lavender_needles"),
        ..LeafGenerator::default()
    };

    let mut blooms = LeafGenerator::preset_flower(1);
    blooms.name = "2) Frilled Pink-Crimson Carnations (3D)".into();
    blooms.attachment = AttachmentTarget::Trunk;
    blooms.count = 9;
    blooms.length = 17.5;
    blooms.width = 17.5;
    blooms.position_mode = PositionMode::Step;
    blooms.position_min = 97.5;
    blooms.position_max = 100.0;
    blooms.color_tint = [0.94, 0.24, 0.46];
    blooms.flower_style = FlowerStyle::Peony;
    blooms.flower_petals = 12;
    blooms.flower_core_color = [0.76, 0.10, 0.30];
    blooms.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(blooms);
    p
}

pub fn preset_anemone() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Anemone".into();
    p.general.global_tree_scale = 38.0; // ~0.38m Poppy Anemone coronaria
    p.general.seed = 443;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let petal_tex = proc_tex_set("proc://flower/petal_poppy_blotch");

    p.trunks = vec![
        TrunkGenerator {
            name: "1) Cobalt Anemone Stems".into(),
            count: 4,
            sides: 6,
            segments: 10,
            length: 84.0,
            radius: 4.5,
            radius_curve: Curve::linear(1.0, 0.58),
            length_mode: DistributionMode::Randomize,
            bend_min: -18.0,
            bend_max: 18.0,
            turn_min: -14.0,
            turn_max: 14.0,
            position_randomize: 185.0,
            base_flare: 0.0,
            end_segment: EndCapMode::Caped,
            bark_color: [0.26, 0.48, 0.20],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Scarlet Anemone Stems".into(),
            count: 3,
            sides: 6,
            segments: 10,
            length: 80.0,
            radius: 4.4,
            radius_curve: Curve::linear(1.0, 0.58),
            length_mode: DistributionMode::Randomize,
            bend_min: -20.0,
            bend_max: 20.0,
            turn_min: -14.0,
            turn_max: 14.0,
            position_randomize: 205.0,
            base_flare: 0.0,
            end_segment: EndCapMode::Caped,
            bark_color: [0.26, 0.46, 0.20],
            texture: stem_tex,
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Feathery Basal Anemone Leaves".into(),
        count: 42,
        length: 36.0,
        width: 28.0,
        pitch: 64.0,
        bend: 34.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 99,
        position_min: 2.0,
        position_max: 28.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.46, 0.18],
        texture: proc_tex_set("proc://leaf/carrot_feathery"),
        ..LeafGenerator::default()
    };

    let mut cobalt = LeafGenerator::preset_flower(1);
    cobalt.name = "2) Velvety Cobalt-Blue Anemones (3D)".into();
    cobalt.attachment = AttachmentTarget::Trunk;
    cobalt.attachment_layer = 0;
    cobalt.count = 4;
    cobalt.length = 26.0;
    cobalt.width = 26.0;
    cobalt.position_mode = PositionMode::Step;
    cobalt.position_min = 97.5;
    cobalt.position_max = 100.0;
    cobalt.color_tint = [0.18, 0.24, 0.88];
    cobalt.flower_style = FlowerStyle::Poppy;
    cobalt.flower_petals = 6;
    cobalt.flower_core_color = [0.05, 0.04, 0.06];
    cobalt.texture = petal_tex.clone();

    let mut scarlet = cobalt.clone();
    scarlet.name = "3) Scarlet Anemones (3D)".into();
    scarlet.seed = 63;
    scarlet.attachment_layer = 1;
    scarlet.count = 3;
    scarlet.length = 25.5;
    scarlet.width = 25.5;
    scarlet.color_tint = [0.92, 0.10, 0.14];
    scarlet.texture = petal_tex;

    p.leaves.push(cobalt);
    p.leaves.push(scarlet);
    p
}

pub fn preset_protea_king() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "King Protea".into();
    p.general.global_tree_scale = 115.0; // ~1.15m South African Protea cynaroides
    p.general.seed = 449;
    let bark = proc_tex_set("proc://bark/sakura_lenticel");
    let leaf_tex = proc_tex_set("proc://leaf/camellia_glossy");

    p.trunks[0] = TrunkGenerator {
        name: "1) Stout Woody Reddish Protea Stems".into(),
        count: 4,
        sides: 8,
        segments: 12,
        length: 80.0,
        radius: 8.5,
        radius_curve: Curve::linear(1.0, 0.58),
        length_mode: DistributionMode::Randomize,
        crinkliness: 8.0,
        bend_min: -22.0,
        bend_max: 22.0,
        turn_min: -18.0,
        turn_max: 18.0,
        position_randomize: 135.0,
        base_flare: 10.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.46, 0.24, 0.20],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Woody Side Shoots".into(),
        count: 10,
        sides: 6,
        segments: 6,
        length: 34.0,
        radius: 56.0,
        position_min: 18.0,
        position_max: 74.0,
        pitch: 48.0,
        yaw_increment: 137.5,
        seek_sun: 22.0,
        bark_color: [0.44, 0.24, 0.20],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Leathery Oval Stem Foliage".into(),
        count: 95,
        sides: 2,
        segments: 2,
        length: 22.0,
        width: 17.0,
        pitch: 44.0,
        bend: 16.0,
        fold: 12.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 12.0,
        position_max: 86.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.40, 0.22],
        texture: leaf_tex.clone(),
        ..LeafGenerator::default()
    };

    let mut shoot_leaves = p.leaves[0].clone();
    shoot_leaves.name = "2) Side Shoot Protea Leaves".into();
    shoot_leaves.seed = 31;
    shoot_leaves.attachment = AttachmentTarget::Branch;
    shoot_leaves.count = 45;
    shoot_leaves.position_min = 10.0;
    shoot_leaves.position_max = 96.0;
    shoot_leaves.texture = leaf_tex;

    let mut crowns = LeafGenerator::preset_flower(2);
    crowns.name = "3) Silvery-Pink King Protea Crowns (3D)".into();
    crowns.attachment = AttachmentTarget::Trunk;
    crowns.count = 4;
    crowns.length = 24.0;
    crowns.width = 24.0;
    crowns.position_mode = PositionMode::Step;
    crowns.position_min = 98.5;
    crowns.position_max = 100.0;
    crowns.color_tint = [0.92, 0.56, 0.68];
    crowns.flower_style = FlowerStyle::Protea;
    crowns.flower_petals = 16;
    crowns.flower_core_color = [0.96, 0.90, 0.86];
    crowns.texture = proc_tex_set("proc://flower/petal_velvet_veined");

    p.leaves.push(shoot_leaves);
    p.leaves.push(crowns);
    p
}

pub fn preset_calla_lily() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Calla Lily".into();
    p.general.global_tree_scale = 78.0; // ~0.78m Zantedeschia aethiopica
    p.general.seed = 457;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Fleshy Calla Scapes".into(),
        count: 7,
        sides: 8,
        segments: 12,
        length: 84.0,
        radius: 5.5,
        radius_curve: Curve::linear(1.0, 0.64),
        length_mode: DistributionMode::Randomize,
        bend_min: -14.0,
        bend_max: 14.0,
        turn_min: -10.0,
        turn_max: 10.0,
        position_randomize: 145.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.22, 0.48, 0.20],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Arrow-Shaped Emerald Foliage".into(),
        count: 26,
        sides: 2,
        segments: 4,
        length: 44.0,
        width: 30.0,
        pitch: 34.0,
        pitch_variance: 18.0,
        bend: 32.0,
        fold: 18.0,
        seek_sun: 42.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 24.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.44, 0.18],
        texture: proc_tex_set("proc://leaf/philodendron_velvet"),
        ..LeafGenerator::default()
    };

    let mut spathes = LeafGenerator::preset_flower(1);
    spathes.name = "2) Ivory Calla Lily Spathes (3D)".into();
    spathes.attachment = AttachmentTarget::Trunk;
    spathes.count = 7;
    spathes.length = 22.0;
    spathes.width = 20.0;
    spathes.position_mode = PositionMode::Step;
    spathes.position_min = 98.5;
    spathes.position_max = 100.0;
    spathes.color_tint = [0.99, 0.98, 0.94];
    spathes.flower_style = FlowerStyle::CallaLily;
    spathes.flower_petals = 1;
    spathes.flower_core_color = [0.98, 0.76, 0.08]; // Golden spadix
    spathes.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(spathes);
    p
}

pub fn preset_bleeding_heart() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bleeding Heart".into();
    p.general.global_tree_scale = 68.0; // ~0.68m Lamprocapnos spectabilis
    p.general.seed = 461;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Arching Weeping Stems".into(),
        count: 5,
        sides: 6,
        segments: 14,
        length: 92.0,
        radius: 4.5,
        radius_curve: Curve::linear(1.0, 0.36),
        bend_min: 44.0,
        bend_max: 62.0,
        turn_min: -16.0,
        turn_max: 16.0,
        gravity: 34.0,
        position_randomize: 85.0,
        base_flare: 0.0,
        bark_color: [0.34, 0.44, 0.28],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Ferny Blue-Green Compound Foliage".into(),
        count: 58,
        length: 34.0,
        width: 28.0,
        pitch: 58.0,
        bend: 32.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 4.0,
        position_max: 44.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.48, 0.34],
        texture: proc_tex_set("proc://leaf/carrot_feathery"),
        ..LeafGenerator::default()
    };

    let mut lockets = LeafGenerator::preset_flower(1);
    lockets.name = "2) Dangling Rose-Pink Heart Lockets (3D)".into();
    lockets.attachment = AttachmentTarget::Trunk;
    lockets.count = 45;
    lockets.length = 11.5;
    lockets.width = 11.5;
    lockets.length_curve = Curve::linear(1.0, 0.58);
    lockets.width_curve = Curve::linear(1.0, 0.58);
    lockets.position_mode = PositionMode::Step;
    lockets.position_min = 44.0;
    lockets.position_max = 98.0;
    lockets.color_tint = [0.96, 0.34, 0.58];
    lockets.flower_style = FlowerStyle::BleedingHeart;
    lockets.flower_core_color = [0.99, 0.98, 0.98]; // White protruding inner drop
    lockets.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(lockets);
    p
}

pub fn preset_snowdrop() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Snowdrop".into();
    p.general.global_tree_scale = 22.0; // ~0.22m early-spring Galanthus nivalis
    p.general.seed = 463;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Delicate Arching Snowdrop Scapes".into(),
        count: 12,
        sides: 5,
        segments: 10,
        length: 88.0,
        radius: 4.8,
        radius_curve: Curve::linear(1.0, 0.55),
        length_mode: DistributionMode::Randomize,
        bend_min: 14.0,
        bend_max: 28.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 260.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.26, 0.48, 0.30],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Slender Glaucous Spring Blades".into(),
        count: 30,
        sides: 1,
        segments: 4,
        length: 72.0,
        width: 22.0,
        pitch: 24.0,
        pitch_variance: 14.0,
        bend: 28.0,
        seek_sun: 58.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 10.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.48, 0.32],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let mut bells = LeafGenerator::preset_flower(1);
    bells.name = "2) Nodding Snow-White Bells (3D)".into();
    bells.attachment = AttachmentTarget::Trunk;
    bells.count = 12;
    bells.length = 26.0;
    bells.width = 24.0;
    bells.position_mode = PositionMode::Step;
    bells.position_min = 98.5;
    bells.position_max = 100.0;
    bells.color_tint = [0.99, 0.99, 0.98];
    bells.flower_style = FlowerStyle::Bell;
    bells.flower_core_color = [0.28, 0.68, 0.26]; // Signature green Galanthus inner heart
    bells.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(bells);
    p
}

pub fn preset_crocus() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Crocus".into();
    p.general.global_tree_scale = 16.0; // ~0.16m low spring Crocus vernus carpet
    p.general.seed = 467;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Crocus Perianth Tubes".into(),
        count: 11,
        sides: 5,
        segments: 6,
        length: 68.0,
        radius: 5.5,
        radius_curve: Curve::linear(1.0, 0.80),
        length_mode: DistributionMode::Randomize,
        bend_min: -12.0,
        bend_max: 12.0,
        turn_min: -10.0,
        turn_max: 10.0,
        position_randomize: 340.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.76, 0.66, 0.88],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Grass-Thin Silver-Striped Blades".into(),
        count: 38,
        sides: 1,
        segments: 4,
        length: 76.0,
        width: 22.0,
        pitch: 34.0,
        pitch_variance: 18.0,
        bend: 32.0,
        seek_sun: 48.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 12.0,
        color_set_name: String::new(),
        color_tint: [0.26, 0.50, 0.26],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let mut chalices = LeafGenerator::preset_flower(1);
    chalices.name = "2) Royal-Purple Crocus Chalices (3D)".into();
    chalices.attachment = AttachmentTarget::Trunk;
    chalices.count = 11;
    chalices.length = 34.0;
    chalices.width = 34.0;
    chalices.position_mode = PositionMode::Step;
    chalices.position_min = 98.0;
    chalices.position_max = 100.0;
    chalices.color_tint = [0.46, 0.18, 0.84];
    chalices.flower_style = FlowerStyle::Tulip;
    chalices.flower_petals = 6;
    chalices.flower_core_color = [0.99, 0.54, 0.04]; // Bright saffron-orange throat
    chalices.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(chalices);
    p
}

pub fn preset_water_lily_pink() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Pink Water Lily".into();
    p.general.global_tree_scale = 85.0; // ~0.35m tall, ~1.3m wide floating Nymphaea odorata ring
    p.general.seed = 479;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Aquatic Water Lily Peduncles".into(),
        count: 3,
        sides: 6,
        segments: 8,
        length: 28.0,
        radius: 4.2,
        radius_curve: Curve::linear(1.0, 0.72),
        length_mode: DistributionMode::Randomize,
        bend_min: -10.0,
        bend_max: 10.0,
        position_randomize: 260.0,
        base_flare: 0.0,
        end_segment: EndCapMode::Caped,
        bark_color: [0.22, 0.42, 0.20],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    // Flat decoupled surface ring of notched glossy dark-green floating lily pads
    p.leaves[0] = LeafGenerator {
        name: "1) Floating Notched Lily Pads".into(),
        count: 16,
        length: 40.0,
        width: 40.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 6.0,
        pitch: 90.0,
        pitch_variance: 2.0,
        bend: 1.0,
        fold: 1.0,
        gravity: 0.0,
        seek_sun: 0.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.40, 0.18],
        texture: proc_tex_set("proc://leaf/lily_pad"),
        ..LeafGenerator::default()
    };

    let mut blooms = LeafGenerator::preset_flower(1);
    blooms.name = "2) Blush-Pink Water Lilies (3D)".into();
    blooms.attachment = AttachmentTarget::Trunk;
    blooms.count = 3;
    blooms.length = 26.0;
    blooms.width = 26.0;
    blooms.position_mode = PositionMode::Step;
    blooms.position_min = 98.5;
    blooms.position_max = 100.0;
    blooms.color_tint = [0.98, 0.68, 0.80];
    blooms.flower_style = FlowerStyle::Lotus;
    blooms.flower_petals = 10;
    blooms.flower_core_color = [0.98, 0.82, 0.16];
    blooms.texture = proc_tex_set("proc://flower/petal_velvet_veined");
    p.leaves.push(blooms);
    p
}
