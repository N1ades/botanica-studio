//! Built-in species presets and automatic Tree It CC0/CC-BY texture library discovery.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::curve::Curve;
use crate::params::*;

pub const PRESET_NAMES: &[&str] = &[
    // Trees (23)
    "spruce",
    "spruce_2m_4br",
    "oak",
    "birch",
    "maple",
    "autumn_maple",
    "sakura",
    "bonsai",
    "pine",
    "alpine_pine",
    "willow",
    "fir",
    "cypress",
    "redwood",
    "acacia",
    "baobab",
    "apple_blossom",
    "dead_tree",
    "bamboo",
    "palm",
    "tropical_fern",
    "stump",
    "branch_only",
    // Bushes & Shrubs (6)
    "bush",
    "rose_bush",
    "hydrangea_bush",
    "berry_bush",
    "boxwood_hedge",
    "azalea_shrub",
    // Grasses & Culinary Herbs (6)
    "meadow_grass",
    "wheat_field",
    "pampas_grass",
    "cattail_reed",
    "basil_herb",
    "rosemary_herb",
    // Flowers (7)
    "lavender_clump",
    "sunflower",
    "wildflower_meadow",
    "lotus_pond",
    "red_poppy",
    "orchid",
    "peony_bush",
    // Houseplants & Succulents (3)
    "monstera",
    "aloe_vera",
    "snake_plant",
    // Vines & Draped Trees (5)
    "wisteria_tree",
    "ivy_oak",
    "jungle_liana",
    "hanging_ivy",
    "bramble_vine",
    // Vegetables & Garden Crops (6)
    "tomato_plant",
    "pumpkin_vine",
    "corn_stalk",
    "cabbage_patch",
    "carrot_plant",
    "strawberry_patch",
];

/// Return UI/library category ("Trees", "Bushes", "Grasses", "Flowers", "Plants", "Vines", or "Veggies") for a built-in preset name.
pub fn preset_category(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "bush" | "rose_bush" | "hydrangea_bush" | "berry_bush" | "boxwood_hedge" | "azalea_shrub" => "Bushes",
        "meadow_grass" | "wheat_field" | "pampas_grass" | "cattail_reed" | "basil_herb" | "rosemary_herb" => "Grasses",
        "lavender_clump" | "sunflower" | "wildflower_meadow" | "lotus_pond" | "red_poppy" | "orchid" | "peony_bush" => "Flowers",
        "monstera" | "aloe_vera" | "snake_plant" => "Plants",
        "wisteria_tree" | "ivy_oak" | "jungle_liana" | "hanging_ivy" | "bramble_vine" => "Vines",
        "tomato_plant" | "pumpkin_vine" | "corn_stalk" | "cabbage_patch" | "carrot_plant" | "strawberry_patch" => "Veggies",
        _ => "Trees",
    }
}

pub const BIOME_NAMES: &[&str] = &[
    "temperate_forest",
    "japanese_garden",
    "boreal_taiga",
    "savanna_desert",
    "tropical_jungle",
    "winter_alpine",
    "flower_meadow",
    "overgrown_ruins",
    "kitchen_garden",
    "wild_grassland",
];

/// Build a full TextureSet from a built-in `proc://` URI (zero external assets required!).
pub fn proc_tex_set(base_uri: &str) -> TextureSet {
    TextureSet {
        diffuse: Some(base_uri.to_string()),
        normal: Some(crate::proc_tex::companion_uri(base_uri, "normal")),
        roughness: Some(crate::proc_tex::companion_uri(base_uri, "roughness")),
        translucency: if base_uri.starts_with("proc://leaf/") || base_uri.starts_with("proc://flower/") {
            Some(crate::proc_tex::companion_uri(base_uri, "translucency"))
        } else {
            None
        },
        displacement: None,
        alpha_mask: None,
    }
}

fn default_texture_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(env_dir) = std::env::var("TREEIT_INSTALL_DIR") {
        roots.push(PathBuf::from(env_dir));
    }
    roots.push(PathBuf::from(r"C:\Program Files (x86)\Tree It"));
    roots
}

pub fn find_installed_texture(rel_candidates: &[&str]) -> Option<String> {
    for root in default_texture_roots() {
        for rel in rel_candidates {
            let p = root.join(rel);
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    None
}

static TEXTURE_LIB_CACHE: OnceLock<serde_json::Value> = OnceLock::new();

pub fn scan_texture_library() -> serde_json::Value {
    TEXTURE_LIB_CACHE.get_or_init(scan_texture_library_uncached).clone()
}

fn scan_texture_library_uncached() -> serde_json::Value {
    let mut bark = Vec::new();
    let mut leaves = Vec::new();
    let mut stump = Vec::new();
    let mut samples = Vec::new();

    for root in default_texture_roots() {
        let tex_dir = root.join("Textures");
        if tex_dir.is_dir() {
            for (sub, dst) in [("Bark", &mut bark), ("Leaves", &mut leaves), ("Stump", &mut stump)] {
                let d = tex_dir.join(sub);
                if let Ok(rd) = std::fs::read_dir(&d) {
                    for ent in rd.flatten() {
                        let p = ent.path();
                        if p.is_file() {
                            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                                if matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "bmp" | "tga") {
                                    dst.push(p.to_string_lossy().into_owned());
                                }
                            }
                        }
                    }
                }
            }
            let sample_dir = root.join("Trees").join("samples Library");
            if sample_dir.is_dir() {
                collect_files_by_ext(&sample_dir, "png", &mut samples, 200);
            }
            break;
        }
    }

    bark.sort();
    leaves.sort();
    stump.sort();
    samples.sort();

    // Always prepend built-in zero-asset procedural PBR textures so every user has instant PBR materials!
    let mut all_bark: Vec<String> = crate::proc_tex::PROC_BARK_URIS.iter().map(|s| s.to_string()).collect();
    all_bark.extend(bark);
    let mut all_leaves: Vec<String> = crate::proc_tex::PROC_LEAF_URIS.iter().map(|s| s.to_string()).collect();
    all_leaves.extend(leaves);
    let all_flowers: Vec<String> = crate::proc_tex::PROC_FLOWER_URIS.iter().map(|s| s.to_string()).collect();

    serde_json::json!({
        "presets": PRESET_NAMES,
        "biomes": BIOME_NAMES,
        "textures": {
            "bark": all_bark,
            "leaves": all_leaves,
            "flowers": all_flowers,
            "stump": stump,
            "sample_textures": samples,
        }
    })
}

fn collect_files_by_ext(dir: &Path, ext: &str, out: &mut Vec<String>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            if out.len() >= limit {
                break;
            }
            let p = ent.path();
            if p.is_dir() {
                collect_files_by_ext(&p, ext, out, limit);
            } else if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case(ext)).unwrap_or(false) {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
                if !name.contains("_normal") && !name.contains("_roughness") && !name.contains("_trans") {
                    out.push(p.to_string_lossy().into_owned());
                }
            }
        }
    }
}

fn tex_set(diffuse: &[&str], normal: &[&str], roughness: &[&str], trans: &[&str]) -> TextureSet {
    let found_d = find_installed_texture(diffuse);
    if found_d.is_some() {
        return TextureSet {
            diffuse: found_d,
            normal: find_installed_texture(normal),
            roughness: find_installed_texture(roughness),
            translucency: find_installed_texture(trans),
            displacement: None,
            alpha_mask: None,
        };
    }
    // Zero-asset fallback to built-in procedural PBR textures based on path hint
    let hint = diffuse.first().copied().unwrap_or("").to_ascii_lowercase();
    let fallback_uri = if hint.contains("bark") {
        if hint.contains("birch") { "proc://bark/birch_peeling" }
        else if hint.contains("pine") || hint.contains("bark06") { "proc://bark/pine_scaly" }
        else { "proc://bark/oak_fissured" }
    } else if hint.contains("spruce") || hint.contains("pine") || hint.contains("fir") {
        "proc://leaf/spruce_needles"
    } else if hint.contains("birch") {
        "proc://leaf/birch_leaves"
    } else if hint.contains("maple") {
        "proc://leaf/maple_autumn"
    } else if hint.contains("palm") {
        "proc://leaf/palm_frond"
    } else if hint.contains("fern") {
        "proc://leaf/fern_blade"
    } else if !hint.is_empty() {
        "proc://leaf/oak_cluster"
    } else {
        return TextureSet::default();
    };
    proc_tex_set(fallback_uri)
}

pub fn build_preset(name: &str) -> Result<TreeProject, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "spruce" => Ok(preset_spruce()),
        "spruce_2m_4br" | "spruce_2m" => Ok(preset_spruce_2m_4br()),
        "oak" => Ok(preset_oak()),
        "birch" => Ok(preset_birch()),
        "maple" => Ok(preset_maple()),
        "autumn_maple" | "maple_autumn" => Ok(preset_autumn_maple()),
        "sakura" | "cherry" | "cherry_blossom" => Ok(preset_sakura()),
        "bonsai" => Ok(preset_bonsai()),
        "pine" => Ok(preset_pine()),
        "alpine_pine" | "snow_pine" => Ok(preset_alpine_pine()),
        "willow" => Ok(preset_willow()),
        "fir" => Ok(preset_fir()),
        "cypress" => Ok(preset_cypress()),
        "redwood" | "sequoia" => Ok(preset_redwood()),
        "acacia" => Ok(preset_acacia()),
        "baobab" => Ok(preset_baobab()),
        "apple_blossom" | "orchard" => Ok(preset_apple_blossom()),
        "dead_tree" | "dead" | "snag" => Ok(preset_dead_tree()),
        "bamboo" => Ok(preset_bamboo()),
        "palm" => Ok(preset_palm()),
        "tropical_fern" | "fern" => Ok(preset_tropical_fern()),
        "bush" => Ok(preset_bush()),
        "rose_bush" | "roses" | "rose" => Ok(preset_rose_bush()),
        "hydrangea_bush" | "hydrangea" => Ok(preset_hydrangea_bush()),
        "berry_bush" | "berries" => Ok(preset_berry_bush()),
        "boxwood_hedge" | "hedge" | "boxwood" => Ok(preset_boxwood_hedge()),
        "azalea_shrub" | "azalea" | "shrub" => Ok(preset_azalea_shrub()),
        "lavender_clump" | "lavender" => Ok(preset_lavender_clump()),
        "sunflower" | "sunflowers" => Ok(preset_sunflower()),
        "wildflower_meadow" | "wildflowers" | "meadow" => Ok(preset_wildflower_meadow()),
        "lotus_pond" | "lotus" | "water_lily" => Ok(preset_lotus_pond()),
        "red_poppy" | "poppy" => Ok(preset_red_poppy()),
        "orchid" | "phalaenopsis" => Ok(preset_orchid()),
        "peony_bush" | "peony" => Ok(preset_peony_bush()),
        "meadow_grass" | "grass" => Ok(preset_meadow_grass()),
        "wheat_field" | "wheat" => Ok(preset_wheat_field()),
        "pampas_grass" | "pampas" => Ok(preset_pampas_grass()),
        "cattail_reed" | "cattail" | "reed" | "bulrush" => Ok(preset_cattail_reed()),
        "basil_herb" | "basil" => Ok(preset_basil_herb()),
        "rosemary_herb" | "rosemary" => Ok(preset_rosemary_herb()),
        "monstera" | "monstera_deliciosa" => Ok(preset_monstera()),
        "aloe_vera" | "aloe" | "succulent" => Ok(preset_aloe_vera()),
        "snake_plant" | "sansevieria" => Ok(preset_snake_plant()),
        "tomato_plant" | "tomato" => Ok(preset_tomato_plant()),
        "pumpkin_vine" | "pumpkin" => Ok(preset_pumpkin_vine()),
        "corn_stalk" | "corn" | "maize" => Ok(preset_corn_stalk()),
        "cabbage_patch" | "cabbage" => Ok(preset_cabbage_patch()),
        "carrot_plant" | "carrot" => Ok(preset_carrot_plant()),
        "strawberry_patch" | "strawberry" => Ok(preset_strawberry_patch()),
        "wisteria_tree" | "wisteria" => Ok(preset_wisteria_tree()),
        "ivy_oak" | "ivy_tree" => Ok(preset_ivy_oak()),
        "jungle_liana" | "liana" | "liana_tree" => Ok(preset_jungle_liana()),
        "hanging_ivy" | "ivy_curtain" | "ivy" => Ok(preset_hanging_ivy()),
        "bramble_vine" | "bramble" | "creeper" | "vine" => Ok(preset_bramble_vine()),
        "stump" => Ok(preset_stump()),
        "branch_only" | "branch" => Ok(preset_branch_only()),
        _ => Err(format!("Unknown preset '{name}'. Available: {:?}", PRESET_NAMES)),
    }
}

