"""Whether a light show somebody asked for keeps its light: show.py BIN FOLDER ACT...

Each show is asked on `act/ask` as the talk asks it. While it plays come lights like those that took it on the test lamp (26 Dec): the
answer's `dim`, its `settle` and an idea of the thinking's; then its name is called, which is to be seen. Whose light the ring shows is
read from `light/show`."""
import base64
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lift_count import Lamp, call  # noqa: E402


def whose(request):
    """Whose light it is: `call` for the light of a call, else its ask's id."""
    return "call" if request.get("claim", {}).get("source") == "expression-called" else request.get("id") or ""


# The asks of this script are the mind's: they come from this process, which has the mind's place in the virtual lamp's own table of its parts.
MIND = """import json, subprocess, sys
for line in sys.stdin:
    done = subprocess.run(json.loads(line), capture_output=True, text=True)
    print((done.stdout or done.stderr).splitlines()[0], flush=True)
"""


def main():
    programs, folder, *acts = sys.argv[1:]
    calls = acts[0] == "called" and bool(acts.pop(0))      # else nobody calls, and each plays to its end
    lamp = Lamp(os.path.abspath(programs), folder)
    asked = []

    def ask(name, source, line, action, **more):
        at = time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000
        request = {"id": name, "at_us": at, "cause": line, "from": source, "action": action, **more}
        mind.stdin.write(json.dumps([f"{lamp.programs}/pai-bus", "--root", f"{folder}/bus", "call", "act/ask", "pai_msgs/ActAsk",
                                     json.dumps(request), "--private", "on"]) + "\n")
        mind.stdin.flush()
        print(f"NOTE {name}: {mind.stdout.readline().strip()[:200]}", flush=True)
        return at

    def light(what, level=3, **args):
        return {"kind": "light", "what": what, "args": {"level": level, **args}}

    try:
        lamp.tell("light/command", "latest", {"on": True, "colour": "white", "level": 5}, "pai_msgs/Light")
        time.sleep(8)
        mind = subprocess.Popen([sys.executable, "-I", "-c", MIND], env=lamp.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        lamp.running.append(mind)
        subprocess.run([f"{lamp.programs}/pai-sim", "units", "started", f"{folder}/bus", str(mind.pid), "pai-mind"], env=lamp.env, check=True)
        for n, act in enumerate(acts):
            line = f"line-{n}"
            begun = ask(f"show-{n}", "talk", line, {"kind": "act", "what": act}, asked_by=line)
            lamp.until("its light", lambda: '"act-' in json.dumps(lamp.now("light/show")), 8)
            time.sleep(0.6)
            ask(f"dim-{n}", "talk", line, light("dim"), asked_by=line)
            time.sleep(1.5)
            ask(f"settle-{n}", "talk", line, light("settle"), asked_by=line)
            time.sleep(1.5)
            ask(f"idea-{n}", "talk", f"idea-{n}", light("red"))      # nobody asked for it
            time.sleep(3)
            new = time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000
            if calls:
                call(lamp, "bare")
            asked.append([act, f"show-{n}", begun, new])
            lamp.until("its end", lambda: f'"show-{n}"' not in json.dumps(lamp.now("act/now")) and '"act-' not in json.dumps(lamp.now("light/show")), 90)
            time.sleep(4)
    finally:
        lamp.stop()
    shows, ends = [], {}
    with open(f"{folder}/rec.jsonl") as rows:
        for row in map(json.loads, rows):
            head = row.get("header", row)
            if head.get("topic") not in ("light/show", "robot/outcome") or not row.get("payload_b64"):
                continue
            value = json.loads(base64.b64decode(row["payload_b64"]))
            if head["topic"] == "light/show":
                shows.append((head["at_us"], whose(value.get("request") or {})))
            elif value.get("ask", "").startswith("show-"):
                ends[value["ask"]] = (head["at_us"], value["outcome"])
    for act, name, begun, new in asked:
        if name not in ends:
            print(f"CASE void {act}: no end was told")
            continue
        over, went = ends[name]
        during = [(at, whose_) for at, whose_ in shows if begun <= at <= over]
        first = next((at for at, light_ in during if light_.startswith("act-")), None)
        if first is None:
            print(f"CASE void {act}: its light was never on the ring ({went})")
            continue
        during = [row for row in during if row[0] >= first] + [(over, "")]
        took = {}
        for (at, light_), (then, _) in zip(during, during[1:]):
            by = "its own" if light_.startswith("act-") else light_ if light_ == "call" else light_.rsplit("-", 1)[0] or "the person's"
            took[by] = took.get(by, 0) + (then - at) / 1e6
        others = {by: round(s, 1) for by, s in took.items() if by != "its own"}
        kept = not set(others) - {"call"} and went == ("cut" if calls else "did")
        print(f"CASE {'ok ' if kept else 'BAD'} {act}: {went} after {(over - begun) / 1e6:.1f} s, its own light {took.get('its own', 0):.1f} s; others {others}", flush=True)


main()
