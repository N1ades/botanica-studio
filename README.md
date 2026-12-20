# Nyades Tree v0.6.0

Clean-room native Rust 3D procedural **trees, bushes, flowers & vines** generator, sub-millisecond CLI & 40-tool stdio MCP server with Live Hot-Sync, exact 1-to-1 Tree It `samples Library` loader, 24 zero-asset procedural PBR textures, **Apple Liquid Glass (Quota Watch edition)** OpenGL 3.3 Desktop Studio, and **161 KB WebAssembly WebGL2 Studio**.

<p align="center">
  <img src="docs/preview-wisteria-vines.png" alt="Nyades Tree Studio v0.6 — Cascading 3D Wisteria Tree & Dedicated Vine Inspector Tab" width="100%">
</p>

<details>
<summary>More v0.6 & v0.5 previews — 3D Rose Bush, Wildflower Meadow, 38-Species Filtered Gallery, Sakura PBR + SSS, Space Colonization Bonsai, 3×3 Grove, Breed 3×3, and 46 Samples</summary>
<p align="center">
  <img src="docs/preview-rose-bush.png" alt="Rose Bush with Sculpted 3D Crimson & Blush Roses and 3D Flower Corolla Selector" width="100%">
  <img src="docs/preview-wildflower-meadow.png" alt="Wildflower Meadow — Multi-Species 3D Daisies, Bluebells & Coral Tulips in Forest Liquid Glass" width="100%">
  <img src="docs/preview-presets-38.png" alt="38 Built-In Procedural Species Gallery with Category Filter Pills & 8 Biome Packs" width="100%">
  <img src="docs/preview-studio-dark.png" alt="Nyades Tree Studio — Sakura PBR + Leaf SSS + PCF Shadows + 1.75m Scale Reference" width="100%">
  <img src="docs/preview-split-bonsai.png" alt="Light Liquid Glass — Space Colonization Bonsai & A/B Split-Screen PBR/Wireframe Curtain" width="100%">
  <img src="docs/preview-grove-snow.png" alt="Ocean Liquid Glass — 3×3 Instanced Forest Grove & Snow Accumulation" width="100%">
  <img src="docs/preview-breed-3x3.png" alt="Evolutionary Breed 3×3 Mutation Gallery" width="100%">
  <img src="docs/preview-samples.png" alt="Tree It CC-BY Samples Library Browser with Real 3D Thumbnails" width="100%">
  <img src="docs/preview-export-modal.png" alt="Export, Baking & Live Bridges Modal with Live MCP Hot-Sync Refraction" width="100%">
</p>
</details>

---

## What's Inside v0.6.0

### 1. Sub-Millisecond Rust Botanical Engine (`tree-core`)
- **Verified Speed & Fidelity**: **1,000 / 1,000** randomized stress cases passed (`100.0%`), **408.7 µs** average build (**192.6 µs** median across all 38 trees, bushes, flowers & vine species), **0.37 µs** parameter mutation, **0.0019 mm** max height-law error, **270.8 µs** avg exact 1:1 Tree It sample load, and **100/100** bit-exact determinism.
- **Dedicated 3D Vine, Ivy, Liana & Wisteria Generator (`TabKind::Vine`)**: 4 procedural growth modes — **`HelicalClimb`** (spiraling around trunks & branches with configurable turns and bark hug offset), **`HangingCurtain`** (gravity-draped wisteria racemes, hanging moss, and pergola curtains), **`CatenaryBridge`** (hyperbolic-sag rainforest lianas spanning across branches), and **`GroundCreeper`** (meandering ground runners that automatically climb up and over `ObstacleBox` walls), each with paired stem tubes, outward-facing foliage cards, and 3D blooms.
- **True 3D Sculpted Multi-Petal Flower Corollas (`FlowerStyle`)**: 9 dedicated 3D floral geometries (`Rose`, `Lily`, `Daisy`, `Lotus`, `Sunflower`, `Hydrangea`, `Tulip`, `Wisteria`, `Bell`) with cupped ovate petals, domed stamen/seed cushions, green sepal calyx cups, base-to-tip vertex color gradients, and backlit subsurface scattering, usable on both `Leaf` and `Vine` layers.
- **18 One-Click Generator Presets**: `Trunk`, `Branch`, `Twig`, `Roots`, `Knots`, `Leaf`, `Frond`, `Flower`, `Wildflowers`, `Bush`, `Hedge`, `RoseBush`, `Vine`, `Ivy`, `Liana`, `HangingMoss`, `Wisteria`, and `Mesh` (including base-attached compound shrub & flower kits you can add directly onto any tree).
- **24 Built-In Zero-Asset Procedural PBR Texture Sets (`proc://`)**: 7 tileable bark sets (`oak_fissured`, `birch_peeling`, `pine_scaly`, `beech_smooth`, `sakura_lenticel`, `mossy_ancient`, `vine_green`), 11 foliage/shrub/vine card sets (`oak_cluster`, `spruce_needles`, `birch_leaves`, `maple_autumn`, `sakura_blossom`, `palm_frond`, `fern_blade`, `ivy_heart`, `boxwood_dense`, `rose_foliage`, `hanging_moss`), and 6 floral card sets (`rose_bloom`, `wisteria_raceme`, `hydrangea_cluster`, `daisy_meadow`, `sunflower_head`, `lavender_spike`) — each generating cached **Diffuse, Normal, Roughness, and Translucency** maps.
- **38 Built-In Species + 8 Biome Packs**:
  - **Trees (23)**: `spruce`, `spruce_2m_4br`, `oak`, `birch`, `maple`, `autumn_maple`, `sakura`, `bonsai`, `pine`, `alpine_pine`, `willow`, `fir`, `cypress`, `redwood`, `acacia`, `baobab`, `apple_blossom`, `dead_tree`, `bamboo`, `palm`, `tropical_fern`, `stump`, `branch_only`
  - **Bushes & Shrubs (6)**: `bush`, `rose_bush`, `hydrangea_bush`, `berry_bush`, `boxwood_hedge`, `azalea_shrub`
  - **Flowers (4)**: `lavender_clump`, `sunflower`, `wildflower_meadow`, `lotus_pond`
  - **Vines & Draped Trees (5)**: `wisteria_tree`, `ivy_oak`, `jungle_liana`, `hanging_ivy`, `bramble_vine`
  - **8 Cohesive Biome Packs**: `temperate_forest`, `japanese_garden`, `boreal_taiga`, `savanna_desert`, `tropical_jungle`, `winter_alpine`, `flower_meadow`, `overgrown_ruins`.
