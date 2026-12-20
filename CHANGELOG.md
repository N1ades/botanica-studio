# Changelog

## [0.7.0] - 2026-12-20

**Baseline:** Release `v0.6.0` (commit `2be3755`, 2026-12-20) → `v0.7.0` release.

### Customer Highlights (BOOTH Summary)

```text
0.7.0 (Dec 20, 2026)

Improvements:
• Added 18 new realistic botanical presets across grasses, culinary herbs, flowers, houseplants, and garden vegetables (56 built-in species total).
• Added 8 sculpted 3D vegetable and succulent shapes: ribbed Pumpkin, lobed Tomato with green calyx, husked Corn Ear, Bell Pepper, seeded Strawberry, layered Cabbage Head, golden-angle Aloe Vera rosette, and Carrot Taproot.
• Added 4 new sculpted 3D flower styles (Poppy, Moth Orchid, stacked-whorl Lavender Spike, and ruffled Peony) alongside rounded velvety petal textures across all 13 3D flower types.
• Upgraded all built-in procedural PBR textures to 512x512 with 23 new species sets (47 sets total), including five-lobed English ivy, fenestrated Monstera, sweet basil, tiger-banded snake plant, bearded wheat, pampas plumes, and corn tassels.
• Added two new multi-species Biome Packs (Kitchen Garden and Wild Grassland, 10 biomes total) and expanded Species gallery filters for Grasses, Plants, and Veggies.
• Added a timber pergola frame with climbing post vines for standalone Hanging Ivy curtains, arching bramble canes with Arch Height control, and one-click Grass, Herb, and Veggie generators in the Studio sidebar.
• Rebranded the application, CLI (botanica), Studio GUI (botanica-studio), MCP server, and WebAssembly studio to Botanica Studio.
• Added a built-in GPU --screenshot command flag to Botanica Studio for instant high-resolution captures.

Performance:
• Cut average mesh build time by 34% across all 56 species (270.2 us average, 200.1 us median) while maintaining a 100% pass rate across 1,000 randomized stress tests.
• Replaced high-poly hanging wisteria strands with lightweight 3-fin cascading chandeliers, reducing Wisteria Tree triangle count by roughly 10x.

Fixes:
• Fixed inverted 3D flower petal cupping and sharp origami tips so roses, lotuses, peonies, poppies, and orchids render with smooth inward-cupped rounded petals.
• Fixed dark muddy shadow-side foliage shading and double-darkened bark by upgrading the Studio viewport to linear PBR shading with green translucent canopy bounce.
• Fixed Sunflowers facing sideways with matte Fibonacci seed discs, decoupled floating water-lily pads from lotus stalks, separated mixed wildflower stems by species, and grounded standalone vine curtains and succulents cleanly.
• Fixed Wisteria racemes tapering downward naturally and aligned creeping pumpkin and bramble leaves to face skyward instead of standing sideways.
• Fixed sidebar generator button overflow and version label alignment in the Liquid Glass Studio UI.
```

---

### Performance & Benchmarks

| Metric | v0.6.0 | v0.7.0 | Test Context |
|---|---|---|---|
| Built-In Species / Biome Packs | 38 species / 8 biomes | 56 species / 10 biomes | Trees (23), Bushes (6), Grasses (6), Flowers (7), Plants (3), Vines (5), Veggies (6) |
| Procedural PBR Texture Sets | 24 × 256px | 47 × 512px | 8 bark + 32 foliage/herb/crop + 7 floral sets w/ 8-pass edge bleed |
| 3D Flower Corollas / Botanical Primitives | 9 / 0 | 13 / 8 | Rounded `petal_soft` PBR + 8 sculpted multi-part veggie/rosette meshes |
| Randomized Stress Pass Rate | 1,000 / 1,000 (100%) | 1,000 / 1,000 (100%) | `botanica bench --cases 1000` (`0.0019 mm` max height err) |
| Procedural Mesh Build Avg / P50 | 408.7 µs / 192.6 µs | 270.2 µs / 200.1 µs | 34% faster average across all 56 species (`99.8% < 1 ms`) |
| Parameter Set Latency Avg | 0.37 µs | 0.32 µs | 6,000 dynamic reflection mutations (`p95 = 0.8 µs`) |
| Exact 1:1 Tree It Sample Load | 270.8 µs avg | 162.7 µs avg | 46 / 46 `.ntreemesh` samples verified |
| MCP Stdio Suite | 46 / 46 checks (695 µs) | 46 / 46 checks (842 µs) | `scripts/test_mcp_stdio.py` across 40 tools |
| WASM Web Studio Binary | 161 KB | 255.8 KB (`tree_wasm.wasm`) | All 56 species + 13 flowers + 8 botanical primitives + 47 512px synths |

