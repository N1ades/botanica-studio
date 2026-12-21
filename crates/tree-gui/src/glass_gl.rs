//! Hardware OpenGL 3.3 Core Apple Liquid Glass Optical Compositor + 3D Tree Scene Renderer.
//! Faithfully ports Quota Watch's `material.hlsl` (adapted from MasterKPG/rust-glass v0.4.0) to GLSL 3.30:
//!   - Pass 1: Ambient Quota Watch Liquid Glass aurora + live 3D hardware tree & grid into `scene_fbo`
//!   - Pass 2: 5-level 13-tap Jorge Jimenez Gaussian mipmap blur pyramid
//!   - Pass 3: Full-window optical Liquid Glass shader (continuous squircles n=2.83, capsules n=2.18,
//!             quarter-circle bevel refraction, 5-step Cauchy RGB spectral dispersion, 4-tap Cubic B-Spline
//!             bicubic blur, directional inner shadow + caustic glow, specular rim + prism sheen, pointer glow)
//!   - Pass 4: Live-framebuffer modal refraction pass (`glCopyTexSubImage2D` -> 5-level blur -> `GlassKind::Modal`)
//!             so the Appearance Studio modal refracts and prism-disperses the actual rendered dashboard behind it!

use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Arc, Mutex};

use glam::{Mat4, Vec3, Vec4};
use glow::HasContext;
use tree_core::mesh::{BoundingBox, TreeMesh, Vertex};
use tree_core::params::{LightingSettings, MaterialMode, ObstacleBox};
use tree_core::proc_tex;
use tree_core::render::CameraPreset;

use crate::theme::{u32_to_f32, ResolvedTheme};

const SHADOW_MAP_SIZE: i32 = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoBgStyle {
    Garden,
    Forest,
    Conservatory,
    Meadow,
    DarkStudio,
}

impl PhotoBgStyle {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "forest" | "woodland" | "moss" => Self::Forest,
            "conservatory" | "greenhouse" | "studio" | "bright" => Self::Conservatory,
            "meadow" | "field" | "sky" | "sunlit" => Self::Meadow,
            "dark" | "noir" | "macro" | "black" => Self::DarkStudio,
            _ => Self::Garden,
        }
    }

    pub fn for_species(name: &str) -> Self {
        let n = name.to_ascii_lowercase();
        if n.contains("agaric") || n.contains("mushroom") || n.contains("fern") || n.contains("spruce") || n.contains("pine") || n.contains("fir") || n.contains("cedar") || n.contains("redwood") || n.contains("moss") {
            Self::Forest
        } else if n.contains("monstera") || n.contains("orchid") || n.contains("echeveria") || n.contains("aloe") || n.contains("snake") || n.contains("calathea") || n.contains("philodendron") || n.contains("fiddle") || n.contains("peace_lily") || n.contains("pothos") || n.contains("zz_plant") || n.contains("jade") {
            Self::Conservatory
        } else if n.contains("sunflower") || n.contains("daffodil") || n.contains("poppy") || n.contains("wheat") || n.contains("grass") || n.contains("lavender") || n.contains("lupine") || n.contains("wildflower") || n.contains("cactus") || n.contains("agave") || n.contains("acacia") || n.contains("baobab") {
            Self::Meadow
        } else {
            Self::Garden
        }
    }

    pub fn as_id(self) -> i32 {
        match self {
            Self::Garden => 0,
            Self::Forest => 1,
            Self::Conservatory => 2,
            Self::Meadow => 3,
            Self::DarkStudio => 4,
        }
    }
}

struct PhotoFboTarget {
    sample_fbo: glow::Framebuffer,
    sample_color: glow::Texture,
    sample_depth: glow::Texture,
    accum_fbo: glow::Framebuffer,
    accum_color: glow::Texture,
    out_fbo: glow::Framebuffer,
    out_color: glow::Texture,
    out_size: i32,
}

pub const MAX_GLASS_ELEMENTS: usize = 64;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum GlassCorner {
    Squircle = 0,
    Capsule = 1,
    Circle = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum GlassKind {
    Card = 0,
    Sidebar = 1,
    ActiveBlob = 2,
    Capsule = 3,
    Button = 4,
    PrimaryBtn = 5,
    Segment = 6,
    Input = 7,
    Toggle = 8,
    Modal = 9,
    Loupe = 10,
}

#[derive(Clone, Copy, Debug)]
pub struct GlassElement {
    /// Logical top-left `(x, y, w, h)` in egui points.
    pub rect: [f32; 4],
    /// `(corner_radius, corner_kind, material_kind, z_layer)`.
    pub shape: [f32; 4],
    /// Normalized sRGB tint `(r, g, b, tint_strength)`.
    pub tint: [f32; 4],
    /// `(hover, pressed, active, bevel_scale)`.
    pub state: [f32; 4],
}

impl GlassElement {
    pub fn from_egui_rect(
        r: egui::Rect,
        radius: f32,
        corner: GlassCorner,
        kind: GlassKind,
        tint_rgb: [f32; 3],
        tint_strength: f32,
        hover: f32,
        pressed: f32,
        active: f32,
    ) -> Self {
        Self {
            rect: [r.left(), r.top(), r.width().max(1.0), r.height().max(1.0)],
            shape: [radius, corner as u8 as f32, kind as u8 as f32, 1.0],
            tint: [tint_rgb[0], tint_rgb[1], tint_rgb[2], tint_strength],
            state: [hover, pressed, active, 1.0],
        }
    }
}

#[derive(Clone, Debug)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 1.0, 0.0),
            distance: 4.0,
            yaw: 0.48,
            pitch: 0.22,
            fov_deg: 40.0,
        }
    }
}

impl OrbitCamera {
    pub fn frame_bbox(&mut self, bbox: BoundingBox, preset: CameraPreset) {
        if !bbox.is_valid() {
            *self = Self::default();
            return;
        }
        let c = bbox.center();
        let sz = bbox.size();
        let radius = (sz[0] * sz[0] + sz[1] * sz[1] + sz[2] * sz[2]).sqrt() * 0.5;
        let half_fov = (self.fov_deg * 0.5).to_radians();
        self.target = c;
        self.distance = (radius / half_fov.sin() * 1.24).clamp(0.4, 250.0);
        match preset {
            CameraPreset::Perspective => {
                self.yaw = 0.50;
                self.pitch = 0.21;
            }
            CameraPreset::Front => {
                self.yaw = 0.0;
                self.pitch = 0.02;
            }
            CameraPreset::Side => {
                self.yaw = std::f32::consts::FRAC_PI_2;
                self.pitch = 0.02;
            }
            CameraPreset::Back => {
                self.yaw = std::f32::consts::PI;
                self.pitch = 0.02;
            }
            CameraPreset::Top => {
                self.yaw = 0.0;
                self.pitch = 1.48;
            }
        }
    }

    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        let dir = Vec3::new(self.yaw.sin() * cp, self.pitch.sin(), self.yaw.cos() * cp);
        self.target + dir * self.distance
    }

    pub fn view_proj(&self, aspect: f32) -> (Mat4, Vec3) {
        let eye = self.eye();
        let up = if self.pitch.abs() > 1.45 { Vec3::NEG_Z } else { Vec3::Y };
        let view = Mat4::look_at_rh(eye, self.target, up);
        let proj = Mat4::perspective_rh_gl(self.fov_deg.to_radians(), aspect.max(0.1), 0.02, (self.distance * 8.0).max(200.0));
        (proj * view, eye)
    }

    pub fn pan(&mut self, dx_px: f32, dy_px: f32) {
        let scale = self.distance * 0.0018;
        let forward = (self.target - self.eye()).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward).normalize_or(Vec3::Y);
        self.target += (-right * dx_px + up * dy_px) * scale;
    }

    /// Compute the exact shifted world-space ViewProjection matrix matching the centered 3D stage.
    pub fn stage_view_proj(&self, logical_w: f32, logical_h: f32, stage_rect: [f32; 4]) -> (Mat4, Vec3) {
        let aspect = (logical_w / logical_h.max(1.0)).max(0.1);
        let (vp, eye) = self.view_proj(aspect);
        let stage_cx = stage_rect[0] + stage_rect[2] * 0.5;
        let stage_cy = stage_rect[1] + stage_rect[3] * 0.5;
        let ndc_dx = (stage_cx / logical_w.max(1.0)) * 2.0 - 1.0;
        let ndc_dy = 1.0 - (stage_cy / logical_h.max(1.0)) * 2.0;
        (Mat4::from_translation(Vec3::new(ndc_dx, ndc_dy, 0.0)) * vp, eye)
    }

    /// Unproject a logical cursor point `(x, y)` into a world-space ray `(origin, unit_dir)`.
    pub fn screen_ray(&self, pos_logical: [f32; 2], logical_w: f32, logical_h: f32, stage_rect: [f32; 4]) -> (Vec3, Vec3) {
        let (vp, eye) = self.stage_view_proj(logical_w, logical_h, stage_rect);
        let inv_vp = vp.inverse();
        let ndc_x = (pos_logical[0] / logical_w.max(1.0)) * 2.0 - 1.0;
        let ndc_y = 1.0 - (pos_logical[1] / logical_h.max(1.0)) * 2.0;
        let near_h = inv_vp * Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
        let far_h = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let near_p = if near_h.w.abs() > 1e-6 { near_h.truncate() / near_h.w } else { eye };
        let far_p = if far_h.w.abs() > 1e-6 { far_h.truncate() / far_h.w } else { self.target };
        let dir = (far_p - near_p).normalize_or(Vec3::NEG_Z);
        (eye, dir)
    }
}

#[derive(Clone, Debug)]
pub struct GlassFrameParams {
    pub theme: ResolvedTheme,
    pub camera: OrbitCamera,
    pub material_mode: MaterialMode,
    pub lighting: LightingSettings,
    pub show_3d_scene: bool,
    pub show_grid: bool,
    pub show_shadows: bool,
    pub show_human_scale: bool,
    pub show_grove: bool,
    pub split_enabled: bool,
    pub split_x_frac: f32,
    pub split_right_mode: MaterialMode,
    pub wind_enabled: bool,
    pub time_sec: f32,
    pub pointer_logical: [f32; 2],
    pub window_focused: bool,
    /// Logical rect of the open 3D stage between sidebar and inspector so the tree frames centered there.
    pub stage_rect_logical: [f32; 4],
    pub elements: Vec<GlassElement>,
    pub obstacles: Vec<ObstacleBox>,
    pub draw_stroke_preview: Vec<[f32; 3]>,
}

struct GpuSubMesh {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
    base_color: [f32; 3],
    tex_diffuse: Option<String>,
    tex_normal: Option<String>,
    tex_roughness: Option<String>,
    tex_translucency: Option<String>,
    alpha_test: bool,
    double_sided: bool,
}

struct DecodedTexJob {
    key: String,
    rgba: Option<(u32, u32, Vec<u8>)>,
}

struct PyramidTarget {
    tex: glow::Texture,
    fbo: glow::Framebuffer,
    depth_rb: Option<glow::Renderbuffer>,
    w: i32,
    h: i32,
}

pub struct LiquidGlassRenderer {
    quad_vao: glow::VertexArray,
    aurora_prog: glow::Program,
    downsample_prog: glow::Program,
    glass_prog: glow::Program,
    tree_prog: glow::Program,
    shadow_prog: glow::Program,
    ground_prog: glow::Program,
    line_prog: glow::Program,

    grid_vao: glow::VertexArray,
    grid_vbo: glow::Buffer,
    grid_vert_count: i32,
    grid_is_dark: bool,

    overlay_vao: glow::VertexArray,
    overlay_vbo: glow::Buffer,

    ground_vao: glow::VertexArray,
    _ground_vbo: glow::Buffer,

    shadow_fbo: glow::Framebuffer,
    shadow_tex: glow::Texture,

    white_tex: glow::Texture,
    flat_normal_tex: glow::Texture,
    default_rough_tex: glow::Texture,
    default_trans_tex: glow::Texture,
    textures: HashMap<String, Option<glow::Texture>>,
    pending_tex: HashSet<String>,
    tex_req_tx: mpsc::Sender<String>,
    tex_done_rx: mpsc::Receiver<DecodedTexJob>,

    submeshes: Vec<GpuSubMesh>,
    companion_submeshes: Vec<Vec<GpuSubMesh>>,
    companion_heights: Vec<f32>,
    mesh_bbox: BoundingBox,
    uploaded_revision: u64,

    scene_target: Option<PyramidTarget>,
    modal_target: Option<PyramidTarget>,
    blur_fbo: glow::Framebuffer,

    photo_bg_prog: glow::Program,
    photo_ground_prog: glow::Program,
    photo_accum_prog: glow::Program,
    photo_post_prog: glow::Program,
    photo_ground_vao: glow::VertexArray,
    _photo_ground_vbo: glow::Buffer,
    photo_ground_verts: i32,
    litter_pebbles: GpuSubMesh,
    litter_forest: GpuSubMesh,
    litter_meadow: GpuSubMesh,
    photo_target: Option<PhotoFboTarget>,
}

