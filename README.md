# Botanica Studio v0.8.0

Clean-room native Rust 3D procedural **botanical flora studio** — **156 built-in species** (temperate & fruit trees, tropical exotics, bushes, culinary herbs, grasses, ornamentals, houseplants, ferns, succulents, cacti, fungi, vines & orchard crops), **87 zero-asset 512×512 procedural PBR texture sets**, **23 sculpted 3D flowers**, **29 sculpted 3D botanical primitives**, **14 cohesive Biome Packs**, sub-millisecond CLI & 40-tool stdio MCP server with Live Hot-Sync, exact 1-to-1 Tree It `samples Library` loader, **Apple Liquid Glass (Quota Watch edition)** OpenGL 3.3 Desktop Studio with **64-sample physical thin-lens optical DoF + 512-tap GTAO headless photography mode**, and an **823 KB WebAssembly WebGL2 Studio**.

<p align="center">
  <img src="docs/preview-botanical-photo-gallery.png" alt="Botanica Studio v0.8.0 — Native OpenGL 3.3 Physical Photography Showcase (64-Sample Thin-Lens DoF & 512-Tap GTAO)" width="100%">
</p>

<p align="center">
  <img src="docs/preview-new-100-species.png" alt="Botanica Studio v0.8.0 — 24 Sampled Species from the +100 New Flora Expansion (156 Built-In Total)" width="100%">
</p>

<details>
<summary>Studio Liquid Glass UI & v0.8 / v0.7 Previews — Dark & Light Liquid Glass Viewports, 156-Species & 14-Biome Gallery, Wisteria Vines, Hanging Ivy, Tomato, Pumpkin, Wheat, Roses, Sunflowers, Bonsai & Samples</summary>
<p align="center">
  <img src="docs/preview-studio-dark.png" alt="Botanica Studio v0.8.0 — Dark Liquid Glass Studio with 3D Hybrid Tea Red Rose & 24 Flower Corollas" width="100%">
  <img src="docs/preview-studio-light.png" alt="Botanica Studio v0.8.0 — Light Liquid Glass Studio with Fenestrated Monstera Deliciosa" width="100%">
  <img src="docs/preview-presets-156.png" alt="Botanica Studio v0.8.0 — 156 Built-In Procedural Species Gallery with 9 Category Filters, Search & 14 Biome Packs" width="100%">
  <img src="docs/preview-wisteria-vines.png" alt="Cascading 3D Wisteria Tree & Dedicated Vine Inspector Tab" width="100%">
  <img src="docs/preview-hanging-ivy.png" alt="Hanging Ivy Pergola — 5-Lobed Palmate English Ivy Cascade with Climbing Post Vines" width="100%">
  <img src="docs/preview-tomato-plant.png" alt="Tomato Plant — Staked Indeterminate Vine with Pinnate Foliage & Hanging 3D Tomatoes" width="100%">
  <img src="docs/preview-pumpkin-vine.png" alt="Pumpkin Vine — Meandering Runners, Sky-Facing Umbrella Leaves & Sculpted 10-Ribbed Pumpkins" width="100%">
  <img src="docs/preview-wheat-field.png" alt="Wheat Field — Ripened Harvest Straw-Gold Culms & Dense Bearded Grain Ears" width="100%">
  <img src="docs/preview-rose-bush.png" alt="Rose Bush — Deeply Cupped 3D Ruby & Blush Roses over Serrated Foliage" width="100%">
  <img src="docs/preview-sunflower.png" alt="Sunflower — Matte Fibonacci Seed Discs, Ochre Pollen Rings & Nodding Stalks in Ocean Liquid Glass" width="100%">
  <img src="docs/preview-wildflower-meadow.png" alt="Wildflower Meadow — Multi-Species 3D Daisies, Bluebells & Coral Tulips" width="100%">
  <img src="docs/preview-split-bonsai.png" alt="Light Liquid Glass — Space Colonization Bonsai & A/B Split-Screen PBR/Wireframe Curtain" width="100%">
  <img src="docs/preview-grove-snow.png" alt="Ocean Liquid Glass — 3×3 Instanced Forest Grove & Snow Accumulation" width="100%">
  <img src="docs/preview-breed-3x3.png" alt="Evolutionary Breed 3×3 Mutation Gallery" width="100%">
  <img src="docs/preview-samples.png" alt="Tree It CC-BY Samples Library Browser with Real 3D Thumbnails" width="100%">
  <img src="docs/preview-export-modal.png" alt="Export, Baking & Live Bridges Modal with Live MCP Hot-Sync Refraction" width="100%">