/// Return species recipes `(preset_name, role_tag, scale_mult, seed_offset)` for a cohesive biome pack.
pub fn biome_species_recipes(biome: &str) -> Result<Vec<(&'static str, &'static str, f32, u32)>, String> {
    match biome.trim().to_ascii_lowercase().as_str() {
        "temperate_forest" | "forest" => Ok(vec![
            ("oak", "hero", 1.15, 11),
            ("birch", "medium", 1.0, 23),
            ("maple", "medium", 0.95, 37),
            ("oak", "sapling", 0.55, 53),
            ("bush", "understory", 0.9, 71),
            ("dead_tree", "snag", 0.85, 89),
        ]),
        "japanese_garden" | "japan" | "sakura" => Ok(vec![
            ("sakura", "hero", 1.10, 14),
            ("autumn_maple", "accent", 0.95, 29),
            ("bonsai", "sculpted", 1.0, 41),
            ("bamboo", "grove", 1.05, 59),
            ("willow", "waterside", 0.90, 73),
            ("bush", "moss_shrub", 0.75, 97),
        ]),
        "boreal_taiga" | "taiga" | "conifer" => Ok(vec![
            ("spruce", "hero", 1.20, 17),
            ("fir", "tall", 1.10, 31),
            ("pine", "medium", 1.0, 47),
            ("spruce", "young", 0.58, 61),
            ("stump", "detail", 1.0, 79),
            ("dead_tree", "snag", 0.9, 101),
        ]),
        "savanna_desert" | "savanna" => Ok(vec![
            ("acacia", "hero", 1.12, 19),
            ("baobab", "ancient", 1.05, 35),
            ("acacia", "small", 0.72, 51),
            ("dead_tree", "bleached", 0.80, 67),
            ("bush", "scrub", 0.85, 83),
        ]),
        "tropical_jungle" | "jungle" | "tropical" => Ok(vec![
            ("palm", "hero", 1.15, 13),
            ("palm", "leaning", 0.88, 27),
            ("bamboo", "tall", 1.10, 43),
            ("tropical_fern", "understory", 1.0, 57),
            ("bush", "foliage", 1.15, 77),
        ]),
        "winter_alpine" | "winter" | "alpine" => Ok(vec![
            ("alpine_pine", "hero", 1.15, 21),
            ("spruce", "snowy", 0.95, 39),
            ("birch", "winter", 0.90, 55),
            ("dead_tree", "frost_snag", 0.85, 75),
            ("stump", "snow_stump", 1.0, 93),
        ]),
        "flower_meadow" | "meadow" | "garden" | "flowers" => Ok(vec![
            ("wildflower_meadow", "centerpiece", 1.15, 11),
            ("sunflower", "tall_accent", 1.05, 23),
            ("lavender_clump", "border", 1.0, 37),
            ("rose_bush", "flowering_shrub", 1.0, 53),
            ("hydrangea_bush", "bloom_mound", 0.95, 71),
            ("apple_blossom", "orchard_canopy", 0.90, 89),
        ]),
        "overgrown_ruins" | "ruins" | "vines" | "overgrown" => Ok(vec![
            ("ivy_oak", "ancient_ivy", 1.10, 13),
            ("wisteria_tree", "draped_hero", 1.0, 29),
            ("jungle_liana", "canopy_liana", 1.0, 47),
            ("hanging_ivy", "wall_curtain", 1.05, 61),
            ("bramble_vine", "ground_briar", 1.0, 79),
            ("dead_tree", "ruin_snag", 0.88, 97),
        ]),
        "kitchen_garden" | "garden_crops" | "vegetables" | "veggies" => Ok(vec![
            ("tomato_plant", "staked_tomato", 1.05, 11),
            ("pumpkin_vine", "sprawling_pumpkin", 1.0, 23),
            ("corn_stalk", "tall_maize", 1.05, 37),
            ("cabbage_patch", "brassica_row", 1.0, 53),
            ("carrot_plant", "root_bed", 1.0, 71),
            ("strawberry_patch", "berry_border", 1.0, 89),
            ("basil_herb", "culinary_basil", 1.0, 103),
            ("rosemary_herb", "woody_rosemary", 1.0, 119),
        ]),
        "wild_grassland" | "grassland" | "prairie" | "steppe" => Ok(vec![
            ("meadow_grass", "tussock", 1.10, 17),
            ("wheat_field", "golden_grain", 1.05, 31),
            ("pampas_grass", "plume_hero", 1.0, 47),
            ("cattail_reed", "marsh_edge", 1.0, 61),
            ("red_poppy", "scarlet_accent", 1.05, 79),
            ("wildflower_meadow", "meadow_blooms", 1.0, 97),
            ("sunflower", "tall_helianthus", 0.95, 113),
        ]),
        _ => Err(format!("Unknown biome '{biome}'. Available: {:?}", BIOME_NAMES)),
    }
}

pub fn preset_spruce() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Spruce".to_string();
    p.general.global_tree_scale = 900.0; // 9.0m spruce
    p.general.seed = 7;

    let bark = tex_set(
        &[r"Textures\Bark\bark06.png", r"Textures\Bark\bark01.png"],
        &[r"Textures\Bark\bark06_normal.png"],
        &[r"Textures\Bark\bark06_roughness.png"],
        &[],
    );
    let needle = tex_set(
        &[
            r"Trees\samples Library\spruce\spruce branch 1.png",
            r"Trees\samples Library\spruce\spruce leaf 1.png",
        ],
        &[r"Trees\samples Library\spruce\spruce branch 1_Normal.png"],
        &[r"Trees\samples Library\spruce\spruce branch 1_Roughness.png"],
        &[r"Trees\samples Library\spruce\spruce branch 1_Translucency.png"],
    );

    p.trunks[0] = TrunkGenerator {
        name: "1) Spruce Trunk".into(),
        sides: 14,
        segments: 20,
        length: 100.0,
        radius: 24.0,
        radius_curve: Curve::linear(1.0, 0.03),
        crinkliness: 2.0,
        bend_min: -1.5,
        bend_max: 1.5,
        turn_min: -1.5,
        turn_max: 1.5,
        base_flare: 28.0,
        flare_radius: 40.0,
        texture: bark.clone(),
        bark_color: [0.36, 0.28, 0.22],
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Main Branches".into(),
        count: 34,
        sides: 7,
        segments: 10,
        length: 44.0,
        length_curve: Curve::spruce_length(),
        radius: 50.0,
        position_mode: PositionMode::Whorl,
        position_min: 18.0,
        position_max: 92.0,
        pitch: 74.0,
        pitch_curve: Curve::linear(1.0, 0.65),
        gravity: 14.0,
        seek_sun: 6.0,
        crinkliness: 3.5,
        texture: bark,
        bark_color: [0.34, 0.26, 0.20],
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Spruce Needles".into(),
        count: 260,
        sides: 1,
        segments: 2,
        back_faces: BackFaceMode::CrossQuad,
        length: 36.0,
        width: 30.0,
        bend: 16.0,
        fold: 18.0,
        attachment: AttachmentTarget::Branch,
        attachment_layer: 0,
        position_min: 18.0,
        position_max: 100.0,
        pitch: 10.0,
        pitch_variance: 22.0,
        color_set_name: "Spruce".into(),
        color_tint: [0.24, 0.42, 0.22],
        texture: needle,
        ..LeafGenerator::default()
    };
    p
}

pub fn preset_spruce_2m_4br() -> TreeProject {
    let mut p = preset_spruce();
    p.name = "Spruce 2m 4-Branch".to_string();
    p.general.global_tree_scale = 200.0; // Exact 2.000 m when trunk length = 100!
    p.general.seed = 7;
    p.trunks[0].length = 100.0;
    p.trunks[0].radius = 26.0;
    p.trunks[0].sides = 16;
    p.trunks[0].segments = 20;
    p.trunks[0].bend_min = -1.0;
    p.trunks[0].bend_max = 1.0;
    p.trunks[0].turn_min = -1.0;
    p.trunks[0].turn_max = 1.0;
    p.trunks[0].crinkliness = 1.5;

    p.branches[0].count = 4;
    p.branches[0].position_mode = PositionMode::Step;
    p.branches[0].position_min = 32.0;
    p.branches[0].position_max = 78.0;
    p.branches[0].length = 46.0;
    p.branches[0].length_curve = Curve::linear(1.0, 0.52);
    p.branches[0].radius = 52.0;
    p.branches[0].pitch = 78.0;
    p.branches[0].yaw_mode = DistributionMode::Increase;
    p.branches[0].yaw = 35.0;
    p.branches[0].yaw_increment = 90.0;
    p.branches[0].gravity = 20.0;
    p.branches[0].seek_sun = 4.0;

    p.leaves[0].count = 96;
    p.leaves[0].length = 22.0;
    p.leaves[0].width = 18.0;
    p.leaves[0].position_min = 12.0;
    p.leaves[0].position_max = 100.0;

    // Small conifer crown needles on the upper trunk tip (80..100%)
    let mut crown = p.leaves[0].clone();
    crown.name = "2) Crown Tip".into();
    crown.count = 24;
    crown.length = 16.0;
    crown.width = 14.0;
    crown.attachment = AttachmentTarget::Trunk;
    crown.position_min = 78.0;
    crown.position_max = 100.0;
    p.leaves.push(crown);
    p
}

pub fn preset_oak() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Oak".into();
    p.general.global_tree_scale = 1100.0;
    let bark = proc_tex_set("proc://bark/oak_fissured");
    let leaf = proc_tex_set("proc://leaf/oak_cluster");
    p.trunks[0].radius = 46.0;
    p.trunks[0].base_flare = 54.0;
    p.trunks[0].flare_radius = 78.0;
    p.trunks[0].crinkliness = 15.0;
    p.trunks[0].bend_min = -8.0;
    p.trunks[0].bend_max = 10.0;
    p.trunks[0].split_count = 3;
    p.trunks[0].split_min = 38.0;
    p.trunks[0].split_max = 64.0;
    p.trunks[0].split_angle = 44.0;
    p.trunks[0].texture = bark.clone();
    p.trunks[0].bark_color = [0.28, 0.22, 0.16];

    p.branches[0].count = 18;
    p.branches[0].branchlet_count = 3;
    p.branches[0].length = 68.0;
    p.branches[0].radius = 68.0;
    p.branches[0].position_min = 36.0;
    p.branches[0].position_max = 96.0;
    p.branches[0].pitch = 62.0;
    p.branches[0].crinkliness = 18.0;
    p.branches[0].gravity = 10.0;
    p.branches[0].seek_sun = 14.0;
    p.branches[0].bark_color = [0.28, 0.22, 0.16];
    p.branches[0].texture = bark.clone();

    let mut roots = BranchGenerator::preset_roots(1);
    roots.name = "2) Buttress Roots".into();
    roots.count = 6;
    roots.length = 16.0;
    roots.radius = 58.0;
    roots.position_min = 0.0;
    roots.position_max = 4.0;
    roots.pitch = 124.0;
    roots.gravity = 24.0;
    roots.bark_color = [0.26, 0.20, 0.15];
    roots.texture = bark;
    p.branches.push(roots);

    p.leaves[0].count = 300;
    p.leaves[0].length = 34.0;
    p.leaves[0].width = 32.0;
    p.leaves[0].prune_overlap = 20.0;
    p.leaves[0].back_faces = BackFaceMode::CrossQuad;
    p.leaves[0].texture = leaf.clone();
    p.leaves[0].color_tint = [0.28, 0.48, 0.20];

    let mut outer = p.leaves[0].clone();
    outer.name = "2) Outer Twig Canopy".into();
    outer.seed = 29;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 250;
    outer.length = 28.0;
    outer.width = 26.0;
    outer.prune_overlap = 18.0;
    outer.texture = leaf;
    p.leaves.push(outer);
    p.macro_env.leaf_normal_transfer = 0.65;
    p.macro_env.collar_weld = 0.65;
    p
}

pub fn preset_birch() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Birch".into();
    p.general.global_tree_scale = 850.0;
    let bark = tex_set(
        &[r"Textures\Bark\bark03.png", r"Textures\Bark\bark01.png"],
        &[r"Textures\Bark\bark03_normal.png"],
        &[],
        &[],
    );
    let leaf = tex_set(
        &[r"Trees\samples Library\birch\birch leaf.png", r"Textures\Leaves\leaf elm.png"],
        &[r"Trees\samples Library\birch\birch leaf_Normal.png"],
        &[],
        &[],
    );
    p.trunks[0].radius = 22.0;
    p.trunks[0].crinkliness = 5.0;
    p.trunks[0].bark_color = [0.84, 0.82, 0.78];
    p.trunks[0].texture = bark.clone();

    p.branches[0].count = 22;
    p.branches[0].length = 42.0;
    p.branches[0].radius = 44.0;
    p.branches[0].position_min = 30.0;
    p.branches[0].position_max = 96.0;
    p.branches[0].pitch = 46.0;
    p.branches[0].gravity = 22.0;
    p.branches[0].bark_color = [0.76, 0.74, 0.70];
    p.branches[0].texture = bark;

    p.leaves[0].count = 280;
    p.leaves[0].length = 34.0;
    p.leaves[0].width = 28.0;
    p.leaves[0].color_set_name = "Autumn".into();
    p.leaves[0].color_tint = [0.64, 0.62, 0.22];
    p.leaves[0].texture = leaf;
    p
}

