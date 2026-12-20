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
    // Flowers (4)
    "lavender_clump",
    "sunflower",
    "wildflower_meadow",
    "lotus_pond",
    // Vines & Draped Trees (5)
    "wisteria_tree",
    "ivy_oak",
    "jungle_liana",
    "hanging_ivy",
    "bramble_vine",
];

/// Return UI/library category ("Trees", "Bushes", "Flowers", or "Vines") for a built-in preset name.
pub fn preset_category(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "bush" | "rose_bush" | "hydrangea_bush" | "berry_bush" | "boxwood_hedge" | "azalea_shrub" => "Bushes",
        "lavender_clump" | "sunflower" | "wildflower_meadow" | "lotus_pond" => "Flowers",
        "wisteria_tree" | "ivy_oak" | "jungle_liana" | "hanging_ivy" | "bramble_vine" => "Vines",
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
    let bark = tex_set(
        &[r"Textures\Bark\mossybark02.png", r"Textures\Bark\bark04.png"],
        &[r"Textures\Bark\mossybark02_normal.png"],
        &[r"Textures\Bark\mossybark02_roughness.png"],
        &[],
    );
    let leaf = tex_set(
        &[r"Trees\samples Library\oak\oak leaf.png", r"Textures\Leaves\leaf oak.png"],
        &[r"Trees\samples Library\oak\oak leaf_Normal.png"],
        &[r"Trees\samples Library\oak\oak leaf_Roughness.png"],
        &[r"Trees\samples Library\oak\oak leaf_Translucency.png"],
    );
    p.trunks[0].radius = 44.0;
    p.trunks[0].base_flare = 45.0;
    p.trunks[0].flare_radius = 65.0;
    p.trunks[0].crinkliness = 10.0;
    p.trunks[0].split_count = 2;
    p.trunks[0].split_min = 42.0;
    p.trunks[0].split_max = 68.0;
    p.trunks[0].split_angle = 32.0;
    p.trunks[0].texture = bark.clone();
    p.trunks[0].bark_color = [0.38, 0.32, 0.24];

    p.branches[0].count = 16;
    p.branches[0].branchlet_count = 3;
    p.branches[0].length = 62.0;
    p.branches[0].radius = 64.0;
    p.branches[0].position_min = 38.0;
    p.branches[0].position_max = 96.0;
    p.branches[0].pitch = 52.0;
    p.branches[0].crinkliness = 14.0;
    p.branches[0].gravity = 6.0;
    p.branches[0].seek_sun = 18.0;
    p.branches[0].texture = bark;

    p.leaves[0].count = 320;
    p.leaves[0].length = 44.0;
    p.leaves[0].width = 40.0;
    p.leaves[0].back_faces = BackFaceMode::CrossQuad;
    p.leaves[0].texture = leaf;
    p.leaves[0].color_tint = [0.32, 0.48, 0.22];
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
    p.leaves[0].color_set_name = "Autumn".into();
    p.leaves[0].color_tint = [0.78, 0.34, 0.16];
    p.leaves[0].texture = tex_set(
        &[r"Trees\samples Library\maple\leaf maple.png", r"Textures\Leaves\leaf maple.png"],
        &[r"Trees\samples Library\maple\leaf maple_normal.png"],
        &[],
        &[],
    );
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
    p.leaves[0].count = 360;
    p.leaves[0].length = 58.0;
    p.leaves[0].width = 22.0;
    p.leaves[0].gravity = 65.0;
    p.leaves[0].color_tint = [0.42, 0.58, 0.28];
    p.leaves[0].texture = tex_set(&[r"Trees\samples Library\willow\willow branch.png"], &[], &[], &[]);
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
    p.branches[0].bark_color = [0.34, 0.23, 0.21];
    p.branches[0].texture = bark;
    p.leaves[0].count = 320;
    p.leaves[0].length = 46.0;
    p.leaves[0].width = 44.0;
    p.leaves[0].color_tint = [1.0, 0.88, 0.92];
    p.leaves[0].color_set_name = String::new();
    p.leaves[0].texture = proc_tex_set("proc://leaf/sakura_blossom");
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
    p.branches[0].texture = bark;
    p.leaves[0].count = 290;
    p.leaves[0].color_tint = [0.96, 0.56, 0.22];
    p.leaves[0].color_set_name = "Autumn".into();
    p.leaves[0].texture = proc_tex_set("proc://leaf/maple_autumn");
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
    p.leaves[0].color_tint = [0.98, 0.94, 0.96];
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
    p.branches[0].crinkliness = 20.0;
    p.branches[0].bark_color = [0.46, 0.43, 0.39];
    p.branches[0].texture = bark;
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
// v0.6.0 BOTANICAL EXPANSION — BUSHES, 3D FLOWERS, & 3D VINES
// =========================================================================

pub fn preset_rose_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Rose Bush".into();
    p.general.global_tree_scale = 175.0;
    p.general.seed = 24;
    let cane_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Rose Canes".into(),
        count: 7,
        sides: 8,
        segments: 12,
        length: 68.0,
        radius: 9.0,
        radius_curve: Curve::linear(1.0, 0.32),
        crinkliness: 12.0,
        bend_min: -32.0,
        bend_max: 32.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 48.0,
        base_flare: 10.0,
        bark_color: [0.26, 0.36, 0.18],
        texture: cane_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Flowering Shoots".into(),
        count: 28,
        sides: 6,
        segments: 8,
        length: 52.0,
        radius: 56.0,
        position_min: 14.0,
        position_max: 96.0,
        pitch: 58.0,
        gravity: 14.0,
        seek_sun: 18.0,
        crinkliness: 10.0,
        bark_color: [0.24, 0.38, 0.16],
        texture: cane_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Rose Foliage".into(),
        count: 240,
        length: 34.0,
        width: 30.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 10.0,
        position_max: 96.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.46, 0.18],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut crimson = LeafGenerator::preset_flower(1);
    crimson.name = "2) Crimson Roses (3D)".into();
    crimson.count = 36;
    crimson.length = 21.0;
    crimson.width = 21.0;
    crimson.position_min = 42.0;
    crimson.position_max = 100.0;
    crimson.color_tint = [0.90, 0.14, 0.28];
    crimson.flower_style = FlowerStyle::Rose;
    crimson.flower_petals = 8;
    crimson.flower_core_color = [0.98, 0.80, 0.18];

    let mut blush = crimson.clone();
    blush.name = "3) Blush Roses (3D)".into();
    blush.seed = 41;
    blush.count = 18;
    blush.length = 18.0;
    blush.width = 18.0;
    blush.color_tint = [0.98, 0.56, 0.70];

    p.leaves.push(crimson);
    p.leaves.push(blush);
    p.macro_env.leaf_normal_transfer = 0.55;
    p
}