### Detailed Changes

#### Blind Botanical Audit Remediation & Linear PBR Overhaul (`crates/tree-gui/src/glass_gl.rs`, `crates/tree-core/src/mesh.rs`, `crates/tree-core/src/proc_tex.rs`)
- **Independent Multi-Pass Blind Audit**: Audited 27 species renders across three independent blind visual review passes (progressing from `2.6/10` in v0.6.0 → `4.55/10` → `5.43/10` + final P0 sweep, with `UI Sidebar Audit: PASS`).
- **Linear PBR + Foliage SSS Shader (`glass_gl.rs`, `render.rs`)**: Switched `TREE_FS` to proper sRGB → Linear → ACES → sRGB encoding; stopped flipping `Ng` on `!gl_FrontFacing` for alpha-tested foliage cards so transferred spherical crown normals never invert; replaced `max(dot(N, V), 0)` with `abs(dot(N, V))` on double-sided foliage to eliminate warm rim-fog mud on shaded leaves; added emerald/petal omnidirectional translucent bounce fill; restrained dielectric specular glare so matte seed discs and bark never appear glossy.
- **3D Corolla Geometry (`mesh.rs`)**: Corrected `p_up = p_along.cross(tang)` across all 13 `FlowerStyle` builders so petals cup inward and recurve outward; widened top tip quads (`w_prof = 0.94`) so `proc://flower/petal_soft` carves smooth rounded petal silhouettes; rebuilt deeply-cupped spiral `Rose`, flat matte Fibonacci + ochre pollen ring `Sunflower`, prominent golden Nelumbo seed torus `Lotus`, compact 16-floret `Hydrangea`, forward-cupped hooded 3D `Orchid`, velvety 8-whorl `LavenderSpike`, crumpled black-blotch `Poppy`, and multi-tier `Peony`.
- **Vine Physics & Grounding (`mesh.rs`)**: Filtered `HangingCurtain` host branches to elevated canopy height (`y > 0.28..0.36 * canopy_max_y`) to prevent ground-root bloom spawns; swapped `(l_right, l_up)` → `(l_up, l_right)` in vine leaf framing so creeper/pumpkin/bramble leaves face skyward; flipped `wisteria_raceme` UV orientation so chandeliers hang wide at top and taper down to delicate bud tips; added automatic weathered timber pergola frame + 4 helical post-climbing vines for standalone `HangingCurtain`; added `arch_height_m` parabolic arching canes with ground-trailing tips on `GroundCreeper`; decoupled floating `lily_pad` positions radially from lotus stalks; added analytical botanical Vertex AO across trunks, collars, leaves, petals, and primitives; guarded all `.powf()` calls with `.max(0.0)` eliminating IEEE-754 `sin(PI)` pole NaNs.

#### 18 New Grass, Herb, Flower, Houseplant & Vegetable Presets (`crates/tree-core/src/presets.rs`, `params.rs`, `lib.rs`, `proc_tex.rs`)
- **512×512 Procedural PBR Synth (`proc_tex.rs`)**: Rewrote `synth_leaf_card` with fast bounding-box `LeafCanvas` stamping and 8-pass neighbor RGB dilation; upgraded resolution `256px → 512px` and expanded to 47 sets (adding `wood_pergola`, `petal_soft`, `lily_pad`, `sunflower_cordate`, `hydrangea_broad`, `meadow_grass`, `lavender_needles`, `wisteria_pinnate`, `tropical_canopy`, `monstera_fenestrated`, `wheat_ear`, `pampas_plume`, `tomato_pinnate`, `pumpkin_lobed`, `carrot_feathery`, `cabbage_veined`, `basil_cupped`, `rosemary_needles`, `corn_blade`, `corn_tassel`, `orchid_strap`, `strawberry_trifoliate`, `snake_leaf`, plus true 5-lobed palmate `ivy_heart`).
- **8 Sculpted 3D Botanical Primitives (`params.rs`, `mesh.rs`)**: Added `PrimitiveType::{Pumpkin, Tomato, CornEar, BellPepper, Strawberry, CabbageHead, AloeRosette, CarrotRoot}` with baked multi-part vertex colors, soil-grounded / hanging-truss / stalk-axil placement, and VRChat-lean tessellation.
- **18 New Presets + 2 Biome Packs (`presets.rs`)**: Added `meadow_grass`, `wheat_field`, `pampas_grass`, `cattail_reed`, `basil_herb`, `rosemary_herb`, `red_poppy`, `orchid`, `peony_bush`, `monstera`, `aloe_vera`, `snake_plant`, `tomato_plant`, `pumpkin_vine`, `corn_stalk`, `cabbage_patch`, `carrot_plant`, and `strawberry_patch` (38 → 56 presets) plus `kitchen_garden` and `wild_grassland` biomes (8 → 10 biomes), and overhauled all 13 audited v0.6 species (`oak`, `boxwood_hedge`, `rose_bush`, `hydrangea_bush`, `sunflower`, `wildflower_meadow`, `lotus_pond`, `lavender_clump`, `wisteria_tree`, `ivy_oak`, `jungle_liana`, `hanging_ivy`, `bramble_vine`).

