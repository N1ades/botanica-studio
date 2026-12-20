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

const SHADOW_MAP_SIZE: i32 = 1536;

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
    mesh_bbox: BoundingBox,
    uploaded_revision: u64,

    scene_target: Option<PyramidTarget>,
    modal_target: Option<PyramidTarget>,
    blur_fbo: glow::Framebuffer,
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
        // Obsidian glass multi-lobe ambient radiance matching Quota Watch preview-overview-dark.png
        vec3 base = mix(u_bg, vec3(0.055, 0.068, 0.095), 0.55);
        vec3 teal = vec3(0.055, 0.36, 0.34);
        vec3 blue = mix(vec3(0.11, 0.24, 0.48), u_accent * 0.55, 0.35);
        vec3 plum = vec3(0.32, 0.12, 0.38);
        vec3 cyan = vec3(0.08, 0.28, 0.38);

        col = base;
        col += teal * blob(p, vec2(0.12, 0.58), vec2(0.28, 0.42)) * 0.72;
        col += teal * blob(p, vec2(0.38, 0.26), vec2(0.32, 0.28)) * 0.62;
        col += plum * blob(p, vec2(0.76, 0.22), vec2(0.34, 0.32)) * 0.72;
        col += blue * blob(p, vec2(0.62, 0.78), vec2(0.40, 0.36)) * 0.68;
        col += cyan * blob(p, vec2(0.24, 0.88), vec2(0.32, 0.28)) * 0.42;
        col += plum * blob(p, vec2(0.95, 0.86), vec2(0.24, 0.30)) * 0.55;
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

out vec4 frag_color;

float sample_shadow_pcf(vec4 sp, float ndl) {
    if (u_shadows_on == 0) return 1.0;
    vec3 proj = sp.xyz / max(sp.w, 1e-4) * 0.5 + 0.5;
    if (proj.z > 0.999 || proj.x < 0.01 || proj.x > 0.99 || proj.y < 0.01 || proj.y > 0.99) return 1.0;
    float bias = max(0.0022 * (1.0 - ndl), 0.0008);
    vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
    float vis = 0.0;
    vec2 offs[9] = vec2[9](
        vec2(-1.0, -1.0), vec2(0.0, -1.0), vec2(1.0, -1.0),
        vec2(-1.0,  0.0), vec2(0.0,  0.0), vec2(1.0,  0.0),
        vec2(-1.0,  1.0), vec2(0.0,  1.0), vec2(1.0,  1.0)
    );
    for (int i = 0; i < 9; i++) {
        float d = texture(u_shadow_map, proj.xy + offs[i] * texel * 1.35).r;
        vis += (proj.z - bias <= d) ? 1.0 : 0.22;
    }
    return vis / 9.0;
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
    return normalize(tbn * normalize(vec3(nm.xy * 0.85, max(nm.z, 0.2))));
}