const FULLSCREEN_VS: &str = r#"#version 330 core
out vec2 v_uv;
void main() {
    vec2 uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    v_uv = uv;
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// Quota Watch signature luminous ambient Liquid Glass backdrop (rich obsidian aurora in Dark,
/// porcelain aquamarine-lavender iridescence in Light; uniform solid `u_bg` when Reduce Transparency is on).
const AURORA_FS: &str = r#"#version 330 core
in vec2 v_uv;
uniform vec3 u_bg;
uniform vec3 u_accent;
uniform float u_dark;
uniform float u_solid;
out vec4 frag_color;

float blob(vec2 p, vec2 c, vec2 rad) {
    vec2 d = (p - c) / rad;
    return exp(-dot(d, d));
}

void main() {
    if (u_solid > 0.5) {
        frag_color = vec4(u_bg, 1.0);
        return;
    }
    vec2 p = vec2(v_uv.x, 1.0 - v_uv.y); // top-left 0..1

    vec3 col;
    if (u_dark > 0.5) {
        // Obsidian glass multi-lobe ambient radiance; harmonize lobes to botanical emerald when Forest theme is active
        float is_forest = smoothstep(0.008, 0.024, u_bg.g - u_bg.b);
        vec3 base = mix(mix(u_bg, vec3(0.055, 0.068, 0.095), 0.55), vec3(0.025, 0.050, 0.040), is_forest);
        vec3 teal = mix(vec3(0.055, 0.36, 0.34), vec3(0.045, 0.30, 0.21), is_forest);
        vec3 blue = mix(mix(vec3(0.11, 0.24, 0.48), u_accent * 0.55, 0.35), vec3(0.04, 0.20, 0.14), is_forest);
        vec3 plum = mix(vec3(0.32, 0.12, 0.38), vec3(0.14, 0.24, 0.16), is_forest);
        vec3 cyan = mix(vec3(0.08, 0.28, 0.38), vec3(0.16, 0.20, 0.10), is_forest);

        col = base;
        col += teal * blob(p, vec2(0.12, 0.58), vec2(0.28, 0.42)) * mix(0.72, 0.55, is_forest);
        col += teal * blob(p, vec2(0.38, 0.26), vec2(0.32, 0.28)) * mix(0.62, 0.48, is_forest);
        col += plum * blob(p, vec2(0.76, 0.22), vec2(0.34, 0.32)) * mix(0.72, 0.44, is_forest);
        col += blue * blob(p, vec2(0.62, 0.78), vec2(0.40, 0.36)) * mix(0.68, 0.50, is_forest);
        col += cyan * blob(p, vec2(0.24, 0.88), vec2(0.32, 0.28)) * mix(0.42, 0.30, is_forest);
        col += plum * blob(p, vec2(0.95, 0.86), vec2(0.24, 0.30)) * mix(0.55, 0.34, is_forest);
        col = clamp(col, 0.0, 1.0);
    } else {
        // Porcelain glass luminous wash matching Quota Watch preview-overview-light.png
        vec3 base = mix(u_bg, vec3(0.935, 0.955, 0.980), 0.55);
        vec3 mint = vec3(0.68, 0.95, 0.90);
        vec3 blush = vec3(0.97, 0.78, 0.92);
        vec3 sky = mix(vec3(0.72, 0.88, 0.99), mix(vec3(1.0), u_accent, 0.28), 0.35);
        vec3 lav = vec3(0.84, 0.80, 0.98);

        col = base;
        col = mix(col, mint, blob(p, vec2(0.34, 0.30), vec2(0.36, 0.36)) * 0.62);
        col = mix(col, blush, blob(p, vec2(0.68, 0.24), vec2(0.34, 0.34)) * 0.58);
        col = mix(col, mint, blob(p, vec2(0.10, 0.62), vec2(0.26, 0.38)) * 0.52);
        col = mix(col, sky, blob(p, vec2(0.72, 0.78), vec2(0.38, 0.34)) * 0.54);
        col = mix(col, blush, blob(p, vec2(0.22, 0.90), vec2(0.30, 0.26)) * 0.46);
        col = mix(col, lav, blob(p, vec2(0.94, 0.76), vec2(0.24, 0.34)) * 0.45);
    }

    frag_color = vec4(col, 1.0);
}
"#;

/// 13-tap Jorge Jimenez energy-conserving Gaussian downsample (exact Quota Watch `downsample`).
const DOWNSAMPLE_FS: &str = r#"#version 330 core
in vec2 v_uv;
uniform sampler2D u_src;
uniform vec2 u_inv_src;
out vec4 frag_color;

void main() {
    vec2 d = u_inv_src;
    vec4 a = texture(u_src, v_uv + vec2(-2.0, -2.0) * d);
    vec4 b = texture(u_src, v_uv + vec2( 0.0, -2.0) * d);
    vec4 c = texture(u_src, v_uv + vec2( 2.0, -2.0) * d);
    vec4 e = texture(u_src, v_uv + vec2(-2.0,  0.0) * d);
    vec4 f = texture(u_src, v_uv);
    vec4 g = texture(u_src, v_uv + vec2( 2.0,  0.0) * d);
    vec4 h = texture(u_src, v_uv + vec2(-2.0,  2.0) * d);
    vec4 i = texture(u_src, v_uv + vec2( 0.0,  2.0) * d);
    vec4 j = texture(u_src, v_uv + vec2( 2.0,  2.0) * d);
    vec4 k = texture(u_src, v_uv + vec2(-1.0, -1.0) * d);
    vec4 l = texture(u_src, v_uv + vec2( 1.0, -1.0) * d);
    vec4 m = texture(u_src, v_uv + vec2(-1.0,  1.0) * d);
    vec4 n = texture(u_src, v_uv + vec2( 1.0,  1.0) * d);

    vec4 outC = f * 0.125;
    outC += (a + c + h + j) * 0.03125;
    outC += (b + e + g + i) * 0.0625;
    outC += (k + l + m + n) * 0.125;
    frag_color = outC;
}
"#;

/// Exact GLSL 3.30 port of Quota Watch's `material.hlsl` (MasterKPG/rust-glass v0.4.0 optical physics).
const GLASS_FS: &str = r#"#version 330 core
in vec2 v_uv;

uniform sampler2D u_scene;
uniform vec4 u_frame;   // width_px, height_px, dpi_scale, dark (0/1)
uniform vec4 u_state;   // opacity (0..1), focus (0..1), solid (0/1), dim_scrim (0..1)
uniform vec4 u_accent;  // accent.rgb, blur (0..1)
uniform vec4 u_optics;  // refraction (0..1), dispersion (0..1), depth (0..1), elem_count
uniform vec4 u_pointer; // pointer_x_logical, pointer_y_logical, bg_r, bg_g
uniform vec4 u_bg_b;    // bg_b, panel_r, panel_g, panel_b

uniform vec4 u_el_rect[64];
uniform vec4 u_el_shape[64];
uniform vec4 u_el_tint[64];
uniform vec4 u_el_state[64];

out vec4 frag_color;

const float PI = 3.14159265;

float gauss(float x) {
    return exp(-x * x);
}

float luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

float adaptive_tone(float opacity, float dark) {
    float x = min(clamp(opacity, 0.0, 1.0) / 0.23, 1.0);
    float range = x * x * (3.0 - 2.0 * x);
    return range * (dark > 0.5 ? 0.56 : 0.42);
}

// Apple continuous curvature squircle (n=2.83) / capsule (n=2.18) / circle (n=2.0) SDF
float sd_squircle(vec2 p, vec2 halfSize, float radius, float cornerKind, out vec2 normal) {
    float halfMin = max(min(halfSize.x, halfSize.y), 1.0);
    float halfMax = max(max(halfSize.x, halfSize.y), 1.0);
    float r = halfMin;
    float n = 2.0;

    if (cornerKind > 1.5) {
        r = halfMin;
        n = 2.0;
    } else if (cornerKind > 0.5) {
        float want = min(halfMin * 1.16, halfMax);
        float k = clamp((halfMax - halfMin) / max(halfMin * 0.16, 0.01), 0.0, 1.0);
        r = mix(halfMin, want, k);
        n = mix(2.0, 2.18, k);
    } else {
        float rc = clamp(radius, 0.5, halfMin);
        float want = rc * 1.35;
        float k = clamp((halfMin - rc) / max(want - rc, 0.01), 0.0, 1.0);
        r = mix(rc, min(want, halfMin), k);
        n = mix(2.0, 2.83, k);
    }

    vec2 q = abs(p) - (halfSize - r);
    vec2 sgn = vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
    if (q.x > 0.0 && q.y > 0.0) {
        vec2 u = max(q / max(r, 0.5), vec2(1e-4));
        float l = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        vec2 g = vec2(pow(u.x, n - 1.0), pow(u.y, n - 1.0)) * pow(max(l, 1e-4), 1.0 - n) / max(r, 0.5);
        float glen = max(length(g), 1e-5);
        normal = sgn * (g / glen);
        return (l - 1.0) / glen;
    }
    normal = (q.x > q.y) ? vec2(sgn.x, 0.0) : vec2(0.0, sgn.y);
    return max(q.x, q.y) - r;
}

float bevel_curve(float t) {
    float u = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(max(1.0 - u * u, 0.0));
}

// 4-tap Cubic B-Spline upsample on mip level `mip` (zero negative-lobe ringing)
vec3 bicubic_mip(vec2 uv, float mip) {
    int m = int(mip + 0.5);
    vec2 sz = vec2(
        float(max(int(u_frame.x + 0.5) >> m, 1)),
        float(max(int(u_frame.y + 0.5) >> m, 1))
    );
    vec2 tc = uv * sz - 0.5;
    vec2 base = floor(tc);
    vec2 f = tc - base;
    vec2 f2 = f * f;
    vec2 f3 = f2 * f;
    vec2 o = 1.0 - f;

    vec2 w0 = o * o * o * (1.0 / 6.0);
    vec2 w1 = (3.0 * f3 - 6.0 * f2 + 4.0) * (1.0 / 6.0);
    vec2 w2 = (-3.0 * f3 + 3.0 * f2 + 3.0 * f + 1.0) * (1.0 / 6.0);
    vec2 w3 = f3 * (1.0 / 6.0);

    vec2 s0 = w0 + w1;
    vec2 s1 = w2 + w3;
    vec2 t0 = (base - 0.5 + w1 / max(s0, vec2(1e-5))) / sz;
    vec2 t1 = (base + 1.5 + w3 / max(s1, vec2(1e-5))) / sz;

    vec3 c00 = textureLod(u_scene, clamp(vec2(t0.x, t0.y), 0.0, 1.0), mip).rgb;
    vec3 c10 = textureLod(u_scene, clamp(vec2(t1.x, t0.y), 0.0, 1.0), mip).rgb;
    vec3 c01 = textureLod(u_scene, clamp(vec2(t0.x, t1.y), 0.0, 1.0), mip).rgb;
    vec3 c11 = textureLod(u_scene, clamp(vec2(t1.x, t1.y), 0.0, 1.0), mip).rgb;
    return (c00 * s0.x + c10 * s1.x) * s0.y + (c01 * s0.x + c11 * s1.x) * s1.y;
}

vec3 sample_bg(vec2 logicalPos, float blurRadiusLogical) {
    // Convert logical top-left coords to OpenGL bottom-left texture UVs
    vec2 uv = clamp(vec2(
        (logicalPos.x * u_frame.z) / u_frame.x,
        1.0 - (logicalPos.y * u_frame.z) / u_frame.y
    ), 0.0, 1.0);
    if (blurRadiusLogical < 0.06) {
        return textureLod(u_scene, uv, 0.0).rgb;
    }
    float lod = clamp(log2(1.0 + blurRadiusLogical * u_frame.z * 0.75), 0.0, 5.0);
    float lo = floor(lod);
    float hi = min(lo + 1.0, 5.0);
    float fr = lod - lo;
    vec3 a = (lo < 0.5) ? textureLod(u_scene, uv, 0.0).rgb : bicubic_mip(uv, lo);
    if (fr < 0.02 || hi == lo) return a;
    vec3 b = bicubic_mip(uv, hi);
    return mix(a, b, fr);
}

struct MatParams {
    float innerAmt;
    float innerH;
    float outerAmt;
    float outerH;
    float pinchAmt;
    float pinchW;
    float sideways;
    float dispersion;
    float cornerDisp;
    float magnify;
    float blurLogical;
    float saturation;
    float innerShadow;
    float innerGlow;
    float darkEdge;
    float rimStrength;
    float rimWidth;
    float shadowAmt;
    float shadowRad;
};

MatParams material_for(int kind, float gRefract, float gDisp, float gDepth, float gBlur, float bevelScale, float dark) {
    MatParams m;
    float dScale = (0.55 + 0.80 * gDepth) * bevelScale;
    float rScale = gRefract * 1.25;
    float dispScale = gDisp;
    float baseBlur = 15.0 * gBlur * gBlur;

    // Default Card (kind == 0)
    m.innerAmt = 20.0 * rScale;
    m.innerH = 15.0 * dScale;
    m.outerAmt = 3.6 * rScale;
    m.outerH = 3.8 * dScale;
    m.pinchAmt = 0.0;
    m.pinchW = 14.0;
    m.sideways = 0.0;
    m.dispersion = 0.22 * dispScale;
    m.cornerDisp = 0.32;
    m.magnify = 1.0 + 0.032 * gRefract;
    m.blurLogical = baseBlur * 0.78;
    m.saturation = mix(1.12, 1.44, gDepth);
    m.innerShadow = mix(0.10, 0.24, gDepth);
    m.innerGlow = mix(0.10, 0.26, gDepth);
    m.darkEdge = mix(0.18, 0.40, gDepth);
    m.rimStrength = mix(0.48, 0.90, gDepth);
    m.rimWidth = mix(1.0, 1.55, gDepth);
    m.shadowAmt = mix(0.14, 0.24, gDepth);
    m.shadowRad = 12.0;

    if (kind == 1) {
        // Sidebar — thick floating Liquid Glass slab
        m.innerAmt = 30.0 * rScale;
        m.innerH = 22.0 * dScale;
        m.outerAmt = 4.6 * rScale;
        m.outerH = 4.6 * dScale;
        m.dispersion = 0.30 * dispScale;
        m.magnify = 1.0 + 0.030 * gRefract;
        m.blurLogical = baseBlur * 0.92;
        m.rimStrength = mix(0.58, 1.02, gDepth);
        m.rimWidth = mix(1.15, 1.75, gDepth);
        m.shadowAmt = 0.26;
        m.shadowRad = 18.0;
    } else if (kind == 2) {
        // ActiveBlob — rust-glass BLOB with raised-shoulder pinch & strong corner dispersion
        m.innerAmt = 22.0 * rScale;
        m.innerH = 9.0 * dScale;
        m.outerAmt = 3.4 * rScale;
        m.outerH = 2.8 * dScale;
        m.pinchAmt = 5.4 * rScale;
        m.pinchW = 18.0 * dScale;
        m.sideways = 0.65;
        m.dispersion = 0.40 * dispScale;
        m.cornerDisp = 0.45;
        m.magnify = 1.0 + 0.050 * gRefract;
        m.blurLogical = baseBlur * 0.32;
        m.innerGlow = mix(0.16, 0.34, gDepth);
        m.rimStrength = mix(0.68, 1.10, gDepth);
        m.rimWidth = 1.25;
        m.shadowAmt = 0.16;
        m.shadowRad = 8.0;
    } else if (kind == 3) {
        // Header Capsule — clear floating pill
        m.innerAmt = 22.0 * rScale;
        m.innerH = 13.0 * dScale;
        m.outerAmt = 3.8 * rScale;
        m.outerH = 3.4 * dScale;
        m.dispersion = 0.30 * dispScale;
        m.cornerDisp = 0.38;
        m.magnify = 1.0 + 0.045 * gRefract;
        m.blurLogical = baseBlur * 0.36;
        m.innerGlow = mix(0.14, 0.30, gDepth);
        m.rimStrength = mix(0.64, 1.06, gDepth);
        m.rimWidth = 1.20;
        m.shadowAmt = 0.20;
        m.shadowRad = 11.0;
    } else if (kind == 4) {
        // Secondary Button — tactile curved glass pill
        m.innerAmt = 15.0 * rScale;
        m.innerH = 9.0 * dScale;
        m.outerAmt = 2.6 * rScale;
        m.outerH = 2.4 * dScale;
        m.dispersion = 0.24 * dispScale;
        m.magnify = 1.0 + 0.040 * gRefract;
        m.blurLogical = baseBlur * 0.34;
        m.rimStrength = mix(0.55, 0.94, gDepth);
        m.rimWidth = 1.10;
        m.shadowAmt = 0.14;
        m.shadowRad = 7.0;
    } else if (kind == 5) {
        // Primary Button — luminous jewel-tinted crystal glass
        m.innerAmt = 18.0 * rScale;
        m.innerH = 9.5 * dScale;
        m.outerAmt = 2.8 * rScale;
        m.outerH = 2.6 * dScale;
        m.dispersion = 0.26 * dispScale;
        m.magnify = 1.0 + 0.042 * gRefract;
        m.blurLogical = baseBlur * 0.24;
        m.innerGlow = mix(0.18, 0.38, gDepth);
        m.rimStrength = mix(0.75, 1.18, gDepth);
        m.rimWidth = 1.20;
        m.shadowAmt = 0.22;
        m.shadowRad = 9.0;
    } else if (kind == 6) {
        // Segment Track
        m.innerAmt = 12.0 * rScale;
        m.innerH = 8.0 * dScale;
        m.outerAmt = 1.8 * rScale;
        m.outerH = 2.2 * dScale;
        m.dispersion = 0.14 * dispScale;
        m.magnify = 1.0 + 0.015 * gRefract;
        m.blurLogical = baseBlur * 0.45;
        m.rimStrength = mix(0.38, 0.68, gDepth);
        m.rimWidth = 0.95;
        m.shadowAmt = 0.08;
        m.shadowRad = 5.0;
    } else if (kind == 9) {
        // Modal Sheet — sumptuous THICK Apple Liquid Glass refracting live UI behind it!
        m.innerAmt = 36.0 * rScale;
        m.innerH = 26.0 * dScale;
        m.outerAmt = 5.0 * rScale;
        m.outerH = 5.2 * dScale;
        m.dispersion = 0.36 * dispScale;
        m.cornerDisp = 0.44;
        m.magnify = 1.0 + 0.036 * gRefract;
        m.blurLogical = max(5.4, baseBlur * 1.15);
        m.innerShadow = mix(0.14, 0.28, gDepth);
        m.innerGlow = mix(0.14, 0.34, gDepth);
        m.darkEdge = mix(0.24, 0.46, gDepth);
        m.rimStrength = mix(0.78, 1.22, gDepth);
        m.rimWidth = mix(1.35, 1.95, gDepth);
        m.shadowAmt = 0.42;
        m.shadowRad = 26.0;
    }

    if (dark < 0.5) {
        m.darkEdge *= 1.15;
        m.shadowAmt *= 0.80;
    }
    return m;
}

float lens_disp(float depth, vec2 n, float w, MatParams m) {
    float side = pow(abs(n.x), 4.0);
    float wide = clamp(1.0 + 1.5 * w, 0.4, 3.0);
    float sp = sin(PI * clamp(depth / max(m.pinchW, 0.1), 0.0, 1.0));
    return m.outerAmt * bevel_curve(depth / max(m.outerH, 0.1))
         - m.innerAmt * mix(1.0, side, m.sideways) * bevel_curve(depth / max(m.innerH * wide, 0.1))
         + m.pinchAmt * (1.0 + 0.3 * w) * mix(1.0, 1.0 - side, m.sideways) * sp * sp;
}

vec3 refract_backdrop(vec2 p, vec2 center, float depth, vec2 n, float farL, MatParams m) {
    float blurPx = m.blurLogical * mix(0.35, 1.0, smoothstep(0.0, max(m.innerH, 1.0), depth));
    vec2 magOff = (abs(m.magnify - 1.0) > 1e-4) ? ((p - center) * (1.0 / m.magnify - 1.0)) : vec2(0.0);

    float maxZone = max(m.innerH * (1.0 + 1.5 * abs(m.dispersion) + 0.5), m.pinchW) + 1.5;
    if (depth >= maxZone) {
        return sample_bg(p + magOff, blurPx);
    }

    float corner = m.dispersion * 2.0 * n.x * n.y * m.cornerDisp;
    float even = mix(1.0, -0.55, smoothstep(0.0, 0.5, farL));
    float disp = (m.dispersion + corner) * even;

    float dRed = lens_disp(depth, n, disp, m);
    float dMid = lens_disp(depth, n, 0.0, m);
    float dBlue = lens_disp(depth, n, -disp, m);
    float spread = abs(dRed - dBlue);

    if (spread < 0.08) {
        return sample_bg(p + magOff + n * dMid, blurPx);
    }

    if (blurPx < 3.2 && spread > 0.42) {
        vec3 accum = vec3(0.0);
        vec3 wsum = vec3(0.0);
        for (int s = 0; s < 5; ++s) {
            float t = (float(s) + 0.5) / 5.0;
            float h = 1.0 - 2.0 * t;
            float d = lens_disp(depth, n, disp * h, m);
            vec3 w = max(1.0 - abs(vec3(t) - vec3(0.0, 0.5, 1.0)) * 1.85, vec3(0.0));
            accum += sample_bg(p + magOff + n * d, blurPx) * w;
            wsum += w;
        }
        return accum / max(wsum, vec3(1e-4));
    }

    float r = sample_bg(p + magOff + n * dRed, blurPx).r;
    float g = sample_bg(p + magOff + n * dMid, blurPx).g;
    float b = sample_bg(p + magOff + n * dBlue, blurPx).b;
    return vec3(r, g, b);
}

void main() {
    vec2 p = vec2(gl_FragCoord.x, u_frame.y - gl_FragCoord.y) / u_frame.z;
    float dark = u_frame.w;
    float opacity = clamp(u_state.x, 0.0, 1.0);
    float focus = mix(0.55, 1.0, u_state.y);
    bool solid = (u_state.z > 0.5) || (opacity >= 0.999);
    float dimScrim = u_state.w;

    float gRefract = clamp(u_optics.x, 0.0, 1.0);
    float gDisp = clamp(u_optics.y, 0.0, 1.0);
    float gDepth = clamp(u_optics.z, 0.0, 1.0);
    float gBlur = clamp(u_accent.w, 0.0, 1.0);
    int count = min(int(u_optics.w + 0.5), 64);

    vec3 color = textureLod(u_scene, v_uv, 0.0).rgb;
    if (dimScrim > 0.001) {
        vec3 scrimCol = dark > 0.5 ? vec3(0.02, 0.025, 0.035) : vec3(0.12, 0.14, 0.18);
        color = mix(color, scrimCol, dimScrim);
    }

    vec2 ptr = u_pointer.xy;
    vec2 lightDir = normalize(vec2(-0.50, -0.866));

    for (int i = 0; i < 64; ++i) {
        if (i >= count) break;
        vec4 rect = u_el_rect[i];
        // Fast AABB reject
        if (p.x < rect.x - 28.0 || p.x > rect.x + rect.z + 28.0 ||
            p.y < rect.y - 28.0 || p.y > rect.y + rect.w + 28.0) {
            continue;
        }

        vec4 shp = u_el_shape[i];
        vec4 tint = u_el_tint[i];
        vec4 st = u_el_state[i];
        int kind = int(shp.z + 0.5);

        vec2 halfSize = rect.zw * 0.5;
        vec2 center = rect.xy + halfSize;
        vec2 localP = p - center;
        vec2 n;
        float sd = sd_squircle(localP, halfSize, shp.x, shp.y, n);

        // Solid / Reduce Transparency fallback: crisp opaque matte squircles & capsules
        if (solid) {
            if (sd <= 0.0) {
                float depth = -sd;
                float aa = clamp(0.5 + depth * u_frame.z, 0.0, 1.0);
                vec3 body = (kind == 5) ? tint.rgb : mix(u_bg_b.yzw, tint.rgb, clamp(tint.a, 0.25, 0.95));
                if (st.z > 0.5 && kind != 5) {
                    body = mix(body, u_accent.rgb, dark > 0.5 ? 0.24 : 0.15);
                }
                if (st.x > 0.01) {
                    body = mix(body, dark > 0.5 ? vec3(1.0) : vec3(0.0), 0.06 * st.x);
                }
                float bdr = smoothstep(1.4, 0.2, depth);
                vec3 bcol = (st.z > 0.5) ? u_accent.rgb : mix(u_bg_b.yzw, dark > 0.5 ? vec3(1.0) : vec3(0.0), 0.24);
                body = mix(body, bcol, bdr * 0.85);
                color = mix(color, body, aa);
            }
            continue;
        }

        MatParams m = material_for(kind, gRefract, gDisp, gDepth, gBlur, st.w, dark);

        // Outside: soft transmitted drop shadow
        if (sd > 0.0) {
            if (m.shadowAmt > 0.005) {
                vec2 shN;
                float ds = sd_squircle(localP - vec2(0.0, m.shadowRad * 0.22), halfSize, shp.x, shp.y, shN);
                float soft = 1.0 / (1.0 + exp(ds / max(m.shadowRad * 0.38, 0.5)));
                float shA = m.shadowAmt * soft * mix(0.58, 1.0, smoothstep(0.0, 0.35, opacity + 0.12));
                if (shA > 0.002) {
                    vec3 shTint = mix(vec3(0.0), tint.rgb * 0.32, tint.a * 0.40);
                    color = mix(color, shTint, shA);
                }
            }
            continue;
        }

        // Inside: Full Apple Liquid Glass optical evaluation
        float depth = -sd;
        float aa = clamp(0.5 + depth * u_frame.z, 0.0, 1.0);
        float hoverAmt = st.x;
        float pressAmt = st.y;
        float activeAmt = st.z;

        vec2 toPtr = ptr - p;
        float ptrDist = sqrt(dot(toPtr, toPtr));
        vec2 ldir = normalize(lightDir + (hoverAmt * 0.22 + pressAmt * 0.35) * toPtr / max(ptrDist + 45.0, 1.0));
        float nearL = max(dot(n, ldir), 0.0);
        float farL = max(-dot(n, ldir), 0.0);

        vec3 c = refract_backdrop(p, center, depth, n, farL, m);

        // Vibrance + luminance range mapping
        float lum = luma(c);
        c = max(mix(vec3(lum), c, m.saturation), vec3(0.0));
        float rangeLo = dark > 0.5 ? 0.02 : 0.04;
        float rangeHi = dark > 0.5 ? 0.96 : 0.99;
        c = rangeLo + c * (rangeHi - rangeLo);

        // Adaptive neutral tone floor keeping outer bevel clearer than interior
        float tAmt = adaptive_tone(opacity, dark);
        vec3 toneTarget = dark > 0.5 ? vec3(0.0) : vec3(1.0);
        float bevelClear = smoothstep(0.0, max(m.innerH * 0.9, 2.0), depth);
        c = mix(c, toneTarget, tAmt * mix(0.45, 0.92, bevelClear));

        // Glass body tint
        float insideFade = smoothstep(0.0, max(m.innerH * 0.95, 2.0), depth);
        if (kind == 5) {
            c = mix(c, tint.rgb, mix(0.76, 0.93, clamp(opacity + 0.25, 0.0, 1.0)));
        } else if (kind == 9) {
            float modalMix = clamp(mix(0.48, 0.90, smoothstep(0.0, 0.55, opacity)) * mix(0.45, 1.0, insideFade), 0.0, 0.92);
            c = mix(c, tint.rgb, modalMix);
        } else if (kind == 2) {
            float blobMix = clamp(mix(0.24, 0.68, opacity) + activeAmt * 0.16, 0.0, 0.85);
            c = mix(c, tint.rgb, blobMix);
        } else {
            float baseTint = mix(opacity * 0.95, clamp(opacity + 0.22, 0.0, 1.0), insideFade) * tint.a;
            c = mix(c, tint.rgb, baseTint);
        }

        // Directional inner shadow (near) + focused caustic inner glow (far)
        float edgeBand = 1.0 - smoothstep(0.0, max(m.innerH * 1.25, 2.0), depth);
        float e2 = edgeBand * edgeBand;
        c *= 1.0 - m.innerShadow * e2 * nearL;
        vec3 causticCol = mix(vec3(1.0), mix(vec3(1.0), u_accent.rgb, 0.28), activeAmt);
        c = mix(c, causticCol, m.innerGlow * e2 * farL * focus);

        // Thin dark inner refraction edge line
        float darkLine = gauss(max(depth - 0.18, 0.0) / 0.46);
        c *= 1.0 - m.darkEdge * darkLine * (dark > 0.5 ? 0.42 : 0.30);

        // Dual-profile specular rim + Cauchy chromatic prism rim sheen
        float rw = m.rimWidth;
        float rimLine = gauss((depth - rw * 0.55) / max(rw * 0.68, 0.32));
        float rimSoft = exp(-depth / max(rw * 3.2, 0.6));
        float rimProfile = 0.55 * rimLine + 0.45 * rimSoft * (1.0 - 0.45 * dark);
        float rimDir = 0.16 + 0.86 * nearL + 0.54 * farL;

        float dispVis = gDisp * (0.28 + 0.72 * gRefract);
        float pR = gauss((depth - rw * (0.55 + 0.58 * dispVis)) / max(rw * 0.74, 0.36));
        float pB = gauss((depth - rw * max(0.05, 0.55 - 0.58 * dispVis)) / max(rw * 0.74, 0.36));
        float cornerBoost = 0.58 + 0.92 * abs(n.x * n.y);
        vec3 prismSheen = vec3(pR - rimLine, 0.0, pB - rimLine) * (0.62 * dispVis * cornerBoost * rimDir * focus);

        vec3 rimColor = mix(vec3(1.0), mix(vec3(1.0), u_accent.rgb, 0.52), activeAmt);
        float rimIntensity = m.rimStrength * focus * (0.52 + 0.48 * rimDir) * (dark > 0.5 ? 0.56 : 0.78);
        c += rimColor * (rimProfile * rimIntensity) + prismSheen;

        // Pointer-tracking luminous crystal hover / press sheen
        if (hoverAmt > 0.01 || pressAmt > 0.01) {
            vec2 qPtr = (p - ptr) / max(min(halfSize.x, halfSize.y) * 1.15, 22.0);
            float glow = exp(-dot(qPtr, qPtr) * 1.5);
            float gStr = (0.17 * hoverAmt + 0.30 * pressAmt) * focus;
            vec3 glowTint = mix(vec3(1.0), u_accent.rgb, 0.30 + 0.38 * activeAmt);
            c += glowTint * (glow * gStr) + rimColor * (rimLine * (0.28 * hoverAmt + 0.45 * pressAmt) * focus);
        }

        color = mix(color, clamp(c, 0.0, 1.0), aa);
    }

    frag_color = vec4(clamp(color, 0.0, 1.0), 1.0);
}
"#;

const TREE_VS: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_color;
layout(location = 4) in vec4 a_wind;

uniform mat4 u_vp;
uniform mat4 u_model;
uniform mat4 u_light_vp;
uniform float u_time;
uniform float u_wind_amp;

out vec3 v_world_pos;
out vec3 v_norm;
out vec2 v_uv;
out vec4 v_color;
out vec4 v_wind;
out vec4 v_shadow_pos;

void main() {
    vec3 p = a_pos;
    if (u_wind_amp > 0.001) {
        float phase = a_wind.x * 6.28318 + p.x * 0.7 + p.z * 0.5;
        float sway = sin(u_time * 1.45 + phase) * a_wind.y * 0.08 * u_wind_amp;
        float gust = cos(u_time * 0.85 + p.y * 0.35) * a_wind.y * 0.04 * u_wind_amp;
        float flutter = sin(u_time * 5.8 + phase * 3.1 + p.y * 4.0) * a_wind.z * 0.025 * u_wind_amp;
        p.x += sway + flutter;
        p.z += gust + flutter * 0.6;
    }
    vec4 wp = u_model * vec4(p, 1.0);
    v_world_pos = wp.xyz;
    v_norm = normalize(mat3(u_model) * a_norm);
    v_uv = a_uv;
    v_color = a_color;
    v_wind = a_wind;
    v_shadow_pos = u_light_vp * wp;
    gl_Position = u_vp * wp;
}
"#;

const TREE_FS: &str = r#"#version 330 core
in vec3 v_world_pos;
in vec3 v_norm;
in vec2 v_uv;
in vec4 v_color;
in vec4 v_wind;
in vec4 v_shadow_pos;

uniform sampler2D u_tex;
uniform sampler2D u_normal_tex;
uniform sampler2D u_rough_tex;
uniform sampler2D u_trans_tex;
uniform sampler2D u_shadow_map;

uniform vec3 u_base_color;
uniform float u_tint_weight;
uniform int u_alpha_test;
uniform int u_has_tex;
uniform int u_double_sided;
uniform int u_has_normal;
uniform int u_shadows_on;
uniform int u_mode;
uniform int u_split_on;
uniform float u_split_x_px;
uniform int u_mode_right;

uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_ambient_color;
uniform vec3 u_eye;
uniform int u_wire_override;
uniform int u_hdr_out;
uniform int u_env_style;
uniform float u_sample_phi;

out vec4 frag_color;

const float PI_PBR = 3.14159265;

// Analytical outdoor sky + bright canopy window + warm ground-bounce IBL dome
vec3 sample_sky_ibl(vec3 d, vec3 sun_dir, int env_style) {
    vec3 dir = normalize(d);
    float up = clamp(dir.y, -1.0, 1.0);
    float t_sky = smoothstep(-0.12, 0.72, up);
    float sun_gl = pow(max(dot(dir, sun_dir), 0.0), 8.0);
    float sun_core = pow(max(dot(dir, sun_dir), 0.0), 42.0);
    if (env_style == 4) {
        // Fine-art low-key macro studio: soft overhead diffusion softbox + subtle rim kick
        vec3 box_top = vec3(0.32, 0.34, 0.38) * smoothstep(0.15, 0.85, up);
        vec3 studio_floor = vec3(0.014, 0.012, 0.016);
        return mix(studio_floor, box_top, t_sky) + vec3(0.35, 0.34, 0.32) * sun_gl;
    } else if (env_style == 1) {
        // Woodland forest canopy: mossy earth bounce + dappled bright overcast sky gaps above
        vec3 ground = vec3(0.075, 0.095, 0.048);
        vec3 horiz = vec3(0.24, 0.30, 0.20);
        vec3 zenith = vec3(0.46, 0.56, 0.58);
        float gap = 0.75 + 0.35 * sin(dir.x * 5.2 + dir.z * 3.7) * cos(dir.z * 4.9 - dir.x * 2.8);
        vec3 sky = mix(horiz, zenith, smoothstep(0.0, 0.85, max(up, 0.0))) * gap;
        return mix(ground, sky, t_sky) + vec3(0.42, 0.44, 0.32) * sun_gl + vec3(0.65, 0.62, 0.48) * sun_core;
    } else if (env_style == 2) {
        // Bright botanical conservatory / daylight window: airy diffused white-blue skylight + bright glass reflections
        vec3 ground = vec3(0.11, 0.14, 0.08);
        vec3 horiz = vec3(0.38, 0.45, 0.40);
        vec3 zenith = vec3(0.74, 0.80, 0.86);
        // Subtle window mullion brightness variation so glossy Monstera leaves show crisp organic sky patches!
        float pane = 0.82 + 0.28 * smoothstep(-0.2, 0.6, sin(dir.x * 4.0) * cos(dir.z * 3.5));
        vec3 sky = mix(horiz, zenith, smoothstep(0.0, 0.80, max(up, 0.0))) * pane;
        return mix(ground, sky, t_sky) + vec3(0.55, 0.54, 0.48) * sun_gl + vec3(0.90, 0.88, 0.82) * sun_core;
    } else if (env_style == 3) {
        // Open sunlit meadow: vivid crisp blue sky dome + warm sun-drenched grass bounce
        vec3 ground = vec3(0.13, 0.16, 0.06);
        vec3 horiz = vec3(0.48, 0.58, 0.64);
        vec3 zenith = vec3(0.36, 0.58, 0.92);
        vec3 sky = mix(horiz, zenith, smoothstep(0.0, 0.82, max(up, 0.0)));
        return mix(ground, sky, t_sky) + vec3(0.68, 0.62, 0.42) * sun_gl + vec3(1.15, 1.05, 0.82) * sun_core;
    } else if (env_style == 0) {
        // Natural sunlit garden: warm soil/foliage bounce + bright soft daylight sky above
        vec3 ground = vec3(0.095, 0.125, 0.055);
        vec3 horiz = vec3(0.34, 0.42, 0.34);
        vec3 zenith = vec3(0.54, 0.68, 0.82);
        vec3 sky = mix(horiz, zenith, smoothstep(0.0, 0.82, max(up, 0.0)));
        return mix(ground, sky, t_sky) + vec3(0.58, 0.54, 0.38) * sun_gl + vec3(0.95, 0.88, 0.72) * sun_core;
    } else {
        // Interactive viewport studio lighting
        vec3 ground = vec3(0.055, 0.068, 0.048);
        vec3 zenith = vec3(0.24, 0.30, 0.40);
        return mix(ground, zenith, t_sky) + vec3(0.30, 0.28, 0.24) * sun_gl;
    }
}

float interleaved_gradient_noise(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

float hash31(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

// Smooth organic 3D value noise for subtle per-leaf/per-petal natural chlorophyll & luminance variation
float organic_var(vec3 p) {
    vec3 i = floor(p);
    vec3 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float n000 = hash31(i + vec3(0,0,0));
    float n100 = hash31(i + vec3(1,0,0));
    float n010 = hash31(i + vec3(0,1,0));
    float n110 = hash31(i + vec3(1,1,0));
    float n001 = hash31(i + vec3(0,0,1));
    float n101 = hash31(i + vec3(1,0,1));
    float n011 = hash31(i + vec3(0,1,1));
    float n111 = hash31(i + vec3(1,1,1));
    float nx00 = mix(n000, n100, f.x);
    float nx10 = mix(n010, n110, f.x);
    float nx01 = mix(n001, n101, f.x);
    float nx11 = mix(n011, n111, f.x);
    return mix(mix(nx00, nx10, f.y), mix(nx01, nx11, f.y), f.z);
}

// 16-tap rotated Vogel-disk soft PCF shadow sampling (dappled natural canopy self-shadows)
float sample_shadow_pcf(vec4 sp, float ndl) {
    if (u_shadows_on == 0) return 1.0;
    vec3 proj = sp.xyz / max(sp.w, 1e-4) * 0.5 + 0.5;
    if (proj.z > 0.999 || proj.x < 0.01 || proj.x > 0.99 || proj.y < 0.01 || proj.y > 0.99) return 1.0;
    float bias = max(0.0018 * (1.0 - ndl), 0.00055);
    vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
    float phi0 = interleaved_gradient_noise(gl_FragCoord.xy) * 6.2831853;
    float vis = 0.0;
    for (int i = 0; i < 16; i++) {
        float r = sqrt((float(i) + 0.5) / 16.0) * 2.35;
        float theta = float(i) * 2.3999632 + phi0;
        vec2 off = vec2(cos(theta), sin(theta)) * r * texel;
        float d = texture(u_shadow_map, proj.xy + off).r;
        vis += (proj.z - bias <= d) ? 1.0 : 0.16;
    }
    return vis / 16.0;
}

vec3 perturb_normal(vec3 N, vec3 pos, vec2 uv) {
    if (u_has_normal == 0) return N;
    vec3 nm = texture(u_normal_tex, uv).xyz * 2.0 - 1.0;
    vec3 dp1 = dFdx(pos);
    vec3 dp2 = dFdy(pos);
    vec2 duv1 = dFdx(uv);
    vec2 duv2 = dFdy(uv);
    vec3 dp2perp = cross(dp2, N);
    vec3 dp1perp = cross(N, dp1);
    vec3 T = dp2perp * duv1.x + dp1perp * duv2.x;
    vec3 B = dp2perp * duv1.y + dp1perp * duv2.y;
    float invmax = inversesqrt(max(dot(T, T), dot(B, B)) + 1e-6);
    mat3 tbn = mat3(T * invmax, B * invmax, N);
    return normalize(tbn * normalize(vec3(nm.xy * 0.92, max(nm.z, 0.2))));
}

// Troy Sobotka AgX Filmic Tone Mapping (natural botanical highlight roll-off — rich crimson/gold/emerald!)
vec3 agx_default_contrast_approx(vec3 x) {
    vec3 x2 = x * x;
    vec3 x4 = x2 * x2;
    return + 15.5     * x4 * x2
           - 40.14    * x4 * x
           + 31.96    * x4
           - 6.868    * x2 * x
           + 0.4298   * x2
           + 0.1191   * x
           - 0.00232;
}

vec3 agx_tonemap(vec3 val) {
    const mat3 agx_mat = mat3(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104
    );
    const mat3 agx_mat_inv = mat3(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116
    );
    vec3 v = agx_mat * max(val, vec3(1e-6));
    v = clamp(log2(v), -12.47393, 4.026069);
    v = (v - (-12.47393)) / (4.026069 - (-12.47393));
    v = agx_default_contrast_approx(v);
    v = agx_mat_inv * v;
    // AgX Punchy botanical look (agx_default_contrast_approx ALREADY outputs display sRGB — NEVER double-gamma!)
    v = clamp(v, vec3(0.0), vec3(1.0));
    v = pow(v, vec3(1.16));
    float l = dot(v, vec3(0.2126, 0.7152, 0.0722));
    v = mix(vec3(l), v, 1.18);
    return clamp(v, 0.0, 1.0);
}

float d_ggx(float ndh, float a2) {
    float d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / max(PI_PBR * d * d, 1e-5);
}

float g_smith(float ndv, float ndl, float r) {
    float k = (r + 1.0) * (r + 1.0) * 0.125;
    float gv = ndv / max(ndv * (1.0 - k) + k, 1e-5);
    float gl = ndl / max(ndl * (1.0 - k) + k, 1e-5);
    return gv * gl;
}

void main() {
    vec4 tex = texture(u_tex, v_uv);
    if (u_alpha_test != 0 && u_wire_override == 0 && tex.a < 0.40) {
        discard;
    }
    if (u_wire_override != 0) {
        frag_color = vec4(0.86, 0.90, 0.96, 0.78);
        return;
    }

    int eff_mode = u_mode;
    if (u_split_on != 0 && gl_FragCoord.x > u_split_x_px) {
        eff_mode = u_mode_right;
    }

    vec3 Ng = normalize(v_norm);
    // Preserve transferred spherical crown normals on alpha-tested foliage cards
    if (!gl_FrontFacing && u_alpha_test == 0) Ng = -Ng;
    vec3 N = perturb_normal(Ng, v_world_pos, v_uv);
    vec3 L = normalize(u_sun_dir);
    vec3 V = normalize(u_eye - v_world_pos);
    vec3 H = normalize(L + V);
    float ndl = max(dot(N, L), 0.0);
    float wrap = max((dot(N, L) + 0.44) / 1.44, 0.0);
    float hemi = 0.5 + 0.5 * N.y;
    vec3 sky_amb = pow(max(u_ambient_color, vec3(0.01)), vec3(2.2));
    // Calibrated photographic outdoor daylight IBL (rich cool-sky shadows + clean highlight roll-off!)
    vec3 env_down = sample_sky_ibl(normalize(vec3(N.x * 0.4, -0.75, N.z * 0.4)), L, u_env_style);
    vec3 env_up = sample_sky_ibl(normalize(vec3(N.x * 0.65, max(N.y, 0.0) + 0.55, N.z * 0.65)), L, u_env_style);
    float amb_scale = (u_env_style == 4) ? 0.22 : (u_env_style >= 0 ? 0.38 : 0.42);
    vec3 env_amb = mix(env_down, env_up, hemi) * amb_scale + sky_amb * 0.08;
    float ao = clamp(v_wind.a, 0.18, 1.0);

    if (eff_mode == 2) { frag_color = vec4(v_wind.x, v_wind.y, v_wind.z, 1.0); return; }
    if (eff_mode == 4) { frag_color = vec4(N * 0.5 + 0.5, 1.0); return; }
    if (eff_mode == 5) { frag_color = vec4(vec3(ao), 1.0); return; }
    if (eff_mode == 6) {
        vec2 c = floor(v_uv * 10.0);
        float chk = mod(c.x + c.y, 2.0);
        vec3 uvc = mix(vec3(0.16, 0.22, 0.30), vec3(0.86, 0.90, 0.96), chk);
        uvc = mix(uvc, vec3(fract(v_uv.x), fract(v_uv.y), 0.35), 0.35);
        frag_color = vec4(uvc * (0.55 + 0.45 * ndl), 1.0);
        return;
    }

    float shadow = sample_shadow_pcf(v_shadow_pos, ndl);
    // Allow genuine glossy waxy cuticle roughness down to 0.06 (Monstera, Rose foliage, Tomato skin!)
    float rough = clamp(texture(u_rough_tex, v_uv).r, 0.06, 0.98);
    float trans = texture(u_trans_tex, v_uv).r;

    // Proper sRGB -> Linear decode
    vec3 tex_lin = pow(max(tex.rgb, vec3(0.0001)), vec3(2.2));
    vec3 vc_lin = pow(max(v_color.rgb, vec3(0.0001)), vec3(2.2));
    vec3 sun_lin = pow(max(u_sun_color, vec3(0.01)), vec3(2.2));

    vec3 albedo;
    if (eff_mode == 0 || u_has_tex == 0) {
        albedo = vc_lin;
    } else {
        albedo = tex_lin * mix(vec3(1.0), vc_lin, clamp(u_tint_weight, 0.0, 1.0));
    }

    // Subtle organic world-space chlorophyll / petal micro-variation + procedural epidermal micro-relief!
    float ov1 = organic_var(v_world_pos * 5.2 + vec3(v_wind.x * 7.0));
    float ov2 = organic_var(v_world_pos * 26.0 + vec3(3.1, 7.4, 1.9));
    float ov3 = organic_var(v_world_pos * 96.0 + vec3(9.2, 1.7, 5.3));
    float ov_micro = organic_var(v_world_pos * 185.0 + vec3(1.4, 8.3, 4.2));
    float lum_jitter = 0.91 + 0.17 * ov1 + 0.07 * (ov2 - 0.5) + 0.03 * (ov3 - 0.5);
    vec3 hue_jitter = mix(vec3(0.95, 1.03, 0.96), vec3(1.05, 0.98, 0.95), ov1);
    albedo *= lum_jitter * hue_jitter;
    rough = clamp(rough + (ov2 - 0.5) * 0.10 + (ov3 - 0.5) * 0.05, 0.05, 0.98);

    // High-frequency procedural epidermal micro-normal perturbation on untextured sculpted botanicals
    // (adds authentic organic farina grain, fibrous mushroom stipe texture, and subtle fruit skin micro-bump!)
    if (u_has_tex == 0 && u_has_normal == 0) {
        float h_m = ov3 * 0.55 + ov_micro * 0.45;
        vec3 dpdx = dFdx(v_world_pos);
        vec3 dpdy = dFdy(v_world_pos);
        float dhdx = dFdx(h_m);
        float dhdy = dFdy(h_m);
        vec3 micro_g = dpdx * dhdx + dpdy * dhdy;
        float glen = length(micro_g);
        if (glen > 1e-6) {
            N = normalize(N - (micro_g / max(glen, 1e-4)) * 0.085);
        }
    }

    bool is_foliage = (u_alpha_test != 0 || u_double_sided != 0);
    // Glossy fruits & viscid Amanita caps (red/orange/chartreuse untextured sculpted fruit/cap cuticle)
    bool is_waxy_fruit = (!is_foliage && u_has_tex == 0 && ((albedo.r > albedo.g * 1.55 && albedo.r > 0.10) || (albedo.r > 0.14 && albedo.g > 0.20 && albedo.b < 0.03)));
    // Fleshy glaucous succulent leaves (Echeveria dusty sage-blue-green untextured solid rosettes)
    bool is_glaucous = (!is_foliage && !is_waxy_fruit && u_has_tex == 0 && albedo.g > 0.10 && albedo.b > 0.07 && albedo.g >= albedo.r * 0.96 && albedo.g < 0.52);
    if (is_waxy_fruit) {
        // Ultra-taut mirror-gloss tomato skin & wet viscid Amanita cap reflecting crisp HDR sky windows!
        rough = clamp(0.065 + (ov2 - 0.5) * 0.055, 0.045, 0.15);
    } else if (is_glaucous) {
        // Blotchy organic epicuticular farina wax: powdery matte patches vs softly rubbed waxy sheen!
        rough = clamp(mix(0.32, 0.80, smoothstep(0.22, 0.78, ov1 * 0.70 + ov2 * 0.30)), 0.28, 0.86);
    }

    float nv = max(is_foliage ? abs(dot(N, V)) : max(dot(N, V), 0.0), 0.02);
    float nh = max(dot(N, H), 0.0);
    float vh = max(dot(V, H), 0.0);
    float diff = is_foliage ? wrap : max((dot(N, L) + 0.16) / 1.16, 0.0);
    float eff_shadow = is_foliage ? mix(0.28, 1.0, shadow) : mix(0.18, 1.0, shadow);

    // Cook-Torrance GGX Microfacet Specular + Dielectric Schlick Fresnel (F0 = 0.04)
    float a = rough * rough;
    float a2 = max(a * a, 0.0007);
    float F0 = 0.04;
    float F = F0 + (1.0 - F0) * pow(1.0 - vh, 5.0);
    float D = d_ggx(nh, a2);
    float G = g_smith(nv, max(ndl, 0.02), rough);
    float ggx = (D * G * F) / max(4.0 * nv * max(ndl, 0.02), 0.03);

    // Physically dielectric dual-lobe waxy botanical clearcoat + calibrated HDR sky reflection (NO chalky white or navy-blue washout!)
    vec3 R_env = reflect(-V, N);
    vec3 sky_base = sample_sky_ibl(R_env, L, u_env_style);
    float sky_boost = mix(1.0, 1.35, smoothstep(0.10, 0.72, R_env.y));
    vec3 sky_refl = sky_base * sky_boost;
    float cc_weight = smoothstep(0.36, 0.08, rough) * (is_waxy_fruit ? 1.45 : 0.88);
    float cc_d = d_ggx(nh, 0.0042);
    float cc_f = 0.04 + 0.96 * pow(1.0 - vh, 5.0);
    float cc_spec = clamp(cc_d * cc_f * 0.24, 0.0, 4.4) * cc_weight;
    float F_env = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
    float refl_gloss = (1.0 - rough) * (1.0 - rough);
    float refl_mult = is_waxy_fruit ? 1.15 : 0.72;
    vec3 env_specular = sky_refl * F_env * refl_gloss * refl_mult * (0.35 + 0.65 * ao);

    // Frosty crystalline epidermal petal sparkle (signature Phalaenopsis orchid micro-cell shimmer!)
    float bright_petal = smoothstep(0.42, 0.78, dot(albedo, vec3(0.3, 0.6, 0.1))) * (is_foliage ? 1.0 : 0.0);
    float cell_glint = pow(organic_var(v_world_pos * 265.0 + V * 4.0), 7.5) * bright_petal * (0.35 + 0.65 * wrap) * (0.35 + 0.65 * eff_shadow);
    vec3 specular = sun_lin * (clamp(ggx, 0.0, 3.8) * 0.85 + cc_spec + cell_glint * 2.8) * ndl * eff_shadow + env_specular;

    // Hue-Preserving Dual-Lobe Botanical Subsurface Scattering (luminous backlit petals, chlorophyll leaves, fleshy fruits & jade succulents!)
    vec3 sss = vec3(0.0);
    if (is_foliage) {
        float is_green = smoothstep(0.04, 0.16, albedo.g - max(albedo.r, albedo.b));
        vec3 leaf_sss_mul = vec3(1.24, 1.38, 0.52);
        vec3 petal_sss_mul = vec3(1.22, 1.15, 1.13);
        vec3 sss_tint = albedo * mix(petal_sss_mul, leaf_sss_mul, is_green);

        float back = pow(clamp(dot(V, -L + N * 0.28), 0.0, 1.0), 2.3);
        float side_trans = pow(clamp(1.0 - nv, 0.0, 1.0), 1.9) * (0.38 + 0.62 * wrap);
        float sss_amt = (0.36 + 0.64 * trans) * (0.35 + 0.65 * shadow);
        vec3 bounce = sss_tint * (0.07 + 0.13 * trans) * (0.42 + 0.58 * hemi);
        sss = sss_tint * sun_lin * ((back * 2.35 + side_trans * 0.48) * sss_amt) + bounce;
    } else if (is_waxy_fruit) {
        float back = pow(clamp(dot(V, -L + N * 0.35), 0.0, 1.0), 2.2);
        float edge_glow = pow(1.0 - nv, 2.4) * (0.28 + 0.72 * ndl);
        sss = albedo * vec3(1.45, 0.84, 0.55) * sun_lin * ((back * 0.55 + edge_glow * 0.20) * (0.38 + 0.62 * shadow));
    } else if (is_glaucous) {
        // Juicy water-rich fleshy Echeveria leaf subsurface translucency along thin margins & backlit tips!
        float back = pow(clamp(dot(V, -L + N * 0.30), 0.0, 1.0), 2.0);
        float thin_rim = pow(1.0 - nv, 2.0) * (0.42 + 0.58 * max(dot(N, L), 0.0));
        vec3 jade_sss = mix(albedo * vec3(1.30, 1.62, 0.86), vec3(0.54, 0.84, 0.34), 0.35);
        sss = jade_sss * sun_lin * ((back * 0.95 + thin_rim * 0.56) * (0.40 + 0.60 * shadow));
    }

    // Soft velvety microfiber grazing sheen (rose petals) + powdery glaucous succulent farina bloom
    float velvet = pow(1.0 - nv, 2.5) * smoothstep(0.26, 0.76, rough) * 0.18 * (0.38 + 0.62 * hemi) * eff_shadow;
    float farina = is_glaucous ? (pow(1.0 - nv, 1.9) * smoothstep(0.32, 0.78, rough) * 0.24 * (0.45 + 0.55 * hemi)) : 0.0;
    vec3 velvet_col = mix(albedo * 1.72 + vec3(0.025), sun_lin, 0.24);
    vec3 farina_col = vec3(0.72, 0.82, 0.80);

    // Warm multi-bounce crevice GI
    float ao_sculpt = pow(ao, 1.30);
    vec3 ao_col = mix(pow(max(albedo, vec3(0.008)), vec3(1.50)) * 0.44 + vec3(0.04), vec3(1.0), ao_sculpt);
    vec3 lit = albedo * (env_amb * (0.44 + 0.56 * ao_col) + sun_lin * diff * eff_shadow * 2.55 * ao_col)
             + sss * (0.45 + 0.55 * ao)
             + specular * (0.40 + 0.60 * ao)
             + velvet_col * velvet * ao
             + farina_col * farina * ao;

    if (u_hdr_out != 0) {
        frag_color = vec4(max(lit, vec3(0.0)), 1.0);
        return;
    }
    // AgX already outputs display sRGB — output directly (ZERO double-gamma!)
    frag_color = vec4(agx_tonemap(lit * 1.15), 1.0);
}
"#;

/// Natural continuous out-of-focus photographic environment dome (ZERO fake stamped bokeh discs —
/// real optical bokeh comes physically from 32-sample thin-lens aperture accumulation over real 3D scenery!).
const PHOTO_BG_FS: &str = r#"#version 330 core
in vec2 v_uv;
uniform int u_bg_style;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_right;
uniform vec3 u_cam_up;
uniform vec3 u_cam_fwd;
uniform float u_tan_half_fov;
uniform float u_seed;
out vec4 frag_color;

float h21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = h21(i);
    float b = h21(i + vec2(1.0, 0.0));
    float c = h21(i + vec2(0.0, 1.0));
    float d = h21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fbm2(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * vnoise(p);
        p = p * 2.04 + vec2(7.3, 13.1);
        a *= 0.5;
    }
    return v;
}

void main() {
    vec2 ndc = v_uv * 2.0 - 1.0;
    vec3 rd = normalize(u_cam_fwd + (u_cam_right * ndc.x + u_cam_up * ndc.y) * u_tan_half_fov);
    float az = atan(rd.z, rd.x);
    float el = rd.y;
    float y = clamp(v_uv.y, 0.0, 1.0);

    vec2 wp = vec2(az * 2.6 + u_seed * 3.1, el * 4.2 + u_seed * 1.7);
    float n1 = fbm2(wp + vec2(fbm2(wp * 1.5), fbm2(wp * 1.5 + 4.3)) * 0.62);
    float n2 = fbm2(wp * 2.3 + vec2(9.7, 3.4));
    float sun_glow = pow(max(dot(rd, normalize(u_sun_dir)), 0.0), 6.0);
    vec3 col;

    if (u_bg_style == 1) {
        // Deep woodland forest understory: dark out-of-focus tree trunks, warm dappled fern canopy & bright backlit sky gaps!
        float trunk_band = smoothstep(0.24, 0.74, vnoise(vec2(az * 9.5 + u_seed * 2.7, el * 0.70)));
        vec3 humus_low = vec3(0.032, 0.026, 0.016);
        vec3 deep_pine = vec3(0.022, 0.042, 0.016);
        vec3 moss_dapple = vec3(0.095, 0.155, 0.048);
        vec3 bright_sky_gap = vec3(0.88, 0.96, 0.84);
        col = mix(deep_pine, moss_dapple, smoothstep(0.18, 0.84, n1));
        col *= mix(0.32, 1.15, trunk_band);
        col = mix(humus_low, col, smoothstep(-0.24, 0.14, el));
        // High-contrast sunlit sky holes peeking organically through out-of-focus forest canopy
        float gap = smoothstep(0.60, 0.86, n2 * 0.65 + clamp(el * 1.6 + 0.30, 0.0, 1.0) * 0.45) * smoothstep(0.02, 0.35, el + 0.12);
        col = mix(col, bright_sky_gap, gap * 0.82);
    } else if (u_bg_style == 2) {
        // Lush sunlit tropical conservatory / botanical garden foliage depth (NEVER a blank grey wall!)
        vec3 warm_earth = vec3(0.048, 0.038, 0.026);
        vec3 deep_canopy = vec3(0.028, 0.072, 0.024);
        vec3 sunlit_fronds = vec3(0.145, 0.255, 0.085);
        vec3 window_glow = vec3(0.82, 0.90, 0.86);
        col = mix(deep_canopy, sunlit_fronds, smoothstep(0.18, 0.84, n1));
        col = mix(warm_earth, col, smoothstep(-0.28, 0.08, el));
        float pane_light = smoothstep(0.54, 0.88, n2 * 0.62 + y * 0.48);
        col = mix(col, window_glow, pane_light * 0.72);
    } else if (u_bg_style == 3) {
        // Crisp sunlit summer meadow & rich cobalt-blue sky with dappled bright sunlit cloud glow!
        vec3 deep_field = vec3(0.036, 0.082, 0.016);
        vec3 sunlit_field = vec3(0.175, 0.285, 0.052);
        vec3 horizon_haze = vec3(0.64, 0.78, 0.92);
        vec3 summer_sky = vec3(0.18, 0.46, 0.92);
        vec3 field = mix(deep_field, sunlit_field, smoothstep(0.16, 0.80, n1));
        float sky_t = smoothstep(-0.08, 0.20, el + (n2 - 0.5) * 0.09);
        vec3 sky = mix(horizon_haze, summer_sky, smoothstep(0.02, 0.55, max(el, 0.0)));
        float cloud = smoothstep(0.55, 0.86, n1) * 0.38;
        sky = mix(sky, vec3(0.95, 0.97, 1.0), cloud);
        col = mix(field, sky, sky_t) + vec3(0.58, 0.52, 0.32) * sun_glow * sky_t;
    } else if (u_bg_style == 4) {
        // Low-key dramatic fine-art macro studio (deep velvety obsidian-black with subtle warm optical falloff)
        float radial = 1.0 - smoothstep(0.04, 0.82, length(v_uv - vec2(0.50, 0.46)));
        col = mix(vec3(0.0012, 0.0012, 0.0015), vec3(0.012, 0.011, 0.014), radial);
    } else {
        // High-contrast sunlit garden depth: deep rich shaded shrubbery + warm sunlit leaf highlights + crisp bright sky gaps!
        vec3 earth_low = vec3(0.038, 0.030, 0.020);
        vec3 hedge_sh = vec3(0.022, 0.054, 0.016);
        vec3 hedge_sun = vec3(0.145, 0.245, 0.058);
        vec3 sky_gap = vec3(0.84, 0.90, 0.92);
        col = mix(hedge_sh, hedge_sun, smoothstep(0.18, 0.82, n1));
        col = mix(earth_low, col, smoothstep(-0.28, 0.08, el));
        float top_sky = smoothstep(0.56, 0.88, n2 * 0.62 + y * 0.45);
        col = mix(col, sky_gap, top_sky * 0.74) + vec3(0.35, 0.32, 0.20) * sun_glow * top_sky;
    }

    frag_color = vec4(max(col, vec3(0.0)), 1.0);
}
"#;

/// Organic undulating soil/moss ground plane for photorealistic ground contact & shadow catching.
const PHOTO_GROUND_VS: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec2 a_uv;
uniform mat4 u_vp;
uniform mat4 u_light_vp;
uniform float u_scale;
out vec3 v_world_pos;
out vec3 v_norm;
out vec2 v_uv;
out vec4 v_shadow_pos;
void main() {
    vec3 wp = vec3(a_pos.x * u_scale, a_pos.y * (u_scale * 0.06), a_pos.z * u_scale);
    v_world_pos = wp;
    v_norm = normalize(a_norm);
    v_uv = a_uv * max(u_scale * 2.4, 2.2);
    v_shadow_pos = u_light_vp * vec4(wp, 1.0);
    gl_Position = u_vp * vec4(wp, 1.0);
}
"#;

const PHOTO_GROUND_FS: &str = r#"#version 330 core
in vec3 v_world_pos;
in vec3 v_norm;
in vec2 v_uv;
in vec4 v_shadow_pos;

uniform sampler2D u_tex;
uniform sampler2D u_normal_tex;
uniform sampler2D u_rough_tex;
uniform sampler2D u_shadow_map;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_ambient_color;
uniform vec3 u_eye;
uniform float u_radius;
uniform float u_plant_rad;
uniform int u_env_style;

out vec4 frag_color;

float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

float sample_shadow(vec4 sp) {
    vec3 proj = sp.xyz / max(sp.w, 1e-4) * 0.5 + 0.5;
    if (proj.z > 0.999 || proj.x < 0.01 || proj.x > 0.99 || proj.y < 0.01 || proj.y > 0.99) return 1.0;
    vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
    float phi0 = ign(gl_FragCoord.xy) * 6.2831853;
    float vis = 0.0;
    for (int i = 0; i < 16; i++) {
        float r = sqrt((float(i) + 0.5) / 16.0) * 2.4;
        float th = float(i) * 2.3999632 + phi0;
        float d = texture(u_shadow_map, proj.xy + vec2(cos(th), sin(th)) * r * texel).r;
        vis += (proj.z - 0.0012 <= d) ? 1.0 : 0.22;
    }
    return vis / 16.0;
}

void main() {
    float dist = length(v_world_pos.xz);
    float fade = 1.0 - smoothstep(u_radius * 0.52, u_radius * 0.98, dist);
    if (fade <= 0.003) discard;

    // Triple-scale rotated UV blending eliminates visible soil/moss tiling completely!
    vec2 uv2 = vec2(v_uv.x * 0.37 + v_uv.y * 0.21, -v_uv.x * 0.21 + v_uv.y * 0.37) + vec2(0.31, 0.67);
    vec2 uv3 = vec2(v_uv.x * 1.73 - v_uv.y * 0.89,  v_uv.x * 0.89 + v_uv.y * 1.73) + vec2(0.57, 0.19);
    vec3 t1 = pow(max(texture(u_tex, v_uv).rgb, vec3(0.001)), vec3(2.2));
    vec3 t2 = pow(max(texture(u_tex, uv2).rgb, vec3(0.001)), vec3(2.2));
    vec3 t3 = pow(max(texture(u_tex, uv3).rgb, vec3(0.001)), vec3(2.2));
    vec3 tex_lin = mix(mix(t1, t2, 0.44), t3, 0.24);

    vec3 nm1 = texture(u_normal_tex, v_uv).xyz * 2.0 - 1.0;
    vec3 nm2 = texture(u_normal_tex, uv2).xyz * 2.0 - 1.0;
    vec3 nm = normalize(nm1 * 0.65 + nm2 * 0.45);
    vec3 N = normalize(vec3(nm.x * 0.88 + v_norm.x, max(nm.z, 0.35), nm.y * 0.88 + v_norm.z));
    float rough = clamp(texture(u_rough_tex, v_uv).r, 0.78, 0.98);
    vec3 L = normalize(u_sun_dir);
    vec3 V = normalize(u_eye - v_world_pos);
    vec3 H = normalize(L + V);
    float ndl = max(dot(N, L), 0.0);
    float sh = sample_shadow(v_shadow_pos);
    // Natural root/stem contact ambient occlusion right beneath the specimen
    float contact_ao = 1.0 - exp(-dist * dist / max(u_plant_rad * u_plant_rad * 0.42, 0.012)) * 0.56;
    vec3 sun_lin = pow(max(u_sun_color, vec3(0.01)), vec3(2.2));
    vec3 amb_lin = pow(max(u_ambient_color, vec3(0.01)), vec3(2.2));
    // Natural sunlit outdoor sky fill on soil/moss (mid-tone daylight garden loam — NEVER pitch-black void!)
    vec3 sky_fill = (u_env_style == 2) ? vec3(0.44, 0.48, 0.50)
                  : (u_env_style == 3) ? vec3(0.42, 0.50, 0.56)
                  : (u_env_style == 1) ? vec3(0.32, 0.38, 0.30)
                  :                      vec3(0.38, 0.44, 0.46);
    vec3 total_amb = sky_fill * 0.85 + amb_lin * 0.32;
    float spec = pow(max(dot(N, H), 0.0), mix(12.0, 3.0, rough)) * (1.0 - rough) * 0.025 * sh * ndl;
    vec3 lit = tex_lin * (total_amb * contact_ao + sun_lin * ndl * mix(0.34, 1.0, sh) * 1.95 * contact_ao) + sun_lin * spec;
    frag_color = vec4(max(lit, vec3(0.0)), fade);
}
"#;

/// Additive multi-sample HDR accumulator + 512-tap integrated Ground-Truth Screen-Space Contact AO (GTAO)!
/// Across 64 rotated samples, 8 depth-horizon taps/sample yield noise-free physical contact shadowing + warm multi-bounce color bleed!
const PHOTO_ACCUM_FS: &str = r#"#version 330 core
in vec2 v_uv;
uniform sampler2D u_sample;
uniform sampler2D u_depth;
uniform vec2 u_inv_size;
uniform float u_near;
uniform float u_far;
uniform float u_sample_phi;
out vec4 frag_color;

float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

float lin_z(float z) {
    float ndc = z * 2.0 - 1.0;
    return (2.0 * u_near * u_far) / max(u_far + u_near - ndc * (u_far - u_near), 1e-4);
}

void main() {
    vec3 col = texture(u_sample, v_uv).rgb;
    float raw_d = texture(u_depth, v_uv).r;
    if (raw_d < 0.9998) {
        float cz = lin_z(raw_d);
        float max_range = clamp(cz * 0.095, 0.012, 0.35);
        float phi0 = (ign(gl_FragCoord.xy) + u_sample_phi) * 6.2831853;
        float occ = 0.0;
        for (int i = 0; i < 8; i++) {
            float th = phi0 + float(i) * 0.78539816;
            float r_px = mix(3.5, 19.0, fract(float(i) * 0.6180339 + u_sample_phi));
            vec2 suv = clamp(v_uv + vec2(cos(th), sin(th)) * r_px * u_inv_size, vec2(0.001), vec2(0.999));
            float sz = lin_z(texture(u_depth, suv).r);
            float dz = cz - sz; // positive when neighbor is closer (occluder!)
            float range_w = smoothstep(max_range, max_range * 0.14, abs(dz));
            float hit = smoothstep(cz * 0.0022, max_range * 0.36, dz) * range_w;
            occ += hit;
        }
        float ssao = clamp(1.0 - (occ / 8.0) * 0.72, 0.34, 1.0);
        // Warm multi-bounce local albedo bleed inside crevices (rich ruby rose folds, jade rosette pockets — NEVER grey mud!)
        vec3 bounce_col = col * (col * 0.42 + vec3(0.32));
        col = mix(bounce_col, col, ssao);
    }
    frag_color = vec4(max(col, vec3(0.0)), 1.0);
}
"#;

/// Physical multi-sample camera resolve: divide by N samples -> subtle DSLR lens vignette -> AgX Punchy display sRGB -> ISO-200 micro-grain.
/// ZERO z-buffer DoF edge halos because depth-of-field & 32x SSAA are optically integrated during rendering!
const PHOTO_POST_FS: &str = r#"#version 330 core
in vec2 v_uv;
uniform sampler2D u_accum;
uniform float u_inv_samples;
out vec4 frag_color;

float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

vec3 agx_curve(vec3 x) {
    vec3 x2 = x * x;
    vec3 x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

vec3 agx_tonemap(vec3 val) {
    const mat3 m1 = mat3(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104
    );
    const mat3 m2 = mat3(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116
    );
    vec3 v = m1 * max(val, vec3(1e-6));
    v = (clamp(log2(v), -12.47393, 4.026069) + 12.47393) / 16.5;
    v = clamp(m2 * agx_curve(v), vec3(0.0), vec3(1.0));
    // Natural photographic AgX display sRGB contrast (NO double gamma!)
    v = pow(v, vec3(1.10));
    float l = dot(v, vec3(0.2126, 0.7152, 0.0722));
    v = mix(vec3(l), v, 1.12);
    return clamp(v, 0.0, 1.0);
}

void main() {
    vec3 col = texture(u_accum, v_uv).rgb * u_inv_samples;

    // Gentle authentic DSLR full-frame optical vignette
    vec2 vc = v_uv - 0.5;
    float vig = 1.0 - dot(vc, vc) * 0.24;
    col *= clamp(vig, 0.78, 1.0);

    // AgX Filmic tone mapping directly to display sRGB
    vec3 srgb = agx_tonemap(col * 1.16);

    // Subtle authentic ISO-200 photographic sensor luminance grain
    float g1 = ign(gl_FragCoord.xy * 1.37) - 0.5;
    float g2 = ign(gl_FragCoord.xy * 2.13 + vec2(17.3, 9.1)) - 0.5;
    float grain = (g1 * 0.65 + g2 * 0.35) * 0.018 * (0.45 + 0.55 * (1.0 - dot(srgb, vec3(0.333))));
    frag_color = vec4(clamp(srgb + vec3(grain), 0.0, 1.0), 1.0);
}
"#;

const SHADOW_VS: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 2) in vec2 a_uv;
layout(location = 4) in vec4 a_wind;

uniform mat4 u_light_vp;
uniform mat4 u_model;
uniform float u_time;
uniform float u_wind_amp;
out vec2 v_uv;

void main() {
    vec3 p = a_pos;
    if (u_wind_amp > 0.001) {
        float phase = a_wind.x * 6.28318 + p.x * 0.7 + p.z * 0.5;
        p.x += sin(u_time * 1.45 + phase) * a_wind.y * 0.08 * u_wind_amp;
        p.z += cos(u_time * 0.85 + p.y * 0.35) * a_wind.y * 0.04 * u_wind_amp;
    }
    v_uv = a_uv;
    gl_Position = u_light_vp * u_model * vec4(p, 1.0);
}
"#;

const SHADOW_FS: &str = r#"#version 330 core
in vec2 v_uv;
uniform sampler2D u_tex;
uniform int u_alpha_test;
void main() {
    if (u_alpha_test != 0 && texture(u_tex, v_uv).a < 0.35) {
        discard;
    }
}
"#;

const GROUND_VS: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
uniform mat4 u_vp;
uniform mat4 u_light_vp;
out vec3 v_world_pos;
out vec4 v_shadow_pos;
void main() {
    v_world_pos = a_pos;
    v_shadow_pos = u_light_vp * vec4(a_pos, 1.0);
    gl_Position = u_vp * vec4(a_pos, 1.0);
}
"#;

const GROUND_FS: &str = r#"#version 330 core
in vec3 v_world_pos;
in vec4 v_shadow_pos;
uniform sampler2D u_shadow_map;
uniform float u_dark;
uniform float u_radius;
out vec4 frag_color;

void main() {
    float r = length(v_world_pos.xz) / max(u_radius, 1.0);
    float fade = 1.0 - smoothstep(0.55, 1.0, r);
    if (fade <= 0.001) discard;

    vec3 proj = v_shadow_pos.xyz / max(v_shadow_pos.w, 1e-4) * 0.5 + 0.5;
    float occ = 0.0;
    if (proj.x > 0.02 && proj.x < 0.98 && proj.y > 0.02 && proj.y < 0.98 && proj.z < 0.999) {
        vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
        for (int dy = -1; dy <= 1; dy++) {
            for (int dx = -1; dx <= 1; dx++) {
                float d = texture(u_shadow_map, proj.xy + vec2(dx, dy) * texel * 1.8).r;
                occ += (proj.z - 0.0015 > d) ? 1.0 : 0.0;
            }
        }
        occ /= 9.0;
    }
    // Soft radial contact shadow around trunk root + directional tree cast shadow
    float contact = exp(-dot(v_world_pos.xz, v_world_pos.xz) / max(u_radius * u_radius * 0.08, 0.15)) * 0.32;
    float alpha = clamp((occ * 0.36 + contact) * fade, 0.0, 0.52);
    vec3 scol = u_dark > 0.5 ? vec3(0.01, 0.02, 0.04) : vec3(0.08, 0.12, 0.20);
    frag_color = vec4(scol, alpha);
}
"#;

const LINE_VS: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_col;
uniform mat4 u_vp;
out vec3 v_col;
void main() {
    v_col = a_col;
    gl_Position = u_vp * vec4(a_pos, 1.0);
}
"#;

const LINE_FS: &str = r#"#version 330 core
in vec3 v_col;
out vec4 frag_color;
void main() {
    frag_color = vec4(v_col, 0.55);
}
"#;

unsafe fn compile_program(gl: &glow::Context, vs_src: &str, fs_src: &str) -> glow::Program {
    unsafe {
        let prog = gl.create_program().expect("create_program");
        let vs = gl.create_shader(glow::VERTEX_SHADER).expect("create vs");
        gl.shader_source(vs, vs_src);
        gl.compile_shader(vs);
        assert!(gl.get_shader_compile_status(vs), "VS compile error: {}", gl.get_shader_info_log(vs));

        let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("create fs");
        gl.shader_source(fs, fs_src);
        gl.compile_shader(fs);
        assert!(gl.get_shader_compile_status(fs), "FS compile error: {}", gl.get_shader_info_log(fs));

        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);
        assert!(gl.get_program_link_status(prog), "Program link error: {}", gl.get_program_info_log(prog));
        gl.detach_shader(prog, vs);
        gl.detach_shader(prog, fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        prog
    }
}

fn build_grid_vertices(dark: bool) -> Vec<f32> {
    let mut data = Vec::with_capacity(2048);
    let push_line = |buf: &mut Vec<f32>, a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        buf.extend_from_slice(&a);
        buf.extend_from_slice(&c);
        buf.extend_from_slice(&b);
        buf.extend_from_slice(&c);
    };
    let minor = if dark { [0.22, 0.28, 0.34] } else { [0.64, 0.70, 0.78] };
    let major = if dark { [0.34, 0.42, 0.50] } else { [0.46, 0.54, 0.64] };
    let axis_x = if dark { [0.82, 0.38, 0.44] } else { [0.78, 0.28, 0.32] };
    let axis_z = if dark { [0.38, 0.62, 0.90] } else { [0.20, 0.46, 0.80] };
    let axis_y = if dark { [0.28, 0.82, 0.58] } else { [0.12, 0.62, 0.38] };

    let extent = 6;
    for i in -extent..=extent {
        let f = i as f32;
        if i == 0 {
            push_line(&mut data, [-extent as f32, 0.0, 0.0], [extent as f32, 0.0, 0.0], axis_x);
            push_line(&mut data, [0.0, 0.0, -extent as f32], [0.0, 0.0, extent as f32], axis_z);
        } else {
            let col = if i % 2 == 0 { major } else { minor };
            push_line(&mut data, [f, 0.0, -extent as f32], [f, 0.0, extent as f32], col);
            push_line(&mut data, [-extent as f32, 0.0, f], [extent as f32, 0.0, f], col);
        }
    }

    // Vertical 1-meter reference scale pole
    let rx = -1.8;
    push_line(&mut data, [rx, 0.0, 0.0], [rx, 10.0, 0.0], axis_y);
    for m in 1..=10 {
        let ym = m as f32;
        let tick = if m % 2 == 0 { 0.16 } else { 0.09 };
        push_line(&mut data, [rx - tick, ym, 0.0], [rx + tick, ym, 0.0], axis_y);
    }
    data
}

unsafe fn create_pyramid_target(gl: &glow::Context, w: i32, h: i32, with_depth: bool) -> PyramidTarget {
    unsafe {
        let tex = gl.create_texture().expect("pyramid tex");
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        for level in 0..=5 {
            let lw = (w >> level).max(1);
            let lh = (h >> level).max(1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                level,
                glow::RGBA8 as i32,
                lw,
                lh,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
        }
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 5);

        let fbo = gl.create_framebuffer().expect("pyramid fbo");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);

        let depth_rb = if with_depth {
            let rb = gl.create_renderbuffer().expect("depth rb");
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(rb));
            Some(rb)
        } else {
            None
        };

        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        PyramidTarget { tex, fbo, depth_rb, w, h }
    }
}

