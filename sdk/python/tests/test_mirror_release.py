"""The release must not package the previous viewer, even after a fresh checkout."""
import json
from pathlib import Path
import runpy

import pytest


def test_release_requires_current_viewer(tmp_path):
    mirror = Path(__file__).resolve().parents[2] / "apps/mirror"
    guard = runpy.run_path(str(mirror / "check_build.py"))
    check, digest = guard["check"], guard["digest"]
    root = tmp_path / "sdk/apps/mirror"
    dist = root / "dist"
    inputs = ["index.html", "vite.config.ts", "package.json", "package-lock.json",
              "src/viewer/local.tsx", "../../../environments/lobby/room/lobby.ts"]
    outputs = ["index.html", "assets/mirror.js", "assets/local.js", "room-sources.json"]
    for base, names in [(root, inputs), (dist, outputs)]:
        for name in names:
            path = base / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"original\n")
    with pytest.raises(SystemExit, match="npm run build"):
        check(root)
    manifest = {"inputs": {n: digest(root / n) for n in inputs},
                "outputs": {n: digest(dist / n) for n in outputs}}
    (dist / "mirror-build.json").write_text(json.dumps(manifest))
    (root / inputs[-1]).write_bytes(b"original\r\n")
    check(root)
    for path in (root / inputs[-1], root / inputs[-2], dist / "assets/local.js"):
        path.write_bytes(b"changed")
        with pytest.raises(SystemExit, match="Stale"):
            check(root)
        path.write_bytes(b"original\n")
    (tmp_path / "environments/lobby/environment.json").write_text("{}")
    with pytest.raises(SystemExit, match="Stale"):
        check(root)
