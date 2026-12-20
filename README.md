# Nyades Tree v0.7.0

Clean-room native Rust 3D procedural **trees, bushes, grasses, culinary herbs, flowers, houseplants, vines & vegetable crops** generator, sub-millisecond CLI & 40-tool stdio MCP server with Live Hot-Sync, exact 1-to-1 Tree It `samples Library` loader, 47 zero-asset 512×512 procedural PBR textures, **Apple Liquid Glass (Quota Watch edition)** OpenGL 3.3 Desktop Studio, and **256 KB WebAssembly WebGL2 Studio**.

<p align="center">
  <img src="docs/preview-wisteria-vines.png" alt="Nyades Tree Studio v0.7 — Cascading 3D Wisteria Tree & Dedicated Vine Inspector Tab" width="100%">
</p>

<details>
<summary>More v0.7, v0.6 & v0.5 previews — Hanging Ivy Pergola, Tomato Plant, Pumpkin Vine, Golden Wheat Field, 3D Rose Bush, Sunflowers, 56-Species Gallery, Sakura PBR + SSS, Space Colonization Bonsai, 3×3 Grove, Breed 3×3, and 46 Samples</summary>
<p align="center">
  <img src="docs/preview-hanging-ivy.png" alt="Hanging Ivy Pergola — 5-Lobed Palmate English Ivy Cascade with Climbing Post Vines" width="100%">
  <img src="docs/preview-tomato-plant.png" alt="Tomato Plant — Staked Indeterminate Vine with Pinnate Foliage & Hanging 3D Tomatoes" width="100%">
  <img src="docs/preview-pumpkin-vine.png" alt="Pumpkin Vine — Meandering Runners, Sky-Facing Umbrella Leaves & Sculpted 10-Ribbed Pumpkins" width="100%">
  <img src="docs/preview-wheat-field.png" alt="Wheat Field — Ripened Harvest Straw-Gold Culms & Dense Bearded Grain Ears" width="100%">
  <img src="docs/preview-rose-bush.png" alt="Rose Bush — Deeply Cupped 3D Ruby & Blush Roses over Serrated Foliage" width="100%">
  <img src="docs/preview-sunflower.png" alt="Sunflower — Matte Fibonacci Seed Discs, Ochre Pollen Rings & Nodding Stalks in Ocean Liquid Glass" width="100%">
  <img src="docs/preview-wildflower-meadow.png" alt="Wildflower Meadow — Multi-Species 3D Daisies, Bluebells & Coral Tulips" width="100%">
  <img src="docs/preview-presets-56.png" alt="56 Built-In Procedural Species Gallery with 8 Category Filters & 10 Biome Packs" width="100%">
  <img src="docs/preview-studio-dark.png" alt="Nyades Tree Studio — Sakura PBR + Leaf SSS + PCF Shadows + 1.75m Scale Reference" width="100%">
  <img src="docs/preview-split-bonsai.png" alt="Light Liquid Glass — Space Colonization Bonsai & A/B Split-Screen PBR/Wireframe Curtain" width="100%">
  <img src="docs/preview-grove-snow.png" alt="Ocean Liquid Glass — 3×3 Instanced Forest Grove & Snow Accumulation" width="100%">
  <img src="docs/preview-breed-3x3.png" alt="Evolutionary Breed 3×3 Mutation Gallery" width="100%">
  <img src="docs/preview-samples.png" alt="Tree It CC-BY Samples Library Browser with Real 3D Thumbnails" width="100%">
  <img src="docs/preview-export-modal.png" alt="Export, Baking & Live Bridges Modal with Live MCP Hot-Sync Refraction" width="100%">
</p>
</details>

---

## What's Inside v0.7.0

