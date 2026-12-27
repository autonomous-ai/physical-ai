"""Package a Cargo test executable from the checked-out os/ tree."""
import hashlib
import json
from pathlib import Path
import shutil
import sys

log, revision, output = sys.argv[1:]
out = Path(output)
out.mkdir()
rows = (json.loads(line) for line in Path(log).read_text().splitlines())
[binary] = [r["executable"] for r in rows if r["reason"] == "compiler-artifact"
            and r.get("executable") and r["target"]["name"] == "pai_memory"
            and "lib" in r["target"]["kind"] and r["profile"]["test"]]
shutil.copy2(binary, out / "time_spoken_recall_over_bus")
shutil.copyfile(Path(__file__).with_name("run.sh"), out / "run.sh")

directory = "/opt/pai/memory/models/semantic/"
models = json.loads(Path("deploy/product/models.json").read_text())["models"]
pins = {p["path"]: p for p in models}
with (out / "encoder.txt").open("w") as desc, (out / "model.sha256").open("w") as hashes:
    print("revision", revision, file=desc)
    print("encoder all-MiniLM-L6-v2", directory, file=desc)
    for name in ("model.onnx", "tokenizer.json"):
        entry = pins[directory + name]
        if "all-MiniLM-L6-v2" not in entry["url"]:
            raise ValueError("check encoder name against the product pin")
        print(entry["url"], entry["sha256"], file=desc)
        print(entry["sha256"], name, sep="  ", file=hashes)
files = ("time_spoken_recall_over_bus", "encoder.txt", "model.sha256", "run.sh")
with (out / "SHA256SUMS").open("w") as check:
    for name in files:
        print(hashlib.sha256((out / name).read_bytes()).hexdigest(), name, sep="  ", file=check)
