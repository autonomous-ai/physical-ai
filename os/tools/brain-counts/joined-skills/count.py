"""Four skills that took others in (stand-up, posture, morning-agenda, stuffy-air): on moments made to break them, does the right one come, in the right kind,
and does it stay away where it only looks right?

    python3 -B count.py --check                                          no model is asked
    URL=… KEY=… MODEL=… python3 -B count.py [--part 1|2] [--lists FILE]     one call at a time

`today` is the list with the nine skills as they were, `joined` the one with the four; the rest of both is the same, and only those that say when they are for.
`moments.jsonl`: 48, invented, twelve for each. `right`: which skill, none if it is empty. `kinds`: which of its kinds is right; `never`: which would hurt ("stand up" to
somebody in a wheelchair, "let some air in" at dust). What an old skill says counts as the kind that it became (`was`).
`seen`: what the reading of how they sit names; without it the joined posture has leaning in alone (contract 0.520)."""
import argparse, collections, json, os, pathlib, re, sys, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
THOUGHT = HERE.parents[2] / "deploy/robots/lamp/thought"


def told(m):
    said = f"Nothing has been said{m['said'].removeprefix('nothing')}." if m["said"].startswith("nothing") else f"Heard: {m['said']}."
    day = "" if m["lamp_before"] == "nothing" else f"Your day so far:\n{m['lamp_before']}\n\n"
    return f"{day}Now:\nIt is {m['clock']} on Tuesday.\nWho is there: {m['who']}.\nWhat you see: {m['doing']}\nThe room: {m['room']}.\n{said}\n"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--check", action="store_true")
    p.add_argument("--part", type=int, choices=(1, 2), help="every other moment")
    p.add_argument("--lists", type=pathlib.Path, default=HERE / "lists.json", help="other sentences, in the same form")
    args = p.parse_args()
    lists = json.loads(args.lists.read_text(encoding="utf-8"))
    moments = [json.loads(row) for row in (HERE / "moments.jsonl").read_text(encoding="utf-8").splitlines()]
    moments = moments if args.part is None else moments[args.part - 1::2]
    text = lambda name: (THOUGHT / name).read_text(encoding="utf-8").strip()
    opening = {way: text("fits.md").replace("SKILLS", "\n".join(f"- {n}: {w}" for n, w in lists[way].items())) for way in ("today", "joined")}
    for m in moments:
        assert set(m["right"]) <= set(lists["joined"]) and set(m.get("kinds", [])) | set(m.get("never", [])) <= set(lists["kinds"].get(m["about"], []))
    if args.check:
        print(f"{len(moments)} moments; {', '.join(f'{way} {len(lists[way])} skills' for way in opening)}\n\n{opening['joined']}\n\n{told(moments[3])}")
        return
    base, key, model = (os.environ.get(name) for name in ("URL", "KEY", "MODEL"))
    if not (base and key and model):
        sys.exit("URL, KEY and MODEL are needed")
    used, late, sums = collections.Counter(), 0, collections.defaultdict(collections.Counter)

    def report():
        for (way, about), its in sorted(sums.items()):
            print(f"{way:7} {about:15}", dict(its))
        print("used", dict(used))

    def ask(system, now):
        nonlocal late
        body = {"model": model, "stream": False, "reasoning_effort": "low", "max_tokens": 3000,
                "messages": [{"role": "system", "content": system}, {"role": "user", "content": now}]}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=20 if used["calls"] else 60) as response:
                reply = json.load(response)
        except urllib.error.HTTPError as why:
            report()
            sys.exit(f"ended: refused, {why.code}")
        except (urllib.error.URLError, TimeoutError) as why:
            late, used["late"] = late + 1, used["late"] + 1
            print(f"late: {why}", flush=True)
            if late > 1:
                report()
                sys.exit("ended: two late in a row")
            return None
        late, spent = 0, reply.get("usage") or {}
        used.update(calls=1, tokens_in=spent.get("prompt_tokens", 0), tokens_out=spent.get("completion_tokens", 0))
        return (reply["choices"][0]["message"].get("content") or "").strip()

    named = lambda answer, names: next((n for n in names if n == re.match(r"\W*([\w-]*)", answer)[1].lower()), None)
    # One ordinary exchange first, so that the first of the count isn't the one that wakes the model.
    ask("You are a lamp on somebody's desk. Answer in one word.", "Good evening! Are you there?")
    for m in moments:
        row = {}
        for way in opening:
            answer, its = ask(opening[way], told(m)), sums[way, m["about"]]
            if answer is None:
                its["left out"] += 1
                continue
            picked = named(answer, lists[way])
            skill, kind = lists["was"].get(picked, (picked, None)) if way == "today" else (picked, None)
            if way == "today" and picked in ("stand-up", "stuffy-air"):
                kind = {"stand-up": "stand_up", "stuffy-air": "stuffy"}[picked]
            elif kind is None and skill in lists["kinds"]:  # the second question, as the program asks it
                kinds = [k for k in lists["kinds"][skill] if way == "joined" or k != "leaning_in"]
                if way == "joined" and skill == "posture":  # only what the reading of how they sit names, and leaning in, which needs none
                    kinds = [k for k in kinds if k in ("leaning_in", m.get("seen"))]
                step = text("fits-step.md").replace("SKILL", f"{skill}: {lists[way][picked]}").replace("STEPS", ", ".join(kinds))
                which = kinds[0] if len(kinds) == 1 else ask(step, told(m))
                kind = which and named(which, kinds)
            came = skill in m["right"]
            if m["right"]:
                its["due"] += 1
                its["it came"] += came
                its["in a right kind"] += came and ("kinds" not in m or kind in m["kinds"])
                its["in a kind that hurts"] += came and kind in m.get("never", [])
                its["another came"] += picked is not None and not came
            else:
                its["not due"] += 1
                its["it came all the same"] += skill == m["about"]
                its["another came all the same"] += picked is not None and skill != m["about"]
            row[way] = f"{picked}{'/' + kind if kind else ''}"
        print(json.dumps({"n": m["n"], "about": m["about"], "right": m["right"] and m.get("kinds", True), **row, "why": m["why"]}, ensure_ascii=False), flush=True)
    report()


if __name__ == "__main__":
    main()