### 1. Sub-Millisecond Rust Botanical Engine (`tree-core`)
- **Verified Speed & Fidelity**: **1,000 / 1,000** randomized stress cases passed (`100.0%`), **270.2 µs** average build (**200.1 µs** median across all 56 species; **99.8% < 1 ms**), **0.32 µs** parameter mutation, **0.0019 mm** max height-law error, **162.7 µs** avg exact 1:1 Tree It sample load, and **100/100** bit-exact determinism.
- **56 Built-In Scientifically Grounded Species + 10 Biome Packs**:
  - **Trees (23)**: `spruce`, `spruce_2m_4br`, `oak`, `birch`, `maple`, `autumn_maple`, `sakura`, `bonsai`, `pine`, `alpine_pine`, `willow`, `fir`, `cypress`, `redwood`, `acacia`, `baobab`, `apple_blossom`, `dead_tree`, `bamboo`, `palm`, `tropical_fern`, `stump`, `branch_only`
  - **Bushes & Shrubs (6)**: `bush`, `rose_bush`, `hydrangea_bush`, `berry_bush`, `boxwood_hedge`, `azalea_shrub`
  - **Grasses & Culinary Herbs (6)**: `meadow_grass`, `wheat_field`, `pampas_grass`, `cattail_reed`, `basil_herb`, `rosemary_herb`
  - **Flowers (7)**: `lavender_clump`, `sunflower`, `wildflower_meadow`, `lotus_pond`, `red_poppy`, `orchid`, `peony_bush`
  - **Houseplants & Succulents (3)**: `monstera`, `aloe_vera`, `snake_plant`
  - **Vines & Draped Trees (5)**: `wisteria_tree`, `ivy_oak`, `jungle_liana`, `hanging_ivy`, `bramble_vine`
  - **Vegetables & Garden Crops (6)**: `tomato_plant`, `pumpkin_vine`, `corn_stalk`, `cabbage_patch`, `carrot_plant`, `strawberry_patch`
  - **10 Cohesive Biome Packs**: `temperate_forest`, `japanese_garden`, `boreal_taiga`, `savanna_desert`, `tropical_jungle`, `winter_alpine`, `flower_meadow`, `overgrown_ruins`, `kitchen_garden`, `wild_grassland`.
- **13 Sculpted 3D Multi-Petal Flower Corollas (`FlowerStyle`)**: `Rose`, `Lily`, `Daisy`, `Lotus`, `Sunflower`, `Hydrangea`, `Tulip`, `Wisteria`, `Bell`, `Poppy`, `Orchid`, `LavenderSpike`, and `Peony` — built with inward-cupped rounded velvety petals (`proc://flower/petal_soft` PBR alpha mask), matte seed/stamen cushions, green calyx cups, throat-to-tip analytical AO, and backlit subsurface scattering.
- **8 Sculpted 3D Botanical Crop & Rosette Primitives (`PrimitiveType`)**: `Pumpkin` (10-ribbed with curled green peduncle), `Tomato` (5-lobed with 5-star sepal calyx), `CornEar` (kernel cob wrapped in peeling green husks), `BellPepper` (4-lobed glossy), `Strawberry` (conical seeded with green cap), `CabbageHead` (4-tier imbricate cupped spiral rosette), `AloeRosette` (golden-angle 137.5° fleshy toothed blades), and `CarrotRoot` (ringed orange taproot crown).
- **Dedicated 3D Vine, Ivy, Liana & Wisteria Generator (`TabKind::Vine`)**: 4 procedural growth modes — **`HelicalClimb`**, **`HangingCurtain`** (auto-grounded timber pergola frame with climbing post vines for standalone curtains, elevated canopy filtering, and lightweight 3-fin crossed wisteria chandeliers), **`CatenaryBridge`** (far-spanning woody lianas), and **`GroundCreeper`** (sinusoidal meandering ground runners + parabolic `arch_height_m` arching bramble canes + obstacle climbing).
- **47 Built-In 512×512 Zero-Asset Procedural PBR Texture Sets (`proc://`)**: 8 tileable bark sets, 32 species-accurate foliage/grass/herb/crop card sets (including 5-lobed palmate English ivy, fenestrated Monstera, cupped sweet basil, tiger-banded snake plant, bearded wheat ears, pampas plumes, branched corn tassels, smooth orchid strap leaves, pinnate tomato & carrot fronds), and 7 floral PBR sets — all with 8-pass RGB edge-bleed alpha dilation for halo-free mipmaps.
- **21 One-Click Generator Kits**: `Trunk`, `Branch`, `Twig`, `Roots`, `Knots`, `Leaf`, `Frond`, `Flower`, `Wildflowers`, `Bush`, `Hedge`, `RoseBush`, `Grass`, `Herb`, `Vegetable`, `Vine`, `Ivy`, `Liana`, `HangingMoss`, `Wisteria`, and `Mesh`.
- **Next-Gen Botany**: Macro **Age**, **Season**, **Snow Accumulation**, **Spherical Crown Leaf Normal Transfer**, **Branch Collar Welding**, **3D Space Colonization** (`Sphere`, `Cone`, `Dome`, `BonsaiCloud`, `Arch`), **3D Obstacle Avoidance**, **SAH BVH Vertex AO + Bent Normals** (~1.2 ms), **Inverse Silhouette Fitting**, and non-destructive **3D Sculpt Overrides**.