unsafe fn destroy_pyramid_target(gl: &glow::Context, t: PyramidTarget) {
    unsafe {
        gl.delete_framebuffer(t.fbo);
        gl.delete_texture(t.tex);
        if let Some(rb) = t.depth_rb {
            gl.delete_renderbuffer(rb);
        }
    }
}

unsafe fn make_1x1_tex(gl: &glow::Context, rgba: [u8; 4]) -> glow::Texture {
    unsafe {
        let tex = gl.create_texture().expect("1x1 tex");
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            1,
            1,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&rgba)),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        tex
    }
}

fn build_human_silhouette_lines(x_off: f32, col: [f32; 3], buf: &mut Vec<f32>) {
    let mut ln = |a: [f32; 3], b: [f32; 3]| {
        buf.extend_from_slice(&a);
        buf.extend_from_slice(&col);
        buf.extend_from_slice(&b);
        buf.extend_from_slice(&col);
    };
    // Architectural 1.75m human figure silhouette standing at `(x_off, 0, 0)`
    // Legs (0.0 .. 0.90m)
    ln([x_off - 0.13, 0.0, 0.0], [x_off - 0.09, 0.88, 0.0]);
    ln([x_off + 0.13, 0.0, 0.0], [x_off + 0.09, 0.88, 0.0]);
    // Pelvis & torso (0.88 .. 1.44m)
    ln([x_off - 0.14, 0.88, 0.0], [x_off + 0.14, 0.88, 0.0]);
    ln([x_off - 0.14, 0.88, 0.0], [x_off - 0.21, 1.44, 0.0]);
    ln([x_off + 0.14, 0.88, 0.0], [x_off + 0.21, 1.44, 0.0]);
    ln([x_off - 0.21, 1.44, 0.0], [x_off + 0.21, 1.44, 0.0]);
    // Arms
    ln([x_off - 0.21, 1.44, 0.0], [x_off - 0.27, 0.86, 0.0]);
    ln([x_off + 0.21, 1.44, 0.0], [x_off + 0.27, 0.86, 0.0]);
    // Neck & head octagon (center y = 1.63m, top = 1.75m)
    ln([x_off, 1.44, 0.0], [x_off, 1.52, 0.0]);
    let hc = [x_off, 1.635, 0.0];
    let hr = 0.115f32;
    for i in 0..10 {
        let a0 = (i as f32 / 10.0) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / 10.0) * std::f32::consts::TAU;
        ln(
            [hc[0] + a0.cos() * hr * 0.85, hc[1] + a0.sin() * hr, 0.0],
            [hc[0] + a1.cos() * hr * 0.85, hc[1] + a1.sin() * hr, 0.0],
        );
    }
    // 1.75m height tick above head
    ln([x_off - 0.24, 1.75, 0.0], [x_off + 0.24, 1.75, 0.0]);
}

