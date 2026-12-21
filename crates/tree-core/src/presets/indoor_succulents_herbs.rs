//! 22 new houseplants, ferns, succulents, cacti, and culinary herbs.

use crate::curve::Curve;
use crate::params::*;
use super::proc_tex_set;

pub fn build_indoor_succulents_herbs(key: &str) -> Option<TreeProject> {
    match key {
        "boston_fern" | "nephrolepis" => Some(preset_boston_fern()),
        "maidenhair_fern" | "adiantum" => Some(preset_maidenhair_fern()),
        "staghorn_fern" | "platycerium" => Some(preset_staghorn_fern()),
        "calathea" | "calathea_ornata" | "prayer_plant" => Some(preset_calathea()),
        "peace_lily" | "spathiphyllum" => Some(preset_peace_lily()),
        "pothos_hanging" | "pothos" | "devils_ivy" => Some(preset_pothos_hanging()),
        "philodendron" | "philodendron_gloriosum" => Some(preset_philodendron()),
        "zz_plant" | "zamioculcas" => Some(preset_zz_plant()),
        "jade_plant" | "crassula" | "money_tree" => Some(preset_jade_plant()),
        "echeveria" | "echeveria_rosette" => Some(preset_echeveria()),
        "agave_blue" | "agave" | "blue_agave" => Some(preset_agave_blue()),
        "saguaro_cactus" | "saguaro" => Some(preset_saguaro_cactus()),
        "prickly_pear" | "opuntia" => Some(preset_prickly_pear()),
        "barrel_cactus" | "golden_barrel" => Some(preset_barrel_cactus()),
        "mint_herb" | "mint" | "spearmint" => Some(preset_mint_herb()),
        "thyme_herb" | "thyme" => Some(preset_thyme_herb()),
        "sage_herb" | "sage" => Some(preset_sage_herb()),
        "parsley_herb" | "parsley" => Some(preset_parsley_herb()),
        "cilantro_herb" | "cilantro" | "coriander" => Some(preset_cilantro_herb()),
        "chives_herb" | "chives" => Some(preset_chives_herb()),
        "dill_herb" | "dill" => Some(preset_dill_herb()),
        "oregano_herb" | "oregano" => Some(preset_oregano_herb()),
        _ => None,
    }
}

// =========================================================================
// 14 Houseplants, Ferns, Succulents & Cacti
// =========================================================================

pub fn preset_boston_fern() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Boston Fern".into();
    p.general.global_tree_scale = 82.0; // ~0.65m tall, ~1.10m wide Nephrolepis exaltata fountain
    p.general.seed = 311;
    let frond_tex = proc_tex_set("proc://leaf/boston_fern_frond");

    p.trunks[0] = TrunkGenerator {
        name: "1) Concealed Rhizome Crown".into(),
        count: 1,
        sides: 5,
        segments: 3,
        length: 6.0,
        radius: 7.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.22, 0.14],
        texture: proc_tex_set("proc://bark/soil_humus"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    // 16 upright emerging inner fronds filling the fountain heart + 34 gracefully arching outer fronds = 50 fronds
    p.leaves[0] = LeafGenerator {
        name: "1) Emerging Inner Fern Fronds".into(),
        kind: LeafKind::Frond,
        count: 16,
        sides: 2,
        segments: 6,
        length: 62.0,
        width: 22.0,
        bend: 38.0,
        fold: 14.0,
        gravity: 10.0,
        seek_sun: 22.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 50.0,
        position_max: 100.0,
        pitch: 18.0,
        pitch_variance: 12.0,
        yaw_variance: 180.0,
        roll_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.34, 0.64, 0.22],
        texture: frond_tex.clone(),
        ..LeafGenerator::default()
    };

    let outer = LeafGenerator {
        name: "2) Cascading Outer Fern Fronds".into(),
        kind: LeafKind::Frond,
        seed: 17,
        count: 34,
        sides: 2,
        segments: 8,
        length: 84.0,
        width: 26.0,
        bend: 54.0,
        fold: 18.0,
        gravity: 24.0,
        seek_sun: 8.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 15.0,
        position_max: 92.0,
        pitch: 44.0,
        pitch_variance: 18.0,
        yaw_variance: 180.0,
        roll_variance: 18.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.54, 0.18],
        texture: frond_tex,
        ..LeafGenerator::default()
    };
    p.leaves.push(outer);
    p.macro_env.leaf_normal_transfer = 0.50;
    p
}

