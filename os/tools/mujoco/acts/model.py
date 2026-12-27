"""Resolve the lamp's Git LFS pointer into a verified local preview copy."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

BATCH = "https://github.com/autonomous-ai/physical-ai.git/info/lfs/objects/batch"


def model(pointer, cache):
    fields = dict(line.split(" ", 1) for line in pointer.read_text().splitlines())
    digest = fields["oid"].removeprefix("sha256:")
    size = int(fields["size"])
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        sys.exit(f"Invalid model digest in {pointer}")

    def valid(path):
        return (path.is_file() and path.stat().st_size == size
                and hashlib.sha256(path.read_bytes()).hexdigest() == digest)

    cache.mkdir(parents=True, exist_ok=True)
    target = cache / f"{digest}.glb"
    if valid(target):
        return target

    print("Downloading the lamp model…", file=sys.stderr)
    query = {"operation": "download", "transfers": ["basic"], "objects": [{"oid": digest, "size": size}]}
    reply = subprocess.check_output([
        "curl", "-fsS", "-H", "Accept: application/vnd.git-lfs+json",
        "-H", "Content-Type: application/vnd.git-lfs+json", "--data", json.dumps(query), BATCH,
    ])
    item = json.loads(reply)["objects"][0]
    if "error" in item:
        sys.exit(f"Git LFS: {item['error']['message']}")
    with tempfile.TemporaryDirectory(dir=cache) as folder:
        download = Path(folder) / "lamp.glb"
        if subprocess.call(["curl", "-fsS", "-o", download, item["actions"]["download"]["href"]]):
            sys.exit("Could not download the lamp model. Check your connection and rerun setup.sh.")
        if not valid(download):
            sys.exit("The lamp model does not match the Git LFS pointer. Run setup.sh again.")
        download.replace(target)
    return target


if __name__ == "__main__":
    print(model(Path(sys.argv[1]), Path(sys.argv[2])))
