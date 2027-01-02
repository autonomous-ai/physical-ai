"""pack.py OUT.tgz: write the app's manifest (lamp-skill.json, with each file's size and sha256) and pack the app as
the lamp takes it: lamp-skill.json, tools.json and src/, with the sing app's `sing` package beside `sing_along`
(its singer, route and public-domain catalog are reused). No key goes in it: the singing server's address, key and
voice are the unit's environment on the lamp (entry.env), never a file of the package."""
import hashlib
import json
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).parent
SING = HERE.parent / "sing"


def sources(root: Path) -> list[Path]:
    return sorted(p for p in (root / "src").rglob("*")
                  if p.is_file() and not p.name.startswith(".") and "__pycache__" not in p.parts)


# (path in the package, file on disk)
files = [(p.relative_to(HERE), p) for p in sources(HERE)]
files += [(p.relative_to(SING), p) for p in sources(SING)]
files.append((Path("tools.json"), HERE / "tools.json"))
paths = [str(inside) for inside, _ in files]
if len(paths) != len(set(paths)):
    sys.exit("a path is in both apps")
manifest = {
    "format": 2, "kind": "app", "name": "sing-along", "title": "Sing Along", "version": "0.1.0", "min_build": 15672,
    "runtime": {"name": "python3", "entry": "sing_along.app"}, "grants": ["speak", "body"], "net": True, "logs": True,
    "tools": "tools.json", "triggers": [], "skills": [], "assets": [],
    "files": [{"path": str(inside), "size": disk.stat().st_size, "sha256": hashlib.sha256(disk.read_bytes()).hexdigest()}
              for inside, disk in files],
}
(HERE / "lamp-skill.json").write_text(json.dumps(manifest, indent=2) + "\n")
with tarfile.open(sys.argv[1], "w:gz") as tar:
    for inside, disk in [(Path("lamp-skill.json"), HERE / "lamp-skill.json"), *files]:
        info = tar.gettarinfo(disk, arcname=str(inside))
        info.uid = info.gid = 0
        info.uname = info.gname = "root"
        info.pax_headers = {}
        with open(disk, "rb") as f:
            tar.addfile(info, f)
print(f"{sys.argv[1]}: {len(files) + 1} files")