#### Studio UI, GPU Capture, MCP & Tests (`crates/tree-gui/src/main.rs`, `crates/tree-cli/src/mcp.rs`, `core_tests.rs`, `web/index.html`)
- **Liquid Glass Studio (`main.rs`)**: Added `Poppy`, `Orchid`, `LavSpk`, `Peony` flower pills, `Arch Height` slider on `GroundCreeper` vines, 8 botanical primitive buttons in `Mesh` tab, `+Grass`/`+Herb`/`+Veggie` sidebar generators in a clamped 2-column grid (hidden on non-Viewport pages, zero overflow, zero `v0.7.0` overlap, zero side indicator bars), 8 category filter pills (`All/Trees/Bushes/Grasses/Flowers/Plants/Vines/Veggies`) + 10 biome buttons on `Presets (56)`, normalized `"Tree Studio"` / `"Species & Biomes"` title case, and built-in GPU `glReadPixels` `--screenshot <path.png>` capture.
- **MCP, WASM & Tests (`mcp.rs`, `web/index.html`, `core_tests.rs`)**: Updated MCP schemas for 56 presets, 10 biomes, 21 generator kinds, and 13 primitives; updated `web/index.html` + rebuilt `web/tree_wasm.wasm`; added `test_v07_realism_56_presets_herbs_plants_veggies_and_10_biomes` (10/10 workspace tests passing).

## [0.6.0] - 2026-12-20

**Baseline:** Release `v0.5.0` (commit `2699a84`, 2026-12-20) → `v0.6.0` release.

### Customer Highlights (BOOTH Summary)

```text
0.6.0 (Dec 20, 2026)

Improvements:
• Added a dedicated 3D Vine generator with four growth modes: climbing ivy spirals, hanging curtains, sagging catenary liana bridges, and obstacle-climbing ground creepers.
• Added nine sculpted 3D multi-petal flower shapes (Rose, Lily, Daisy, Lotus, Sunflower, Hydrangea, Tulip, Wisteria, and Bell) with backlit petal translucency on both leaf and vine layers.
• Added 14 new botanical presets covering flowering bushes, hedges, meadow flowers, and vine-draped trees (38 built-in species total).
• Added 11 new zero-asset procedural PBR textures for roses, wisteria racemes, hydrangeas, daisies, sunflowers, lavender, ivy, boxwood, and hanging moss.
• Added one-click Bush, Hedge, Rose Bush, Wildflowers, Vine, Ivy, Liana, Hanging Moss, and Wisteria generators directly in the Studio sidebar and MCP tools.
• Added two new multi-species Biome Packs (Flower Meadow and Overgrown Ruins) and category filters (All, Trees, Bushes, Flowers, Vines) in the Species gallery.
• Updated the WebAssembly browser Studio with the new flower, bush, and vine presets.

Performance:
• Maintained sub-millisecond generation speed (408.7 us average, 192.6 us median) with a 100% pass rate across 1,000 randomized tests including all 38 botanical species.
• Added automatic LOD thinning for vine strands, vine leaves, and 3D blooms across LOD1 to LOD3 exports.

Fixes:
• Fixed inspector tab and slider alignment so all six tabs (Tree, Trunk, Branch, Leaf, Vine, Mesh) and numeric values stay cleanly inside the Liquid Glass panel.
• Fixed untextured 3D flower shading so sculpted petals keep vivid colors and warm backlit translucency instead of washing out toward white.
```

---

### Performance & Benchmarks