pub fn preset_maidenhair_fern() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Maidenhair Fern".into();
    p.general.global_tree_scale = 54.0; // ~0.42m delicate Adiantum raddianum
    p.general.seed = 317;

    p.trunks[0] = TrunkGenerator {
        name: "1) Dark Wiry Arching Stems".into(),
        count: 38,
        sides: 4,
        segments: 9,
        length: 76.0,
        radius: 1.4,
        radius_curve: Curve::linear(1.0, 0.35),
        length_mode: DistributionMode::Randomize,
        bend_min: 22.0,
        bend_max: 58.0,
        turn_min: -22.0,
        turn_max: 22.0,
        gravity: 16.0,
        position_randomize: 95.0,
        base_flare: 0.0,
        bark_color: [0.11, 0.09, 0.08], // Glossy ebony-black Adiantum wiry stipes
        texture: proc_tex_set("proc://bark/beech_smooth"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Delicate Fan-Shaped Pinnae".into(),
        count: 152,
        sides: 1,
        segments: 3,
        length: 28.0,
        width: 24.0,
        bend: 26.0,
        fold: 10.0,
        gravity: 12.0,
        prune_overlap: 10.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 34.0,
        position_max: 100.0,
        pitch: 56.0,
        pitch_variance: 26.0,
        yaw_variance: 180.0,
        roll_variance: 32.0,
        color_set_name: String::new(),
        color_tint: [0.30, 0.62, 0.26],
        texture: proc_tex_set("proc://leaf/maidenhair_pinnae"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_staghorn_fern() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Staghorn Fern".into();
    p.general.global_tree_scale = 76.0; // ~0.62m architectural Platycerium bifurcatum
    p.general.seed = 323;

    p.trunks[0] = TrunkGenerator {
        name: "1) Epiphytic Mossy Mount".into(),
        count: 1,
        sides: 6,
        segments: 3,
        length: 14.0,
        radius: 16.0,
        base_flare: 12.0,
        bark_color: [0.34, 0.28, 0.18],
        texture: proc_tex_set("proc://bark/moss_bed"),
        ..TrunkGenerator::default()
    };

    // Sculptural flattened bifurcating fertile antler fronds arching upward & outward
    p.branches[0] = BranchGenerator {
        name: "1) Forked Antler Fronds".into(),
        count: 11,
        sides: 6,
        segments: 10,
        length: 72.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 42.0,
        radius_curve: Curve::new(vec![[0.0, 0.55], [0.45, 0.95], [0.85, 0.78], [1.0, 0.25]]),
        flatten: 76.0,
        position_mode: PositionMode::Step,
        position_min: 35.0,
        position_max: 98.0,
        pitch: 42.0,
        pitch_curve: Curve::linear(1.0, 0.65),
        yaw_increment: 137.5,
        gravity: 22.0,
        seek_sun: 24.0,
        crinkliness: 6.0,
        branchlet_count: 2,
        branchlet_sides: 5,
        branchlet_segments: 6,
        branchlet_length_scale: 48.0,
        branchlet_radius_scale: 74.0,
        branchlet_pitch: 28.0,
        bark_color: [0.34, 0.56, 0.36],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..BranchGenerator::default()
    };

    // Rounded papery-olive cupped basal shield fronds hugging the root mound
    p.leaves[0] = LeafGenerator {
        name: "1) Basal Shield Fronds".into(),
        count: 8,
        sides: 3,
        segments: 4,
        length: 34.0,
        width: 32.0,
        fold: 36.0,
        bend: 34.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 5.0,
        position_max: 55.0,
        pitch: 84.0,
        pitch_variance: 14.0,
        yaw_variance: 180.0,
        roll_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.48, 0.52, 0.32],
        texture: proc_tex_set("proc://leaf/cabbage_veined"),
        ..LeafGenerator::default()
    };

    // Powdery silvery-sage forked antler blade tips reinforcing the sculptural silhouette
    let antler_tips = LeafGenerator {
        name: "2) Silvery Forked Antler Tips".into(),
        seed: 23,
        count: 22,
        sides: 2,
        segments: 4,
        length: 34.0,
        width: 24.0,
        bend: 32.0,
        fold: 18.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_min: 62.0,
        position_max: 100.0,
        pitch: 28.0,
        pitch_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.36, 0.58, 0.38],
        texture: proc_tex_set("proc://leaf/fig_palmate"),
        ..LeafGenerator::default()
    };
    p.leaves.push(antler_tips);
    p
}

pub fn preset_calathea() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Calathea".into();
    p.general.global_tree_scale = 76.0; // ~0.60m ornate Calathea ornata / makoyana
    p.general.seed = 331;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Basal Rhizome Clump".into(),
        count: 1,
        sides: 5,
        segments: 3,
        length: 6.0,
        radius: 10.0,
        base_flare: 0.0,
        bark_color: [0.30, 0.20, 0.22],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Slender Reddish-Green Petioles".into(),
        count: 22,
        sides: 5,
        segments: 8,
        length: 52.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 6.5,
        radius_curve: Curve::linear(1.0, 0.55),
        position_mode: PositionMode::Step,
        position_min: 8.0,
        position_max: 96.0,
        pitch: 34.0,
        pitch_curve: Curve::linear(1.0, 0.45),
        yaw_increment: 137.5,
        gravity: 10.0,
        seek_sun: 22.0,
        bark_color: [0.38, 0.20, 0.22],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Pinstripe-Feathered Calathea Leaves".into(),
        count: 22,
        sides: 3,
        segments: 4,
        length: 44.0,
        width: 30.0,
        bend: 28.0,
        fold: 18.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 95.0,
        position_max: 100.0,
        pitch: 56.0,
        pitch_variance: 18.0,
        roll_variance: 14.0,
        color_set_name: String::new(),
        color_tint: [0.90, 0.94, 0.90], // neutral bright tint preserves intricate painted stripes
        texture: proc_tex_set("proc://leaf/calathea_striped"),
        ..LeafGenerator::default()
    };
    p
}

pub fn preset_peace_lily() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Peace Lily".into();
    p.general.global_tree_scale = 80.0; // ~0.72m Spathiphyllum wallisii
    p.general.seed = 337;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    // Layer 0 = basal rosette crown for glossy foliage; Layer 1 = 6 upright spathe flower scapes
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Basal Foliage Crown".into(),
            count: 1,
            sides: 5,
            segments: 3,
            length: 6.0,
            radius: 10.0,
            base_flare: 0.0,
            bark_color: [0.16, 0.34, 0.14],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Upright Spathe Scapes".into(),
            count: 6,
            sides: 6,
            segments: 10,
            length: 84.0,
            radius: 2.8,
            radius_curve: Curve::linear(1.0, 0.55),
            length_mode: DistributionMode::Randomize,
            bend_min: -16.0,
            bend_max: 16.0,
            turn_min: -12.0,
            turn_max: 12.0,
            position_randomize: 65.0,
            base_flare: 0.0,
            bark_color: [0.22, 0.48, 0.18],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
    ];

    p.branches[0] = BranchGenerator {
        name: "1) Arching Leaf Petioles".into(),
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 0,
        count: 24,
        sides: 5,
        segments: 7,
        length: 44.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 7.5,
        radius_curve: Curve::linear(1.0, 0.55),
        position_mode: PositionMode::Step,
        position_min: 10.0,
        position_max: 96.0,
        pitch: 42.0,
        pitch_curve: Curve::linear(1.0, 0.55),
        yaw_increment: 137.5,
        gravity: 16.0,
        seek_sun: 14.0,
        bark_color: [0.16, 0.38, 0.14],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Glossy Dark-Green Arching Leaves".into(),
        count: 24,
        sides: 3,
        segments: 5,
        length: 48.0,
        width: 24.0,
        bend: 42.0,
        fold: 22.0,
        gravity: 14.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 92.0,
        position_max: 100.0,
        pitch: 56.0,
        pitch_variance: 18.0,
        color_set_name: String::new(),
        color_tint: [0.14, 0.38, 0.14],
        texture: proc_tex_set("proc://leaf/orchid_strap"),
        ..LeafGenerator::default()
    };

    let mut spathes = LeafGenerator::preset_flower(1);
    spathes.name = "2) Snow-White Hooded Spathes (3D)".into();
    spathes.attachment = AttachmentTarget::Trunk;
    spathes.attachment_layer = 1;
    spathes.count = 6;
    spathes.length = 24.0;
    spathes.width = 20.0;
    spathes.position_mode = PositionMode::Step;
    spathes.position_min = 97.0;
    spathes.position_max = 100.0;
    spathes.color_tint = [0.98, 0.99, 0.96];
    spathes.flower_style = FlowerStyle::CallaLily;
    spathes.flower_petals = 1;
    spathes.flower_core_color = [0.96, 0.90, 0.62];
    p.leaves.push(spathes);
    p
}

