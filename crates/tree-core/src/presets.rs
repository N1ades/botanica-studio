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
    "pine",
    "willow",
    "fir",
    "bamboo",
    "palm",
    "bush",
    "stump",
    "branch_only",
];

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

    serde_json::json!({
        "presets": PRESET_NAMES,
        "textures": {
            "bark": bark,
            "leaves": leaves,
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
    TextureSet {
        diffuse: find_installed_texture(diffuse),
        normal: find_installed_texture(normal),
        roughness: find_installed_texture(roughness),
        translucency: find_installed_texture(trans),
        displacement: None,
        alpha_mask: None,
    }
}

pub fn build_preset(name: &str) -> Result<TreeProject, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "spruce" => Ok(preset_spruce()),
        "spruce_2m_4br" | "spruce_2m" => Ok(preset_spruce_2m_4br()),
        "oak" => Ok(preset_oak()),
        "birch" => Ok(preset_birch()),
        "maple" => Ok(preset_maple()),
        "pine" => Ok(preset_pine()),
        "willow" => Ok(preset_willow()),
        "fir" => Ok(preset_fir()),
        "bamboo" => Ok(preset_bamboo()),
        "palm" => Ok(preset_palm()),
        "bush" => Ok(preset_bush()),
        "stump" => Ok(preset_stump()),
        "branch_only" | "branch" => Ok(preset_branch_only()),
        _ => Err(format!("Unknown preset '{name}'. Available: {:?}", PRESET_NAMES)),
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