| Metric | v0.5.0 | v0.6.0 | Test Context |
|---|---|---|---|
| Built-In Species / Biome Packs | 24 species / 6 biomes | 38 species / 8 biomes | Trees (23), Bushes (6), Flowers (4), Vines (5) |
| Procedural PBR Texture Sets | 13 (`proc://`) | 24 (`proc://`) | 7 bark + 11 leaf/shrub/vine + 6 flower sets |
| Randomized Stress Pass Rate | 1,000 / 1,000 (100%) | 1,000 / 1,000 (100%) | `nyades-tree bench --cases 1000` (`0.0019 mm` max height err) |
| Procedural Mesh Build Avg / P50 | 220.4 µs / 171.7 µs | 408.7 µs / 192.6 µs | Across all 38 species incl. multi-petal 3D flowers & vines |
| Parameter Set Latency Avg | 0.49 µs | 0.37 µs | 6,000 dynamic reflection mutations (`p95 = 1.0 µs`) |
| Exact 1:1 Tree It Sample Load | 190 µs avg | 270.8 µs avg | 46 / 46 `.ntreemesh` samples verified |
| MCP Stdio Suite | 39 / 39 checks (880 µs avg) | 46 / 46 checks (695.2 µs avg) | `scripts/test_mcp_stdio.py` across 40 tools |
| WASM Web Studio Binary | 109 KB | 161 KB (`tree_wasm.wasm`) | All 38 species + 3D flowers + 4-mode vines in `wasm32` |

### Detailed Changes

#### 3D Vines, 3D Multi-Petal Flowers & Procedural PBR Textures (`crates/tree-core`)
- **Procedural Floral/Vine PBR Synth (`proc_tex.rs`)**: Added 11 new cached 256×256 RGBA8 Diffuse + Sobel Normal + Roughness + Translucency sets: `proc://bark/vine_green`, `proc://leaf/ivy_heart`, `proc://leaf/boxwood_dense`, `proc://leaf/rose_foliage`, `proc://leaf/hanging_moss`, `proc://flower/rose_bloom`, `proc://flower/wisteria_raceme`, `proc://flower/hydrangea_cluster`, `proc://flower/daisy_meadow`, `proc://flower/sunflower_head`, and `proc://flower/lavender_spike`.
- **Data Model & Reflection (`params.rs`, `lib.rs`)**: Added `TabKind::Vine`, `VineMode` (`HelicalClimb`, `HangingCurtain`, `CatenaryBridge`, `GroundCreeper`), `VineGenerator` (with 5 presets: `ivy`, `liana`, `hanging_moss`, `wisteria`, `creeper`), `FlowerStyle` (10 variants), 9 new `GeneratorAddKind`s (`Vine`, `Ivy`, `Liana`, `HangingMoss`, `Wisteria`, `Bush`, `Hedge`, `RoseBush`, `Wildflowers`), `show_vines` visibility toggle, and full parameter reflection + undo/redo + `generator_action` support.
- **3D Geometry Builders (`mesh.rs`, `lod.rs`, `render.rs`)**: Implemented `emit_flower_3d` (with rounded ovate cupped `emit_petal_blade`, domed `emit_flower_disc`, and `emit_calyx_cup` for all 9 3D floral corollas), Section 3B 4-mode vine spine + stem tube + outward-facing phyllotaxis leaf card + 3D bloom emission (including obstacle-climbing `GroundCreeper` physics), LOD thinning for vines/flowers, and silky untextured petal shading in software thumbnails.
- **Presets & Biomes (`presets.rs`)**: Added 14 presets (`rose_bush`, `hydrangea_bush`, `berry_bush`, `boxwood_hedge`, `azalea_shrub`, `lavender_clump`, `sunflower`, `wildflower_meadow`, `lotus_pond`, `wisteria_tree`, `ivy_oak`, `jungle_liana`, `hanging_ivy`, `bramble_vine`), `preset_category()`, and 2 Biome Packs (`flower_meadow`, `overgrown_ruins`).