pub fn preset_hydrangea_bush() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Hydrangea Bush".into();
    p.general.global_tree_scale = 165.0;
    p.general.seed = 33;
    let stem_tex = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Shrub Stems".into(),
        count: 7,
        sides: 8,
        segments: 10,
        length: 62.0,
        radius: 11.0,
        bend_min: -30.0,
        bend_max: 30.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 30.0,
        bark_color: [0.34, 0.30, 0.22],
        texture: stem_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Shrub Branches".into(),
        count: 24,
        sides: 5,
        segments: 7,
        length: 48.0,
        position_min: 18.0,
        position_max: 95.0,
        pitch: 52.0,
        seek_sun: 20.0,
        bark_color: [0.30, 0.34, 0.20],
        texture: stem_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Broad Leaves".into(),
        count: 210,
        length: 40.0,
        width: 36.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 12.0,
        position_max: 92.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.46, 0.20],
        texture: proc_tex_set("proc://leaf/rose_foliage"),
        ..LeafGenerator::default()
    };

    let mut umbels = LeafGenerator::preset_flower(1);
    umbels.name = "2) Hydrangea Umbels (3D)".into();
    umbels.count = 26;
    umbels.length = 52.0;
    umbels.width = 52.0;
    umbels.position_min = 60.0;
    umbels.position_max = 100.0;
    umbels.color_tint = [0.46, 0.58, 0.96];
    umbels.flower_style = FlowerStyle::Hydrangea;
    umbels.flower_petals = 10;
    umbels.flower_core_color = [0.88, 0.92, 1.0];

    let mut lilac = umbels.clone();
    lilac.name = "3) Lilac Umbels (3D)".into();
    lilac.seed = 77;
    lilac.count = 10;
    lilac.color_tint = [0.76, 0.52, 0.94];

    p.leaves.push(umbels);
    p.leaves.push(lilac);
    p.macro_env.leaf_normal_transfer = 0.60;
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
    p.general.global_tree_scale = 155.0;
    p.general.seed = 58;
    let bark = proc_tex_set("proc://bark/beech_smooth");

    p.trunks[0] = TrunkGenerator {
        name: "1) Hedge Cores".into(),
        count: 6,
        sides: 6,
        segments: 8,
        length: 76.0,
        radius: 14.0,
        bend_min: -8.0,
        bend_max: 8.0,
        position_randomize: 62.0,
        bark_color: [0.32, 0.28, 0.22],
        texture: bark.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Dense Twigs".into(),
        count: 34,
        sides: 5,
        segments: 6,
        length: 42.0,
        position_min: 10.0,
        position_max: 96.0,
        pitch: 66.0,
        gravity: 4.0,
        seek_sun: 16.0,
        texture: bark,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Boxwood Foliage".into(),
        count: 380,
        length: 36.0,
        width: 34.0,
        back_faces: BackFaceMode::CrossQuad,
        position_min: 6.0,
        position_max: 100.0,
        color_set_name: String::new(),
        color_tint: [0.22, 0.50, 0.18],
        texture: proc_tex_set("proc://leaf/boxwood_dense"),
        ..LeafGenerator::default()
    };
    p.macro_env.leaf_normal_transfer = 0.72;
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
    p.general.global_tree_scale = 115.0;
    p.general.seed = 71;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Lavender Stalks".into(),
        count: 24,
        sides: 5,
        segments: 10,
        length: 76.0,
        radius: 5.5,
        radius_curve: Curve::linear(1.0, 0.45),
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -26.0,
        turn_max: 26.0,
        position_randomize: 34.0,
        base_flare: 0.0,
        bark_color: [0.36, 0.48, 0.32],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Basal Silver Foliage".into(),
        count: 95,
        length: 34.0,
        width: 14.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 4.0,
        position_max: 45.0,
        bend: 28.0,
        color_set_name: String::new(),
        color_tint: [0.40, 0.56, 0.42],
        texture: proc_tex_set("proc://leaf/fern_blade"),
        ..LeafGenerator::default()
    };

    let mut spikes = LeafGenerator {
        name: "2) Lavender Spikes".into(),
        kind: LeafKind::Flower,
        count: 68,
        length: 34.0,
        width: 18.0,
        back_faces: BackFaceMode::CrossQuad,
        attachment: AttachmentTarget::Trunk,
        position_min: 68.0,
        position_max: 100.0,
        pitch: 6.0,
        pitch_variance: 14.0,
        seek_sun: 82.0,
        gravity: 0.0,
        color_set_name: String::new(),
        color_tint: [0.64, 0.42, 0.94],
        texture: proc_tex_set("proc://flower/lavender_spike"),
        flower_style: FlowerStyle::Card,
        ..LeafGenerator::default()
    };
    spikes.bend = 4.0;

    let mut florets = LeafGenerator::preset_flower(2);
    florets.name = "3) Violet Florets (3D)".into();
    florets.attachment = AttachmentTarget::Trunk;
    florets.count = 32;
    florets.length = 12.0;
    florets.width = 12.0;
    florets.position_min = 76.0;
    florets.position_max = 100.0;
    florets.color_tint = [0.68, 0.46, 0.98];
    florets.flower_style = FlowerStyle::Bell;

    p.leaves.push(spikes);
    p.leaves.push(florets);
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
        count: 3,
        sides: 10,
        segments: 16,
        length: 94.0,
        radius: 13.0,
        radius_curve: Curve::linear(1.0, 0.55),
        bend_min: -12.0,
        bend_max: 18.0,
        turn_min: -14.0,
        turn_max: 14.0,
        position_randomize: 26.0,
        base_flare: 14.0,
        bark_color: [0.30, 0.50, 0.18],
        texture: stalk_tex.clone(),
        ..TrunkGenerator::default()
    };

    p.branches[0] = BranchGenerator {
        name: "1) Side Flower Stems".into(),
        count: 4,
        sides: 6,
        segments: 7,
        length: 26.0,
        position_min: 62.0,
        position_max: 86.0,
        pitch: 42.0,
        seek_sun: 28.0,
        bark_color: [0.30, 0.50, 0.18],
        texture: stalk_tex,
        ..BranchGenerator::default()
    };

    p.leaves[0] = LeafGenerator {
        name: "1) Broad Stalk Leaves".into(),
        count: 36,
        length: 34.0,
        width: 30.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 18.0,
        position_max: 84.0,
        pitch: 56.0,
        bend: 28.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.52, 0.18],
        texture: proc_tex_set("proc://leaf/ivy_heart"),
        ..LeafGenerator::default()
    };

    let mut heads = LeafGenerator::preset_flower(1);
    heads.name = "2) Main Sunflowers (3D)".into();
    heads.attachment = AttachmentTarget::Trunk;
    heads.count = 3;
    heads.length = 56.0;
    heads.width = 56.0;
    heads.position_mode = PositionMode::Step;
    heads.position_min = 98.0;
    heads.position_max = 100.0;
    heads.color_tint = [0.99, 0.78, 0.08];
    heads.flower_style = FlowerStyle::Sunflower;
    heads.flower_petals = 16;
    heads.flower_core_color = [0.22, 0.12, 0.06];

    let mut side_heads = heads.clone();
    side_heads.name = "3) Side Blooms (3D)".into();
    side_heads.attachment = AttachmentTarget::Branch;
    side_heads.count = 4;
    side_heads.length = 28.0;
    side_heads.width = 28.0;
    side_heads.position_min = 95.0;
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

    p.trunks[0] = TrunkGenerator {
        name: "1) Meadow Stems".into(),
        count: 34,
        sides: 5,
        segments: 9,
        length: 64.0,
        radius: 4.5,
        radius_curve: Curve::linear(1.0, 0.40),
        length_mode: DistributionMode::Randomize,
        bend_min: -34.0,
        bend_max: 34.0,
        turn_min: -28.0,
        turn_max: 28.0,
        position_randomize: 260.0,
        base_flare: 0.0,
        bark_color: [0.28, 0.48, 0.18],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Meadow Grass & Leaves".into(),
        count: 135,
        length: 44.0,
        width: 18.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 4.0,
        position_max: 58.0,
        bend: 34.0,
        color_set_name: String::new(),
        color_tint: [0.28, 0.54, 0.20],
        texture: proc_tex_set("proc://leaf/fern_blade"),
        ..LeafGenerator::default()
    };

    let mut daisies = LeafGenerator::preset_wildflower(1);
    daisies.name = "2) White Daisies (3D)".into();
    daisies.attachment = AttachmentTarget::Trunk;
    daisies.count = 40;
    daisies.length = 24.0;
    daisies.width = 24.0;
    daisies.position_min = 78.0;
    daisies.position_max = 100.0;
    daisies.color_tint = [0.99, 0.98, 0.93];
    daisies.flower_style = FlowerStyle::Daisy;
    daisies.flower_petals = 12;

    let mut bluebells = LeafGenerator::preset_flower(2);
    bluebells.name = "3) Bluebells (3D)".into();
    bluebells.seed = 19;
    bluebells.attachment = AttachmentTarget::Trunk;
    bluebells.count = 28;
    bluebells.length = 20.0;
    bluebells.width = 20.0;
    bluebells.position_min = 66.0;
    bluebells.position_max = 96.0;
    bluebells.color_tint = [0.40, 0.54, 0.98];
    bluebells.flower_style = FlowerStyle::Bell;

    let mut tulips = LeafGenerator::preset_flower(3);
    tulips.name = "4) Coral Tulips (3D)".into();
    tulips.seed = 43;
    tulips.attachment = AttachmentTarget::Trunk;
    tulips.count = 22;
    tulips.length = 22.0;
    tulips.width = 22.0;
    tulips.position_min = 82.0;
    tulips.position_max = 100.0;
    tulips.color_tint = [0.98, 0.36, 0.26];
    tulips.flower_style = FlowerStyle::Tulip;

    p.leaves.push(daisies);
    p.leaves.push(bluebells);
    p.leaves.push(tulips);
    p
}

