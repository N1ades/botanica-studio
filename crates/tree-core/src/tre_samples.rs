//! Tree It sample library scanner & .tre metadata/texture importer (CC-BY samples Library).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::curve::Curve;
use crate::params::*;
use crate::presets;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TreSampleEntry {
    pub name: String,
    pub category: String,
    pub kind: String, // "tree" | "branch" | "leaf" | "imposter"
    pub path: String,
    pub version_header: String,
    pub textures: Vec<String>,
}

fn treeit_install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(env_dir) = std::env::var("TREEIT_INSTALL_DIR") {
        roots.push(PathBuf::from(env_dir));
    }
    roots.push(PathBuf::from(r"C:\Program Files (x86)\Tree It"));
    roots
}

/// Extract the version header and referenced texture file paths from a `.tre` file.
pub fn inspect_tre_file(path: &Path) -> Result<(String, Vec<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed reading '{}': {e}", path.display()))?;
    let mut version = String::new();
    if let Some(nl) = bytes.iter().position(|&b| b == b'\n') {
        version = String::from_utf8_lossy(&bytes[..nl]).trim().to_string();
    }

    // Scan printable ASCII runs for referenced texture paths (.png/.jpg/.dds/.bmp/.tga)
    let mut textures: Vec<String> = Vec::new();
    let mut run = Vec::new();
    for &b in &bytes {
        if (0x20..=0x7E).contains(&b) {
            run.push(b);
        } else {
            if run.len() >= 5 {
                let s = String::from_utf8_lossy(&run).trim().to_string();
                let sl = s.to_ascii_lowercase();
                if (sl.ends_with(".png") || sl.ends_with(".jpg") || sl.ends_with(".jpeg") || sl.ends_with(".bmp") || sl.ends_with(".tga"))
                    && !sl.contains("no texture")
                    && !textures.iter().any(|t| t.eq_ignore_ascii_case(&s))
                {
                    textures.push(s);
                }
            }
            run.clear();
        }
    }
    Ok((version, textures))
}

fn resolve_tre_texture(raw: &str, tre_path: &Path) -> Option<String> {
    let p = PathBuf::from(raw);
    if p.is_file() {
        return Some(p.to_string_lossy().into_owned());
    }
    if let Some(parent) = tre_path.parent() {
        let cand = parent.join(raw);
        if cand.is_file() {
            return Some(cand.to_string_lossy().into_owned());
        }
        if let Some(fname) = p.file_name() {
            let cand2 = parent.join(fname);
            if cand2.is_file() {
                return Some(cand2.to_string_lossy().into_owned());
            }
        }
    }
    for root in treeit_install_roots() {
        let cand = root.join(raw);
        if cand.is_file() {
            return Some(cand.to_string_lossy().into_owned());
        }
    }
    None
}

static DEFAULT_SAMPLES_CACHE: OnceLock<Vec<TreSampleEntry>> = OnceLock::new();

/// Discover all `.tre` sample files in Tree It's `Trees\samples Library` (or an optional custom dir).
/// Default library scans are cached in memory for sub-100us repeated calls.
pub fn list_tre_samples(custom_dir: Option<&Path>) -> Vec<TreSampleEntry> {
    if custom_dir.is_none() {
        return DEFAULT_SAMPLES_CACHE
            .get_or_init(|| scan_tre_samples_uncached(None))
            .clone();
    }
    scan_tre_samples_uncached(custom_dir)
}

fn scan_tre_samples_uncached(custom_dir: Option<&Path>) -> Vec<TreSampleEntry> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = custom_dir {
        dirs.push(d.to_path_buf());
    } else {
        for root in treeit_install_roots() {
            let lib = root.join("Trees").join("samples Library");
            if lib.is_dir() {
                dirs.push(lib);
                break;
            }
        }
    }

    let mut out = Vec::new();
    for base in dirs {
        collect_tre_recursive(&base, &base, &mut out);
    }
    out.sort_by(|a, b| a.category.cmp(&b.category).then(a.name.cmp(&b.name)));
    out
}

