import pathlib, subprocess, sys
root = pathlib.Path(sys.argv[1])
for folder in sorted(p.parent for p in root.rglob("rec.jsonl")):
    log = (folder / "check.log").read_text()
    scene = "task-long-cut" if "asked-again-once" in log else "task-long-company" if "somebody-came" in log else "task-long-talk"
    out = subprocess.run([sys.executable, "-I", "os/tools/brain-v3-acceptance/check.py", scene, str(folder / "rec.jsonl"), "--asked", str(folder / "brain" / "model.asked.jsonl")], capture_output=True, text=True)
    lines = (out.stdout + out.stderr).splitlines()
    print("=====", scene, "exit", out.returncode, sum(l.startswith("PASS") for l in lines), "PASS")
    print(chr(10).join(l[:260] for l in lines if l.startswith(("FAIL", "WARN", "Trace")) or any(k in l for k in ("happened-once", "asked-", "every-part", "plain-words", "anew-for"))))
