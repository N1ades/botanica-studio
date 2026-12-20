//! `tree-core`: Clean-room, sub-millisecond Rust procedural 3D tree generator + Tree It sample library engine.

pub mod ao;
pub mod atlas;
pub mod botanical_meshes;
pub mod curve;
pub mod export;
pub mod fit;
pub mod imposter;
pub mod live_sync;
pub mod lod;
pub mod mesh;
pub mod params;
pub mod presets;
pub mod proc_tex;
pub mod proc_tex_extra;
pub mod render;
pub mod rng;
pub mod sample_cache;
pub mod tre_samples;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::export::ExportReport;
use crate::mesh::{generate_tree_mesh, TreeMesh};
use crate::params::*;
use crate::render::{CameraPreset, RenderOptions};
use crate::tre_samples::TreSampleEntry;

/// Stateful, undo/redo-capable session holding the active tree project and cached 3D mesh.
/// Supports both:
///   - Live sub-millisecond procedural tree editing (all 5 tabs + 9 generator types), AND
///   - Exact 1-to-1 cached Tree It `.tre` sample loading (< 1 ms from binary `.ntreemesh` cache!).
pub struct TreeSession {
    pub project: TreeProject,
    pub mesh: TreeMesh,
    pub dirty: bool,
    pub exact_sample_path: Option<PathBuf>,
    pub sample_cache_dir: PathBuf,
    exact_mesh_ram_cache: HashMap<PathBuf, TreeMesh>,
    undo_stack: Vec<TreeProject>,
    redo_stack: Vec<TreeProject>,
    pub camera: CameraPreset,
}

impl Default for TreeSession {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeSession {
    pub fn new() -> Self {
        let project = presets::preset_spruce();
        let mesh = generate_tree_mesh(&project);
        Self {
            project,
            mesh,
            dirty: false,
            exact_sample_path: None,
            sample_cache_dir: sample_cache::default_sample_cache_dir(),
            exact_mesh_ram_cache: HashMap::new(),
            undo_stack: Vec::with_capacity(64),
            redo_stack: Vec::with_capacity(32),
            camera: CameraPreset::Perspective,
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 64 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.project.clone());
        self.redo_stack.clear();
    }

    pub fn mark_dirty(&mut self) {
        self.exact_sample_path = None;
        self.dirty = true;
    }

    pub fn ensure_mesh(&mut self) -> &TreeMesh {
        if self.dirty {
            self.mesh = generate_tree_mesh(&self.project);
            if self.project.ao.baked {
                ao::compute_vertex_ao(&mut self.mesh, &self.project.ao);
            }
            self.dirty = false;
        }
        &self.mesh
    }

    pub fn force_rebuild(&mut self) -> &TreeMesh {
        self.exact_sample_path = None;
        self.mesh = generate_tree_mesh(&self.project);
        if self.project.ao.baked {
            ao::compute_vertex_ao(&mut self.mesh, &self.project.ao);
        }
        self.dirty = false;
        &self.mesh
    }

    pub fn new_project(&mut self, mode: &str) {
        self.push_undo();
        self.project = if mode.eq_ignore_ascii_case("branch") {
            presets::preset_branch_only()
        } else {
            TreeProject::default()
        };
        self.exact_sample_path = None;
        self.dirty = true;
        self.ensure_mesh();
    }

    pub fn load_preset(&mut self, name: &str) -> Result<(), String> {
        let p = presets::build_preset(name)?;
        self.push_undo();
        self.project = p;
        self.exact_sample_path = None;
        self.dirty = true;
        self.ensure_mesh();
        Ok(())
    }

    /// Open a `.ntree.json` project OR a Tree It `.tre` sample (uses 1-to-1 binary cache if available!).
    pub fn open_any(&mut self, path_or_name: &str) -> Result<serde_json::Value, String> {
        let p = PathBuf::from(path_or_name);
        if p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("json")).unwrap_or(false) {
            let loaded = export::load_project_json(&p)?;
            self.push_undo();
            self.project = loaded;
            self.exact_sample_path = None;
            self.dirty = true;
            self.ensure_mesh();
            return Ok(json!({
                "mode": "project_json",
                "name": self.project.name,
                "stats": self.mesh.stats,
            }));
        }