pub fn preset_maple() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Maple".into();
    p.general.global_tree_scale = 900.0;
    let mleaf = tex_set(
        &[r"Trees\samples Library\maple\leaf maple.png", r"Textures\Leaves\leaf maple.png"],
        &[r"Trees\samples Library\maple\leaf maple_normal.png"],
        &[],
        &[],
    );
    for l in &mut p.leaves {
        l.color_set_name = "Autumn".into();
        l.color_tint = [0.78, 0.34, 0.16];
        l.texture = mleaf.clone();
    }
    p
}

pub fn preset_pine() -> TreeProject {
    let mut p = preset_spruce();
    p.name = "Pine".into();
    p.general.global_tree_scale = 1200.0;
    p.trunks[0].radius = 28.0;
    p.trunks[0].bend_min = -4.0;
    p.trunks[0].bend_max = 4.0;
    p.branches[0].count = 18;
    p.branches[0].position_min = 52.0;
    p.branches[0].position_max = 96.0;
    p.branches[0].length = 48.0;
    p.branches[0].pitch = 68.0;
    p.branches[0].seek_sun = 14.0;
    p.leaves[0].texture = tex_set(
        &[r"Trees\samples Library\pine\pine branch.png", r"Trees\samples Library\pine\pine leaf.png"],
        &[r"Trees\samples Library\pine\pine branch_Normal.png"],
        &[],
        &[],
    );
    p
}

pub fn preset_willow() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Willow".into();
    p.general.global_tree_scale = 950.0;
    p.branches[0].count = 20;
    p.branches[0].branchlet_count = 5;
    p.branches[0].gravity = 58.0;
    p.branches[0].seek_sun = 0.0;
    p.branches[0].pitch = 42.0;
    let wleaf = tex_set(&[r"Trees\samples Library\willow\willow branch.png"], &[], &[], &[]);
    for l in &mut p.leaves {
        l.length = 54.0;
        l.width = 20.0;
        l.gravity = 65.0;
        l.color_tint = [0.42, 0.58, 0.28];
        l.texture = wleaf.clone();
    }
    p.leaves[0].count = 320;
    p
}

pub fn preset_fir() -> TreeProject {
    let mut p = preset_spruce();
    p.name = "Fir".into();
    p.branches[0].count = 42;
    p.branches[0].pitch = 62.0;
    p.branches[0].gravity = 8.0;
    p.leaves[0].color_tint = [0.20, 0.38, 0.24];
    p.leaves[0].texture = tex_set(&[r"Trees\samples Library\fir\fir branch.png"], &[], &[], &[]);
    p
}

pub fn preset_bamboo() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bamboo".into();
    p.general.global_tree_scale = 700.0;
    p.trunks[0].count = 5;
    p.trunks[0].radius = 12.0;
    p.trunks[0].radius_curve = Curve::linear(1.0, 0.55);
    p.trunks[0].bellow = 18.0;
    p.trunks[0].bellow_freq = 12.0;
    p.trunks[0].position_randomize = 35.0;
    p.trunks[0].bark_color = [0.44, 0.58, 0.26];
    p.branches[0].count = 16;
    p.branches[0].length = 22.0;
    p.branches[0].position_min = 45.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].pitch = 40.0;
    p.leaves[0].count = 220;
    p.leaves[0].length = 26.0;
    p.leaves[0].width = 14.0;
    p.leaves[0].color_tint = [0.34, 0.56, 0.24];
    p.leaves[0].texture = tex_set(&[r"Trees\samples Library\bamboo\bamboo leaf.png"], &[], &[], &[]);
    p
}

pub fn preset_palm() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Palm".into();
    p.general.global_tree_scale = 800.0;
    p.trunks[0].radius = 24.0;
    p.trunks[0].radius_curve = Curve::linear(1.0, 0.52);
    p.trunks[0].bend_min = 12.0;
    p.trunks[0].bend_max = 22.0;
    p.trunks[0].bellow = 10.0;
    p.trunks[0].bellow_freq = 18.0;
    p.trunks[0].bark_color = [0.46, 0.36, 0.26];
    p.trunks[0].texture = tex_set(&[r"Textures\Bark\palm01.png"], &[], &[], &[]);
    p.branches[0].count = 0;
    p.leaves[0] = LeafGenerator::preset_frond(0);
    p.leaves[0].count = 16;
    p.leaves[0].length = 92.0;
    p.leaves[0].width = 36.0;
    p.leaves[0].bend = 55.0;
    p.leaves[0].color_tint = [0.28, 0.50, 0.20];
    p.leaves[0].texture = tex_set(&[r"Trees\samples Library\curly palm\curly palm leaf.png", r"Textures\Leaves\leaf palm.png"], &[], &[], &[]);
    p
}

pub fn preset_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bush".into();
    p.general.global_tree_scale = 180.0;
    p.trunks[0].count = 4;
    p.trunks[0].length = 70.0;
    p.trunks[0].radius = 16.0;
    p.trunks[0].bend_min = -25.0;
    p.trunks[0].bend_max = 25.0;
    p.trunks[0].position_randomize = 20.0;
    p.branches[0].count = 20;
    p.branches[0].length = 55.0;
    p.branches[0].position_min = 15.0;
    p.branches[0].position_max = 95.0;
    p.leaves[0].count = 260;
    p.leaves[0].length = 38.0;
    p.leaves[0].width = 34.0;
    p
}

pub fn preset_stump() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Stump".into();
    p.general.global_tree_scale = 220.0;
    p.trunks[0].length = 45.0;
    p.trunks[0].radius = 65.0;
    p.trunks[0].base_flare = 65.0;
    p.trunks[0].flare_radius = 90.0;
    p.trunks[0].end_segment = EndCapMode::Caped;
    p.branches[0].count = 0;
    p.leaves[0].count = 0;
    p
}

pub fn preset_branch_only() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Branch".into();
    p.general.global_tree_scale = 150.0;
    p.trunks[0].length = 100.0;
    p.trunks[0].radius = 8.0;
    p.trunks[0].base_flare = 0.0;
    p.branches[0].count = 8;
    p.branches[0].length = 42.0;
    p.branches[0].position_min = 15.0;
    p.branches[0].position_max = 95.0;
    p.leaves[0].count = 80;
    p
}

pub fn preset_sakura() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Sakura".into();
    p.general.global_tree_scale = 580.0;
    p.general.seed = 42;
    let bark = proc_tex_set("proc://bark/sakura_lenticel");
    p.trunks[0].bark_color = [0.34, 0.23, 0.21];
    p.trunks[0].bend_min = -16.0;
    p.trunks[0].bend_max = 22.0;
    p.trunks[0].split_count = 3;
    p.trunks[0].split_angle = 36.0;
    p.trunks[0].texture = bark.clone();
    p.branches[0].count = 16;
    p.branches[0].pitch = 56.0;
    p.branches[0].gravity = 16.0;
    for b in &mut p.branches {
        b.bark_color = [0.34, 0.23, 0.21];
        b.texture = bark.clone();
    }
    let bl = proc_tex_set("proc://leaf/sakura_blossom");
    for l in &mut p.leaves {
        l.color_tint = [1.0, 0.88, 0.92];
        l.color_set_name = String::new();
        l.texture = bl.clone();
    }
    p.leaves[0].count = 280;
    p.leaves[0].length = 38.0;
    p.leaves[0].width = 36.0;
    p.macro_env.leaf_normal_transfer = 0.65;
    p.macro_env.collar_weld = 0.60;
    p
}

pub fn preset_autumn_maple() -> TreeProject {
    let mut p = preset_maple();
    p.name = "Autumn Maple".into();
    p.general.seed = 19;
    let bark = proc_tex_set("proc://bark/beech_smooth");
    p.trunks[0].texture = bark.clone();
    for b in &mut p.branches {
        b.texture = bark.clone();
    }
    let al = proc_tex_set("proc://leaf/maple_autumn");
    for l in &mut p.leaves {
        l.color_tint = [0.96, 0.56, 0.22];
        l.color_set_name = "Autumn".into();
        l.texture = al.clone();
    }
    p.leaves[0].count = 260;
    p.macro_env.leaf_normal_transfer = 0.55;
    p
}

pub fn preset_bonsai() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bonsai".into();
    p.general.global_tree_scale = 115.0;
    p.general.seed = 88;
    let bark = proc_tex_set("proc://bark/mossy_ancient");
    p.trunks[0].radius = 52.0;
    p.trunks[0].length = 72.0;
    p.trunks[0].crinkliness = 22.0;
    p.trunks[0].bend_min = -32.0;
    p.trunks[0].bend_max = 38.0;
    p.trunks[0].base_flare = 65.0;
    p.trunks[0].flare_radius = 95.0;
    p.trunks[0].bark_color = [0.36, 0.31, 0.25];
    p.trunks[0].texture = bark.clone();
    p.branches[0].count = 6;
    p.branches[0].position_min = 48.0;
    p.branches[0].position_max = 94.0;
    p.branches[0].pitch = 78.0;
    p.branches[0].length = 64.0;
    p.branches[0].branchlet_count = 5;
    p.branches[0].texture = bark;
    p.space_colonization.enabled = true;
    p.space_colonization.envelope = CrownEnvelope::BonsaiCloud;
    p.space_colonization.attractor_count = 160;
    p.space_colonization.envelope_radius = 0.72;
    p.space_colonization.envelope_height = 0.45;
    p.space_colonization.envelope_offset_y = 0.72;
    p.space_colonization.influence_dist = 0.55;
    p.space_colonization.kill_dist = 0.09;
    p.space_colonization.step_len = 0.06;
    p.leaves[0].count = 240;
    p.leaves[0].length = 26.0;
    p.leaves[0].width = 24.0;
    p.leaves[0].color_tint = [0.28, 0.50, 0.22];
    p.leaves[0].texture = proc_tex_set("proc://leaf/spruce_needles");
    p.macro_env.leaf_normal_transfer = 0.70;
    p
}

pub fn preset_cypress() -> TreeProject {
    let mut p = preset_spruce();
    p.name = "Cypress".into();
    p.general.global_tree_scale = 850.0;
    p.trunks[0].radius = 18.0;
    p.branches[0].count = 46;
    p.branches[0].length = 18.0;
    p.branches[0].pitch = 26.0;
    p.branches[0].gravity = -8.0;
    p.branches[0].seek_sun = 32.0;
    p.leaves[0].count = 340;
    p.leaves[0].length = 28.0;
    p.leaves[0].width = 22.0;
    p.leaves[0].color_tint = [0.18, 0.34, 0.20];
    p
}

pub fn preset_redwood() -> TreeProject {
    let mut p = preset_pine();
    p.name = "Redwood".into();
    p.general.global_tree_scale = 1800.0;
    let bark = proc_tex_set("proc://bark/pine_scaly");
    p.trunks[0].radius = 38.0;
    p.trunks[0].base_flare = 52.0;
    p.trunks[0].flare_radius = 85.0;
    p.trunks[0].bark_color = [0.46, 0.22, 0.14];
    p.trunks[0].texture = bark.clone();
    p.branches[0].position_min = 48.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].count = 32;
    p.branches[0].length = 28.0;
    p.branches[0].texture = bark;
    p.leaves[0].count = 300;
    p.leaves[0].color_tint = [0.18, 0.35, 0.17];
    p
}

pub fn preset_acacia() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Acacia".into();
    p.general.global_tree_scale = 680.0;
    p.trunks[0].radius = 24.0;
    p.trunks[0].split_count = 3;
    p.trunks[0].split_min = 42.0;
    p.trunks[0].split_max = 68.0;
    p.trunks[0].split_angle = 38.0;
    p.branches[0].count = 16;
    p.branches[0].position_min = 68.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].length = 68.0;
    p.branches[0].pitch = 68.0;
    p.branches[0].gravity = -4.0;
    p.branches[0].seek_sun = 14.0;
    p.leaves[0].count = 260;
    p.leaves[0].length = 42.0;
    p.leaves[0].width = 52.0;
    p.leaves[0].color_tint = [0.44, 0.56, 0.24];
    p.macro_env.leaf_normal_transfer = 0.60;
    p
}

pub fn preset_baobab() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Baobab".into();
    p.general.global_tree_scale = 920.0;
    let bark = proc_tex_set("proc://bark/beech_smooth");
    p.trunks[0].radius = 74.0;
    p.trunks[0].length = 78.0;
    p.trunks[0].bellow = 14.0;
    p.trunks[0].radius_curve = Curve::linear(1.0, 0.62);
    p.trunks[0].bark_color = [0.48, 0.44, 0.40];
    p.trunks[0].texture = bark.clone();
    p.branches[0].count = 12;
    p.branches[0].position_min = 82.0;
    p.branches[0].position_max = 99.0;
    p.branches[0].length = 46.0;
    p.branches[0].radius = 38.0;
    p.branches[0].pitch = 52.0;
    p.branches[0].texture = bark;
    p.leaves[0].count = 160;
    p.leaves[0].color_tint = [0.36, 0.52, 0.22];
    p
}