### 2. Game-Ready, VRChat, Unity, Unreal & Blender Export Pipeline
- **True Kaydara Binary FBX 7.4** (zlib-compressed — natively supported by Blender, Unity, and Unreal) + ASCII FBX fallback.
- **Self-Contained glTF 2.0 (`.glb`) with Embedded PNG PBR Textures** (Diffuse + Normal + `alphaCutoff` + `TEXCOORD_1` Lightmap UV2 + Wind `COLOR_0`).
- **Single-File LODGroup Export**: Packs `LOD0..LOD3` (with automatic vine/flower LOD thinning + optional Imposter) into one Unity/Unreal/Blender Binary FBX or GLB, plus arbitrary mesh decimation for 1:1 cached Tree It samples.
- **Octahedral 8×8 Hemisphere Impostor Baker**, **1-Draw-Call PBR Atlas Packer**, **Non-Overlapping Lightmap UV2**, **VRChat Budget Meter** (`Quest World`, `PC VRChat`, `Game Standard`, `Hero Cinematic`), and 5 Engine Wind Profiles (`Default`, `Unity Nature`, `Unreal PivotPainter`, `VRChat Poiyomi`, `Godot Spatial`).

### 3. OpenGL 3.3 Linear PBR + Apple Liquid Glass Studio (`nyades-tree-gui`)
- **Real-Time Linear PBR Viewport**: True sRGB-to-Linear-to-ACES-to-sRGB shading, unflipped spherical crown normals on double-sided foliage, warm emerald/petal omnidirectional subsurface bounce (zero muddy shadow sides), screen-space normal mapping, **1536×1536 9-tap PCF Directional Shadow Map**, soft ground shadow catcher, async background texture decoding, **1.75m Human Scale Silhouette**, **3×3 Instanced Forest Grove**, draggable **A/B Split-Screen Comparison Curtain**, and built-in GPU `--screenshot <path.png>` capture.
- **Apple Liquid Glass Compositor**: Continuous squircles (`n=2.83`) & floating capsules (`n=2.18`), 5-level 13-tap Jorge Jimenez Gaussian mipmap pyramid, quarter-circle bevel refraction, 5-step Cauchy RGB prism dispersion, live-framebuffer modal refraction, 6 presets + HSV custom palette + Accent Hue Shift + `Clear`/`Frost`/`Prism`/`Subtle` profiles + `Reduce transparency`/`Reduce motion`.
- **Creative Studio Tools**: Dedicated **Vine Inspector Tab** (with `Arch Height` control), 14-style **3D Flower Corolla Picker**, 13-primitive **Botanical Mesh Picker**, 5-node Hierarchy Mini-Map (`Tr → Br → Lf → Vn → Ms`), clean 2-column sidebar generator palette, category-filtered **56-Species & 10-Biome Gallery** (`All`, `Trees`, `Bushes`, `Grasses`, `Flowers`, `Plants`, `Vines`, `Veggies`), Direct 3D sculpting (`Orbit`, `Pick`, `Draw`, `Prune`, `Bend`), **Breed 3×3 Gallery**, visual **PBR Swatch Grids**, real 3D cached thumbnails, native OS `rfd` dialogs, and Drag & Drop.
- **Live Ecosystem Bridges**: Built-in **Live MCP ↔ GUI Hot-Sync** (`127.0.0.1:47821`) + 1-click **Send to Blender** (`:9876`) & **Send to Unity** (`:8080`).