#### Studio GUI, OpenGL 3.3 PBR, MCP & WASM (`crates/tree-gui`, `crates/tree-cli`, `web/`)
- **OpenGL 3.3 PBR (`glass_gl.rs`)**: Added `u_has_tex` and `u_double_sided` uniforms to `TREE_FS` so untextured vertex-colored 3D petals preserve exact vivid floral colors and receive backlit SSS translucency.
- **Liquid Glass Studio (`main.rs`)**: Added dedicated **Vine Inspector Tab** (`draw_tab_vine`), 3D Flower Corolla style & color picker in `Leaf` tab, 5-node Hierarchy Mini-Map (`Tr/Br/Lf/Vn/Ms`), flush 6-tab inspector strip (`Tree|Trunk|Branch|Leaf|Vine|Mesh`), 15-generator sidebar grid, category-filtered `Presets (38)` gallery (`All/Trees/Bushes/Flowers/Vines`) with 8 Biome Packs, and `--tab` / `--preset-cat` launch flags.
- **CLI, MCP & Tests (`mcp.rs`, `bench.rs`, `core_tests.rs`, `test_mcp_stdio.py`, `web/index.html`)**: Updated MCP tool schemas for all 18 generator kinds, `vine` tab, 38 presets, and 8 biomes; expanded `test_v06_vines_3d_flowers_bushes_and_38_presets` and `test_mcp_stdio.py` (46/46 checks); updated `web/index.html` and rebuilt `web/tree_wasm.wasm`.

## [0.5.0] - 2026-12-20

**Baseline:** Release `v0.2.0` (commit `6d5b8fb`, 2026-12-19) → `v0.5.0` release.

### Customer Highlights (BOOTH Summary)

```text
0.5.0 (Dec 20, 2026)

Improvements:
• Added built-in procedural PBR bark and foliage textures so all 24 species look fully textured out of the box with zero external files.
• Upgraded the 3D Studio viewport with real-time PBR normal mapping, backlit leaf translucency, soft directional shadows, and a ground shadow catcher.
• Added Binary FBX 7.4 export (native Blender, Unity, and Unreal support), embedded PNG textures in GLB, and single-file LOD0 to LOD3 export.
• Added 1-click Lightmap UV2 generation, 1-Draw-Call PBR Atlas packing, Octahedral 8x8 Impostor baking, and a live VRChat PC/Quest performance budget indicator.
• Added Biological Age, Season, Snow Accumulation, Leaf Normal Transfer, Branch Collar Welding, Space Colonization crowns, and 3D obstacle avoidance.
• Added direct 3D viewport sculpting (Pick, Draw Branch, Prune, Bend), an A/B split-screen comparison curtain, a 1.75m human scale reference, and a 3x3 Forest Grove preview.
• Added the Breed 3x3 evolutionary mutation gallery, real 3D thumbnails across all 46 samples and 24 presets, visual texture swatches, native file dialogs, Drag and Drop, and keyboard shortcuts.
• Added Live MCP-to-Studio hot-sync, sub-second silhouette-to-tree inverse fitting, 1-click Blender and Unity bridges, and a 109 KB WebAssembly browser Studio.

Performance:
• Replaced coarse grid AO with a parallel SAH BVH ray-traced Vertex AO and Bent Normals baker averaging 1.41 ms per tree.
• Moved external image decoding to a background worker thread for smooth, hitch-free texture loading.
• Kept procedural tree generation under 1 ms (220 us average across 1,000 randomized tests, 100% pass rate).

Fixes:
• Fixed double-darkening of textured bark shading so wood grain and lenticel detail stay clear in both Dark and Light themes.
• Fixed Blender compatibility on FBX export by switching the default format from ASCII FBX to zlib-compressed Binary FBX 7.4.
```

---

### Performance & Benchmarks

| Metric | v0.2.0 | v0.5.0 | Test Context |
|---|---|---|---|
| Randomized Stress Pass Rate | 1,000 / 1,000 (100%) | 1,000 / 1,000 (100%) | `nyades-tree bench --cases 1000` |
| Procedural Mesh Build Avg / P50 | 137.2 µs | 220.4 µs / 171.7 µs | 99.5% < 1 ms (now includes collar welding + macro env + branch anchors) |
| Parameter Set Latency Avg | 0.39 µs | 0.49 µs | 6,000 dynamic reflection mutations |
| Ray-Traced SAH BVH Vertex AO | Hash grid approx | 1.41 ms avg (exact BVH + Bent Normals) | `rayon` parallel Möller–Trumbore |
| Inverse Silhouette Fitting | N/A | 14.7 ms (48 evals) / 22.4 ms (72 evals, 71.9% IoU) | Parallel evolutionary search on 48×48 mask |
| MCP Tools Exposed | 31 | 40 | `scripts/test_mcp_stdio.py` (39/39 checks passed, 880 µs hot-100 avg) |
| WASM Web Studio Binary | N/A | 109 KB (`tree_wasm.wasm`) | `wasm32-unknown-unknown --release` (`opt-level = "s"`, LTO) |