pub fn preset_pothos_hanging() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Hanging Pothos".into();
    p.general.global_tree_scale = 150.0; // ~1.40m trailing Epipremnum aureum waterfall
    p.general.seed = 347;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let leaf_tex = proc_tex_set("proc://leaf/pothos_variegated");

    // Elevated compact crown at y = 1.41m carrying lush top dome + 16 cascading HangingCurtain vines
    p.trunks[0] = TrunkGenerator {
        name: "1) Elevated Pothos Crown".into(),
        count: 1,
        sides: 6,
        segments: 3,
        length: 8.0,
        radius: 11.0,
        offset: [0.0, 94.0, 0.0],
        base_flare: 0.0,
        bark_color: [0.22, 0.42, 0.16],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Arching Crown Stems".into(),
        count: 12,
        sides: 5,
        segments: 6,
        length: 22.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 5.0,
        position_mode: PositionMode::Step,
        position_min: 15.0,
        position_max: 95.0,
        pitch: 66.0,
        yaw_increment: 137.5,
        gravity: 28.0,
        bark_color: [0.24, 0.46, 0.18],
        texture: stem_tex.clone(),
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Lush Variegated Crown Foliage".into(),
        count: 52,
        sides: 2,
        segments: 3,
        length: 14.0,
        width: 12.5,
        bend: 28.0,
        fold: 18.0,
        prune_overlap: 10.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_min: 12.0,
        position_max: 100.0,
        pitch: 58.0,
        pitch_variance: 26.0,
        color_set_name: String::new(),
        color_tint: [0.92, 0.96, 0.88], // neutral tint preserves golden-cream marbling
        texture: leaf_tex.clone(),
        ..LeafGenerator::default()
    };

    let mut cascade = VineGenerator::preset_hanging_moss(0);
    cascade.name = "1) Cascading Pothos Vines".into();
    cascade.mode = VineMode::HangingCurtain;
    cascade.count = 16;
    cascade.segments = 16;
    cascade.sides = 5;
    cascade.length_m = 1.40;
    cascade.radius_mm = 5.5;
    cascade.sag = 0.18;
    cascade.crinkliness = 32.0;
    cascade.start_pct = 48.0;
    cascade.end_pct = 98.0;
    cascade.leaves_per_vine = 18;
    cascade.leaf_size_m = 0.15;
    cascade.flowers_per_vine = 0;
    cascade.stem_color = [0.24, 0.48, 0.18];
    cascade.leaf_color = [0.92, 0.96, 0.88];
    cascade.stem_texture = stem_tex;
    cascade.leaf_texture = leaf_tex;
    cascade.wind_strength = 58.0;
    p.vines = vec![cascade];
    p
}

pub fn preset_philodendron() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Philodendron".into();
    p.general.global_tree_scale = 92.0; // ~0.68m Philodendron gloriosum
    p.general.seed = 353;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Stout Creeping Rhizomes".into(),
        count: 3,
        sides: 7,
        segments: 7,
        length: 22.0,
        radius: 13.0,
        radius_curve: Curve::linear(1.0, 0.78),
        bend_min: 48.0,
        bend_max: 68.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 65.0,
        base_flare: 8.0,
        bark_color: [0.24, 0.36, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Fleshy Upright Petioles".into(),
        count: 16,
        sides: 6,
        segments: 8,
        length: 56.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::constant(1.0),
        radius_inherit: false,
        radius: 12.0,
        radius_curve: Curve::linear(1.0, 0.65),
        position_mode: PositionMode::Step,
        position_min: 14.0,
        position_max: 96.0,
        pitch: 36.0,
        pitch_curve: Curve::linear(1.0, 0.55),
        yaw_increment: 137.5,
        up_vector: 48.0,
        gravity: 14.0,
        seek_sun: 22.0,
        bark_color: [0.24, 0.42, 0.20],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Velvety Emerald Heart Leaves".into(),
        count: 16,
        sides: 3,
        segments: 4,
        length: 46.0,
        width: 40.0,
        bend: 32.0,
        fold: 22.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 95.0,
        position_max: 100.0,
        pitch: 66.0,
        pitch_variance: 14.0,
        roll_variance: 12.0,
        color_set_name: String::new(),
        color_tint: [0.90, 0.94, 0.90], // preserves luminous pale veins on dark velvet emerald
        texture: proc_tex_set("proc://leaf/philodendron_velvet"),
        ..LeafGenerator::default()
    };
    p
}

pub fn preset_zz_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "ZZ Plant".into();
    p.general.global_tree_scale = 82.0; // ~0.78m sculptural Zamioculcas zamiifolia
    p.general.seed = 359;

    p.trunks[0] = TrunkGenerator {
        name: "1) Swollen Waxy Rachis Stems".into(),
        count: 9,
        sides: 7,
        segments: 12,
        length: 92.0,
        radius: 11.5,
        radius_curve: Curve::new(vec![[0.0, 1.0], [0.25, 0.72], [0.65, 0.46], [1.0, 0.16]]),
        length_mode: DistributionMode::Randomize,
        bend_min: 10.0,
        bend_max: 28.0,
        turn_min: -12.0,
        turn_max: 12.0,
        position_randomize: 95.0,
        base_flare: 24.0,
        flare_radius: 42.0,
        bark_color: [0.22, 0.46, 0.18],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Mirror-Gloss Dark-Emerald Leaflets".into(),
        count: 108,
        sides: 2,
        segments: 3,
        length: 20.0,
        width: 14.0,
        bend: 20.0,
        fold: 18.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_mode: PositionMode::Step,
        position_min: 22.0,
        position_max: 99.0,
        pitch: 56.0,
        pitch_variance: 14.0,
        yaw_variance: 165.0,
        roll_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.14, 0.42, 0.16],
        texture: proc_tex_set("proc://leaf/citrus_glossy"),
        ..LeafGenerator::default()
    };
    p
}