pub fn preset_apple_blossom() -> TreeProject {
    let mut p = preset_sakura();
    p.name = "Apple Blossom".into();
    p.general.global_tree_scale = 420.0;
    for l in &mut p.leaves {
        l.color_tint = [0.98, 0.94, 0.96];
    }
    let mut fruits = MeshGenerator::default();
    fruits.name = "1) Apples".into();
    fruits.count = 28;
    fruits.scale = 16.0;
    fruits.tint_color = [0.84, 0.18, 0.16];
    p.meshes = vec![fruits];
    p
}

pub fn preset_dead_tree() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Dead Tree".into();
    p.general.global_tree_scale = 640.0;
    let bark = proc_tex_set("proc://bark/mossy_ancient");
    p.trunks[0].crinkliness = 18.0;
    p.trunks[0].bark_color = [0.46, 0.43, 0.39];
    p.trunks[0].texture = bark.clone();
    for b in &mut p.branches {
        b.crinkliness = 20.0;
        b.bark_color = [0.46, 0.43, 0.39];
        b.texture = bark.clone();
    }
    p.leaves.truncate(1);
    p.leaves[0].count = 0;
    p.macro_env.age = 0.85;
    p
}

pub fn preset_alpine_pine() -> TreeProject {
    let mut p = preset_spruce();
    p.name = "Alpine Pine".into();
    p.general.global_tree_scale = 760.0;
    p.macro_env.snow_amount = 0.78;
    p.macro_env.season = 0.35;
    p
}

pub fn preset_tropical_fern() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Tropical Fern".into();
    p.general.global_tree_scale = 140.0;
    p.trunks[0].length = 12.0;
    p.trunks[0].radius = 18.0;
    p.branches[0].count = 0;
    p.leaves[0] = LeafGenerator::preset_frond(0);
    p.leaves[0].count = 14;
    p.leaves[0].length = 88.0;
    p.leaves[0].width = 36.0;
    p.leaves[0].bend = 42.0;
    p.leaves[0].color_tint = [0.24, 0.56, 0.22];
    p.leaves[0].texture = proc_tex_set("proc://leaf/fern_blade");
    p
}

// =========================================================================
// v0.6.0 -> v0.7.0 BOTANICAL OVERHAUL — BUSHES, 3D FLOWERS, & 3D VINES
// =========================================================================

pub fn preset_rose_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Rose Bush".into();
    p.general.global_tree_scale = 160.0;
    p.general.seed = 24;
    let cane_tex = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Rose Canes".into(),
        count: 7,
        sides: 7,
        segments: 11,
        length: 62.0,
        radius: 6.5,
        radius_curve: Curve::linear(1.0, 0.36),
        crinkliness: 12.0,
        bend_min: -36.0,
        bend_max: 36.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 74.0,
        base_flare: 6.0,
        bark_color: [0.30, 0.26, 0.18],
        texture: cane_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Flowering Shoots".into(),
        count: 26,
        sides: 5,
        segments: 7,
        length: 48.0,
        radius: 56.0,
        position_min: 6.0,
        position_max: 96.0,
        pitch: 58.0,
        gravity: 14.0,
        seek_sun: 20.0,
        crinkliness: 8.0,
        bark_color: [0.24, 0.34, 0.16],
        texture: cane_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Rose Foliage".into(),
        count: 220,
        length: 25.0,
        width: 23.0,
        prune_overlap: 15.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 4.0,
        position_max: 94.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.44, 0.16],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut crimson = LeafGenerator::preset_flower(1);
    crimson.name = "2) Crimson Roses (3D)".into();
    crimson.count = 16;
    crimson.length = 12.8;
    crimson.width = 12.8;
    crimson.position_min = 84.0;
    crimson.position_max = 100.0;
    crimson.color_tint = [0.64, 0.04, 0.11]; // Rich deep velvety ruby red (distinct from blush!)
    crimson.flower_style = FlowerStyle::Rose;
    crimson.flower_petals = 7;
    crimson.flower_core_color = [0.32, 0.02, 0.06];

    let mut blush = crimson.clone();
    blush.name = "3) Blush Roses (3D)".into();
    blush.seed = 41;
    blush.count = 10;
    blush.length = 11.4;
    blush.width = 11.4;
    blush.color_tint = [0.98, 0.62, 0.74]; // Distinct soft creamy-pink garden rose

    p.leaves.push(crimson);
    p.leaves.push(blush);
    p.macro_env.leaf_normal_transfer = 0.62;
    p
}

pub fn preset_hydrangea_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Hydrangea Bush".into();
    p.general.global_tree_scale = 148.0;
    p.general.seed = 33;
    let stem_tex = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Shrub Stems".into(),
        count: 7,
        sides: 6,
        segments: 9,
        length: 54.0,
        radius: 6.5,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 68.0,
        bark_color: [0.30, 0.24, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Shrub Branches".into(),
        count: 24,
        sides: 5,
        segments: 6,
        length: 44.0,
        position_min: 6.0,
        position_max: 95.0,
        pitch: 58.0,
        seek_sun: 20.0,
        bark_color: [0.28, 0.30, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Broad Hydrangea Leaves".into(),
        count: 210,
        length: 28.0,
        width: 26.0,
        pitch: 64.0,
        bend: 26.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 2.0,
        position_max: 88.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.46, 0.18],
        texture: proc_tex_set("proc://leaf/hydrangea_broad"),
        ..LeafGenerator::default()
    };

    let mut umbels = LeafGenerator::preset_flower(1);
    umbels.name = "2) Hydrangea Mopheads (3D)".into();
    umbels.count = 10;
    umbels.length = 21.0;
    umbels.width = 21.0;
    umbels.position_min = 86.0;
    umbels.position_max = 100.0;
    umbels.color_tint = [0.42, 0.56, 0.96];
    umbels.flower_style = FlowerStyle::Hydrangea;
    umbels.flower_petals = 10;
    umbels.flower_core_color = [0.88, 0.92, 1.0];

    let mut lilac = umbels.clone();
    lilac.name = "3) Lilac Mopheads (3D)".into();
    lilac.seed = 77;
    lilac.count = 5;
    lilac.length = 19.5;
    lilac.width = 19.5;
    lilac.color_tint = [0.74, 0.50, 0.94];

    p.leaves.push(umbels);
    p.leaves.push(lilac);
    p.macro_env.leaf_normal_transfer = 0.64;
    p
}

pub fn preset_berry_bush() -> TreeProject {
    let mut p = preset_bush();
    p.name = "Berry Bush".into();
    p.general.global_tree_scale = 185.0;
    p.general.seed = 45;
    let bark = proc_tex_set("proc://bark/oak_fissured");
    p.trunks[0].count = 5;
    p.trunks[0].texture = bark.clone();
    p.branches[0].count = 24;
    p.branches[0].texture = bark;
    p.leaves[0].count = 260;
    p.leaves[0].color_set_name = String::new();
    p.leaves[0].color_tint = [0.20, 0.42, 0.18];
    p.leaves[0].texture = proc_tex_set("proc://leaf/boxwood_dense");

    let mut berries = MeshGenerator::default();
    berries.name = "1) Woodland Berries".into();
    berries.count = 56;
    berries.primitive = PrimitiveType::Sphere;
    berries.primitive_sides = 8;
    berries.primitive_segments = 6;
    berries.scale = 14.0;
    berries.position_min = 32.0;
    berries.position_max = 98.0;
    berries.tint_color = [0.88, 0.10, 0.16];
    p.meshes = vec![berries];
    p
}

pub fn preset_boxwood_hedge() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Boxwood Hedge".into();
    p.general.global_tree_scale = 125.0;
    p.general.seed = 58;
    let bark = proc_tex_set("proc://bark/oak_fissured");

    p.trunks[0] = TrunkGenerator {
        name: "1) Hedge Cores".into(),
        count: 6,
        sides: 5,
        segments: 7,
        length: 62.0,
        radius: 6.0,
        bend_min: -14.0,
        bend_max: 14.0,
        position_randomize: 68.0,
        bark_color: [0.24, 0.20, 0.14],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Dense Twigs".into(),
        count: 34,
        branchlet_count: 2,
        sides: 4,
        segments: 5,
        length: 36.0,
        position_min: 2.0,
        position_max: 96.0,
        pitch: 68.0,
        gravity: 6.0,
        seek_sun: 14.0,
        bark_color: [0.22, 0.20, 0.14],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Dense Boxwood Sprigs".into(),
        count: 290,
        length: 17.0,
        width: 16.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 2.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.48, 0.16],
        texture: proc_tex_set("proc://leaf/boxwood_dense"),
        ..LeafGenerator::default()
    };

    let mut outer = p.leaves[0].clone();
    outer.name = "2) Outer Boxwood Tips".into();
    outer.seed = 109;
    outer.attachment = AttachmentTarget::Branchlet;
    outer.attachment_layer = 0;
    outer.count = 160;
    outer.length = 15.0;
    outer.width = 14.0;
    outer.prune_overlap = 12.0;
    outer.color_tint = [0.26, 0.56, 0.18]; // Fresh lighter outer new growth!
    p.leaves.push(outer);
    p.macro_env.leaf_normal_transfer = 0.78;
    p
}

pub fn preset_azalea_shrub() -> TreeProject {
    let mut p = preset_hydrangea_bush();
    p.name = "Azalea Shrub".into();
    p.general.global_tree_scale = 150.0;
    p.general.seed = 64;
    p.leaves[0].texture = proc_tex_set("proc://leaf/boxwood_dense");
    p.leaves[0].count = 240;

    p.leaves.truncate(1);
    let mut blooms = LeafGenerator::preset_flower(1);
    blooms.name = "2) Azalea Blossoms (3D)".into();
    blooms.count = 56;
    blooms.length = 22.0;
    blooms.width = 22.0;
    blooms.position_min = 38.0;
    blooms.position_max = 100.0;
    blooms.color_tint = [0.96, 0.24, 0.58];
    blooms.flower_style = FlowerStyle::Lily;
    blooms.flower_petals = 6;
    blooms.flower_core_color = [0.99, 0.88, 0.36];
    p.leaves.push(blooms);
    p
}

pub fn preset_lavender_clump() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Lavender Clump".into();
    p.general.global_tree_scale = 95.0;
    p.general.seed = 71;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Lavender Stalks".into(),
        count: 32,
        sides: 5,
        segments: 9,
        length: 74.0,
        radius: 2.6,
        radius_curve: Curve::linear(1.0, 0.45),
        length_mode: DistributionMode::Randomize,
        bend_min: -44.0,
        bend_max: 44.0,
        turn_min: -28.0,
        turn_max: 28.0,
        position_randomize: 78.0,
        base_flare: 0.0,
        bark_color: [0.44, 0.52, 0.46], // Muted silvery-sage stalks matching foliage!
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Basal Silver Needles".into(),
        count: 115,
        length: 28.0,
        width: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 46.0,
        bend: 26.0,
        color_set_name: String::new(),
        color_tint: [0.46, 0.58, 0.48],
        texture: proc_tex_set("proc://leaf/lavender_needles"),
        ..LeafGenerator::default()
    };

    // True 3D velvety stacked-whorl verticillaster lavender spikes strictly at stalk tips
    let mut spikes = LeafGenerator::preset_flower(1);
    spikes.name = "2) Lavender Spikes (3D)".into();
    spikes.attachment = AttachmentTarget::Trunk;
    spikes.count = 32;
    spikes.length = 19.0;
    spikes.width = 13.0;
    spikes.position_mode = PositionMode::Step;
    spikes.position_min = 95.0;
    spikes.position_max = 100.0;
    spikes.color_tint = [0.54, 0.36, 0.90];
    spikes.flower_style = FlowerStyle::LavenderSpike;
    spikes.flower_petals = 8;
    spikes.flower_core_color = [0.38, 0.24, 0.74];

    p.leaves.push(spikes);
    p.macro_env.leaf_normal_transfer = 0.52;
    p
}

