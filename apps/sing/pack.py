"""pack.py OUT.tgz: write the app's manifest (lamp-skill.json, with each file's size and sha256) and pack the app as
the lamp takes it: lamp-skill.json, tools.json and src/. No key goes in it: the singing server's address, key and voice
are the unit's environment on the lamp (entry.env), never a file of the package."""
import hashlib
import json
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).parent
files = sorted(p.relative_to(HERE) for p in (HERE / "src").rglob("*")
               if p.is_file() and not p.name.startswith(".") and "__pycache__" not in p.parts)
files.append(Path("tools.json"))
manifest = {
    "format": 2, "kind": "app", "name": "sing", "title": "Sing", "version": "0.1.0", "min_build": 15672,
    "runtime": {"name": "python3", "entry": "sing.app"}, "grants": ["speak"], "net": True, "logs": True,
    "tools": "tools.json", "triggers": [], "skills": [], "assets": [],
    "files": [{"path": str(p), "size": (HERE / p).stat().st_size,
               "sha256": hashlib.sha256((HERE / p).read_bytes()).hexdigest()} for p in files],
}
(HERE / "lamp-skill.json").write_text(json.dumps(manifest, indent=2) + "\n")
with tarfile.open(sys.argv[1], "w:gz") as tar:
    for p in [Path("lamp-skill.json"), *files]:
        info = tar.gettarinfo(HERE / p, arcname=str(p))
        info.uid = info.gid = 0
        info.uname = info.gname = "root"
        info.pax_headers = {}
        with open(HERE / p, "rb") as f:
            tar.addfile(info, f)
print(f"{sys.argv[1]}: {len(files) + 1} files")