- **Next-Gen Botany**: Macro **Age**, **Season**, **Snow Accumulation**, **Spherical Crown Leaf Normal Transfer**, **Branch Collar Welding**, **3D Space Colonization** (`Sphere`, `Cone`, `Dome`, `BonsaiCloud`, `Arch` + Leonardo pipe-model tapering), **3D Obstacle Avoidance**, **SAH BVH Vertex AO + Bent Normals** (~1.6 ms), **Inverse Silhouette Fitting** (~16 ms), and non-destructive **3D Sculpt Overrides**.

### 2. Game-Ready, VRChat, Unity, Unreal & Blender Export Pipeline
- **True Kaydara Binary FBX 7.4** (zlib-compressed — natively supported by Blender, Unity, and Unreal) + ASCII FBX fallback.
- **Self-Contained glTF 2.0 (`.glb`) with Embedded PNG PBR Textures** (Diffuse + Normal + `alphaCutoff` + `TEXCOORD_1` Lightmap UV2 + Wind `COLOR_0`).
- **Single-File LODGroup Export**: Packs `LOD0..LOD3` (with automatic vine/flower LOD thinning + optional Imposter) into one Unity/Unreal/Blender Binary FBX or GLB, plus arbitrary mesh decimation for 1:1 cached Tree It samples.
- **Octahedral 8×8 Hemisphere Impostor Baker**, **1-Draw-Call PBR Atlas Packer**, **Non-Overlapping Lightmap UV2**, **VRChat Budget Meter** (`Quest World`, `PC VRChat`, `Game Standard`, `Hero Cinematic`), and 5 Engine Wind Profiles (`Default`, `Unity Nature`, `Unreal PivotPainter`, `VRChat Poiyomi`, `Godot Spatial`).

