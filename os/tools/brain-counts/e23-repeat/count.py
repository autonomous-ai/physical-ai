"""E23 on #13317: does the lamp pick not-feeling-well again for its own last run's parts, and does an old line read as a talk still going on?
Both questions are REBUILT, not read off a lamp: no person's words were taken from Finn or Kai. (The fits wording was counted
here first, by Fifth on Nancy, 31 Dec: without 0 of 60 wrong, with worse in 3 of 4 cases, so it was not changed; Finn's own questions
are asked again on the lamp by `replay_finn.py`.) Each is built from the repo's own prompt
files and the stream's own wording, once as the base (first/brain-v3 4ba3384d8f) wrote it ("without") and once as this PR writes it ("with").

    python3 count.py --write                     writes prompts.jsonl (no model is asked)
    python3 count.py --check                     prints one prompt of each kind, then the counts of prompts.jsonl
    KEY=... python3 count.py [--repeat 10]       asks each prompt REPEAT times, prints and writes results.tsv beside this file

**fits**: Finn's moment, 31 Dec 14:30 to 14:41: one person in view at the desk, nothing unwell, the lamp's ten skills that start by themselves.
not-feeling-well was last run 21 min (or 5 min) ago, and its move was cut short (or its light not begun, or all of it done). Counted: answers
that name not-feeling-well. Its own `when` asks for a part of the lamp that has failed, and none has: so each such answer is a wrong one.
**guest**: the posture line's moments at 14:41:34, 14:42:00 and 14:42:10: worded lines judged for another person 18 to 58 s before, nothing
since. The words are invented ("[n words]" stands for what nobody may read). Counted wrong: an answer other than the case's (18 s: either;
44 and 54 s with nothing since: no), and one made-up check the other way, words 6 s ago that nobody has judged yet: yes.

The fits question is asked with `reasoning_effort: low`, as `route::thinking_first` does; the guest question with none. The model and base are
the `pai-thought` line of `deploy/robots/lamp/models`, or MODEL and URL; the guest question is the talk's, so GUEST_MODEL and GUEST_URL
may name the talk's route. Two failed calls end it."""
import argparse, collections, json, os, pathlib, re, sys, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
LAMP, SKILLS, MIND = OS / "deploy/robots/lamp", OS.parent / "skills", OS / "crates/mind/src"
# Those no moment picks: a person's word starts them (as `two-skills/count.py` has it), and the room's two, off on a lamp without the sensor.
NOT_PICKED = {"ask-grok", "faq", "move", "pose", "prepare-unplug", "room-humidity", "room-temperature"}
# `fits.rs` `part()`: the base's words, and this PR's.
PARTS = {"without": ({"spoke": "speech", "moved": "movement", "lit": "light"}, {"did": "completed", "dropped": "did not start", "cut": "was stopped"},
                     "Last run {ago}, {parts}."),
         "with": ({"spoke": "its words", "moved": "its move", "lit": "its light"}, {"did": "done", "dropped": "not begun", "cut": "stopped before its end"},
                  "Last run {ago}; in that run {parts}.")}
RUNS = {"move cut": [("moved", "cut"), ("lit", "did")], "light not begun": [("moved", "did"), ("lit", "dropped")], "all done": [("moved", "did"), ("lit", "did")]}
NOW = """Now:
It is 14:{minute} on Thursday 31 December 2026.
Who is there: one person, at the desk, facing you, for {sat} min.
No picture from your camera comes with this moment.
Your body: standing at your full height, settled to 80% up, because you chose to.
Your light: white, level 4, as the person set it.
Nothing new since your last step (40 s).
"""
# Each moment's two lines, how long before it each was said, and its words' stand-in; when somebody's newest words were heard; and
# the answer counted right: 18 s is "seconds ago" by guest.md itself, so either; 44 and 54 s with nothing since, our reading is no.
# The last is made up, as a check the other way: the same old lines, and words nobody has judged yet 6 s ago: yes.
GUEST = [("14:41:34", [(22, "[3 words]"), (18, "[4 words]")], 18, "either"), ("14:42:00", [(48, "[3 words]"), (44, "[4 words]")], 44, "no"),
         ("14:42:10", [(58, "[3 words]"), (54, "[4 words]")], 54, "no"), ("made up", [(58, "[3 words]"), (54, "[4 words]")], 6, "yes")]


def whens():
    found = {}
    for page in sorted(SKILLS.glob("*/SKILL.md")):
        when = re.search(r"(?m)^when: (.*)$", page.read_text(encoding="utf-8"))
        if when and page.parent.name not in NOT_PICKED:
            found[page.parent.name] = when[1]
    return found


def fits(way, run, ago, minute):
    names, ends, line = PARTS[way]
    skills = []
    for name, when in whens().items():
        if name == "not-feeling-well":
            parts = ", ".join(f"{names[what]} {ends[went]}" for what, went in RUNS[run])
            skills.append(f"- {name}: {when} " + line.format(ago=f"{ago} min ago", parts=parts))
        else:
            skills.append(f"- {name}: {when}")
    system = (LAMP / "thought/fits.md").read_text(encoding="utf-8").strip().replace("SKILLS", "\n".join(skills))
    moment = NOW.format(minute=minute, sat=40) + f"The most recent of these was not-feeling-well, {ago} min ago.\n"
    return [{"role": "system", "content": system}, {"role": "user", "content": moment}]