</p>
</details>

---

## What's Inside v0.8.0

### 1. Sub-Millisecond Rust Botanical Engine (`tree-core`)
- **Verified Speed & Fidelity**: **1,000 / 1,000** randomized stress cases passed (`100.0%`), **238.4 µs** median build across all 156 species (**90.9% < 1 ms**, `1,097.0 µs` avg incl. ultra-high-poly 65-petal roses & rosettes), **0.22 µs** parameter mutation (`p95 = 0.6 µs`), **0.0019 mm** max height-law error, **46 / 46** exact 1:1 Tree It samples verified, and **100 / 100** bit-exact determinism.
- **156 Built-In Scientifically Grounded Species + 14 Cohesive Biome Packs**:
  - **Temperate, Fruit & Ornamental Trees (41)**: `spruce`, `spruce_2m_4br`, `oak`, `birch`, `maple`, `autumn_maple`, `sakura`, `bonsai`, `pine`, `alpine_pine`, `willow`, `fir`, `cypress`, `redwood`, `acacia`, `baobab`, `apple_blossom`, `dead_tree`, `bamboo`, `stump`, `branch_only`, plus 20 new species (`english_oak`, `silver_birch`, `weeping_willow_hero`, `magnolia_tree`, `jacaranda`, `ginkgo_biloba`, `olive_tree`, `lemon_tree`, `orange_tree`, `fig_tree`, `pomegranate_tree`, `peach_blossom`, `cherry_tree`, `walnut_tree`, `european_beech`, `horse_chestnut`, `larch_autumn`, `blue_spruce`, `cedar_lebanon`, `eucalyptus`).
  - **Tropical Trees, Palms & Architectural Exotics (14)**: `palm`, `tropical_fern`, plus 12 new species (`coconut_palm`, `date_palm`, `banana_plant`, `papaya_tree`, `banyan_tree`, `mangrove`, `dragon_blood_tree`, `travelers_palm`, `bird_of_paradise`, `fiddle_leaf_fig`, `rubber_plant`, `cacao_tree`).
  - **Bushes & Flowering Shrubs (16)**: `bush`, `rose_bush`, `hydrangea_bush`, `berry_bush`, `boxwood_hedge`, `azalea_shrub`, plus 10 new species (`camellia_bush`, `rhododendron`, `lilac_bush`, `forsythia`, `hibiscus_shrub`, `bougainvillea`, `jasmine_bush`, `oleander`, `holly_bush`, `juniper_shrub`).
  - **Grasses, Wetlands & Culinary Herbs (17)**: `meadow_grass`, `wheat_field`, `pampas_grass`, `cattail_reed`, `basil_herb`, `rosemary_herb`, plus 11 new species (`mint_herb`, `thyme_herb`, `sage_herb`, `parsley_herb`, `cilantro_herb`, `chives_herb`, `dill_herb`, `oregano_herb`, `lavender_english`, `papyrus_reed`, `japanese_blood_grass`).
  - **Garden, Wild & Exotic Flowers (27)**: `lavender_clump`, `sunflower`, `wildflower_meadow`, `lotus_pond`, `red_poppy`, `orchid`, `peony_bush`, plus 20 new species (`red_rose`, `white_lily`, `dahlia`, `chrysanthemum`, `red_tulip`, `daffodil`, `bearded_iris`, `blue_delphinium`, `foxglove`, `lupine`, `marigold`, `gerbera_daisy`, `carnation`, `anemone`, `protea_king`, `calla_lily`, `bleeding_heart`, `snowdrop`, `crocus`, `water_lily_pink`).
  - **Houseplants, Ferns, Succulents, Cacti & Fungi (18)**: `monstera`, `aloe_vera`, `snake_plant`, plus 15 new species (`boston_fern`, `maidenhair_fern`, `staghorn_fern`, `calathea`, `peace_lily`, `pothos_hanging`, `philodendron`, `zz_plant`, `jade_plant`, `echeveria`, `agave_blue`, `saguaro_cactus`, `prickly_pear`, `barrel_cactus`, `fly_agaric_cluster`).
  - **Vines & Draped Trees (5)**: `wisteria_tree`, `ivy_oak`, `jungle_liana`, `hanging_ivy`, `bramble_vine`.
  - **Vegetables, Fruits & Orchard Crops (18)**: `tomato_plant`, `pumpkin_vine`, `corn_stalk`, `cabbage_patch`, `carrot_plant`, `strawberry_patch`, plus 12 new species (`bell_pepper_plant`, `chili_pepper_plant`, `eggplant_bush`, `cucumber_vine`, `zucchini_plant`, `broccoli_plant`, `artichoke_plant`, `radish_plant`, `onion_plant`, `pineapple_plant`, `grape_vine`, `blueberry_bush`).
  - **14 Cohesive Biome Packs**: `temperate_forest`, `japanese_garden`, `boreal_taiga`, `savanna_desert`, `tropical_jungle`, `winter_alpine`, `flower_meadow`, `overgrown_ruins`, `kitchen_garden`, `wild_grassland`, `mediterranean_orchard`, `desert_oasis`, `botanical_conservatory`, and `english_cottage_garden`.
