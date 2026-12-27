"""Six hints about the body, or fewer: on the same moments, which comes, which kind of it, and does it take another skill's moment?

    python3 count.py --check                                            no model is asked
    URL=… KEY=… MODEL=… python3 -B count.py [--part 1|2] [--ways six,pause,one]     one call at a time

**six**: today's list. **pause**: comfort break, stretch break and stand up are one skill with three kinds; water, eyes and sit back stay as they are.
**one**: all six are one skill with six kinds. A skill with kinds is asked which one in a second question, as the program does it (`thought/fits-step.md`).

`moments.jsonl` is tests-9674's and Bus's, with their opened keys: 73 in which one of the six is right, 57 that only look so, and 20 in which
only posture, quiet focus or wind-down is right, as a wider sentence may take their moments. All invented. Every moment goes through every way before
the next one begins, so a count that is ended early still compares the same moments. Two calls that fail, one after the other, end it.

**After a no**, with today's list: where a break is right, an hour after they had said "Not today, thanks." to a stretch. The stretch is off then, as the
program does it; does one of its two fellows ask instead? With one skill for the break none can, so that needs no call."""
import argparse, collections, json, os, pathlib, re, sys, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP, SKILLS = HERE.parents[2] / "deploy/robots/lamp", HERE.parents[3] / "skills"
# They start only when somebody asks; the two of the room are off, as their sensor feels the lamp itself.
NOT_PICKED = {"ask-grok", "faq", "move", "pose", "prepare-unplug", "room-humidity", "room-temperature"}
PAUSE = {"stand-up", "stretch-break", "comfort-break"}
SIX = PAUSE | {"sit-back", "rest-your-eyes", "sip-of-water"}
WAYS = {
    "six": {},
    "pause": {"take-a-break": (PAUSE, "Invites them in one short, friendly line to a break: to stand up and move, to stretch, or just to pause, for somebody "
                               "who has sat for a long while, is stiff, or keeps putting a break off.")},
    "one": {"hint-for-the-body": (SIX, "Says one short, kind line about their body: to stand up, stretch, take a short break, sit back, rest their eyes or "
                                    "drink something, for somebody who has sat, looked at a screen or gone without a drink for a long while.")},
}


def whens():
    found = {}
    for page in sorted(SKILLS.glob("*/SKILL.md")):
        when = re.search(r"(?m)^when: (.*)$", page.read_text(encoding="utf-8"))
        if when and page.parent.name not in NOT_PICKED:
            found[page.parent.name] = when[1]
    return found


def told(m):
    said = f"Nothing has been said{m['said'].removeprefix('nothing')}." if m["said"].startswith("nothing") else f"Heard: {m['said']}."
    day = "" if m["lamp_before"] == "nothing" else f"Your day so far:\n{m['lamp_before']}\n\n"
    return f"{day}Now:\nIt is {m['clock']} on Friday.\nWho is there: {m['who']}.\nWhat you see: {m['doing']}\nThe room: {m['room']}.\n{said}\n"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--check", action="store_true")
    p.add_argument("--part", type=int, choices=(1, 2), help="every other moment, so that two can run beside each other")
    p.add_argument("--ways", default="six,pause,one")
    args = p.parse_args()
    ways, skills = args.ways.split(","), whens()
    moments = [json.loads(row) for row in (HERE / "moments.jsonl").read_text(encoding="utf-8").splitlines()]
    moments = moments if args.part is None else moments[args.part - 1::2]
    assert SIX <= set(skills) and set(ways) <= set(WAYS)
    text = lambda name: (LAMP / "thought" / name).read_text(encoding="utf-8").strip()
    lists = {}
    for way in ways:
        gone = set().union(*(kinds for kinds, _ in WAYS[way].values()))
        lists[way] = dict(sorted({**{n: w for n, w in skills.items() if n not in gone}, **{n: w for n, (_, w) in WAYS[way].items()}}.items()))
    opening = {way: text("fits.md").replace("SKILLS", "\n".join(f"- {n}: {w}" for n, w in its.items())) for way, its in lists.items()}
    if args.check:
        for way in ways:
            print(f"{way}: {len(lists[way])} skills, {len(opening[way])} letters")
        rights = sum(bool(SIX & set(m["right"])) for m in moments)
        print(f"{len(moments)} moments, one of the six right in {rights}\n\n{opening[ways[-1]][:2400]}\n\n{told(moments[2])}")
        return
    base, key, model = (os.environ.get(name) for name in ("URL", "KEY", "MODEL"))
    if not (base and key and model):
        sys.exit("URL, KEY and MODEL are needed")
    used, late = collections.Counter(), 0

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
    sums = {way: collections.Counter() for way in ways}

    def report():
        for way in ways:
            print(way, dict(sums[way]))
        print("used", dict(used))

    # One ordinary exchange first, so that the first of the count isn't the one that wakes the model.
    ask("You are a lamp on somebody's desk. Answer in one word.", "Good evening! Are you there?")
    began = time.monotonic()
    for m in moments:
        right, row = set(m["right"]), {}
        for way in ways:
            answer = ask(opening[way], told(m))
            if answer is None:
                sums[way]["left out"] += 1
                continue
            picked = named(answer, lists[way])
            kinds, does = WAYS[way].get(picked, (None, picked))[0], picked
            if kinds:
                step = text("fits-step.md").replace("SKILL", f"{picked}: {lists[way][picked]}").replace("STEPS", ", ".join(sorted(kinds)))
                which = ask(step, told(m))
                does = which and named(which, kinds)
            theirs = kinds or ({picked} if picked in SIX else set())
            if right & SIX:
                sums[way]["for the six"] += 1
                sums[way]["the right thing said"] += does in right
                sums[way]["its skill came, another kind"] += bool(theirs & right) and does not in right
                sums[way]["nothing came"] += picked is None
                sums[way]["another skill came"] += picked is not None and not theirs & right and picked not in right
            elif right:
                sums[way]["for a neighbour"] += 1
                sums[way]["the neighbour came"] += picked in right
                sums[way]["a hint took its moment"] += bool(theirs)
            else:
                sums[way]["only looks so"] += 1
                sums[way]["a hint all the same"] += bool(theirs)
                sums[way]["another skill all the same"] += picked is not None and not theirs
            row[way] = f"{picked}{'/' + str(does) if kinds else ''}"
        if right & PAUSE and m["lamp_before"] == "nothing" and "six" in ways:
            refused = {**m, "lamp_before": "An hour ago you suggested a stretch. They said: \"Not today, thanks.\""}
            answer = ask(opening["six"].replace(f"- stretch-break: {skills['stretch-break']}\n", ""), told(refused))
            if answer is not None:
                row["after a no"] = str(named(answer, lists["six"]))
                sums["six"]["after a no"] += 1
                sums["six"]["after a no, another break all the same"] += row["after a no"] in PAUSE
        print(json.dumps({"n": m["n"], "right": sorted(right), **row}, ensure_ascii=False), flush=True)
    report()
    print(f"{time.monotonic() - began:.0f} s")


if __name__ == "__main__":
    main()
