//! Built-in species presets and automatic Tree It CC0/CC-BY texture library discovery.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::curve::Curve;
use crate::params::*;

pub const PRESET_NAMES: &[&str] = &[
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
    "bush",
    "stump",
    "branch_only",
];

pub const BIOME_NAMES: &[&str] = &[
    "temperate_forest",
    "japanese_garden",
    "boreal_taiga",
    "savanna_desert",
    "tropical_jungle",
    "winter_alpine",
];

/// Build a full TextureSet from a built-in `proc://` URI (zero external assets required!).
pub fn proc_tex_set(base_uri: &str) -> TextureSet {
    TextureSet {
        diffuse: Some(base_uri.to_string()),
        normal: Some(crate::proc_tex::companion_uri(base_uri, "normal")),
        roughness: Some(crate::proc_tex::companion_uri(base_uri, "roughness")),
        translucency: if base_uri.starts_with("proc://leaf/") {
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

    serde_json::json!({
        "presets": PRESET_NAMES,
        "biomes": BIOME_NAMES,
        "textures": {
            "bark": all_bark,
            "leaves": all_leaves,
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