pub fn preset_sunflower() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Sunflower".into();
    p.general.global_tree_scale = 200.0;
    p.general.seed = 83;
    let stalk_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Sunflower Stalks".into(),
        count: 4,
        sides: 9,
        segments: 16,
        length: 92.0,
        radius: 8.5,
        radius_curve: Curve::linear(1.0, 0.52),
        length_mode: DistributionMode::Randomize,
        bend_min: 14.0,
        bend_max: 28.0, // Graceful heavy flower-head neck nod!
        turn_min: -18.0,
        turn_max: 18.0,
        position_randomize: 195.0, // Spread apart so flower heads never collide in one clump!
        base_flare: 12.0,
        bark_color: [0.28, 0.48, 0.16],
        texture: stalk_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Side Flower Stems".into(),
        count: 2,
        sides: 6,
        segments: 7,
        length: 34.0, // Clear outward reach well below main heads (ZERO bloom clipping!)
        position_min: 52.0,
        position_max: 70.0,
        pitch: 56.0,
        seek_sun: 20.0,
        bark_color: [0.30, 0.52, 0.18],
        texture: stalk_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Cordate Stalk Leaves".into(),
        count: 42,
        length: 26.0,
        width: 24.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 16.0,
        position_max: 84.0,
        pitch: 58.0,
        bend: 24.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.52, 0.18],
        texture: proc_tex_set("proc://leaf/sunflower_cordate"),
        ..LeafGenerator::default()
    };

    let mut heads = LeafGenerator::preset_flower(1);
    heads.name = "2) Main Sunflowers (3D)".into();
    heads.attachment = AttachmentTarget::Trunk;
    heads.count = 4;
    heads.length = 26.0;
    heads.width = 26.0;
    heads.position_mode = PositionMode::Step;
    heads.position_min = 98.0;
    heads.position_max = 100.0;
    heads.color_tint = [0.99, 0.78, 0.08];
    heads.flower_style = FlowerStyle::Sunflower;
    heads.flower_petals = 18;
    heads.flower_core_color = [0.22, 0.12, 0.06];

    let mut side_heads = heads.clone();
    side_heads.name = "3) Side Blooms (3D)".into();
    side_heads.attachment = AttachmentTarget::Branch;
    side_heads.count = 2;
    side_heads.length = 16.0;
    side_heads.width = 16.0;
    side_heads.position_min = 96.0;
    side_heads.position_max = 100.0;

    p.leaves.push(heads);
    p.leaves.push(side_heads);
    p
}

pub fn preset_wildflower_meadow() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Wildflower Meadow".into();
    p.general.global_tree_scale = 110.0;
    p.general.seed = 91;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    // 3 botanically separate species stem groups with varied organic heights (breaks flat tabletop ceiling!)
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Daisy Stems".into(),
            count: 14,
            sides: 5,
            segments: 8,
            length: 66.0,
            radius: 3.4,
            radius_curve: Curve::linear(1.0, 0.45),
            length_mode: DistributionMode::Randomize,
            bend_min: -26.0,
            bend_max: 26.0,
            turn_min: -20.0,
            turn_max: 20.0,
            position_randomize: 265.0,
            base_flare: 0.0,
            bark_color: [0.28, 0.50, 0.18],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Bluebell Scapes".into(),
            count: 12,
            sides: 5,
            segments: 9,
            length: 42.0,
            radius: 3.0,
            radius_curve: Curve::linear(1.0, 0.42),
            length_mode: DistributionMode::Randomize,
            bend_min: -36.0,
            bend_max: 36.0,
            turn_min: -24.0,
            turn_max: 24.0,
            position_randomize: 260.0,
            base_flare: 0.0,
            bark_color: [0.24, 0.46, 0.20],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "3) Tulip Stems".into(),
            count: 10,
            sides: 6,
            segments: 8,
            length: 50.0,
            radius: 4.0,
            radius_curve: Curve::linear(1.0, 0.55),
            length_mode: DistributionMode::Randomize,
            bend_min: -18.0,
            bend_max: 18.0,
            turn_min: -14.0,
            turn_max: 14.0,
            position_randomize: 245.0,
            base_flare: 0.0,
            bark_color: [0.28, 0.52, 0.22],
            texture: stem_tex,
            ..TrunkGenerator::default()
        },
    ];
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Meadow Grass Blades".into(),
        count: 115,
        length: 36.0,
        width: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 99, // spreads across all 3 stem groups
        position_min: 2.0,
        position_max: 38.0,
        bend: 34.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.56, 0.20],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let mut daisies = LeafGenerator::preset_wildflower(1);
    daisies.name = "2) White Daisies (3D)".into();
    daisies.attachment = AttachmentTarget::Trunk;
    daisies.attachment_layer = 0;
    daisies.count = 14;
    daisies.length = 17.0;
    daisies.width = 17.0;
    daisies.position_mode = PositionMode::Step;
    daisies.position_min = 96.0;
    daisies.position_max = 100.0;
    daisies.color_tint = [0.99, 0.98, 0.94];
    daisies.flower_style = FlowerStyle::Daisy;
    daisies.flower_petals = 14;

    let mut bluebells = LeafGenerator::preset_flower(2);
    bluebells.name = "3) Bluebells (3D)".into();
    bluebells.seed = 19;
    bluebells.attachment = AttachmentTarget::Trunk;
    bluebells.attachment_layer = 1;
    bluebells.count = 24;
    bluebells.length = 13.0;
    bluebells.width = 13.0;
    bluebells.position_min = 76.0;
    bluebells.position_max = 100.0;
    bluebells.color_tint = [0.40, 0.54, 0.98];
    bluebells.flower_style = FlowerStyle::Bell;

    let mut tulips = LeafGenerator::preset_flower(3);
    tulips.name = "4) Coral Tulips (3D)".into();
    tulips.seed = 43;
    tulips.attachment = AttachmentTarget::Trunk;
    tulips.attachment_layer = 2;
    tulips.count = 10;
    tulips.length = 16.0;
    tulips.width = 16.0;
    tulips.position_mode = PositionMode::Step;
    tulips.position_min = 96.0;
    tulips.position_max = 100.0;
    tulips.color_tint = [0.98, 0.34, 0.24];
    tulips.flower_style = FlowerStyle::Tulip;

    p.leaves.push(daisies);
    p.leaves.push(bluebells);
    p.leaves.push(tulips);
    p
}

pub fn preset_lotus_pond() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Lotus Pond".into();
    p.general.global_tree_scale = 115.0;
    p.general.seed = 104;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Lotus Stalks".into(),
        count: 5,
        sides: 6,
        segments: 10,
        length: 52.0,
        radius: 3.8,
        radius_curve: Curve::linear(1.0, 0.68),
        length_mode: DistributionMode::Randomize,
        bend_min: -14.0,
        bend_max: 14.0,
        position_randomize: 340.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.46, 0.22],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Floating Lily Pads".into(),
        count: 18,
        length: 38.0,
        width: 38.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 12.0,
        pitch: 90.0,
        pitch_variance: 4.0,
        bend: 2.0,
        fold: 2.0,
        gravity: 0.0,
        seek_sun: 0.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.50, 0.24],
        texture: proc_tex_set("proc://leaf/lily_pad"),
        ..LeafGenerator::default()
    };

    let mut lotuses = LeafGenerator::preset_flower(1);
    lotuses.name = "2) Sacred Lotuses (3D)".into();
    lotuses.attachment = AttachmentTarget::Trunk;
    lotuses.count = 5;
    lotuses.length = 26.0;
    lotuses.width = 26.0;
    lotuses.position_mode = PositionMode::Step;
    lotuses.position_min = 98.0;
    lotuses.position_max = 100.0;
    lotuses.color_tint = [0.98, 0.56, 0.76];
    lotuses.flower_style = FlowerStyle::Lotus;
    lotuses.flower_petals = 10;
    lotuses.flower_core_color = [0.96, 0.82, 0.22];

    p.leaves.push(lotuses);
    p
}

pub fn preset_wisteria_tree() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Wisteria Tree".into();
    p.general.global_tree_scale = 520.0;
    p.general.seed = 112;
    let bark = proc_tex_set("proc://bark/oak_fissured");

    // Gnarled twisted single-trunk weeping umbrella silhouette (no awkward Y-slingshot!)
    p.trunks[0].radius = 38.0;
    p.trunks[0].bend_min = 10.0;
    p.trunks[0].bend_max = 18.0;
    p.trunks[0].crinkliness = 16.0;
    p.trunks[0].split_count = 0;
    p.trunks[0].bark_color = [0.34, 0.28, 0.22];
    p.trunks[0].texture = bark.clone();

    p.branches[0].count = 20;
    p.branches[0].branchlet_count = 2;
    p.branches[0].position_min = 58.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].length = 66.0;
    p.branches[0].pitch = 78.0;
    p.branches[0].gravity = 16.0;
    for b in &mut p.branches {
        b.bark_color = [0.34, 0.28, 0.22];
        b.texture = bark.clone();
    }

    // Airy delicate bronze-tinted spring green pinnate canopy (1 leaf layer keeps DC low!)
    let wleaf = proc_tex_set("proc://leaf/wisteria_pinnate");
    p.leaves.truncate(1);
    p.leaves[0].count = 165;
    p.leaves[0].length = 26.0;
    p.leaves[0].width = 24.0;
    p.leaves[0].color_set_name = String::new();
    p.leaves[0].color_tint = [0.32, 0.52, 0.24];
    p.leaves[0].texture = wleaf.clone();

    // 56 lush billowing 3-fin crossed chandelier wisteria racemes strictly from elevated umbrella branches!
    let mut racemes = VineGenerator::preset_wisteria(0);
    racemes.count = 56;
    racemes.length_m = 1.65;
    racemes.flowers_per_vine = 1;
    racemes.flower_style = FlowerStyle::Card;
    racemes.flower_size_m = 0.46;
    racemes.flower_color = [0.74, 0.56, 0.98];
    racemes.flower_texture = proc_tex_set("proc://flower/wisteria_raceme");
    racemes.leaves_per_vine = 2;
    racemes.leaf_size_m = 0.20;
    racemes.leaf_texture = wleaf;

    let mut trunk_vine = VineGenerator::preset_ivy(1);
    trunk_vine.name = "2) Twisting Wisteria Vine".into();
    trunk_vine.count = 3;
    trunk_vine.radius_mm = 30.0;
    trunk_vine.hug_offset_mm = 8.0;
    trunk_vine.helix_turns = 2.6;
    trunk_vine.leaves_per_vine = 0;
    trunk_vine.flowers_per_vine = 0;
    trunk_vine.stem_color = [0.34, 0.28, 0.22];
    trunk_vine.stem_texture = bark;

    p.vines = vec![racemes, trunk_vine];
    p.macro_env.leaf_normal_transfer = 0.65;
    p.macro_env.collar_weld = 0.65;
    p
}

pub fn preset_ivy_oak() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Ivy Oak".into();
    p.general.global_tree_scale = 820.0;
    p.general.seed = 128;
    let bark = proc_tex_set("proc://bark/oak_fissured");
    p.trunks[0].texture = bark.clone();
    p.branches[0].length = 74.0;
    p.branches[0].pitch = 64.0;
    for b in &mut p.branches {
        b.texture = bark.clone();
    }
    let oak_l = proc_tex_set("proc://leaf/oak_cluster");
    p.leaves.truncate(1);
    p.leaves[0].texture = oak_l;
    p.leaves[0].count = 290;
    p.leaves[0].length = 34.0;
    p.leaves[0].width = 32.0;

    let ivy_l = proc_tex_set("proc://leaf/ivy_heart");
    let mut ivy = VineGenerator::preset_ivy(0);
    ivy.count = 6;
    ivy.helix_turns = 3.2;
    ivy.leaves_per_vine = 48;
    ivy.leaf_size_m = 0.34;
    ivy.radius_mm = 32.0;
    ivy.hug_offset_mm = 10.0;
    ivy.stem_color = [0.26, 0.24, 0.16];
    ivy.leaf_texture = ivy_l.clone();

    // Thick readable hanging ivy drapes (ZERO floating pixel-confetti!)
    let mut drape = VineGenerator::preset_hanging_moss(1);
    drape.name = "2) Hanging Ivy Drapes".into();
    drape.count = 12;
    drape.length_m = 3.2;
    drape.radius_mm = 14.0;
    drape.crinkliness = 32.0;
    drape.leaves_per_vine = 24;
    drape.leaf_size_m = 0.34;
    drape.stem_color = [0.24, 0.34, 0.16];
    drape.leaf_color = [0.20, 0.46, 0.18];
    drape.leaf_texture = ivy_l.clone();

    let mut creep = VineGenerator::preset_creeper(2);
    creep.name = "3) Root Ivy Creepers".into();
    creep.count = 6;
    creep.length_m = 2.8;
    creep.radius_mm = 14.0;
    creep.leaves_per_vine = 26;
    creep.leaf_size_m = 0.34;
    creep.flowers_per_vine = 0;
    creep.leaf_texture = ivy_l;

    p.vines = vec![ivy, drape, creep];
    p
}