pub fn preset_jade_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Jade Plant".into();
    p.general.global_tree_scale = 66.0; // ~0.52m miniature Crassula ovata succulent tree
    p.general.seed = 367;
    let bark = proc_tex_set("proc://bark/beech_smooth");
    let leaf_tex = proc_tex_set("proc://leaf/boxwood_dense");

    p.trunks[0] = TrunkGenerator {
        name: "1) Swollen Woody-Grey Jade Trunk".into(),
        count: 1,
        sides: 10,
        segments: 12,
        length: 58.0,
        radius: 44.0,
        radius_curve: Curve::linear(1.0, 0.56),
        bellow: 10.0,
        bellow_freq: 6.0,
        crinkliness: 6.0,
        bend_min: -10.0,
        bend_max: 14.0,
        base_flare: 30.0,
        flare_radius: 48.0,
        split_count: 2,
        split_min: 44.0,
        split_max: 68.0,
        split_angle: 34.0,
        split_length_min: 52.0,
        split_length_max: 70.0,
        split_radius: 74.0,
        bark_color: [0.48, 0.43, 0.36],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Stout Forked Succulent Branches".into(),
        count: 14,
        branchlet_count: 2,
        branchlet_sides: 6,
        branchlet_segments: 5,
        branchlet_length_scale: 52.0,
        branchlet_radius_scale: 74.0,
        branchlet_pitch: 34.0,
        sides: 8,
        segments: 7,
        length: 34.0,
        length_mode: DistributionMode::Randomize,
        length_curve: Curve::linear(1.0, 0.65),
        radius: 78.0,
        radius_curve: Curve::linear(1.0, 0.58),
        position_min: 46.0,
        position_max: 98.0,
        pitch: 46.0,
        yaw_increment: 137.5,
        gravity: -4.0,
        seek_sun: 22.0,
        bark_color: [0.42, 0.44, 0.32],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Plump Waxy Jade Rosettes".into(),
        count: 165,
        sides: 2,
        segments: 2,
        length: 22.0,
        width: 20.0,
        fold: 16.0,
        bend: 14.0,
        prune_overlap: 10.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 48.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.52, 0.30],
        texture: leaf_tex.clone(),
        ..LeafGenerator::default()
    };

    let outer = LeafGenerator {
        name: "2) Sunlit Outer Jade Tips".into(),
        seed: 29,
        count: 120,
        sides: 2,
        segments: 2,
        length: 19.0,
        width: 18.0,
        fold: 16.0,
        bend: 14.0,
        prune_overlap: 10.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branchlet,
        position_min: 40.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.30, 0.58, 0.34],
        texture: leaf_tex,
        ..LeafGenerator::default()
    };
    p.leaves.push(outer);
    p.macro_env.leaf_normal_transfer = 0.62;
    p
}

pub fn preset_echeveria() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Echeveria".into();
    p.general.global_tree_scale = 100.0; // ~0.22m tall, 0.40m wide tight organic succulent colony
    p.general.seed = 373;

    // Super tiny concealed ground anchor buried completely inside the central hero rosette (ZERO stray sticks!)
    p.trunks[0] = TrunkGenerator {
        name: "1) Concealed Ground Anchor".into(),
        count: 1,
        sides: 4,
        segments: 2,
        length: 1.0,
        radius: 0.4,
        base_flare: 0.0,
        bark_color: [0.24, 0.32, 0.28],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    // Tight organic colony: 1 large hero rosette centered at origin + 4 varied smaller nested side-pups
    // Each of the 5 layers has a unique subtle powdery farina tint so botanical_meshes.rs hashes every
    // rosette into genuinely distinct non-cloned spiral jitter & organic stress mottling!
    let mut hero = MeshGenerator::default();
    hero.name = "1) Hero Echeveria Rosette (3D)".into();
    hero.attachment = AttachmentTarget::Trunk;
    hero.primitive = PrimitiveType::EcheveriaRosette;
    hero.count = 1;
    hero.position_min = 0.0;
    hero.position_max = 2.0;
    hero.scale = 195.0;
    hero.size_xyz = [108.0, 162.0, 108.0];
    hero.offset_xyz = [0.0, 0.0, 0.0];
    hero.yaw = 12.0;
    hero.pitch = 2.0;
    hero.roll = -2.0;
    hero.tint_color = [0.94, 0.99, 0.96];

    let mut pup1 = hero.clone();
    pup1.name = "2) Side Pup A (3D)".into();
    pup1.seed = 19;
    pup1.scale = 124.0;
    pup1.size_xyz = [108.0, 156.0, 108.0];
    pup1.offset_xyz = [22.0, 0.0, 13.0];
    pup1.yaw = 88.0;
    pup1.pitch = 13.0;
    pup1.roll = -9.0;
    pup1.tint_color = [0.98, 0.95, 0.96];

    let mut pup2 = hero.clone();
    pup2.name = "3) Side Pup B (3D)".into();
    pup2.seed = 43;
    pup2.scale = 106.0;
    pup2.size_xyz = [106.0, 152.0, 106.0];
    pup2.offset_xyz = [-20.0, 0.0, 15.0];
    pup2.yaw = 164.0;
    pup2.pitch = 14.0;
    pup2.roll = 11.0;
    pup2.tint_color = [0.91, 0.96, 0.99];

    let mut pup3 = hero.clone();
    pup3.name = "4) Side Pup C (3D)".into();
    pup3.seed = 71;
    pup3.scale = 90.0;
    pup3.size_xyz = [104.0, 148.0, 104.0];
    pup3.offset_xyz = [-7.6, 0.0, -21.8];
    pup3.yaw = 238.0;
    pup3.pitch = -12.0;
    pup3.roll = 8.0;
    pup3.tint_color = [0.97, 0.98, 0.92];

    let mut pup4 = hero.clone();
    pup4.name = "5) Side Pup D (3D)".into();
    pup4.seed = 97;
    pup4.scale = 76.0;
    pup4.size_xyz = [102.0, 142.0, 102.0];
    pup4.offset_xyz = [17.0, 0.0, -15.6];
    pup4.yaw = 312.0;
    pup4.pitch = -16.0;
    pup4.roll = -10.0;
    pup4.tint_color = [0.95, 0.93, 0.98];

    p.meshes = vec![hero, pup1, pup2, pup3, pup4];
    p
}

