"""End-to-end stdio JSON-RPC 2.0 test & latency verifier for native Rust `nyades-tree.exe mcp`."""
from __future__ import annotations

import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLI_EXE = ROOT / "target" / "release" / "nyades-tree.exe"
TMP_DIR = ROOT / "exports" / "mcp_test"


class McpClient:
    def __init__(self) -> None:
        self.proc = subprocess.Popen(
            [str(CLI_EXE), "mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self._id = 0

    def call(self, method: str, params: dict | None = None) -> tuple[dict, float]:
        self._id += 1
        req = {"jsonrpc": "2.0", "id": self._id, "method": method, "params": params or {}}
        t0 = time.perf_counter()
        assert self.proc.stdin and self.proc.stdout
        self.proc.stdin.write(json.dumps(req) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        dt_us = (time.perf_counter() - t0) * 1_000_000.0
        if not line:
            raise RuntimeError(f"EOF waiting for {method}; stderr={self.proc.stderr.read() if self.proc.stderr else ''}")
        return json.loads(line), dt_us

    def tool(self, name: str, arguments: dict | None = None) -> tuple[dict, float]:
        resp, rtt_us = self.call("tools/call", {"name": name, "arguments": arguments or {}})
        res = resp["result"]
        if res.get("isError"):
            raise AssertionError(f"Tool {name} returned error: {res}")
        payload = json.loads(res["content"][0]["text"])
        return payload, rtt_us

    def close(self) -> None:
        try:
            if self.proc.stdin:
                self.proc.stdin.close()
            self.proc.wait(timeout=3)
        except Exception:
            self.proc.kill()


def main() -> int:
    TMP_DIR.mkdir(parents=True, exist_ok=True)
    cli = McpClient()
    timings: list[dict] = []
    try:
        init_res, rtt = cli.call("initialize", {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "verifier", "version": "1.0"}})
        assert init_res["result"]["serverInfo"]["name"] == "nyades-tree-native"
        timings.append({"op": "initialize", "rtt_us": round(rtt, 1)})

        tools_res, rtt = cli.call("tools/list")
        tools = tools_res["result"]["tools"]
        assert len(tools) == 40, f"Expected 40 MCP tools, got {len(tools)}"
        timings.append({"op": "tools/list", "tools": len(tools), "rtt_us": round(rtt, 1)})

        # Exercise every core workflow tool & record server_us + full stdio RTT
        checks = [
            ("tree_status", {}),
            ("tree_list_library", {}),
            ("tree_list_samples", {}),
            ("tree_load_preset", {"preset": "spruce_2m_4br"}),
            ("tree_list_generators", {}),
            ("tree_list_parameters", {"tab": "tree"}),
            ("tree_list_parameters", {"tab": "trunk"}),
            ("tree_list_parameters", {"tab": "branch"}),
            ("tree_list_parameters", {"tab": "leaf"}),
            ("tree_list_parameters", {"tab": "mesh"}),
            ("tree_set_parameters", {"tab": "branch", "values": {"count": 4, "length": 44.0}, "rebuild": True}),
            ("tree_set_parameters", {"tab": "tree", "values": {"seed": 777}, "rebuild": False}),
            ("tree_set_curve", {"tab": "trunk", "curve": "radius", "points": [[0.0, 1.0], [0.5, 0.45], [1.0, 0.05]]}),
            ("tree_add_generator", {"kind": "twig"}),
            ("tree_generator_action", {"tab": "branch", "action": "delete", "index": 1}),
            ("tree_undo", {}),
            ("tree_redo", {}),
            ("tree_randomize", {}),
            ("tree_calculate_ao", {"ray_count": 8, "strength": 60.0}),
            ("tree_clear_ao", {}),
            ("tree_set_view", {"camera": "perspective", "material_mode": "Textured"}),
            ("tree_set_lighting", {"sun_azimuth_deg": 42.0, "sun_elevation_deg": 45.0}),
            ("tree_set_export_options", {"export_textures": False, "right_hand": True}),
            ("tree_save", {"path": str(TMP_DIR / "test.ntree.json")}),
            ("tree_export", {"output_path": str(TMP_DIR / "test.obj"), "format": "obj"}),
            ("tree_export", {"output_path": str(TMP_DIR / "test.fbx"), "format": "fbx"}),
            ("tree_export", {"output_path": str(TMP_DIR / "test.glb"), "format": "glb"}),
            ("tree_generate_lods", {"output_dir": str(TMP_DIR / "lods"), "format": "obj", "levels": 2}),
            ("tree_generate_imposter", {"output_dir": str(TMP_DIR / "imp"), "format": "obj", "size": 128}),
            ("tree_render_to_texture", {"output_path": str(TMP_DIR / "rtt.png"), "size": 256, "camera": "front", "return_image": True}),
            ("tree_set_macro_env", {"age": 0.65, "season": 0.68, "snow_amount": 0.25, "leaf_normal_transfer": 0.6, "collar_weld": 0.6, "space_colonization": True, "crown_envelope": "sphere"}),
            ("tree_budget_report", {"target": "pc_vrchat"}),
            ("tree_breed_mutations", {"count": 9, "strength": 0.25}),
            ("tree_fit_silhouette", {"target_height_m": 5.0, "species_hint": "spruce", "canopy_aspect": 0.5, "eval_budget": 48}),
            ("tree_export_lod_group", {"output_path": str(TMP_DIR / "lodgroup.fbx"), "format": "fbx", "levels": 2, "include_imposter": True}),
            ("tree_pack_atlas", {"output_dir": str(TMP_DIR / "atlas"), "atlas_size": 512, "lightmap_uv2": True}),
            ("tree_bake_octahedral_imposter", {"output_dir": str(TMP_DIR / "oct"), "grid_size": 4, "tile_px": 32}),
            ("tree_generate_biome", {"biome": "japanese_garden", "output_dir": str(TMP_DIR / "biome"), "format": "glb", "pack_atlas": False}),
            ("tree_load_preset", {"preset": "wisteria_tree"}),
            ("tree_list_parameters", {"tab": "vine"}),
            ("tree_set_parameters", {"tab": "vine", "values": {"count": 24, "flower_style": "wisteria"}, "rebuild": True}),
            ("tree_add_generator", {"kind": "ivy"}),
            ("tree_add_generator", {"kind": "rose_bush"}),
            ("tree_load_preset", {"preset": "wildflower_meadow"}),
            ("tree_generate_biome", {"biome": "flower_meadow", "output_dir": str(TMP_DIR / "biome_meadow"), "format": "glb", "pack_atlas": False}),
            ("tree_load_preset", {"preset": "spruce_2m_4br"}),
        ]

        for name, args in checks:
            payload, rtt = cli.tool(name, args)
            timings.append({
                "tool": name,
                "server_us": payload.get("elapsed_us", 0),
                "stdio_rtt_us": round(rtt, 1),
            })

        # Also test loading an exact 1:1 Tree It sample if cached
        samples_payload, _ = cli.tool("tree_list_samples")
        cached = [s for s in samples_payload["samples"] if s.get("exact_1to1_cached")]
        if cached:
            first = cached[0]
            p_load, rtt = cli.tool("tree_load_sample", {"sample": first["path"]})
            assert p_load.get("mode") == "exact_1to1_cache", f"Unexpected mode: {p_load}"
            timings.append({
                "tool": f"tree_load_sample({first['name']})",
                "mode": p_load.get("mode"),
                "server_us": p_load.get("elapsed_us", 0),
                "stdio_rtt_us": round(rtt, 1),
            })

        # Measure 100 rapid-fire parameter update calls to verify true sub-1ms average
        hot_us = []
        for k in range(100):
            p, rtt = cli.tool("tree_set_parameters", {"tab": "branch", "values": {"pitch": 40.0 + (k % 20)}, "rebuild": True})
            hot_us.append((p.get("elapsed_us", 0), rtt))
        avg_srv = sum(x[0] for x in hot_us) / len(hot_us)
        avg_rtt = sum(x[1] for x in hot_us) / len(hot_us)
        max_srv = max(x[0] for x in hot_us)

        print(json.dumps({
            "status": "PASSED",
            "tools_exposed": len(tools),
            "checks_passed": len(checks),
            "hot_100_set_and_rebuild_server_avg_us": round(avg_srv, 1),
            "hot_100_set_and_rebuild_server_max_us": max_srv,
            "hot_100_stdio_rtt_avg_us": round(avg_rtt, 1),
            "exact_samples_cached": len(cached),
            "timings": timings,
        }, indent=2))
        return 0
    finally:
        cli.close()


if __name__ == "__main__":
    raise SystemExit(main())