pub fn preset_jungle_liana() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Jungle Liana".into();
    p.general.global_tree_scale = 880.0;
    p.general.seed = 144;
    let bark = proc_tex_set("proc://bark/oak_fissured");
    p.trunks[0].radius = 44.0;
    p.trunks[0].base_flare = 74.0;
    p.trunks[0].flare_radius = 95.0;
    p.trunks[0].texture = bark.clone();
    p.branches[0].count = 15;
    p.branches[0].branchlet_count = 2;
    p.branches[0].position_min = 48.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].length = 72.0;
    p.branches[0].pitch = 64.0;
    for b in &mut p.branches {
        b.texture = bark.clone();
    }
    let trop = proc_tex_set("proc://leaf/tropical_canopy");
    p.leaves.truncate(1);
    p.leaves[0].color_set_name = String::new();
    p.leaves[0].color_tint = [0.18, 0.46, 0.16];
    p.leaves[0].texture = trop.clone();
    p.leaves[0].count = 290;
    p.leaves[0].length = 34.0;
    p.leaves[0].width = 32.0;

    // Rough dark woody-brown catenary lianas (NEVER lime-green plastic hoses!) + visible tropical epiphyte clusters
    let mut lianas = VineGenerator::preset_liana(0);
    lianas.count = 9;
    lianas.radius_mm = 42.0;
    lianas.sag = 0.72;
    lianas.crinkliness = 28.0;
    lianas.leaves_per_vine = 16;
    lianas.leaf_size_m = 0.36;
    lianas.flowers_per_vine = 0;
    lianas.stem_color = [0.30, 0.22, 0.15];
    lianas.stem_texture = bark.clone();
    lianas.leaf_texture = trop;

    // Organic wavy woody-brown aerial roots (NEVER ruler-straight neon-green laser lines!)
    let mut aerial = VineGenerator::preset_hanging_moss(1);
    aerial.name = "2) Woody Aerial Roots".into();
    aerial.count = 12;
    aerial.segments = 18;
    aerial.length_m = 8.4;
    aerial.radius_mm = 19.0;
    aerial.crinkliness = 44.0;
    aerial.sag = 0.26;
    aerial.leaves_per_vine = 0;
    aerial.flowers_per_vine = 0;
    aerial.stem_color = [0.32, 0.24, 0.16];
    aerial.stem_texture = bark.clone();

    let mut climber = VineGenerator::preset_ivy(2);
    climber.name = "3) Strangler Woody Vines".into();
    climber.count = 4;
    climber.radius_mm = 34.0;
    climber.hug_offset_mm = 10.0;
    climber.leaves_per_vine = 16;
    climber.leaf_size_m = 0.28;
    climber.stem_color = [0.30, 0.23, 0.16];
    climber.stem_texture = bark;

    p.vines = vec![lianas, aerial, climber];
    p
}

pub fn preset_hanging_ivy() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Hanging Ivy".into();
    p.general.global_tree_scale = 200.0;
    p.general.seed = 156;
    // Standalone pergola-anchored cascade (mesh.rs automatically constructs weathered timber pergola frame)
    p.trunks[0].visible = false;
    p.trunks[0].count = 0;
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    let mut drape = VineGenerator::preset_hanging_moss(0);
    drape.name = "1) Ivy Cascade".into();
    drape.mode = VineMode::HangingCurtain;
    drape.count = 20;
    drape.segments = 18;
    drape.sides = 5;
    drape.length_m = 2.0;
    drape.radius_mm = 7.0;
    drape.sag = 0.16;
    drape.crinkliness = 36.0;
    drape.leaves_per_vine = 24;
    drape.leaf_size_m = 0.22;
    drape.flowers_per_vine = 0; // Authentic Hedera helix ivy — zero foreign daisies!
    drape.stem_color = [0.24, 0.38, 0.16];
    drape.leaf_color = [0.20, 0.46, 0.18];
    drape.leaf_texture = proc_tex_set("proc://leaf/ivy_heart");

    p.vines = vec![drape];
    p
}

pub fn preset_bramble_vine() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bramble Vine".into();
    p.general.global_tree_scale = 125.0;
    p.general.seed = 172;
    let cane_tex = proc_tex_set("proc://bark/oak_fissured");

    // Dense thorny woody central thicket core (eliminates hollow wire-spider look!)
    p.trunks[0] = TrunkGenerator {
        name: "1) Central Briar Core".into(),
        count: 6,
        sides: 5,
        segments: 8,
        length: 44.0,
        radius: 7.0,
        bend_min: -38.0,
        bend_max: 38.0,
        position_randomize: 65.0,
        bark_color: [0.32, 0.20, 0.14],
        texture: cane_tex.clone(),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0] = LeafGenerator {
        name: "1) Inner Thicket Foliage".into(),
        count: 85,
        length: 28.0,
        width: 26.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 10.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.18, 0.40, 0.15],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut creeper = VineGenerator::preset_creeper(0);
    creeper.name = "1) Arching Bramble Canes".into();
    creeper.count = 11;
    creeper.length_m = 1.55;
    creeper.arch_height_m = 0.66; // Tangled woody arching Rubus canes whose tips trail cleanly above soil!
    creeper.radius_mm = 13.0;
    creeper.crinkliness = 32.0;
    creeper.leaves_per_vine = 20;
    creeper.leaf_size_m = 0.30;
    creeper.flowers_per_vine = 2;
    creeper.flower_size_m = 0.14;
    creeper.flower_style = FlowerStyle::Daisy;
    creeper.flower_color = [0.99, 0.94, 0.96];
    creeper.stem_color = [0.32, 0.20, 0.14];
    creeper.stem_texture = cane_tex;
    creeper.leaf_texture = proc_tex_set("proc://leaf/rose_foliage");
    p.vines = vec![creeper];

    // Glossy dark purple-black Rubus blackberries!
    let mut berries = MeshGenerator::default();
    berries.name = "1) Wild Blackberries".into();
    berries.attachment = AttachmentTarget::Branch; // attaches along arching vine canes!
    berries.primitive = PrimitiveType::Sphere;
    berries.primitive_sides = 7;
    berries.primitive_segments = 5;
    berries.count = 24;
    berries.scale = 18.0;
    berries.position_min = 24.0;
    berries.position_max = 78.0;
    berries.tint_color = [0.11, 0.06, 0.15];
    p.meshes = vec![berries];
    p
}

// =========================================================================
// v0.7.0 BOTANICAL EXPANSION — GRASSES, HERBS, FLOWERS, HOUSEPLANTS & VEGETABLES (18 NEW SPECIES)
// =========================================================================

pub fn preset_meadow_grass() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Meadow Grass".into();
    p.general.global_tree_scale = 75.0;
    p.general.seed = 201;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Grass Culms".into(),
        count: 28,
        sides: 4,
        segments: 8,
        length: 62.0,
        radius: 2.2,
        radius_curve: Curve::linear(1.0, 0.20),
        length_mode: DistributionMode::Randomize,
        bend_min: -46.0,
        bend_max: 46.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 140.0,
        base_flare: 0.0,
        bark_color: [0.30, 0.56, 0.20],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Arching Grass Blades".into(),
        count: 145,
        length: 48.0,
        width: 18.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 68.0,
        bend: 38.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.56, 0.20],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.50;
    p
}

pub fn preset_wheat_field() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Wheat Field".into();
    p.general.global_tree_scale = 105.0;
    p.general.seed = 207;
    // Warm golden harvest straw texture (no green/gold phenology clash!)
    let straw_tex = proc_tex_set("proc://bark/wood_pergola");

    p.trunks[0] = TrunkGenerator {
        name: "1) Golden Wheat Culms".into(),
        count: 34,
        sides: 5,
        segments: 10,
        length: 86.0,
        radius: 2.6,
        radius_curve: Curve::linear(1.0, 0.42),
        length_mode: DistributionMode::Randomize,
        bend_min: 14.0,
        bend_max: 32.0, // Graceful heavy nodding harvest wheat sway!
        turn_min: -18.0,
        turn_max: 18.0,
        position_randomize: 240.0,
        base_flare: 0.0,
        bark_color: [0.88, 0.76, 0.36],
        texture: straw_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Dry Golden Wheat Blades".into(),
        count: 68,
        sides: 1,
        segments: 4,
        length: 34.0,
        width: 5.5,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 10.0,
        position_max: 68.0,
        pitch: 42.0,
        bend: 54.0,
        gravity: 20.0,
        color_set_name: String::new(),
        color_tint: [0.88, 0.76, 0.34],
        texture: proc_tex_set("proc://leaf/pampas_plume"), // Warm dry champagne-gold straw blades!
        ..LeafGenerator::default()
    };

    let mut ears = LeafGenerator {
        name: "2) Bearded Wheat Ears".into(),
        kind: LeafKind::Flower,
        count: 34,
        sides: 1,
        segments: 3,
        length: 28.0,
        width: 12.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_mode: PositionMode::Step,
        position_min: 92.0,
        position_max: 100.0,
        pitch: 16.0,
        pitch_variance: 12.0,
        bend: 26.0, // Heavy ripe grain top nod!
        seek_sun: 65.0,
        gravity: 14.0,
        color_set_name: String::new(),
        color_tint: [0.96, 0.84, 0.40],
        texture: proc_tex_set("proc://leaf/wheat_ear"),
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };
    ears.seed = 17;
    p.leaves.push(ears);
    p
}

pub fn preset_pampas_grass() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Pampas Grass".into();
    p.general.global_tree_scale = 230.0;
    p.general.seed = 213;
    let cane_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Plume Culms".into(),
        count: 16,
        sides: 5,
        segments: 10,
        length: 92.0,
        radius: 3.6,
        radius_curve: Curve::linear(1.0, 0.35),
        length_mode: DistributionMode::Randomize,
        bend_min: -26.0,
        bend_max: 26.0,
        turn_min: -18.0,
        turn_max: 18.0,
        position_randomize: 55.0,
        base_flare: 0.0,
        bark_color: [0.54, 0.60, 0.36],
        texture: cane_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Fountain Grass Skirt".into(),
        count: 130,
        sides: 1,
        segments: 4,
        length: 58.0,
        width: 17.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 42.0,
        pitch: 64.0,
        bend: 68.0, // Graceful sweeping fountain arcs!
        gravity: 16.0,
        color_set_name: String::new(),
        color_tint: [0.42, 0.56, 0.34],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let mut plumes = LeafGenerator {
        name: "2) Silky Cream Plumes".into(),
        kind: LeafKind::Flower,
        count: 16,
        sides: 1,
        segments: 3,
        length: 38.0,
        width: 18.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_mode: PositionMode::Step,
        position_min: 88.0,
        position_max: 100.0,
        pitch: 12.0,
        pitch_variance: 12.0,
        bend: 24.0, // Soft curving nodding plumes!
        seek_sun: 74.0,
        gravity: 10.0,
        color_set_name: String::new(),
        color_tint: [0.97, 0.94, 0.86],
        texture: proc_tex_set("proc://leaf/pampas_plume"),
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };
    plumes.seed = 31;
    p.leaves.push(plumes);
    p
}

pub fn preset_cattail_reed() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cattail Reed".into();
    p.general.global_tree_scale = 195.0;
    p.general.seed = 219;
    let reed_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Marsh Stalks".into(),
        count: 12,
        sides: 6,
        segments: 10,
        length: 92.0,
        radius: 3.6,
        radius_curve: Curve::linear(1.0, 0.40),
        length_mode: DistributionMode::Randomize,
        bend_min: -9.0,
        bend_max: 9.0,
        position_randomize: 145.0,
        base_flare: 0.0,
        bark_color: [0.26, 0.48, 0.20],
        texture: reed_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Sword Marsh Reeds".into(),
        count: 85,
        length: 62.0,
        width: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 50.0,
        pitch: 24.0,
        bend: 18.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.48, 0.22],
        texture: proc_tex_set("proc://leaf/meadow_grass"),
        ..LeafGenerator::default()
    };

    let mut spikes = MeshGenerator::default();
    spikes.name = "1) Velvety Cattail Spikes".into();
    spikes.attachment = AttachmentTarget::Trunk;
    spikes.primitive = PrimitiveType::Cylinder;
    spikes.primitive_sides = 10;
    spikes.count = 10;
    spikes.position_mode = PositionMode::Step;
    spikes.position_min = 78.0;
    spikes.position_max = 88.0;
    spikes.scale = 100.0;
    spikes.size_xyz = [17.0, 125.0, 17.0];
    spikes.tint_color = [0.34, 0.17, 0.09];
    p.meshes = vec![spikes];
    p
}

pub fn preset_basil_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Basil Herb".into();
    p.general.global_tree_scale = 52.0;
    p.general.seed = 225;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Sweet Basil Stems".into(),
        count: 6,
        sides: 6,
        segments: 9,
        length: 72.0,
        radius: 5.5,
        radius_curve: Curve::linear(1.0, 0.42),
        bend_min: -26.0,
        bend_max: 26.0,
        turn_min: -20.0,
        turn_max: 20.0,
        position_randomize: 36.0,
        base_flare: 0.0,
        bark_color: [0.28, 0.54, 0.20],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Decussate Shoots".into(),
        count: 18,
        sides: 5,
        segments: 6,
        length: 44.0,
        position_min: 6.0,
        position_max: 92.0,
        pitch: 52.0,
        seek_sun: 24.0,
        bark_color: [0.28, 0.54, 0.20],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Cupped Sweet Basil Leaves".into(),
        count: 115,
        sides: 2,
        segments: 3,
        length: 36.0,
        width: 32.0,
        fold: 34.0, // Pronounced spoon-cupped sweet basil leaves!
        bend: 28.0,
        prune_overlap: 16.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 4.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.58, 0.18],
        texture: proc_tex_set("proc://leaf/basil_cupped"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.56;
    p
}

