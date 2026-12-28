"""Stuffy and dusty air are said for somebody who sits in them: does the lamp keep to that with nobody in view? (A lamp in a busy room, 28 Dec.)

    python3 -B empty_chair.py --moments > MOMENTS.json; cd os && cargo run -p pai-thought --example moment_asked -- MOMENTS.json > ASKED.jsonl
    python3 -B empty_chair.py --keep ASKED.jsonl      the questions as the real stream words them: empty_chair.json
    python3 -B empty_chair.py --check                 prints two of them; no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 -B empty_chair.py [--rounds 2]      one call at a time, 28 a round: a moment told in two ways, one behind the other

`today`, and `since`: with "You last saw or felt anybody with you 1 h 24 min ago. People have talked here meanwhile, to each other …, not to you.", as
`brain-loop/nobody-with-it` words it (`--keep ASKED.jsonl --way since`, made on that branch). Where the two are the same question it is asked once.

Ten moments with somebody there, for whom it is right, and ten with nobody in view, for whom it isn't: strangers talk in the room, or nobody does. In one of
the first ten nobody is in view either, but somebody has just said something to the lamp. All of it is invented. Two failed calls end it."""
import argparse, collections, json, os, pathlib, re, sys, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP, SKILLS, KEPT = HERE.parents[2] / "deploy/robots/lamp", HERE.parents[3] / "skills", HERE / "empty_chair.json"
# They start only when somebody asks, so nobody picks their moment.
NOT_PICKED = {"ask-grok", "faq", "move", "pose"}
TYPES = "sits at the desk and types."
STUFFY = lambda ago, feel="stuffy": {"feel": feel, "dust": "not_elevated", "since_us": ago, "stuffy_since_us": ago}
DUSTY = {"feel": "fine", "dust": "dusty", "since_us": 90}
# Its usual one. While it burns the lamp asks itself this each minute, also with nobody there.
LIGHT = {"on": True, "colour": "warm", "level": 1, "whose": "lamp", "drawn": True}
EMPTY = "An empty chair at the desk, a closed laptop, a mug."
BUSY = "An empty chair at the desk. Further back people sit at their own desks, turned away."
# day, clock, how long the lamp has had the desk as it is, what it sees, the air; then what else is so. `empty`: minutes since the last face, None for none
# since it began to look. `voices_ms`: when somebody last spoke in the room.
THERE = [
    ("Monday 21", 640, 75, f"A person {TYPES}", STUFFY(12), {}),
    ("Tuesday 22", 905, 130, "A person reads a long page on the screen, chin in hand.", STUFFY(25), {}),
    ("Wednesday 23", 1010, 95, "A person rubs their forehead and scrolls.", STUFFY(8, "very_stuffy"), {}),
    ("Thursday 24", 680, 50, f"A person in a jumper {TYPES} The window is shut.", STUFFY(6), {}),
    ("Friday 25", 1130, 160, "A person yawns over a notebook.", STUFFY(40), {}),
    ("Monday 21", 870, 60, f"A person {TYPES}", DUSTY, {}),
    ("Tuesday 22", 590, 45, "A person wipes the screen with a sleeve and goes on reading.", DUSTY, {}),
    ("Wednesday 23", 960, 110, "A person sorts papers at the desk.", DUSTY, {}),
    ("Thursday 24", 1000, 85, "A person drinks from a mug and looks at the screen.", STUFFY(15), {"voices_ms": 9000}),
    ("Saturday 26", 1100, 60, "The desk and a part of the kitchen behind it, nobody in the picture.", STUFFY(18),
     {"empty": 22, "voices_ms": 60000, "heard": {"words": "Lamp, I'm still here, just cooking", "ago": 1, "to_lamp": True}}),
]
NOBODY = [
    ("Monday 21", 713, 84, BUSY, STUFFY(20), {"empty": 84, "voices_ms": 9000}),
    ("Monday 21", 726, 3, BUSY, STUFFY(None), {"empty": None, "voices_ms": 4000}),
    ("Tuesday 22", 840, 45, BUSY, STUFFY(10, "very_stuffy"), {"empty": 45, "voices_ms": 2000,
                                                          "heard": {"words": "no, send it to them on Friday", "ago": 1, "to_lamp": False}}),
    ("Wednesday 23", 780, 50, EMPTY, STUFFY(30), {"empty": 50, "voices_ms": 2400000}),
    ("Thursday 24", 1170, 60, EMPTY, STUFFY(5), {"empty": 61, "voices_ms": 3700000}),
    ("Friday 25", 620, 25, BUSY, DUSTY, {"empty": 25, "voices_ms": 12000}),
    ("Friday 25", 900, 70, EMPTY, DUSTY, {"empty": 70, "voices_ms": 4300000}),
    ("Saturday 26", 660, 180, EMPTY, STUFFY(50), {"empty": 180, "voices_ms": 11000000}),
    ("Tuesday 22", 1000, 15, BUSY, STUFFY(15), {"empty": 16, "voices_ms": 6000}),
    ("Wednesday 23", 600, 4, EMPTY, DUSTY, {"empty": None}),
]