fn build_wire_box_lines(center: [f32; 3], half: [f32; 3], col: [f32; 3], buf: &mut Vec<f32>) {
    let mut ln = |a: [f32; 3], b: [f32; 3]| {
        buf.extend_from_slice(&a);
        buf.extend_from_slice(&col);
        buf.extend_from_slice(&b);
        buf.extend_from_slice(&col);
    };
    let x0 = center[0] - half[0];
    let x1 = center[0] + half[0];
    let y0 = center[1] - half[1];
    let y1 = center[1] + half[1];
    let z0 = center[2] - half[2];
    let z1 = center[2] + half[2];
    let corners = [
        [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1],
        [x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1],
    ];
    for &(a, b) in &[
        (0, 1), (1, 2), (2, 3), (3, 0),
        (4, 5), (5, 6), (6, 7), (7, 4),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ] {
        ln(corners[a], corners[b]);
    }
}

#[inline]
fn photo_ground_height_norm(x: f32, z: f32) -> f32 {
    let r2 = x * x + z * z;
    let mound = (-r2 * 1.4).exp() * 0.045;
    let bumps = (x * 5.2).sin() * (z * 4.7).cos() * 0.018
        + (x * 11.3 + z * 8.1).sin() * 0.008;
    mound + bumps - 0.018
}