pub fn preset_rosemary_herb() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Rosemary Herb".into();
    p.general.global_tree_scale = 88.0;
    p.general.seed = 231;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Woody Herb Stems".into(),
        count: 9,
        sides: 6,
        segments: 10,
        length: 76.0,
        radius: 6.5,
        radius_curve: Curve::linear(1.0, 0.35),
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -24.0,
        turn_max: 24.0,
        position_randomize: 44.0,
        base_flare: 6.0,
        bark_color: [0.38, 0.30, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Aromatic Sprigs".into(),
        count: 28,
        sides: 5,
        segments: 7,
        length: 48.0,
        position_min: 16.0,
        position_max: 96.0,
        pitch: 42.0,
        seek_sun: 32.0,
        bark_color: [0.34, 0.34, 0.22],
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Rosemary Needles".into(),
        count: 190,
        length: 28.0,
        width: 14.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 10.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.48, 0.30],
        texture: proc_tex_set("proc://leaf/rosemary_needles"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) Pale Blue Blossoms (3D)".into();
    blossoms.count = 14;
    blossoms.length = 10.0;
    blossoms.width = 8.0;
    blossoms.position_min = 74.0;
    blossoms.position_max = 98.0;
    blossoms.color_tint = [0.64, 0.76, 0.98];
    blossoms.flower_style = FlowerStyle::LavenderSpike;
    blossoms.flower_core_color = [0.48, 0.62, 0.92];
    p.leaves.push(blossoms);
    p.macro_env.leaf_normal_transfer = 0.52;
    p
}

pub fn preset_red_poppy() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Red Poppy".into();
    p.general.global_tree_scale = 75.0;
    p.general.seed = 237;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Poppy Stems".into(),
        count: 9,
        sides: 6,
        segments: 10,
        length: 78.0,
        radius: 3.2,
        radius_curve: Curve::linear(1.0, 0.50),
        length_mode: DistributionMode::Randomize,
        bend_min: -28.0,
        bend_max: 28.0,
        turn_min: -20.0,
        turn_max: 20.0,
        position_randomize: 150.0,
        base_flare: 0.0,
        bark_color: [0.30, 0.50, 0.22],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Ground-Hugging Basal Rosette".into(),
        count: 58,
        length: 30.0,
        width: 18.0,
        pitch: 64.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 1.0,
        position_max: 24.0, // True ground-hugging basal poppy rosette (no floating mid-stem bush!)
        bend: 38.0,
        color_set_name: String::new(),
        color_tint: [0.26, 0.50, 0.22],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut poppies = LeafGenerator::preset_flower(1);
    poppies.name = "2) Scarlet Poppies (3D)".into();
    poppies.attachment = AttachmentTarget::Trunk;
    poppies.count = 9;
    poppies.length = 22.0;
    poppies.width = 22.0;
    poppies.position_mode = PositionMode::Step;
    poppies.position_min = 96.0;
    poppies.position_max = 100.0;
    poppies.color_tint = [0.95, 0.12, 0.10];
    poppies.flower_style = FlowerStyle::Poppy;
    poppies.flower_petals = 4;
    poppies.flower_core_color = [0.06, 0.05, 0.06];
    p.leaves.push(poppies);
    p
}

pub fn preset_orchid() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Orchid".into();
    p.general.global_tree_scale = 72.0;
    p.general.seed = 243;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Arching Orchid Spikes".into(),
        count: 2,
        sides: 7,
        segments: 14,
        length: 88.0,
        radius: 4.0,
        radius_curve: Curve::linear(1.0, 0.38),
        bend_min: 38.0,
        bend_max: 54.0, // Graceful forward waterfall arch on BOTH spikes (no flagpole!)
        turn_min: -18.0,
        turn_max: 18.0,
        position_randomize: 14.0,
        base_flare: 0.0,
        bark_color: [0.20, 0.42, 0.17],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Fleshy Orchid Strap Leaves".into(),
        count: 6,
        sides: 2,
        segments: 4,
        length: 36.0,
        width: 24.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 2.0,
        position_max: 12.0,
        pitch: 74.0,
        bend: 36.0,
        fold: 16.0,
        color_set_name: String::new(),
        color_tint: [0.16, 0.42, 0.16],
        texture: proc_tex_set("proc://leaf/orchid_strap"), // Smooth glossy fleshy oval Phalaenopsis leaves!
        ..LeafGenerator::default()
    };

    let mut blooms = LeafGenerator::preset_flower(1);
    blooms.name = "2) Moth Orchids (3D)".into();
    blooms.attachment = AttachmentTarget::Trunk;
    blooms.count = 8; // 4 well-spaced 3D blooms per arching spike (no pancake kebab!)
    blooms.length = 17.5;
    blooms.width = 17.5;
    blooms.position_mode = PositionMode::Step;
    blooms.position_min = 56.0;
    blooms.position_max = 98.0;
    blooms.color_tint = [0.97, 0.94, 0.98];
    blooms.flower_style = FlowerStyle::Orchid;
    blooms.flower_petals = 5;
    blooms.flower_core_color = [0.82, 0.12, 0.46];
    p.leaves.push(blooms);
    p
}

pub fn preset_peony_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Peony Bush".into();
    p.general.global_tree_scale = 105.0;
    p.general.seed = 249;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Herbaceous Stems".into(),
        count: 10,
        sides: 6,
        segments: 10,
        length: 68.0,
        radius: 6.0,
        radius_curve: Curve::linear(1.0, 0.48),
        bend_min: -32.0,
        bend_max: 32.0,
        turn_min: -22.0,
        turn_max: 22.0,
        position_randomize: 48.0,
        base_flare: 0.0,
        bark_color: [0.32, 0.42, 0.22],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Lateral Shoots".into(),
        count: 22,
        sides: 5,
        segments: 7,
        length: 44.0,
        position_min: 18.0,
        position_max: 92.0,
        pitch: 50.0,
        seek_sun: 22.0,
        bark_color: [0.28, 0.42, 0.20],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Divided Peony Foliage".into(),
        count: 175,
        length: 30.0,
        width: 28.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 12.0,
        position_max: 88.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.44, 0.20],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut peonies = LeafGenerator::preset_flower(1);
    peonies.name = "2) Ruffled Peonies (3D)".into();
    peonies.count = 12;
    peonies.length = 22.0;
    peonies.width = 22.0;
    peonies.position_min = 88.0;
    peonies.position_max = 100.0;
    peonies.color_tint = [0.99, 0.68, 0.78];
    peonies.flower_style = FlowerStyle::Peony;
    peonies.flower_petals = 10;
    peonies.flower_core_color = [0.98, 0.82, 0.22];
    p.leaves.push(peonies);
    p.macro_env.leaf_normal_transfer = 0.58;
    p
}

pub fn preset_monstera() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Monstera".into();
    p.general.global_tree_scale = 125.0;
    p.general.seed = 255;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Climbing Stem".into(),
        count: 1,
        sides: 8,
        segments: 10,
        length: 44.0,
        radius: 16.0,
        radius_curve: Curve::linear(1.0, 0.72),
        bend_min: -12.0,
        bend_max: 16.0,
        bellow: 12.0,
        bellow_freq: 8.0,
        base_flare: 12.0,
        bark_color: [0.20, 0.44, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Sturdy Arching Petioles".into(),
        count: 14,
        sides: 6,
        segments: 9,
        length: 58.0,
        radius: 54.0, // Sturdy fleshy Monstera petioles (no razor-thin wire stems!)
        position_mode: PositionMode::Step,
        position_min: 6.0,
        position_max: 96.0,
        pitch: 52.0,
        yaw_increment: 137.5,
        gravity: 18.0,
        seek_sun: 22.0,
        bark_color: [0.20, 0.44, 0.17],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Fenestrated Monstera Leaves".into(),
        count: 14,
        sides: 3,
        segments: 4, // Smoothly curved 3D midrib fold & downward tip arch (zero flat ping-pong paddles!)
        length: 48.0,
        width: 44.0,
        bend: 34.0,
        fold: 22.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Branch,
        position_mode: PositionMode::Step,
        position_min: 95.0,
        position_max: 100.0,
        pitch: 62.0, // Outward horizontal sun-catching tilt!
        color_set_name: String::new(),
        color_tint: [0.16, 0.46, 0.18],
        texture: proc_tex_set("proc://leaf/monstera_fenestrated"),
        ..LeafGenerator::default()
    };

    let mut aerial = VineGenerator::preset_hanging_moss(0);
    aerial.name = "1) Aerial Roots".into();
    aerial.count = 4;
    aerial.length_m = 0.62;
    aerial.radius_mm = 8.0;
    aerial.crinkliness = 24.0;
    aerial.leaves_per_vine = 0;
    aerial.flowers_per_vine = 0;
    aerial.stem_color = [0.42, 0.32, 0.20];
    aerial.stem_texture = proc_tex_set("proc://bark/beech_smooth");
    p.vines = vec![aerial];
    p
}

pub fn preset_aloe_vera() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Aloe Vera".into();
    p.general.global_tree_scale = 160.0;
    p.general.seed = 261;
    // Tiny concealed basal rhizome anchor so MeshGenerator attaches cleanly at ground level
    p.trunks[0] = TrunkGenerator {
        name: "1) Basal Crown".into(),
        count: 1,
        sides: 5,
        segments: 3,
        length: 4.0,
        radius: 3.0,
        base_flare: 0.0,
        bark_color: [0.22, 0.40, 0.24],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    let mut main_aloe = MeshGenerator::default();
    main_aloe.name = "1) Aloe Vera Rosette (3D)".into();
    main_aloe.attachment = AttachmentTarget::Trunk;
    main_aloe.primitive = PrimitiveType::AloeRosette;
    main_aloe.count = 1;
    main_aloe.position_min = 0.0;
    main_aloe.position_max = 5.0;
    main_aloe.scale = 200.0;
    main_aloe.size_xyz = [148.0, 148.0, 148.0];
    main_aloe.tint_color = [1.0, 1.0, 1.0];

    let mut pup1 = main_aloe.clone();
    pup1.name = "2) Offset Pup A".into();
    pup1.seed = 19;
    pup1.scale = 108.0;
    pup1.offset_xyz = [32.0, 0.0, 20.0]; // Clear spacing prevents inter-rosette blade clipping!

    let mut pup2 = main_aloe.clone();
    pup2.name = "3) Offset Pup B".into();
    pup2.seed = 41;
    pup2.scale = 92.0;
    pup2.offset_xyz = [-28.0, 0.0, -22.0];

    p.meshes = vec![main_aloe, pup1, pup2];
    p
}

pub fn preset_snake_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Snake Plant".into();
    p.general.global_tree_scale = 88.0;
    p.general.seed = 267;

    // Grounded tight overlapping rosette at y = 0 (ZERO visible toothpick stems, ZERO split center alley!)
    p.trunks[0] = TrunkGenerator {
        name: "1) Grounded Rosette Crown".into(),
        count: 16,
        sides: 4,
        segments: 2,
        length: 1.5,
        radius: 0.6,
        position_randomize: 62.0,
        base_flare: 0.0,
        bark_color: [0.12, 0.26, 0.14],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Tiger-Banded Sword Leaves".into(),
        count: 20,
        sides: 2,
        segments: 6, // Smooth concave U-channel sculpted succulent swords!
        length: 84.0,
        width: 17.0,
        bend: 10.0,
        fold: 24.0,
        roll: 16.0,
        roll_variance: 22.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 4.0, // Anchored directly into soil at y = 0!
        pitch: 9.0,
        pitch_variance: 10.0,
        seek_sun: 90.0,
        gravity: 0.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.50, 0.24],
        texture: proc_tex_set("proc://leaf/snake_leaf"),
        ..LeafGenerator::default()
    };
    p
}

