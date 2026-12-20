//! Built-in 156-species botanical preset registry, 14 Biome Packs, and Tree It texture library discovery.

pub mod existing;
pub mod indoor_succulents_herbs;
pub mod shrubs_flowers;
pub mod trees_tropical;
pub mod veggies_fruits_biomes;

pub use existing::*;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::params::*;

pub const PRESET_NAMES: &[&str] = &[
    // =========================================================================
    // Temperate, Boreal & Ornamental Trees (43: 23 original + 20 new)
    // =========================================================================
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
    // +20 New Temperate, Fruit & Ornamental Trees
    "english_oak",
    "silver_birch",
    "weeping_willow_hero",
    "magnolia_tree",
    "jacaranda",
    "ginkgo_biloba",
    "olive_tree",
    "lemon_tree",
    "orange_tree",
    "fig_tree",
    "pomegranate_tree",
    "peach_blossom",
    "cherry_tree",
    "walnut_tree",
    "european_beech",
    "horse_chestnut",
    "larch_autumn",
    "blue_spruce",
    "cedar_lebanon",
    "eucalyptus",
    // =========================================================================
    // Tropical Trees, Palms & Architectural Exotics (12 new)
    // =========================================================================
    "coconut_palm",
    "date_palm",
    "banana_plant",
    "papaya_tree",
    "banyan_tree",
    "mangrove",
    "dragon_blood_tree",
    "travelers_palm",
    "bird_of_paradise",
    "fiddle_leaf_fig",
    "rubber_plant",
    "cacao_tree",
    // =========================================================================
    // Bushes & Flowering Shrubs (16: 6 original + 10 new)
    // =========================================================================
    "bush",
    "rose_bush",
    "hydrangea_bush",
    "berry_bush",
    "boxwood_hedge",
    "azalea_shrub",
    "camellia_bush",
    "rhododendron",
    "lilac_bush",
    "forsythia",
    "hibiscus_shrub",
    "bougainvillea",
    "jasmine_bush",
    "oleander",
    "holly_bush",
    "juniper_shrub",
    // =========================================================================
    // Grasses, Wetlands & Culinary Herbs (18: 6 original + 12 new)
    // =========================================================================
    "meadow_grass",
    "wheat_field",
    "pampas_grass",
    "cattail_reed",
    "basil_herb",
    "rosemary_herb",
    "mint_herb",
    "thyme_herb",
    "sage_herb",
    "parsley_herb",
    "cilantro_herb",
    "chives_herb",
    "dill_herb",
    "oregano_herb",
    "lavender_english",
    "papyrus_reed",
    "japanese_blood_grass",
    "fly_agaric_cluster",
    // =========================================================================
    // Garden, Wild & Exotic Flowers (27: 7 original + 20 new)
    // =========================================================================
    "lavender_clump",
    "sunflower",
    "wildflower_meadow",
    "lotus_pond",
    "red_poppy",
    "orchid",
    "peony_bush",
    "red_rose",
    "white_lily",
    "dahlia",
    "chrysanthemum",
    "red_tulip",
    "daffodil",
    "bearded_iris",
    "blue_delphinium",
    "foxglove",
    "lupine",
    "marigold",
    "gerbera_daisy",
    "carnation",
    "anemone",
    "protea_king",
    "calla_lily",
    "bleeding_heart",
    "snowdrop",
    "crocus",
    "water_lily_pink",
    // =========================================================================
    // Houseplants, Ferns, Succulents & Cacti (17: 3 original + 14 new)
    // =========================================================================
    "monstera",
    "aloe_vera",
    "snake_plant",
    "boston_fern",
    "maidenhair_fern",
    "staghorn_fern",
    "calathea",
    "peace_lily",
    "pothos_hanging",
    "philodendron",
    "zz_plant",
    "jade_plant",
    "echeveria",
    "agave_blue",
    "saguaro_cactus",
    "prickly_pear",
    "barrel_cactus",
    // =========================================================================
    // Vines & Draped Trees (5 original)
    // =========================================================================
    "wisteria_tree",
    "ivy_oak",
    "jungle_liana",
    "hanging_ivy",
    "bramble_vine",
    // =========================================================================
    // Vegetables, Fruits & Orchard Crops (18: 6 original + 12 new)
    // =========================================================================
    "tomato_plant",
    "pumpkin_vine",
    "corn_stalk",
    "cabbage_patch",
    "carrot_plant",
    "strawberry_patch",
    "bell_pepper_plant",
    "chili_pepper_plant",
    "eggplant_bush",
    "cucumber_vine",
    "zucchini_plant",
    "broccoli_plant",
    "artichoke_plant",
    "radish_plant",
    "onion_plant",
    "pineapple_plant",
    "grape_vine",
    "blueberry_bush",
];

