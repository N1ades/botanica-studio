# Nyades Tree v0.5.0

Clean-room native Rust 3D procedural tree generator, sub-millisecond CLI & 40-tool stdio MCP server with Live Hot-Sync, exact 1-to-1 Tree It `samples Library` loader, zero-asset procedural PBR texture synth, **Apple Liquid Glass (Quota Watch edition)** OpenGL 3.3 Desktop Studio, and **109 KB WebAssembly WebGL2 Studio**.

<p align="center">
  <img src="docs/preview-studio-dark.png" alt="Nyades Tree Studio v0.5 — Sakura PBR + Leaf SSS + PCF Shadows + 1.75m Scale Reference" width="100%">
</p>

<details>
<summary>More v0.5 previews — Space Colonization + A/B Split, 3×3 Forest Grove, Breed 3×3 Gallery, 46-Sample 3D Browser, and Live MCP Refraction Modal</summary>
<p align="center">
  <img src="docs/preview-split-bonsai.png" alt="Light Liquid Glass — Space Colonization Bonsai & A/B Split-Screen PBR/Wireframe Curtain" width="100%">
  <img src="docs/preview-grove-snow.png" alt="Ocean Liquid Glass — 3×3 Instanced Forest Grove & Snow Accumulation" width="100%">
  <img src="docs/preview-breed-3x3.png" alt="Evolutionary Breed 3×3 Mutation Gallery" width="100%">
  <img src="docs/preview-samples.png" alt="Tree It CC-BY Samples Library Browser with Real 3D Thumbnails" width="100%">
  <img src="docs/preview-export-modal.png" alt="Export, Baking & Live Bridges Modal with Live MCP Hot-Sync Refraction" width="100%">
</p>
</details>

---

## What's Inside v0.5.0

### 1. Sub-Millisecond Rust Botanical Engine (`tree-core`)
- **Verified Speed & Fidelity**: **1,000 / 1,000** randomized stress cases passed (`100.0%`), **220 µs** average build (**171.7 µs** median, **99.5% < 1 ms**), **0.49 µs** parameter mutation, **0.0019 mm** max height-law error, and **100/100** bit-exact determinism.
- **Built-In Procedural PBR Texture Synthesizer (`proc://`)**: Works completely out of the box with zero external files — 6 tileable PBR bark species (`oak_fissured`, `birch_peeling`, `pine_scaly`, `beech_smooth`, `sakura_lenticel`, `mossy_ancient`) and 7 botanical leaf/needle/blossom card sets (`oak_cluster`, `spruce_needles`, `birch_leaves`, `maple_autumn`, `sakura_blossom`, `palm_frond`, `fern_blade`) generating paired **Diffuse, Normal, Roughness, and Translucency** maps on the fly.
- **24 Built-In Species + 6 Biome Packs**: `spruce`, `spruce_2m_4br`, `oak`, `birch`, `maple`, `autumn_maple`, `sakura`, `bonsai`, `pine`, `alpine_pine`, `willow`, `fir`, `cypress`, `redwood`, `acacia`, `baobab`, `apple_blossom`, `dead_tree`, `bamboo`, `palm`, `tropical_fern`, `bush`, `stump`, `branch_only` + batch Biome Packs (`temperate_forest`, `japanese_garden`, `boreal_taiga`, `savanna_desert`, `tropical_jungle`, `winter_alpine`).
- **Next-Gen Botany**: Macro **Age** (`sapling → ancient`), **Season** (`spring → summer → autumn → winter`), **Snow Accumulation**, **Spherical Crown Leaf Normal Transfer** (Ghibli / SpeedTree shading), **Branch Collar Welding**, **3D Space Colonization** (`Sphere`, `Cone`, `Dome`, `BonsaiCloud`, `Arch` with Leonardo da Vinci pipe-model tapering), **3D Obstacle Avoidance**, and non-destructive **3D Sculpt Overrides** (`Draw`, `Prune`, `Bend`).
- **True SAH BVH Ray-Traced Vertex AO + Bent Normals**: Parallelized with `rayon` (~**1.4 ms** average).
- **Sub-Second Inverse Procedural Fitting**: Evolves 3D tree parameters against any silhouette PNG or parametric descriptor in **~15–25 ms** (`>70% IoU`).