- **23 Sculpted 3D Multi-Petal Flower Corollas (`FlowerStyle`)**: `Rose`, `Lily`, `Daisy`, `Lotus`, `Sunflower`, `Hydrangea`, `Tulip`, `Wisteria`, `Bell`, `Poppy`, `Orchid`, `LavenderSpike`, `Peony`, plus 10 new v0.8 corollas (`Dahlia`, `Daffodil`, `Iris`, `Hibiscus`, `CallaLily`, `Protea`, `BleedingHeart`, `BirdOfParadise`, `DelphiniumSpike`, `Chrysanthemum`) with inward-cupped curved meshes, stamens/carpels, green calyx cups, and backlit SSS.
- **29 Sculpted 3D Botanical Crop, Succulent, Cactus & Fungi Primitives (`PrimitiveType`, 34 total)**: `Pumpkin`, `Tomato`, `CornEar`, `BellPepper`, `Strawberry`, `CabbageHead`, `AloeRosette`, `CarrotRoot`, plus 21 new v0.8 meshes (`Lemon`, `Orange`, `Fig`, `Pomegranate`, `Walnut`, `Coconut`, `BananaBunch`, `Pineapple`, `CacaoPod`, `ChiliPepper`, `Eggplant`, `Cucumber`, `Zucchini`, `BroccoliHead`, `Artichoke`, `Radish`, `OnionBulb`, `GrapeCluster`, `CactusRibbed`, `EcheveriaRosette`, `BarrelCactus`, `AmanitaMushroom` — with multi-tier spiral succulents, ribbed cacti, velum rings, and warted caps).
- **87 Built-In 512×512 Zero-Asset Procedural PBR Texture Sets (`proc://`)**: Tileable bark sets, botanical leaf/frond/herb/crop alpha-cutout cards (including fenestrated `Monstera`, painted `Calathea`, pinnate heirloom `Tomato`, `Ginkgo` fan leaves, scalloped `Olive`, `Fig`, `Grape`, `Eucalyptus`, `Staghorn`, `Maidenhair`, `Jade`, `Agave`), and floral/petal PBR sets — all with Sobel normal, roughness, translucency maps and 8-pass RGB edge-bleed dilation.
- **Dedicated 3D Vine Generator (`TabKind::Vine`) & Next-Gen Botany**: 4 vine growth modes (`HelicalClimb`, `HangingCurtain`, `CatenaryBridge`, `GroundCreeper`), Macro **Age**, **Season**, **Snow**, **Spherical Crown Leaf Normal Transfer**, **Branch Collar Welding**, **3D Space Colonization**, **3D Obstacle Avoidance**, **SAH BVH Vertex AO**, **Inverse Silhouette Fitting**, and non-destructive **3D Sculpt Overrides**.