fn collect_tre_recursive(root: &Path, dir: &Path, out: &mut Vec<TreSampleEntry>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            collect_tre_recursive(root, &p, out);
        } else if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("tre")).unwrap_or(false) {
            let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("sample").to_string();
            let rel = p.strip_prefix(root).unwrap_or(&p);
            let category = rel.components().next().and_then(|c| c.as_os_str().to_str()).unwrap_or("general").to_string();
            let nl = name.to_ascii_lowercase();
            let kind = if nl.contains("imposter") {
                "imposter"
            } else if nl.contains("leaf") {
                "leaf"
            } else if nl.contains("branch") {
                "branch"
            } else {
                "tree"
            }.to_string();
            let (version_header, raw_tex) = inspect_tre_file(&p).unwrap_or_default();
            let resolved: Vec<String> = raw_tex
                .iter()
                .filter_map(|r| resolve_tre_texture(r, &p))
                .collect();
            out.push(TreSampleEntry {
                name,
                category,
                kind,
                path: p.to_string_lossy().into_owned(),
                version_header,
                textures: resolved,
            });
        }
    }
}

/// Load a Tree It `.tre` sample file into a ready-to-generate `TreeProject` with all authentic
/// PBR bark/leaf textures extracted from the `.tre` file and species-tuned structural parameters.
pub fn load_tre_sample(path_or_name: &str) -> Result<TreeProject, String> {
    let direct = PathBuf::from(path_or_name);
    let tre_path = if direct.is_file() {
        direct
    } else {
        // Search by sample name or category/name in installed samples Library
        let q = path_or_name.trim().to_ascii_lowercase();
        let samples = list_tre_samples(None);
        let found = samples
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&q))
            .or_else(|| samples.iter().find(|s| format!("{}/{}", s.category, s.name).eq_ignore_ascii_case(&q)))
            .or_else(|| samples.iter().find(|s| s.category.eq_ignore_ascii_case(&q) && s.kind == "tree"))
            .or_else(|| samples.iter().find(|s| s.name.to_ascii_lowercase().contains(&q)))
            .ok_or_else(|| format!("Tree It sample '{path_or_name}' not found"))?;
        PathBuf::from(&found.path)
    };

    let stem = tre_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Sample").to_string();
    let folder = tre_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let sl = stem.to_ascii_lowercase();

    let (_ver, raw_tex) = inspect_tre_file(&tre_path)?;
    let mut resolved_tex: Vec<String> = raw_tex
        .iter()
        .filter_map(|r| resolve_tre_texture(r, &tre_path))
        .collect();

    // Also include sibling PNGs from the sample directory if .tre used relative/implicit paths
    if let Some(parent) = tre_path.parent() {
        if let Ok(rd) = std::fs::read_dir(parent) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false) {
                    let s = p.to_string_lossy().into_owned();
                    if !resolved_tex.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                        resolved_tex.push(s);
                    }
                }
            }
        }
    }

    // Build species-accurate base project
    let mut proj = if sl.contains("branch") || sl.contains("leaf") {
        presets::preset_branch_only()
    } else if folder.contains("spruce") || sl.contains("spruce") {
        presets::preset_spruce()
    } else if folder.contains("oak") || sl.contains("oak") {
        presets::preset_oak()
    } else if folder.contains("birch") || sl.contains("birch") {
        presets::preset_birch()
    } else if folder.contains("maple") || sl.contains("maple") {
        presets::preset_maple()
    } else if folder.contains("pine") || sl.contains("pine") {
        presets::preset_pine()
    } else if folder.contains("willow") || sl.contains("willow") {
        presets::preset_willow()
    } else if folder.contains("fir") || sl.contains("fir") {
        presets::preset_fir()
    } else if folder.contains("bamboo") || sl.contains("bamboo") {
        presets::preset_bamboo()
    } else if folder.contains("palm") || sl.contains("palm") {
        presets::preset_palm()
    } else if folder.contains("stump") || sl.contains("stump") {
        presets::preset_stump()
    } else if folder.contains("acacia") || sl.contains("acacia") {
        let mut p = presets::preset_oak();
        p.general.global_tree_scale = 800.0;
        p.trunks[0].split_count = 3;
        p.trunks[0].split_angle = 45.0;
        p.branches[0].position_min = 62.0;
        p.branches[0].position_max = 98.0;
        p.branches[0].pitch = 78.0;
        p.branches[0].length = 72.0;
        p.leaves[0].color_tint = [0.38, 0.50, 0.24];
        p
    } else if folder.contains("beech") || sl.contains("beech") || folder.contains("elm") || sl.contains("elm") {
        let mut p = presets::preset_oak();
        p.general.global_tree_scale = 1000.0;
        p.trunks[0].radius = 34.0;
        p.branches[0].count = 20;
        p.branches[0].pitch = 46.0;
        p.leaves[0].color_tint = [0.30, 0.52, 0.22];
        p
    } else if folder.contains("juniper") || sl.contains("juniper") {
        let mut p = presets::preset_spruce();
        p.general.global_tree_scale = 420.0;
        p.trunks[0].count = 2;
        p.trunks[0].bend_min = -14.0;
        p.trunks[0].bend_max = 14.0;
        p.branches[0].count = 28;
        p.branches[0].pitch = 50.0;
        p
    } else if folder.contains("daisy") || sl.contains("daisy") {
        let mut p = presets::preset_bush();
        p.general.global_tree_scale = 80.0;
        p.trunks[0].count = 6;
        p.trunks[0].radius = 6.0;
        p.trunks[0].bark_color = [0.28, 0.52, 0.20];
        p.branches[0].count = 0;
        p.leaves[0] = LeafGenerator::preset_flower(0);
        p.leaves[0].attachment = AttachmentTarget::Trunk;
        p.leaves[0].position_min = 85.0;
        p.leaves[0].position_max = 100.0;
        p.leaves[0].color_tint = [0.96, 0.96, 0.92];
        p
    } else if folder.contains("wind swept") || sl.contains("wind") {
        let mut p = presets::preset_pine();
        p.trunks[0].bend_min = 24.0;
        p.trunks[0].bend_max = 32.0;
        p.branches[0].bend_min = 18.0;
        p.branches[0].bend_max = 28.0;
        p.branches[0].yaw_increment = 35.0;
        p
    } else if folder.contains("old") || sl.contains("old") {
        let mut p = presets::preset_oak();
        p.trunks[0].radius = 58.0;
        p.trunks[0].crinkliness = 20.0;
        p.trunks[0].base_flare = 65.0;
        p.trunks[0].flare_radius = 90.0;
        p.branches[0].crinkliness = 22.0;
        p.leaves[0].count = 40;
        p
    } else if folder.contains("flat shading") {
        let mut p = presets::preset_oak();
        p.trunks[0].sides = 6;
        p.trunks[0].segments = 8;
        p.branches[0].sides = 5;
        p.branches[0].segments = 6;
        p.leaves[0].count = 120;
        p.leaves[0].smoothing = 0.0;
        p.leaves[0].length_curve = Curve::constant(1.0);
        p
    } else {
        presets::preset_oak()
    };

    proj.name = format!("{stem} (.tre sample)");

    // Wire authentic textures discovered from the .tre file!
    let mut bark_set = TextureSet::default();
    let mut leaf_set = TextureSet::default();

    for tp in &resolved_tex {
        let tl = tp.to_ascii_lowercase();
        let is_bark = tl.contains("bark") || tl.contains("stump") || tl.contains("stem");
        let is_leaf = !is_bark && (tl.contains("leaf") || tl.contains("branch") || tl.contains("frond") || tl.contains("daisy"));
        let target = if is_bark {
            &mut bark_set
        } else if is_leaf {
            &mut leaf_set
        } else {
            continue;
        };
        if tl.contains("_normal") || tl.contains("_n.") {
            if target.normal.is_none() {
                target.normal = Some(tp.clone());
            }
        } else if tl.contains("_roughness") {
            if target.roughness.is_none() {
                target.roughness = Some(tp.clone());
            }
        } else if tl.contains("_translucency") || tl.contains("_transmission") {
            if target.translucency.is_none() {
                target.translucency = Some(tp.clone());
            }
        } else if target.diffuse.is_none() {
            target.diffuse = Some(tp.clone());
        }
    }

    if bark_set.diffuse.is_some() {
        for t in &mut proj.trunks {
            t.texture = bark_set.clone();
        }
        for b in &mut proj.branches {
            b.texture = bark_set.clone();
        }
    }
    if leaf_set.diffuse.is_some() {
        for l in &mut proj.leaves {
            l.texture = leaf_set.clone();
        }
    }

    Ok(proj)
}
