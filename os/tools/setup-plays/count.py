"""Reconcile each browser with its own lamp and retain an unedited screenshot for every miss."""
from collections import Counter
import json
from pathlib import Path
import shutil
import sys


def score(path, seed, out):
    name = str(seed)
    matches = list(path.rglob(f"{name}/phone-result.json"))
    if len(matches) != 1:
        return dict(n=seed, failures=[f"{len(matches)} phone results"], pictures=[])
    directory = matches[0].parent
    phone = json.loads(matches[0].read_text())
    failures = list(phone["issues"])
    expected_engine = "webkit" if seed % 2 else "chromium"
    if phone.get("n") != seed or phone.get("engine") != expected_engine:
        failures.append("wrong device run")
    if not phone["steps"] or phone["steps"][-1][0] != "after-call":
        failures.append("incomplete setup or first call")
    check = directory / "check.log"
    lines = check.read_text().splitlines() if check.exists() else []
    verdict = [line for line in lines if line.startswith("CASE ")]
    if len(verdict) != 1 or not verdict[0].startswith("CASE ok " + phone["kind"] + " | " + phone["person"] + ":"):
        failures.extend(verdict or ["no first call verdict"])
    if not lines or lines[-1] not in ("PASS made-new-lamp", "FAIL made-new-lamp"):
        failures.append("scene interrupted")
    call = next((json.loads(line[11:]) for line in lines if line.startswith("First call ")), {})
    if not phone.get("called") or call.get("called_ms") != phone.get("meeting", {}).get("called_ms"):
        failures.append("no consistent meeting evidence")
    if phone.get("sceneExit") != 0:
        failures.append("scene exit " + str(phone.get("sceneExit")))
    beside = [line for line in lines if line.startswith("FAIL ") and ":" in line and not line.startswith("FAIL case-")]
    proof = [line for line in lines if line.startswith(("CASE ", "FAIL ", "WARN "))]
    pictures = []
    if failures or beside:
        # Keep the transition that failed. If failure happened in the conversation,
        # the completion shot is the screen still visible to the person.
        keep = {label for label, *_ in phone["steps"] if label+" mismatch" in failures}
        if phone.get("selectionLost"):
            keep.add("correct")
        if phone.get("aborted"):
            keep.add("abort")
        if not keep:
            keep.add("end")
        for file in phone["photos"]:
            if file not in {f"{seed}-{k}.png" for k in keep}:
                continue
            shutil.copyfile(directory/file, out/file)
            pictures.append(file)
        if not pictures and phone["photos"]:
            file = Path(phone["photos"][-1]).name
            shutil.copyfile(directory/file, out/file)
            pictures.append(file)
    return dict(n=seed, engine=phone.get("engine"), profile=phone["profile"], kind=phone["kind"],
                steps=phone["steps"], proof=proof, person=phone["person"], call=call, sleep_ms=phone.get("sleepMs"), guest=phone.get("guestDone"), failures=failures,
                beside=beside, pictures=pictures, join_ms=phone.get("joinMs"), wait=phone["wait"],
                talk_prompt=phone.get("prompt"), error=phone.get("error"))


if __name__ == "__main__":
    path, out = map(Path, sys.argv[1:])
    out.mkdir(exist_ok=True, parents=True)
    plays = [score(path, n, out) for n in range(301,421)]
    (out/"results.json").write_text(json.dumps(plays, indent=2)+"\n")
    for play in plays:
        if play["failures"] or play.get("beside"):
            print(play["n"],play["failures"], play.get("beside", [])[:1],play["pictures"])
    print("Right by kind", Counter(p["kind"] for p in plays if not p["failures"]))
    print("Calls", Counter((p.get("call",{}).get("line"), p.get("call",{}).get("people")) for p in plays))
    print("Recovery", Counter((p.get("sleep_ms"),p.get("guest")) for p in plays if p.get("sleep_ms") or p.get("guest")))
    print("Passed by engine", Counter(p.get("engine") for p in plays if not p["failures"]))
    for play in plays:
        call=play.get("call", {})
        print("RESULT",play["n"],play.get("kind"),play.get("engine"),call.get("first_ms"),"miss" if play["failures"] else "ok")
    print("Engines", Counter(p.get("engine") for p in plays))
    print("Phone and lamp together", sum(not p["failures"] for p in plays), "of", len(plays))
    missing = [p["n"] for p in plays if p["failures"] and not p["pictures"]]
    print("Failed cases without pictures", missing)