vec3 aces_tonemap(vec3 x) {
    const float a = 2.51;
    const float b = 0.03;
    const float c = 2.43;
    const float d = 0.59;
    const float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

void main() {
    vec4 tex = texture(u_tex, v_uv);
    if (u_alpha_test != 0 && u_wire_override == 0 && tex.a < 0.35) {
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
    // Preserve transferred spherical crown normals on alpha-tested foliage cards (SpeedTree/UE5 pipeline)
    // so double-sided backfaces and CrossQuads never invert to pitch black.
    if (!gl_FrontFacing && u_alpha_test == 0) Ng = -Ng;
    vec3 N = perturb_normal(Ng, v_world_pos, v_uv);
    vec3 L = normalize(u_sun_dir);
    vec3 V = normalize(u_eye - v_world_pos);
    vec3 H = normalize(L + V);
    float ndl = max(dot(N, L), 0.0);
    float wrap = max((dot(N, L) + 0.56) / 1.56, 0.0);
    float hemi = 0.5 + 0.5 * N.y;
    vec3 sky_amb = pow(max(u_ambient_color, vec3(0.01)), vec3(2.2));
    sky_amb = mix(sky_amb * 0.72 + vec3(0.03, 0.04, 0.03), sky_amb * 1.45 + vec3(0.06, 0.09, 0.14), hemi);
    float ao = clamp(v_wind.a, 0.22, 1.0);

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
    float rough = clamp(texture(u_rough_tex, v_uv).r, 0.18, 0.98);
    float trans = texture(u_trans_tex, v_uv).r;

    // Proper sRGB -> Linear decode (eliminating double-squared bark/leaf mud!)
    vec3 tex_lin = pow(max(tex.rgb, vec3(0.0001)), vec3(2.2));
    vec3 vc_lin = pow(max(v_color.rgb, vec3(0.0001)), vec3(2.2));
    vec3 sun_lin = pow(max(u_sun_color, vec3(0.01)), vec3(2.2));

    vec3 albedo;
    if (eff_mode == 0 || u_has_tex == 0) {
        albedo = vc_lin;
    } else {
        albedo = tex_lin * mix(vec3(1.0), vc_lin, clamp(u_tint_weight, 0.0, 1.0));
    }

    bool is_foliage = (u_alpha_test != 0 || u_double_sided != 0);
    float nv = is_foliage ? abs(dot(N, V)) : max(dot(N, V), 0.0);
    float diff = is_foliage ? wrap : max((dot(N, L) + 0.22) / 1.22, 0.0);
    // Soften shadow floor slightly on translucent foliage so canopies stay lush & dimensional
    float eff_shadow = is_foliage ? mix(0.48, 1.0, shadow) : mix(0.32, 1.0, shadow);

    // Restrained dielectric specular (subtle waxy leaf glint; matte on bark & flower discs)
    float shininess = mix(48.0, 6.0, rough * rough);
    float spec = pow(max(dot(N, H), 0.0), shininess) * mix(0.15, 0.006, rough * rough) * eff_shadow * ndl;

    // Rich botanical Subsurface Scattering (backlit + omnidirectional translucent canopy bounce)
    vec3 sss = vec3(0.0);
    if (is_foliage) {
        float back = pow(clamp(dot(V, -L + N * 0.32), 0.0, 1.0), 2.4);
        float sss_amt = (0.28 + 0.58 * trans) * (0.45 + 0.55 * shadow);
        vec3 sss_tint = albedo * vec3(1.12, 1.18, 0.72);
        // Subtle green/petal bounce fill prevents shadowed foliage from collapsing to flat charcoal
        vec3 bounce = albedo * vec3(0.88, 1.08, 0.78) * (0.12 + 0.16 * trans) * (0.55 + 0.45 * hemi);
        sss = sss_tint * sun_lin * (back * sss_amt * 1.10) + bounce;
    }

    // Tinted velvety rim sheen using abs(N.V) so backfaces never fog to muddy grey-brown!
    float rim = pow(1.0 - nv, 3.5) * 0.055 * (0.35 + 0.65 * hemi) * eff_shadow;
    vec3 lit = albedo * (sky_amb * (0.45 + 0.55 * ao) + sun_lin * diff * eff_shadow * 1.48 * ao)
             + sss * ao
             + (sun_lin * spec + mix(albedo, sun_lin, 0.35) * rim) * ao;

    vec3 mapped = aces_tonemap(lit * 1.04);
    frag_color = vec4(pow(max(mapped, vec3(0.0)), vec3(1.0 / 2.2)), 1.0);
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
            let blur_fbo = gl.create_framebuffer().expect("blur fbo");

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
                mesh_bbox: BoundingBox::empty(),
                uploaded_revision: 0,
                scene_target: None,
                modal_target: None,
                blur_fbo,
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
                self.submeshes.push(GpuSubMesh {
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
                    let (hd, _) = match td {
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
                    pbr_handles.push((hd, hn, has_n, hr, ht));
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
                        for (sm, (hd, _, _, _, _)) in self.submeshes.iter().zip(pbr_handles.iter()) {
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
                    for (sm, &(hd, hn, has_n, hr, ht)) in self.submeshes.iter().zip(pbr_handles.iter()) {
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
                            Some(p) if p.contains("petal_soft") => 1.0_f32,
                            Some(_) if sm.alpha_test => 0.36_f32,
                            Some(_) => 0.28_f32,
                            None => 1.0_f32,
                        };
                        gl.uniform_3_f32(loc_base.as_ref(), sm.base_color[0], sm.base_color[1], sm.base_color[2]);
                        gl.uniform_1_f32(loc_tint_w.as_ref(), tint_w);
                        gl.uniform_1_i32(loc_alpha.as_ref(), if sm.alpha_test { 1 } else { 0 });
                        gl.uniform_1_i32(loc_has_tex.as_ref(), if sm.tex_diffuse.is_some() { 1 } else { 0 });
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