pub fn preset_lotus_pond() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Lotus Pond".into();
    p.general.global_tree_scale = 105.0;
    p.general.seed = 104;
    let stem_tex = proc_tex_set("proc://bark/vine_green");

    p.trunks[0] = TrunkGenerator {
        name: "1) Lotus Stalks".into(),
        count: 14,
        sides: 6,
        segments: 10,
        length: 58.0,
        radius: 6.5,
        radius_curve: Curve::linear(1.0, 0.65),
        length_mode: DistributionMode::Randomize,
        bend_min: -18.0,
        bend_max: 18.0,
        position_randomize: 78.0,
        base_flare: 0.0,
        bark_color: [0.24, 0.46, 0.22],
        texture: stem_tex,
        ..TrunkGenerator::default()
    };
    p.branches[0].count = 0;

    p.leaves[0] = LeafGenerator {
        name: "1) Floating Lily Pads".into(),
        count: 26,
        length: 62.0,
        width: 62.0,
        attachment: AttachmentTarget::Trunk,
        position_min: 8.0,
        position_max: 24.0,
        pitch: 86.0,
        pitch_variance: 8.0,
        bend: 6.0,
        fold: 4.0,
        gravity: 0.0,
        seek_sun: 0.0,
        color_set_name: String::new(),
        color_tint: [0.20, 0.48, 0.22],
        texture: proc_tex_set("proc://leaf/ivy_heart"),
        ..LeafGenerator::default()
    };

    let mut lotuses = LeafGenerator::preset_flower(1);
    lotuses.name = "2) Sacred Lotuses (3D)".into();
    lotuses.attachment = AttachmentTarget::Trunk;
    lotuses.count = 11;
    lotuses.length = 50.0;
    lotuses.width = 50.0;
    lotuses.position_min = 86.0;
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
    p.general.global_tree_scale = 540.0;
    p.general.seed = 112;
    let bark = proc_tex_set("proc://bark/mossy_ancient");

    p.trunks[0].radius = 36.0;
    p.trunks[0].bend_min = -18.0;
    p.trunks[0].bend_max = 22.0;
    p.trunks[0].crinkliness = 14.0;
    p.trunks[0].split_count = 3;
    p.trunks[0].split_min = 48.0;
    p.trunks[0].split_max = 72.0;
    p.trunks[0].split_angle = 40.0;
    p.trunks[0].bark_color = [0.34, 0.28, 0.24];
    p.trunks[0].texture = bark.clone();

    p.branches[0].count = 18;
    p.branches[0].branchlet_count = 2;
    p.branches[0].position_min = 52.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].length = 64.0;
    p.branches[0].pitch = 72.0;
    p.branches[0].gravity = 18.0;
    p.branches[0].bark_color = [0.34, 0.28, 0.24];
    p.branches[0].texture = bark;

    p.leaves[0].count = 220;
    p.leaves[0].length = 38.0;
    p.leaves[0].width = 34.0;
    p.leaves[0].color_set_name = String::new();
    p.leaves[0].color_tint = [0.30, 0.54, 0.24];
    p.leaves[0].texture = proc_tex_set("proc://leaf/birch_leaves");

    let mut racemes = VineGenerator::preset_wisteria(0);
    racemes.count = 32;
    racemes.length_m = 1.95;
    racemes.flowers_per_vine = 5;
    racemes.flower_size_m = 0.42;
    racemes.leaves_per_vine = 4;

    let mut trunk_vine = VineGenerator::preset_ivy(1);
    trunk_vine.name = "2) Climbing Wisteria Vine".into();
    trunk_vine.count = 3;
    trunk_vine.helix_turns = 2.4;
    trunk_vine.leaves_per_vine = 16;
    trunk_vine.flowers_per_vine = 4;
    trunk_vine.flower_style = FlowerStyle::Wisteria;
    trunk_vine.flower_size_m = 0.28;
    trunk_vine.flower_color = [0.80, 0.66, 0.99];

    p.vines = vec![racemes, trunk_vine];
    p.macro_env.leaf_normal_transfer = 0.62;
    p.macro_env.collar_weld = 0.65;
    p
}