### 3. OpenGL 3.3 PBR + Apple Liquid Glass Studio (`nyades-tree-gui`)
- **Real-Time PBR Viewport**: Screen-space normal mapping, GGX roughness specular, **Leaf & 3D Flower Petal Subsurface Scattering (SSS)** backlit glow, **1536×1536 9-tap PCF Directional Shadow Map**, soft ground shadow catcher, ACES Filmic tone mapping, async background texture decoding, **1.75m Human Scale Silhouette**, **3×3 Instanced Forest Grove**, and draggable **A/B Split-Screen Comparison Curtain**.
- **Apple Liquid Glass Compositor**: Continuous squircles (`n=2.83`) & floating capsules (`n=2.18`), 5-level 13-tap Jorge Jimenez Gaussian mipmap pyramid, quarter-circle bevel refraction, 5-step Cauchy RGB prism dispersion, live-framebuffer modal refraction, 6 presets + HSV custom palette + Accent Hue Shift + `Clear`/`Frost`/`Prism`/`Subtle` profiles + `Reduce transparency`/`Reduce motion`.
- **Creative Studio Tools**: Dedicated **Vine Inspector Tab** & **3D Flower Corolla Picker**, 5-node SpeedTree-style Hierarchy Mini-Map (`Tr → Br → Lf → Vn → Ms`), 15-button sidebar generator palette, category-filtered **38-Species & 8-Biome Gallery** (`All`, `Trees`, `Bushes`, `Flowers`, `Vines`), Direct 3D sculpting (`Orbit`, `Pick`, `Draw`, `Prune`, `Bend`), **Breed 3×3 Gallery**, visual **PBR Foliage & Flower Swatch Grids**, real 3D cached thumbnails, native OS `rfd` dialogs, Drag & Drop, and full keyboard shortcuts.
- **Live Ecosystem Bridges**: Built-in **Live MCP ↔ GUI Hot-Sync** (`127.0.0.1:47821`) + 1-click **Send to Blender** (`:9876`) & **Send to Unity** (`:8080`).

### 4. 40-Tool Native Stdio MCP Server (`nyades-tree mcp`) & 161 KB WebAssembly Studio (`web/`)
- Zero GUI spawn, `<1 ms` parameter mutation + rebuild (**695 µs** server avg / **788 µs** full stdio RTT across 100 rapid edits; 46/46 automated MCP checks passed), live-syncing automatically to any open Studio window.
- Pure-Rust **161 KB `wasm32-unknown-unknown`** WebGL2 Studio in `web/index.html` with 34 live species (including wisteria, roses, hydrangeas, ivy oak, lianas, sunflowers, meadow wildflowers & lotus pond) and instant in-browser `.glb` downloads.

---

## Workspace Layout

- `crates/tree-core` — Procedural 3D botany engine (trees, bushes, 3D flowers & 4-mode vines), 24 `proc_tex` PBR synths, SAH BVH AO, silhouette-preserving LOD & decimator, Octahedral Impostor baker, UV2 & 1-DC Atlas packer, Binary FBX 7.4 / Embedded GLB / OBJ exporters, inverse silhouette fitter, live sync & bridges.
- `crates/tree-cli` (`nyades-tree`) — Full CLI, 40-tool JSON-RPC 2.0 stdio MCP server (`nyades-tree mcp`), and 1,000-case verifier (`nyades-tree bench --cases 1000`).
- `crates/tree-gui` (`nyades-tree-gui`) — Native OpenGL 3.3 PBR + Apple Liquid Glass 3D Studio.
- `crates/tree-wasm` & `web/` — 161 KB zero-glue WebAssembly engine + interactive WebGL2 browser studio (`web/index.html`).
- `scripts/` — `sync_treeit_samples.py` (clean-room 1-to-1 Tree It sample cache baker) and `test_mcp_stdio.py` (46-check stdio MCP test suite).
- `.github/workflows/ci.yml` — Cross-platform CI (`Windows`, `Ubuntu`, `macOS`), 1,000-case benchmark gate, Release bundle artifacts, and WASM build.

---

## Quick Start

```powershell
# Build release binaries (CLI + MCP + Liquid Glass Studio GUI)
cargo build --release --workspace

# Run all 10 workspace unit & integration tests (core botany/flowers/vines + WCAG Liquid Glass theme)
cargo test --release --workspace

# Run 1,000-case randomized stress, determinism, height-law, export, and <1ms latency benchmark
.\target\release\nyades-tree.exe bench --cases 1000

# Export cohesive 6-species Flower Meadow or Overgrown Ruins GLB biome packs
.\target\release\nyades-tree.exe biome flower_meadow exports\flower_meadow --format glb
.\target\release\nyades-tree.exe biome overgrown_ruins exports\overgrown_ruins --format glb

# Export a Unity/Blender-ready Single-File LOD0..LOD3 + Imposter Binary FBX 7.4
.\target\release\nyades-tree.exe --preset wisteria_tree lod-group exports\wisteria_lodgroup.fbx --imposter

# Launch the native Liquid Glass 3D Studio GUI on trees, bushes, flowers, or vines
.\target\release\nyades-tree-gui.exe wisteria_tree --tab vine --theme dark
.\target\release\nyades-tree-gui.exe rose_bush --tab leaf --theme dark
.\target\release\nyades-tree-gui.exe wildflower_meadow --tab leaf --theme forest
.\target\release\nyades-tree-gui.exe ivy_oak --tab vine --theme light --human
.\target\release\nyades-tree-gui.exe sunflower --view presets --theme dark

# Build the 161 KB WebAssembly Studio module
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