### 4. 40-Tool Native Stdio MCP Server (`nyades-tree mcp`) & 256 KB WebAssembly Studio (`web/`)
- Zero GUI spawn, `<1 ms` parameter mutation + rebuild (**842 µs** server avg / **912 µs** full stdio RTT across 100 rapid edits; 46/46 automated MCP checks passed), live-syncing automatically to any open Studio window.
- Pure-Rust **256 KB `wasm32-unknown-unknown`** WebGL2 Studio in `web/index.html` with 52 live species (including vegetables, grasses, herbs, houseplants, flowers, bushes, vines & trees) and instant in-browser `.glb` downloads.

---

## Workspace Layout

- `crates/tree-core` — Procedural 3D botany engine (56 species, 13 3D flower corollas, 8 botanical 3D primitives, 4-mode vines), 47 512×512 `proc_tex` PBR synths, SAH BVH AO, silhouette-preserving LOD & decimator, Octahedral Impostor baker, UV2 & 1-DC Atlas packer, Binary FBX 7.4 / Embedded GLB / OBJ exporters, inverse silhouette fitter, live sync & bridges.
- `crates/tree-cli` (`nyades-tree`) — Full CLI, 40-tool JSON-RPC 2.0 stdio MCP server (`nyades-tree mcp`), and 1,000-case verifier (`nyades-tree bench --cases 1000`).
- `crates/tree-gui` (`nyades-tree-gui`) — Native OpenGL 3.3 Linear PBR + Apple Liquid Glass 3D Studio with `--screenshot` GPU capture.
- `crates/tree-wasm` & `web/` — 256 KB zero-glue WebAssembly engine + interactive WebGL2 browser studio (`web/index.html`).
- `scripts/` — `sync_treeit_samples.py` (clean-room 1-to-1 Tree It sample cache baker) and `test_mcp_stdio.py` (46-check stdio MCP test suite).
- `.github/workflows/ci.yml` — Cross-platform CI (`Windows`, `Ubuntu`, `macOS`), 1,000-case benchmark gate, Release bundle artifacts, and WASM build.

---

## Quick Start

```powershell
# Build release binaries (CLI + MCP + Liquid Glass Studio GUI)
cargo build --release --workspace

# Run all 10 workspace unit & integration tests (56 species, 47 512px PBR sets, 13 flowers, 8 veggies, 10 biomes)
cargo test --release --workspace

# Run 1,000-case randomized stress, determinism, height-law, export, and <1ms latency benchmark
.\target\release\nyades-tree.exe bench --cases 1000

# Export cohesive Kitchen Garden or Wild Grassland GLB biome packs
.\target\release\nyades-tree.exe biome kitchen_garden exports\kitchen_garden --format glb
.\target\release\nyades-tree.exe biome wild_grassland exports\wild_grassland --format glb

# Export a Unity/Blender-ready Single-File LOD0..LOD3 + Imposter Binary FBX 7.4
.\target\release\nyades-tree.exe --preset wisteria_tree lod-group exports\wisteria_lodgroup.fbx --imposter

# Launch the native Liquid Glass 3D Studio GUI on any of the 56 species (or capture a GPU PNG directly)
.\target\release\nyades-tree-gui.exe wisteria_tree --tab vine --theme dark
.\target\release\nyades-tree-gui.exe tomato_plant --tab mesh --theme dark
.\target\release\nyades-tree-gui.exe pumpkin_vine --tab mesh --theme dark
.\target\release\nyades-tree-gui.exe hanging_ivy --tab vine --theme dark
.\target\release\nyades-tree-gui.exe wheat_field --screenshot exports\wheat_field.png

# Build the 256 KB WebAssembly Studio module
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