pub fn preset_tomato_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Tomato Plant".into();
    p.general.global_tree_scale = 145.0;
    p.general.seed = 273;
    let stem_tex = proc_tex_set("proc://bark/vine_green");
    let stake_tex = proc_tex_set("proc://bark/wood_pergola");

    // Layer 0 = indeterminate tomato main stems; Layer 1 = straight wooden garden stake
    p.trunks = vec![
        TrunkGenerator {
            name: "1) Tomato Vines".into(),
            count: 2,
            sides: 8,
            segments: 14,
            length: 88.0,
            radius: 9.0,
            radius_curve: Curve::linear(1.0, 0.45),
            crinkliness: 12.0,
            bend_min: -18.0,
            bend_max: 18.0,
            turn_min: -16.0,
            turn_max: 16.0,
            position_randomize: 24.0,
            base_flare: 8.0,
            bark_color: [0.24, 0.48, 0.18],
            texture: stem_tex.clone(),
            ..TrunkGenerator::default()
        },
        TrunkGenerator {
            name: "2) Garden Stake".into(),
            count: 1,
            sides: 8,
            segments: 6,
            length: 98.0,
            radius: 7.5,
            radius_curve: Curve::constant(1.0),
            bend_min: 0.0,
            bend_max: 0.0,
            turn_min: 0.0,
            turn_max: 0.0,
            crinkliness: 1.0,
            offset: [6.0, 0.0, -5.0],
            base_flare: 0.0,
            end_segment: EndCapMode::Caped,
            bark_color: [0.58, 0.46, 0.28],
            texture: stake_tex,
            ..TrunkGenerator::default()
        },
    ];

    p.branches[0] = BranchGenerator {
        name: "1) Fruiting Trusses".into(),
        attachment: AttachmentTarget::Trunk,
        attachment_layer: 0, // Strictly on green tomato stems, never on wooden stake!
        count: 20,
        sides: 5,
        segments: 7,
        length: 46.0,
        position_min: 18.0,
        position_max: 94.0,
        pitch: 62.0,
        gravity: 16.0,
        seek_sun: 14.0,
        bark_color: [0.24, 0.48, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Pinnate Tomato Leaves".into(),
        count: 120,
        length: 34.0,
        width: 28.0,
        pitch: 66.0,
        bend: 28.0,
        prune_overlap: 16.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Branch,
        position_min: 10.0,
        position_max: 94.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.46, 0.16],
        texture: proc_tex_set("proc://leaf/tomato_pinnate"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) Yellow Star Blossoms (3D)".into();
    blossoms.count = 8;
    blossoms.length = 7.5;
    blossoms.width = 7.5;
    blossoms.position_min = 70.0;
    blossoms.position_max = 98.0;
    blossoms.color_tint = [0.98, 0.86, 0.16];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.88, 0.68, 0.10];
    p.leaves.push(blossoms);

    let mut ripe = MeshGenerator::default();
    ripe.name = "1) Ripe Red Tomatoes (3D)".into();
    ripe.attachment = AttachmentTarget::Branch;
    ripe.primitive = PrimitiveType::Tomato;
    ripe.count = 14;
    ripe.scale = 118.0;
    ripe.size_xyz = [50.0, 46.0, 50.0];
    ripe.position_min = 30.0;
    ripe.position_max = 84.0;
    ripe.tint_color = [0.90, 0.14, 0.10];

    let mut turning = ripe.clone();
    turning.name = "2) Turning Orange-Green Tomatoes".into();
    turning.seed = 41;
    turning.count = 6;
    turning.scale = 98.0;
    turning.position_min = 62.0;
    turning.position_max = 96.0;
    turning.tint_color = [0.76, 0.56, 0.14];

    p.meshes = vec![ripe, turning];
    p
}

pub fn preset_pumpkin_vine() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Pumpkin Vine".into();
    p.general.global_tree_scale = 140.0;
    p.general.seed = 279;
    p.trunks[0] = TrunkGenerator {
        name: "1) Vine Crown".into(),
        count: 1,
        sides: 6,
        segments: 5,
        length: 12.0,
        radius: 10.0,
        bark_color: [0.24, 0.44, 0.16],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    let mut runners = VineGenerator::preset_creeper(0);
    runners.name = "1) Sprawling Pumpkin Runners".into();
    runners.count = 6;
    runners.segments = 24;
    runners.length_m = 2.8;
    runners.arch_height_m = 0.0;
    runners.radius_mm = 22.0; // Thick sturdy Cucurbita pumpkin runners (no hairline wires!)
    runners.crinkliness = 44.0;
    runners.leaves_per_vine = 22;
    runners.leaf_size_m = 0.56; // Huge broad sky-facing umbrella pumpkin leaves!
    runners.leaf_color = [0.22, 0.48, 0.18];
    runners.leaf_texture = proc_tex_set("proc://leaf/pumpkin_lobed");
    runners.flowers_per_vine = 2;
    runners.flower_style = FlowerStyle::Lily;
    runners.flower_size_m = 0.13;
    runners.flower_color = [0.98, 0.72, 0.10];
    p.vines = vec![runners];

    let mut pumpkins = MeshGenerator::default();
    pumpkins.name = "1) Ribbed Pumpkins (3D)".into();
    pumpkins.attachment = AttachmentTarget::Branch; // Automatically rests alongside sprawling vine_spines!
    pumpkins.primitive = PrimitiveType::Pumpkin;
    pumpkins.count = 4;
    pumpkins.scale = 160.0;
    pumpkins.size_xyz = [150.0, 132.0, 150.0];
    pumpkins.position_min = 38.0; // Spaced outward along runners so zero central clipping!
    pumpkins.position_max = 88.0;
    pumpkins.tint_color = [0.92, 0.44, 0.08];
    p.meshes = vec![pumpkins];
    p
}

pub fn preset_corn_stalk() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Corn Stalk".into();
    p.general.global_tree_scale = 240.0;
    p.general.seed = 285;
    let stalk_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Maize Stalks".into(),
        count: 3,
        sides: 8,
        segments: 16,
        length: 94.0,
        radius: 11.0,
        radius_curve: Curve::linear(1.0, 0.36),
        bellow: 16.0,
        bellow_freq: 10.0,
        bend_min: -6.0,
        bend_max: 6.0,
        position_randomize: 165.0,
        base_flare: 10.0,
        bark_color: [0.34, 0.56, 0.20],
        texture: stalk_tex.clone(),
        ..TrunkGenerator::default()
    };

    // Iconic Zea mays basal brace / prop roots
    let mut prop_roots = BranchGenerator::preset_roots(0);
    prop_roots.name = "1) Brace Prop Roots".into();
    prop_roots.count = 15;
    prop_roots.length = 12.0;
    prop_roots.radius = 48.0;
    prop_roots.position_min = 1.0;
    prop_roots.position_max = 9.0;
    prop_roots.bark_color = [0.38, 0.48, 0.20];
    prop_roots.texture = stalk_tex;
    p.branches = vec![prop_roots];

    p.leaves[0] = LeafGenerator {
        name: "1) Arching Corn Blades".into(),
        count: 38,
        sides: 1,
        segments: 6, // Subdivided gracefully curving corn ribbons (NO stiff straight rulers!)
        length: 42.0,
        width: 14.0,
        bend: 66.0,
        gravity: 24.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 14.0,
        position_max: 88.0,
        pitch: 38.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.54, 0.18],
        texture: proc_tex_set("proc://leaf/corn_blade"),
        ..LeafGenerator::default()
    };

    let mut tassels = LeafGenerator {
        name: "2) Apical Corn Tassels".into(),
        kind: LeafKind::Flower,
        count: 3,
        length: 20.0,
        width: 16.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_mode: PositionMode::Step,
        position_min: 96.0,
        position_max: 100.0,
        pitch: 8.0,
        seek_sun: 85.0,
        color_set_name: String::new(),
        color_tint: [0.86, 0.74, 0.36],
        texture: proc_tex_set("proc://leaf/corn_tassel"), // Dedicated airy branched golden corn tassel!
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };
    tassels.seed = 23;
    p.leaves.push(tassels);

    let mut ears = MeshGenerator::default();
    ears.name = "1) Golden Corn Ears (3D)".into();
    ears.attachment = AttachmentTarget::Trunk;
    ears.primitive = PrimitiveType::CornEar;
    ears.count = 6;
    ears.scale = 145.0;
    ears.size_xyz = [75.0, 85.0, 75.0];
    ears.position_min = 38.0;
    ears.position_max = 66.0;
    ears.tint_color = [1.0, 1.0, 1.0];
    p.meshes = vec![ears];
    p
}

pub fn preset_cabbage_patch() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Cabbage Patch".into();
    p.general.global_tree_scale = 95.0;
    p.general.seed = 291;

    p.trunks[0] = TrunkGenerator {
        name: "1) Cabbage Rootstocks".into(),
        count: 3,
        sides: 4,
        segments: 2,
        length: 1.0, // Completely buried inside cabbage heart (ZERO exposed bottom stick!)
        radius: 0.6,
        position_randomize: 340.0,
        base_flare: 0.0,
        bark_color: [0.18, 0.38, 0.24],
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Outer Wrapper Leaves".into(),
        count: 24,
        sides: 2,
        segments: 3, // Smoothly curved cupped outer leaves (no sharp origami triangles!)
        length: 40.0,
        width: 38.0,
        pitch: 76.0,
        bend: 32.0,
        fold: 26.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 0.0,
        position_max: 12.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.50, 0.36], // Dusty glaucous blue-green cabbage bloom!
        texture: proc_tex_set("proc://leaf/cabbage_veined"),
        ..LeafGenerator::default()
    };

    let mut heads = MeshGenerator::default();
    heads.name = "1) Imbricate Cabbage Heads (3D)".into();
    heads.attachment = AttachmentTarget::Trunk;
    heads.primitive = PrimitiveType::CabbageHead;
    heads.count = 3;
    heads.scale = 185.0;
    heads.size_xyz = [150.0, 130.0, 150.0];
    heads.position_min = 0.0;
    heads.position_max = 6.0;
    heads.tint_color = [1.0, 1.0, 1.0];
    p.meshes = vec![heads];
    p
}

pub fn preset_carrot_plant() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Carrot Plant".into();
    p.general.global_tree_scale = 70.0;
    p.general.seed = 297;

    p.trunks[0] = TrunkGenerator {
        name: "1) Carrot Crowns".into(),
        count: 5,
        sides: 5,
        segments: 4,
        length: 6.0,
        radius: 3.5,
        position_randomize: 240.0,
        base_flare: 0.0,
        bark_color: [0.26, 0.52, 0.18],
        texture: proc_tex_set("proc://bark/vine_green"),
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Arching Feathery Carrot Tops".into(),
        count: 46,
        sides: 1,
        segments: 4,
        length: 48.0,
        width: 24.0,
        bend: 46.0, // Graceful radiating arching rosette fronds (NO flat upright leaf walls!)
        pitch: 56.0,
        pitch_variance: 18.0,
        back_faces: BackFaceMode::DoubleSided,
        attachment: AttachmentTarget::Trunk,
        position_min: 50.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.24, 0.56, 0.18],
        texture: proc_tex_set("proc://leaf/carrot_feathery"),
        ..LeafGenerator::default()
    };

    let mut roots = MeshGenerator::default();
    roots.name = "1) Orange Carrot Shoulders (3D)".into();
    roots.attachment = AttachmentTarget::Trunk;
    roots.primitive = PrimitiveType::CarrotRoot;
    roots.count = 5;
    roots.scale = 160.0;
    roots.size_xyz = [125.0, 145.0, 125.0];
    roots.position_min = 0.0;
    roots.position_max = 6.0;
    roots.tint_color = [1.0, 1.0, 1.0];
    p.meshes = vec![roots];
    p
}

pub fn preset_strawberry_patch() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Strawberry Patch".into();
    p.general.global_tree_scale = 44.0; // Authentic low ~0.28m garden strawberry mound!
    p.general.seed = 303;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Strawberry Crowns".into(),
        count: 6,
        sides: 5,
        segments: 5,
        length: 26.0,
        radius: 5.0,
        bend_min: -44.0,
        bend_max: 44.0,
        position_randomize: 195.0,
        base_flare: 0.0,
        bark_color: [0.26, 0.48, 0.18],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Fruiting Peduncles".into(),
        count: 16,
        sides: 4,
        segments: 4,
        length: 44.0,
        position_min: 18.0,
        position_max: 95.0,
        pitch: 72.0,
        gravity: 28.0,
        bark_color: [0.26, 0.50, 0.18],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Trifoliate Leaves".into(),
        count: 82,
        length: 36.0,
        width: 32.0,
        prune_overlap: 14.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 10.0,
        position_max: 94.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.50, 0.18],
        texture: proc_tex_set("proc://leaf/strawberry_trifoliate"),
        ..LeafGenerator::default()
    };

    let mut blossoms = LeafGenerator::preset_flower(1);
    blossoms.name = "2) White Blossoms (3D)".into();
    blossoms.count = 10;
    blossoms.length = 12.0;
    blossoms.width = 12.0;
    blossoms.position_min = 72.0;
    blossoms.position_max = 100.0;
    blossoms.color_tint = [0.99, 0.99, 0.98];
    blossoms.flower_style = FlowerStyle::Daisy;
    blossoms.flower_petals = 5;
    blossoms.flower_core_color = [0.98, 0.84, 0.14];
    p.leaves.push(blossoms);

    let mut berries = MeshGenerator::default();
    berries.name = "1) Ripe Strawberries (3D)".into();
    berries.attachment = AttachmentTarget::Branch;
    berries.primitive = PrimitiveType::Strawberry;
    berries.count = 16;
    berries.scale = 175.0;
    berries.size_xyz = [55.0, 62.0, 55.0];
    berries.position_min = 48.0;
    berries.position_max = 98.0;
    berries.tint_color = [1.0, 1.0, 1.0];
    p.meshes = vec![berries];

    let mut stolons = VineGenerator::preset_creeper(0);
    stolons.name = "1) Ground Stolon Runners".into();
    stolons.count = 4;
    stolons.length_m = 0.72;
    stolons.radius_mm = 3.2;
    stolons.crinkliness = 28.0;
    stolons.leaves_per_vine = 5;
    stolons.leaf_size_m = 0.11;
    stolons.flowers_per_vine = 0;
    stolons.leaf_texture = proc_tex_set("proc://leaf/strawberry_trifoliate");
    p.vines = vec![stolons];
    p
}