pub fn preset_agave_blue() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Blue Agave".into();
    p.general.global_tree_scale = 200.0; // ~1.15m tall, ~1.45m wide dramatic Agave tequilana
    p.general.seed = 379;

    p.trunks[0] = TrunkGenerator {
        name: "1) Basal Agave Core".into(),
        count: 1,
        sides: 5,
        segments: 2,
        length: 2.0,
        radius: 1.0,
        base_flare: 0.0,
        bark_color: [0.42, 0.56, 0.58],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    // Rigid arched frosty steel-blue-grey sword blades reinforcing the radiating rosette
    p.leaves[0] = LeafGenerator {
        name: "1) Frosty Steel-Blue Sword Blades".into(),
        count: 28,
        sides: 2,
        segments: 6,
        length: 62.0,
        width: 13.0,
        bend: 22.0,
        fold: 30.0,
        gravity: 6.0,
        seek_sun: 22.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 20.0,
        pitch: 44.0,
        pitch_variance: 28.0,
        yaw_variance: 180.0,
        roll_variance: 8.0,
        color_set_name: String::new(),
        color_tint: [0.44, 0.66, 0.70],
        texture: proc_tex_set("proc://leaf/snake_leaf"),
        ..LeafGenerator::default()
    };

    let mut hero = MeshGenerator::default();
    hero.name = "1) Blue Agave Rosette (3D)".into();
    hero.attachment = AttachmentTarget::Trunk;
    hero.primitive = PrimitiveType::AloeRosette;
    hero.count = 1;
    hero.position_min = 0.0;
    hero.position_max = 2.0;
    hero.scale = 340.0;
    hero.size_xyz = [148.0, 155.0, 148.0];
    hero.tint_color = [0.54, 0.72, 0.74];

    let mut pup = hero.clone();
    pup.name = "2) Offset Agave Pup (3D)".into();
    pup.seed = 29;
    pup.scale = 150.0;
    pup.size_xyz = [140.0, 145.0, 140.0];
    pup.offset_xyz = [26.0, 0.0, 18.0];

    p.meshes = vec![hero, pup];
    p
}

pub fn preset_saguaro_cactus() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Saguaro Cactus".into();
    p.general.global_tree_scale = 520.0; // ~5.2m iconic Sonoran Carnegiea gigantea
    p.general.seed = 383;

    // Super tiny concealed ground anchor buried completely inside the saguaro base (ZERO stray sticks!)
    p.trunks[0] = TrunkGenerator {
        name: "1) Concealed Ground Anchor".into(),
        count: 1,
        sides: 4,
        segments: 2,
        length: 1.0,
        radius: 0.5,
        base_flare: 0.0,
        bark_color: [0.22, 0.40, 0.22],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    // SaguaroCactus local height = 2.13 -> scale_v.y = 2.45m gives exact ~5.2m Sonoran giant!
    let mut saguaro = MeshGenerator::default();
    saguaro.name = "1) Monolithic Ribbed Saguaro (3D)".into();
    saguaro.attachment = AttachmentTarget::Trunk;
    saguaro.primitive = PrimitiveType::SaguaroCactus;
    saguaro.count = 1;
    saguaro.position_min = 0.0;
    saguaro.position_max = 2.0;
    saguaro.scale = 440.0;
    saguaro.size_xyz = [104.0, 107.0, 104.0];
    saguaro.tint_color = [0.26, 0.48, 0.26];
    p.meshes = vec![saguaro];
    p
}

pub fn preset_prickly_pear() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Prickly Pear".into();
    p.general.global_tree_scale = 125.0; // ~1.25m sculptural Opuntia ficus-indica
    p.general.seed = 389;

    // Layer 0 = tiny concealed ground anchor for PricklyPear clusters;
    // Layer 1 = tiny concealed upper-pad anchors for sunny yellow 3D Poppy desert blooms
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Concealed Ground Anchor".into(),
            count: 1,
            sides: 4,
            segments: 2,
            length: 1.0,
            radius: 0.5,
            base_flare: 0.0,
            bark_color: [0.24, 0.44, 0.22],
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Crown Bloom Anchors".into(),
            count: 4,
            sides: 4,
            segments: 2,
            length: 1.0,
            radius: 0.5,
            offset: [0.0, 72.0, 0.0],
            position_randomize: 110.0,
            base_flare: 0.0,
            bark_color: [0.24, 0.44, 0.22],
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    let mut blooms = LeafGenerator::preset_flower(0);
    blooms.name = "1) Sunny Yellow Desert Flowers (3D)".into();
    blooms.attachment = AttachmentTarget::Trunk;
    blooms.attachment_layer = 1;
    blooms.count = 5;
    blooms.length = 11.5;
    blooms.width = 11.5;
    blooms.position_mode = PositionMode::Step;
    blooms.position_min = 90.0;
    blooms.position_max = 100.0;
    blooms.color_tint = [0.98, 0.84, 0.14];
    blooms.flower_style = FlowerStyle::Poppy;
    blooms.flower_petals = 5;
    blooms.flower_core_color = [0.88, 0.54, 0.08];
    p.leaves = vec![blooms];

    // Branching sculptural cluster of 3 grounded PricklyPear pad colonies (local height = 1.14 -> ~1.25m tall!)
    let mut hero = MeshGenerator::default();
    hero.name = "1) Central Prickly Pear Pads (3D)".into();
    hero.attachment = AttachmentTarget::Trunk;
    hero.primitive = PrimitiveType::PricklyPear;
    hero.count = 1;
    hero.position_min = 0.0;
    hero.position_max = 2.0;
    hero.scale = 820.0;
    hero.size_xyz = [106.0, 108.0, 106.0];
    hero.tint_color = [0.28, 0.50, 0.26];

    let mut side_a = hero.clone();
    side_a.name = "2) Flanking Pad Colony A (3D)".into();
    side_a.seed = 23;
    side_a.scale = 580.0;
    side_a.size_xyz = [106.0, 106.0, 106.0];
    side_a.offset_xyz = [38.0, 0.0, 22.0];
    side_a.yaw = 72.0;
    side_a.tint_color = [0.30, 0.52, 0.28];

    let mut side_b = hero.clone();
    side_b.name = "3) Flanking Pad Colony B (3D)".into();
    side_b.seed = 53;
    side_b.scale = 510.0;
    side_b.size_xyz = [104.0, 104.0, 104.0];
    side_b.offset_xyz = [-34.0, 0.0, -24.0];
    side_b.yaw = 195.0;
    side_b.tint_color = [0.26, 0.48, 0.25];

    p.meshes = vec![hero, side_a, side_b];
    p
}