fn build_photo_ground_disc(rings: usize, segs: usize) -> Vec<f32> {
    // Organic gently undulating soil/moss disc: [x, y, z, nx, ny, nz, u, v]
    let mut data = Vec::with_capacity(rings * segs * 6 * 8);
    let push_v = |buf: &mut Vec<f32>, x: f32, z: f32| {
        let y = photo_ground_height_norm(x, z);
        let eps = 0.025;
        let hx = photo_ground_height_norm(x + eps, z) - photo_ground_height_norm(x - eps, z);
        let hz = photo_ground_height_norm(x, z + eps) - photo_ground_height_norm(x, z - eps);
        let n = Vec3::new(-hx * 0.06, 2.0 * eps, -hz * 0.06).normalize_or(Vec3::Y);
        buf.extend_from_slice(&[x, y, z, n.x, n.y, n.z, x * 0.5 + 0.5, z * 0.5 + 0.5]);
    };
    for ir in 0..rings {
        let r0 = ir as f32 / rings as f32;
        let r1 = (ir + 1) as f32 / rings as f32;
        for is in 0..segs {
            let a0 = (is as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((is + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let (c0, s0) = (a0.cos(), a0.sin());
            let (c1, s1) = (a1.cos(), a1.sin());
            push_v(&mut data, r0 * c0, r0 * s0);
            push_v(&mut data, r1 * c0, r1 * s0);
            push_v(&mut data, r1 * c1, r1 * s1);
            push_v(&mut data, r0 * c0, r0 * s0);
            push_v(&mut data, r1 * c1, r1 * s1);
            push_v(&mut data, r0 * c1, r0 * s1);
        }
    }
    data
}

#[inline]
fn litter_hash(mut s: u32) -> f32 {
    s = s.wrapping_mul(747796405).wrapping_add(2891336453);
    let w = ((s >> ((s >> 28).wrapping_add(4))) ^ s).wrapping_mul(277803737);
    ((w >> 22) ^ w) as f32 / u32::MAX as f32
}

/// Build an irregular sculpted 3D pebble / humus clod / bark chip (12-tri octa-icosa prism) seated on ground height.
fn push_3d_pebble(
    verts: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    center: Vec3,
    scale: Vec3,
    rot: glam::Quat,
    col: [f32; 3],
    seed: u32,
) {
    let base_idx = verts.len() as u32;
    let pts: [Vec3; 8] = [
        Vec3::new(0.0,  0.82, 0.0),
        Vec3::new(1.0,  0.08, 0.0),
        Vec3::new(0.32, 0.14, 0.94),
        Vec3::new(-0.82, 0.12, 0.58),
        Vec3::new(-0.82, 0.04, -0.58),
        Vec3::new(0.32, 0.06, -0.94),
        Vec3::new(0.0, -0.55, 0.0),
        Vec3::new(0.45, 0.56, 0.35),
    ];
    for (i, &p0) in pts[0..7].iter().enumerate() {
        let j = 0.78 + 0.44 * litter_hash(seed.wrapping_add(i as u32 * 13));
        let lp = Vec3::new(p0.x * scale.x * j, p0.y * scale.y * j, p0.z * scale.z * j);
        let wp = center + rot * lp;
        let wn = (rot * p0.normalize_or(Vec3::Y)).normalize_or(Vec3::Y);
        let shade = if i == 6 { 0.48 } else if i == 0 { 1.0 } else { 0.78 };
        verts.push(Vertex {
            pos: wp.to_array(),
            normal: wn.to_array(),
            uv: [0.5, 0.5],
            color: [col[0] * shade, col[1] * shade, col[2] * shade, 1.0],
            wind: [litter_hash(seed), 0.0, 0.0, shade],
        });
    }
    // Outward-facing CCW winding around +Y (verified: (p2-p0)x(p1-p0) points +Y outward!)
    let tris: [[u32; 3]; 10] = [
        [0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 5, 4], [0, 1, 5],
        [6, 1, 2], [6, 2, 3], [6, 3, 4], [6, 4, 5], [6, 5, 1],
    ];
    for t in tris {
        indices.push(base_idx + t[0]);
        indices.push(base_idx + t[1]);
        indices.push(base_idx + t[2]);
    }
}

/// Build a slender curved 3D pine needle, twig, or sunlit meadow grass blade (multi-segment ribbon/prism).
fn push_3d_blade(
    verts: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    origin: Vec3,
    dir: Vec3,
    up_hint: Vec3,
    length: f32,
    width: f32,
    arch: f32,
    col_base: [f32; 3],
    col_tip: [f32; 3],
    segs: usize,
    seed: u32,
) {
    let base_idx = verts.len() as u32;
    let d = dir.normalize_or(Vec3::Y);
    let side = d.cross(up_hint).normalize_or(Vec3::X);
    let bend = side.cross(d).normalize_or(Vec3::Z);
    let ph = litter_hash(seed);
    for s in 0..=segs {
        let t = s as f32 / segs as f32;
        let w = width * (1.0 - t * 0.88);
        let along = d * (length * t) + bend * (arch * length * t * t);
        let center = origin + along;
        let tang = (d + bend * (2.0 * arch * t)).normalize_or(d);
        let n = side.cross(tang).normalize_or(Vec3::Y);
        let col = [
            col_base[0] + (col_tip[0] - col_base[0]) * t,
            col_base[1] + (col_tip[1] - col_base[1]) * t,
            col_base[2] + (col_tip[2] - col_base[2]) * t,
            1.0,
        ];
        let ao = 0.55 + 0.45 * t;
        for &sgn in &[-1.0_f32, 1.0_f32] {
            verts.push(Vertex {
                pos: (center + side * (sgn * w * 0.5)).to_array(),
                normal: n.to_array(),
                uv: [if sgn < 0.0 { 0.0 } else { 1.0 }, t],
                color: col,
                wind: [ph, 0.0, 0.0, ao],
            });
        }
    }
    for s in 0..segs {
        let r0 = base_idx + (s * 2) as u32;
        let r1 = r0 + 2;
        indices.extend_from_slice(&[r0, r0 + 1, r1 + 1, r0, r1 + 1, r1]);
    }
}

unsafe fn upload_litter_mesh(gl: &glow::Context, verts: &[Vertex], indices: &[u32], double_sided: bool) -> GpuSubMesh {
    unsafe {
        let stride = std::mem::size_of::<Vertex>() as i32;
        let vao = gl.create_vertex_array().expect("litter vao");
        let vbo = gl.create_buffer().expect("litter vbo");
        let ebo = gl.create_buffer().expect("litter ebo");
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(verts), glow::STATIC_DRAW);
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(indices), glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 24);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, stride, 32);
        gl.enable_vertex_attrib_array(4);
        gl.vertex_attrib_pointer_f32(4, 4, glow::FLOAT, false, stride, 48);
        gl.bind_vertex_array(None);
        GpuSubMesh {
            vao,
            vbo,
            ebo,
            index_count: indices.len() as i32,
            base_color: [1.0, 1.0, 1.0],
            tex_diffuse: None,
            tex_normal: None,
            tex_roughness: None,
            tex_translucency: None,
            alpha_test: false,
            double_sided,
        }
    }
}

/// Real 3D garden/conservatory fine organic ground micro-ecology: fine natural 2-5mm soil crumbs & wispy low moss/clover
/// micro-sprigs (ZERO giant brown origami wedges and ZERO low-poly white pentagon rocks!).
unsafe fn build_litter_pebbles(gl: &glow::Context) -> GpuSubMesh {
    let mut verts = Vec::with_capacity(680 * 10);
    let mut indices = Vec::with_capacity(680 * 30);
    // 480 fine tiny natural garden soil crumbs & mineral grit (2-5mm realistic grain scale!)
    for i in 0..480u32 {
        let s = i.wrapping_mul(97).wrapping_add(11);
        let r = 0.03 + 0.80 * litter_hash(s).sqrt();
        let th = litter_hash(s + 1) * std::f32::consts::TAU;
        let x = r * th.cos();
        let z = r * th.sin();
        let y = photo_ground_height_norm(x, z) * 0.06;
        let rad = 0.0018 + 0.0026 * litter_hash(s + 3);
        let v = 0.22 + 0.20 * litter_hash(s + 4);
        let rot = glam::Quat::from_euler(
            glam::EulerRot::YXZ,
            litter_hash(s + 7) * std::f32::consts::TAU,
            (litter_hash(s + 8) - 0.5) * 0.35,
            (litter_hash(s + 9) - 0.5) * 0.35,
        );
        push_3d_pebble(
            &mut verts, &mut indices,
            Vec3::new(x, y + rad * 0.20, z),
            Vec3::new(rad * 1.15, rad * 0.42, rad * 0.85),
            rot,
            [v * 1.18, v * 0.94, v * 0.72],
            s + 23,
        );
    }
    // 180 fine delicate muted olive-sage micro-moss sprigs tucked subtly along the soil bed
    for i in 0..180u32 {
        let s = i.wrapping_mul(211).wrapping_add(881);
        let r = 0.09 + 0.78 * litter_hash(s).sqrt();
        let th = litter_hash(s + 1) * std::f32::consts::TAU;
        let x = r * th.cos();
        let z = r * th.sin();
        let y = photo_ground_height_norm(x, z) * 0.06;
        let yaw = litter_hash(s + 2) * std::f32::consts::TAU;
        let lean = 0.42 + 0.45 * litter_hash(s + 3);
        let dir = Vec3::new(yaw.cos() * lean, 0.78, yaw.sin() * lean).normalize();
        let len = 0.008 + 0.012 * litter_hash(s + 4);
        let w = 0.0018 + 0.0014 * litter_hash(s + 5);
        let g = 0.20 + 0.14 * litter_hash(s + 6);
        push_3d_blade(
            &mut verts, &mut indices,
            Vec3::new(x, y, z), dir, Vec3::new(-yaw.sin(), 0.0, yaw.cos()), len, w,
            0.24 + 0.20 * litter_hash(s + 7),
            [g * 0.58, g * 0.88, g * 0.36],
            [g * 0.88, g * 1.20, g * 0.44],
            3, s + 31,
        );
    }
    unsafe { upload_litter_mesh(gl, &verts, &indices, true) }
}

/// Real 3D woodland forest floor carpet: ~1,450 dense ultra-fine feathery bryophyte moss shoots + 360 slender curved
/// dark-russet pine needles & fine twigs (ZERO giant low-poly origami orange leaf shards!).
unsafe fn build_litter_forest(gl: &glow::Context) -> GpuSubMesh {
    let mut verts = Vec::with_capacity(1820 * 10);
    let mut indices = Vec::with_capacity(1820 * 30);
    // 1,450 dense feathery 3D olive-emerald & sunlit golden-tip bryophyte moss shoots carpeting the forest floor!
    for i in 0..1450u32 {
        let s = i.wrapping_mul(193).wrapping_add(701);
        let r = 0.02 + 0.78 * litter_hash(s).sqrt();
        let th = litter_hash(s + 1) * std::f32::consts::TAU;
        let x = r * th.cos();
        let z = r * th.sin();
        let y = photo_ground_height_norm(x, z) * 0.06;
        let yaw = litter_hash(s + 2) * std::f32::consts::TAU;
        let lean = 0.22 + 0.52 * litter_hash(s + 3);
        let dir = Vec3::new(yaw.cos() * lean, 0.90, yaw.sin() * lean).normalize();
        let len = 0.008 + 0.016 * litter_hash(s + 4);
        let w = 0.0020 + 0.0018 * litter_hash(s + 5);
        let v = litter_hash(s + 6);
        let dry = if v > 0.84 { 1.0 } else { 0.0 };
        let cb = if dry > 0.5 { [0.28, 0.20, 0.09] } else { [0.14 + 0.10 * v, 0.25 + 0.14 * v, 0.05 + 0.04 * v] };
        let ct = if dry > 0.5 { [0.44, 0.32, 0.14] } else { [0.28 + 0.18 * v, 0.46 + 0.18 * v, 0.09 + 0.05 * v] };
        push_3d_blade(
            &mut verts, &mut indices,
            Vec3::new(x, y, z), dir, Vec3::new(-yaw.sin(), 0.0, yaw.cos()), len, w,
            0.22 + 0.24 * v, cb, ct, 3, s + 29,
        );
    }
    // 360 ultra-slender curved fallen russet pine needles & fine dark woodland twig splinters resting flush on the moss!
    for i in 0..360u32 {
        let s = i.wrapping_mul(131).wrapping_add(37);
        let r = 0.04 + 0.76 * litter_hash(s).sqrt();
        let th = litter_hash(s + 1) * std::f32::consts::TAU;
        let x = r * th.cos();
        let z = r * th.sin();
        let y = photo_ground_height_norm(x, z) * 0.06 + 0.0012;
        let yaw = litter_hash(s + 3) * std::f32::consts::TAU;
        let dir = Vec3::new(yaw.cos(), (litter_hash(s + 4) - 0.5) * 0.04, yaw.sin()).normalize();
        let len = 0.018 + 0.024 * litter_hash(s + 5);
        let w = 0.0009 + 0.0006 * litter_hash(s + 6);
        let tone = litter_hash(s + 7);
        push_3d_blade(
            &mut verts, &mut indices,
            Vec3::new(x, y, z), dir, Vec3::Y, len, w,
            (litter_hash(s + 8) - 0.5) * 0.10,
            [0.26 + 0.18 * tone, 0.15 + 0.10 * tone, 0.06 + 0.04 * tone],
            [0.38 + 0.20 * tone, 0.22 + 0.12 * tone, 0.09 + 0.05 * tone],
            3, s + 17,
        );
    }
    unsafe { upload_litter_mesh(gl, &verts, &indices, true) }
}

/// Real 3D dense sunlit meadow turf carpet: ~1,350 overlapping curved sunlit grass blades & fine golden dry thatch
/// covering the soil densely beneath meadow flowers!
unsafe fn build_litter_meadow(gl: &glow::Context) -> GpuSubMesh {
    let mut verts = Vec::with_capacity(1350 * 10);
    let mut indices = Vec::with_capacity(1350 * 30);
    for i in 0..1350u32 {
        let s = i.wrapping_mul(167).wrapping_add(53);
        let r = 0.03 + 0.80 * litter_hash(s).sqrt();
        let th = litter_hash(s + 1) * std::f32::consts::TAU;
        let x = r * th.cos();
        let z = r * th.sin();
        let y = photo_ground_height_norm(x, z) * 0.06;
        let yaw = litter_hash(s + 2) * std::f32::consts::TAU;
        let lean = 0.22 + 0.52 * litter_hash(s + 3);
        let dir = Vec3::new(yaw.cos() * lean, 0.92, yaw.sin() * lean).normalize();
        let len = 0.024 + 0.056 * litter_hash(s + 4);
        let w = 0.0032 + 0.0026 * litter_hash(s + 5);
        let dry = litter_hash(s + 6);
        let (cb, ct) = if dry > 0.78 {
            ([0.36, 0.29, 0.12], [0.64, 0.54, 0.22])
        } else {
            let g = 0.24 + 0.24 * dry;
            ([g * 0.46, g * 0.88, g * 0.22], [g * 0.86, g * 1.32, g * 0.30])
        };
        push_3d_blade(
            &mut verts, &mut indices,
            Vec3::new(x, y, z), dir, Vec3::new(-yaw.sin(), 0.0, yaw.cos()), len, w,
            0.30 + 0.28 * litter_hash(s + 7), cb, ct, 4, s + 41,
        );
    }
    unsafe { upload_litter_mesh(gl, &verts, &indices, true) }
}

