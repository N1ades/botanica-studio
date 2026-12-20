//! Async 3D thumbnail renderer (Samples 46, Presets 24, Breed 3x3) and visual PBR texture swatch cache.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui;
use tree_core::mesh::{generate_tree_mesh, TreeMesh};
use tree_core::params::{LightingSettings, TreeProject};
use tree_core::proc_tex;
use tree_core::render::{render_mesh_to_images, CameraPreset, RenderOptions};
use tree_core::sample_cache;

pub struct ThumbResult {
    pub key: String,
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

pub enum ThumbJob {
    Project { key: String, project: TreeProject, size: u32 },
    Sample { key: String, tre_path: PathBuf, cache_dir: PathBuf, size: u32 },
    TextureSwatch { key: String, uri: String, size: u32 },
}

pub struct ThumbnailBank {
    handles: HashMap<String, Option<egui::TextureHandle>>,
    pending: HashSet<String>,
    tx: mpsc::Sender<ThumbJob>,
    rx: mpsc::Receiver<ThumbResult>,
}

impl ThumbnailBank {
    pub fn new() -> Self {
        let (tx, job_rx) = mpsc::channel::<ThumbJob>();
        let (res_tx, rx) = mpsc::channel::<ThumbResult>();

        std::thread::spawn(move || {
            let lighting = LightingSettings::default();
            while let Ok(job) = job_rx.recv() {
                match job {
                    ThumbJob::Project { key, project, size } => {
                        let mesh = generate_tree_mesh(&project);
                        let opts = RenderOptions {
                            width: size,
                            height: size,
                            camera: CameraPreset::Perspective,
                            background: [16, 20, 28, 255],
                            ..RenderOptions::default()
                        };
                        let out = render_mesh_to_images(&mesh, &lighting, &opts);
                        let (w, h) = out.diffuse.dimensions();
                        let _ = res_tx.send(ThumbResult {
                            key,
                            w: w as usize,
                            h: h as usize,
                            rgba: out.diffuse.into_raw(),
                        });
                    }
                    ThumbJob::Sample { key, tre_path, cache_dir, size } => {
                        let thumb_dir = cache_dir.join("thumbs");
                        let stem = tre_path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("sample")
                            .replace([' ', '/', '\\', ':'], "_");
                        let parent_tag = tre_path
                            .parent()
                            .and_then(|p| p.file_name())
                            .and_then(|s| s.to_str())
                            .unwrap_or("root")
                            .replace([' ', '/', '\\', ':'], "_");
                        let thumb_png = thumb_dir.join(format!("{parent_tag}__{stem}.png"));

                        if let Ok(im) = image::open(&thumb_png) {
                            let rgba = im.to_rgba8();
                            let (w, h) = rgba.dimensions();
                            let _ = res_tx.send(ThumbResult {
                                key,
                                w: w as usize,
                                h: h as usize,
                                rgba: rgba.into_raw(),
                            });
                            continue;
                        }

                        let bin_cache = sample_cache::cached_mesh_path(&cache_dir, &tre_path);
                        let mesh_opt: Option<TreeMesh> = if bin_cache.is_file() {
                            sample_cache::load_binary_mesh(&bin_cache).ok()
                        } else {
                            tree_core::tre_samples::load_tre_sample(&tre_path.to_string_lossy())
                                .ok()
                                .map(|p| generate_tree_mesh(&p))
                        };
                        if let Some(mesh) = mesh_opt {
                            let opts = RenderOptions {
                                width: size,
                                height: size,
                                camera: CameraPreset::Perspective,
                                background: [16, 20, 28, 255],
                                ..RenderOptions::default()
                            };
                            let out = render_mesh_to_images(&mesh, &lighting, &opts);
                            let _ = std::fs::create_dir_all(&thumb_dir);
                            let _ = out.diffuse.save(&thumb_png);
                            let (w, h) = out.diffuse.dimensions();
                            let _ = res_tx.send(ThumbResult {
                                key,
                                w: w as usize,
                                h: h as usize,
                                rgba: out.diffuse.into_raw(),
                            });
                        }
                    }
                    ThumbJob::TextureSwatch { key, uri, size } => {
                        if let Some(im) = proc_tex::load_any_texture_rgba(&uri) {
                            let resized = image::imageops::resize(
                                &im,
                                size,
                                size,
                                image::imageops::FilterType::Triangle,
                            );
                            let (w, h) = resized.dimensions();
                            let _ = res_tx.send(ThumbResult {
                                key,
                                w: w as usize,
                                h: h as usize,
                                rgba: resized.into_raw(),
                            });
                        }
                    }
                }
            }
        });

        Self {
            handles: HashMap::new(),
            pending: HashSet::new(),
            tx,
            rx,
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let mut any = false;
        while let Ok(res) = self.rx.try_recv() {
            self.pending.remove(&res.key);
            let ci = egui::ColorImage::from_rgba_unmultiplied([res.w, res.h], &res.rgba);
            let handle = ctx.load_texture(res.key.clone(), ci, egui::TextureOptions::LINEAR);
            self.handles.insert(res.key, Some(handle));
            any = true;
        }
        any
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn clear_prefix(&mut self, prefix: &str) {
        self.handles.retain(|k, _| !k.starts_with(prefix));
        self.pending.retain(|k| !k.starts_with(prefix));
    }

    pub fn get_or_request_project(&mut self, key: &str, project: &TreeProject, size: u32) -> Option<egui::TextureId> {
        if let Some(opt) = self.handles.get(key) {
            return opt.as_ref().map(|h| h.id());
        }
        if self.pending.insert(key.to_string()) {
            let _ = self.tx.send(ThumbJob::Project {
                key: key.to_string(),
                project: project.clone(),
                size,
            });
        }
        None
    }

    pub fn get_or_request_sample(&mut self, tre_path: &Path, cache_dir: &Path, size: u32) -> Option<egui::TextureId> {
        let key = format!("smp::{}", tre_path.to_string_lossy());
        if let Some(opt) = self.handles.get(&key) {
            return opt.as_ref().map(|h| h.id());
        }
        if self.pending.insert(key.clone()) {
            let _ = self.tx.send(ThumbJob::Sample {
                key,
                tre_path: tre_path.to_path_buf(),
                cache_dir: cache_dir.to_path_buf(),
                size,
            });
        }
        None
    }

    pub fn get_or_request_swatch(&mut self, uri: &str, size: u32) -> Option<egui::TextureId> {
        let key = format!("sw::{uri}");
        if let Some(opt) = self.handles.get(&key) {
            return opt.as_ref().map(|h| h.id());
        }
        if self.pending.insert(key.clone()) {
            let _ = self.tx.send(ThumbJob::TextureSwatch {
                key,
                uri: uri.to_string(),
                size,
            });
        }
        None
    }
}