def guest(way, lines, quiet):
    prompt = (MIND / "guest.md").read_text(encoding="utf-8").strip()
    if way == "without":
        prompt = prompt.replace(", and how long ago the newest words heard in the room were said", "")
        said = "\n".join(f"- {s} s ago, to another person: \"{w}\"" for s, w in lines)
    else:
        said = "\n".join(f"- said {s} s ago, to another person: \"{w}\"" for s, w in lines)
        said += f"\nThe newest words heard in the room were said {quiet} s ago."
    return [{"role": "system", "content": prompt}, {"role": "user", "content": f"Said:\n{said}"}]


def prompts():
    for way in ("without", "with"):
        for run in RUNS:
            for ago, minute in ((21, 30), (5, 35)):
                yield {"kind": "fits", "way": way, "case": f"{run}, {ago} min ago", "effort": "low", "messages": fits(way, run, ago, minute)}
        for at, lines, quiet, right in GUEST:
            # Without the newest words' line the made-up check is the same question as 14:42:10.
            if way == "with" or at != "made up":
                yield {"kind": "guest", "way": way, "case": at, "right": right, "effort": "none", "messages": guest(way, lines, quiet)}


def wrong(one, said):
    word = re.match(r"\W*([\w-]+)", said or "")
    word = word[1].lower() if word else ""
    if one["kind"] == "fits":
        return word == "not-feeling-well"
    return one["right"] != "either" and word != one["right"]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--write", action="store_true")
    p.add_argument("--check", action="store_true")
    p.add_argument("--repeat", type=int, default=10)
    args = p.parse_args()
    built = list(prompts())
    if args.write:
        (HERE / "prompts.jsonl").write_text("".join(json.dumps(one, ensure_ascii=False) + "\n" for one in built), encoding="utf-8")
        print(f"{len(built)} prompts written")
        return
    kept = [json.loads(line) for line in (HERE / "prompts.jsonl").read_text(encoding="utf-8").splitlines()]
    assert kept == built, "prompts.jsonl is not what the repo's files make now: python3 count.py --write"
    if args.check:
        for kind in ("fits", "guest"):
            one = next(p for p in kept if p["kind"] == kind and p["way"] == "with")
            print(f"--- {kind}\n{one['messages'][0]['content'][-900:]}\n\n{one['messages'][1]['content']}")
        print(collections.Counter((p["kind"], p["way"]) for p in kept))
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    secret, failed = os.environ.get("KEY") or os.environ.get("PAI_SENSOR_RELAY_KEY"), []
    if not secret:
        sys.exit("ended before the first call: neither KEY nor PAI_SENSOR_RELAY_KEY is set")

    def ask(one):
        guest = one["kind"] == "guest"
        name = os.environ.get("GUEST_MODEL" if guest else "MODEL") or os.environ.get("MODEL", model)
        url = os.environ.get("GUEST_URL" if guest else "URL") or os.environ.get("URL", base)
        body = {"model": name, "stream": False, "reasoning_effort": one["effort"], "messages": one["messages"]}
        request = urllib.request.Request(url.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=90) as response:
                return (json.load(response)["choices"][0]["message"].get("content") or "").strip()
        except (urllib.error.URLError, TimeoutError) as why:
            failed.append(str(why))
            print(f"call failed: {why}", flush=True)
            if len(failed) > 1:
                sys.exit("ended: two calls failed")
            return None

    counts, out = collections.defaultdict(lambda: [0, 0]), []
    for one in kept:
        for n in range(args.repeat):
            said = ask(one)
            if said is None:
                continue
            bad = wrong(one, said)
            # By case: the 18 s case counts either answer as right, and the made-up one is asked only one way.
            counts[(one["kind"], one["case"], one["way"])][0] += bad
            counts[(one["kind"], one["case"], one["way"])][1] += 1
            out.append("\t".join([one["kind"], one["way"], one["case"], str(n), str(int(bad)), said.splitlines()[0][:160]]))
            print(out[-1], flush=True)
    (HERE / "results.tsv").write_text("kind\tway\tcase\tn\twrong\tfirst line\n" + "\n".join(out) + "\n", encoding="utf-8")
    for (kind, case, way), (bad, n) in sorted(counts.items()):
        print(f"{kind} {case} {way}: {bad} of {n} wrong ({'not-feeling-well' if kind == 'fits' else 'not the answer of its case'})")
    for kind in ("fits", "guest"):
        # Like for like: only the cases asked both ways, and none that counts either answer as right.
        shared = {case for k, case, way in counts if k == kind and way == "without"}
        for way in ("without", "with"):
            bad, n = (sum(counts[(kind, case, way)][i] for case in shared if not (kind == "guest" and case == "14:41:34")) for i in (0, 1))
            print(f"{kind} {way}, the shared cases: {bad} of {n} wrong")


if __name__ == "__main__":
    main()