### 2. Game-Ready, VRChat, Unity, Unreal & Blender Export Pipeline
- **True Kaydara Binary FBX 7.4** (zlib-compressed — natively supported by Blender, Unity, and Unreal) + ASCII FBX fallback.
- **Self-Contained glTF 2.0 (`.glb`) with Embedded PNG PBR Textures** (Diffuse + Normal + `alphaCutoff` + `TEXCOORD_1` Lightmap UV2 + Wind `COLOR_0`).
- **Single-File LODGroup Export**: Packs `LOD0..LOD3` (+ optional Imposter) into one Unity/Unreal/Blender Binary FBX or GLB, plus arbitrary mesh decimation for 1:1 cached Tree It samples.
- **Octahedral 8×8 Hemisphere Impostor Baker**: Outputs Albedo + World-Normal + Depth atlases, 2-triangle GLB billboard, and shader metadata JSON.
- **1-Draw-Call PBR Atlas Packer + Non-Overlapping Lightmap UV2 + VRChat Budget Meter** (`Quest World`, `PC VRChat`, `Game Standard`, `Hero Cinematic`).
- **Engine Wind Vertex Color Profiles**: `Default`, `Unity Nature`, `Unreal PivotPainter`, `VRChat Poiyomi`, and `Godot Spatial`.

### 3. OpenGL 3.3 PBR + Apple Liquid Glass Studio (`nyades-tree-gui`)
- **Real-Time PBR Viewport**: Screen-space normal mapping, GGX roughness specular, **Leaf Subsurface Scattering (SSS)** backlit glow, **1536×1536 9-tap PCF Directional Shadow Map**, soft ground shadow catcher, ACES Filmic tone mapping, async background texture decoding, **1.75m Human Scale Silhouette**, **3×3 Instanced Forest Grove**, and draggable **A/B Split-Screen Comparison Curtain**.
- **Apple Liquid Glass Compositor**: Continuous squircles (`n=2.83`) & floating capsules (`n=2.18`), 5-level 13-tap Jorge Jimenez Gaussian mipmap pyramid, quarter-circle bevel refraction, 5-step Cauchy RGB prism dispersion, live-framebuffer modal refraction, 6 presets + HSV custom palette + Accent Hue Shift + `Clear`/`Frost`/`Prism`/`Subtle` profiles + `Reduce transparency`/`Reduce motion`.
- **Creative Studio Tools**: Direct 3D viewport sculpting (`Orbit`, `Pick`, `Draw`, `Prune`, `Bend`), **Breed 3×3 Evolutionary Gallery**, visual **SpeedTree-style Hierarchy Mini-Map**, visual **PBR Texture Swatch Grid**, 1-click **Curve Presets**, **real 3D cached thumbnails** across all 46 Samples and 24 Presets, native OS `rfd` Open/Save dialogs, Drag & Drop (`.ntree.json`, `.tre`, `.obj`, `.png`), and full keyboard shortcuts (`Ctrl+Z/Y/O/S`, `F`, `1-4`, `Space`, `R`, `G`, `W`, `H`, `B`, `S`).
- **Live Ecosystem Bridges**: Built-in **Live MCP ↔ GUI Hot-Sync** (`127.0.0.1:47821`) + 1-click **Send to Blender** (`:9876`) & **Send to Unity** (`:8080`).

### 4. 40-Tool Native Stdio MCP Server (`nyades-tree mcp`) & 109 KB WebAssembly Studio (`web/`)
- Zero GUI spawn, `<1 ms` parameter mutation + rebuild (**880 µs** server avg across 100 rapid edits), live-syncing automatically to any open Studio window.
- Pure-Rust **109 KB `wasm32-unknown-unknown`** WebGL2 Studio in `web/index.html` with live sliders and instant in-browser `.glb` downloads.

---

## Workspace Layout