pub fn preset_ivy_oak() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Ivy Oak".into();
    p.general.global_tree_scale = 820.0;
    p.general.seed = 128;
    let bark = proc_tex_set("proc://bark/mossy_ancient");
    p.trunks[0].texture = bark.clone();
    p.branches[0].texture = bark;
    p.leaves[0].texture = proc_tex_set("proc://leaf/oak_cluster");

    let mut ivy = VineGenerator::preset_ivy(0);
    ivy.count = 9;
    ivy.helix_turns = 3.2;
    ivy.leaves_per_vine = 56;
    ivy.leaf_size_m = 0.46;
    ivy.radius_mm = 22.0;

    let mut moss = VineGenerator::preset_hanging_moss(1);
    moss.count = 20;
    moss.length_m = 2.2;
    moss.leaves_per_vine = 14;
    moss.leaf_size_m = 0.44;

    let mut creep = VineGenerator::preset_creeper(2);
    creep.name = "3) Root Ivy Creepers".into();
    creep.count = 8;
    creep.length_m = 3.2;
    creep.leaves_per_vine = 26;
    creep.leaf_size_m = 0.36;
    creep.flowers_per_vine = 0;

    p.vines = vec![ivy, moss, creep];
    p
}

pub fn preset_jungle_liana() -> TreeProject {
    let mut p = preset_oak();
    p.name = "Jungle Liana".into();
    p.general.global_tree_scale = 880.0;
    p.general.seed = 144;
    let bark = proc_tex_set("proc://bark/mossy_ancient");
    p.trunks[0].radius = 40.0;
    p.trunks[0].base_flare = 64.0;
    p.trunks[0].flare_radius = 85.0;
    p.trunks[0].texture = bark.clone();
    p.branches[0].count = 14;
    p.branches[0].position_min = 50.0;
    p.branches[0].position_max = 98.0;
    p.branches[0].length = 68.0;
    p.branches[0].texture = bark;
    p.leaves[0].count = 260;
    p.leaves[0].color_tint = [0.22, 0.50, 0.18];
    p.leaves[0].texture = proc_tex_set("proc://leaf/fern_blade");

    let mut lianas = VineGenerator::preset_liana(0);
    lianas.count = 14;
    lianas.sag = 0.46;
    lianas.leaves_per_vine = 18;
    lianas.flowers_per_vine = 4;

    let mut curtain = VineGenerator::preset_hanging_moss(1);
    curtain.name = "2) Aerial Roots & Moss".into();
    curtain.count = 20;
    curtain.length_m = 2.4;

    let mut climber = VineGenerator::preset_ivy(2);
    climber.name = "3) Trunk Strangler Vines".into();
    climber.count = 4;
    climber.radius_mm = 20.0;
    climber.leaves_per_vine = 26;

    p.vines = vec![lianas, curtain, climber];
    p
}