/// Return UI/library category ("Trees", "Tropical", "Bushes", "Grasses", "Flowers", "Plants", "Vines", or "Veggies").
pub fn preset_category(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "coconut_palm" | "date_palm" | "banana_plant" | "papaya_tree" | "banyan_tree"
        | "mangrove" | "dragon_blood_tree" | "travelers_palm" | "bird_of_paradise"
        | "fiddle_leaf_fig" | "rubber_plant" | "cacao_tree" | "palm" | "tropical_fern" => "Tropical",

        "bush" | "rose_bush" | "hydrangea_bush" | "berry_bush" | "boxwood_hedge" | "azalea_shrub"
        | "camellia_bush" | "rhododendron" | "lilac_bush" | "forsythia" | "hibiscus_shrub"
        | "bougainvillea" | "jasmine_bush" | "oleander" | "holly_bush" | "juniper_shrub" => "Bushes",

        "meadow_grass" | "wheat_field" | "pampas_grass" | "cattail_reed" | "basil_herb"
        | "rosemary_herb" | "mint_herb" | "thyme_herb" | "sage_herb" | "parsley_herb"
        | "cilantro_herb" | "chives_herb" | "dill_herb" | "oregano_herb"
        | "lavender_english" | "papyrus_reed" | "japanese_blood_grass" => "Grasses",

        "lavender_clump" | "sunflower" | "wildflower_meadow" | "lotus_pond" | "red_poppy"
        | "orchid" | "peony_bush" | "red_rose" | "white_lily" | "dahlia" | "chrysanthemum"
        | "red_tulip" | "daffodil" | "bearded_iris" | "blue_delphinium" | "foxglove"
        | "lupine" | "marigold" | "gerbera_daisy" | "carnation" | "anemone" | "protea_king"
        | "calla_lily" | "bleeding_heart" | "snowdrop" | "crocus" | "water_lily_pink" => "Flowers",

        "monstera" | "aloe_vera" | "snake_plant" | "boston_fern" | "maidenhair_fern"
        | "staghorn_fern" | "calathea" | "peace_lily" | "pothos_hanging" | "philodendron"
        | "zz_plant" | "jade_plant" | "echeveria" | "agave_blue" | "saguaro_cactus"
        | "prickly_pear" | "barrel_cactus" | "fly_agaric_cluster" => "Plants",

        "wisteria_tree" | "ivy_oak" | "jungle_liana" | "hanging_ivy" | "bramble_vine" => "Vines",

        "tomato_plant" | "pumpkin_vine" | "corn_stalk" | "cabbage_patch" | "carrot_plant"
        | "strawberry_patch" | "bell_pepper_plant" | "chili_pepper_plant" | "eggplant_bush"
        | "cucumber_vine" | "zucchini_plant" | "broccoli_plant" | "artichoke_plant"
        | "radish_plant" | "onion_plant" | "pineapple_plant" | "grape_vine" | "blueberry_bush" => "Veggies",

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
    "mediterranean_orchard",
    "desert_oasis",
    "botanical_conservatory",
    "english_cottage_garden",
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
    roots.push(PathBuf::from(r"C:\Program Files\Tree It"));
    roots
}

fn installed_treeit_root() -> Option<&'static PathBuf> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| default_texture_roots().into_iter().find(|p| p.is_dir())).as_ref()
}

pub fn find_installed_texture(relative_candidates: &[&str]) -> Option<String> {
    let root = installed_treeit_root()?;
    for rel in relative_candidates {
        let p = root.join(rel);
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    None
}

pub fn scan_texture_library() -> serde_json::Value {
    let mut bark = Vec::new();
    let mut leaves = Vec::new();
    let mut stump = Vec::new();
    let mut samples = Vec::new();

    for root in default_texture_roots() {
        if root.is_dir() {
            let tex_root = root.join("Textures");
            if tex_root.is_dir() {
                collect_files_by_ext(&tex_root.join("Bark"), "png", &mut bark, 64);
                collect_files_by_ext(&tex_root.join("Leaves"), "png", &mut leaves, 128);
                collect_files_by_ext(&tex_root.join("Stump"), "png", &mut stump, 32);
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

pub(crate) fn tex_set(diffuse: &[&str], normal: &[&str], roughness: &[&str], trans: &[&str]) -> TextureSet {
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
    let key = name.trim().to_ascii_lowercase();
    if let Some(p) = trees_tropical::build_trees_tropical(&key) {
        return Ok(p);
    }
    if let Some(p) = shrubs_flowers::build_shrubs_flowers(&key) {
        return Ok(p);
    }
    if let Some(p) = indoor_succulents_herbs::build_indoor_succulents_herbs(&key) {
        return Ok(p);
    }
    if let Some(p) = veggies_fruits_biomes::build_veggies_fruits(&key) {
        return Ok(p);
    }
    match key.as_str() {
        "spruce" => Ok(preset_spruce()),
        "spruce_2m_4br" | "spruce_2m" => Ok(preset_spruce_2m_4br()),
        "oak" => Ok(preset_oak()),
        "birch" => Ok(preset_birch()),
        "maple" => Ok(preset_maple()),
        "autumn_maple" | "maple_autumn" => Ok(preset_autumn_maple()),
        "sakura" | "cherry_blossom" => Ok(preset_sakura()),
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
        "rose_bush" | "roses" => Ok(preset_rose_bush()),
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
        _ => Err(format!("Unknown preset '{name}'. Available: {} species", PRESET_NAMES.len())),
    }
}

/// Return species recipes `(preset_name, role_tag, scale_mult, seed_offset)` for a cohesive biome pack.
pub fn biome_species_recipes(biome: &str) -> Result<Vec<(&'static str, &'static str, f32, u32)>, String> {
    let key = biome.trim().to_ascii_lowercase();
    if let Some(extra) = veggies_fruits_biomes::extra_biome_recipes(&key) {
        return Ok(extra);
    }
    match key.as_str() {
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