pub fn preset_barrel_cactus() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Barrel Cactus".into();
    p.general.global_tree_scale = 110.0; // ~0.62m golden Echinocactus grusonii cluster
    p.general.seed = 397;

    // Super tiny concealed ground anchor buried inside the hero barrel (BarrelCactus already sculpts its yellow crown ring!)
    p.trunks[0] = TrunkGenerator {
        name: "1) Concealed Ground Anchor".into(),
        count: 1,
        sides: 4,
        segments: 2,
        length: 1.0,
        radius: 0.5,
        base_flare: 0.0,
        bark_color: [0.28, 0.44, 0.22],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    // 1 large hero golden barrel (local height = 0.79 -> ~0.62m tall) + 2 smaller offsets cleanly spaced on soil
    let mut hero = MeshGenerator::default();
    hero.name = "1) Hero Golden Barrel (3D)".into();
    hero.attachment = AttachmentTarget::Trunk;
    hero.primitive = PrimitiveType::BarrelCactus;
    hero.count = 1;
    hero.position_min = 0.0;
    hero.position_max = 2.0;
    hero.scale = 680.0;
    hero.size_xyz = [106.0, 105.0, 106.0];
    hero.tint_color = [0.24, 0.46, 0.20];

    let mut pup_a = hero.clone();
    pup_a.name = "2) Offset Barrel Pup A (3D)".into();
    pup_a.seed = 23;
    pup_a.scale = 390.0;
    pup_a.size_xyz = [106.0, 98.0, 106.0];
    pup_a.offset_xyz = [44.0, 0.0, 26.0];

    let mut pup_b = hero.clone();
    pup_b.name = "3) Offset Barrel Pup B (3D)".into();
    pup_b.seed = 51;
    pup_b.scale = 320.0;
    pup_b.size_xyz = [104.0, 96.0, 104.0];
    pup_b.offset_xyz = [-38.0, 0.0, -30.0];

    p.meshes = vec![hero, pup_a, pup_b];
    p
}

// =========================================================================
// 8 Culinary Herbs
// =========================================================================

pub fn preset_mint_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Mint Herb".into();
    p.general.global_tree_scale = 56.0; // ~0.42m Mentha spicata
    p.general.seed = 521;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Square Mint Stems".into(),
        count: 9,
        sides: 4, // Authentic 4-sided square Lamiaceae stems
        segments: 9,
        length: 72.0,
        radius: 4.5,
        radius_curve: Curve::linear(1.0, 0.44),
        length_mode: DistributionMode::Randomize,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 95.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.48, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Opposite Mint Shoots".into(),
        count: 24,
        sides: 4,
        segments: 6,
        length: 44.0,
        position_min: 10.0,
        position_max: 92.0,
        pitch: 54.0,
        yaw_increment: 137.5,
        seek_sun: 22.0,
        bark_color: [0.26, 0.52, 0.20],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Quilted Spearmint Leaves".into(),
        count: 155,
        sides: 2,
        segments: 3,
        length: 30.0,
        width: 24.0,
        fold: 24.0,
        bend: 26.0,
        crinkliness: 12.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 6.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.56, 0.22],
        texture: proc_tex_set("proc://leaf/mint_crinkled"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.58;
    p
}

pub fn preset_thyme_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Thyme Herb".into();
    p.general.global_tree_scale = 42.0; // ~0.28m Thymus vulgaris cushion
    p.general.seed = 523;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Creeping Woody Stems".into(),
        count: 14,
        sides: 5,
        segments: 8,
        length: 62.0,
        radius: 4.5,
        radius_curve: Curve::linear(1.0, 0.36),
        length_mode: DistributionMode::Randomize,
        bend_min: -56.0,
        bend_max: 56.0,
        turn_min: -34.0,
        turn_max: 34.0,
        position_randomize: 135.0,
        base_flare: 0.0,
        bark_color: [0.38, 0.30, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Aromatic Cushion Twigs".into(),
        count: 34,
        sides: 4,
        segments: 5,
        length: 44.0,
        position_min: 12.0,
        position_max: 96.0,
        pitch: 56.0,
        yaw_increment: 137.5,
        seek_sun: 24.0,
        bark_color: [0.34, 0.34, 0.24],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Tiny Dusty-Green Thyme Leaves".into(),
        count: 230,
        length: 22.0,
        width: 18.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 6.0,
        position_max: 98.0,
        color_set_name: String::new(),
        color_tint: [0.30, 0.46, 0.32],
        texture: proc_tex_set("proc://leaf/boxwood_dense"),
        ..LeafGenerator::default()
    };

    let mut wisps = LeafGenerator::preset_flower(1);
    wisps.name = "2) Lilac-Pink Terminal Flower Wisps (3D)".into();
    wisps.attachment = AttachmentTarget::Branch;
    wisps.count = 22;
    wisps.length = 10.0;
    wisps.width = 9.0;
    wisps.position_min = 82.0;
    wisps.position_max = 100.0;
    wisps.color_tint = [0.88, 0.64, 0.86];
    wisps.flower_style = FlowerStyle::LavenderSpike;
    wisps.flower_petals = 6;
    wisps.flower_core_color = [0.76, 0.48, 0.78];
    p.leaves.push(wisps);
    p.macro_env.leaf_normal_transfer = 0.64;
    p
}