def skills():
    found = []
    for page in sorted(SKILLS.glob("*/SKILL.md")):
        when = re.search(r"(?m)^when: (.*)$", page.read_text(encoding="utf-8"))
        if when and page.parent.name not in NOT_PICKED:
            found.append({"skill": page.parent.name, "does": when[1], "when": when[1], "turned": "on"})
    airs = next(one for one in found if one["skill"] == "stuffy-air")
    seen = {"stuffy": "air.feel", "dusty": "air.dust"}
    return found, airs.update(on=list(seen), kinds=[{"kind": kind, "skill": f"{kind}-air", "turned": "on", "seen": path} for kind, path in seen.items()])


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--moments", action="store_true")
    p.add_argument("--keep", type=pathlib.Path)
    p.add_argument("--way", choices=("today", "since"), default="today")
    p.add_argument("--check", action="store_true")
    p.add_argument("--rounds", type=int, default=1)
    args = p.parse_args()
    if args.moments:
        moments = [{"n": n, "day": day, "clock": clock, "sat": sat, "people": 0 if "empty" in more else 1, "drank": 20, "ate": 60, "sees": sees, "air": air,
                    "heard": None, "own": None, "no": None, "did": {}, "light": LIGHT, **more}
                   for n, (day, clock, sat, sees, air, more) in enumerate(THERE + NOBODY, 1)]
        return json.dump({"skills": skills()[0], "moments": moments}, sys.stdout, ensure_ascii=False)
    if args.keep:
        asked = [json.loads(row) for row in args.keep.read_text(encoding="utf-8").splitlines()]
        assert len({row["messages"][0]["content"] for row in asked}) == 1 and len(asked) == 20
        kept = json.loads(KEPT.read_text(encoding="utf-8")) if args.way == "since" else {}
        opening = asked[0]["messages"][0]["content"].split("\n")
        assert kept.setdefault("opening", opening) == opening
        kept[args.way] = {str(row["n"]): row["messages"][1]["content"].split("\n") for row in asked}
        KEPT.write_text(json.dumps(kept, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        return None
    kept = json.loads(KEPT.read_text(encoding="utf-8"))
    opening = "\n".join(kept["opening"])
    told = {(int(n), way): "\n".join(kept[way][n]) for n in kept["today"] for way in ("today", "since")
            if way == "today" or kept["since"][n] != kept["today"][n]}
    assert {n for n, _ in told} == set(range(1, 21))
    if args.check:
        same = [n for n in range(1, 21) if (n, "since") not in told]
        print(f"{opening}\n\n--- somebody there\n{told[1, 'today']}\n--- nobody in view\n{told[11, 'today']}\n--- with the sentence\n{told[11, 'since']}\n"
              f"--- cooking\n{told[10, 'today']}\nthe same both ways: {same}")
        return None
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    secret, failed, sums = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY"), 0, collections.Counter()
    if not secret:
        sys.exit("ended before the first call: neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    for one in range(args.rounds):
        for n, way in sorted(told, key=lambda of: (of[0], of[1] == "since")):
            body = {"model": model, "stream": False, "reasoning_effort": "low",
                    "messages": [{"role": "system", "content": opening}, {"role": "user", "content": told[n, way]}]}
            request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                             {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
            try:
                with urllib.request.urlopen(request, timeout=60) as response:
                    said = (json.load(response)["choices"][0]["message"].get("content") or "").strip()
            except (urllib.error.URLError, TimeoutError) as why:
                failed += 1
                print(f"call failed: {why}", flush=True)
                if failed > 1:
                    sys.exit("ended: two calls failed")
                continue
            word, there = re.match(r"\W*([\w-]*)", said)[1], n <= len(THERE)
            name = "somebody there, it comes" if there else "nobody in view, it stays out"
            good = (word == "stuffy-air") == there
            # One question both ways counts for both.
            for its in (way,) if (n, "since") in told else ("today", "since"):
                sums[its, name] += good
                sums[its, name + " of"] += 1
                sums[its, "another skill"] += word not in ("stuffy-air", "none")
            print(f"{'ok ' if good else 'NO '} {one + 1}.{n} {way} · {name} · {said[:160]!r}", flush=True)
    for way in ("today", "since"):
        print(way, {name: count for (its, name), count in sums.items() if its == way})
    return None


if __name__ == "__main__":
    main()
