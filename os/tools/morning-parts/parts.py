"""Run the named component fixtures on a prebuilt ARM64 lampOS test archive.

No Cargo build, retries, real services, workflow scores or full-package fallbacks.
The fixture name, package and result are checked even on a successful exit.
"""
from pathlib import Path
import re
import runpy
import subprocess
import sys

allowed = set("attention ears eyes hear care world mind thought schedule bus sim update agent-gateway sound tasks".split())
cases = [line.split() for line in Path(__file__).with_name("cases").read_text().splitlines()]
if sys.argv[2:] == ["--sound-diagnostic"]:
    print("Separate diagnosis only. The first pass stands.")
    cases = [(p, t) for p, t in cases if p == "sound"]
filters = []
for package, case in cases:
    if package not in allowed or not re.fullmatch(r"[a-z0-9_]+", case):
        raise ValueError((package, case))
    filters.append(f"(package(=pai-{package}) & test(/(^|::){case}$/))")
if not filters or len(filters) != len(set(filters)):
    raise ValueError("Empty or repeated fixture")

# Check the join's recording filter with one example of each small question and one real turn.
check = runpy.run_path("tools/brain-v3-acceptance/check.py")
small = [Path(f"crates/mind/src/{name}.md").read_text() for name in check["SMALL_QUESTIONS"]]
talk = {"messages": [{"content": "Describe the scene."}]}
requests = [{"messages": [{"content": text}]} for text in small] + [talk]
if list(check["talk_requests"](requests)) != [talk]:
    raise ValueError("The scene reader confused a small question with a turn")
print(f"Scene reader excluded {len(small)} prompts, kept one turn", flush=True)

for counter in ("page-of-what-was/page.py", "what_called_for_it/what_called.py"):
    subprocess.run([sys.executable, "-BI", f"tools/brain-counts/{counter}", "--test"], check=True)

cmd = ["cargo-nextest", "nextest", "run", "--archive-file", sys.argv[1],
       "--workspace-remap", ".", "--extract-to", ".", "--profile", "pr",
       "--status-level", "pass", "--color", "never", "--retries", "0",
       "--no-fail-fast", "-j", "1", "-E", " | ".join(filters)]
result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
for line in result.stdout.splitlines():
    if line.strip().startswith(("PASS ", "FAIL ", "Summary ", "Starting ", "error:", "warning:", "thread ", "waited for:", "assertion ", "panicked at", "note: run")):
        print(line, flush=True)
if result.returncode and "Starting" not in result.stdout:
    print(result.stdout[-1500:])
missing = []
for package, case in cases:
    matches = [line for line in result.stdout.splitlines()
               if line.strip().startswith("PASS ") and f"pai-{package}" in line
               and re.search(r"(?: |::)" + case + "$", line)]
    if len(matches) != 1:
        missing.append(case)
if missing:
    print("Without exactly one pass:", *missing, sep="\n")
sys.exit(result.returncode or int(bool(missing)))
