"""Batch-bake all 46 CC-BY Tree It samples Library .tre files into <1ms exact 1-to-1 .ntreemesh cache.

Uses the clean, unmodified headless `treeitMCP` engine on an isolated Win32 desktop
to export each sample via Tree It's native `File -> Export -> Wavefront [obj]`,
then converts each OBJ+MTL into `sample_cache/<key>.ntreemesh` using `nyades-tree.exe`.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from pathlib import Path

NYADES_TREE_ROOT = Path(__file__).resolve().parents[1]
TREEIT_MCP_ROOT = Path(os.environ.get("TREEIT_MCP_ROOT", str(NYADES_TREE_ROOT.parent / "treeit-mcp")))
SAMPLES_LIB = Path(os.environ.get("TREEIT_SAMPLES_LIB", r"C:\Program Files (x86)\Tree It\Trees\samples Library"))
CACHE_DIR = NYADES_TREE_ROOT / "sample_cache"
RAW_OBJ_DIR = CACHE_DIR / "raw_obj"
CLI_EXE = NYADES_TREE_ROOT / "target" / "release" / "nyades-tree.exe"

sys.path.insert(0, str(TREEIT_MCP_ROOT))
from treeit_mcp.engine import TreeItEngine  # noqa: E402


def sample_cache_key(tre_path: Path) -> str:
    """Exact mirror of `tree_core::sample_cache::sample_cache_key`."""
    norm = str(tre_path).replace("/", "\\")
    lower = norm.lower()
    marker = "samples library\\"
    idx = lower.find(marker)
    rel = norm[idx + len(marker):] if idx >= 0 else tre_path.name
    if rel.lower().endswith(".tre"):
        rel = rel[:-4]
    out = []
    for ch in rel:
        if ch in ("\\", "/"):
            out.append("_")
        elif ch.isalnum() or ch in ("-", "_"):
            out.append(ch.lower())
        else:
            out.append("_")
    return "".join(out)


def bake_single_obj(obj_path: Path, tre_path: Path) -> dict:
    proc = subprocess.run(
        [str(CLI_EXE), "sample", "bake", str(obj_path), str(tre_path)],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(proc.stdout)


def main() -> int:
    force = "--force" in sys.argv
    rebake_only = "--rebake-only" in sys.argv
    limit = None
    for i, a in enumerate(sys.argv):
        if a == "--limit" and i + 1 < len(sys.argv):
            limit = int(sys.argv[i + 1])

    tre_files = sorted(SAMPLES_LIB.rglob("*.tre"), key=lambda p: str(p).lower())
    if limit is not None:
        tre_files = tre_files[:limit]
    print(f"Found {len(tre_files)} .tre sample files in {SAMPLES_LIB}", flush=True)

    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    RAW_OBJ_DIR.mkdir(parents=True, exist_ok=True)

    if rebake_only:
        ok = 0
        for tre in tre_files:
            key = sample_cache_key(tre)
            obj_p = RAW_OBJ_DIR / key / f"{key}.obj"
            if obj_p.is_file():
                res = bake_single_obj(obj_p, tre)
                st = res.get("stats", {})
                print(f"[REBAKED] {key}: {st.get('total_triangles')} tris, H={st.get('height_m', 0):.2f}m", flush=True)
                ok += 1
        print(f"Rebaked {ok}/{len(tre_files)} samples.", flush=True)
        return 0

    todo: list[tuple[Path, str, Path, Path]] = []
    for tre in tre_files:
        key = sample_cache_key(tre)
        obj_p = RAW_OBJ_DIR / key / f"{key}.obj"
        bin_p = CACHE_DIR / f"{key}.ntreemesh"
        if not force and bin_p.is_file() and obj_p.is_file():
            continue
        todo.append((tre, key, obj_p, bin_p))

    print(f"Samples to export & bake: {len(todo)} (already cached: {len(tre_files) - len(todo)})", flush=True)
    if not todo:
        return 0

    eng = TreeItEngine()
    succeeded = 0
    failed: list[dict] = []
    t_start = time.time()

    try:
        eng.start()
        for idx, (tre, key, obj_p, bin_p) in enumerate(todo, 1):
            t0 = time.time()
            success = False
            last_err = ""
            for attempt in range(2):
                try:
                    if not obj_p.is_file() or force:
                        obj_p.parent.mkdir(parents=True, exist_ok=True)
                        eng.open_project(str(tre), discard_unsaved=True)
                        eng.export_tree(str(obj_p), fmt="obj", overwrite=True, wait_timeout=45.0)
                    bake_res = bake_single_obj(obj_p, tre)
                    st = bake_res.get("stats", {})
                    dt = time.time() - t0
                    print(
                        f"[{idx}/{len(todo)}] OK {key} -> {st.get('total_triangles', 0)} tris, "
                        f"H={st.get('height_m', 0):.2f}m, {bake_res.get('submeshes', 0)} mats ({dt:.1f}s)",
                        flush=True,
                    )
                    succeeded += 1
                    success = True
                    break
                except Exception as exc:
                    last_err = str(exc)
                    print(f"[{idx}/{len(todo)}] WARN {key} attempt {attempt + 1} failed: {exc}", flush=True)
                    # Clean restart of headless Tree It on any transient dialog hiccup
                    try:
                        eng.stop()
                    except Exception:
                        pass
                    time.sleep(0.6)
                    eng = TreeItEngine()
                    eng.start()
            if not success:
                failed.append({"key": key, "tre": str(tre), "error": last_err})
    finally:
        try:
            eng.stop()
        except Exception:
            pass

    elapsed = time.time() - t_start
    summary = {
        "total_library": len(tre_files),
        "processed": len(todo),
        "succeeded": succeeded,
        "failed_count": len(failed),
        "failed": failed,
        "elapsed_s": round(elapsed, 2),
    }
    print(json.dumps(summary, indent=2), flush=True)
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())