pub fn preset_sage_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Sage Herb".into();
    p.general.global_tree_scale = 68.0; // ~0.52m Salvia officinalis
    p.general.seed = 541;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Woody Sage Base Stems".into(),
        count: 8,
        sides: 6,
        segments: 9,
        length: 68.0,
        radius: 6.0,
        radius_curve: Curve::linear(1.0, 0.42),
        length_mode: DistributionMode::Randomize,
        bend_min: -36.0,
        bend_max: 36.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 78.0,
        base_flare: 4.0,
        bark_color: [0.40, 0.36, 0.30],
        texture: bark,
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Downy Silvery-Sage Shoots".into(),
        count: 22,
        sides: 5,
        segments: 6,
        length: 44.0,
        position_min: 14.0,
        position_max: 94.0,
        pitch: 50.0,
        yaw_increment: 137.5,
        seek_sun: 24.0,
        bark_color: [0.44, 0.50, 0.44],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Pebbled Silvery-Sage Velvet Leaves".into(),
        count: 145,
        sides: 2,
        segments: 3,
        length: 34.0,
        width: 22.0,
        fold: 16.0,
        bend: 24.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 8.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.56, 0.68, 0.58],
        texture: proc_tex_set("proc://leaf/sage_velvet"),
        ..LeafGenerator::default()
    };

    let mut spikes = LeafGenerator::preset_flower(1);
    spikes.name = "2) Delicate Violet Blossom Spikes (3D)".into();
    spikes.attachment = AttachmentTarget::Branch;
    spikes.count = 16;
    spikes.length = 14.0;
    spikes.width = 10.0;
    spikes.position_min = 88.0;
    spikes.position_max = 100.0;
    spikes.color_tint = [0.56, 0.38, 0.86];
    spikes.flower_style = FlowerStyle::LavenderSpike;
    spikes.flower_petals = 7;
    spikes.flower_core_color = [0.40, 0.24, 0.68];
    p.leaves.push(spikes);
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_parsley_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Parsley Herb".into();
    p.general.global_tree_scale = 46.0; // ~0.34m Petroselinum crispum
    p.general.seed = 547;

    p.trunks[0] = TrunkGenerator {
        name: "1) Radiating Parsley Petioles".into(),
        count: 24,
        sides: 4,
        segments: 7,
        length: 62.0,
        radius: 2.8,
        radius_curve: Curve::linear(1.0, 0.46),
        length_mode: DistributionMode::Randomize,
        bend_min: 16.0,
        bend_max: 52.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 68.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.54, 0.18],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Crisp Ruffled Curly Parsley Sprays".into(),
        count: 96,
        sides: 2,
        segments: 3,
        length: 38.0,
        width: 34.0,
        fold: 22.0,
        bend: 28.0,
        crinkliness: 16.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 44.0,
        position_max: 100.0,
        pitch: 46.0,
        pitch_variance: 26.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.56, 0.18],
        texture: proc_tex_set("proc://leaf/parsley_curly"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.62;
    p
}

pub fn preset_cilantro_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cilantro Herb".into();
    p.general.global_tree_scale = 56.0; // ~0.45m Coriandrum sativum
    p.general.seed = 557;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Airy Upright Cilantro Stems".into(),
        count: 14,
        sides: 5,
        segments: 9,
        length: 78.0,
        radius: 2.6,
        radius_curve: Curve::linear(1.0, 0.36),
        length_mode: DistributionMode::Randomize,
        bend_min: -26.0,
        bend_max: 26.0,
        turn_min: -20.0,
        turn_max: 20.0,
        position_randomize: 110.0,
        base_flare: 0.0,
        bark_color: [0.28, 0.54, 0.20],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Delicate Umbel Pedicels".into(),
        count: 20,
        sides: 4,
        segments: 5,
        length: 34.0,
        position_min: 38.0,
        position_max: 94.0,
        pitch: 42.0,
        yaw_increment: 137.5,
        seek_sun: 28.0,
        bark_color: [0.30, 0.56, 0.22],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Lobed Coriander Foliage".into(),
        count: 105,
        sides: 2,
        segments: 3,
        length: 30.0,
        width: 26.0,
        bend: 26.0,
        fold: 14.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 14.0,
        position_max: 86.0,
        color_set_name: String::new(),
        color_tint: [0.26, 0.58, 0.22],
        texture: proc_tex_set("proc://leaf/parsley_curly"),
        ..LeafGenerator::default()
    };

    let mut umbels = LeafGenerator::preset_flower(1);
    umbels.name = "2) Lacy White Terminal Umbels (3D)".into();
    umbels.attachment = AttachmentTarget::Branch;
    umbels.count = 18;
    umbels.length = 14.0;
    umbels.width = 14.0;
    umbels.position_min = 88.0;
    umbels.position_max = 100.0;
    umbels.color_tint = [0.98, 0.99, 0.96];
    umbels.flower_style = FlowerStyle::Hydrangea;
    umbels.flower_petals = 5;
    umbels.flower_core_color = [0.92, 0.94, 0.78];
    p.leaves.push(umbels);
    p
}