### 2. Native OpenGL 3.3 Physical Photography & Headless Batch Renderer (`botanica-studio`)
- **Headless Offscreen Physical Photography (`--headless`, `--photo`, `--batch-render <manifest.json>`)**:
  - **64-Sample Sheared-Frustum Physical Thin-Lens Optical Depth of Field** + **64× Halton Sub-Pixel SSAA** (zero z-buffer DoF edge halos).
  - **Decorrelated 64-Sample Jittered Area-Light Sun Shadows** (`2048×2048` PCF shadow map per sample).
  - **512-Tap Integrated Ground-Truth Screen-Space Contact AO (GTAO)** (`8` golden-ratio horizon taps × `64` accumulation samples) with warm multi-bounce albedo bleed.
  - **Analytical Sky / Canopy / Conservatory HDRI IBL** (`garden`, `meadow`, `conservatory`, `forest`, `dark`, `studio` backdrops), dielectric Fresnel speculars, dual-lobe botanical SSS, procedural 3D epidermal micro-relief, succulent farina bloom, **fine 3D ground micro-ecology carpets** (soil crumbs, woodland moss shoots, pine needles, sunlit meadow grass blades), and height-normalized background companion plants.
- **6-Round Blind Real-vs-CG Botanical Photography Audit**:
  - Evaluated across 6 independent zero-context blind forensic judge rounds (48 pairwise comparisons against real 24MP Wikimedia Commons macro photographs across 8 hero species: `red_rose`, `sunflower`, `monstera`, `orchid`, `echeveria`, `tomato_plant`, `daffodil`, `fly_agaric_cluster`).
  - Honest empirical progression: mean realism improved from **1.51 / 10.0** (Round 1) to a **2.35–2.94 / 10.0** real-time plateau (peaking at **Echeveria 3.8**, **Sunflower 3.5**, **Orchid 3.2**, **Daffodil 3.1**), while remaining 100% distinguishable from real-world 24MP macro photographs due to the inherent architectural gap between `<1 ms` procedural forward rasterization and real-world sub-millimeter trichomes, path-traced multi-bounce SSS, and photogrammetry micro-ecology.
  - For offline path-traced final frames, Botanica Studio exports 1-click self-contained `.glb` / Binary FBX 7.4 meshes with embedded 512px PBR textures directly into **Blender Cycles** (`:9876`), **Unity** (`:8080`), or **Unreal Engine**.

### 3. Game-Ready Export Pipeline, Liquid Glass Studio, 40-Tool MCP & 823 KB WASM
- **Exporters**: True **Kaydara Binary FBX 7.4** (zlib-compressed), **Self-Contained glTF 2.0 (`.glb`) with Embedded PNG PBR Textures**, **Single-File LODGroup** (`LOD0..LOD3` + Imposter), **Octahedral 8×8 Impostor Baker**, **1-Draw-Call PBR Atlas Packer**, **Lightmap UV2**, **VRChat Budget Meter**, and 5 Engine Wind Profiles (`Default`, `Unity Nature`, `Unreal PivotPainter`, `VRChat Poiyomi`, `Godot Spatial`).
- **Apple Liquid Glass Studio (`botanica-studio`)**: Continuous squircles (`n=2.83`), 5-level 13-tap Gaussian mipmap blur, Cauchy RGB prism dispersion, Dark/Light/Ocean/Custom themes, searchable **156-Species & 14-Biome Gallery** (`All`, `Trees`, `Tropical`, `Bushes`, `Grasses`, `Flowers`, `Plants`, `Vines`, `Veggies`), 24 flower pills, 34 primitive pickers, Direct 3D sculpting, Breed 3×3, Live MCP Hot-Sync (`:47821`), and built-in `--screenshot` / `--batch-render` GPU capture.
- **40-Tool Native Stdio MCP Server (`botanica mcp`)**: **46 / 46** automated checks passed, **868.6 µs** server avg / **940.8 µs** full stdio RTT across 100 rapid-fire edits.
- **Pure-Rust 823 KB WebAssembly Studio (`web/index.html`)**: All **156 built-in species** running natively in WebGL2 with instant `.glb` downloads.

---

## Workspace Layout

