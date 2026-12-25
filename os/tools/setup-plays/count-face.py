"""Combine each browser and lamp verdict, including all seeds even on an interrupted run."""
from collections import Counter
import json
from pathlib import Path
import sys

def score(path, seed):
    name = str(seed)
    matches = list(path.rglob(f"{name}/phone-result.json"))
    if len(matches) != 1:
        return dict(n=seed, failures=[f"{len(matches)} phone results"])
    phone = json.loads(matches[0].read_text())
    failures = list(phone["issues"])
    if phone.get("n") != seed or len(phone["steps"]) != 4 or "redirect" not in phone:
        failures.append("incomplete setup or return")
    check = matches[0].with_name("check.log")
    lines = check.read_text().splitlines() if check.exists() else []
    verdict = [line for line in lines if line.startswith("CASE ")]
    if len(verdict) != 1 or not verdict[0].startswith("CASE ok " + phone["kind"] + " | " + phone["person"] + ":"):
        failures.extend(verdict or ["no face verdict"])
    if not lines or lines[-1] not in ("PASS made-new-lamp", "FAIL made-new-lamp"):
        failures.append("scene interrupted")
    identity = next((json.loads(line[10:]) for line in lines if line.startswith("Identity: ")), {})
    if not identity or identity.get("face_ms") != phone.get("faceRecorded"):
        failures.append("no consistent identity evidence")
    beside = [line for line in lines if line.startswith("FAIL ") and ":" in line and not line.startswith("FAIL case-")]
    proof = [line for line in lines if line.startswith(("Tools:", "Replies:", "Visible:", "CASE "))]
    return dict(n=seed, engine=phone.get("engine"), profile=phone["profile"], kind=phone["kind"],
                steps=phone["steps"], proof=proof, person=phone["person"], identity=identity, failures=failures, beside=beside)

if __name__ == "__main__":
    path = Path(sys.argv[1])
    plays = [score(path, n) for n in range(201,241)]
    for play in plays:
        if play["failures"] or play.get("beside"):
            print(play)
    print("Right by kind", Counter(p["kind"] for p in plays if not p["failures"]))
    print("Identity", Counter(str(p.get("identity")) for p in plays))
    print("Engines", Counter(p.get("engine") for p in plays))
    print("Phone and lamp together", sum(not p["failures"] for p in plays), "of", len(plays))
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(json.dumps(plays, indent=2)+"\n")