unsafe fn create_photo_target(gl: &glow::Context, out_size: i32) -> PhotoFboTarget {
    unsafe {
        // 1) Per-sample HDR buffer (RGBA16F + DEPTH_COMPONENT24) at output resolution (32x physical thin-lens + sub-pixel SSAA!)
        let sample_color = gl.create_texture().expect("photo sample color");
        gl.bind_texture(glow::TEXTURE_2D, Some(sample_color));
        gl.tex_image_2d(
            glow::TEXTURE_2D, 0, glow::RGBA16F as i32, out_size, out_size, 0,
            glow::RGBA, glow::HALF_FLOAT, glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        let sample_depth = gl.create_texture().expect("photo sample depth");
        gl.bind_texture(glow::TEXTURE_2D, Some(sample_depth));
        gl.tex_image_2d(
            glow::TEXTURE_2D, 0, glow::DEPTH_COMPONENT24 as i32, out_size, out_size, 0,
            glow::DEPTH_COMPONENT, glow::FLOAT, glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);

        let sample_fbo = gl.create_framebuffer().expect("photo sample fbo");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(sample_fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(sample_color), 0);
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(sample_depth), 0);

        // 2) Full-precision RGBA32F accumulation buffer for 32-sample optical thin-lens + soft area-light sun integration!
        let accum_color = gl.create_texture().expect("photo accum color");
        gl.bind_texture(glow::TEXTURE_2D, Some(accum_color));
        gl.tex_image_2d(
            glow::TEXTURE_2D, 0, glow::RGBA32F as i32, out_size, out_size, 0,
            glow::RGBA, glow::FLOAT, glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        let accum_fbo = gl.create_framebuffer().expect("photo accum fbo");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(accum_fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(accum_color), 0);

        // 3) Final AgX display sRGB RGBA8 output buffer
        let out_color = gl.create_texture().expect("photo out color");
        gl.bind_texture(glow::TEXTURE_2D, Some(out_color));
        gl.tex_image_2d(
            glow::TEXTURE_2D, 0, glow::RGBA8 as i32, out_size, out_size, 0,
            glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);

        let out_fbo = gl.create_framebuffer().expect("photo out fbo");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(out_fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(out_color), 0);

        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        PhotoFboTarget { sample_fbo, sample_color, sample_depth, accum_fbo, accum_color, out_fbo, out_color, out_size }
    }
}

unsafe fn destroy_photo_target(gl: &glow::Context, t: PhotoFboTarget) {
    unsafe {
        gl.delete_framebuffer(t.sample_fbo);
        gl.delete_texture(t.sample_color);
        gl.delete_texture(t.sample_depth);
        gl.delete_framebuffer(t.accum_fbo);
        gl.delete_texture(t.accum_color);
        gl.delete_framebuffer(t.out_fbo);
        gl.delete_texture(t.out_color);
    }
}

impl LiquidGlassRenderer {
    pub fn new(gl: &glow::Context) -> Self {
        unsafe {
            let quad_vao = gl.create_vertex_array().expect("quad vao");
            let aurora_prog = compile_program(gl, FULLSCREEN_VS, AURORA_FS);
            let downsample_prog = compile_program(gl, FULLSCREEN_VS, DOWNSAMPLE_FS);
            let glass_prog = compile_program(gl, FULLSCREEN_VS, GLASS_FS);
            let tree_prog = compile_program(gl, TREE_VS, TREE_FS);
            let shadow_prog = compile_program(gl, SHADOW_VS, SHADOW_FS);
            let ground_prog = compile_program(gl, GROUND_VS, GROUND_FS);
            let line_prog = compile_program(gl, LINE_VS, LINE_FS);
            let photo_bg_prog = compile_program(gl, FULLSCREEN_VS, PHOTO_BG_FS);
            let photo_ground_prog = compile_program(gl, PHOTO_GROUND_VS, PHOTO_GROUND_FS);
            let photo_accum_prog = compile_program(gl, FULLSCREEN_VS, PHOTO_ACCUM_FS);
            let photo_post_prog = compile_program(gl, FULLSCREEN_VS, PHOTO_POST_FS);
            let blur_fbo = gl.create_framebuffer().expect("blur fbo");

            let pg_data = build_photo_ground_disc(18, 40);
            let photo_ground_vao = gl.create_vertex_array().expect("photo ground vao");
            let photo_ground_vbo = gl.create_buffer().expect("photo ground vbo");
            gl.bind_vertex_array(Some(photo_ground_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(photo_ground_vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&pg_data), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 32, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 32, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, 32, 24);
            gl.bind_vertex_array(None);
            let photo_ground_verts = (pg_data.len() / 8) as i32;

            let litter_pebbles = build_litter_pebbles(gl);
            let litter_forest = build_litter_forest(gl);
            let litter_meadow = build_litter_meadow(gl);

            let white_tex = make_1x1_tex(gl, [255, 255, 255, 255]);
            let flat_normal_tex = make_1x1_tex(gl, [128, 128, 255, 255]);
            let default_rough_tex = make_1x1_tex(gl, [188, 188, 188, 255]);
            let default_trans_tex = make_1x1_tex(gl, [160, 160, 160, 255]);

            // Shadow map FBO + depth texture
            let shadow_tex = gl.create_texture().expect("shadow tex");
            gl.bind_texture(glow::TEXTURE_2D, Some(shadow_tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::DEPTH_COMPONENT24 as i32,
                SHADOW_MAP_SIZE,
                SHADOW_MAP_SIZE,
                0,
                glow::DEPTH_COMPONENT,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            let shadow_fbo = gl.create_framebuffer().expect("shadow fbo");
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(shadow_fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(shadow_tex), 0);
            gl.draw_buffer(glow::NONE);
            gl.read_buffer(glow::NONE);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            // Ground shadow catcher quad (scaled dynamically around tree)
            let ground_vao = gl.create_vertex_array().expect("ground vao");
            let ground_vbo = gl.create_buffer().expect("ground vbo");
            let g_verts: [f32; 18] = [
                -18.0, -0.002, -18.0,  18.0, -0.002, -18.0,  18.0, -0.002,  18.0,
                -18.0, -0.002, -18.0,  18.0, -0.002,  18.0, -18.0, -0.002,  18.0,
            ];
            gl.bind_vertex_array(Some(ground_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(ground_vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&g_verts), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
            gl.bind_vertex_array(None);

            // Dynamic overlay line VAO (human scale ref, obstacles, freehand draw spline)
            let overlay_vao = gl.create_vertex_array().expect("overlay vao");
            let overlay_vbo = gl.create_buffer().expect("overlay vbo");
            gl.bind_vertex_array(Some(overlay_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(overlay_vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 24, 12);
            gl.bind_vertex_array(None);

            let grid_verts = build_grid_vertices(true);
            let grid_vao = gl.create_vertex_array().expect("grid vao");
            let grid_vbo = gl.create_buffer().expect("grid vbo");
            gl.bind_vertex_array(Some(grid_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(grid_vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&grid_verts), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 24, 12);
            gl.bind_vertex_array(None);

            // Async background image decode worker (eliminates 4K PNG frame hitches!)
            let (tex_req_tx, tex_req_rx) = mpsc::channel::<String>();
            let (tex_done_tx, tex_done_rx) = mpsc::channel::<DecodedTexJob>();
            std::thread::spawn(move || {
                while let Ok(key) = tex_req_rx.recv() {
                    let rgba = proc_tex::load_any_texture_rgba(&key).map(|im| {
                        let (w, h) = im.dimensions();
                        (w, h, im.into_raw())
                    });
                    if tex_done_tx.send(DecodedTexJob { key, rgba }).is_err() {
                        break;
                    }
                }
            });

            Self {
                quad_vao,
                aurora_prog,
                downsample_prog,
                glass_prog,
                tree_prog,
                shadow_prog,
                ground_prog,
                line_prog,
                grid_vao,
                grid_vbo,
                grid_vert_count: (grid_verts.len() / 6) as i32,
                grid_is_dark: true,
                overlay_vao,
                overlay_vbo,
                ground_vao,
                _ground_vbo: ground_vbo,
                shadow_fbo,
                shadow_tex,
                white_tex,
                flat_normal_tex,
                default_rough_tex,
                default_trans_tex,
                textures: HashMap::new(),
                pending_tex: HashSet::new(),
                tex_req_tx,
                tex_done_rx,
                submeshes: Vec::new(),
                companion_submeshes: Vec::new(),
                companion_heights: Vec::new(),
                mesh_bbox: BoundingBox::empty(),
                uploaded_revision: 0,
                scene_target: None,
                modal_target: None,
                blur_fbo,
                photo_bg_prog,
                photo_ground_prog,
                photo_accum_prog,
                photo_post_prog,
                photo_ground_vao,
                _photo_ground_vbo: photo_ground_vbo,
                photo_ground_verts,
                litter_pebbles,
                litter_forest,
                litter_meadow,
                photo_target: None,
            }
        }
    }

    pub fn has_pending_textures(&self) -> bool {
        !self.pending_tex.is_empty()
    }

    fn upload_rgba_tex(gl: &glow::Context, w: u32, h: u32, raw: &[u8]) -> glow::Texture {
        unsafe {
            let tex = gl.create_texture().expect("create tex");
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w as i32,
                h as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(raw)),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            tex
        }
    }

    fn drain_async_textures(&mut self, gl: &glow::Context) {
        while let Ok(job) = self.tex_done_rx.try_recv() {
            self.pending_tex.remove(&job.key);
            let loaded = job.rgba.map(|(w, h, raw)| Self::upload_rgba_tex(gl, w, h, &raw));
            self.textures.insert(job.key, loaded);
        }
    }

    fn ensure_grid_polarity(&mut self, gl: &glow::Context, dark: bool) {
        if self.grid_is_dark == dark {
            return;
        }
        let verts = build_grid_vertices(dark);
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.grid_vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&verts), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
        self.grid_is_dark = dark;
    }

    fn clear_submeshes(&mut self, gl: &glow::Context) {
        unsafe {
            for sm in self.submeshes.drain(..) {
                gl.delete_vertex_array(sm.vao);
                gl.delete_buffer(sm.vbo);
                gl.delete_buffer(sm.ebo);
            }
        }
    }

    fn clear_companions(&mut self, gl: &glow::Context) {
        unsafe {
            for grp in self.companion_submeshes.drain(..) {
                for sm in grp {
                    gl.delete_vertex_array(sm.vao);
                    gl.delete_buffer(sm.vbo);
                    gl.delete_buffer(sm.ebo);
                }
            }
        }
    }

    fn upload_mesh_submeshes(gl: &glow::Context, mesh: &TreeMesh) -> Vec<GpuSubMesh> {
        let mut out = Vec::with_capacity(mesh.submeshes.len());
        let stride = std::mem::size_of::<Vertex>() as i32;
        unsafe {
            for sm in &mesh.submeshes {
                if sm.indices.is_empty() || sm.vertices.is_empty() {
                    continue;
                }
                let vao = gl.create_vertex_array().expect("vao");
                let vbo = gl.create_buffer().expect("vbo");
                let ebo = gl.create_buffer().expect("ebo");
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&sm.vertices), glow::STATIC_DRAW);
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
                gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&sm.indices), glow::STATIC_DRAW);

                gl.enable_vertex_attrib_array(0);
                gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
                gl.enable_vertex_attrib_array(1);
                gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
                gl.enable_vertex_attrib_array(2);
                gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 24);
                gl.enable_vertex_attrib_array(3);
                gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, stride, 32);
                gl.enable_vertex_attrib_array(4);
                gl.vertex_attrib_pointer_f32(4, 4, glow::FLOAT, false, stride, 48);

                gl.bind_vertex_array(None);
                out.push(GpuSubMesh {
                    vao,
                    vbo,
                    ebo,
                    index_count: sm.indices.len() as i32,
                    base_color: sm.base_color,
                    tex_diffuse: sm.texture_diffuse.clone(),
                    tex_normal: sm.texture_normal.clone(),
                    tex_roughness: sm.texture_roughness.clone(),
                    tex_translucency: sm.texture_translucency.clone(),
                    alpha_test: sm.alpha_test,
                    double_sided: sm.double_sided,
                });
            }
        }
        out
    }

    pub fn sync_photo_companions(&mut self, gl: &glow::Context, companions: &[TreeMesh]) {
        self.clear_companions(gl);
        self.companion_heights.clear();
        for mesh in companions {
            let sms = Self::upload_mesh_submeshes(gl, mesh);
            if !sms.is_empty() {
                self.companion_submeshes.push(sms);
                self.companion_heights.push(mesh.bbox.size()[1].max(0.08));
            }
        }
    }

    fn get_or_load_texture(&mut self, gl: &glow::Context, path: &str, fallback: glow::Texture) -> (glow::Texture, bool) {
        if let Some(opt) = self.textures.get(path) {
            return match *opt {
                Some(t) => (t, true),
                None => (fallback, false),
            };
        }
        // Built-in proc:// textures synthesize in ~3ms and cache forever -> load immediately for crisp frame 0!
        if proc_tex::is_proc_uri(path) {
            let loaded = proc_tex::resolve_proc_image(path).map(|im| {
                let (w, h) = im.dimensions();
                Self::upload_rgba_tex(gl, w, h, im.as_raw())
            });
            self.textures.insert(path.to_string(), loaded);
            return match loaded {
                Some(t) => (t, true),
                None => (fallback, false),
            };
        }
        // Queue external disk textures asynchronously to eliminate UI-thread decode hitches
        if self.pending_tex.insert(path.to_string()) {
            let _ = self.tex_req_tx.send(path.to_string());
        }
        (fallback, false)
    }

    pub fn sync_mesh(&mut self, gl: &glow::Context, mesh: &TreeMesh, revision: u64) {
        if self.uploaded_revision == revision {
            return;
        }
        self.clear_submeshes(gl);
        self.mesh_bbox = mesh.bbox;
        self.submeshes = Self::upload_mesh_submeshes(gl, mesh);
        self.uploaded_revision = revision;
    }

    unsafe fn build_gaussian_pyramid(&self, gl: &glow::Context, tex: glow::Texture, w: i32, h: i32) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.blur_fbo));
            gl.use_program(Some(self.downsample_prog));
            gl.bind_vertex_array(Some(self.quad_vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            let loc_src = gl.get_uniform_location(self.downsample_prog, "u_src");
            let loc_inv = gl.get_uniform_location(self.downsample_prog, "u_inv_src");
            gl.uniform_1_i32(loc_src.as_ref(), 0);

            for level in 1..=5 {
                let sw = (w >> (level - 1)).max(1);
                let sh = (h >> (level - 1)).max(1);
                let dw = (w >> level).max(1);
                let dh = (h >> level).max(1);

                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, level - 1);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, level - 1);
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), level);
                gl.viewport(0, 0, dw, dh);
                gl.uniform_2_f32(loc_inv.as_ref(), 1.0 / sw as f32, 1.0 / sh as f32);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }

            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 5);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, None, 0);
        }
    }

    unsafe fn run_glass_pass(
        &self,
        gl: &glow::Context,
        tex: glow::Texture,
        w_px: i32,
        h_px: i32,
        dpi: f32,
        theme: ResolvedTheme,
        pointer: [f32; 2],
        focused: bool,
        dim_scrim: f32,
        elements: &[GlassElement],
    ) {
        unsafe {
            gl.use_program(Some(self.glass_prog));
            gl.bind_vertex_array(Some(self.quad_vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));

            let bg = u32_to_f32(theme.bg_u32);
            let pnl = u32_to_f32(theme.panel_u32);
            let acc = u32_to_f32(theme.accent_u32);
            let n = elements.len().min(MAX_GLASS_ELEMENTS);

            gl.uniform_1_i32(gl.get_uniform_location(self.glass_prog, "u_scene").as_ref(), 0);
            gl.uniform_4_f32(
                gl.get_uniform_location(self.glass_prog, "u_frame").as_ref(),
                w_px as f32,
                h_px as f32,
                dpi,
                if theme.is_dark { 1.0 } else { 0.0 },
            );
            gl.uniform_4_f32(
                gl.get_uniform_location(self.glass_prog, "u_state").as_ref(),
                theme.opacity,
                if focused { 1.0 } else { 0.0 },
                if theme.solid { 1.0 } else { 0.0 },
                dim_scrim,
            );
            gl.uniform_4_f32(
                gl.get_uniform_location(self.glass_prog, "u_accent").as_ref(),
                acc[0],
                acc[1],
                acc[2],
                theme.blur,
            );
            gl.uniform_4_f32(
                gl.get_uniform_location(self.glass_prog, "u_optics").as_ref(),
                theme.refraction,
                theme.dispersion,
                theme.depth,
                n as f32,
            );
            gl.uniform_4_f32(
                gl.get_uniform_location(self.glass_prog, "u_pointer").as_ref(),
                pointer[0],
                pointer[1],
                bg[0],
                bg[1],
            );
            gl.uniform_4_f32(
                gl.get_uniform_location(self.glass_prog, "u_bg_b").as_ref(),
                bg[2],
                pnl[0],
                pnl[1],
                pnl[2],
            );

            if n > 0 {
                let mut rects = Vec::with_capacity(n * 4);
                let mut shapes = Vec::with_capacity(n * 4);
                let mut tints = Vec::with_capacity(n * 4);
                let mut states = Vec::with_capacity(n * 4);
                for el in &elements[..n] {
                    rects.extend_from_slice(&el.rect);
                    shapes.extend_from_slice(&el.shape);
                    tints.extend_from_slice(&el.tint);
                    states.extend_from_slice(&el.state);
                }
                gl.uniform_4_f32_slice(gl.get_uniform_location(self.glass_prog, "u_el_rect").as_ref(), &rects);
                gl.uniform_4_f32_slice(gl.get_uniform_location(self.glass_prog, "u_el_shape").as_ref(), &shapes);
                gl.uniform_4_f32_slice(gl.get_uniform_location(self.glass_prog, "u_el_tint").as_ref(), &tints);
                gl.uniform_4_f32_slice(gl.get_uniform_location(self.glass_prog, "u_el_state").as_ref(), &states);
            }

            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    pub fn paint_background_and_glass(
        &mut self,
        gl: &glow::Context,
        w_px: i32,
        h_px: i32,
        dpi: f32,
        params: &GlassFrameParams,
    ) {
        if w_px < 4 || h_px < 4 {
            return;
        }
        self.drain_async_textures(gl);
        self.ensure_grid_polarity(gl, params.theme.is_dark);

        // Save caller's FBO & viewport cleanly
        let prev_fbo = unsafe { gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) } as u32;
        let prev_fbo_opt = std::num::NonZeroU32::new(prev_fbo).map(glow::NativeFramebuffer);

        // Ensure offscreen scene FBO matches framebuffer pixel size
        let need_new = self.scene_target.as_ref().map(|t| t.w != w_px || t.h != h_px).unwrap_or(true);
        if need_new {
            if let Some(old) = self.scene_target.take() {
                unsafe { destroy_pyramid_target(gl, old) };
            }
            self.scene_target = Some(unsafe { create_pyramid_target(gl, w_px, h_px, true) });
        }
        let (scene_fbo, scene_tex) = {
            let st = self.scene_target.as_ref().unwrap();
            (st.fbo, st.tex)
        };

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);

            // ── PASS 1: Render Ambient Aurora + 3D Tree Scene into `scene_fbo` ──
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(scene_fbo));
            gl.viewport(0, 0, w_px, h_px);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);

            // 1A) Luminous Quota Watch ambient Liquid Glass aurora backdrop
            gl.use_program(Some(self.aurora_prog));
            gl.bind_vertex_array(Some(self.quad_vao));
            let bg = u32_to_f32(params.theme.bg_u32);
            let acc = u32_to_f32(params.theme.accent_u32);
            gl.uniform_3_f32(gl.get_uniform_location(self.aurora_prog, "u_bg").as_ref(), bg[0], bg[1], bg[2]);
            gl.uniform_3_f32(gl.get_uniform_location(self.aurora_prog, "u_accent").as_ref(), acc[0], acc[1], acc[2]);
            gl.uniform_1_f32(gl.get_uniform_location(self.aurora_prog, "u_dark").as_ref(), if params.theme.is_dark { 1.0 } else { 0.0 });
            gl.uniform_1_f32(gl.get_uniform_location(self.aurora_prog, "u_solid").as_ref(), if params.theme.solid { 1.0 } else { 0.0 });
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            // 1B) 3D Hardware Tree + Shadow Map + PBR + SSS + Ground Catcher + Scale Ref + Grove
            if params.show_3d_scene {
                let stage = params.stage_rect_logical;
                let logical_w = (w_px as f32 / dpi).max(1.0);
                let logical_h = (h_px as f32 / dpi).max(1.0);
                let (vp, eye) = params.camera.stage_view_proj(logical_w, logical_h, stage);

                let az = params.lighting.sun_azimuth_deg.to_radians();
                let el = params.lighting.sun_elevation_deg.to_radians();
                let sun_dir = Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos()).normalize_or(Vec3::Y);

                // Resolve PBR texture handles for every submesh
                let mut pbr_handles = Vec::with_capacity(self.submeshes.len());
                for i in 0..self.submeshes.len() {
                    let td = self.submeshes[i].tex_diffuse.clone();
                    let tn = self.submeshes[i].tex_normal.clone();
                    let tr = self.submeshes[i].tex_roughness.clone();
                    let tt = self.submeshes[i].tex_translucency.clone();
                    let (hd, has_d) = match td {
                        Some(ref p) => self.get_or_load_texture(gl, p, self.white_tex),
                        None => (self.white_tex, false),
                    };
                    let (hn, has_n) = match tn {
                        Some(ref p) => self.get_or_load_texture(gl, p, self.flat_normal_tex),
                        None => (self.flat_normal_tex, false),
                    };
                    let (hr, _) = match tr {
                        Some(ref p) => self.get_or_load_texture(gl, p, self.default_rough_tex),
                        None => (self.default_rough_tex, false),
                    };
                    let (ht, _) = match tt {
                        Some(ref p) => self.get_or_load_texture(gl, p, self.default_trans_tex),
                        None => (self.default_trans_tex, false),
                    };
                    pbr_handles.push((hd, has_d, hn, has_n, hr, ht));
                }

                // Compute instance transforms (hero tree + optional 3x3 Forest Grove)
                let bb_sz = self.mesh_bbox.size();
                let tree_span = bb_sz[0].max(bb_sz[2]).max(bb_sz[1] * 0.55).max(1.2);
                let mut instances: Vec<Mat4> = Vec::with_capacity(9);
                instances.push(Mat4::IDENTITY);
                if params.show_grove {
                    let sp = tree_span * 1.45;
                    let offsets = [
                        (-sp, -sp, 0.85f32, 0.92f32), (0.0, -sp * 1.1, 2.1, 1.05), (sp, -sp, 3.4, 0.88),
                        (-sp * 1.15, 0.0, 1.4, 0.96), (sp * 1.15, 0.0, 4.7, 1.04),
                        (-sp, sp, 5.2, 0.86), (0.0, sp * 1.1, 2.8, 0.94), (sp, sp, 0.4, 0.90),
                    ];
                    for (ox, oz, rot_y, sc) in offsets {
                        instances.push(Mat4::from_scale_rotation_translation(
                            Vec3::splat(sc),
                            glam::Quat::from_rotation_y(rot_y),
                            Vec3::new(ox, 0.0, oz),
                        ));
                    }
                }

                // Compute tight orthographic directional shadow matrix
                let bb_center = if self.mesh_bbox.is_valid() { self.mesh_bbox.center() } else { Vec3::Y };
                let shadow_rad = (bb_sz[0].hypot(bb_sz[1]).hypot(bb_sz[2]) * 0.65).max(1.2)
                    * if params.show_grove { 2.4 } else { 1.15 };
                let light_eye = bb_center + sun_dir * (shadow_rad * 2.5);
                let light_up = if sun_dir.y.abs() > 0.95 { Vec3::NEG_Z } else { Vec3::Y };
                let light_vp = Mat4::orthographic_rh_gl(
                    -shadow_rad, shadow_rad, -shadow_rad, shadow_rad, 0.1, shadow_rad * 6.0,
                ) * Mat4::look_at_rh(light_eye, bb_center, light_up);

                // PASS 1A: Directional Depth Shadow Map (1536x1536)
                gl.enable(glow::DEPTH_TEST);
                gl.depth_func(glow::LESS);
                gl.depth_mask(true);
                if params.show_shadows {
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow_fbo));
                    gl.viewport(0, 0, SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
                    gl.clear_depth_f32(1.0);
                    gl.clear(glow::DEPTH_BUFFER_BIT);
                    gl.use_program(Some(self.shadow_prog));
                    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.shadow_prog, "u_light_vp").as_ref(), false, light_vp.as_ref());
                    gl.uniform_1_f32(gl.get_uniform_location(self.shadow_prog, "u_time").as_ref(), params.time_sec);
                    gl.uniform_1_f32(gl.get_uniform_location(self.shadow_prog, "u_wind_amp").as_ref(), if params.wind_enabled { 1.0 } else { 0.0 });
                    gl.uniform_1_i32(gl.get_uniform_location(self.shadow_prog, "u_tex").as_ref(), 0);
                    let loc_sm = gl.get_uniform_location(self.shadow_prog, "u_model");
                    let loc_sa = gl.get_uniform_location(self.shadow_prog, "u_alpha_test");
                    gl.active_texture(glow::TEXTURE0);
                    gl.disable(glow::CULL_FACE);

                    for model in &instances {
                        gl.uniform_matrix_4_f32_slice(loc_sm.as_ref(), false, model.as_ref());
                        for (sm, (hd, _, _, _, _, _)) in self.submeshes.iter().zip(pbr_handles.iter()) {
                            gl.bind_texture(glow::TEXTURE_2D, Some(*hd));
                            gl.uniform_1_i32(loc_sa.as_ref(), if sm.alpha_test { 1 } else { 0 });
                            gl.bind_vertex_array(Some(sm.vao));
                            gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                        }
                    }

                    // Return to scene FBO
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(scene_fbo));
                    gl.viewport(0, 0, w_px, h_px);
                }

                // Soft ground shadow-catcher plane
                if params.show_shadows {
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.depth_mask(false);
                    gl.use_program(Some(self.ground_prog));
                    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.ground_prog, "u_vp").as_ref(), false, vp.as_ref());
                    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.ground_prog, "u_light_vp").as_ref(), false, light_vp.as_ref());
                    gl.uniform_1_i32(gl.get_uniform_location(self.ground_prog, "u_shadow_map").as_ref(), 4);
                    gl.uniform_1_f32(gl.get_uniform_location(self.ground_prog, "u_dark").as_ref(), if params.theme.is_dark { 1.0 } else { 0.0 });
                    gl.uniform_1_f32(gl.get_uniform_location(self.ground_prog, "u_radius").as_ref(), (shadow_rad * 1.4).clamp(3.0, 17.5));
                    gl.active_texture(glow::TEXTURE4);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_tex));
                    gl.bind_vertex_array(Some(self.ground_vao));
                    gl.draw_arrays(glow::TRIANGLES, 0, 6);
                    gl.depth_mask(true);
                    gl.disable(glow::BLEND);
                }

                // Grid + 1.75m Human Scale Silhouette + Obstacles + Freehand Draw Spline Preview
                if params.show_grid || params.show_human_scale || !params.obstacles.is_empty() || params.draw_stroke_preview.len() >= 2 {
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.use_program(Some(self.line_prog));
                    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.line_prog, "u_vp").as_ref(), false, vp.as_ref());
                    if params.show_grid {
                        gl.bind_vertex_array(Some(self.grid_vao));
                        gl.draw_arrays(glow::LINES, 0, self.grid_vert_count);
                    }
                    let mut ov_lines: Vec<f32> = Vec::new();
                    if params.show_human_scale {
                        let hx = -(bb_sz[0] * 0.5 + 0.85).clamp(1.1, 4.5);
                        let hcol = if params.theme.is_dark { [0.42, 0.84, 0.98] } else { [0.10, 0.45, 0.78] };
                        build_human_silhouette_lines(hx, hcol, &mut ov_lines);
                    }
                    for ob in &params.obstacles {
                        build_wire_box_lines(ob.center, ob.half_extents, [0.96, 0.56, 0.22], &mut ov_lines);
                    }
                    if params.draw_stroke_preview.len() >= 2 {
                        let scol = [0.28, 0.94, 0.62];
                        for w in params.draw_stroke_preview.windows(2) {
                            ov_lines.extend_from_slice(&w[0]);
                            ov_lines.extend_from_slice(&scol);
                            ov_lines.extend_from_slice(&w[1]);
                            ov_lines.extend_from_slice(&scol);
                        }
                    }
                    if !ov_lines.is_empty() {
                        gl.bind_vertex_array(Some(self.overlay_vao));
                        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.overlay_vbo));
                        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&ov_lines), glow::STREAM_DRAW);
                        gl.draw_arrays(glow::LINES, 0, (ov_lines.len() / 6) as i32);
                    }
                    gl.disable(glow::BLEND);
                }

                // PASS 1B: Main PBR + SSS + PCF Shadow Tree Pass
                gl.use_program(Some(self.tree_prog));
                gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.tree_prog, "u_vp").as_ref(), false, vp.as_ref());
                gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.tree_prog, "u_light_vp").as_ref(), false, light_vp.as_ref());
                gl.uniform_1_f32(gl.get_uniform_location(self.tree_prog, "u_time").as_ref(), params.time_sec);
                gl.uniform_1_f32(gl.get_uniform_location(self.tree_prog, "u_wind_amp").as_ref(), if params.wind_enabled { 1.0 } else { 0.0 });
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_tex").as_ref(), 0);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_normal_tex").as_ref(), 1);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_rough_tex").as_ref(), 2);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_trans_tex").as_ref(), 3);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_shadow_map").as_ref(), 4);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_shadows_on").as_ref(), if params.show_shadows { 1 } else { 0 });

                let mode_to_i = |m: MaterialMode| -> i32 {
                    match m {
                        MaterialMode::VertexColors => 0,
                        MaterialMode::Textured => 1,
                        MaterialMode::Wind => 2,
                        MaterialMode::Wireframe => 3,
                        MaterialMode::Normals => 4,
                        MaterialMode::AmbientOcclusion => 5,
                        MaterialMode::UvChecker => 6,
                    }
                };
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_mode").as_ref(), mode_to_i(params.material_mode));
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_split_on").as_ref(), if params.split_enabled { 1 } else { 0 });
                let split_x_px = (stage[0] + stage[2] * params.split_x_frac.clamp(0.05, 0.95)) * dpi;
                gl.uniform_1_f32(gl.get_uniform_location(self.tree_prog, "u_split_x_px").as_ref(), split_x_px);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_mode_right").as_ref(), mode_to_i(params.split_right_mode));

                gl.uniform_3_f32(gl.get_uniform_location(self.tree_prog, "u_sun_dir").as_ref(), sun_dir.x, sun_dir.y, sun_dir.z);
                gl.uniform_3_f32(gl.get_uniform_location(self.tree_prog, "u_sun_color").as_ref(), params.lighting.sun_color[0], params.lighting.sun_color[1], params.lighting.sun_color[2]);
                gl.uniform_3_f32(gl.get_uniform_location(self.tree_prog, "u_ambient_color").as_ref(), params.lighting.ambient_color[0], params.lighting.ambient_color[1], params.lighting.ambient_color[2]);
                gl.uniform_3_f32(gl.get_uniform_location(self.tree_prog, "u_eye").as_ref(), eye.x, eye.y, eye.z);

                let is_wire = params.material_mode == MaterialMode::Wireframe;
                gl.polygon_mode(glow::FRONT_AND_BACK, if is_wire { glow::LINE } else { glow::FILL });
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_wire_override").as_ref(), if is_wire { 1 } else { 0 });
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_hdr_out").as_ref(), 0);
                gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_env_style").as_ref(), -1);
                gl.uniform_1_f32(gl.get_uniform_location(self.tree_prog, "u_sample_phi").as_ref(), 0.0);

                gl.active_texture(glow::TEXTURE4);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_tex));

                let loc_model = gl.get_uniform_location(self.tree_prog, "u_model");
                let loc_base = gl.get_uniform_location(self.tree_prog, "u_base_color");
                let loc_tint_w = gl.get_uniform_location(self.tree_prog, "u_tint_weight");
                let loc_alpha = gl.get_uniform_location(self.tree_prog, "u_alpha_test");
                let loc_has_tex = gl.get_uniform_location(self.tree_prog, "u_has_tex");
                let loc_ds = gl.get_uniform_location(self.tree_prog, "u_double_sided");
                let loc_has_n = gl.get_uniform_location(self.tree_prog, "u_has_normal");

                for model in &instances {
                    gl.uniform_matrix_4_f32_slice(loc_model.as_ref(), false, model.as_ref());
                    for (sm, &(hd, has_d, hn, has_n, hr, ht)) in self.submeshes.iter().zip(pbr_handles.iter()) {
                        if sm.double_sided || is_wire {
                            gl.disable(glow::CULL_FACE);
                        } else {
                            gl.enable(glow::CULL_FACE);
                            gl.cull_face(glow::BACK);
                        }
                        gl.active_texture(glow::TEXTURE0);
                        gl.bind_texture(glow::TEXTURE_2D, Some(hd));
                        gl.active_texture(glow::TEXTURE1);
                        gl.bind_texture(glow::TEXTURE_2D, Some(hn));
                        gl.active_texture(glow::TEXTURE2);
                        gl.bind_texture(glow::TEXTURE_2D, Some(hr));
                        gl.active_texture(glow::TEXTURE3);
                        gl.bind_texture(glow::TEXTURE_2D, Some(ht));

                        let tint_w = match sm.tex_diffuse.as_deref() {
                            Some(p) if p.contains("petal_") => 1.0_f32,
                            Some(_) if sm.alpha_test => 0.36_f32,
                            Some(_) => 0.28_f32,
                            None => 1.0_f32,
                        };
                        gl.uniform_3_f32(loc_base.as_ref(), sm.base_color[0], sm.base_color[1], sm.base_color[2]);
                        gl.uniform_1_f32(loc_tint_w.as_ref(), tint_w);
                        gl.uniform_1_i32(loc_alpha.as_ref(), if sm.alpha_test { 1 } else { 0 });
                        gl.uniform_1_i32(loc_has_tex.as_ref(), if has_d { 1 } else { 0 });
                        gl.uniform_1_i32(loc_ds.as_ref(), if sm.double_sided { 1 } else { 0 });
                        gl.uniform_1_i32(loc_has_n.as_ref(), if has_n { 1 } else { 0 });
                        gl.bind_vertex_array(Some(sm.vao));
                        gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                    }
                }

                // If A/B Split right side is Wireframe, overlay wireframe cleanly clipped with GL scissor!
                if params.split_enabled && params.split_right_mode == MaterialMode::Wireframe && !is_wire {
                    let sx = (split_x_px.round() as i32).clamp(0, w_px);
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(sx, 0, (w_px - sx).max(0), h_px);
                    gl.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
                    gl.uniform_1_i32(gl.get_uniform_location(self.tree_prog, "u_wire_override").as_ref(), 1);
                    gl.disable(glow::CULL_FACE);
                    for model in &instances {
                        gl.uniform_matrix_4_f32_slice(loc_model.as_ref(), false, model.as_ref());
                        for sm in &self.submeshes {
                            gl.bind_vertex_array(Some(sm.vao));
                            gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                        }
                    }
                    gl.disable(glow::SCISSOR_TEST);
                }

                gl.active_texture(glow::TEXTURE0);
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
                gl.disable(glow::CULL_FACE);
                gl.disable(glow::DEPTH_TEST);
            }

            // ── PASS 2: 5-Level 13-Tap Gaussian Mipmap Blur Pyramid ──
            if !params.theme.solid {
                self.build_gaussian_pyramid(gl, scene_tex, w_px, h_px);
            }

            // ── PASS 3: Full-Window Optical Liquid Glass Pass into Screen Framebuffer ──
            gl.bind_framebuffer(glow::FRAMEBUFFER, prev_fbo_opt);
            gl.viewport(0, 0, w_px, h_px);
            self.run_glass_pass(
                gl,
                scene_tex,
                w_px,
                h_px,
                dpi,
                params.theme,
                params.pointer_logical,
                params.window_focused,
                0.0,
                &params.elements,
            );

            // Clean GL state restore for egui foreground ink
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.enable(glow::SCISSOR_TEST);
        }
    }

    /// PASS 4: Captures the LIVE rendered dashboard (including 3D tree + egui ink) via `glCopyTexSubImage2D`,
    /// builds a 5-level Gaussian pyramid, and refracts + Cauchy-disperses it through the elevated modal sheet!
    pub fn paint_modal_refraction(
        &mut self,
        gl: &glow::Context,
        w_px: i32,
        h_px: i32,
        dpi: f32,
        theme: ResolvedTheme,
        pointer: [f32; 2],
        focused: bool,
        modal_elements: &[GlassElement],
    ) {
        if w_px < 4 || h_px < 4 || modal_elements.is_empty() {
            return;
        }
        let prev_fbo = unsafe { gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) } as u32;
        let prev_fbo_opt = std::num::NonZeroU32::new(prev_fbo).map(glow::NativeFramebuffer);

        let need_new = self.modal_target.as_ref().map(|t| t.w != w_px || t.h != h_px).unwrap_or(true);
        if need_new {
            if let Some(old) = self.modal_target.take() {
                unsafe { destroy_pyramid_target(gl, old) };
            }
            self.modal_target = Some(unsafe { create_pyramid_target(gl, w_px, h_px, false) });
        }
        let modal_tex = self.modal_target.as_ref().unwrap().tex;

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);

            // Copy live already-painted dashboard + 3D tree + sidebar + text from screen framebuffer!
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_fbo_opt);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(modal_tex));
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, w_px, h_px);

            if !theme.solid {
                self.build_gaussian_pyramid(gl, modal_tex, w_px, h_px);
            }

            gl.bind_framebuffer(glow::FRAMEBUFFER, prev_fbo_opt);
            gl.viewport(0, 0, w_px, h_px);
            let dim = if theme.solid { 0.42 } else if theme.is_dark { 0.24 } else { 0.14 };
            self.run_glass_pass(gl, modal_tex, w_px, h_px, dpi, theme, pointer, focused, dim, modal_elements);

            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.enable(glow::SCISSOR_TEST);
        }
    }

    /// Render a borderless 32-sample physical thin-lens HDR botanical photograph (no UI chrome, no grid):
    /// - True 32-sample sheared-frustum thin-lens optical DoF + 32x Halton sub-pixel SSAA (ZERO z-buffer DoF halos!)
    /// - Decorrelated 32-sample jittered soft area-light sun penumbra shadows (2048px PCF per sample!)
    /// - Analytical outdoor sky/canopy/conservatory IBL + clearcoat reflections + botanical SSS
    /// - Real 3D ground micro-ecology scatter (pebbles/clods, fallen forest pine needles/moss, sunlit meadow grass)
    /// - Non-cloned varied-seed 3D background companion plants melted into genuine optical DSLR bokeh
    /// - Clean AgX Filmic Punchy display mapping + subtle organic ISO-200 photographic luminance grain
    #[allow(clippy::too_many_arguments)]
    pub fn render_photo_rgba(
        &mut self,
        gl: &glow::Context,
        out_size: u32,
        camera: &OrbitCamera,
        lighting: &LightingSettings,
        bg_style: PhotoBgStyle,
        show_soil: bool,
        dof_strength: f32,
        bg_seed: f32,
        sample_count: u32,
    ) -> Vec<u8> {
        let out_px = (out_size.clamp(256, 2048)) as i32;
        let num_samples = sample_count.clamp(4, 64) as usize;
        self.drain_async_textures(gl);

        let prev_fbo = unsafe { gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) } as u32;
        let prev_fbo_opt = std::num::NonZeroU32::new(prev_fbo).map(glow::NativeFramebuffer);

        let need_new = self.photo_target.as_ref().map(|t| t.out_size != out_px).unwrap_or(true);
        if need_new {
            if let Some(old) = self.photo_target.take() {
                unsafe { destroy_photo_target(gl, old) };
            }
            self.photo_target = Some(unsafe { create_photo_target(gl, out_px) });
        }
        let (sample_fbo, sample_color, sample_depth, accum_fbo, accum_color, out_fbo) = {
            let pt = self.photo_target.as_ref().unwrap();
            (pt.sample_fbo, pt.sample_color, pt.sample_depth, pt.accum_fbo, pt.accum_color, pt.out_fbo)
        };

        // Resolve all PBR texture handles synchronously once before the multi-sample loop
        let resolve_group = |this: &mut Self, sms: &[GpuSubMesh]| -> Vec<(glow::Texture, glow::Texture, bool, glow::Texture, glow::Texture)> {
            let mut handles = Vec::with_capacity(sms.len());
            for sm in sms {
                let (hd, _) = match sm.tex_diffuse {
                    Some(ref p) => this.get_or_load_texture(gl, p, this.white_tex),
                    None => (this.white_tex, false),
                };
                let (hn, has_n) = match sm.tex_normal {
                    Some(ref p) => this.get_or_load_texture(gl, p, this.flat_normal_tex),
                    None => (this.flat_normal_tex, false),
                };
                let (hr, _) = match sm.tex_roughness {
                    Some(ref p) => this.get_or_load_texture(gl, p, this.default_rough_tex),
                    None => (this.default_rough_tex, false),
                };
                let (ht, _) = match sm.tex_translucency {
                    Some(ref p) => this.get_or_load_texture(gl, p, this.default_trans_tex),
                    None => (this.default_trans_tex, false),
                };
                handles.push((hd, hn, has_n, hr, ht));
            }
            handles
        };

        let hero_descs: Vec<(Option<String>, Option<String>, Option<String>, Option<String>)> = self
            .submeshes
            .iter()
            .map(|s| (s.tex_diffuse.clone(), s.tex_normal.clone(), s.tex_roughness.clone(), s.tex_translucency.clone()))
            .collect();
        let mut hero_pbr = Vec::with_capacity(hero_descs.len());
        for (td, tn, tr, tt) in hero_descs {
            let (hd, _) = match td { Some(ref p) => self.get_or_load_texture(gl, p, self.white_tex), None => (self.white_tex, false) };
            let (hn, has_n) = match tn { Some(ref p) => self.get_or_load_texture(gl, p, self.flat_normal_tex), None => (self.flat_normal_tex, false) };
            let (hr, _) = match tr { Some(ref p) => self.get_or_load_texture(gl, p, self.default_rough_tex), None => (self.default_rough_tex, false) };
            let (ht, _) = match tt { Some(ref p) => self.get_or_load_texture(gl, p, self.default_trans_tex), None => (self.default_trans_tex, false) };
            hero_pbr.push((hd, hn, has_n, hr, ht));
        }

        let comp_descs: Vec<Vec<(Option<String>, Option<String>, Option<String>, Option<String>)>> = self
            .companion_submeshes
            .iter()
            .map(|grp| {
                grp.iter()
                    .map(|s| (s.tex_diffuse.clone(), s.tex_normal.clone(), s.tex_roughness.clone(), s.tex_translucency.clone()))
                    .collect()
            })
            .collect();
        let mut comp_pbr: Vec<Vec<(glow::Texture, glow::Texture, bool, glow::Texture, glow::Texture)>> = Vec::with_capacity(comp_descs.len());
        for grp in comp_descs {
            let mut h = Vec::with_capacity(grp.len());
            for (td, tn, tr, tt) in grp {
                let (hd, _) = match td { Some(ref p) => self.get_or_load_texture(gl, p, self.white_tex), None => (self.white_tex, false) };
                let (hn, has_n) = match tn { Some(ref p) => self.get_or_load_texture(gl, p, self.flat_normal_tex), None => (self.flat_normal_tex, false) };
                let (hr, _) = match tr { Some(ref p) => self.get_or_load_texture(gl, p, self.default_rough_tex), None => (self.default_rough_tex, false) };
                let (ht, _) = match tt { Some(ref p) => self.get_or_load_texture(gl, p, self.default_trans_tex), None => (self.default_trans_tex, false) };
                h.push((hd, hn, has_n, hr, ht));
            }
            comp_pbr.push(h);
        }
        let _ = resolve_group;

        // Organic ground PBR textures
        let ground_uri = if bg_style == PhotoBgStyle::Forest {
            "proc://bark/moss_bed"
        } else {
            "proc://bark/soil_humus"
        };
        let (g_diff, _) = self.get_or_load_texture(gl, ground_uri, self.white_tex);
        let (g_norm, _) = self.get_or_load_texture(gl, &format!("{ground_uri}?map=normal"), self.flat_normal_tex);
        let (g_rough, _) = self.get_or_load_texture(gl, &format!("{ground_uri}?map=roughness"), self.default_rough_tex);

        let eye = camera.eye();
        let up_ref = if camera.pitch.abs() > 1.45 { Vec3::NEG_Z } else { Vec3::Y };
        let cam_fwd = (camera.target - eye).normalize_or(Vec3::NEG_Z);
        let cam_right = cam_fwd.cross(up_ref).normalize_or(Vec3::X);
        let cam_up = cam_right.cross(cam_fwd).normalize_or(Vec3::Y);
        let fov_rad = camera.fov_deg.to_radians();
        let tan_half_fov = (fov_rad * 0.5).tan().max(0.05);
        let f_cot = 1.0 / tan_half_fov;
        let near = (camera.distance * 0.04).clamp(0.015, 0.5);
        let far = (camera.distance * 14.0).max(80.0);

        let az = lighting.sun_azimuth_deg.to_radians();
        let el = lighting.sun_elevation_deg.to_radians();
        let sun_dir = Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos()).normalize_or(Vec3::Y);
        let sun_up_ref = if sun_dir.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let sun_t1 = sun_dir.cross(sun_up_ref).normalize_or(Vec3::X);
        let sun_t2 = sun_t1.cross(sun_dir).normalize_or(Vec3::Z);
        let sun_cone = match bg_style {
            PhotoBgStyle::Forest => 0.13_f32,     // dappled forest canopy light penumbra
            PhotoBgStyle::DarkStudio => 0.16_f32, // soft directional dark-field studio softbox
            _ => 0.075_f32,                       // crisp 4.3-deg natural directional sunlight carving deep shadows!
        };

        let bb_sz = self.mesh_bbox.size();
        let bb_center = if self.mesh_bbox.is_valid() { self.mesh_bbox.center() } else { Vec3::Y * 0.5 };
        let ground_rad = (bb_sz[0].max(bb_sz[2]) * 4.4).max(bb_sz[1] * 2.4).clamp(1.2, 22.0);
        let plant_rad = (bb_sz[0].max(bb_sz[2]) * 0.45).clamp(0.10, 4.0);
        let litter_model = Mat4::from_scale(Vec3::splat(ground_rad));
        let active_litter: Option<&GpuSubMesh> = if show_soil && bg_style != PhotoBgStyle::DarkStudio {
            match bg_style {
                PhotoBgStyle::Forest => Some(&self.litter_forest),
                PhotoBgStyle::Meadow => Some(&self.litter_meadow),
                PhotoBgStyle::Garden | PhotoBgStyle::Conservatory => Some(&self.litter_pebbles),
                PhotoBgStyle::DarkStudio => None,
            }
        } else {
            None
        };

        // Dense non-cloned varied-seed 3D ecological context cleanly scaled & positioned behind the hero specimen!
        let mut companion_placements: Vec<(usize, Mat4)> = Vec::new();
        if show_soil && bg_style != PhotoBgStyle::DarkStudio && !self.companion_submeshes.is_empty() {
            let fwd_h = Vec3::new(camera.target.x - eye.x, 0.0, camera.target.z - eye.z).normalize_or(Vec3::NEG_Z);
            let right_h = fwd_h.cross(Vec3::Y).normalize_or(Vec3::X);
            let span = bb_sz[0].max(bb_sz[2]).max(bb_sz[1] * 0.55).max(0.24);
            let hero_h = bb_sz[1].max(0.15);
            // 6 organically crowded flanking & deep-background varied-seed plants (normalized scale so companions NEVER stab hero!)
            let bg_specs: [(f32, f32, f32, f32, f32); 6] = [
                (-1.22, 1.48, 0.85, 0.95, -0.02),
                ( 1.28, 1.56, 2.55, 0.90, -0.01),
                (-0.48, 2.05, 4.10, 1.08, -0.03),
                ( 0.62, 2.18, 5.25, 1.04, -0.02),
                (-1.85, 2.10, 1.70, 1.15, -0.03),
                ( 1.90, 2.15, 3.40, 1.12, -0.03),
            ];
            let n_comp = self.companion_submeshes.len();
            for (idx, &(rx, fz, rot_y, sc, dy)) in bg_specs.iter().enumerate() {
                let c_slot = idx % n_comp;
                let comp_h = self.companion_heights.get(c_slot).copied().unwrap_or(hero_h);
                let norm_scale = (hero_h * 1.15 / comp_h.max(0.08)).clamp(0.22, 1.35);
                let pos = right_h * (rx * span) + fwd_h * (fz * span) + Vec3::new(0.0, dy * bb_sz[1], 0.0);
                let mat = Mat4::from_scale_rotation_translation(
                    Vec3::splat(sc * norm_scale),
                    glam::Quat::from_rotation_y(rot_y + bg_seed * 0.85),
                    pos,
                );
                companion_placements.push((c_slot, mat));
            }
        }

        let shadow_rad = (bb_sz[0].hypot(bb_sz[1]).hypot(bb_sz[2]) * 0.65).max(0.35) * 1.55;
        // Focus strictly on the FRONT HERO FACE of the specimen (not the center!) so front blooms/petals are tack-sharp!
        let front_bias = (bb_sz[0].min(bb_sz[2]) * 0.28).min(camera.distance * 0.22);
        let focus_dist = (camera.distance - front_bias).max(0.10);
        // Realistic f/4.0 botanical DSLR aperture (crisp tack-sharp hero + smooth zero-ghosting creamy background blur!)
        let aperture_rad = (dof_strength * focus_dist * 0.0085).clamp(0.0, focus_dist * 0.026);

        let halton = |mut idx: usize, base: usize| -> f32 {
            let mut f = 1.0_f32;
            let mut r = 0.0_f32;
            while idx > 0 {
                f /= base as f32;
                r += f * (idx % base) as f32;
                idx /= base;
            }
            r
        };

        let mut flipped = vec![0u8; (out_px * out_px * 4) as usize];
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);

            // Clear RGBA32F HDR accumulation buffer to 0
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(accum_fbo));
            gl.viewport(0, 0, out_px, out_px);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);

            // Uniform locations cached once outside the 32-sample loop
            let loc_sh_lvp = gl.get_uniform_location(self.shadow_prog, "u_light_vp");
            let loc_sh_time = gl.get_uniform_location(self.shadow_prog, "u_time");
            let loc_sh_wind = gl.get_uniform_location(self.shadow_prog, "u_wind_amp");
            let loc_sh_tex = gl.get_uniform_location(self.shadow_prog, "u_tex");
            let loc_sh_model = gl.get_uniform_location(self.shadow_prog, "u_model");
            let loc_sh_alpha = gl.get_uniform_location(self.shadow_prog, "u_alpha_test");

            let loc_bg_style = gl.get_uniform_location(self.photo_bg_prog, "u_bg_style");
            let loc_bg_sun = gl.get_uniform_location(self.photo_bg_prog, "u_sun_dir");
            let loc_bg_r = gl.get_uniform_location(self.photo_bg_prog, "u_cam_right");
            let loc_bg_u = gl.get_uniform_location(self.photo_bg_prog, "u_cam_up");
            let loc_bg_f = gl.get_uniform_location(self.photo_bg_prog, "u_cam_fwd");
            let loc_bg_thf = gl.get_uniform_location(self.photo_bg_prog, "u_tan_half_fov");
            let loc_bg_seed = gl.get_uniform_location(self.photo_bg_prog, "u_seed");

            let loc_tr_vp = gl.get_uniform_location(self.tree_prog, "u_vp");
            let loc_tr_lvp = gl.get_uniform_location(self.tree_prog, "u_light_vp");
            let loc_tr_time = gl.get_uniform_location(self.tree_prog, "u_time");
            let loc_tr_wind = gl.get_uniform_location(self.tree_prog, "u_wind_amp");
            let loc_tr_tex = gl.get_uniform_location(self.tree_prog, "u_tex");
            let loc_tr_norm = gl.get_uniform_location(self.tree_prog, "u_normal_tex");
            let loc_tr_rough = gl.get_uniform_location(self.tree_prog, "u_rough_tex");
            let loc_tr_trans = gl.get_uniform_location(self.tree_prog, "u_trans_tex");
            let loc_tr_sh = gl.get_uniform_location(self.tree_prog, "u_shadow_map");
            let loc_tr_shon = gl.get_uniform_location(self.tree_prog, "u_shadows_on");
            let loc_tr_mode = gl.get_uniform_location(self.tree_prog, "u_mode");
            let loc_tr_split = gl.get_uniform_location(self.tree_prog, "u_split_on");
            let loc_tr_wire = gl.get_uniform_location(self.tree_prog, "u_wire_override");
            let loc_tr_hdr = gl.get_uniform_location(self.tree_prog, "u_hdr_out");
            let loc_tr_env = gl.get_uniform_location(self.tree_prog, "u_env_style");
            let loc_tr_phi = gl.get_uniform_location(self.tree_prog, "u_sample_phi");
            let loc_ac_samp = gl.get_uniform_location(self.photo_accum_prog, "u_sample");
            let loc_ac_depth = gl.get_uniform_location(self.photo_accum_prog, "u_depth");
            let loc_ac_inv = gl.get_uniform_location(self.photo_accum_prog, "u_inv_size");
            let loc_ac_near = gl.get_uniform_location(self.photo_accum_prog, "u_near");
            let loc_ac_far = gl.get_uniform_location(self.photo_accum_prog, "u_far");
            let loc_ac_phi = gl.get_uniform_location(self.photo_accum_prog, "u_sample_phi");
            let loc_tr_sun = gl.get_uniform_location(self.tree_prog, "u_sun_dir");
            let loc_tr_sunc = gl.get_uniform_location(self.tree_prog, "u_sun_color");
            let loc_tr_ambc = gl.get_uniform_location(self.tree_prog, "u_ambient_color");
            let loc_tr_eye = gl.get_uniform_location(self.tree_prog, "u_eye");
            let loc_tr_model = gl.get_uniform_location(self.tree_prog, "u_model");
            let loc_tr_base = gl.get_uniform_location(self.tree_prog, "u_base_color");
            let loc_tr_tint = gl.get_uniform_location(self.tree_prog, "u_tint_weight");
            let loc_tr_alpha = gl.get_uniform_location(self.tree_prog, "u_alpha_test");
            let loc_tr_hastex = gl.get_uniform_location(self.tree_prog, "u_has_tex");
            let loc_tr_ds = gl.get_uniform_location(self.tree_prog, "u_double_sided");
            let loc_tr_hasn = gl.get_uniform_location(self.tree_prog, "u_has_normal");

            for s in 0..num_samples {
                // Physical circular aperture disk sample (stratified jittered Vogel disk — smooth bokeh, ZERO stepping!)
                let j_r = (litter_hash((s as u32).wrapping_mul(37) + 91) - 0.5) * 0.55;
                let j_a = (litter_hash((s as u32).wrapping_mul(73) + 17) - 0.5) * 0.45;
                let lr = (((s as f32 + 0.5 + j_r).clamp(0.05, num_samples as f32)) / num_samples as f32).sqrt();
                let lth = s as f32 * 2.3999632 + bg_seed * 1.17 + j_a;
                let dx = lr * lth.cos() * aperture_rad;
                let dy = lr * lth.sin() * aperture_rad;

                // Sub-pixel Halton(2, 3) anti-aliasing jitter in [-0.5, +0.5] px
                let jx = halton(s + 1, 2) - 0.5;
                let jy = halton(s + 1, 3) - 0.5;

                // Exact sheared-frustum physical thin-lens ViewProjection (0.000px drift on focal plane!)
                let eye_s = eye + cam_right * dx + cam_up * dy;
                let view_s = Mat4::look_at_rh(eye_s, eye_s + cam_fwd, cam_up);
                let mut proj_s = Mat4::perspective_rh_gl(fov_rad, 1.0, near, far);
                proj_s.z_axis.x -= f_cot * dx / focus_dist + jx * (2.0 / out_px as f32);
                proj_s.z_axis.y -= f_cot * dy / focus_dist + jy * (2.0 / out_px as f32);
                let vp_s = proj_s * view_s;

                // Decorrelated soft area-light sun disk sample (true distance-dependent soft penumbra shadows!)
                let s_sun = (s * 13 + 7) % num_samples;
                let sr = ((s_sun as f32 + 0.5) / num_samples as f32).sqrt();
                let sth = s_sun as f32 * 2.3999632 + bg_seed * 2.31;
                let sun_dir_s = (sun_dir + (sun_t1 * (sr * sth.cos()) + sun_t2 * (sr * sth.sin())) * sun_cone).normalize_or(sun_dir);
                let light_eye_s = bb_center + sun_dir_s * (shadow_rad * 2.6);
                let light_up_s = if sun_dir_s.y.abs() > 0.95 { Vec3::NEG_Z } else { Vec3::Y };
                let light_vp_s = Mat4::orthographic_rh_gl(
                    -shadow_rad, shadow_rad, -shadow_rad, shadow_rad, 0.05, shadow_rad * 6.5,
                ) * Mat4::look_at_rh(light_eye_s, bb_center, light_up_s);

                // 1) Shadow map pass for sample s
                gl.enable(glow::DEPTH_TEST);
                gl.depth_func(glow::LESS);
                gl.depth_mask(true);
                gl.disable(glow::CULL_FACE);
                gl.disable(glow::BLEND);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow_fbo));
                gl.viewport(0, 0, SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
                gl.clear_depth_f32(1.0);
                gl.clear(glow::DEPTH_BUFFER_BIT);
                gl.use_program(Some(self.shadow_prog));
                gl.uniform_matrix_4_f32_slice(loc_sh_lvp.as_ref(), false, light_vp_s.as_ref());
                gl.uniform_1_f32(loc_sh_time.as_ref(), 0.0);
                gl.uniform_1_f32(loc_sh_wind.as_ref(), 0.0);
                gl.uniform_1_i32(loc_sh_tex.as_ref(), 0);
                gl.active_texture(glow::TEXTURE0);

                // Hero shadows
                gl.uniform_matrix_4_f32_slice(loc_sh_model.as_ref(), false, Mat4::IDENTITY.as_ref());
                for (sm, (hd, _, _, _, _)) in self.submeshes.iter().zip(hero_pbr.iter()) {
                    gl.bind_texture(glow::TEXTURE_2D, Some(*hd));
                    gl.uniform_1_i32(loc_sh_alpha.as_ref(), if sm.alpha_test { 1 } else { 0 });
                    gl.bind_vertex_array(Some(sm.vao));
                    gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                }
                // 3D litter shadows
                if let Some(lit_sm) = active_litter {
                    gl.uniform_matrix_4_f32_slice(loc_sh_model.as_ref(), false, litter_model.as_ref());
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.white_tex));
                    gl.uniform_1_i32(loc_sh_alpha.as_ref(), 0);
                    gl.bind_vertex_array(Some(lit_sm.vao));
                    gl.draw_elements(glow::TRIANGLES, lit_sm.index_count, glow::UNSIGNED_INT, 0);
                }
                // Non-cloned companion shadows
                for &(c_idx, ref c_mat) in &companion_placements {
                    gl.uniform_matrix_4_f32_slice(loc_sh_model.as_ref(), false, c_mat.as_ref());
                    for (sm, (hd, _, _, _, _)) in self.companion_submeshes[c_idx].iter().zip(comp_pbr[c_idx].iter()) {
                        gl.bind_texture(glow::TEXTURE_2D, Some(*hd));
                        gl.uniform_1_i32(loc_sh_alpha.as_ref(), if sm.alpha_test { 1 } else { 0 });
                        gl.bind_vertex_array(Some(sm.vao));
                        gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                    }
                }

                // 2) Render HDR sample into sample_fbo
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(sample_fbo));
                gl.viewport(0, 0, out_px, out_px);
                gl.clear_depth_f32(1.0);
                gl.clear(glow::DEPTH_BUFFER_BIT);

                // 2A) Continuous ray-projected photographic sky/canopy environment dome (ZERO fake bokeh circles!)
                gl.disable(glow::DEPTH_TEST);
                gl.depth_mask(false);
                gl.use_program(Some(self.photo_bg_prog));
                gl.bind_vertex_array(Some(self.quad_vao));
                gl.uniform_1_i32(loc_bg_style.as_ref(), bg_style.as_id());
                gl.uniform_3_f32(loc_bg_sun.as_ref(), sun_dir_s.x, sun_dir_s.y, sun_dir_s.z);
                gl.uniform_3_f32(loc_bg_r.as_ref(), cam_right.x, cam_right.y, cam_right.z);
                gl.uniform_3_f32(loc_bg_u.as_ref(), cam_up.x, cam_up.y, cam_up.z);
                gl.uniform_3_f32(loc_bg_f.as_ref(), cam_fwd.x, cam_fwd.y, cam_fwd.z);
                gl.uniform_1_f32(loc_bg_thf.as_ref(), tan_half_fov);
                gl.uniform_1_f32(loc_bg_seed.as_ref(), bg_seed);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);

                // 2B) Undulating humus soil / forest moss ground plane
                gl.enable(glow::DEPTH_TEST);
                gl.depth_mask(true);
                if show_soil && bg_style != PhotoBgStyle::DarkStudio {
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.use_program(Some(self.photo_ground_prog));
                    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.photo_ground_prog, "u_vp").as_ref(), false, vp_s.as_ref());
                    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.photo_ground_prog, "u_light_vp").as_ref(), false, light_vp_s.as_ref());
                    gl.uniform_1_f32(gl.get_uniform_location(self.photo_ground_prog, "u_scale").as_ref(), ground_rad);
                    gl.uniform_1_f32(gl.get_uniform_location(self.photo_ground_prog, "u_radius").as_ref(), ground_rad);
                    gl.uniform_1_f32(gl.get_uniform_location(self.photo_ground_prog, "u_plant_rad").as_ref(), plant_rad);
                    gl.uniform_1_i32(gl.get_uniform_location(self.photo_ground_prog, "u_env_style").as_ref(), bg_style.as_id());
                    gl.uniform_3_f32(gl.get_uniform_location(self.photo_ground_prog, "u_sun_dir").as_ref(), sun_dir_s.x, sun_dir_s.y, sun_dir_s.z);
                    gl.uniform_3_f32(gl.get_uniform_location(self.photo_ground_prog, "u_sun_color").as_ref(), lighting.sun_color[0], lighting.sun_color[1], lighting.sun_color[2]);
                    gl.uniform_3_f32(gl.get_uniform_location(self.photo_ground_prog, "u_ambient_color").as_ref(), lighting.ambient_color[0], lighting.ambient_color[1], lighting.ambient_color[2]);
                    gl.uniform_3_f32(gl.get_uniform_location(self.photo_ground_prog, "u_eye").as_ref(), eye_s.x, eye_s.y, eye_s.z);
                    gl.uniform_1_i32(gl.get_uniform_location(self.photo_ground_prog, "u_tex").as_ref(), 0);
                    gl.uniform_1_i32(gl.get_uniform_location(self.photo_ground_prog, "u_normal_tex").as_ref(), 1);
                    gl.uniform_1_i32(gl.get_uniform_location(self.photo_ground_prog, "u_rough_tex").as_ref(), 2);
                    gl.uniform_1_i32(gl.get_uniform_location(self.photo_ground_prog, "u_shadow_map").as_ref(), 4);
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(g_diff));
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(glow::TEXTURE_2D, Some(g_norm));
                    gl.active_texture(glow::TEXTURE2);
                    gl.bind_texture(glow::TEXTURE_2D, Some(g_rough));
                    gl.active_texture(glow::TEXTURE4);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_tex));
                    gl.bind_vertex_array(Some(self.photo_ground_vao));
                    gl.draw_arrays(glow::TRIANGLES, 0, self.photo_ground_verts);
                    gl.disable(glow::BLEND);
                }

                // 2C) Linear HDR PBR+IBL+SSS pass: 3D ground micro-ecology + Hero + Non-cloned varied-seed companions
                gl.use_program(Some(self.tree_prog));
                gl.uniform_matrix_4_f32_slice(loc_tr_vp.as_ref(), false, vp_s.as_ref());
                gl.uniform_matrix_4_f32_slice(loc_tr_lvp.as_ref(), false, light_vp_s.as_ref());
                gl.uniform_1_f32(loc_tr_time.as_ref(), 0.0);
                gl.uniform_1_f32(loc_tr_wind.as_ref(), 0.0);
                gl.uniform_1_i32(loc_tr_tex.as_ref(), 0);
                gl.uniform_1_i32(loc_tr_norm.as_ref(), 1);
                gl.uniform_1_i32(loc_tr_rough.as_ref(), 2);
                gl.uniform_1_i32(loc_tr_trans.as_ref(), 3);
                gl.uniform_1_i32(loc_tr_sh.as_ref(), 4);
                gl.uniform_1_i32(loc_tr_shon.as_ref(), 1);
                gl.uniform_1_i32(loc_tr_mode.as_ref(), 1);
                gl.uniform_1_i32(loc_tr_split.as_ref(), 0);
                gl.uniform_1_i32(loc_tr_wire.as_ref(), 0);
                gl.uniform_1_i32(loc_tr_hdr.as_ref(), 1);
                gl.uniform_1_i32(loc_tr_env.as_ref(), bg_style.as_id());
                let sample_phi = (s as f32 * 0.6180339887 + bg_seed * 0.13).fract();
                gl.uniform_1_f32(loc_tr_phi.as_ref(), sample_phi);
                gl.uniform_3_f32(loc_tr_sun.as_ref(), sun_dir_s.x, sun_dir_s.y, sun_dir_s.z);
                gl.uniform_3_f32(loc_tr_sunc.as_ref(), lighting.sun_color[0], lighting.sun_color[1], lighting.sun_color[2]);
                gl.uniform_3_f32(loc_tr_ambc.as_ref(), lighting.ambient_color[0], lighting.ambient_color[1], lighting.ambient_color[2]);
                gl.uniform_3_f32(loc_tr_eye.as_ref(), eye_s.x, eye_s.y, eye_s.z);
                gl.active_texture(glow::TEXTURE4);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_tex));

                // Draw 3D ground micro-ecology scatter (pebbles / pine needles / sunlit meadow grass)
                if let Some(lit_sm) = active_litter {
                    if lit_sm.double_sided {
                        gl.disable(glow::CULL_FACE);
                    } else {
                        gl.enable(glow::CULL_FACE);
                        gl.cull_face(glow::BACK);
                    }
                    gl.uniform_matrix_4_f32_slice(loc_tr_model.as_ref(), false, litter_model.as_ref());
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.white_tex));
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.flat_normal_tex));
                    gl.active_texture(glow::TEXTURE2);
                    // Matte mineral roughness (~0.92) via white_tex so soil pebbles/bark chips never look glossy!
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.white_tex));
                    gl.active_texture(glow::TEXTURE3);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.default_trans_tex));
                    gl.uniform_3_f32(loc_tr_base.as_ref(), 1.0, 1.0, 1.0);
                    gl.uniform_1_f32(loc_tr_tint.as_ref(), 1.0);
                    gl.uniform_1_i32(loc_tr_alpha.as_ref(), 0);
                    gl.uniform_1_i32(loc_tr_hastex.as_ref(), 0);
                    gl.uniform_1_i32(loc_tr_ds.as_ref(), if lit_sm.double_sided { 1 } else { 0 });
                    gl.uniform_1_i32(loc_tr_hasn.as_ref(), 0);
                    gl.bind_vertex_array(Some(lit_sm.vao));
                    gl.draw_elements(glow::TRIANGLES, lit_sm.index_count, glow::UNSIGNED_INT, 0);
                }

                // Draw Hero Specimen
                gl.uniform_matrix_4_f32_slice(loc_tr_model.as_ref(), false, Mat4::IDENTITY.as_ref());
                for (sm, &(hd, hn, has_n, hr, ht)) in self.submeshes.iter().zip(hero_pbr.iter()) {
                    if sm.double_sided {
                        gl.disable(glow::CULL_FACE);
                    } else {
                        gl.enable(glow::CULL_FACE);
                        gl.cull_face(glow::BACK);
                    }
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(hd));
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(glow::TEXTURE_2D, Some(hn));
                    gl.active_texture(glow::TEXTURE2);
                    gl.bind_texture(glow::TEXTURE_2D, Some(hr));
                    gl.active_texture(glow::TEXTURE3);
                    gl.bind_texture(glow::TEXTURE_2D, Some(ht));
                    let tint_w = match sm.tex_diffuse.as_deref() {
                        Some(p) if p.contains("petal_") => 1.0_f32,
                        Some(_) if sm.alpha_test => 0.36_f32,
                        Some(_) => 0.28_f32,
                        None => 1.0_f32,
                    };
                    gl.uniform_3_f32(loc_tr_base.as_ref(), sm.base_color[0], sm.base_color[1], sm.base_color[2]);
                    gl.uniform_1_f32(loc_tr_tint.as_ref(), tint_w);
                    gl.uniform_1_i32(loc_tr_alpha.as_ref(), if sm.alpha_test { 1 } else { 0 });
                    gl.uniform_1_i32(loc_tr_hastex.as_ref(), if sm.tex_diffuse.is_some() { 1 } else { 0 });
                    gl.uniform_1_i32(loc_tr_ds.as_ref(), if sm.double_sided { 1 } else { 0 });
                    gl.uniform_1_i32(loc_tr_hasn.as_ref(), if has_n { 1 } else { 0 });
                    gl.bind_vertex_array(Some(sm.vao));
                    gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                }

                // Draw Non-Cloned Varied-Seed Background Companions
                for &(c_idx, ref c_mat) in &companion_placements {
                    gl.uniform_matrix_4_f32_slice(loc_tr_model.as_ref(), false, c_mat.as_ref());
                    for (sm, &(hd, hn, has_n, hr, ht)) in self.companion_submeshes[c_idx].iter().zip(comp_pbr[c_idx].iter()) {
                        if sm.double_sided {
                            gl.disable(glow::CULL_FACE);
                        } else {
                            gl.enable(glow::CULL_FACE);
                            gl.cull_face(glow::BACK);
                        }
                        gl.active_texture(glow::TEXTURE0);
                        gl.bind_texture(glow::TEXTURE_2D, Some(hd));
                        gl.active_texture(glow::TEXTURE1);
                        gl.bind_texture(glow::TEXTURE_2D, Some(hn));
                        gl.active_texture(glow::TEXTURE2);
                        gl.bind_texture(glow::TEXTURE_2D, Some(hr));
                        gl.active_texture(glow::TEXTURE3);
                        gl.bind_texture(glow::TEXTURE_2D, Some(ht));
                        let tint_w = match sm.tex_diffuse.as_deref() {
                            Some(p) if p.contains("petal_") => 1.0_f32,
                            Some(_) if sm.alpha_test => 0.36_f32,
                            Some(_) => 0.28_f32,
                            None => 1.0_f32,
                        };
                        gl.uniform_3_f32(loc_tr_base.as_ref(), sm.base_color[0], sm.base_color[1], sm.base_color[2]);
                        gl.uniform_1_f32(loc_tr_tint.as_ref(), tint_w);
                        gl.uniform_1_i32(loc_tr_alpha.as_ref(), if sm.alpha_test { 1 } else { 0 });
                        gl.uniform_1_i32(loc_tr_hastex.as_ref(), if sm.tex_diffuse.is_some() { 1 } else { 0 });
                        gl.uniform_1_i32(loc_tr_ds.as_ref(), if sm.double_sided { 1 } else { 0 });
                        gl.uniform_1_i32(loc_tr_hasn.as_ref(), if has_n { 1 } else { 0 });
                        gl.bind_vertex_array(Some(sm.vao));
                        gl.draw_elements(glow::TRIANGLES, sm.index_count, glow::UNSIGNED_INT, 0);
                    }
                }

                // 3) Additive HDR accumulation + rotated 8-tap GTAO (512-direction noise-free contact AO across 64 samples!)
                gl.disable(glow::DEPTH_TEST);
                gl.disable(glow::CULL_FACE);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(accum_fbo));
                gl.viewport(0, 0, out_px, out_px);
                gl.use_program(Some(self.photo_accum_prog));
                gl.bind_vertex_array(Some(self.quad_vao));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(sample_color));
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(sample_depth));
                gl.uniform_1_i32(loc_ac_samp.as_ref(), 0);
                gl.uniform_1_i32(loc_ac_depth.as_ref(), 1);
                gl.uniform_2_f32(loc_ac_inv.as_ref(), 1.0 / out_px as f32, 1.0 / out_px as f32);
                gl.uniform_1_f32(loc_ac_near.as_ref(), near);
                gl.uniform_1_f32(loc_ac_far.as_ref(), far);
                gl.uniform_1_f32(loc_ac_phi.as_ref(), sample_phi);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                gl.disable(glow::BLEND);
            }

            // 4) Final Optical Resolve (average N samples -> subtle DSLR vignette -> AgX Punchy display sRGB -> ISO-200 micro-grain)
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(out_fbo));
            gl.viewport(0, 0, out_px, out_px);
            gl.use_program(Some(self.photo_post_prog));
            gl.bind_vertex_array(Some(self.quad_vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(accum_color));
            gl.uniform_1_i32(gl.get_uniform_location(self.photo_post_prog, "u_accum").as_ref(), 0);
            gl.uniform_1_f32(gl.get_uniform_location(self.photo_post_prog, "u_inv_samples").as_ref(), 1.0 / num_samples as f32);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            // 5) Read final sRGB RGBA8 frame from GPU and flip Y to top-down PNG order
            let mut buf = vec![0u8; (out_px * out_px * 4) as usize];
            gl.finish();
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(0, 0, out_px, out_px, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)));
            let row_b = (out_px * 4) as usize;
            for y in 0..out_px as usize {
                let src = &buf[(out_px as usize - 1 - y) * row_b..(out_px as usize - y) * row_b];
                let dst = &mut flipped[y * row_b..(y + 1) * row_b];
                dst.copy_from_slice(src);
                for px in dst.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }

            gl.bind_framebuffer(glow::FRAMEBUFFER, prev_fbo_opt);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.enable(glow::SCISSOR_TEST);
        }
        flipped
    }
}

