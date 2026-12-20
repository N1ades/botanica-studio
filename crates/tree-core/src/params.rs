//! Full clean-room Tree It-equivalent data model and O(1) dynamic parameter reflection.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::curve::Curve;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabKind {
    Tree,
    Trunk,
    Branch,
    Leaf,
    Vine,
    Mesh,
}

impl TabKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tree" | "general" => Ok(Self::Tree),
            "trunk" | "trunks" => Ok(Self::Trunk),
            "branch" | "branches" | "twig" | "twigs" | "roots" | "knots" | "bush" | "shrub" | "hedge" => Ok(Self::Branch),
            "leaf" | "leaves" | "frond" | "flower" | "flowers" => Ok(Self::Leaf),
            "vine" | "vines" | "ivy" | "liana" | "lianas" | "creeper" | "wisteria" | "moss" => Ok(Self::Vine),
            "mesh" | "meshes" => Ok(Self::Mesh),
            _ => Err(format!("Unknown tab '{s}'. Valid: tree, trunk, branch, leaf, vine, mesh")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::Trunk => "trunk",
            Self::Branch => "branch",
            Self::Leaf => "leaf",
            Self::Vine => "vine",
            Self::Mesh => "mesh",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratorAddKind {
    Trunk,
    Branch,
    Twig,
    Roots,
    Knots,
    Leaf,
    Frond,
    Flower,
    Vine,
    Ivy,
    Liana,
    HangingMoss,
    Wisteria,
    Bush,
    Hedge,
    RoseBush,
    Wildflowers,
    Grass,
    Herb,
    Vegetable,
    Mesh,
}

impl GeneratorAddKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "trunk" => Ok(Self::Trunk),
            "branch" | "branches" => Ok(Self::Branch),
            "twig" | "twigs" => Ok(Self::Twig),
            "root" | "roots" => Ok(Self::Roots),
            "knot" | "knots" => Ok(Self::Knots),
            "leaf" | "leaves" => Ok(Self::Leaf),
            "frond" | "fronds" => Ok(Self::Frond),
            "flower" | "flowers" | "blossom" => Ok(Self::Flower),
            "vine" | "vines" | "creeper" => Ok(Self::Vine),
            "ivy" | "climbing_ivy" => Ok(Self::Ivy),
            "liana" | "lianas" => Ok(Self::Liana),
            "hanging_moss" | "moss" => Ok(Self::HangingMoss),
            "wisteria" => Ok(Self::Wisteria),
            "bush" | "shrub" => Ok(Self::Bush),
            "hedge" | "boxwood" => Ok(Self::Hedge),
            "rose_bush" | "roses" | "rose" => Ok(Self::RoseBush),
            "wildflowers" | "meadow" => Ok(Self::Wildflowers),
            "grass" | "grasses" | "tuft" => Ok(Self::Grass),
            "herb" | "herbs" | "basil" | "rosemary" => Ok(Self::Herb),
            "vegetable" | "veggie" | "crop" | "tomato" | "pumpkin" => Ok(Self::Vegetable),
            "mesh" | "meshes" => Ok(Self::Mesh),
            _ => Err(format!(
                "Unknown generator kind '{s}'. Valid: trunk, branch, twig, roots, knots, leaf, frond, flower, vine, ivy, liana, hanging_moss, wisteria, bush, hedge, rose_bush, wildflowers, grass, herb, vegetable, mesh"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialMode {
    VertexColors,
    Textured,
    Wind,
    Wireframe,
    Normals,
    AmbientOcclusion,
    UvChecker,
}

impl MaterialMode {
    pub const ALL: &'static [&'static str] = &[
        "Vertex Colors",
        "Textured",
        "Wind",
        "Wireframe",
        "Normals",
        "Ambient Occlusion",
        "UV Checker",
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::VertexColors => "Vertex Colors",
            Self::Textured => "Textured",
            Self::Wind => "Wind",
            Self::Wireframe => "Wireframe",
            Self::Normals => "Normals",
            Self::AmbientOcclusion => "Ambient Occlusion",
            Self::UvChecker => "UV Checker",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "vertex colors" | "vertex_colors" | "0" => Ok(Self::VertexColors),
            "textured" | "material" | "1" => Ok(Self::Textured),
            "wind" | "wind_colors" | "2" => Ok(Self::Wind),
            "wireframe" | "3" => Ok(Self::Wireframe),
            "normals" | "4" => Ok(Self::Normals),
            "ao" | "ambient occlusion" | "ambient_occlusion" | "5" => Ok(Self::AmbientOcclusion),
            "uv" | "uv_checker" | "uv checker" | "6" => Ok(Self::UvChecker),
            _ => Err(format!("Invalid material_mode '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WindExportProfile {
    #[default]
    Default,
    UnityNature,
    UnrealPivotPainter,
    VrchatPoiyomi,
    GodotSpatial,
}

impl WindExportProfile {
    pub const ALL: &'static [&'static str] = &[
        "Default",
        "Unity Nature",
        "Unreal PivotPainter",
        "VRChat Poiyomi",
        "Godot Spatial",
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::UnityNature => "Unity Nature",
            Self::UnrealPivotPainter => "Unreal PivotPainter",
            Self::VrchatPoiyomi => "VRChat Poiyomi",
            Self::GodotSpatial => "Godot Spatial",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "treeit" | "0" => Ok(Self::Default),
            "unity" | "unity_nature" | "unity nature" | "urp" | "1" => Ok(Self::UnityNature),
            "unreal" | "pivot_painter" | "unreal_pivot_painter" | "unreal pivotpainter" | "ue" | "2" => Ok(Self::UnrealPivotPainter),
            "vrchat" | "poiyomi" | "vrchat_poiyomi" | "vrchat poiyomi" | "3" => Ok(Self::VrchatPoiyomi),
            "godot" | "godot_spatial" | "godot spatial" | "4" => Ok(Self::GodotSpatial),
            _ => Err(format!("Invalid wind_profile '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BudgetTarget {
    QuestWorld,
    #[default]
    PcVrchat,
    GameStandard,
    HeroCinematic,
}

impl BudgetTarget {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::QuestWorld => "VRChat Quest",
            Self::PcVrchat => "VRChat PC",
            Self::GameStandard => "Game Standard",
            Self::HeroCinematic => "Hero Cinematic",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "quest" | "quest_world" | "vrchat quest" => Ok(Self::QuestWorld),
            "pc" | "vrchat" | "pc_vrchat" | "vrchat pc" => Ok(Self::PcVrchat),
            "game" | "game_standard" | "standard" => Ok(Self::GameStandard),
            "hero" | "hero_cinematic" | "cinematic" => Ok(Self::HeroCinematic),
            _ => Err(format!("Invalid budget_target '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CrownEnvelope {
    #[default]
    Sphere,
    Cone,
    Dome,
    BonsaiCloud,
    Arch,
}

impl CrownEnvelope {
    pub const ALL: &'static [&'static str] = &["Sphere", "Cone", "Dome", "Bonsai Cloud", "Arch"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sphere => "Sphere",
            Self::Cone => "Cone",
            Self::Dome => "Dome",
            Self::BonsaiCloud => "Bonsai Cloud",
            Self::Arch => "Arch",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sphere" | "0" => Ok(Self::Sphere),
            "cone" | "1" => Ok(Self::Cone),
            "dome" | "umbrella" | "2" => Ok(Self::Dome),
            "bonsai" | "bonsai_cloud" | "bonsai cloud" | "3" => Ok(Self::BonsaiCloud),
            "arch" | "pergola" | "4" => Ok(Self::Arch),
            _ => Err(format!("Invalid crown_envelope '{s}'")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObstacleBox {
    pub name: String,
    pub center: [f32; 3],
    pub half_extents: [f32; 3],
    #[serde(default = "default_repel")]
    pub repel_strength: f32,
}

fn default_repel() -> f32 { 1.0 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceColonizationSettings {
    pub enabled: bool,
    pub envelope: CrownEnvelope,
    pub attractor_count: u32,
    pub influence_dist: f32,
    pub kill_dist: f32,
    pub step_len: f32,
    pub envelope_radius: f32,
    pub envelope_height: f32,
    pub envelope_offset_y: f32,
    #[serde(default)]
    pub obstacles: Vec<ObstacleBox>,
}

impl Default for SpaceColonizationSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            envelope: CrownEnvelope::Sphere,
            attractor_count: 180,
            influence_dist: 1.4,
            kill_dist: 0.24,
            step_len: 0.14,
            envelope_radius: 1.6,
            envelope_height: 2.2,
            envelope_offset_y: 2.4,
            obstacles: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroEnvSettings {
    /// Tree biological age [0.0 = sapling, 0.5 = mature neutral, 1.0 = gnarled ancient].
    pub age: f32,
    /// Season cycle [0.0 = spring, 0.35 = summer neutral, 0.72 = autumn, 1.0 = winter].
    pub season: f32,
    /// Snow accumulation on upward-facing geometry [0.0..1.0].
    pub snow_amount: f32,
    /// Spherical crown normal transfer on leaf cards for lush Ghibli/SpeedTree shading [0.0..1.0].
    pub leaf_normal_transfer: f32,
    /// Branch-to-parent collar flaring & normal weld blending [0.0..1.0].
    pub collar_weld: f32,
}

impl Default for MacroEnvSettings {
    fn default() -> Self {
        Self {
            age: 0.5,
            season: 0.35,
            snow_amount: 0.0,
            leaf_normal_transfer: 0.35,
            collar_weld: 0.45,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BranchBendOverride {
    pub branch_id: u32,
    pub delta_xyz: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnBranchSpline {
    pub points: Vec<[f32; 3]>,
    pub base_radius: f32,
    pub tip_radius: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ManualSculptOverrides {
    #[serde(default)]
    pub pruned_branch_ids: Vec<u32>,
    #[serde(default)]
    pub bend_overrides: Vec<BranchBendOverride>,
    #[serde(default)]
    pub drawn_splines: Vec<DrawnBranchSpline>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistributionMode {
    Decrease,
    Increase,
    Randomize,
    Constant,
}

impl DistributionMode {
    pub const ALL: &'static [&'static str] = &["Decrease", "Increase", "Randomize", "Constant"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Decrease => "Decrease",
            Self::Increase => "Increase",
            Self::Randomize => "Randomize",
            Self::Constant => "Constant",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "decrease" | "0" => Ok(Self::Decrease),
            "increase" | "1" => Ok(Self::Increase),
            "randomize" | "random" | "2" => Ok(Self::Randomize),
            "constant" | "none" | "3" => Ok(Self::Constant),
            _ => Err(format!("Invalid distribution mode '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndCapMode {
    Caped,
    Tapered,
    Open,
}

impl EndCapMode {
    pub const ALL: &'static [&'static str] = &["Caped", "Tapered", "Open"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Caped => "Caped",
            Self::Tapered => "Tapered",
            Self::Open => "Open",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "caped" | "capped" | "0" => Ok(Self::Caped),
            "tapered" | "1" => Ok(Self::Tapered),
            "open" | "none" | "2" => Ok(Self::Open),
            _ => Err(format!("Invalid end cap mode '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachmentTarget {
    Trunk,
    Branch,
    Branchlet,
}

impl AttachmentTarget {
    pub const ALL: &'static [&'static str] = &["Trunk", "Branch", "Branchlet"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Trunk => "Trunk",
            Self::Branch => "Branch",
            Self::Branchlet => "Branchlet",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "trunk" | "0" => Ok(Self::Trunk),
            "branch" | "branches" | "1" => Ok(Self::Branch),
            "branchlet" | "branchlets" | "2" => Ok(Self::Branchlet),
            _ => Err(format!("Invalid attachment target '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PositionMode {
    Step,
    Random,
    Whorl,
}

impl PositionMode {
    pub const ALL: &'static [&'static str] = &["Step", "Random", "Whorl"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Step => "Step",
            Self::Random => "Random",
            Self::Whorl => "Whorl",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "step" | "0" => Ok(Self::Step),
            "random" | "randomize" | "1" => Ok(Self::Random),
            "whorl" | "ring" | "2" => Ok(Self::Whorl),
            _ => Err(format!("Invalid position mode '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackFaceMode {
    DoubleSided,
    SingleSided,
    CrossQuad,
}

impl BackFaceMode {
    pub const ALL: &'static [&'static str] = &["Double Sided", "Single Sided", "Cross Quad"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DoubleSided => "Double Sided",
            Self::SingleSided => "Single Sided",
            Self::CrossQuad => "Cross Quad",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "double sided" | "double_sided" | "0" => Ok(Self::DoubleSided),
            "single sided" | "single_sided" | "1" => Ok(Self::SingleSided),
            "cross quad" | "cross_quad" | "2" => Ok(Self::CrossQuad),
            _ => Err(format!("Invalid back face mode '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmoothingOrientation {
    Tree,
    Branch,
    Leaf,
}

impl SmoothingOrientation {
    pub const ALL: &'static [&'static str] = &["Tree", "Branch", "Leaf"];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::Branch => "Branch",
            Self::Leaf => "Leaf",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tree" | "0" => Ok(Self::Tree),
            "branch" | "1" => Ok(Self::Branch),
            "leaf" | "2" => Ok(Self::Leaf),
            _ => Err(format!("Invalid smoothing orientation '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrimitiveType {
    Sphere,
    Cylinder,
    Cone,
    Box,
    CustomObj,
    Pumpkin,
    Tomato,
    CornEar,
    BellPepper,
    Strawberry,
    CabbageHead,
    AloeRosette,
    CarrotRoot,
    Apple,
    Citrus,
    GrapeCluster,
    BananaBunch,
    Pineapple,
    Eggplant,
    ChiliPepper,
    Cucumber,
    Broccoli,
    Artichoke,
    Radish,
    Onion,
    Fig,
    Pomegranate,
    CherryPair,
    PineCone,
    SaguaroCactus,
    PricklyPear,
    BarrelCactus,
    EcheveriaRosette,
    MushroomCap,
}

impl PrimitiveType {
    pub const ALL: &'static [&'static str] = &[
        "Sphere", "Cylinder", "Cone", "Box", "Custom OBJ",
        "Pumpkin", "Tomato", "Corn Ear", "Bell Pepper", "Strawberry",
        "Cabbage Head", "Aloe Rosette", "Carrot Root",
        "Apple", "Citrus", "Grape Cluster", "Banana Bunch", "Pineapple",
        "Eggplant", "Chili Pepper", "Cucumber", "Broccoli", "Artichoke",
        "Radish", "Onion", "Fig", "Pomegranate", "Cherry Pair",
        "Pine Cone", "Saguaro Cactus", "Prickly Pear", "Barrel Cactus",
        "Echeveria", "Mushroom Cap",
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sphere => "Sphere",
            Self::Cylinder => "Cylinder",
            Self::Cone => "Cone",
            Self::Box => "Box",
            Self::CustomObj => "Custom OBJ",
            Self::Pumpkin => "Pumpkin",
            Self::Tomato => "Tomato",
            Self::CornEar => "Corn Ear",
            Self::BellPepper => "Bell Pepper",
            Self::Strawberry => "Strawberry",
            Self::CabbageHead => "Cabbage Head",
            Self::AloeRosette => "Aloe Rosette",
            Self::CarrotRoot => "Carrot Root",
            Self::Apple => "Apple",
            Self::Citrus => "Citrus",
            Self::GrapeCluster => "Grape Cluster",
            Self::BananaBunch => "Banana Bunch",
            Self::Pineapple => "Pineapple",
            Self::Eggplant => "Eggplant",
            Self::ChiliPepper => "Chili Pepper",
            Self::Cucumber => "Cucumber",
            Self::Broccoli => "Broccoli",
            Self::Artichoke => "Artichoke",
            Self::Radish => "Radish",
            Self::Onion => "Onion",
            Self::Fig => "Fig",
            Self::Pomegranate => "Pomegranate",
            Self::CherryPair => "Cherry Pair",
            Self::PineCone => "Pine Cone",
            Self::SaguaroCactus => "Saguaro Cactus",
            Self::PricklyPear => "Prickly Pear",
            Self::BarrelCactus => "Barrel Cactus",
            Self::EcheveriaRosette => "Echeveria",
            Self::MushroomCap => "Mushroom Cap",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sphere" | "0" => Ok(Self::Sphere),
            "cylinder" | "1" => Ok(Self::Cylinder),
            "cone" | "2" => Ok(Self::Cone),
            "box" | "cube" | "3" => Ok(Self::Box),
            "custom" | "custom obj" | "custom_obj" | "4" => Ok(Self::CustomObj),
            "pumpkin" | "squash" | "5" => Ok(Self::Pumpkin),
            "tomato" | "6" => Ok(Self::Tomato),
            "corn" | "corn_ear" | "corn ear" | "maize" | "7" => Ok(Self::CornEar),
            "pepper" | "bell_pepper" | "bell pepper" | "8" => Ok(Self::BellPepper),
            "strawberry" | "berry" | "9" => Ok(Self::Strawberry),
            "cabbage" | "cabbage_head" | "cabbage head" | "10" => Ok(Self::CabbageHead),
            "aloe" | "aloe_rosette" | "aloe rosette" | "11" => Ok(Self::AloeRosette),
            "carrot" | "carrot_root" | "carrot root" | "12" => Ok(Self::CarrotRoot),
            "apple" | "13" => Ok(Self::Apple),
            "citrus" | "lemon" | "orange" | "14" => Ok(Self::Citrus),
            "grape" | "grapes" | "grape_cluster" | "grape cluster" | "15" => Ok(Self::GrapeCluster),
            "banana" | "banana_bunch" | "banana bunch" | "16" => Ok(Self::BananaBunch),
            "pineapple" | "17" => Ok(Self::Pineapple),
            "eggplant" | "aubergine" | "18" => Ok(Self::Eggplant),
            "chili" | "chili_pepper" | "chili pepper" | "19" => Ok(Self::ChiliPepper),
            "cucumber" | "zucchini" | "20" => Ok(Self::Cucumber),
            "broccoli" | "21" => Ok(Self::Broccoli),
            "artichoke" | "22" => Ok(Self::Artichoke),
            "radish" | "23" => Ok(Self::Radish),
            "onion" | "garlic" | "24" => Ok(Self::Onion),
            "fig" | "25" => Ok(Self::Fig),
            "pomegranate" | "26" => Ok(Self::Pomegranate),
            "cherry" | "cherry_pair" | "cherry pair" | "27" => Ok(Self::CherryPair),
            "pine_cone" | "pine cone" | "pinecone" | "28" => Ok(Self::PineCone),
            "saguaro" | "saguaro_cactus" | "saguaro cactus" | "29" => Ok(Self::SaguaroCactus),
            "prickly_pear" | "prickly pear" | "opuntia" | "30" => Ok(Self::PricklyPear),
            "barrel_cactus" | "barrel cactus" | "31" => Ok(Self::BarrelCactus),
            "echeveria" | "echeveria_rosette" | "32" => Ok(Self::EcheveriaRosette),
            "mushroom" | "mushroom_cap" | "mushroom cap" | "amanita" | "33" => Ok(Self::MushroomCap),
            _ => Err(format!("Invalid primitive type '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BranchKind {
    Branch,
    Twig,
    Roots,
    Knots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafKind {
    Leaf,
    Frond,
    Flower,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FlowerStyle {
    #[default]
    Card,
    Rose,
    Lily,
    Daisy,
    Lotus,
    Sunflower,
    Hydrangea,
    Tulip,
    Wisteria,
    Bell,
    Poppy,
    Orchid,
    LavenderSpike,
    Peony,
    Dahlia,
    Daffodil,
    Iris,
    Hibiscus,
    CallaLily,
    Protea,
    BleedingHeart,
    Magnolia,
    Camellia,
    BirdOfParadise,
}

impl FlowerStyle {
    pub const ALL: &'static [&'static str] = &[
        "Card", "Rose", "Lily", "Daisy", "Lotus", "Sunflower", "Hydrangea",
        "Tulip", "Wisteria", "Bell", "Poppy", "Orchid", "Lavender Spike", "Peony",
        "Dahlia", "Daffodil", "Iris", "Hibiscus", "Calla Lily", "Protea",
        "Bleeding Heart", "Magnolia", "Camellia", "Bird of Paradise",
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Card => "Card",
            Self::Rose => "Rose",
            Self::Lily => "Lily",
            Self::Daisy => "Daisy",
            Self::Lotus => "Lotus",
            Self::Sunflower => "Sunflower",
            Self::Hydrangea => "Hydrangea",
            Self::Tulip => "Tulip",
            Self::Wisteria => "Wisteria",
            Self::Bell => "Bell",
            Self::Poppy => "Poppy",
            Self::Orchid => "Orchid",
            Self::LavenderSpike => "Lavender Spike",
            Self::Peony => "Peony",
            Self::Dahlia => "Dahlia",
            Self::Daffodil => "Daffodil",
            Self::Iris => "Iris",
            Self::Hibiscus => "Hibiscus",
            Self::CallaLily => "Calla Lily",
            Self::Protea => "Protea",
            Self::BleedingHeart => "Bleeding Heart",
            Self::Magnolia => "Magnolia",
            Self::Camellia => "Camellia",
            Self::BirdOfParadise => "Bird of Paradise",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "card" | "flat" | "0" => Ok(Self::Card),
            "rose" | "1" => Ok(Self::Rose),
            "lily" | "2" => Ok(Self::Lily),
            "daisy" | "3" => Ok(Self::Daisy),
            "lotus" | "4" => Ok(Self::Lotus),
            "sunflower" | "5" => Ok(Self::Sunflower),
            "hydrangea" | "6" => Ok(Self::Hydrangea),
            "tulip" | "7" => Ok(Self::Tulip),
            "wisteria" | "8" => Ok(Self::Wisteria),
            "bell" | "bluebell" | "wildflower" | "9" => Ok(Self::Bell),
            "poppy" | "10" => Ok(Self::Poppy),
            "orchid" | "11" => Ok(Self::Orchid),
            "lavender" | "lavender_spike" | "lavender spike" | "12" => Ok(Self::LavenderSpike),
            "peony" | "13" => Ok(Self::Peony),
            "dahlia" | "14" => Ok(Self::Dahlia),
            "daffodil" | "narcissus" | "15" => Ok(Self::Daffodil),
            "iris" | "16" => Ok(Self::Iris),
            "hibiscus" | "17" => Ok(Self::Hibiscus),
            "calla" | "calla_lily" | "calla lily" | "18" => Ok(Self::CallaLily),
            "protea" | "19" => Ok(Self::Protea),
            "bleeding_heart" | "bleeding heart" | "20" => Ok(Self::BleedingHeart),
            "magnolia" | "21" => Ok(Self::Magnolia),
            "camellia" | "22" => Ok(Self::Camellia),
            "bird_of_paradise" | "bird of paradise" | "strelitzia" | "23" => Ok(Self::BirdOfParadise),
            _ => Err(format!("Unknown flower_style '{s}'")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VineMode {
    #[default]
    HelicalClimb,
    HangingCurtain,
    CatenaryBridge,
    GroundCreeper,
}

impl VineMode {
    pub const ALL: &'static [&'static str] = &[
        "Helical Climb",
        "Hanging Curtain",
        "Catenary Bridge",
        "Ground Creeper",
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HelicalClimb => "Helical Climb",
            Self::HangingCurtain => "Hanging Curtain",
            Self::CatenaryBridge => "Catenary Bridge",
            Self::GroundCreeper => "Ground Creeper",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "helical" | "helical_climb" | "helical climb" | "climb" | "ivy" | "0" => Ok(Self::HelicalClimb),
            "hanging" | "hanging_curtain" | "hanging curtain" | "curtain" | "drape" | "1" => Ok(Self::HangingCurtain),
            "catenary" | "catenary_bridge" | "catenary bridge" | "bridge" | "liana" | "2" => Ok(Self::CatenaryBridge),
            "ground" | "ground_creeper" | "ground creeper" | "creeper" | "3" => Ok(Self::GroundCreeper),
            _ => Err(format!("Unknown vine mode '{s}'")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VineGenerator {
    pub name: String,
    pub visible: bool,
    pub mode: VineMode,
    pub seed: u32,
    pub count: u32,
    pub segments: u32,
    pub sides: u32,
    /// Vine length in meters (used by HangingCurtain & GroundCreeper; scales coverage for HelicalClimb).
    pub length_m: f32,
    /// Base stem radius in mm.
    pub radius_mm: f32,
    /// Number of helical wraps around the trunk/branch (HelicalClimb).
    pub helix_turns: f32,
    /// Distance offset outside host bark surface (mm).
    pub hug_offset_mm: f32,
    /// Sag depth factor (CatenaryBridge) or downward curl sway (HangingCurtain).
    pub sag: f32,
    /// Vertical parabolic arch rise in meters for arching bramble/shrub canes in GroundCreeper mode.
    #[serde(default)]
    pub arch_height_m: f32,
    /// Organic stem wander/crinkliness.
    pub crinkliness: f32,
    /// Height range along host spine [0..100%].
    pub start_pct: f32,
    pub end_pct: f32,
    /// Foliage cards spawned per vine strand.
    pub leaves_per_vine: u32,
    pub leaf_size_m: f32,
    /// 3D flower blooms spawned per vine strand.
    pub flowers_per_vine: u32,
    pub flower_size_m: f32,
    pub flower_style: FlowerStyle,
    pub stem_color: [f32; 3],
    pub leaf_color: [f32; 3],
    pub flower_color: [f32; 3],
    pub stem_texture: TextureSet,
    pub leaf_texture: TextureSet,
    pub flower_texture: TextureSet,
    pub wind_strength: f32,
}

impl Default for VineGenerator {
    fn default() -> Self {
        Self::preset_ivy(0)
    }
}

impl VineGenerator {
    pub fn preset_ivy(index: usize) -> Self {
        Self {
            name: format!("{}) Climbing Ivy", index + 1),
            visible: true,
            mode: VineMode::HelicalClimb,
            seed: 11 + index as u32 * 7,
            count: 5,
            segments: 28,
            sides: 6,
            length_m: 3.5,
            radius_mm: 14.0,
            helix_turns: 2.6,
            hug_offset_mm: 12.0,
            sag: 0.25,
            arch_height_m: 0.0,
            crinkliness: 14.0,
            start_pct: 2.0,
            end_pct: 88.0,
            leaves_per_vine: 34,
            leaf_size_m: 0.24,
            flowers_per_vine: 0,
            flower_size_m: 0.14,
            flower_style: FlowerStyle::Card,
            stem_color: [0.28, 0.36, 0.20],
            leaf_color: [0.22, 0.46, 0.20],
            flower_color: [0.96, 0.84, 0.90],
            stem_texture: crate::presets::proc_tex_set("proc://bark/vine_green"),
            leaf_texture: crate::presets::proc_tex_set("proc://leaf/ivy_heart"),
            flower_texture: TextureSet::default(),
            wind_strength: 28.0,
        }
    }

    pub fn preset_liana(index: usize) -> Self {
        Self {
            name: format!("{}) Jungle Lianas", index + 1),
            visible: true,
            mode: VineMode::CatenaryBridge,
            seed: 31 + index as u32 * 11,
            count: 10,
            segments: 18,
            sides: 6,
            length_m: 3.0,
            radius_mm: 18.0,
            helix_turns: 0.5,
            hug_offset_mm: 8.0,
            sag: 0.68,
            arch_height_m: 0.0,
            crinkliness: 10.0,
            start_pct: 32.0,
            end_pct: 88.0,
            leaves_per_vine: 18,
            leaf_size_m: 0.28,
            flowers_per_vine: 4,
            flower_size_m: 0.14,
            flower_style: FlowerStyle::Bell,
            stem_color: [0.34, 0.27, 0.18],
            leaf_color: [0.24, 0.50, 0.20],
            flower_color: [0.96, 0.52, 0.34],
            stem_texture: crate::presets::proc_tex_set("proc://bark/vine_green"),
            leaf_texture: crate::presets::proc_tex_set("proc://leaf/ivy_heart"),
            flower_texture: TextureSet::default(),
            wind_strength: 52.0,
        }
    }

    pub fn preset_hanging_moss(index: usize) -> Self {
        Self {
            name: format!("{}) Hanging Moss", index + 1),
            visible: true,
            mode: VineMode::HangingCurtain,
            seed: 53 + index as u32 * 5,
            count: 24,
            segments: 12,
            sides: 4,
            length_m: 1.8,
            radius_mm: 7.0,
            helix_turns: 0.0,
            hug_offset_mm: 4.0,
            sag: 0.22,
            arch_height_m: 0.0,
            crinkliness: 18.0,
            start_pct: 35.0,
            end_pct: 95.0,
            leaves_per_vine: 14,
            leaf_size_m: 0.38,
            flowers_per_vine: 0,
            flower_size_m: 0.10,
            flower_style: FlowerStyle::Card,
            stem_color: [0.46, 0.54, 0.38],
            leaf_color: [0.62, 0.70, 0.54],
            flower_color: [0.95, 0.95, 0.90],
            stem_texture: crate::presets::proc_tex_set("proc://bark/vine_green"),
            leaf_texture: crate::presets::proc_tex_set("proc://leaf/hanging_moss"),
            flower_texture: TextureSet::default(),
            wind_strength: 75.0,
        }
    }

    pub fn preset_wisteria(index: usize) -> Self {
        Self {
            name: format!("{}) Wisteria Racemes", index + 1),
            visible: true,
            mode: VineMode::HangingCurtain,
            seed: 79 + index as u32 * 9,
            count: 32,
            segments: 10,
            sides: 4,
            length_m: 1.45,
            radius_mm: 6.0,
            helix_turns: 0.0,
            hug_offset_mm: 4.0,
            sag: 0.14,
            arch_height_m: 0.0,
            crinkliness: 10.0,
            start_pct: 40.0,
            end_pct: 98.0,
            leaves_per_vine: 3,
            leaf_size_m: 0.24,
            flowers_per_vine: 1,
            flower_size_m: 0.34,
            flower_style: FlowerStyle::Card,
            stem_color: [0.32, 0.28, 0.22],
            leaf_color: [0.28, 0.52, 0.22],
            flower_color: [0.80, 0.68, 0.99],
            stem_texture: crate::presets::proc_tex_set("proc://bark/vine_green"),
            leaf_texture: crate::presets::proc_tex_set("proc://leaf/wisteria_pinnate"),
            flower_texture: crate::presets::proc_tex_set("proc://flower/wisteria_raceme"),
            wind_strength: 68.0,
        }
    }

    pub fn preset_creeper(index: usize) -> Self {
        Self {
            name: format!("{}) Ground Creeper", index + 1),
            visible: true,
            mode: VineMode::GroundCreeper,
            seed: 97 + index as u32 * 13,
            count: 9,
            segments: 22,
            sides: 5,
            length_m: 2.6,
            radius_mm: 10.0,
            helix_turns: 0.0,
            hug_offset_mm: 10.0,
            sag: 0.18,
            arch_height_m: 0.0,
            crinkliness: 28.0,
            start_pct: 0.0,
            end_pct: 100.0,
            leaves_per_vine: 24,
            leaf_size_m: 0.24,
            flowers_per_vine: 0,
            flower_size_m: 0.12,
            flower_style: FlowerStyle::Card,
            stem_color: [0.26, 0.36, 0.16],
            leaf_color: [0.20, 0.44, 0.18],
            flower_color: [0.98, 0.92, 0.94],
            stem_texture: crate::presets::proc_tex_set("proc://bark/vine_green"),
            leaf_texture: crate::presets::proc_tex_set("proc://leaf/ivy_heart"),
            flower_texture: TextureSet::default(),
            wind_strength: 22.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextureSet {
    pub diffuse: Option<String>,
    pub normal: Option<String>,
    pub roughness: Option<String>,
    pub translucency: Option<String>,
    pub displacement: Option<String>,
    pub alpha_mask: Option<String>,
}

impl TextureSet {
    pub fn set_slot(&mut self, slot: &str, path: Option<String>) -> Result<(), String> {
        match slot.trim().to_ascii_lowercase().as_str() {
            "0" | "diffuse" | "albedo" | "base" => self.diffuse = path,
            "1" | "normal" => self.normal = path,
            "2" | "roughness" => self.roughness = path,
            "3" | "translucency" | "transmission" => self.translucency = path,
            "4" | "displacement" | "height" => self.displacement = path,
            "5" | "alpha" | "alpha_mask" => self.alpha_mask = path,
            _ => return Err(format!("Unknown texture slot '{slot}'")),
        }
        Ok(())
    }

    pub fn clear_all(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub show_trunk: bool,
    pub show_branches: bool,
    pub show_branchlets: bool,
    pub show_stumps: bool,
    pub show_leaves: bool,
    pub show_meshes: bool,
    #[serde(default = "default_true")]
    pub show_vines: bool,
    pub invert_break: bool,
    pub auto_generate: bool,
    pub seed: u32,
    pub material_mode: MaterialMode,
    /// Global tree scale in cm per 100 trunk length units (200 = 2.00m at trunk_length=100; 1000 = 10.0m).
    pub global_tree_scale: f32,
    pub tree_poly_reduction: f32,
    pub leaf_poly_reduction: f32,
    pub position_offset: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale_xyz: [f32; 3],
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            show_trunk: true,
            show_branches: true,
            show_branchlets: true,
            show_stumps: true,
            show_leaves: true,
            show_meshes: true,
            show_vines: true,
            invert_break: false,
            auto_generate: true,
            seed: 1,
            material_mode: MaterialMode::Textured,
            global_tree_scale: 600.0,
            tree_poly_reduction: 100.0,
            leaf_poly_reduction: 100.0,
            position_offset: [0.0, 0.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            scale_xyz: [100.0, 100.0, 100.0],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointSettings {
    pub edit_joints: bool,
    pub break_joint: bool,
    pub selection_influence: f32,
    pub length: f32,
    pub radius_width: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub offset: [f32; 3],
}

impl Default for JointSettings {
    fn default() -> Self {
        Self {
            edit_joints: false,
            break_joint: false,
            selection_influence: 1.0,
            length: 100.0,
            radius_width: 100.0,
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            offset: [0.0, 0.0, 0.0],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrunkGenerator {
    pub name: String,
    pub visible: bool,
    // Creation
    pub vertex_indexing: bool,
    pub count: u32,
    pub sides: u32,
    pub segments: u32,
    pub sides_reduction: u32,
    pub tessellation: u32,
    pub blend_tessellation: u32,
    pub end_segment: EndCapMode,
    // Texture
    pub auto_mapping: bool,
    pub blend_from_top: bool,
    pub texture: TextureSet,
    pub scale_u: f32,
    pub scale_v: f32,
    pub scroll_u: f32,
    pub scroll_v: f32,
    pub texture_position: f32,
    pub displacement_height: f32,
    pub displacement_falloff: f32,
    pub displacement_bias: f32,
    // Shape
    pub length_mode: DistributionMode,
    pub length: f32,
    pub length_increment: f32,
    pub length_curve: Curve,
    pub radius: f32,
    pub radius_curve: Curve,
    pub radius_noise: f32,
    pub amplitude: f32,
    pub amplitude_freq: f32,
    pub bellow: f32,
    pub bellow_freq: f32,
    pub flatten: f32,
    // Distortion
    pub crinkliness_x: f32,
    pub crinkliness_z: f32,
    pub crinkliness: f32,
    pub crinkliness_curve: Curve,
    pub crinkliness_freq: f32,
    pub bend_mode: DistributionMode,
    pub bend_min: f32,
    pub bend_max: f32,
    pub bend_curve: Curve,
    pub turn_mode: DistributionMode,
    pub turn_min: f32,
    pub turn_max: f32,
    pub turn_curve: Curve,
    pub bend_turn_inverse: bool,
    pub twist_mode: DistributionMode,
    pub twist_min: f32,
    pub twist_max: f32,
    pub twist_curve: Curve,
    // Forces
    pub gravity: f32,
    pub gravity_curve: Curve,
    pub seek_sun: f32,
    pub seek_sun_curve: Curve,
    // Flare
    pub base_flare: f32,
    pub flare_sides: u32,
    pub flare_radius: f32,
    pub flare_curve: Curve,
    pub flare_amplitude: f32,
    pub flare_amplitude_freq: f32,
    // Stump
    pub stump_inner_core: f32,
    pub stump_core_offset: f32,
    pub stump_chamfer: f32,
    pub stump_amplitude: f32,
    pub stump_amplitude_freq: f32,
    pub stump_noise: f32,
    // Position
    pub offset: [f32; 3],
    pub position_randomize: f32,
    // Split
    pub split_count: u32,
    pub split_min: f32,
    pub split_max: f32,
    pub split_angle: f32,
    pub split_angle_increment: f32,
    pub split_bend_min: f32,
    pub split_bend_max: f32,
    pub split_length_min: f32,
    pub split_length_max: f32,
    pub split_radius: f32,
    // Sine / Cosine
    pub sine_xyz: [f32; 3],
    pub sine: f32,
    pub sine_freq: f32,
    pub cosine_xyz: [f32; 3],
    pub cosine: f32,
    pub cosine_freq: f32,
    // Base tint
    pub bark_color: [f32; 3],
}

impl Default for TrunkGenerator {
    fn default() -> Self {
        Self {
            name: "1) Trunk".to_string(),
            visible: true,
            vertex_indexing: true,
            count: 1,
            sides: 16,
            segments: 20,
            sides_reduction: 3,
            tessellation: 1,
            blend_tessellation: 1,
            end_segment: EndCapMode::Caped,
            auto_mapping: true,
            blend_from_top: false,
            texture: TextureSet::default(),
            scale_u: 100.0,
            scale_v: 100.0,
            scroll_u: 0.0,
            scroll_v: 0.0,
            texture_position: 24.0,
            displacement_height: 0.0,
            displacement_falloff: 20.0,
            displacement_bias: 0.0,
            length_mode: DistributionMode::Decrease,
            length: 100.0,
            length_increment: 0.0,
            length_curve: Curve::constant(1.0),
            radius: 30.0,
            radius_curve: Curve::taper_trunk(),
            radius_noise: 4.0,
            amplitude: 0.0,
            amplitude_freq: 2.0,
            bellow: 0.0,
            bellow_freq: 1.0,
            flatten: 0.0,
            crinkliness_x: 10.0,
            crinkliness_z: 10.0,
            crinkliness: 4.0,
            crinkliness_curve: Curve::constant(1.0),
            crinkliness_freq: 2.0,
            bend_mode: DistributionMode::Randomize,
            bend_min: -4.0,
            bend_max: 4.0,
            bend_curve: Curve::constant(1.0),
            turn_mode: DistributionMode::Randomize,
            turn_min: -4.0,
            turn_max: 4.0,
            turn_curve: Curve::constant(1.0),
            bend_turn_inverse: false,
            twist_mode: DistributionMode::Decrease,
            twist_min: 0.0,
            twist_max: 0.0,
            twist_curve: Curve::constant(1.0),
            gravity: 0.0,
            gravity_curve: Curve::linear(0.0, 1.0),
            seek_sun: 0.0,
            seek_sun_curve: Curve::linear(0.0, 1.0),
            base_flare: 25.0,
            flare_sides: 5,
            flare_radius: 45.0,
            flare_curve: Curve::flare_base(),
            flare_amplitude: 25.0,
            flare_amplitude_freq: 5.0,
            stump_inner_core: 0.0,
            stump_core_offset: 0.0,
            stump_chamfer: 0.0,
            stump_amplitude: 0.0,
            stump_amplitude_freq: 1.0,
            stump_noise: 0.0,
            offset: [0.0, 0.0, 0.0],
            position_randomize: 0.0,
            split_count: 0,
            split_min: 45.0,
            split_max: 75.0,
            split_angle: 28.0,
            split_angle_increment: 0.0,
            split_bend_min: -5.0,
            split_bend_max: 10.0,
            split_length_min: 60.0,
            split_length_max: 85.0,
            split_radius: 68.0,
            sine_xyz: [0.0, 0.0, 0.0],
            sine: 0.0,
            sine_freq: 2.0,
            cosine_xyz: [0.0, 0.0, 0.0],
            cosine: 0.0,
            cosine_freq: 2.0,
            bark_color: [0.42, 0.34, 0.27],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BranchGenerator {
    pub name: String,
    pub kind: BranchKind,
    pub visible: bool,
    // Branch Creation
    pub lock_branch: bool,
    pub vertex_indexing: bool,
    pub count: u32,
    pub sides: u32,
    pub segments: u32,
    pub poly_reduction: f32,
    pub sides_reduction: u32,
    pub tessellation: u32,
    pub end_segment: EndCapMode,
    pub distribution_curve: Curve,
    // Branchlet Creation
    pub lock_branchlet: bool,
    pub branchlet_count: u32,
    pub branchlet_sides: u32,
    pub branchlet_segments: u32,
    pub branchlet_length_scale: f32,
    pub branchlet_radius_scale: f32,
    pub branchlet_pitch: f32,
    pub branchlet_distribution_curve: Curve,
    // Texture
    pub auto_mapping: bool,
    pub texture: TextureSet,
    pub scale_u: f32,
    pub scale_v: f32,
    pub scroll_u: f32,
    pub scroll_v: f32,
    // Shape
    pub length_inherit: bool,
    pub length_mode: DistributionMode,
    pub length: f32,
    pub length_increment: f32,
    pub length_curve: Curve,
    pub radius_inherit: bool,
    pub radius: f32,
    pub radius_curve: Curve,
    pub radius_noise: f32,
    pub amplitude: f32,
    pub amplitude_freq: f32,
    pub bellow: f32,
    pub bellow_freq: f32,
    pub flatten: f32,
    // Distortion
    pub crinkliness_x: f32,
    pub crinkliness_z: f32,
    pub crinkliness: f32,
    pub crinkliness_curve: Curve,
    pub crinkliness_freq: f32,
    pub bend_mode: DistributionMode,
    pub bend_min: f32,
    pub bend_max: f32,
    pub bend_curve: Curve,
    pub turn_mode: DistributionMode,
    pub turn_min: f32,
    pub turn_max: f32,
    pub turn_curve: Curve,
    pub twist_min: f32,
    pub twist_max: f32,
    // Forces
    pub gravity: f32,
    pub gravity_curve: Curve,
    pub seek_sun: f32,
    pub seek_sun_curve: Curve,
    pub wind_strength: f32,
    // Flare
    pub flare_weld: bool,
    pub flare_radius: f32,
    // Position
    pub attachment: AttachmentTarget,
    pub attachment_layer: usize,
    pub position_mode: PositionMode,
    pub position_min: f32,
    pub position_max: f32,
    pub position_curve: Curve,
    pub step_position: f32,
    pub step_start: f32,
    pub step_end: f32,
    pub attachment_offset: f32,
    // Orientation
    pub up_vector: f32,
    pub up_vector_curve: Curve,
    pub pitch_mode: DistributionMode,
    pub pitch: f32,
    pub pitch_increment: f32,
    pub pitch_curve: Curve,
    pub yaw_mode: DistributionMode,
    pub yaw: f32,
    pub yaw_increment: f32,
    pub yaw_curve: Curve,
    pub roll: f32,
    pub roll_increment: f32,
    // Split
    pub split_count: u32,
    pub split_min: f32,
    pub split_max: f32,
    pub split_angle: f32,
    pub split_length: f32,
    pub split_radius: f32,
    // Sine/Cosine
    pub sine: f32,
    pub sine_freq: f32,
    pub cosine: f32,
    pub cosine_freq: f32,
    pub bark_color: [f32; 3],
}

impl Default for BranchGenerator {
    fn default() -> Self {
        Self {
            name: "1) Branch".to_string(),
            kind: BranchKind::Branch,
            visible: true,
            lock_branch: false,
            vertex_indexing: true,
            count: 14,
            sides: 8,
            segments: 12,
            poly_reduction: 0.0,
            sides_reduction: 3,
            tessellation: 1,
            end_segment: EndCapMode::Tapered,
            distribution_curve: Curve::constant(1.0),
            lock_branchlet: false,
            branchlet_count: 0,
            branchlet_sides: 5,
            branchlet_segments: 7,
            branchlet_length_scale: 45.0,
            branchlet_radius_scale: 55.0,
            branchlet_pitch: 35.0,
            branchlet_distribution_curve: Curve::constant(1.0),
            auto_mapping: true,
            texture: TextureSet::default(),
            scale_u: 100.0,
            scale_v: 100.0,
            scroll_u: 0.0,
            scroll_v: 0.0,
            length_inherit: false,
            length_mode: DistributionMode::Decrease,
            length: 48.0,
            length_increment: 0.0,
            length_curve: Curve::linear(1.0, 0.35),
            radius_inherit: true,
            radius: 58.0,
            radius_curve: Curve::taper_branch(),
            radius_noise: 3.0,
            amplitude: 0.0,
            amplitude_freq: 2.0,
            bellow: 0.0,
            bellow_freq: 1.0,
            flatten: 0.0,
            crinkliness_x: 8.0,
            crinkliness_z: 8.0,
            crinkliness: 6.0,
            crinkliness_curve: Curve::constant(1.0),
            crinkliness_freq: 2.0,
            bend_mode: DistributionMode::Randomize,
            bend_min: -8.0,
            bend_max: 12.0,
            bend_curve: Curve::constant(1.0),
            turn_mode: DistributionMode::Randomize,
            turn_min: -10.0,
            turn_max: 10.0,
            turn_curve: Curve::constant(1.0),
            twist_min: 0.0,
            twist_max: 0.0,
            gravity: 10.0,
            gravity_curve: Curve::linear(0.1, 1.0),
            seek_sun: 8.0,
            seek_sun_curve: Curve::linear(0.2, 1.0),
            wind_strength: 35.0,
            flare_weld: true,
            flare_radius: 25.0,
            attachment: AttachmentTarget::Trunk,
            attachment_layer: 0,
            position_mode: PositionMode::Step,
            position_min: 25.0,
            position_max: 92.0,
            position_curve: Curve::constant(1.0),
            step_position: 10.0,
            step_start: 0.0,
            step_end: 100.0,
            attachment_offset: 0.0,
            up_vector: 0.0,
            up_vector_curve: Curve::constant(1.0),
            pitch_mode: DistributionMode::Decrease,
            pitch: 58.0,
            pitch_increment: 0.0,
            pitch_curve: Curve::linear(1.0, 0.55),
            yaw_mode: DistributionMode::Increase,
            yaw: 137.5,
            yaw_increment: 137.5,
            yaw_curve: Curve::constant(1.0),
            roll: 0.0,
            roll_increment: 0.0,
            split_count: 0,
            split_min: 40.0,
            split_max: 70.0,
            split_angle: 30.0,
            split_length: 65.0,
            split_radius: 65.0,
            sine: 0.0,
            sine_freq: 2.0,
            cosine: 0.0,
            cosine_freq: 2.0,
            bark_color: [0.40, 0.32, 0.25],
        }
    }
}

impl BranchGenerator {
    pub fn preset_twig(index: usize) -> Self {
        Self {
            name: format!("{}) Twigs", index + 1),
            kind: BranchKind::Twig,
            count: 24,
            sides: 5,
            segments: 6,
            length: 26.0,
            radius: 45.0,
            attachment: AttachmentTarget::Branch,
            attachment_layer: 0,
            position_min: 30.0,
            position_max: 98.0,
            pitch: 42.0,
            gravity: 6.0,
            ..Self::default()
        }
    }

    pub fn preset_roots(index: usize) -> Self {
        Self {
            name: format!("{}) Roots", index + 1),
            kind: BranchKind::Roots,
            count: 6,
            sides: 8,
            segments: 10,
            length: 34.0,
            radius: 75.0,
            attachment: AttachmentTarget::Trunk,
            attachment_layer: 0,
            position_min: 0.0,
            position_max: 8.0,
            pitch: 122.0,
            gravity: 38.0,
            seek_sun: 0.0,
            ..Self::default()
        }
    }

    pub fn preset_knots(index: usize) -> Self {
        Self {
            name: format!("{}) Knots", index + 1),
            kind: BranchKind::Knots,
            count: 3,
            sides: 6,
            segments: 4,
            length: 10.0,
            radius: 52.0,
            end_segment: EndCapMode::Caped,
            position_min: 10.0,
            position_max: 45.0,
            pitch: 70.0,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LeafGenerator {
    pub name: String,
    pub kind: LeafKind,
    pub visible: bool,
    // Creation
    pub diamond: bool,
    pub poly_quad: bool,
    pub cone: bool,
    pub seed: u32,
    pub back_faces: BackFaceMode,
    pub count: u32,
    pub sides: u32,
    pub segments: u32,
    pub segment_start: u32,
    pub distribution_curve: Curve,
    pub prune_overlap: f32,
    // Texture
    pub alpha_test: bool,
    pub rotate_45: bool,
    pub vertical_wrap: bool,
    pub texture: TextureSet,
    pub offset_xyz: [f32; 3],
    pub overdraw_reduction: f32,
    pub frames_x: u32,
    pub frames_y: u32,
    pub flip_h: bool,
    pub flip_v: bool,
    // Shading
    pub draw_vertex_normals: bool,
    pub smoothing_orientation: SmoothingOrientation,
    pub smoothing: f32,
    pub color_set_name: String,
    pub color_tint: [f32; 3],
    // Shape
    pub length_inherit: bool,
    pub length: f32,
    pub length_increment: f32,
    pub length_curve: Curve,
    pub width_inherit: bool,
    pub width: f32,
    pub width_increment: f32,
    pub width_curve: Curve,
    pub noise: f32,
    // Distortion
    pub crinkliness: f32,
    pub bend: f32,
    pub fold: f32,
    pub fold_amplitude: f32,
    pub side_tapered: bool,
    // Stem
    pub stem_sides: u32,
    pub stem_radius: f32,
    // Forces
    pub gravity: f32,
    pub seek_sun: f32,
    pub wind_strength: f32,
    pub flutter_strength: f32,
    // Position
    pub attachment: AttachmentTarget,
    pub attachment_layer: usize,
    pub position_mode: PositionMode,
    pub position_min: f32,
    pub position_max: f32,
    pub position_curve: Curve,
    pub attachment_offset: f32,
    // Orientation
    pub up_vector: f32,
    pub pivot: f32,
    pub pivot_randomize: f32,
    pub pitch: f32,
    pub pitch_variance: f32,
    pub yaw: f32,
    pub yaw_variance: f32,
    pub roll: f32,
    pub roll_variance: f32,
    /// Optional true 3D multi-petal botanical flower corolla geometry (`Card` = flat/curved card).
    #[serde(default)]
    pub flower_style: FlowerStyle,
    #[serde(default = "default_flower_petals")]
    pub flower_petals: u32,
    #[serde(default = "default_flower_core")]
    pub flower_core_color: [f32; 3],
}

fn default_flower_petals() -> u32 { 6 }
fn default_flower_core() -> [f32; 3] { [0.96, 0.74, 0.14] }

impl Default for LeafGenerator {
    fn default() -> Self {
        Self {
            name: "1) Leaf".to_string(),
            kind: LeafKind::Leaf,
            visible: true,
            diamond: false,
            poly_quad: false,
            cone: false,
            seed: 0,
            back_faces: BackFaceMode::DoubleSided,
            count: 140,
            sides: 1,
            segments: 2,
            segment_start: 0,
            distribution_curve: Curve::constant(1.0),
            prune_overlap: 0.0,
            alpha_test: true,
            rotate_45: false,
            vertical_wrap: false,
            texture: TextureSet::default(),
            offset_xyz: [50.0, 100.0, 0.0],
            overdraw_reduction: 100.0,
            frames_x: 1,
            frames_y: 1,
            flip_h: false,
            flip_v: false,
            draw_vertex_normals: false,
            smoothing_orientation: SmoothingOrientation::Tree,
            smoothing: 55.0,
            color_set_name: "Summer".to_string(),
            color_tint: [0.34, 0.52, 0.24],
            length_inherit: false,
            length: 42.0,
            length_increment: 0.0,
            length_curve: Curve::constant(1.0),
            width_inherit: false,
            width: 36.0,
            width_increment: 0.0,
            width_curve: Curve::constant(1.0),
            noise: 12.0,
            crinkliness: 5.0,
            bend: 18.0,
            fold: 15.0,
            fold_amplitude: 0.0,
            side_tapered: false,
            stem_sides: 0,
            stem_radius: 2.0,
            gravity: 12.0,
            seek_sun: 15.0,
            wind_strength: 45.0,
            flutter_strength: 85.0,
            attachment: AttachmentTarget::Branch,
            attachment_layer: 0,
            position_mode: PositionMode::Random,
            position_min: 20.0,
            position_max: 100.0,
            position_curve: Curve::constant(1.0),
            attachment_offset: 0.0,
            up_vector: 20.0,
            pivot: 0.0,
            pivot_randomize: 15.0,
            pitch: 15.0,
            pitch_variance: 35.0,
            yaw: 0.0,
            yaw_variance: 180.0,
            roll: 0.0,
            roll_variance: 40.0,
            flower_style: FlowerStyle::Card,
            flower_petals: 6,
            flower_core_color: [0.96, 0.74, 0.14],
        }
    }
}

impl LeafGenerator {
    pub fn preset_frond(index: usize) -> Self {
        Self {
            name: format!("{}) Frond", index + 1),
            kind: LeafKind::Frond,
            count: 14,
            sides: 2,
            segments: 8,
            length: 85.0,
            width: 40.0,
            bend: 48.0,
            fold: 22.0,
            gravity: 25.0,
            attachment: AttachmentTarget::Trunk,
            position_min: 88.0,
            position_max: 100.0,
            ..Self::default()
        }
    }

    pub fn preset_flower(index: usize) -> Self {
        Self {
            name: format!("{}) Flower", index + 1),
            kind: LeafKind::Flower,
            count: 42,
            sides: 2,
            segments: 2,
            length: 22.0,
            width: 22.0,
            fold: 30.0,
            color_set_name: String::new(),
            color_tint: [0.96, 0.34, 0.48],
            flower_style: FlowerStyle::Rose,
            flower_petals: 8,
            flower_core_color: [0.98, 0.78, 0.18],
            ..Self::default()
        }
    }

    pub fn preset_wildflower(index: usize) -> Self {
        Self {
            name: format!("{}) Wildflowers", index + 1),
            kind: LeafKind::Flower,
            count: 68,
            sides: 2,
            segments: 2,
            length: 18.0,
            width: 18.0,
            color_set_name: String::new(),
            color_tint: [0.98, 0.96, 0.92],
            flower_style: FlowerStyle::Daisy,
            flower_petals: 10,
            flower_core_color: [0.96, 0.72, 0.10],
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshGenerator {
    pub name: String,
    pub visible: bool,
    pub batching: bool,
    pub seed: u32,
    pub count: u32,
    pub primitive: PrimitiveType,
    pub primitive_sides: u32,
    pub primitive_segments: u32,
    pub custom_mesh_path: Option<String>,
    pub prune_overlap: f32,
    pub alpha_test: bool,
    pub double_sided: bool,
    pub texture: TextureSet,
    pub scale_inherit: bool,
    pub scale: f32,
    pub size_xyz: [f32; 3],
    pub wind_strength: f32,
    pub flutter_strength: f32,
    pub attachment: AttachmentTarget,
    pub attachment_layer: usize,
    pub position_mode: PositionMode,
    pub position_min: f32,
    pub position_max: f32,
    pub attachment_offset: f32,
    pub offset_xyz: [f32; 3],
    pub up_vector: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub tint_color: [f32; 3],
}

impl Default for MeshGenerator {
    fn default() -> Self {
        Self {
            name: "1) Mesh".to_string(),
            visible: true,
            batching: true,
            seed: 0,
            count: 0,
            primitive: PrimitiveType::Sphere,
            primitive_sides: 10,
            primitive_segments: 8,
            custom_mesh_path: None,
            prune_overlap: 0.0,
            alpha_test: false,
            double_sided: false,
            texture: TextureSet::default(),
            scale_inherit: false,
            scale: 25.0,
            size_xyz: [25.0, 25.0, 25.0],
            wind_strength: 30.0,
            flutter_strength: 60.0,
            attachment: AttachmentTarget::Branch,
            attachment_layer: 0,
            position_mode: PositionMode::Random,
            position_min: 25.0,
            position_max: 100.0,
            attachment_offset: 0.0,
            offset_xyz: [0.0, 0.0, 0.0],
            up_vector: 0.0,
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            tint_color: [0.78, 0.25, 0.22],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightingSettings {
    pub dynamic_sky: bool,
    pub sun_azimuth_deg: f32,
    pub sun_elevation_deg: f32,
    pub sky_color: [f32; 3],
    pub sun_color: [f32; 3],
    pub ambient_color: [f32; 3],
    pub clouds: bool,
    pub cloud_coverage: f32,
    pub cloud_density: f32,
    pub cloud_scale: f32,
}

impl Default for LightingSettings {
    fn default() -> Self {
        Self {
            dynamic_sky: true,
            sun_azimuth_deg: 38.0,
            sun_elevation_deg: 48.0,
            sky_color: [0.39, 0.59, 0.82],
            sun_color: [1.0, 0.96, 0.88],
            ambient_color: [0.32, 0.36, 0.42],
            clouds: true,
            cloud_coverage: 20.0,
            cloud_density: 30.0,
            cloud_scale: 60.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportSettings {
    pub export_textures: bool,
    pub ignore_render_states: bool,
    pub export_wind: bool,
    pub single_file_lod: bool,
    pub right_hand: bool,
    pub flip_u: bool,
    pub flip_v: bool,
    pub inv_wind_blue: bool,
    pub texture_format: String,
    /// Export scale multiplier in percent (100 = meters in 1.0 unit; 10000 = cm).
    /// Default 1.0 = meters (1.0 unit = 1 meter), or 100 = Tree It cm convention.
    pub export_scale_xyz: [f32; 3],
    pub export_angle_xyz: [f32; 3],
    #[serde(default)]
    pub wind_profile: WindExportProfile,
    #[serde(default = "default_true")]
    pub binary_fbx: bool,
    #[serde(default = "default_true")]
    pub embed_textures: bool,
    #[serde(default)]
    pub generate_lightmap_uv2: bool,
    #[serde(default)]
    pub pack_single_atlas: bool,
    #[serde(default = "default_atlas_size")]
    pub atlas_size: u32,
}

fn default_true() -> bool { true }
fn default_atlas_size() -> u32 { 1024 }

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            export_textures: true,
            ignore_render_states: false,
            export_wind: true,
            single_file_lod: false,
            right_hand: true,
            flip_u: false,
            flip_v: false,
            inv_wind_blue: false,
            texture_format: ".png".to_string(),
            export_scale_xyz: [100.0, 100.0, 100.0],
            export_angle_xyz: [0.0, 0.0, 0.0],
            wind_profile: WindExportProfile::Default,
            binary_fbx: true,
            embed_textures: true,
            generate_lightmap_uv2: false,
            pack_single_atlas: false,
            atlas_size: 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AoSettings {
    pub ray_count: u32, // Low=8, Medium=16, High=32
    pub strength: f32,  // 0..100
    pub ray_length: f32, // meters
    pub baked: bool,
}

impl Default for AoSettings {
    fn default() -> Self {
        Self {
            ray_count: 16,
            strength: 65.0,
            ray_length: 1.5,
            baked: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LodLevelConfig {
    pub trunk_segment_scale: f32,
    pub trunk_side_scale: f32,
    pub branch_count_scale: f32,
    pub branch_segment_scale: f32,
    pub leaf_count_scale: f32,
    pub leaf_size_boost: f32,
    pub export_trunk: bool,
    pub export_branches: bool,
    pub export_leaves: bool,
    pub export_meshes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LodSettings {
    pub levels: u32,
    pub export_extension: String,
    pub configs: Vec<LodLevelConfig>,
}

impl Default for LodSettings {
    fn default() -> Self {
        Self {
            levels: 3,
            export_extension: "_LOD".to_string(),
            configs: vec![
                LodLevelConfig {
                    trunk_segment_scale: 0.70,
                    trunk_side_scale: 0.75,
                    branch_count_scale: 0.75,
                    branch_segment_scale: 0.70,
                    leaf_count_scale: 0.70,
                    leaf_size_boost: 1.15,
                    export_trunk: true,
                    export_branches: true,
                    export_leaves: true,
                    export_meshes: true,
                },
                LodLevelConfig {
                    trunk_segment_scale: 0.45,
                    trunk_side_scale: 0.50,
                    branch_count_scale: 0.45,
                    branch_segment_scale: 0.50,
                    leaf_count_scale: 0.40,
                    leaf_size_boost: 1.35,
                    export_trunk: true,
                    export_branches: true,
                    export_leaves: true,
                    export_meshes: false,
                },
                LodLevelConfig {
                    trunk_segment_scale: 0.30,
                    trunk_side_scale: 0.35,
                    branch_count_scale: 0.25,
                    branch_segment_scale: 0.35,
                    leaf_count_scale: 0.20,
                    leaf_size_boost: 1.60,
                    export_trunk: true,
                    export_branches: false,
                    export_leaves: true,
                    export_meshes: false,
                },
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImposterSettings {
    pub normals_up_vector: f32,
    pub top_taper: f32,
    pub bottom_taper: f32,
    pub front_top_offset: f32,
    pub front_bottom_offset: f32,
    pub side_top_offset: f32,
    pub side_bottom_offset: f32,
    pub output_size: u32,
    pub cross_planes: u32,
}

impl Default for ImposterSettings {
    fn default() -> Self {
        Self {
            normals_up_vector: 40.0,
            top_taper: 0.0,
            bottom_taper: 0.0,
            front_top_offset: 0.0,
            front_bottom_offset: 0.0,
            side_top_offset: 0.0,
            side_bottom_offset: 0.0,
            output_size: 512,
            cross_planes: 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorSet {
    pub name: String,
    pub colors: Vec<[u8; 3]>,
}

pub fn default_color_sets() -> Vec<ColorSet> {
    vec![
        ColorSet {
            name: "Summer".to_string(),
            colors: vec![
                [92, 138, 62],
                [110, 154, 70],
                [78, 122, 54],
                [124, 166, 78],
                [86, 130, 58],
            ],
        },
        ColorSet {
            name: "Spruce".to_string(),
            colors: vec![
                [46, 78, 42],
                [56, 92, 50],
                [38, 68, 36],
                [64, 102, 54],
                [52, 84, 46],
            ],
        },
        ColorSet {
            name: "Autumn".to_string(),
            colors: vec![
                [216, 177, 105],
                [201, 140, 74],
                [190, 105, 78],
                [220, 196, 110],
                [180, 121, 76],
            ],
        },
        ColorSet {
            name: "Cold".to_string(),
            colors: vec![
                [113, 163, 189],
                [141, 179, 199],
                [79, 162, 153],
                [114, 167, 140],
                [109, 140, 173],
            ],
        },
        ColorSet {
            name: "Gray Scale".to_string(),
            colors: vec![
                [80, 80, 80],
                [110, 110, 110],
                [140, 140, 140],
                [170, 170, 170],
                [200, 200, 200],
            ],
        },
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeProject {
    pub name: String,
    pub general: GeneralSettings,
    pub joints: JointSettings,
    pub trunks: Vec<TrunkGenerator>,
    pub branches: Vec<BranchGenerator>,
    pub leaves: Vec<LeafGenerator>,
    #[serde(default)]
    pub vines: Vec<VineGenerator>,
    pub meshes: Vec<MeshGenerator>,
    pub lighting: LightingSettings,
    pub export: ExportSettings,
    pub ao: AoSettings,
    pub lod: LodSettings,
    pub imposter: ImposterSettings,
    pub color_sets: Vec<ColorSet>,
    pub selected_trunk: usize,
    pub selected_branch: usize,
    pub selected_leaf: usize,
    #[serde(default)]
    pub selected_vine: usize,
    pub selected_mesh: usize,
    pub show_only_generator: Option<(TabKind, usize)>,
    #[serde(default)]
    pub macro_env: MacroEnvSettings,
    #[serde(default)]
    pub space_colonization: SpaceColonizationSettings,
    #[serde(default)]
    pub sculpt: ManualSculptOverrides,
    #[serde(default)]
    pub budget_target: BudgetTarget,
}

impl Default for TreeProject {
    fn default() -> Self {
        Self {
            name: "Untitled".to_string(),
            general: GeneralSettings::default(),
            joints: JointSettings::default(),
            trunks: vec![TrunkGenerator::default()],
            branches: vec![BranchGenerator::default()],
            leaves: vec![LeafGenerator::default()],
            vines: Vec::new(),
            meshes: vec![MeshGenerator::default()],
            lighting: LightingSettings::default(),
            export: ExportSettings::default(),
            ao: AoSettings::default(),
            lod: LodSettings::default(),
            imposter: ImposterSettings::default(),
            color_sets: default_color_sets(),
            selected_trunk: 0,
            selected_branch: 0,
            selected_leaf: 0,
            selected_vine: 0,
            selected_mesh: 0,
            show_only_generator: None,
            macro_env: MacroEnvSettings::default(),
            space_colonization: SpaceColonizationSettings::default(),
            sculpt: ManualSculptOverrides::default(),
            budget_target: BudgetTarget::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Unified O(1) Parameter Reflection API (Shared by CLI, MCP, and GUI!)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl ParamValue {
    pub fn as_f32(&self) -> Result<f32, String> {
        match self {
            Self::Float(v) => Ok(*v as f32),
            Self::Int(v) => Ok(*v as f32),
            Self::Text(s) => s.trim().parse::<f32>().map_err(|_| format!("Expected number, got '{s}'")),
            Self::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        }
    }

    pub fn as_u32(&self) -> Result<u32, String> {
        Ok(self.as_f32()?.max(0.0).round() as u32)
    }

    pub fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Bool(b) => Ok(*b),
            Self::Int(i) => Ok(*i != 0),
            Self::Float(f) => Ok(f.abs() > 1e-6),
            Self::Text(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Ok(true),
                "false" | "0" | "no" | "off" => Ok(false),
                _ => Err(format!("Expected boolean, got '{s}'")),
            },
        }
    }

    pub fn as_str(&self) -> String {
        match self {
            Self::Text(s) => s.clone(),
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => format!("{f}"),
        }
    }

    pub fn from_json(v: &serde_json::Value) -> Self {
        match v {
            serde_json::Value::Bool(b) => Self::Bool(*b),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Self::Int(i)
                } else {
                    Self::Float(n.as_f64().unwrap_or(0.0))
                }
            }
            serde_json::Value::String(s) => Self::Text(s.clone()),
            other => Self::Text(other.to_string()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParamDescriptor {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub kind: &'static str, // "number" | "bool" | "enum" | "string"
    pub value: ParamValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<&'static str>>,
}

fn norm_key(k: &str) -> String {
    let k = k.trim().to_ascii_lowercase();
    let stripped = k.rsplit_once('.').map(|(_, rhs)| rhs).unwrap_or(&k);
    let stripped = stripped.rsplit_once('/').map(|(_, rhs)| rhs).unwrap_or(stripped);
    stripped
        .trim_end_matches('.')
        .replace([' ', '-'], "_")
}

impl TreeProject {
    pub fn list_parameters(&self, tab: TabKind, gen_idx: Option<usize>) -> Result<BTreeMap<String, Vec<ParamDescriptor>>, String> {
        let mut items = Vec::with_capacity(64);
        match tab {
            TabKind::Tree => {
                let g = &self.general;
                let j = &self.joints;
                let mut push = |key, group, label, kind, value, range, options| {
                    items.push(ParamDescriptor { key, group, label, kind, value, range, options });
                };
                push("general.show_trunk", "General", "Trunk", "bool", ParamValue::Bool(g.show_trunk), None, None);
                push("general.show_branches", "General", "Branches", "bool", ParamValue::Bool(g.show_branches), None, None);
                push("general.show_branchlets", "General", "Branchlets", "bool", ParamValue::Bool(g.show_branchlets), None, None);
                push("general.show_stumps", "General", "Stumps", "bool", ParamValue::Bool(g.show_stumps), None, None);
                push("general.show_leaves", "General", "Leaves", "bool", ParamValue::Bool(g.show_leaves), None, None);
                push("general.show_vines", "General", "Vines", "bool", ParamValue::Bool(g.show_vines), None, None);
                push("general.show_meshes", "General", "Meshes", "bool", ParamValue::Bool(g.show_meshes), None, None);
                push("general.auto_generate", "General", "Auto Generate", "bool", ParamValue::Bool(g.auto_generate), None, None);
                push("general.seed", "General", "Seed", "number", ParamValue::Int(g.seed as i64), Some([0.0, 999999.0]), None);
                push("general.material_mode", "General", "Material Mode", "enum", ParamValue::Text(g.material_mode.as_str().into()), None, Some(MaterialMode::ALL.to_vec()));
                push("general.global_tree_scale", "General", "Global Tree Scale", "number", ParamValue::Float(g.global_tree_scale as f64), Some([10.0, 3000.0]), None);
                push("general.tree_poly_reduction", "General", "Tree Poly Reduction", "number", ParamValue::Float(g.tree_poly_reduction as f64), Some([10.0, 100.0]), None);
                push("general.leaf_poly_reduction", "General", "Leaf Poly Reduction", "number", ParamValue::Float(g.leaf_poly_reduction as f64), Some([10.0, 100.0]), None);
                push("selection.position_x", "Selection", "Position X", "number", ParamValue::Float(g.position_offset[0] as f64), Some([-100.0, 100.0]), None);
                push("selection.position_y", "Selection", "Position Y", "number", ParamValue::Float(g.position_offset[1] as f64), Some([-100.0, 100.0]), None);
                push("selection.position_z", "Selection", "Position Z", "number", ParamValue::Float(g.position_offset[2] as f64), Some([-100.0, 100.0]), None);
                push("selection.rotation_x", "Selection", "Rotation X", "number", ParamValue::Float(g.rotation_deg[0] as f64), Some([-180.0, 180.0]), None);
                push("selection.rotation_y", "Selection", "Rotation Y", "number", ParamValue::Float(g.rotation_deg[1] as f64), Some([-180.0, 180.0]), None);
                push("selection.rotation_z", "Selection", "Rotation Z", "number", ParamValue::Float(g.rotation_deg[2] as f64), Some([-180.0, 180.0]), None);
                push("selection.scale_x", "Selection", "Scale X", "number", ParamValue::Float(g.scale_xyz[0] as f64), Some([1.0, 500.0]), None);
                push("selection.scale_y", "Selection", "Scale Y", "number", ParamValue::Float(g.scale_xyz[1] as f64), Some([1.0, 500.0]), None);
                push("selection.scale_z", "Selection", "Scale Z", "number", ParamValue::Float(g.scale_xyz[2] as f64), Some([1.0, 500.0]), None);
                push("joints.edit_joints", "Joints", "Edit Joints", "bool", ParamValue::Bool(j.edit_joints), None, None);
                push("joints.length", "Joints", "Length", "number", ParamValue::Float(j.length as f64), Some([10.0, 300.0]), None);
                push("joints.radius_width", "Joints", "Radius/Width", "number", ParamValue::Float(j.radius_width as f64), Some([10.0, 300.0]), None);
                push("joints.pitch", "Joints", "Pitch", "number", ParamValue::Float(j.pitch as f64), Some([-180.0, 180.0]), None);
                push("joints.yaw", "Joints", "Yaw", "number", ParamValue::Float(j.yaw as f64), Some([-180.0, 180.0]), None);
                push("joints.roll", "Joints", "Roll", "number", ParamValue::Float(j.roll as f64), Some([-180.0, 180.0]), None);
                let me = &self.macro_env;
                push("macro_env.age", "Botany & Environment", "Age", "number", ParamValue::Float(me.age as f64), Some([0.0, 1.0]), None);
                push("macro_env.season", "Botany & Environment", "Season", "number", ParamValue::Float(me.season as f64), Some([0.0, 1.0]), None);
                push("macro_env.snow_amount", "Botany & Environment", "Snow Amount", "number", ParamValue::Float(me.snow_amount as f64), Some([0.0, 1.0]), None);
                push("macro_env.leaf_normal_transfer", "Botany & Environment", "Leaf Normal Transfer", "number", ParamValue::Float(me.leaf_normal_transfer as f64), Some([0.0, 1.0]), None);
                push("macro_env.collar_weld", "Botany & Environment", "Branch Collar Weld", "number", ParamValue::Float(me.collar_weld as f64), Some([0.0, 1.0]), None);
                push("space_colonization.enabled", "Space Colonization", "Enable Space Colonization", "bool", ParamValue::Bool(self.space_colonization.enabled), None, None);
                push("space_colonization.envelope", "Space Colonization", "Crown Envelope", "enum", ParamValue::Text(self.space_colonization.envelope.as_str().into()), None, Some(CrownEnvelope::ALL.to_vec()));
            }
            TabKind::Trunk => {
                let idx = gen_idx.unwrap_or(self.selected_trunk);
                let t = self.trunks.get(idx).ok_or_else(|| format!("Trunk index {idx} out of range"))?;
                let mut push = |key, group, label, kind, value, range, options| {
                    items.push(ParamDescriptor { key, group, label, kind, value, range, options });
                };
                push("trunk_creation.count", "Trunk Creation", "Trunk Count", "number", ParamValue::Int(t.count as i64), Some([0.0, 20.0]), None);
                push("trunk_creation.sides", "Trunk Creation", "Trunk Sides", "number", ParamValue::Int(t.sides as i64), Some([3.0, 32.0]), None);
                push("trunk_creation.segments", "Trunk Creation", "Trunk Segments", "number", ParamValue::Int(t.segments as i64), Some([1.0, 80.0]), None);
                push("trunk_creation.sides_reduction", "Trunk Creation", "Trunk Sides Reduction", "number", ParamValue::Int(t.sides_reduction as i64), Some([0.0, 16.0]), None);
                push("trunk_creation.end_segment", "Trunk Creation", "Trunk End Segment", "enum", ParamValue::Text(t.end_segment.as_str().into()), None, Some(EndCapMode::ALL.to_vec()));
                push("trunk_texture.scale_u", "Trunk Texture", "Scale U", "number", ParamValue::Float(t.scale_u as f64), Some([1.0, 1000.0]), None);
                push("trunk_texture.scale_v", "Trunk Texture", "Scale V", "number", ParamValue::Float(t.scale_v as f64), Some([1.0, 1000.0]), None);
                push("trunk_shape.length", "Trunk Shape", "Trunk Length", "number", ParamValue::Float(t.length as f64), Some([1.0, 500.0]), None);
                push("trunk_shape.radius", "Trunk Shape", "Trunk Radius", "number", ParamValue::Float(t.radius as f64), Some([1.0, 200.0]), None);
                push("trunk_shape.radius_noise", "Trunk Shape", "Radius Noise", "number", ParamValue::Float(t.radius_noise as f64), Some([0.0, 100.0]), None);
                push("trunk_shape.amplitude", "Trunk Shape", "Trunk Amplitude", "number", ParamValue::Float(t.amplitude as f64), Some([0.0, 100.0]), None);
                push("trunk_shape.bellow", "Trunk Shape", "Trunk Bellow", "number", ParamValue::Float(t.bellow as f64), Some([0.0, 100.0]), None);
                push("trunk_shape.flatten", "Trunk Shape", "Trunk Flatten", "number", ParamValue::Float(t.flatten as f64), Some([0.0, 100.0]), None);
                push("trunk_distortion.crinkliness", "Trunk Distortion", "Trunk Crinkliness", "number", ParamValue::Float(t.crinkliness as f64), Some([0.0, 100.0]), None);
                push("trunk_distortion.bend_min", "Trunk Distortion", "Bend Min", "number", ParamValue::Float(t.bend_min as f64), Some([-90.0, 90.0]), None);
                push("trunk_distortion.bend_max", "Trunk Distortion", "Bend Max", "number", ParamValue::Float(t.bend_max as f64), Some([-90.0, 90.0]), None);
                push("trunk_distortion.turn_min", "Trunk Distortion", "Turn Min", "number", ParamValue::Float(t.turn_min as f64), Some([-90.0, 90.0]), None);
                push("trunk_distortion.turn_max", "Trunk Distortion", "Turn Max", "number", ParamValue::Float(t.turn_max as f64), Some([-90.0, 90.0]), None);
                push("trunk_distortion.twist_max", "Trunk Distortion", "Twist Max", "number", ParamValue::Float(t.twist_max as f64), Some([-360.0, 360.0]), None);
                push("trunk_forces.gravity", "Trunk Forces", "Trunk Gravity", "number", ParamValue::Float(t.gravity as f64), Some([-100.0, 100.0]), None);
                push("trunk_forces.seek_sun", "Trunk Forces", "Trunk Seek Sun", "number", ParamValue::Float(t.seek_sun as f64), Some([-100.0, 100.0]), None);
                push("trunk_flare.base_flare", "Trunk Flare", "Trunk Base", "number", ParamValue::Float(t.base_flare as f64), Some([0.0, 100.0]), None);
                push("trunk_flare.flare_sides", "Trunk Flare", "Trunk Flare Sides", "number", ParamValue::Int(t.flare_sides as i64), Some([0.0, 16.0]), None);
                push("trunk_flare.flare_radius", "Trunk Flare", "Flare Radius", "number", ParamValue::Float(t.flare_radius as f64), Some([0.0, 200.0]), None);
                push("trunk_flare.flare_amplitude", "Trunk Flare", "Flare Amplitude", "number", ParamValue::Float(t.flare_amplitude as f64), Some([0.0, 100.0]), None);
                push("trunk_position.offset_x", "Trunk Position", "Trunk Offset X", "number", ParamValue::Float(t.offset[0] as f64), Some([-100.0, 100.0]), None);
                push("trunk_position.offset_y", "Trunk Position", "Trunk Offset Y", "number", ParamValue::Float(t.offset[1] as f64), Some([-100.0, 100.0]), None);
                push("trunk_position.offset_z", "Trunk Position", "Trunk Offset Z", "number", ParamValue::Float(t.offset[2] as f64), Some([-100.0, 100.0]), None);
                push("trunk_position.position_randomize", "Trunk Position", "Position Randomize", "number", ParamValue::Float(t.position_randomize as f64), Some([0.0, 100.0]), None);
                push("trunk_split.split_count", "Trunk Split", "Split Count", "number", ParamValue::Int(t.split_count as i64), Some([0.0, 6.0]), None);
                push("trunk_split.split_min", "Trunk Split", "Split Min", "number", ParamValue::Float(t.split_min as f64), Some([10.0, 95.0]), None);
                push("trunk_split.split_max", "Trunk Split", "Split Max", "number", ParamValue::Float(t.split_max as f64), Some([10.0, 95.0]), None);
                push("trunk_split.split_angle", "Trunk Split", "Split Angle", "number", ParamValue::Float(t.split_angle as f64), Some([0.0, 90.0]), None);
                push("trunk_split.split_radius", "Trunk Split", "Split Radius", "number", ParamValue::Float(t.split_radius as f64), Some([10.0, 100.0]), None);
                push("trunk_wave.sine", "Trunk Sine/Cosine", "Trunk Sine", "number", ParamValue::Float(t.sine as f64), Some([0.0, 100.0]), None);
                push("trunk_wave.sine_freq", "Trunk Sine/Cosine", "Sine Frequency", "number", ParamValue::Float(t.sine_freq as f64), Some([0.1, 20.0]), None);
                push("trunk_wave.cosine", "Trunk Sine/Cosine", "Trunk Cosine", "number", ParamValue::Float(t.cosine as f64), Some([0.0, 100.0]), None);
            }
            TabKind::Branch => {
                let idx = gen_idx.unwrap_or(self.selected_branch);
                let b = self.branches.get(idx).ok_or_else(|| format!("Branch index {idx} out of range"))?;
                let mut push = |key, group, label, kind, value, range, options| {
                    items.push(ParamDescriptor { key, group, label, kind, value, range, options });
                };
                push("branch_creation.count", "Branch Creation", "Branch Count", "number", ParamValue::Int(b.count as i64), Some([0.0, 200.0]), None);
                push("branch_creation.sides", "Branch Creation", "Branch Sides", "number", ParamValue::Int(b.sides as i64), Some([3.0, 24.0]), None);
                push("branch_creation.segments", "Branch Creation", "Branch Segments", "number", ParamValue::Int(b.segments as i64), Some([1.0, 48.0]), None);
                push("branch_creation.end_segment", "Branch Creation", "Branch End Segment", "enum", ParamValue::Text(b.end_segment.as_str().into()), None, Some(EndCapMode::ALL.to_vec()));
                push("branchlet_creation.branchlet_count", "Branchlet Creation", "Branchlet Count", "number", ParamValue::Int(b.branchlet_count as i64), Some([0.0, 40.0]), None);
                push("branchlet_creation.branchlet_sides", "Branchlet Creation", "Branchlet Sides", "number", ParamValue::Int(b.branchlet_sides as i64), Some([3.0, 16.0]), None);
                push("branchlet_creation.branchlet_segments", "Branchlet Creation", "Branchlet Segments", "number", ParamValue::Int(b.branchlet_segments as i64), Some([1.0, 24.0]), None);
                push("branch_shape.length", "Branch Shape", "Branch Length", "number", ParamValue::Float(b.length as f64), Some([1.0, 200.0]), None);
                push("branch_shape.radius", "Branch Shape", "Branch Radius", "number", ParamValue::Float(b.radius as f64), Some([1.0, 200.0]), None);
                push("branch_shape.radius_inherit", "Branch Shape", "Branch Radius Inherit", "bool", ParamValue::Bool(b.radius_inherit), None, None);
                push("branch_shape.length_inherit", "Branch Shape", "Branch Length Inherit", "bool", ParamValue::Bool(b.length_inherit), None, None);
                push("branch_distortion.crinkliness", "Branch Distortion", "Branch Crinkliness", "number", ParamValue::Float(b.crinkliness as f64), Some([0.0, 100.0]), None);
                push("branch_distortion.bend_min", "Branch Distortion", "Bend Min", "number", ParamValue::Float(b.bend_min as f64), Some([-90.0, 90.0]), None);
                push("branch_distortion.bend_max", "Branch Distortion", "Bend Max", "number", ParamValue::Float(b.bend_max as f64), Some([-90.0, 90.0]), None);
                push("branch_distortion.turn_min", "Branch Distortion", "Turn Min", "number", ParamValue::Float(b.turn_min as f64), Some([-90.0, 90.0]), None);
                push("branch_distortion.turn_max", "Branch Distortion", "Turn Max", "number", ParamValue::Float(b.turn_max as f64), Some([-90.0, 90.0]), None);
                push("branch_forces.gravity", "Branch Forces", "Branch Gravity", "number", ParamValue::Float(b.gravity as f64), Some([-100.0, 100.0]), None);
                push("branch_forces.seek_sun", "Branch Forces", "Branch Seek Sun", "number", ParamValue::Float(b.seek_sun as f64), Some([-100.0, 100.0]), None);
                push("branch_forces.wind_strength", "Branch Forces", "Branch Wind Strength", "number", ParamValue::Float(b.wind_strength as f64), Some([0.0, 100.0]), None);
                push("branch_position.attachment", "Branch Position", "Branch Attachment", "enum", ParamValue::Text(b.attachment.as_str().into()), None, Some(AttachmentTarget::ALL.to_vec()));
                push("branch_position.attachment_layer", "Branch Position", "Attachment Layer", "number", ParamValue::Int(b.attachment_layer as i64), Some([0.0, 16.0]), None);
                push("branch_position.position_mode", "Branch Position", "Branch Position Mode", "enum", ParamValue::Text(b.position_mode.as_str().into()), None, Some(PositionMode::ALL.to_vec()));
                push("branch_position.position_min", "Branch Position", "Position Min", "number", ParamValue::Float(b.position_min as f64), Some([0.0, 100.0]), None);
                push("branch_position.position_max", "Branch Position", "Position Max", "number", ParamValue::Float(b.position_max as f64), Some([0.0, 100.0]), None);
                push("branch_orientation.up_vector", "Branch Orientation", "Branch Up Vector", "number", ParamValue::Float(b.up_vector as f64), Some([-100.0, 100.0]), None);
                push("branch_pitch.pitch", "Branch Pitch", "Branch Pitch", "number", ParamValue::Float(b.pitch as f64), Some([0.0, 180.0]), None);
                push("branch_yaw.yaw", "Branch Yaw", "Branch Yaw", "number", ParamValue::Float(b.yaw as f64), Some([-360.0, 360.0]), None);
                push("branch_yaw.yaw_increment", "Branch Yaw", "Yaw Increment", "number", ParamValue::Float(b.yaw_increment as f64), Some([-360.0, 360.0]), None);
                push("branch_roll.roll", "Branch Roll", "Branch Roll", "number", ParamValue::Float(b.roll as f64), Some([-180.0, 180.0]), None);
                push("branch_split.split_count", "Branch Split", "Split Count", "number", ParamValue::Int(b.split_count as i64), Some([0.0, 4.0]), None);
                push("branch_split.split_angle", "Branch Split", "Split Angle", "number", ParamValue::Float(b.split_angle as f64), Some([0.0, 90.0]), None);
            }
            TabKind::Leaf => {
                let idx = gen_idx.unwrap_or(self.selected_leaf);
                let l = self.leaves.get(idx).ok_or_else(|| format!("Leaf index {idx} out of range"))?;
                let mut push = |key, group, label, kind, value, range, options| {
                    items.push(ParamDescriptor { key, group, label, kind, value, range, options });
                };
                push("leaf_creation.count", "Leaf Creation", "Leaf Count", "number", ParamValue::Int(l.count as i64), Some([0.0, 4000.0]), None);
                push("leaf_creation.sides", "Leaf Creation", "Leaf Sides", "number", ParamValue::Int(l.sides as i64), Some([1.0, 8.0]), None);
                push("leaf_creation.segments", "Leaf Creation", "Leaf Segments", "number", ParamValue::Int(l.segments as i64), Some([1.0, 12.0]), None);
                push("leaf_creation.back_faces", "Leaf Creation", "Leaf Back Faces", "enum", ParamValue::Text(l.back_faces.as_str().into()), None, Some(BackFaceMode::ALL.to_vec()));
                push("leaf_creation.diamond", "Leaf Creation", "Leaf Diamond", "bool", ParamValue::Bool(l.diamond), None, None);
                push("leaf_creation.poly_quad", "Leaf Creation", "Leaf Poly Quad", "bool", ParamValue::Bool(l.poly_quad), None, None);
                push("leaf_creation.cone", "Leaf Creation", "Leaf Cone", "bool", ParamValue::Bool(l.cone), None, None);
                push("leaf_creation.seed", "Leaf Creation", "Leaf Seed", "number", ParamValue::Int(l.seed as i64), Some([0.0, 99999.0]), None);
                push("leaf_texture.alpha_test", "Leaf Texture", "Alpha Test", "bool", ParamValue::Bool(l.alpha_test), None, None);
                push("leaf_texture.rotate_45", "Leaf Texture", "Texture Rotate 45", "bool", ParamValue::Bool(l.rotate_45), None, None);
                push("leaf_texture.flip_h", "Leaf Texture", "Texture Flip Horizontal", "bool", ParamValue::Bool(l.flip_h), None, None);
                push("leaf_texture.flip_v", "Leaf Texture", "Texture Flip Vertical", "bool", ParamValue::Bool(l.flip_v), None, None);
                push("leaf_shading.smoothing_orientation", "Leaf Shading", "Leaf Smoothing Orientation", "enum", ParamValue::Text(l.smoothing_orientation.as_str().into()), None, Some(SmoothingOrientation::ALL.to_vec()));
                push("leaf_shading.smoothing", "Leaf Shading", "Leaf Smoothing", "number", ParamValue::Float(l.smoothing as f64), Some([0.0, 100.0]), None);
                push("leaf_shading.color_set", "Leaf Shading", "Color Set", "string", ParamValue::Text(l.color_set_name.clone()), None, None);
                push("leaf_shape.length", "Leaf Shape", "Leaf Length", "number", ParamValue::Float(l.length as f64), Some([1.0, 200.0]), None);
                push("leaf_shape.width", "Leaf Shape", "Leaf Width", "number", ParamValue::Float(l.width as f64), Some([1.0, 200.0]), None);
                push("leaf_shape.noise", "Leaf Shape", "Leaf Noise", "number", ParamValue::Float(l.noise as f64), Some([0.0, 100.0]), None);
                push("leaf_distortion.bend", "Leaf Distortion", "Leaf Bend", "number", ParamValue::Float(l.bend as f64), Some([-90.0, 90.0]), None);
                push("leaf_distortion.fold", "Leaf Distortion", "Leaf Fold", "number", ParamValue::Float(l.fold as f64), Some([-90.0, 90.0]), None);
                push("leaf_forces.gravity", "Leaf Forces", "Leaf Gravity", "number", ParamValue::Float(l.gravity as f64), Some([-100.0, 100.0]), None);
                push("leaf_forces.seek_sun", "Leaf Forces", "Leaf Seek Sun", "number", ParamValue::Float(l.seek_sun as f64), Some([-100.0, 100.0]), None);
                push("leaf_forces.wind_strength", "Leaf Forces", "Leaf Wind Strength", "number", ParamValue::Float(l.wind_strength as f64), Some([0.0, 100.0]), None);
                push("leaf_forces.flutter_strength", "Leaf Forces", "Leaf Flutter Strength", "number", ParamValue::Float(l.flutter_strength as f64), Some([0.0, 100.0]), None);
                push("leaf_position.attachment", "Leaf Position", "Leaf Attachment", "enum", ParamValue::Text(l.attachment.as_str().into()), None, Some(AttachmentTarget::ALL.to_vec()));
                push("leaf_position.attachment_layer", "Leaf Position", "Attachment Layer", "number", ParamValue::Int(l.attachment_layer as i64), Some([0.0, 16.0]), None);
                push("leaf_position.position_min", "Leaf Position", "Position Min", "number", ParamValue::Float(l.position_min as f64), Some([0.0, 100.0]), None);
                push("leaf_position.position_max", "Leaf Position", "Position Max", "number", ParamValue::Float(l.position_max as f64), Some([0.0, 100.0]), None);
                push("leaf_orientation.up_vector", "Leaf Orientation", "Leaf Up Vector", "number", ParamValue::Float(l.up_vector as f64), Some([-100.0, 100.0]), None);
                push("leaf_orientation.pitch", "Leaf Pitch", "Leaf Pitch", "number", ParamValue::Float(l.pitch as f64), Some([-180.0, 180.0]), None);
                push("leaf_orientation.yaw", "Leaf Yaw", "Leaf Yaw", "number", ParamValue::Float(l.yaw as f64), Some([-180.0, 180.0]), None);
                push("leaf_orientation.roll", "Leaf Roll", "Leaf Roll", "number", ParamValue::Float(l.roll as f64), Some([-180.0, 180.0]), None);
                push("flower.flower_style", "3D Flower Corolla", "Flower Style", "enum", ParamValue::Text(l.flower_style.as_str().into()), None, Some(FlowerStyle::ALL.to_vec()));
                push("flower.flower_petals", "3D Flower Corolla", "Flower Petals", "number", ParamValue::Int(l.flower_petals as i64), Some([3.0, 18.0]), None);
            }
            TabKind::Vine => {
                let idx = gen_idx.unwrap_or(self.selected_vine);
                let v = self.vines.get(idx).ok_or_else(|| format!("Vine index {idx} out of range (add a vine/ivy/liana generator first)"))?;
                let mut push = |key, group, label, kind, value, range, options| {
                    items.push(ParamDescriptor { key, group, label, kind, value, range, options });
                };
                push("vine.mode", "Vine Growth", "Vine Mode", "enum", ParamValue::Text(v.mode.as_str().into()), None, Some(VineMode::ALL.to_vec()));
                push("vine.count", "Vine Growth", "Strand Count", "number", ParamValue::Int(v.count as i64), Some([0.0, 80.0]), None);
                push("vine.segments", "Vine Growth", "Segments", "number", ParamValue::Int(v.segments as i64), Some([4.0, 64.0]), None);
                push("vine.length_m", "Vine Growth", "Length (m)", "number", ParamValue::Float(v.length_m as f64), Some([0.2, 12.0]), None);
                push("vine.radius_mm", "Vine Growth", "Stem Radius (mm)", "number", ParamValue::Float(v.radius_mm as f64), Some([2.0, 60.0]), None);
                push("vine.helix_turns", "Vine Growth", "Helix Turns", "number", ParamValue::Float(v.helix_turns as f64), Some([0.0, 8.0]), None);
                push("vine.sag", "Vine Growth", "Sag / Gravity", "number", ParamValue::Float(v.sag as f64), Some([0.0, 1.5]), None);
                push("vine.crinkliness", "Vine Growth", "Crinkliness", "number", ParamValue::Float(v.crinkliness as f64), Some([0.0, 60.0]), None);
                push("vine.leaves_per_vine", "Vine Foliage", "Leaves per Strand", "number", ParamValue::Int(v.leaves_per_vine as i64), Some([0.0, 80.0]), None);
                push("vine.leaf_size_m", "Vine Foliage", "Leaf Size (m)", "number", ParamValue::Float(v.leaf_size_m as f64), Some([0.04, 1.0]), None);
                push("vine.flowers_per_vine", "Vine Foliage", "Flowers per Strand", "number", ParamValue::Int(v.flowers_per_vine as i64), Some([0.0, 40.0]), None);
                push("vine.flower_size_m", "Vine Foliage", "Flower Size (m)", "number", ParamValue::Float(v.flower_size_m as f64), Some([0.04, 0.8]), None);
                push("vine.flower_style", "Vine Foliage", "Flower Style", "enum", ParamValue::Text(v.flower_style.as_str().into()), None, Some(FlowerStyle::ALL.to_vec()));
            }
            TabKind::Mesh => {
                let idx = gen_idx.unwrap_or(self.selected_mesh);
                let m = self.meshes.get(idx).ok_or_else(|| format!("Mesh index {idx} out of range"))?;
                let mut push = |key, group, label, kind, value, range, options| {
                    items.push(ParamDescriptor { key, group, label, kind, value, range, options });
                };
                push("mesh_creation.count", "Mesh Creation", "Mesh Count", "number", ParamValue::Int(m.count as i64), Some([0.0, 500.0]), None);
                push("mesh_creation.seed", "Mesh Creation", "Mesh Seed", "number", ParamValue::Int(m.seed as i64), Some([0.0, 99999.0]), None);
                push("mesh_creation.primitive", "Mesh Creation", "Mesh Type", "enum", ParamValue::Text(m.primitive.as_str().into()), None, Some(PrimitiveType::ALL.to_vec()));
                push("mesh_creation.primitive_sides", "Mesh Creation", "Sides", "number", ParamValue::Int(m.primitive_sides as i64), Some([3.0, 32.0]), None);
                push("mesh_creation.primitive_segments", "Mesh Creation", "Segments", "number", ParamValue::Int(m.primitive_segments as i64), Some([2.0, 32.0]), None);
                push("mesh_shape.scale", "Mesh Shape", "Mesh Scale", "number", ParamValue::Float(m.scale as f64), Some([1.0, 200.0]), None);
                push("mesh_shape.size_x", "Mesh Shape", "Mesh Size X", "number", ParamValue::Float(m.size_xyz[0] as f64), Some([1.0, 200.0]), None);
                push("mesh_shape.size_y", "Mesh Shape", "Mesh Size Y", "number", ParamValue::Float(m.size_xyz[1] as f64), Some([1.0, 200.0]), None);
                push("mesh_shape.size_z", "Mesh Shape", "Mesh Size Z", "number", ParamValue::Float(m.size_xyz[2] as f64), Some([1.0, 200.0]), None);
                push("mesh_position.attachment", "Mesh Position", "Mesh Attachment", "enum", ParamValue::Text(m.attachment.as_str().into()), None, Some(AttachmentTarget::ALL.to_vec()));
                push("mesh_position.attachment_layer", "Mesh Position", "Attachment Layer", "number", ParamValue::Int(m.attachment_layer as i64), Some([0.0, 16.0]), None);
                push("mesh_position.position_min", "Mesh Position", "Position Min", "number", ParamValue::Float(m.position_min as f64), Some([0.0, 100.0]), None);
                push("mesh_position.position_max", "Mesh Position", "Position Max", "number", ParamValue::Float(m.position_max as f64), Some([0.0, 100.0]), None);
                push("mesh_orientation.pitch", "Mesh Pitch", "Mesh Pitch", "number", ParamValue::Float(m.pitch as f64), Some([-180.0, 180.0]), None);
                push("mesh_orientation.yaw", "Mesh Yaw", "Mesh Yaw", "number", ParamValue::Float(m.yaw as f64), Some([-180.0, 180.0]), None);
                push("mesh_orientation.roll", "Mesh Roll", "Mesh Roll", "number", ParamValue::Float(m.roll as f64), Some([-180.0, 180.0]), None);
            }
        }

        let mut grouped: BTreeMap<String, Vec<ParamDescriptor>> = BTreeMap::new();
        for it in items {
            grouped.entry(it.group.to_string()).or_default().push(it);
        }
        Ok(grouped)
    }

    /// O(1) direct dispatch parameter setter (< 5 microseconds!).
    pub fn set_parameter(
        &mut self,
        tab: TabKind,
        gen_idx: Option<usize>,
        key: &str,
        val: &ParamValue,
    ) -> Result<(), String> {
        let nk = norm_key(key);
        match tab {
            TabKind::Tree => {
                let g = &mut self.general;
                let j = &mut self.joints;
                match nk.as_str() {
                    "trunk" | "show_trunk" => g.show_trunk = val.as_bool()?,
                    "branches" | "show_branches" => g.show_branches = val.as_bool()?,
                    "branchlets" | "show_branchlets" => g.show_branchlets = val.as_bool()?,
                    "stumps" | "show_stumps" => g.show_stumps = val.as_bool()?,
                    "leaves" | "show_leaves" => g.show_leaves = val.as_bool()?,
                    "vines" | "show_vines" => g.show_vines = val.as_bool()?,
                    "meshes" | "show_meshes" => g.show_meshes = val.as_bool()?,
                    "invert_break" => g.invert_break = val.as_bool()?,
                    "auto_generate" => g.auto_generate = val.as_bool()?,
                    "seed" => g.seed = val.as_u32()?,
                    "material_mode" => g.material_mode = MaterialMode::parse(&val.as_str())?,
                    "global_tree_scale" | "scale" => g.global_tree_scale = val.as_f32()?.clamp(1.0, 5000.0),
                    "target_height_m" | "height_m" => {
                        // Convenience exact-meter setter! Computes global_tree_scale from trunk 0 length.
                        let target_cm = val.as_f32()?.clamp(0.05, 100.0) * 100.0;
                        let base_len = self.trunks.first().map(|t| t.length.max(1.0)).unwrap_or(100.0);
                        g.global_tree_scale = target_cm * (100.0 / base_len);
                    }
                    "tree_poly_reduction" => g.tree_poly_reduction = val.as_f32()?.clamp(5.0, 100.0),
                    "leaf_poly_reduction" => g.leaf_poly_reduction = val.as_f32()?.clamp(5.0, 100.0),
                    "position_x" => g.position_offset[0] = val.as_f32()?,
                    "position_y" => g.position_offset[1] = val.as_f32()?,
                    "position_z" => g.position_offset[2] = val.as_f32()?,
                    "rotation_x" => g.rotation_deg[0] = val.as_f32()?,
                    "rotation_y" => g.rotation_deg[1] = val.as_f32()?,
                    "rotation_z" => g.rotation_deg[2] = val.as_f32()?,
                    "scale_x" => g.scale_xyz[0] = val.as_f32()?.clamp(1.0, 1000.0),
                    "scale_y" => g.scale_xyz[1] = val.as_f32()?.clamp(1.0, 1000.0),
                    "scale_z" => g.scale_xyz[2] = val.as_f32()?.clamp(1.0, 1000.0),
                    "edit_joints" => j.edit_joints = val.as_bool()?,
                    "break_joint" => j.break_joint = val.as_bool()?,
                    "length" => j.length = val.as_f32()?.clamp(1.0, 500.0),
                    "radius_width" => j.radius_width = val.as_f32()?.clamp(1.0, 500.0),
                    "pitch" => j.pitch = val.as_f32()?,
                    "yaw" => j.yaw = val.as_f32()?,
                    "roll" => j.roll = val.as_f32()?,
                    "age" => self.macro_env.age = val.as_f32()?.clamp(0.0, 1.0),
                    "season" => self.macro_env.season = val.as_f32()?.clamp(0.0, 1.0),
                    "snow_amount" | "snow" => self.macro_env.snow_amount = val.as_f32()?.clamp(0.0, 1.0),
                    "leaf_normal_transfer" | "normal_transfer" => self.macro_env.leaf_normal_transfer = val.as_f32()?.clamp(0.0, 1.0),
                    "collar_weld" => self.macro_env.collar_weld = val.as_f32()?.clamp(0.0, 1.0),
                    "space_colonization" | "enabled" => self.space_colonization.enabled = val.as_bool()?,
                    "envelope" | "crown_envelope" => self.space_colonization.envelope = CrownEnvelope::parse(&val.as_str())?,
                    _ => return Err(format!("Unknown tree parameter '{key}'")),
                }
            }
            TabKind::Trunk => {
                let idx = gen_idx.unwrap_or(self.selected_trunk);
                let t = self.trunks.get_mut(idx).ok_or_else(|| format!("Trunk index {idx} out of range"))?;
                match nk.as_str() {
                    "visible" => t.visible = val.as_bool()?,
                    "vertex_indexing" => t.vertex_indexing = val.as_bool()?,
                    "count" | "trunk_count" => t.count = val.as_u32()?.min(32),
                    "sides" | "trunk_sides" => t.sides = val.as_u32()?.clamp(3, 64),
                    "segments" | "trunk_segments" => t.segments = val.as_u32()?.clamp(1, 128),
                    "sides_reduction" | "trunk_sides_reduction" => t.sides_reduction = val.as_u32()?.min(32),
                    "tessellation" | "trunk_tessellation" => t.tessellation = val.as_u32()?.clamp(1, 16),
                    "end_segment" | "trunk_end_segment" => t.end_segment = EndCapMode::parse(&val.as_str())?,
                    "auto_mapping" => t.auto_mapping = val.as_bool()?,
                    "blend_from_top" => t.blend_from_top = val.as_bool()?,
                    "scale_u" => t.scale_u = val.as_f32()?.clamp(1.0, 2000.0),
                    "scale_v" => t.scale_v = val.as_f32()?.clamp(1.0, 2000.0),
                    "scroll_u" => t.scroll_u = val.as_f32()?,
                    "scroll_v" => t.scroll_v = val.as_f32()?,
                    "displacement_height" => t.displacement_height = val.as_f32()?,
                    "length_mode" => t.length_mode = DistributionMode::parse(&val.as_str())?,
                    "length" | "trunk_length" => t.length = val.as_f32()?.clamp(1.0, 1000.0),
                    "length_increment" => t.length_increment = val.as_f32()?,
                    "radius" | "trunk_radius" => t.radius = val.as_f32()?.clamp(0.5, 400.0),
                    "radius_noise" => t.radius_noise = val.as_f32()?.clamp(0.0, 100.0),
                    "amplitude" | "trunk_amplitude" => t.amplitude = val.as_f32()?,
                    "amplitude_freq" | "amplitude_frequency" => t.amplitude_freq = val.as_f32()?.max(0.01),
                    "bellow" | "trunk_bellow" => t.bellow = val.as_f32()?,
                    "bellow_freq" | "bellow_frequency" => t.bellow_freq = val.as_f32()?.max(0.01),
                    "flatten" | "trunk_flatten" => t.flatten = val.as_f32()?.clamp(0.0, 100.0),
                    "crinkliness_x" | "trunk_crinkliness_x" => t.crinkliness_x = val.as_f32()?,
                    "crinkliness_z" | "trunk_crinkliness_z" => t.crinkliness_z = val.as_f32()?,
                    "crinkliness" | "trunk_crinkliness" => t.crinkliness = val.as_f32()?,
                    "crinkliness_freq" | "crinkliness_frequency" => t.crinkliness_freq = val.as_f32()?.max(0.01),
                    "bend_min" => t.bend_min = val.as_f32()?,
                    "bend_max" => t.bend_max = val.as_f32()?,
                    "turn_min" => t.turn_min = val.as_f32()?,
                    "turn_max" => t.turn_max = val.as_f32()?,
                    "twist_min" => t.twist_min = val.as_f32()?,
                    "twist_max" => t.twist_max = val.as_f32()?,
                    "gravity" | "trunk_gravity" => t.gravity = val.as_f32()?,
                    "seek_sun" | "trunk_seek_sun" => t.seek_sun = val.as_f32()?,
                    "base_flare" | "trunk_base" => t.base_flare = val.as_f32()?.clamp(0.0, 200.0),
                    "flare_sides" | "trunk_flare_sides" => t.flare_sides = val.as_u32()?.min(24),
                    "flare_radius" => t.flare_radius = val.as_f32()?.clamp(0.0, 300.0),
                    "flare_amplitude" => t.flare_amplitude = val.as_f32()?.clamp(0.0, 200.0),
                    "flare_amplitude_freq" | "flare_amplitude_frequency" => t.flare_amplitude_freq = val.as_f32()?.max(0.1),
                    "offset_x" | "trunk_offset_x" => t.offset[0] = val.as_f32()?,
                    "offset_y" | "trunk_offset_y" => t.offset[1] = val.as_f32()?,
                    "offset_z" | "trunk_offset_z" => t.offset[2] = val.as_f32()?,
                    "position_randomize" => t.position_randomize = val.as_f32()?.clamp(0.0, 200.0),
                    "split_count" => t.split_count = val.as_u32()?.min(8),
                    "split_min" => t.split_min = val.as_f32()?.clamp(5.0, 95.0),
                    "split_max" => t.split_max = val.as_f32()?.clamp(5.0, 95.0),
                    "split_angle" => t.split_angle = val.as_f32()?,
                    "split_radius" => t.split_radius = val.as_f32()?.clamp(10.0, 100.0),
                    "sine" | "trunk_sine" => t.sine = val.as_f32()?,
                    "sine_freq" | "sine_frequency" => t.sine_freq = val.as_f32()?.max(0.01),
                    "cosine" | "trunk_cosine" => t.cosine = val.as_f32()?,
                    "cosine_freq" | "cosine_frequency" => t.cosine_freq = val.as_f32()?.max(0.01),
                    _ => return Err(format!("Unknown trunk parameter '{key}'")),
                }
            }
            TabKind::Branch => {
                let idx = gen_idx.unwrap_or(self.selected_branch);
                let b = self.branches.get_mut(idx).ok_or_else(|| format!("Branch index {idx} out of range"))?;
                match nk.as_str() {
                    "visible" => b.visible = val.as_bool()?,
                    "lock_branch" => b.lock_branch = val.as_bool()?,
                    "count" | "branch_count" => b.count = val.as_u32()?.min(500),
                    "sides" | "branch_sides" => b.sides = val.as_u32()?.clamp(3, 32),
                    "segments" | "branch_segments" => b.segments = val.as_u32()?.clamp(1, 64),
                    "sides_reduction" | "branch_sides_reduction" => b.sides_reduction = val.as_u32()?.min(16),
                    "poly_reduction" | "branch_poly_reduction" => b.poly_reduction = val.as_f32()?.clamp(0.0, 100.0),
                    "end_segment" | "branch_end_segment" => b.end_segment = EndCapMode::parse(&val.as_str())?,
                    "branchlet_count" => b.branchlet_count = val.as_u32()?.min(100),
                    "branchlet_sides" => b.branchlet_sides = val.as_u32()?.clamp(3, 24),
                    "branchlet_segments" => b.branchlet_segments = val.as_u32()?.clamp(1, 32),
                    "branchlet_length_scale" => b.branchlet_length_scale = val.as_f32()?.clamp(5.0, 200.0),
                    "branchlet_radius_scale" => b.branchlet_radius_scale = val.as_f32()?.clamp(5.0, 200.0),
                    "branchlet_pitch" => b.branchlet_pitch = val.as_f32()?,
                    "scale_u" => b.scale_u = val.as_f32()?.clamp(1.0, 2000.0),
                    "scale_v" => b.scale_v = val.as_f32()?.clamp(1.0, 2000.0),
                    "length_inherit" | "branch_length_inherit" => b.length_inherit = val.as_bool()?,
                    "length_mode" | "branch_length_mode" => b.length_mode = DistributionMode::parse(&val.as_str())?,
                    "length" | "branch_length" => b.length = val.as_f32()?.clamp(1.0, 500.0),
                    "length_increment" => b.length_increment = val.as_f32()?,
                    "radius_inherit" | "branch_radius_inherit" => b.radius_inherit = val.as_bool()?,
                    "radius" | "branch_radius" => b.radius = val.as_f32()?.clamp(1.0, 300.0),
                    "radius_noise" => b.radius_noise = val.as_f32()?.clamp(0.0, 100.0),
                    "amplitude" | "branch_amplitude" => b.amplitude = val.as_f32()?,
                    "bellow" | "branch_bellow" => b.bellow = val.as_f32()?,
                    "flatten" => b.flatten = val.as_f32()?.clamp(0.0, 100.0),
                    "crinkliness" | "branch_crinkliness" => b.crinkliness = val.as_f32()?,
                    "bend_min" => b.bend_min = val.as_f32()?,
                    "bend_max" => b.bend_max = val.as_f32()?,
                    "turn_min" => b.turn_min = val.as_f32()?,
                    "turn_max" => b.turn_max = val.as_f32()?,
                    "gravity" | "branch_gravity" => b.gravity = val.as_f32()?,
                    "seek_sun" | "branch_seek_sun" => b.seek_sun = val.as_f32()?,
                    "wind_strength" | "branch_wind_strength" => b.wind_strength = val.as_f32()?.clamp(0.0, 100.0),
                    "flare_weld" | "branch_flare_weld" => b.flare_weld = val.as_bool()?,
                    "flare_radius" | "branch_flare_radius" => b.flare_radius = val.as_f32()?.clamp(0.0, 200.0),
                    "attachment" | "branch_attachment" => b.attachment = AttachmentTarget::parse(&val.as_str())?,
                    "attachment_layer" => b.attachment_layer = val.as_u32()? as usize,
                    "position_mode" | "branch_position_mode" => b.position_mode = PositionMode::parse(&val.as_str())?,
                    "position_min" => b.position_min = val.as_f32()?.clamp(0.0, 100.0),
                    "position_max" => b.position_max = val.as_f32()?.clamp(0.0, 100.0),
                    "step_position" | "branch_step_position" => b.step_position = val.as_f32()?.clamp(1.0, 100.0),
                    "attachment_offset" | "branch_attachment_offset" => b.attachment_offset = val.as_f32()?,
                    "up_vector" | "branch_up_vector" => b.up_vector = val.as_f32()?,
                    "pitch" | "branch_pitch" => b.pitch = val.as_f32()?,
                    "pitch_increment" => b.pitch_increment = val.as_f32()?,
                    "yaw" | "branch_yaw" => b.yaw = val.as_f32()?,
                    "yaw_increment" => b.yaw_increment = val.as_f32()?,
                    "roll" | "branch_roll" => b.roll = val.as_f32()?,
                    "roll_increment" => b.roll_increment = val.as_f32()?,
                    "split_count" => b.split_count = val.as_u32()?.min(6),
                    "split_min" => b.split_min = val.as_f32()?.clamp(5.0, 95.0),
                    "split_max" => b.split_max = val.as_f32()?.clamp(5.0, 95.0),
                    "split_angle" => b.split_angle = val.as_f32()?,
                    "split_length" => b.split_length = val.as_f32()?.clamp(10.0, 150.0),
                    "split_radius" => b.split_radius = val.as_f32()?.clamp(10.0, 100.0),
                    "sine" | "branch_sine" => b.sine = val.as_f32()?,
                    "cosine" | "branch_cosine" => b.cosine = val.as_f32()?,
                    _ => return Err(format!("Unknown branch parameter '{key}'")),
                }
            }
            TabKind::Leaf => {
                let idx = gen_idx.unwrap_or(self.selected_leaf);
                let l = self.leaves.get_mut(idx).ok_or_else(|| format!("Leaf index {idx} out of range"))?;
                match nk.as_str() {
                    "visible" => l.visible = val.as_bool()?,
                    "diamond" | "leaf_diamond" => l.diamond = val.as_bool()?,
                    "poly_quad" | "leaf_poly_quad" => l.poly_quad = val.as_bool()?,
                    "cone" | "leaf_cone" => l.cone = val.as_bool()?,
                    "seed" | "leaf_seed" => l.seed = val.as_u32()?,
                    "back_faces" | "leaf_back_faces" => l.back_faces = BackFaceMode::parse(&val.as_str())?,
                    "count" | "leaf_count" => l.count = val.as_u32()?.min(10000),
                    "sides" | "leaf_sides" => l.sides = val.as_u32()?.clamp(1, 12),
                    "segments" | "leaf_segments" => l.segments = val.as_u32()?.clamp(1, 16),
                    "prune_overlap" => l.prune_overlap = val.as_f32()?.clamp(0.0, 100.0),
                    "alpha_test" => l.alpha_test = val.as_bool()?,
                    "rotate_45" | "texture_rotate_45" => l.rotate_45 = val.as_bool()?,
                    "vertical_wrap" => l.vertical_wrap = val.as_bool()?,
                    "flip_h" | "texture_flip_horizontal" => l.flip_h = val.as_bool()?,
                    "flip_v" | "texture_flip_vertical" => l.flip_v = val.as_bool()?,
                    "frames_x" | "texture_frames_x" => l.frames_x = val.as_u32()?.clamp(1, 16),
                    "frames_y" | "texture_frames_y" => l.frames_y = val.as_u32()?.clamp(1, 16),
                    "draw_vertex_normals" => l.draw_vertex_normals = val.as_bool()?,
                    "smoothing_orientation" | "leaf_smoothing_orientation" => l.smoothing_orientation = SmoothingOrientation::parse(&val.as_str())?,
                    "smoothing" | "leaf_smoothing" => l.smoothing = val.as_f32()?.clamp(0.0, 100.0),
                    "color_set" => l.color_set_name = val.as_str(),
                    "length_inherit" | "leaf_length_inherit" => l.length_inherit = val.as_bool()?,
                    "length" | "leaf_length" => l.length = val.as_f32()?.clamp(1.0, 300.0),
                    "width_inherit" | "leaf_width_inherit" => l.width_inherit = val.as_bool()?,
                    "width" | "leaf_width" => l.width = val.as_f32()?.clamp(1.0, 300.0),
                    "noise" | "leaf_noise" => l.noise = val.as_f32()?.clamp(0.0, 100.0),
                    "crinkliness" | "leaf_crinkliness" => l.crinkliness = val.as_f32()?,
                    "bend" | "leaf_bend" => l.bend = val.as_f32()?,
                    "fold" | "leaf_fold" => l.fold = val.as_f32()?,
                    "side_tapered" => l.side_tapered = val.as_bool()?,
                    "gravity" | "leaf_gravity" => l.gravity = val.as_f32()?,
                    "seek_sun" | "leaf_seek_sun" => l.seek_sun = val.as_f32()?,
                    "wind_strength" | "leaf_wind_strength" => l.wind_strength = val.as_f32()?.clamp(0.0, 100.0),
                    "flutter_strength" | "leaf_flutter_strength" => l.flutter_strength = val.as_f32()?.clamp(0.0, 100.0),
                    "attachment" | "leaf_attachment" => l.attachment = AttachmentTarget::parse(&val.as_str())?,
                    "attachment_layer" => l.attachment_layer = val.as_u32()? as usize,
                    "position_mode" | "leaf_position_mode" => l.position_mode = PositionMode::parse(&val.as_str())?,
                    "position_min" => l.position_min = val.as_f32()?.clamp(0.0, 100.0),
                    "position_max" => l.position_max = val.as_f32()?.clamp(0.0, 100.0),
                    "attachment_offset" | "leaf_attachment_offset" => l.attachment_offset = val.as_f32()?,
                    "up_vector" | "leaf_up_vector" => l.up_vector = val.as_f32()?,
                    "pivot" | "leaf_pivot" => l.pivot = val.as_f32()?,
                    "pitch" | "leaf_pitch" => l.pitch = val.as_f32()?,
                    "pitch_variance" => l.pitch_variance = val.as_f32()?,
                    "yaw" | "leaf_yaw" => l.yaw = val.as_f32()?,
                    "yaw_variance" => l.yaw_variance = val.as_f32()?,
                    "roll" | "leaf_roll" => l.roll = val.as_f32()?,
                    "roll_variance" => l.roll_variance = val.as_f32()?,
                    "flower_style" => l.flower_style = FlowerStyle::parse(&val.as_str())?,
                    "flower_petals" | "petals" => l.flower_petals = val.as_u32()?.clamp(3, 18),
                    _ => return Err(format!("Unknown leaf parameter '{key}'")),
                }
            }
            TabKind::Vine => {
                let idx = gen_idx.unwrap_or(self.selected_vine);
                let v = self.vines.get_mut(idx).ok_or_else(|| format!("Vine index {idx} out of range"))?;
                match nk.as_str() {
                    "visible" => v.visible = val.as_bool()?,
                    "mode" | "vine_mode" => v.mode = VineMode::parse(&val.as_str())?,
                    "seed" => v.seed = val.as_u32()?,
                    "count" | "vine_count" => v.count = val.as_u32()?.min(120),
                    "segments" => v.segments = val.as_u32()?.clamp(4, 80),
                    "sides" => v.sides = val.as_u32()?.clamp(3, 16),
                    "length" | "length_m" => v.length_m = val.as_f32()?.clamp(0.15, 20.0),
                    "radius" | "radius_mm" => v.radius_mm = val.as_f32()?.clamp(1.5, 80.0),
                    "helix_turns" | "turns" => v.helix_turns = val.as_f32()?.clamp(0.0, 12.0),
                    "hug_offset_mm" => v.hug_offset_mm = val.as_f32()?.clamp(0.0, 200.0),
                    "sag" | "gravity" => v.sag = val.as_f32()?.clamp(0.0, 2.0),
                    "arch_height_m" | "arch_height" => v.arch_height_m = val.as_f32()?.clamp(0.0, 4.0),
                    "crinkliness" => v.crinkliness = val.as_f32()?.clamp(0.0, 80.0),
                    "start_pct" => v.start_pct = val.as_f32()?.clamp(0.0, 100.0),
                    "end_pct" => v.end_pct = val.as_f32()?.clamp(0.0, 100.0),
                    "leaves_per_vine" | "leaf_count" => v.leaves_per_vine = val.as_u32()?.min(120),
                    "leaf_size" | "leaf_size_m" => v.leaf_size_m = val.as_f32()?.clamp(0.02, 1.5),
                    "flowers_per_vine" | "flower_count" => v.flowers_per_vine = val.as_u32()?.min(60),
                    "flower_size" | "flower_size_m" => v.flower_size_m = val.as_f32()?.clamp(0.02, 1.2),
                    "flower_style" => v.flower_style = FlowerStyle::parse(&val.as_str())?,
                    "wind_strength" => v.wind_strength = val.as_f32()?.clamp(0.0, 100.0),
                    _ => return Err(format!("Unknown vine parameter '{key}'")),
                }
            }
            TabKind::Mesh => {
                let idx = gen_idx.unwrap_or(self.selected_mesh);
                let m = self.meshes.get_mut(idx).ok_or_else(|| format!("Mesh index {idx} out of range"))?;
                match nk.as_str() {
                    "visible" => m.visible = val.as_bool()?,
                    "batching" | "mesh_batching" => m.batching = val.as_bool()?,
                    "seed" | "mesh_seed" => m.seed = val.as_u32()?,
                    "count" | "mesh_count" => m.count = val.as_u32()?.min(2000),
                    "primitive" | "mesh_type" => m.primitive = PrimitiveType::parse(&val.as_str())?,
                    "primitive_sides" | "sides" => m.primitive_sides = val.as_u32()?.clamp(3, 64),
                    "primitive_segments" | "segments" => m.primitive_segments = val.as_u32()?.clamp(2, 64),
                    "alpha_test" => m.alpha_test = val.as_bool()?,
                    "double_sided" => m.double_sided = val.as_bool()?,
                    "scale_inherit" | "mesh_scale_inherit" => m.scale_inherit = val.as_bool()?,
                    "scale" | "mesh_scale" => m.scale = val.as_f32()?.clamp(1.0, 500.0),
                    "size_x" | "mesh_size_x" => m.size_xyz[0] = val.as_f32()?.clamp(1.0, 500.0),
                    "size_y" | "mesh_size_y" => m.size_xyz[1] = val.as_f32()?.clamp(1.0, 500.0),
                    "size_z" | "mesh_size_z" => m.size_xyz[2] = val.as_f32()?.clamp(1.0, 500.0),
                    "wind_strength" | "mesh_wind_strength" => m.wind_strength = val.as_f32()?.clamp(0.0, 100.0),
                    "flutter_strength" | "mesh_flutter_strength" => m.flutter_strength = val.as_f32()?.clamp(0.0, 100.0),
                    "attachment" | "mesh_attachment" => m.attachment = AttachmentTarget::parse(&val.as_str())?,
                    "attachment_layer" => m.attachment_layer = val.as_u32()? as usize,
                    "position_mode" | "mesh_position_mode" => m.position_mode = PositionMode::parse(&val.as_str())?,
                    "position_min" => m.position_min = val.as_f32()?.clamp(0.0, 100.0),
                    "position_max" => m.position_max = val.as_f32()?.clamp(0.0, 100.0),
                    "pitch" | "mesh_pitch" => m.pitch = val.as_f32()?,
                    "yaw" | "mesh_yaw" => m.yaw = val.as_f32()?,
                    "roll" | "mesh_roll" => m.roll = val.as_f32()?,
                    _ => return Err(format!("Unknown mesh parameter '{key}'")),
                }
            }
        }
        Ok(())
    }

    pub fn set_curve(
        &mut self,
        tab: TabKind,
        gen_idx: Option<usize>,
        curve_name: &str,
        points: Vec<[f32; 2]>,
        invert: Option<bool>,
    ) -> Result<(), String> {
        let nk = norm_key(curve_name);
        let target: &mut Curve = match tab {
            TabKind::Trunk => {
                let idx = gen_idx.unwrap_or(self.selected_trunk);
                let t = self.trunks.get_mut(idx).ok_or_else(|| format!("Trunk index {idx} out of range"))?;
                match nk.as_str() {
                    "length" | "length_curve" | "length_curvature" => &mut t.length_curve,
                    "radius" | "radius_curve" | "radius_curvature" => &mut t.radius_curve,
                    "crinkliness" | "crinkliness_curve" | "crinkliness_curvature" => &mut t.crinkliness_curve,
                    "bend" | "bend_curve" | "bend_curvature" => &mut t.bend_curve,
                    "turn" | "turn_curve" | "turn_curvature" => &mut t.turn_curve,
                    "twist" | "twist_curve" | "twist_curvature" => &mut t.twist_curve,
                    "gravity" | "gravity_curve" | "gravity_curvature" => &mut t.gravity_curve,
                    "seek_sun" | "seek_sun_curve" | "seek_sun_curvature" => &mut t.seek_sun_curve,
                    "flare" | "flare_curve" | "flare_curvature" => &mut t.flare_curve,
                    _ => return Err(format!("Unknown trunk curve '{curve_name}'")),
                }
            }
            TabKind::Branch => {
                let idx = gen_idx.unwrap_or(self.selected_branch);
                let b = self.branches.get_mut(idx).ok_or_else(|| format!("Branch index {idx} out of range"))?;
                match nk.as_str() {
                    "distribution" | "distribution_curve" | "distribution_curvature" => &mut b.distribution_curve,
                    "length" | "length_curve" | "length_curvature" => &mut b.length_curve,
                    "radius" | "radius_curve" | "radius_curvature" => &mut b.radius_curve,
                    "crinkliness" | "crinkliness_curve" => &mut b.crinkliness_curve,
                    "bend" | "bend_curve" => &mut b.bend_curve,
                    "turn" | "turn_curve" => &mut b.turn_curve,
                    "gravity" | "gravity_curve" => &mut b.gravity_curve,
                    "seek_sun" | "seek_sun_curve" => &mut b.seek_sun_curve,
                    "position" | "position_curve" => &mut b.position_curve,
                    "up_vector" | "up_vector_curve" => &mut b.up_vector_curve,
                    "pitch" | "pitch_curve" | "pitch_curvature" => &mut b.pitch_curve,
                    "yaw" | "yaw_curve" | "yaw_curvature" => &mut b.yaw_curve,
                    _ => return Err(format!("Unknown branch curve '{curve_name}'")),
                }
            }
            TabKind::Leaf => {
                let idx = gen_idx.unwrap_or(self.selected_leaf);
                let l = self.leaves.get_mut(idx).ok_or_else(|| format!("Leaf index {idx} out of range"))?;
                match nk.as_str() {
                    "distribution" | "distribution_curve" => &mut l.distribution_curve,
                    "length" | "length_curve" => &mut l.length_curve,
                    "width" | "width_curve" => &mut l.width_curve,
                    "position" | "position_curve" => &mut l.position_curve,
                    _ => return Err(format!("Unknown leaf curve '{curve_name}'")),
                }
            }
            _ => return Err(format!("Tab '{}' has no curvature profiles", tab.as_str())),
        };
        if !points.is_empty() {
            target.set_points(points);
        }
        if let Some(inv) = invert {
            target.inverted = inv;
        }
        Ok(())
    }
}
