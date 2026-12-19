# Nyades Tree

Clean-room native Rust 3D procedural tree generator, sub-millisecond CLI & 31-tool stdio MCP server, exact 1-to-1 Tree It `samples Library` loader, and **Apple Liquid Glass (Quota Watch edition)** OpenGL 3.3 Desktop Studio.

<p align="center">
  <img src="docs/preview-studio-dark.png" alt="Nyades Tree Studio — Dark Liquid Glass" width="100%">
</p>

<details>
<summary>More previews — Light Liquid Glass, Appearance Optics Studio (Prism), and 46-Sample Library</summary>
<p align="center">
  <img src="docs/preview-studio-light.png" alt="Nyades Tree Studio — Light Liquid Glass" width="100%">
  <img src="docs/preview-appearance.png" alt="Appearance Studio — Live GPU Refraction & Cauchy RGB Prism" width="100%">
  <img src="docs/preview-samples.png" alt="Tree It CC-BY Samples Library Browser" width="100%">
</p>
</details>

---

## Highlights

- **Sub-millisecond Rust Core (`tree-core`)**:
  - **1,000 / 1,000** randomized trees verified at **137.2 µs** average build time (**100% < 1 ms**), **0.39 µs** parameter mutation latency, **0.0019 mm** max height-law error, and **100/100** bit-exact determinism.
  - Full 5-tab Tree It generator model (`Tree`, `Trunk`, `Branch`, `Leaf`, `Mesh`) with all 9 generator types (`Trunk`, `Branch`, `Twig`, `Roots`, `Knots`, `Leaf`, `Frond`, `Flower`, `Mesh`), interactive 1D curvature profiles, hemisphere Vertex AO, multi-level LOD0–LOD3, cross-plane Imposters, headless software PBR Render To Texture (`Diffuse`, `Normal`, `Roughness`, `Alpha`, `SDF`), and `.obj`+`.mtl` / `.fbx` / `.glb` / `.ntree.json` exporters.
- **Exact 1-to-1 Tree It `samples Library` Support (Clean-Room)**:
  - Never patches, disassembles, or injects into `Tree It.exe`.
  - Optionally bakes all 46 CC-BY `.tre` samples from `Tree It\Trees\samples Library` into zero-copy binary `sample_cache/*.ntreemesh` files via `scripts/sync_treeit_samples.py` for **~226 µs** exact vertex-for-vertex, texture-for-texture display without launching Tree It at runtime.
- **Native Rust CLI & 31-Tool Stdio MCP Server (`nyades-tree`)**:
  - Zero GUI spawn, zero IPC latency: **195 µs** server / **258 µs** full stdio JSON-RPC RTT average across 100 rapid `set_parameters + rebuild` calls.
- **Liquid Glass OpenGL 3.3 Studio (`nyades-tree-gui`)**:
  - Real-time GLSL 3.30 port of Quota Watch / `MasterKPG/rust-glass` optical physics: continuous Apple squircles (`n = 2.83`) & capsules (`n = 2.18`), 5-level 13-tap Jorge Jimenez Gaussian mipmap pyramid with 4-tap Cubic B-Spline upsample, quarter-circle bevel refraction, 5-step Cauchy RGB prism dispersion, specular rims, live-framebuffer modal refraction (`glCopyTexSubImage2D`), 6 presets + 2D HSV custom picker + Accent Hue Shift + `Clear` / `Frost` / `Prism` / `Subtle` profiles + `Reduce transparency` & `Reduce motion`, `Segoe UI` + `Consolas` typography, and frameless rounded Windows 11 chrome (`DWMWCP_ROUND`).

---

## Workspace Layout

- `crates/tree-core` — Procedural 3D tree engine, reflection API, AO, LOD, imposter, software PBR rasterizer, exporters, and `.ntreemesh` binary cache.
- `crates/tree-cli` (`nyades-tree`) — Full CLI, 31-tool JSON-RPC 2.0 stdio MCP server (`nyades-tree mcp`), and 1,000-case verifier (`nyades-tree bench --cases 1000`).
- `crates/tree-gui` (`nyades-tree-gui`) — Native Liquid Glass OpenGL 3.3 Studio (`eframe`/`egui` + `glow`).
- `scripts/` — `sync_treeit_samples.py` (one-time clean-room 1-to-1 sample cache baker) and `test_mcp_stdio.py` (end-to-end stdio MCP latency & functional test suite).
- `assets/` — `BeyondSymbols.ttf` (DejaVu open symbol fallback; see `assets/LICENSE-DejaVu.txt`).

---

## Quick Start

```powershell
# Build release binaries
cargo build --release

# Run all workspace unit & integration tests (core + WCAG 2.2 Liquid Glass theme tests)
cargo test --release

# Run 1,000-case randomized stress, determinism, height-law, export, and <1ms latency benchmark
.\target\release\nyades-tree.exe bench --cases 1000

# Generate a 2.00 m spruce with 4 branches, bake AO, export OBJ, and render preview PNG
.\target\release\nyades-tree.exe --preset spruce_2m_4br generate --ao --export exports\spruce_2m.obj --render exports\spruce_2m.png --camera perspective

# Launch the native Liquid Glass 3D Studio GUI
.\target\release\nyades-tree-gui.exe spruce
.\target\release\nyades-tree-gui.exe birch --theme light
.\target\release\nyades-tree-gui.exe oak --glass prism --appearance
```

---

## Native MCP Configuration

Add to your MCP client config (e.g., `mcp_config.json`):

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

Exposes 31 tools: `tree_status`, `tree_list_library`, `tree_list_samples`, `tree_load_sample`, `tree_load_preset`, `tree_new`, `tree_open`, `tree_open_component`, `tree_save`, `tree_undo`, `tree_redo`, `tree_randomize`, `tree_list_generators`, `tree_add_generator`, `tree_generator_action`, `tree_list_parameters`, `tree_set_parameters`, `tree_set_curve`, `tree_set_texture`, `tree_load_custom_mesh`, `tree_calculate_ao`, `tree_clear_ao`, `tree_generate_lods`, `tree_generate_imposter`, `tree_set_view`, `tree_set_lighting`, `tree_set_export_options`, `tree_render_to_texture`, `tree_export`, `tree_batch_export`, and `tree_benchmark`.

## License

MIT License — see [LICENSE](LICENSE).