pub fn preset_hanging_ivy() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Hanging Ivy".into();
    p.general.global_tree_scale = 200.0;
    p.general.seed = 156;
    // Standalone pergola / wall-draped hanging curtain (hide anchor stub)
    p.trunks[0].visible = false;
    p.trunks[0].count = 0;
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    let mut drape = VineGenerator::preset_hanging_moss(0);
    drape.name = "1) Ivy Cascade".into();
    drape.mode = VineMode::HangingCurtain;
    drape.count = 22;
    drape.segments = 16;
    drape.sides = 5;
    drape.length_m = 2.1;
    drape.radius_mm = 8.0;
    drape.sag = 0.18;
    drape.crinkliness = 20.0;
    drape.leaves_per_vine = 26;
    drape.leaf_size_m = 0.22;
    drape.flowers_per_vine = 4;
    drape.flower_size_m = 0.11;
    drape.flower_style = FlowerStyle::Daisy;
    drape.stem_color = [0.24, 0.38, 0.16];
    drape.leaf_color = [0.22, 0.48, 0.20];
    drape.flower_color = [0.98, 0.96, 0.90];
    drape.leaf_texture = proc_tex_set("proc://leaf/ivy_heart");

    p.vines = vec![drape];
    p
}

pub fn preset_bramble_vine() -> TreeProject {
    let mut p = TreeProject::default();
    p.name = "Bramble Vine".into();
    p.general.global_tree_scale = 140.0;
    p.general.seed = 172;
    p.trunks[0].length = 22.0;
    p.trunks[0].radius = 12.0;
    p.trunks[0].texture = proc_tex_set("proc://bark/vine_green");
    p.trunks[0].bark_color = [0.26, 0.34, 0.16];
    p.branches[0].count = 0;
    p.leaves[0].count = 0;

    let mut creeper = VineGenerator::preset_creeper(0);
    creeper.name = "1) Flowering Bramble".into();
    creeper.count = 12;
    creeper.length_m = 2.6;
    creeper.radius_mm = 11.0;
    creeper.leaves_per_vine = 28;
    creeper.leaf_size_m = 0.24;
    creeper.flowers_per_vine = 7;
    creeper.flower_size_m = 0.16;
    creeper.flower_style = FlowerStyle::Rose;
    creeper.flower_color = [0.92, 0.22, 0.38];

    p.vines = vec![creeper];
    p
}