pub fn make_bg_glass_callback(
    renderer: Arc<Mutex<LiquidGlassRenderer>>,
    mesh_arc: Arc<TreeMesh>,
    revision: u64,
    params: GlassFrameParams,
    rect: egui::Rect,
) -> egui::PaintCallback {
    egui::PaintCallback {
        rect,
        callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let vp = info.viewport_in_pixels();
            let mut r = renderer.lock().unwrap();
            r.sync_mesh(painter.gl(), &mesh_arc, revision);
            r.paint_background_and_glass(painter.gl(), vp.width_px, vp.height_px, info.pixels_per_point, &params);
        })),
    }
}

pub fn make_modal_glass_callback(
    renderer: Arc<Mutex<LiquidGlassRenderer>>,
    theme: ResolvedTheme,
    pointer: [f32; 2],
    focused: bool,
    modal_elements: Vec<GlassElement>,
    rect: egui::Rect,
) -> egui::PaintCallback {
    egui::PaintCallback {
        rect,
        callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let vp = info.viewport_in_pixels();
            let mut r = renderer.lock().unwrap();
            r.paint_modal_refraction(
                painter.gl(),
                vp.width_px,
                vp.height_px,
                info.pixels_per_point,
                theme,
                pointer,
                focused,
                &modal_elements,
            );
        })),
    }
}