pub fn preset_chives_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Chives Herb".into();
    p.general.global_tree_scale = 48.0; // ~0.38m Allium schoenoprasum tussock
    p.general.seed = 563;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    // Layer 0 = dense hollow tubular emerald leaves; Layer 1 = 14 flowering pompon scapes
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Hollow Tubular Chive Stems".into(),
            count: 34,
            sides: 5,
            segments: 8,
            length: 68.0,
            radius: 2.2,
            radius_curve: Curve::linear(1.0, 0.18),
            length_mode: DistributionMode::Randomize,
            bend_min: -26.0,
            bend_max: 26.0,
            turn_min: -18.0,
            turn_max: 18.0,
            position_randomize: 105.0,
            base_flare: 0.0,
            bark_color: [0.20, 0.50, 0.22],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Flowering Chive Scapes".into(),
            count: 14,
            sides: 5,
            segments: 8,
            length: 78.0,
            radius: 2.5,
            radius_curve: Curve::linear(1.0, 0.65),
            length_mode: DistributionMode::Randomize,
            bend_min: -18.0,
            bend_max: 18.0,
            turn_min: -14.0,
            turn_max: 14.0,
            position_randomize: 95.0,
            base_flare: 0.0,
            bark_color: [0.22, 0.52, 0.24],
            texture: stem_tex,
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Lush Emerald Chive Blades".into(),
        count: 90,
        sides: 1,
        segments: 4,
        length: 54.0,
        width: 10.0,
        bend: 22.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 0,
        position_min: 2.0,
        position_max: 42.0,
        pitch: 16.0,
        pitch_variance: 16.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.52, 0.24],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let mut pompons = LeafGenerator::preset_flower(1);
    pompons.name = "2) Lilac-Purple Pompon Globes (3D)".into();
    pompons.attachment = AttachmentTarget::Trunk;
    pompons.attachment_layer = 1;
    pompons.count = 14;
    pompons.length = 14.0;
    pompons.width = 14.0;
    pompons.position_mode = PositionMode::Step;
    pompons.position_min = 97.0;
    pompons.position_max = 100.0;
    pompons.color_tint = [0.76, 0.44, 0.86];
    pompons.flower_style = FlowerStyle::Hydrangea;
    pompons.flower_petals = 8;
    pompons.flower_core_color = [0.64, 0.30, 0.78];
    p.leaves.push(pompons);
    p
}

pub fn preset_dill_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Dill Herb".into();
    p.general.global_tree_scale = 102.0; // ~0.92m tall Anethum graveolens
    p.general.seed = 569;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Tall Glaucous Dill Stalks".into(),
        count: 7,
        sides: 6,
        segments: 12,
        length: 88.0,
        radius: 3.4,
        radius_curve: Curve::linear(1.0, 0.36),
        length_mode: DistributionMode::Randomize,
        bend_min: -16.0,
        bend_max: 16.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 85.0,
        base_flare: 0.0,
        bark_color: [0.30, 0.52, 0.36],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Upper Umbel Rays".into(),
        count: 18,
        sides: 4,
        segments: 6,
        length: 30.0,
        position_min: 52.0,
        position_max: 96.0,
        pitch: 36.0,
        yaw_increment: 137.5,
        seek_sun: 36.0,
        bark_color: [0.32, 0.54, 0.36],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Thread-Like Feathery Dill Fronds".into(),
        count: 84,
        sides: 1,
        segments: 4,
        length: 34.0,
        width: 24.0,
        bend: 38.0,
        gravity: 16.0,
        prune_overlap: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 14.0,
        position_max: 84.0,
        pitch: 56.0,
        pitch_variance: 22.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.54, 0.34],
        texture: proc_tex_set("proc://leaf/dill_feathery"),
        ..LeafGenerator::default()
    };

    let mut side_umbels = LeafGenerator::preset_flower(1);
    side_umbels.name = "2) Side Yellow Dill Umbels (3D)".into();
    side_umbels.attachment = AttachmentTarget::Branch;
    side_umbels.count = 18;
    side_umbels.length = 13.0;
    side_umbels.width = 13.0;
    side_umbels.position_mode = PositionMode::Step;
    side_umbels.position_min = 94.0;
    side_umbels.position_max = 100.0;
    side_umbels.color_tint = [0.95, 0.84, 0.14];
    side_umbels.flower_style = FlowerStyle::Hydrangea;
    side_umbels.flower_petals = 6;
    side_umbels.flower_core_color = [0.82, 0.72, 0.12];

    let mut top_umbels = side_umbels.clone();
    top_umbels.name = "3) Apical Yellow Dill Umbels (3D)".into();
    top_umbels.seed = 41;
    top_umbels.attachment = AttachmentTarget::Trunk;
    top_umbels.count = 7;
    top_umbels.length = 15.0;
    top_umbels.width = 15.0;
    top_umbels.position_min = 98.0;
    top_umbels.position_max = 100.0;

    p.leaves.push(side_umbels);
    p.leaves.push(top_umbels);
    p
}

pub fn preset_oregano_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Oregano Herb".into();
    p.general.global_tree_scale = 54.0; // ~0.38m sprawling Origanum vulgare mound
    p.general.seed = 577;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Sprawling Reddish-Green Stems".into(),
        count: 11,
        sides: 5,
        segments: 9,
        length: 68.0,
        radius: 4.4,
        radius_curve: Curve::linear(1.0, 0.40),
        length_mode: DistributionMode::Randomize,
        bend_min: -48.0,
        bend_max: 48.0,
        turn_min: -30.0,
        turn_max: 30.0,
        position_randomize: 110.0,
        base_flare: 0.0,
        bark_color: [0.42, 0.28, 0.24],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Aromatic Spreading Shoots".into(),
        count: 28,
        sides: 4,
        segments: 6,
        length: 44.0,
        position_min: 10.0,
        position_max: 94.0,
        pitch: 58.0,
        yaw_increment: 137.5,
        seek_sun: 20.0,
        bark_color: [0.38, 0.34, 0.24],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Soft Fuzzy Oval Oregano Leaves".into(),
        count: 175,
        sides: 2,
        segments: 2,
        length: 26.0,
        width: 22.0,
        fold: 18.0,
        bend: 20.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 6.0,
        position_max: 98.0,
        color_set_name: String::new(),
        color_tint: [0.30, 0.50, 0.26],
        texture: proc_tex_set("proc://leaf/sage_velvet"),
        ..LeafGenerator::default()
    };

    let mut bracts = LeafGenerator::preset_flower(1);
    bracts.name = "2) Pink-White Flower Bracts (3D)".into();
    bracts.attachment = AttachmentTarget::Branch;
    bracts.count = 20;
    bracts.length = 10.5;
    bracts.width = 9.5;
    bracts.position_min = 84.0;
    bracts.position_max = 100.0;
    bracts.color_tint = [0.96, 0.78, 0.86];
    bracts.flower_style = FlowerStyle::LavenderSpike;
    bracts.flower_petals = 6;
    bracts.flower_core_color = [0.84, 0.56, 0.72];
    p.leaves.push(bracts);
    p.macro_env.leaf_normal_transfer = 0.60;
    p
}