        // Resolve .tre sample path
        let tre_path = if p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("tre")).unwrap_or(false) {
            p
        } else {
            let samples = tre_samples::list_tre_samples(None);
            let q = path_or_name.trim().to_ascii_lowercase();
            let found = samples
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(&q))
                .or_else(|| samples.iter().find(|s| format!("{}/{}", s.category, s.name).eq_ignore_ascii_case(&q)))
                .or_else(|| samples.iter().find(|s| s.category.eq_ignore_ascii_case(&q) && s.kind == "tree"))
                .or_else(|| samples.iter().find(|s| s.name.to_ascii_lowercase().contains(&q)))
                .ok_or_else(|| format!("Sample or project '{path_or_name}' not found"))?;
            PathBuf::from(&found.path)
        };

        // Check for exact 1-to-1 binary `.ntreemesh` cache FIRST (<0.4ms cold, <0.05ms warm RAM cache)!
        let bin_cache = sample_cache::cached_mesh_path(&self.sample_cache_dir, &tre_path);
        let obj_cache = sample_cache::cached_obj_path(&self.sample_cache_dir, &tre_path);

        if bin_cache.is_file() {
            let mesh = if let Some(cached) = self.exact_mesh_ram_cache.get(&bin_cache) {
                cached.clone()
            } else {
                let loaded = sample_cache::load_binary_mesh(&bin_cache)?;
                self.exact_mesh_ram_cache.insert(bin_cache.clone(), loaded.clone());
                loaded
            };
            let stem = tre_path.file_stem().and_then(|s| s.to_str()).unwrap_or("sample");
            let mut proj = presets::build_preset(stem)
                .or_else(|_| presets::build_preset(&stem.split_whitespace().next().unwrap_or("oak")))
                .unwrap_or_default();
            proj.name = format!("{stem} (.tre 1:1)");
            self.push_undo();
            self.project = proj;
            self.mesh = mesh;
            self.exact_sample_path = Some(tre_path.clone());
            self.dirty = false;
            return Ok(json!({
                "mode": "exact_1to1_cache",
                "sample": tre_path.to_string_lossy(),
                "cache_file": bin_cache.to_string_lossy(),
                "stats": self.mesh.stats,
            }));
        }

        let proj = tre_samples::load_tre_sample(&tre_path.to_string_lossy())?;
        self.push_undo();
        self.project = proj;

        if obj_cache.is_file() {
            let m = sample_cache::import_treeit_obj_to_mesh(&obj_cache, 0.01)?;
            let _ = sample_cache::save_binary_mesh(&m, &bin_cache);
            self.exact_mesh_ram_cache.insert(bin_cache, m.clone());
            self.mesh = m;
            self.exact_sample_path = Some(tre_path.clone());
            self.dirty = false;
            return Ok(json!({
                "mode": "exact_1to1_obj",
                "sample": tre_path.to_string_lossy(),
                "stats": self.mesh.stats,
            }));
        }

        // Procedural fallback with authentic .tre PBR textures
        self.exact_sample_path = None;
        self.dirty = true;
        self.ensure_mesh();
        Ok(json!({
            "mode": "procedural_with_tre_textures",
            "sample": tre_path.to_string_lossy(),
            "stats": self.mesh.stats,
        }))
    }

    pub fn list_tre_samples(&self) -> Vec<serde_json::Value> {
        tre_samples::list_tre_samples(None)
            .into_iter()
            .map(|s: TreSampleEntry| {
                let p = Path::new(&s.path);
                let has_exact_cache = sample_cache::cached_mesh_path(&self.sample_cache_dir, p).is_file()
                    || sample_cache::cached_obj_path(&self.sample_cache_dir, p).is_file();
                json!({
                    "name": s.name,
                    "category": s.category,
                    "kind": s.kind,
                    "path": s.path,
                    "version": s.version_header,
                    "textures": s.textures.len(),
                    "exact_1to1_cached": has_exact_cache,
                })
            })
            .collect()
    }

    pub fn open_component(&mut self, component: &str, path: &Path) -> Result<(), String> {
        let other = if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("tre")).unwrap_or(false) {
            tre_samples::load_tre_sample(&path.to_string_lossy())?
        } else {
            export::load_project_json(path)?
        };
        self.push_undo();
        match component.trim().to_ascii_lowercase().as_str() {
            "trunk" | "trunks" => self.project.trunks = other.trunks,
            "branch" | "branches" => self.project.branches = other.branches,
            "leaf" | "leaves" => self.project.leaves = other.leaves,
            "mesh" | "meshes" => self.project.meshes = other.meshes,
            _ => return Err("component must be trunk, branches, leaves, or meshes".into()),
        }
        self.mark_dirty();
        self.ensure_mesh();
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.project.clone());
            self.project = prev;
            self.mark_dirty();
            self.ensure_mesh();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.project.clone());
            self.project = next;
            self.mark_dirty();
            self.ensure_mesh();
            true
        } else {
            false
        }
    }

    pub fn randomize_seed(&mut self) -> u32 {
        self.push_undo();
        let mut r = rng::Rng::new((self.project.general.seed as u64) ^ 0x517C_C1B7_2722_0A95);
        self.project.general.seed = (r.next_u32() % 99999).max(1);
        self.mark_dirty();
        self.ensure_mesh();
        self.project.general.seed
    }

    pub fn add_generator(&mut self, kind: GeneratorAddKind) -> (TabKind, usize, String) {
        self.push_undo();
        let res = match kind {
            GeneratorAddKind::Trunk => {
                let idx = self.project.trunks.len();
                let mut g = TrunkGenerator::default();
                g.name = format!("{}) Trunk", idx + 1);
                self.project.trunks.push(g.clone());
                self.project.selected_trunk = idx;
                (TabKind::Trunk, idx, g.name)
            }
            GeneratorAddKind::Branch => {
                let idx = self.project.branches.len();
                let mut g = BranchGenerator::default();
                g.name = format!("{}) Branch", idx + 1);
                self.project.branches.push(g.clone());
                self.project.selected_branch = idx;
                (TabKind::Branch, idx, g.name)
            }
            GeneratorAddKind::Twig => {
                let idx = self.project.branches.len();
                let g = BranchGenerator::preset_twig(idx);
                let name = g.name.clone();
                self.project.branches.push(g);
                self.project.selected_branch = idx;
                (TabKind::Branch, idx, name)
            }
            GeneratorAddKind::Roots => {
                let idx = self.project.branches.len();
                let g = BranchGenerator::preset_roots(idx);
                let name = g.name.clone();
                self.project.branches.push(g);
                self.project.selected_branch = idx;
                (TabKind::Branch, idx, name)
            }
            GeneratorAddKind::Knots => {
                let idx = self.project.branches.len();
                let g = BranchGenerator::preset_knots(idx);
                let name = g.name.clone();
                self.project.branches.push(g);
                self.project.selected_branch = idx;
                (TabKind::Branch, idx, name)
            }
            GeneratorAddKind::Leaf => {
                let idx = self.project.leaves.len();
                let mut g = LeafGenerator::default();
                g.name = format!("{}) Leaf", idx + 1);
                self.project.leaves.push(g.clone());
                self.project.selected_leaf = idx;
                (TabKind::Leaf, idx, g.name)
            }
            GeneratorAddKind::Frond => {
                let idx = self.project.leaves.len();
                let g = LeafGenerator::preset_frond(idx);
                let name = g.name.clone();
                self.project.leaves.push(g);
                self.project.selected_leaf = idx;
                (TabKind::Leaf, idx, name)
            }
            GeneratorAddKind::Flower => {
                let idx = self.project.leaves.len();
                let g = LeafGenerator::preset_flower(idx);
                let name = g.name.clone();
                self.project.leaves.push(g);
                self.project.selected_leaf = idx;
                (TabKind::Leaf, idx, name)
            }
            GeneratorAddKind::Vine => {
                let idx = self.project.vines.len();
                let g = VineGenerator::preset_creeper(idx);
                let name = g.name.clone();
                self.project.vines.push(g);
                self.project.selected_vine = idx;
                (TabKind::Vine, idx, name)
            }
            GeneratorAddKind::Ivy => {
                let idx = self.project.vines.len();
                let g = VineGenerator::preset_ivy(idx);
                let name = g.name.clone();
                self.project.vines.push(g);
                self.project.selected_vine = idx;
                (TabKind::Vine, idx, name)
            }
            GeneratorAddKind::Liana => {
                let idx = self.project.vines.len();
                let g = VineGenerator::preset_liana(idx);
                let name = g.name.clone();
                self.project.vines.push(g);
                self.project.selected_vine = idx;
                (TabKind::Vine, idx, name)
            }
            GeneratorAddKind::HangingMoss => {
                let idx = self.project.vines.len();
                let g = VineGenerator::preset_hanging_moss(idx);
                let name = g.name.clone();
                self.project.vines.push(g);
                self.project.selected_vine = idx;
                (TabKind::Vine, idx, name)
            }
            GeneratorAddKind::Wisteria => {
                let idx = self.project.vines.len();
                let g = VineGenerator::preset_wisteria(idx);
                let name = g.name.clone();
                self.project.vines.push(g);
                self.project.selected_vine = idx;
                (TabKind::Vine, idx, name)
            }
            GeneratorAddKind::Bush | GeneratorAddKind::Hedge | GeneratorAddKind::RoseBush | GeneratorAddKind::Wildflowers => {
                let b_idx = self.project.branches.len();
                let is_hedge = matches!(kind, GeneratorAddKind::Hedge);
                let is_rose = matches!(kind, GeneratorAddKind::RoseBush);
                let is_wild = matches!(kind, GeneratorAddKind::Wildflowers);
                let b_name = format!(
                    "{}) {}",
                    b_idx + 1,
                    if is_hedge { "Hedge Stems" } else if is_rose { "Rose Canes" } else if is_wild { "Wildflower Stems" } else { "Shrub Stems" }
                );
                let br = BranchGenerator {
                    name: b_name.clone(),
                    kind: BranchKind::Branch,
                    count: if is_wild { 26 } else if is_hedge { 22 } else { 16 },
                    sides: 5,
                    segments: 7,
                    length: if is_wild { 18.0 } else if is_hedge { 32.0 } else { 28.0 },
                    radius: if is_wild { 18.0 } else { 36.0 },
                    branchlet_count: if is_wild { 1 } else { 4 },
                    attachment: AttachmentTarget::Trunk,
                    attachment_layer: 0,
                    position_mode: PositionMode::Random,
                    position_min: 0.0,
                    position_max: 6.0,
                    pitch: if is_wild { 42.0 } else if is_hedge { 62.0 } else { 58.0 },
                    gravity: if is_rose { 18.0 } else { 6.0 },
                    seek_sun: if is_wild { 35.0 } else { 18.0 },
                    bark_color: if is_wild || is_rose { [0.22, 0.38, 0.16] } else { [0.34, 0.27, 0.20] },
                    texture: presets::proc_tex_set("proc://bark/vine_green"),
                    ..BranchGenerator::default()
                };
                self.project.branches.push(br);
                self.project.selected_branch = b_idx;

                let l_idx = self.project.leaves.len();
                let mut lf = LeafGenerator {
                    name: format!(
                        "{}) {}",
                        l_idx + 1,
                        if is_hedge { "Boxwood Foliage" } else if is_rose { "Rose Leaves" } else if is_wild { "Meadow Stems" } else { "Shrub Foliage" }
                    ),
                    count: if is_wild { 48 } else if is_hedge { 240 } else { 140 },
                    length: if is_wild { 20.0 } else { 28.0 },
                    width: if is_wild { 14.0 } else { 26.0 },
                    attachment: AttachmentTarget::Branch,
                    attachment_layer: b_idx,
                    position_min: 20.0,
                    position_max: 100.0,
                    texture: presets::proc_tex_set(if is_rose {
                        "proc://leaf/rose_foliage"
                    } else if is_hedge || !is_wild {
                        "proc://leaf/boxwood_dense"
                    } else {
                        "proc://leaf/fern_blade"
                    }),
                    ..LeafGenerator::default()
                };
                if is_wild {
                    lf.kind = LeafKind::Flower;
                    lf.flower_style = FlowerStyle::Daisy;
                    lf.flower_petals = 10;
                    lf.color_set_name = String::new();
                    lf.color_tint = [0.98, 0.96, 0.90];
                    lf.texture = TextureSet::default();
                }
                self.project.leaves.push(lf);
                self.project.selected_leaf = l_idx;

                if is_rose {
                    let f_idx = self.project.leaves.len();
                    let mut fl = LeafGenerator::preset_flower(f_idx);
                    fl.name = format!("{}) 3D Roses", f_idx + 1);
                    fl.attachment = AttachmentTarget::Branch;
                    fl.attachment_layer = b_idx;
                    fl.count = 36;
                    fl.length = 16.0;
                    fl.width = 16.0;
                    fl.flower_style = FlowerStyle::Rose;
                    fl.color_tint = [0.92, 0.16, 0.28];
                    self.project.leaves.push(fl);
                    self.project.selected_leaf = f_idx;
                }
                (TabKind::Branch, b_idx, b_name)
            }
            GeneratorAddKind::Grass => {
                let l_idx = self.project.leaves.len();
                let lf = LeafGenerator {
                    name: format!("{}) Meadow Grass", l_idx + 1),
                    count: 68,
                    length: 28.0,
                    width: 24.0,
                    bend: 28.0,
                    attachment: AttachmentTarget::Trunk,
                    attachment_layer: 0,
                    position_min: 0.0,
                    position_max: 5.0,
                    pitch: 58.0,
                    pitch_variance: 22.0,
                    color_set_name: String::new(),
                    color_tint: [0.34, 0.56, 0.22],
                    texture: presets::proc_tex_set("proc://leaf/meadow_grass"),
                    ..LeafGenerator::default()
                };
                let name = lf.name.clone();
                self.project.leaves.push(lf);
                self.project.selected_leaf = l_idx;
                (TabKind::Leaf, l_idx, name)
            }
            GeneratorAddKind::Herb => {
                let b_idx = self.project.branches.len();
                let br = BranchGenerator {
                    name: format!("{}) Herb Stems", b_idx + 1),
                    count: 14,
                    sides: 5,
                    segments: 6,
                    length: 16.0,
                    radius: 18.0,
                    attachment: AttachmentTarget::Trunk,
                    position_min: 0.0,
                    position_max: 5.0,
                    pitch: 42.0,
                    seek_sun: 32.0,
                    bark_color: [0.24, 0.44, 0.16],
                    texture: presets::proc_tex_set("proc://bark/vine_green"),
                    ..BranchGenerator::default()
                };
                self.project.branches.push(br);
                let l_idx = self.project.leaves.len();
                let lf = LeafGenerator {
                    name: format!("{}) Sweet Basil Foliage", l_idx + 1),
                    count: 72,
                    length: 18.0,
                    width: 16.0,
                    attachment: AttachmentTarget::Branch,
                    attachment_layer: b_idx,
                    position_min: 18.0,
                    position_max: 100.0,
                    color_set_name: String::new(),
                    color_tint: [0.24, 0.56, 0.18],
                    texture: presets::proc_tex_set("proc://leaf/basil_cupped"),
                    ..LeafGenerator::default()
                };
                let name = lf.name.clone();
                self.project.leaves.push(lf);
                self.project.selected_leaf = l_idx;
                (TabKind::Leaf, l_idx, name)
            }
            GeneratorAddKind::Vegetable => {
                let m_idx = self.project.meshes.len();
                let mg = MeshGenerator {
                    name: format!("{}) Ripening Tomatoes", m_idx + 1),
                    count: 18,
                    primitive: PrimitiveType::Tomato,
                    scale: 22.0,
                    attachment: AttachmentTarget::Branch,
                    position_min: 30.0,
                    position_max: 92.0,
                    tint_color: [0.92, 0.18, 0.12],
                    ..MeshGenerator::default()
                };
                let name = mg.name.clone();
                self.project.meshes.push(mg);
                self.project.selected_mesh = m_idx;
                (TabKind::Mesh, m_idx, name)
            }
            GeneratorAddKind::Mesh => {
                let idx = self.project.meshes.len();
                let mut g = MeshGenerator::default();
                g.name = format!("{}) Mesh", idx + 1);
                self.project.meshes.push(g.clone());
                self.project.selected_mesh = idx;
                (TabKind::Mesh, idx, g.name)
            }
        };
        self.mark_dirty();
        self.ensure_mesh();
        res
    }

    pub fn generator_action(
        &mut self,
        tab: TabKind,
        action: &str,
        index: Option<usize>,
        new_name: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let act = action.trim().to_ascii_lowercase();
        match act.as_str() {
            "select" => {
                let i = index.ok_or("index required for select")?;
                match tab {
                    TabKind::Trunk if i < self.project.trunks.len() => self.project.selected_trunk = i,
                    TabKind::Branch if i < self.project.branches.len() => self.project.selected_branch = i,
                    TabKind::Leaf if i < self.project.leaves.len() => self.project.selected_leaf = i,
                    TabKind::Vine if i < self.project.vines.len() => self.project.selected_vine = i,
                    TabKind::Mesh if i < self.project.meshes.len() => self.project.selected_mesh = i,
                    _ => return Err(format!("Generator index {i} out of range for {}", tab.as_str())),
                }
            }
            "duplicate" => {
                self.push_undo();
                match tab {
                    TabKind::Trunk => {
                        let i = index.unwrap_or(self.project.selected_trunk);
                        let mut c = self.project.trunks.get(i).ok_or("Invalid trunk index")?.clone();
                        c.name = format!("{}) {}", self.project.trunks.len() + 1, c.name);
                        self.project.trunks.push(c);
                        self.project.selected_trunk = self.project.trunks.len() - 1;
                    }
                    TabKind::Branch => {
                        let i = index.unwrap_or(self.project.selected_branch);
                        let mut c = self.project.branches.get(i).ok_or("Invalid branch index")?.clone();
                        c.name = format!("{}) {}", self.project.branches.len() + 1, c.name);
                        self.project.branches.push(c);
                        self.project.selected_branch = self.project.branches.len() - 1;
                    }
                    TabKind::Leaf => {
                        let i = index.unwrap_or(self.project.selected_leaf);
                        let mut c = self.project.leaves.get(i).ok_or("Invalid leaf index")?.clone();
                        c.name = format!("{}) {}", self.project.leaves.len() + 1, c.name);
                        self.project.leaves.push(c);
                        self.project.selected_leaf = self.project.leaves.len() - 1;
                    }
                    TabKind::Vine => {
                        let i = index.unwrap_or(self.project.selected_vine);
                        let mut c = self.project.vines.get(i).ok_or("Invalid vine index")?.clone();
                        c.name = format!("{}) {}", self.project.vines.len() + 1, c.name);
                        self.project.vines.push(c);
                        self.project.selected_vine = self.project.vines.len() - 1;
                    }
                    TabKind::Mesh => {
                        let i = index.unwrap_or(self.project.selected_mesh);
                        let mut c = self.project.meshes.get(i).ok_or("Invalid mesh index")?.clone();
                        c.name = format!("{}) {}", self.project.meshes.len() + 1, c.name);
                        self.project.meshes.push(c);
                        self.project.selected_mesh = self.project.meshes.len() - 1;
                    }
                    TabKind::Tree => return Err("Cannot duplicate on tree tab".into()),
                }
                self.mark_dirty();
            }
            "delete" => {
                self.push_undo();
                match tab {
                    TabKind::Trunk if self.project.trunks.len() > 1 => {
                        let i = index.unwrap_or(self.project.selected_trunk).min(self.project.trunks.len() - 1);
                        self.project.trunks.remove(i);
                        self.project.selected_trunk = self.project.selected_trunk.min(self.project.trunks.len() - 1);
                    }
                    TabKind::Branch if !self.project.branches.is_empty() => {
                        let i = index.unwrap_or(self.project.selected_branch).min(self.project.branches.len() - 1);
                        self.project.branches.remove(i);
                        self.project.selected_branch = self.project.selected_branch.min(self.project.branches.len().saturating_sub(1));
                    }
                    TabKind::Leaf if !self.project.leaves.is_empty() => {
                        let i = index.unwrap_or(self.project.selected_leaf).min(self.project.leaves.len() - 1);
                        self.project.leaves.remove(i);
                        self.project.selected_leaf = self.project.selected_leaf.min(self.project.leaves.len().saturating_sub(1));
                    }
                    TabKind::Vine if !self.project.vines.is_empty() => {
                        let i = index.unwrap_or(self.project.selected_vine).min(self.project.vines.len() - 1);
                        self.project.vines.remove(i);
                        self.project.selected_vine = self.project.selected_vine.min(self.project.vines.len().saturating_sub(1));
                    }
                    TabKind::Mesh if !self.project.meshes.is_empty() => {
                        let i = index.unwrap_or(self.project.selected_mesh).min(self.project.meshes.len() - 1);
                        self.project.meshes.remove(i);
                        self.project.selected_mesh = self.project.selected_mesh.min(self.project.meshes.len().saturating_sub(1));
                    }
                    _ => return Err("Cannot delete last trunk or empty generator list".into()),
                }
                self.mark_dirty();
            }
            "rename" => {
                let nm = new_name.ok_or("new_name required for rename")?.to_string();
                self.push_undo();
                match tab {
                    TabKind::Trunk => {
                        let i = index.unwrap_or(self.project.selected_trunk);
                        self.project.trunks.get_mut(i).ok_or("Invalid index")?.name = nm;
                    }
                    TabKind::Branch => {
                        let i = index.unwrap_or(self.project.selected_branch);
                        self.project.branches.get_mut(i).ok_or("Invalid index")?.name = nm;
                    }
                    TabKind::Leaf => {
                        let i = index.unwrap_or(self.project.selected_leaf);
                        self.project.leaves.get_mut(i).ok_or("Invalid index")?.name = nm;
                    }
                    TabKind::Vine => {
                        let i = index.unwrap_or(self.project.selected_vine);
                        self.project.vines.get_mut(i).ok_or("Invalid index")?.name = nm;
                    }
                    TabKind::Mesh => {
                        let i = index.unwrap_or(self.project.selected_mesh);
                        self.project.meshes.get_mut(i).ok_or("Invalid index")?.name = nm;
                    }
                    TabKind::Tree => self.project.name = nm,
                }
            }
            "show_only" => {
                let i = index.unwrap_or(match tab {
                    TabKind::Trunk => self.project.selected_trunk,
                    TabKind::Branch => self.project.selected_branch,
                    TabKind::Leaf => self.project.selected_leaf,
                    TabKind::Vine => self.project.selected_vine,
                    TabKind::Mesh => self.project.selected_mesh,
                    TabKind::Tree => 0,
                });
                let target = Some((tab, i));
                self.project.show_only_generator = if self.project.show_only_generator == target {
                    None
                } else {
                    target
                };
                self.mark_dirty();
            }
            _ => return Err(format!("Unknown generator action '{action}'")),
        }
        self.ensure_mesh();
        Ok(self.generators_summary())
    }

    pub fn generators_summary(&self) -> serde_json::Value {
        json!({
            "trunk": {
                "selected": self.project.selected_trunk,
                "items": self.project.trunks.iter().enumerate().map(|(i, g)| json!({"index": i, "name": g.name, "count": g.count, "visible": g.visible})).collect::<Vec<_>>()
            },
            "branch": {
                "selected": self.project.selected_branch,
                "items": self.project.branches.iter().enumerate().map(|(i, g)| json!({"index": i, "name": g.name, "kind": g.kind, "count": g.count, "visible": g.visible})).collect::<Vec<_>>()
            },
            "leaf": {
                "selected": self.project.selected_leaf,
                "items": self.project.leaves.iter().enumerate().map(|(i, g)| json!({"index": i, "name": g.name, "kind": g.kind, "count": g.count, "visible": g.visible})).collect::<Vec<_>>()
            },
            "vine": {
                "selected": self.project.selected_vine,
                "items": self.project.vines.iter().enumerate().map(|(i, g)| json!({"index": i, "name": g.name, "mode": g.mode, "count": g.count, "visible": g.visible})).collect::<Vec<_>>()
            },
            "mesh": {
                "selected": self.project.selected_mesh,
                "items": self.project.meshes.iter().enumerate().map(|(i, g)| json!({"index": i, "name": g.name, "count": g.count, "visible": g.visible})).collect::<Vec<_>>()
            },
            "show_only": self.project.show_only_generator,
        })
    }

    pub fn set_params_batch(
        &mut self,
        tab: TabKind,
        gen_idx: Option<usize>,
        values: &serde_json::Map<String, serde_json::Value>,
        rebuild: bool,
    ) -> Result<serde_json::Value, String> {
        self.push_undo();
        for (k, v) in values {
            let pv = ParamValue::from_json(v);
            self.project.set_parameter(tab, gen_idx, k, &pv)?;
        }
        self.mark_dirty();
        if rebuild && self.project.general.auto_generate {
            self.ensure_mesh();
        }
        Ok(json!({
            "tab": tab.as_str(),
            "updated": values.len(),
            "stats": self.mesh.stats,
        }))
    }

    pub fn set_texture(
        &mut self,
        tab: TabKind,
        gen_idx: Option<usize>,
        slot: &str,
        path: Option<String>,
    ) -> Result<(), String> {
        self.push_undo();
        let ts = match tab {
            TabKind::Trunk => &mut self.project.trunks.get_mut(gen_idx.unwrap_or(self.project.selected_trunk)).ok_or("Invalid trunk")?.texture,
            TabKind::Branch => &mut self.project.branches.get_mut(gen_idx.unwrap_or(self.project.selected_branch)).ok_or("Invalid branch")?.texture,
            TabKind::Leaf => &mut self.project.leaves.get_mut(gen_idx.unwrap_or(self.project.selected_leaf)).ok_or("Invalid leaf")?.texture,
            TabKind::Vine => &mut self.project.vines.get_mut(gen_idx.unwrap_or(self.project.selected_vine)).ok_or("Invalid vine")?.leaf_texture,
            TabKind::Mesh => &mut self.project.meshes.get_mut(gen_idx.unwrap_or(self.project.selected_mesh)).ok_or("Invalid mesh")?.texture,
            TabKind::Tree => return Err("Tree tab has no texture set".into()),
        };
        if slot.eq_ignore_ascii_case("all") && path.is_none() {
            ts.clear_all();
        } else {
            ts.set_slot(slot, path)?;
        }
        self.mark_dirty();
        self.ensure_mesh();
        Ok(())
    }

    pub fn calculate_ao(&mut self, rays: Option<u32>, strength: Option<f32>, ray_length: Option<f32>) -> u64 {
        if let Some(r) = rays {
            self.project.ao.ray_count = r.clamp(4, 64);
        }
        if let Some(s) = strength {
            self.project.ao.strength = s.clamp(0.0, 100.0);
        }
        if let Some(l) = ray_length {
            self.project.ao.ray_length = l.clamp(0.1, 20.0);
        }
        self.project.ao.baked = true;
        self.ensure_mesh();
        ao::compute_vertex_ao(&mut self.mesh, &self.project.ao)
    }

    pub fn clear_ao(&mut self) {
        self.project.ao.baked = false;
        ao::clear_vertex_ao(&mut self.mesh);
    }

    pub fn export_to(&mut self, path: &Path, fmt: Option<&str>) -> Result<ExportReport, String> {
        self.ensure_mesh();
        export::export_mesh(&self.mesh, &self.project.export, path, fmt)
    }

    pub fn export_lod_group_to(&mut self, path: &Path, fmt: Option<&str>, include_imposter: bool) -> Result<ExportReport, String> {
        self.ensure_mesh();
        let mut lods = if self.exact_sample_path.is_some() {
            lod::generate_lods_from_mesh(&self.mesh, self.project.lod.levels as usize)
        } else {
            lod::generate_lods(&self.project)
        };
        if include_imposter {
            let imp = imposter::build_imposter_mesh(&self.mesh, &self.project.imposter, None);
            lods.push((format!("LOD{}_Imposter", lods.len()), imp));
        }
        export::export_lod_group(&lods, &self.project.export, path, fmt)
    }

    pub fn budget_report(&mut self, target: Option<BudgetTarget>) -> atlas::BudgetReport {
        self.ensure_mesh();
        atlas::analyze_budget(&self.mesh, target.unwrap_or(self.project.budget_target))
    }

    pub fn generate_lightmap_uv2(&mut self) -> usize {
        self.ensure_mesh();
        atlas::generate_lightmap_uv2(&mut self.mesh)
    }

    pub fn pack_single_atlas(&mut self, atlas_size: u32, out_dir: &Path, stem: Option<&str>) -> Result<atlas::AtlasPackReport, String> {
        self.ensure_mesh();
        let s = stem.unwrap_or(&self.project.name).replace([' ', '/', '\\', ':', '(', ')'], "_");
        atlas::pack_single_atlas(&mut self.mesh, atlas_size, out_dir, &s)
    }

    pub fn bake_octahedral_imposter(&mut self, grid_size: u32, tile_px: u32, out_dir: &Path) -> Result<imposter::OctahedralImposterReport, String> {
        self.ensure_mesh();
        let stem = self.project.name.replace([' ', '/', '\\', ':', '(', ')'], "_");
        imposter::bake_octahedral_imposter(&self.mesh, &self.project.lighting, grid_size, tile_px, out_dir, &stem)
    }

    pub fn fit_to_silhouette_image(
        &mut self,
        image_path: &Path,
        target_height_m: f32,
        species_hint: Option<&str>,
        eval_budget: usize,
    ) -> Result<fit::FitReport, String> {
        let mask = fit::load_target_silhouette_from_image(image_path, 48)?;
        let (proj, rep) = fit::fit_tree_to_mask(&mask, 48, target_height_m, species_hint, eval_budget);
        self.push_undo();
        self.project = proj;
        self.mark_dirty();
        self.ensure_mesh();
        Ok(rep)
    }

    pub fn fit_to_descriptor(&mut self, desc: &fit::SilhouetteDescriptor, eval_budget: usize) -> fit::FitReport {
        let mask = fit::synthesize_descriptor_mask(desc, 48);
        let (proj, rep) = fit::fit_tree_to_mask(&mask, 48, desc.target_height_m, desc.species_hint.as_deref(), eval_budget);
        self.push_undo();
        self.project = proj;
        self.mark_dirty();
        self.ensure_mesh();
        rep
    }

    pub fn generate_biome_pack(
        biome: &str,
        out_dir: &Path,
        format: &str,
        pack_atlas: bool,
    ) -> Result<serde_json::Value, String> {
        let recipes = presets::biome_species_recipes(biome)?;
        std::fs::create_dir_all(out_dir).map_err(|e| format!("Failed creating biome dir: {e}"))?;
        let mut entries = Vec::new();
        for (idx, (preset_name, role, scale_mult, seed_off)) in recipes.into_iter().enumerate() {
            let mut proj = presets::build_preset(preset_name)?;
            proj.general.global_tree_scale *= scale_mult;
            proj.general.seed = proj.general.seed.wrapping_add(seed_off);
            if biome.contains("winter") {
                proj.macro_env.snow_amount = 0.72;
                if preset_name == "birch" {
                    proj.macro_env.season = 0.92;
                }
            }
            let mut mesh = generate_tree_mesh(&proj);
            let stem = format!("{}_{}_{}", idx + 1, preset_name, role);
            if pack_atlas {
                let _ = atlas::pack_single_atlas(&mut mesh, 1024, out_dir, &stem);
            }
            let mut cfg = ExportSettings::default();
            cfg.generate_lightmap_uv2 = true;
            let file_p = out_dir.join(format!("{stem}.{format}"));
            let rep = export::export_mesh(&mesh, &cfg, &file_p, Some(format))?;
            entries.push(json!({
                "name": stem,
                "species": preset_name,
                "role": role,
                "file": rep.primary_file,
                "triangles": rep.triangles,
                "height_m": rep.height_m,
            }));
        }
        let manifest = json!({
            "biome": biome,
            "format": format,
            "pack_atlas": pack_atlas,
            "count": entries.len(),
            "assets": entries,
        });
        let manifest_p = out_dir.join("biome_manifest.json");
        let _ = std::fs::write(&manifest_p, serde_json::to_string_pretty(&manifest).unwrap_or_default());
        Ok(manifest)
    }

    pub fn render_to_file(&mut self, output_path: &Path, opts: &RenderOptions) -> Result<serde_json::Value, String> {
        self.ensure_mesh();
        if let Some(p) = output_path.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("Failed creating dir: {e}"))?;
        }
        let out = render::render_mesh_to_images(&self.mesh, &self.project.lighting, opts);
        let stem = output_path.file_stem().and_then(|s| s.to_str()).unwrap_or("render");
        let dir = output_path.parent().unwrap_or_else(|| Path::new("."));
        let primary = dir.join(format!("{stem}.png"));
        out.diffuse.save(&primary).map_err(|e| format!("Failed saving PNG: {e}"))?;
        let mut files = vec![primary.to_string_lossy().into_owned()];

        if let Some(im) = out.normal {
            let p = dir.join(format!("{stem}_Normal.png"));
            im.save(&p).map_err(|e| e.to_string())?;
            files.push(p.to_string_lossy().into_owned());
        }
        if let Some(im) = out.roughness {
            let p = dir.join(format!("{stem}_Roughness.png"));
            im.save(&p).map_err(|e| e.to_string())?;
            files.push(p.to_string_lossy().into_owned());
        }
        if let Some(im) = out.alpha_mask {
            let p = dir.join(format!("{stem}_Alpha.png"));
            im.save(&p).map_err(|e| e.to_string())?;
            files.push(p.to_string_lossy().into_owned());
        }
        if let Some(im) = out.sdf {
            let p = dir.join(format!("{stem}_SDF.png"));
            im.save(&p).map_err(|e| e.to_string())?;
            files.push(p.to_string_lossy().into_owned());
        }
        Ok(json!({
            "primary_file": primary.to_string_lossy(),
            "width": out.diffuse.width(),
            "height": out.diffuse.height(),
            "files": files,
        }))
    }

    pub fn status_json(&mut self) -> serde_json::Value {
        self.ensure_mesh();
        json!({
            "name": self.project.name,
            "mode": if self.exact_sample_path.is_some() { "exact_1to1_sample" } else { "procedural" },
            "exact_sample": self.exact_sample_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "seed": self.project.general.seed,
            "global_tree_scale": self.project.general.global_tree_scale,
            "ao_baked": self.project.ao.baked,
            "camera": self.camera,
            "stats": self.mesh.stats,
            "bbox": self.mesh.bbox,
            "generators": self.generators_summary(),
        })
    }
}