- `crates/tree-core` — Procedural 3D botany engine (156 species, 23 3D flower corollas, 29 botanical 3D primitives, 4-mode vines, 14 biomes), 87 512×512 `proc_tex` PBR synths, SAH BVH AO, silhouette-preserving LOD & decimator, Octahedral Impostor baker, UV2 & 1-DC Atlas packer, Binary FBX 7.4 / Embedded GLB / OBJ exporters, inverse silhouette fitter, live sync & bridges.
- `crates/tree-cli` (`botanica`) — Full CLI, 40-tool JSON-RPC 2.0 stdio MCP server (`botanica mcp`), and 1,000-case verifier (`botanica bench --cases 1000`).
- `crates/tree-gui` (`botanica-studio`) — Native OpenGL 3.3 Linear PBR + Apple Liquid Glass 3D Studio + 64-sample physical thin-lens DoF & 512-tap GTAO headless photo renderer (`--headless`, `--photo`, `--batch-render`, `--screenshot`).
- `crates/tree-wasm` & `web/` — 823 KB zero-glue WebAssembly engine + interactive WebGL2 browser studio (`web/index.html`) with all 156 species.
- `scripts/` — `sync_treeit_samples.py` (clean-room 1-to-1 Tree It sample cache baker) and `test_mcp_stdio.py` (46-check stdio MCP test suite).
- `.github/workflows/ci.yml` — Cross-platform CI (`Windows`, `Ubuntu`, `macOS`), 1,000-case benchmark gate, Release bundle artifacts, and WASM build.

---

## Quick Start

```powershell
# Build release binaries (CLI + MCP + Liquid Glass Studio GUI)
cargo build --release --workspace

# Run all 10 workspace unit & integration tests (156 species, 87 512px PBR sets, 23 flowers, 29 botanical primitives, 14 biomes)
cargo test --release --workspace

# Run 1,000-case randomized stress, determinism, height-law, export, and latency benchmark
.\target\release\botanica.exe bench --cases 1000

# Export cohesive Botanical Conservatory or English Cottage Garden GLB biome packs
.\target\release\botanica.exe biome botanical_conservatory exports\conservatory --format glb
.\target\release\botanica.exe biome english_cottage_garden exports\cottage --format glb

# Export a Unity/Blender-ready Single-File LOD0..LOD3 + Imposter Binary FBX 7.4
.\target\release\botanica.exe --preset red_rose lod-group exports\red_rose_lodgroup.fbx --imposter

# Launch the native Liquid Glass 3D Studio GUI on any of the 156 species
.\target\release\botanica-studio.exe red_rose --tab leaf --theme dark
.\target\release\botanica-studio.exe monstera --tab leaf --theme light
.\target\release\botanica-studio.exe --view presets --theme dark

# Headless 64-sample physical thin-lens DoF + 512-tap GTAO photography capture
.\target\release\botanica-studio.exe red_rose --headless --photo exports\red_rose_photo.png --photo-size 1024 --photo-bg garden --photo-samples 64
.\target\release\botanica-studio.exe --batch-render batch_manifest.json

# Build the 823 KB WebAssembly Studio module
cargo build --manifest-path crates\tree-wasm\Cargo.toml --target wasm32-unknown-unknown --release
```

---

## Native MCP Configuration (40 Tools)

```json
{
  "mcpServers": {
    "botanicaStudio": {
      "command": "C:\\path\\to\\botanica-studio\\target\\release\\botanica.exe",
      "args": ["mcp"]
    }
  }
}
```

Exposes 40 tools: `tree_status`, `tree_list_library`, `tree_list_samples`, `tree_load_sample`, `tree_load_preset`, `tree_new`, `tree_open`, `tree_open_component`, `tree_save`, `tree_undo`, `tree_redo`, `tree_randomize`, `tree_list_generators`, `tree_add_generator`, `tree_generator_action`, `tree_list_parameters`, `tree_set_parameters`, `tree_set_curve`, `tree_set_texture`, `tree_load_custom_mesh`, `tree_calculate_ao`, `tree_clear_ao`, `tree_generate_lods`, `tree_generate_imposter`, `tree_set_view`, `tree_set_lighting`, `tree_set_export_options`, `tree_render_to_texture`, `tree_export`, `tree_batch_export`, `tree_benchmark`, `tree_set_macro_env`, `tree_budget_report`, `tree_pack_atlas`, `tree_bake_octahedral_imposter`, `tree_export_lod_group`, `tree_fit_silhouette`, `tree_breed_mutations`, `tree_generate_biome`, and `tree_push_live`.

## License

MIT License — see [LICENSE](LICENSE).