### Detailed Changes

#### Core Botany & Procedural Textures (`crates/tree-core`)
- **Zero-Asset PBR Synth (`proc_tex.rs`)**: Added tileable periodic fBm bark synthesis (`oak_fissured`, `birch_peeling`, `pine_scaly`, `beech_smooth`, `sakura_lenticel`, `mossy_ancient`) and antialiased botanical leaf/needle/blossom card synthesis (`oak_cluster`, `spruce_needles`, `birch_leaves`, `maple_autumn`, `sakura_blossom`, `palm_frond`, `fern_blade`) outputting cached Diffuse, Sobel Normal, Roughness, and Translucency RGBA8 maps with edge-bleed alpha padding.
- **Botany & Sculpting (`params.rs`, `mesh.rs`, `presets.rs`)**: Added `MacroEnvSettings`, `SpaceColonizationSettings` (Runions et al. attractors + Leonardo pipe-model tapering + `ObstacleBox` repulsion), `ManualSculptOverrides` (pruned IDs, tip bend deltas, freehand drawn splines), `pick_mesh_ray`, expanded species presets from 13 to 24, and added 6 cohesive Biome Pack recipes.
- **BVH AO, LODs & Octahedral Impostors (`ao.rs`, `lod.rs`, `imposter.rs`)**: Replaced grid AO with flat SAH BVH ray-tracing + `bent_normals`; added `decimate_mesh` / `generate_lods_from_mesh` for arbitrary & cached 1:1 meshes; added `bake_octahedral_imposter` (N×N hemisphere Albedo + World-Normal + Depth atlases + 2-tri GLB + JSON metadata).
- **Atlas, UV2, Budget & Inverse Fit (`atlas.rs`, `fit.rs`)**: Added `generate_lightmap_uv2`, `pack_single_atlas`, `analyze_budget`, `fit_tree_to_mask` / `load_target_silhouette_from_image`, and `breed_mutations`.

#### Production Exporters & Live Sync (`crates/tree-core`, `crates/tree-cli`)
- **Binary FBX 7.4 & Embedded GLB (`export.rs`)**: Implemented zlib-compressed Kaydara Binary FBX 7.4 with Material/Texture/Video wiring, UV0+UV1, and single-file `Tree_LODGroup` hierarchy; added embedded PNG `images`/`textures`/`samplers` and `TEXCOORD_1` to `export_glb_group`; added 5 engine `WindExportProfile` encoders.
- **Live Sync & 40-Tool MCP (`live_sync.rs`, `mcp.rs`, `main.rs`)**: Added marker-gated loopback TCP hot-sync (`:47821`) with zero latency penalty when Studio is closed, direct Blender (`:9876`) and Unity MCP (`:8080`) bridges, 9 new MCP tools, and 7 new CLI subcommands (`budget`, `atlas`, `octahedral`, `lod-group`, `fit`, `biome`, `push`).

#### OpenGL 3.3 PBR & Liquid Glass Studio (`crates/tree-gui`)
- **Renderer (`glass_gl.rs`)**: Added 1536×1536 depth shadow FBO + 9-tap PCF soft shadows, ground shadow-catcher plane, cotangent-frame normal mapping, GGX roughness specular, backlit leaf SSS, ACES tone mapping, async background texture decode thread, 1.75m human silhouette, 3×3 instanced forest grove, obstacle/spline gizmos, and A/B split-screen shader/scissor pass.
- **Studio UX (`main.rs`, `widgets.rs`, `thumbnails.rs`)**: Added `Breed 3×3` view, `ThumbnailBank` async 3D thumbnail renderer & PBR swatch cache, SpeedTree hierarchy mini-map, 1-click curve presets, direct 3D viewport sculpting tools, native `rfd` dialogs, Drag & Drop, full keyboard shortcuts, and live MCP sync listener.

#### WebAssembly Studio & CI (`crates/tree-wasm`, `web/`, `.github/`)
- **WASM WebGL2 Studio**: Added zero-glue `tree-wasm` (`109 KB`) + standalone Liquid Glass WebGL2 `web/index.html` with live sliders and in-browser `.glb` download.
- **CI/CD**: Added `.github/workflows/ci.yml` covering Windows/Linux/macOS tests, 1,000-case benchmarks, release artifacts, and WASM builds.