- `crates/tree-core` — Procedural 3D botany engine, `proc_tex` PBR synth, SAH BVH AO, silhouette-preserving LOD & decimator, Octahedral Impostor baker, UV2 & 1-DC Atlas packer, Binary FBX 7.4 / Embedded GLB / OBJ exporters, inverse silhouette fitter, live sync & bridges.
- `crates/tree-cli` (`nyades-tree`) — Full CLI, 40-tool JSON-RPC 2.0 stdio MCP server (`nyades-tree mcp`), and 1,000-case verifier (`nyades-tree bench --cases 1000`).
- `crates/tree-gui` (`nyades-tree-gui`) — Native OpenGL 3.3 PBR + Apple Liquid Glass 3D Studio.
- `crates/tree-wasm` & `web/` — 109 KB zero-glue WebAssembly engine + interactive WebGL2 browser studio (`web/index.html`).
- `scripts/` — `sync_treeit_samples.py` (clean-room 1-to-1 Tree It sample cache baker) and `test_mcp_stdio.py` (40-tool stdio MCP test suite).
- `.github/workflows/ci.yml` — Cross-platform CI (`Windows`, `Ubuntu`, `macOS`), 1,000-case benchmark gate, Release bundle artifacts, and WASM build.

---

## Quick Start

```powershell
# Build release binaries (CLI + MCP + Liquid Glass Studio GUI)
cargo build --release --workspace

# Run all 9 workspace unit & integration tests (core botany/export + WCAG Liquid Glass theme)
cargo test --release --workspace

# Run 1,000-case randomized stress, determinism, height-law, export, and <1ms latency benchmark
.\target\release\nyades-tree.exe bench --cases 1000

# Inverse-fit a 5.0m conifer silhouette in ~20ms and export embedded-texture GLB
.\target\release\nyades-tree.exe fit --height 5.0 --species spruce --export exports\fitted_spruce.glb

# Export a cohesive 6-species Japanese Garden GLB biome pack
.\target\release\nyades-tree.exe biome japanese_garden exports\japanese_garden --format glb

# Export a Unity/Blender-ready Single-File LOD0..LOD3 + Imposter Binary FBX 7.4
.\target\release\nyades-tree.exe --preset sakura lod-group exports\sakura_lodgroup.fbx --imposter

# Launch the native Liquid Glass 3D Studio GUI
.\target\release\nyades-tree-gui.exe sakura --theme dark --human
.\target\release\nyades-tree-gui.exe bonsai --theme light --split
.\target\release\nyades-tree-gui.exe alpine_pine --theme ocean --grove
.\target\release\nyades-tree-gui.exe autumn_maple --view breed

# Build the 109 KB WebAssembly Studio module
cargo build --manifest-path crates\tree-wasm\Cargo.toml --target wasm32-unknown-unknown --release
```

---

## Native MCP Configuration (40 Tools)

```json
{
  "mcpServers": {
    "nyadesTree": {
      "command": "C:\\path\\to\\nyades-tree\\target\\release\\nyades-tree.exe",
      "args": ["mcp"]
    }
  }
}
```

Exposes 40 tools: `tree_status`, `tree_list_library`, `tree_list_samples`, `tree_load_sample`, `tree_load_preset`, `tree_new`, `tree_open`, `tree_open_component`, `tree_save`, `tree_undo`, `tree_redo`, `tree_randomize`, `tree_list_generators`, `tree_add_generator`, `tree_generator_action`, `tree_list_parameters`, `tree_set_parameters`, `tree_set_curve`, `tree_set_texture`, `tree_load_custom_mesh`, `tree_calculate_ao`, `tree_clear_ao`, `tree_generate_lods`, `tree_generate_imposter`, `tree_set_view`, `tree_set_lighting`, `tree_set_export_options`, `tree_render_to_texture`, `tree_export`, `tree_batch_export`, `tree_benchmark`, `tree_set_macro_env`, `tree_budget_report`, `tree_pack_atlas`, `tree_bake_octahedral_imposter`, `tree_export_lod_group`, `tree_fit_silhouette`, `tree_breed_mutations`, `tree_generate_biome`, and `tree_push_live`.

## License

MIT License — see [LICENSE](LICENSE).
