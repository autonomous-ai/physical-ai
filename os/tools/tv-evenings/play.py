#!/usr/bin/env python3
"""How often a skill is picked by itself, and how often it begins, with a television on.

    python3 play.py ROOT BIN KIND SEED      one evening (KIND: tv or silent), about five minutes
    python3 play.py --count ROOT...         the table of all evenings under these folders

Somebody sits at the desk for ten minutes and says nothing. With `tv` a voice talks nearly all the time: lines of 2 to 12 s with
0.7 to 3 s between them, by the seed. The scripted model says yes to the same skill each time it is asked, so what is counted is
only whether the moment lets it begin. Its answer takes the 1.4 s it takes on the lamp (docs/thought.md). The scene goes twice
as fast as the clock, so it waits half of that.
Not as on a lamp: the lines are made, a line's words are there as it ends, and the virtual lamp gives them to whoever sits there.
"""

import base64
import glob
import importlib.util
import json
import os
import random
import sys
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
MINUTES, SPEED, ANSWER_MS, SKILL = int(os.environ.get("MINUTES", "10")), 2, 1_400, "sit-back"
TOPICS = ('"topic":"act/request"', '"topic":"act/progress"', '"topic":"hearing/line"')
SAID = ["and now the weather for the weekend", "the match ends two to one", "traffic is slow on the bridge tonight",
        "our guest wrote her first book at sixty", "the market opens again on Friday", "stay with us after the news",
        "he came home late and found the door open", "they have lived by the sea for years"]

HINTS = (["Your back could use the chair.", "Lean back for a moment.", "Your shoulders have crept up again.", "Sit deeper, it helps."],
         ["The desk won't run away.", "I'll keep watch meanwhile.", "Five breaths will do.", "The screen can wait.", "I'm sitting straight too.",
          "It's a good chair.", "Your neck says thank you.", "Nobody is in a hurry."])


def runner():
    path = os.path.join(os.path.dirname(HERE), "brain-v3-acceptance", "run-scene.py")
    spec = importlib.util.spec_from_file_location("run_scene", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def scene(kind, seed):
    rng, end = random.Random(int(seed)), MINUTES * 60
    rows, at = ["0:05 arrive", "0:08 sit", "0:09 look away"], 20.0
    while kind == "tv":
        until = at + rng.uniform(2, 12)
        if until > end - 5:
            break
        rows.append(f"{at:.1f} speak {until:.1f} {rng.choice(SAID)}")
        at = until + rng.uniform(0.7, 3)
    return "\n".join(rows + [f"{end} end"]) + "\n"


def play(root, programs, kind, seed):
    run = runner()
    folder = os.path.join(root, f"made-{kind}-{seed}")
    os.makedirs(folder, mode=0o700, exist_ok=True)
    made, script = os.path.join(folder, "tv.scene"), os.path.join(folder, "tv.thought.json")
    words = os.path.join(folder, "tv.model.json")
    with open(made, "w") as out:
        out.write(scene(kind, seed))
    with open(os.path.join(run.SCENE_FILES, "seam-looks-line.thought.json")) as quiet:
        model = json.load(quiet)
    ask = {"first": "these are your skills", "again": True, "first_ms": ANSWER_MS // SPEED, "every_ms": 1}
    model["turns"][:0] = [ask | {"when": "picked for this moment, under way", "say": "none"}, ask | {"say": f"{SKILL}: they have sat for a while"}]
    with open(script, "w") as out:
        json.dump(model, out)
    # Its own words each time: the same ones again are let go as asked before.
    with open(words, "w") as out:
        json.dump({"model": "lamp-mind", "turns": [{"when": SKILL, "first_ms": 300, "every_ms": 5, "say": f"{one} {two}"}
                                                    for two in HINTS[1] for one in HINTS[0]]}, out)
    run.SCENES["tv"] = dict(file=made, at="19:00", speed=SPEED, run=("--kit", "--brain", "--thought-script", script, "--mind-script", words))
    run.check = lambda _arguments, _scene, its, *_rest: open(os.path.join(root, f"{kind}-{seed}.run"), "w").write(its) and 0
    return run.main(["tv", "--root", root, "--bin", programs, "--no-build"])


def counted(folder):
    """Of one evening: questions asked, picks let go after their answer, skills begun, lines heard, and for how many seconds it was held."""
    with open(os.path.join(folder, "brain", "thought.asked.jsonl")) as rows:
        asked = sum("these are your skills" in row for row in rows)
    with open(os.path.join(folder, "sim.log"), errors="replace") as rows:
        lost = sum(f"the skill {SKILL} doesn't begin" in row for row in rows)
    for log in glob.glob(os.path.join(folder, "**", "*thought*.log"), recursive=True):
        with open(log, errors="replace") as rows:
            lost += sum(f"the skill {SKILL} doesn't begin" in row for row in rows)
    sent, ends, lines = set(), Counter(), 0
    with open(os.path.join(folder, "rec.jsonl")) as rows:
        for row in map(json.loads, (row for row in rows if '"payload_b64"' in row and any(topic in row for topic in TOPICS))):
            topic, body = row["header"]["topic"], json.loads(base64.b64decode(row["payload_b64"]))
            if topic == "hearing/line":
                lines += bool(body.get("final"))
            elif topic == "act/request":
                if body["action"].get("kind") == "skill":
                    sent.add(body["id"])
            elif "-fits-" in body["id"] and body["status"] in ("done", "stopped", "failed"):
                ends["heard" if body["status"] == "done" else body.get("why") or body["status"]] += 1
    return Counter(asked=asked, lost=lost, begun=len(sent), lines=lines), ends


def count(roots):
    print("| evening | lines heard | asked | let go again | begun | said to its end | what became of the rest |\n|---|---:|---:|---:|---:|---:|---|")
    for kind in ("tv", "silent"):
        total, became, evenings = Counter(), Counter(), 0
        found = [path for root in roots for path in glob.glob(os.path.join(root, f"{kind}-*.run"))]
        for path in sorted(found, key=os.path.basename):
            with open(path) as its:
                # Beside it, wherever both were copied to since.
                one, ends = counted(os.path.join(os.path.dirname(path), os.path.basename(its.read())))
            row(os.path.basename(path)[:-4], one, ends)
            total, became, evenings = total + one, became + ends, evenings + 1
        row(f"**{kind}, {evenings}**", total, became)


def row(name, one, ends):
    rest = ", ".join(f"{why} {n}" for why, n in ends.most_common() if why != "heard")
    print(f"| {name} | {one['lines']} | {one['asked']} | {one['lost']} | {one['begun']} | {ends['heard']} | {rest} |")


if __name__ == "__main__":
    if sys.argv[1] == "--count":
        count(sys.argv[2:])
    else:
        sys.exit(play(*sys.argv[1:5]))
