# Changelog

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
